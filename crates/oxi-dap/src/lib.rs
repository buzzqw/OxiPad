//! Client DAP (Debug Adapter Protocol) minimale per OxiPad.
//!
//! Trasporto: messaggi JSON con framing `Content-Length` su stdio, come
//! LSP. Il client è sincrono per richieste/risposte e asincrono per gli
//! eventi: un thread legge stdout e alimenta una coda condivisa con
//! `Condvar`, dalla quale il chiamante preleva eventi e risposte.

#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DapError {
    Spawn(String),
    Protocol(String),
    Command(String),
    Timeout(String),
    Closed,
}

impl std::fmt::Display for DapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn(error) => write!(f, "avvio adattatore DAP: {error}"),
            Self::Protocol(error) => write!(f, "protocollo DAP: {error}"),
            Self::Command(error) => write!(f, "comando DAP fallito: {error}"),
            Self::Timeout(what) => write!(f, "timeout DAP: {what}"),
            Self::Closed => write!(f, "adattatore DAP terminato"),
        }
    }
}

impl std::error::Error for DapError {}

struct Queue {
    items: Mutex<VecDeque<Value>>,
    ready: Condvar,
}

/// Sessione DAP su un adattatore (processo figlio).
pub struct DapClient {
    child: Child,
    stdin: ChildStdin,
    queue: Arc<Queue>,
    closed: Arc<AtomicBool>,
    next_seq: i64,
    pending_events: VecDeque<Value>,
}

impl Drop for DapClient {
    fn drop(&mut self) {
        let _ = self.send("disconnect", json!({"terminateDebuggee": true}));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl DapClient {
    /// Avvia un adattatore DAP (`program` più `args`) con trasporto stdio.
    pub fn spawn(program: &str, args: &[String], cwd: Option<&Path>) -> Result<Self, DapError> {
        let mut command = Command::new(program);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(cwd) = cwd {
            command.current_dir(cwd);
        }
        let mut child = command
            .spawn()
            .map_err(|error| DapError::Spawn(format!("{program}: {error}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| DapError::Spawn("stdin non disponibile".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| DapError::Spawn("stdout non disponibile".into()))?;
        let queue = Arc::new(Queue {
            items: Mutex::new(VecDeque::new()),
            ready: Condvar::new(),
        });
        let closed = Arc::new(AtomicBool::new(false));
        let reader_queue = Arc::clone(&queue);
        let reader_closed = Arc::clone(&closed);
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Ok(Some(message)) = read_message(&mut reader) {
                let mut items = reader_queue
                    .items
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                items.push_back(message);
                reader_queue.ready.notify_all();
            }
            reader_closed.store(true, Ordering::Relaxed);
            reader_queue.ready.notify_all();
        });
        Ok(Self {
            child,
            stdin,
            queue,
            closed,
            next_seq: 1,
            pending_events: VecDeque::new(),
        })
    }

    fn next_sequence(&mut self) -> i64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        seq
    }

    /// Invia una richiesta senza attendere la risposta (il chiamante la
    /// ritrova tra i messaggi restituiti da [`Self::take_messages`]).
    pub fn send(&mut self, command: &str, arguments: Value) -> Result<(), DapError> {
        let seq = self.next_sequence();
        let message = json!({
            "seq": seq,
            "type": "request",
            "command": command,
            "arguments": arguments
        });
        write_message(&mut self.stdin, &message)
    }

    /// Invia una richiesta e attende la risposta correlata (`request_seq`).
    /// Le altre risposte/eventi nel frattempo restano in coda per
    /// [`Self::take_messages`].
    pub fn request(
        &mut self,
        command: &str,
        arguments: Value,
        timeout: Duration,
    ) -> Result<Value, DapError> {
        let seq = self.next_sequence();
        let message = json!({
            "seq": seq,
            "type": "request",
            "command": command,
            "arguments": arguments
        });
        write_message(&mut self.stdin, &message)?;
        let deadline = Instant::now() + timeout;
        loop {
            let message = self.wait_queue(deadline, command)?;
            if message.get("type").and_then(Value::as_str) == Some("response")
                && message.get("request_seq").and_then(Value::as_i64) == Some(seq)
            {
                if message.get("success").and_then(Value::as_bool) == Some(false) {
                    let detail = message
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("comando fallito")
                        .to_string();
                    return Err(DapError::Command(detail));
                }
                return Ok(message.get("body").cloned().unwrap_or(Value::Null));
            }
            self.pending_events.push_back(message);
        }
    }

    fn wait_queue(&self, deadline: Instant, command: &str) -> Result<Value, DapError> {
        let mut items = self
            .queue
            .items
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if let Some(message) = items.pop_front() {
                return Ok(message);
            }
            if self.closed.load(Ordering::Relaxed) {
                return Err(DapError::Closed);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(DapError::Timeout(command.to_string()));
            }
            let (guard, _) = self
                .queue
                .ready
                .wait_timeout(items, remaining)
                .map_err(|error| DapError::Protocol(error.to_string()))?;
            items = guard;
        }
    }

    /// Preleva i messaggi disponibili (eventi e risposte non consumate da
    /// `request`), attendendo fino a `wait` se non ce ne sono.
    pub fn take_messages(&mut self, wait: Duration) -> Vec<Value> {
        let mut out: Vec<Value> = self.pending_events.drain(..).collect();
        let mut items = self
            .queue
            .items
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        while let Some(message) = items.pop_front() {
            out.push(message);
        }
        if out.is_empty()
            && !wait.is_zero()
            && !self.closed.load(Ordering::Relaxed)
            && let Ok((mut guard, _)) = self.queue.ready.wait_timeout(items, wait)
        {
            while let Some(message) = guard.pop_front() {
                out.push(message);
            }
        }
        out
    }

    /// Chiude la sessione inviando `disconnect` e terminando l'adattatore.
    pub fn shutdown(&mut self) {
        let _ = self.send("disconnect", json!({"terminateDebuggee": true}));
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.closed.store(true, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }
}

fn write_message(writer: &mut impl Write, value: &Value) -> Result<(), DapError> {
    let body = serde_json::to_vec(value).map_err(|error| DapError::Protocol(error.to_string()))?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())
        .map_err(|error| DapError::Protocol(error.to_string()))?;
    writer
        .write_all(&body)
        .and_then(|()| writer.flush())
        .map_err(|error| DapError::Protocol(error.to_string()))
}

fn read_message(reader: &mut impl BufRead) -> Result<Option<Value>, DapError> {
    let mut length = None;
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| DapError::Protocol(error.to_string()))?;
        if read == 0 {
            return Ok(None);
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            break;
        }
        if let Some(value) = line.strip_prefix("Content-Length:") {
            length = value.trim().parse::<usize>().ok();
        }
    }
    const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;
    let Some(length) = length else {
        return Err(DapError::Protocol("manca Content-Length".into()));
    };
    if length > MAX_MESSAGE_BYTES {
        return Err(DapError::Protocol(format!(
            "messaggio DAP troppo grande ({length} byte)"
        )));
    }
    let mut body = vec![0u8; length];
    reader
        .read_exact(&mut body)
        .map_err(|error| DapError::Protocol(error.to_string()))?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|error| DapError::Protocol(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn framed(value: &Value) -> Vec<u8> {
        let mut buffer = Vec::new();
        write_message(&mut buffer, value).unwrap();
        buffer
    }

    #[test]
    fn framing_round_trip_and_limits() {
        let value = json!({"seq":1,"type":"request","command":"initialize","arguments":{}});
        let bytes = framed(&value);
        let mut cursor = Cursor::new(bytes);
        assert_eq!(read_message(&mut cursor).unwrap(), Some(value));
        assert_eq!(read_message(&mut cursor).unwrap(), None);

        let header = b"Content-Length: 999999999\r\n\r\n";
        let mut cursor = Cursor::new(header.to_vec());
        assert!(matches!(
            read_message(&mut cursor),
            Err(DapError::Protocol(_))
        ));
    }
}

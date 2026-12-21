//! Minimal Agent Client Protocol (ACP) client over stdio.
//!
//! Runs an external ACP agent command, performs the JSON-RPC handshake
//! (`initialize` → `session/new` → `session/prompt`) and collects the
//! streamed `session/update` text chunks. Kept dependency-free and
//! line-delimited so it works with any adapter speaking ACP over stdio.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

fn send(stdin: &mut impl Write, value: Value) -> Result<(), String> {
    let line = value.to_string();
    writeln!(stdin, "{line}").map_err(|error| error.to_string())?;
    stdin.flush().map_err(|error| error.to_string())
}

fn chunks_text(update: &Value) -> Option<&str> {
    let kind = update.get("sessionUpdate").and_then(Value::as_str)?;
    if kind != "agent_message_chunk" {
        return None;
    }
    update
        .get("content")
        .and_then(|content| content.get("text"))
        .and_then(Value::as_str)
}

/// Runs one prompt through an ACP agent command and returns its reply text.
pub fn run_once(command: &str, cwd: &Path, prompt: &str) -> Result<String, String> {
    if command.trim().is_empty() {
        return Err("comando ACP non configurato (ai/acp_command)".into());
    }
    let mut child = Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("avvio agente ACP: {error}"))?;
    let mut stdin = child.stdin.take().ok_or("stdin ACP non disponibile")?;
    let stdout = child.stdout.take().ok_or("stdout ACP non disponibile")?;
    let mut reader = BufReader::new(stdout);

    send(
        &mut stdin,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {"protocolVersion": 1, "clientCapabilities": {}}
        }),
    )?;
    let mut sent_prompt = false;
    let mut reply = String::new();
    let mut line = String::new();
    let mut lines_read = 0usize;
    loop {
        line.clear();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| format!("lettura ACP: {error}"))?;
        if read == 0 {
            break;
        }
        lines_read += 1;
        if lines_read > 10_000 {
            let _ = child.kill();
            return Err("troppe righe dal protocollo ACP".into());
        }
        let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if let Some(method) = value.get("method").and_then(Value::as_str) {
            if method == "session/update"
                && let Some(update) = value.get("params").and_then(|params| params.get("update"))
                && let Some(text) = chunks_text(update)
            {
                reply.push_str(text);
            }
            // Answer permission requests conservatively: refuse by default.
            if method == "session/request_permission"
                && let Some(id) = value.get("id")
            {
                let _ = send(
                    &mut stdin,
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {"outcome": {"outcome": "cancelled"}}
                    }),
                );
            }
            continue;
        }
        match value.get("id").and_then(Value::as_u64) {
            Some(1) => {
                send(
                    &mut stdin,
                    json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "session/new",
                        "params": {"cwd": cwd.to_string_lossy(), "mcpServers": []}
                    }),
                )?;
            }
            Some(2) => {
                let sid = value
                    .get("result")
                    .and_then(|result| result.get("sessionId"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| "ACP: sessionId mancante nella risposta".to_string())?
                    .to_string();
                send(
                    &mut stdin,
                    json!({
                        "jsonrpc": "2.0",
                        "id": 3,
                        "method": "session/prompt",
                        "params": {
                            "sessionId": sid,
                            "prompt": [{"type": "text", "text": prompt}]
                        }
                    }),
                )?;
                sent_prompt = true;
            }
            Some(3) if sent_prompt => break,
            _ => {}
        }
        if value.get("error").is_some() && value.get("id").is_none() {
            continue;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    if !sent_prompt {
        return Err("ACP: il server non ha creato una sessione".into());
    }
    if reply.trim().is_empty() {
        return Err("ACP: risposta vuota dall'agente".into());
    }
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_the_acp_handshake_with_a_fake_agent() {
        let script = r#"read line; echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}'
read line; echo '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s1"}}'
read line; echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"ciao "}}}}'
echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"mondo"}}}}'
echo '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}'
"#;
        let dir = std::env::temp_dir().join(format!("oxi-acp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script_path = dir.join("agent.sh");
        std::fs::write(&script_path, script).unwrap();
        let command = format!("sh {}", script_path.display());
        let reply = run_once(&command, &dir, "hi").unwrap();
        assert_eq!(reply, "ciao mondo");
        assert!(run_once("", &dir, "hi").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}

//! Esecuzione di comandi esterni con timeout e cattura completa di stdout/stderr.
//!
//! Serve ai pannelli Build e Terminale. I lettori girano in thread separati,
//! così un comando che scrive molto non riempie la pipe e non blocca il figlio.

use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

/// Maniglia condivisa per annullare il processo in corso.
///
/// Il figlio è capo di un gruppo di processi: [`CancelHandle::cancel`] uccide
/// l'intero gruppo, quindi anche la shell e i comandi che ha lanciato.
#[derive(Debug, Clone, Default)]
pub struct CancelHandle {
    child: Arc<Mutex<Option<std::process::Child>>>,
    cancelled: Arc<AtomicBool>,
}

impl CancelHandle {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Uccide il processo (e il suo gruppo) se ancora in corso.
    /// Restituisce `true` la prima volta che viene chiamata.
    pub fn cancel(&self) -> bool {
        let first = !self.cancelled.swap(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.child.lock()
            && let Some(child) = guard.as_mut()
        {
            kill_tree(child);
        }
        first
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Esito di un processo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub program: String,
    pub args: Vec<String>,
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub cancelled: bool,
    pub duration: Duration,
}

impl ProcessOutput {
    pub fn success(&self) -> bool {
        !self.timed_out && self.status == Some(0)
    }

    /// Testo da mostrare nel pannello: stdout, poi stderr, senza duplicare.
    pub fn combined(&self) -> String {
        let mut text = String::new();
        if !self.stdout.is_empty() {
            text.push_str(&self.stdout);
        }
        if !self.stderr.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&self.stderr);
        }
        text
    }
}

/// Esegue `program` con `args` nella directory `dir`, terminandolo dopo
/// `timeout`. Un programma inesistente produce un errore di I/O.
pub fn run(
    program: &str,
    args: &[String],
    dir: Option<&Path>,
    timeout: Duration,
) -> io::Result<ProcessOutput> {
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let stdout_reader = thread::spawn(move || read_all(stdout));
    let stderr_reader = thread::spawn(move || read_all(stderr));

    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if started.elapsed() >= timeout {
            timed_out = true;
            kill_tree(&mut child);
            break child.wait().ok();
        }
        thread::sleep(Duration::from_millis(20));
    };

    let stdout = stdout_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    let stderr = stderr_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    Ok(ProcessOutput {
        program: program.to_string(),
        args: args.to_vec(),
        status: status.and_then(|status| status.code()),
        stdout,
        stderr,
        timed_out,
        cancelled: false,
        duration: started.elapsed(),
    })
}

/// Come [`run`], ma il figlio resta raggiungibile da [`CancelHandle`].
///
/// Questa funzione è bloccante: il chiamante la esegue in un thread dedicato
/// (o in un task `spawn_blocking`) e resta in ascolto del risultato. Il thread
/// UI non viene mai bloccato.
pub fn run_cancellable(
    program: &str,
    args: &[String],
    dir: Option<&Path>,
    timeout: Duration,
    handle: &CancelHandle,
) -> io::Result<ProcessOutput> {
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let stdout_reader = thread::spawn(move || read_all(stdout));
    let stderr_reader = thread::spawn(move || read_all(stderr));

    let mut timed_out = false;
    let mut cancelled = false;
    if let Ok(mut slot) = handle.child.lock() {
        *slot = Some(child);
    }
    let status = loop {
        let mut slot = handle.child.lock().expect("maniglia build");
        let Some(child) = slot.as_mut() else {
            break None;
        };
        if handle.is_cancelled() {
            cancelled = true;
            kill_tree(child);
            break child.wait().ok();
        }
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(error) => {
                kill_tree(child);
                let _ = child.wait();
                drop(slot);
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                let _ = handle.child.lock().map(|mut slot| slot.take());
                return Err(error);
            }
        }
        if started.elapsed() >= timeout {
            timed_out = true;
            kill_tree(child);
            break child.wait().ok();
        }
        drop(slot);
        thread::sleep(Duration::from_millis(20));
    };
    if let Ok(mut slot) = handle.child.lock() {
        *slot = None;
    }

    let stdout = stdout_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    let stderr = stderr_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    Ok(ProcessOutput {
        program: program.to_string(),
        args: args.to_vec(),
        status: status.and_then(|status| status.code()),
        stdout,
        stderr,
        timed_out,
        cancelled,
        duration: started.elapsed(),
    })
}

/// Come [`run`], ma con variabili d'ambiente aggiuntive (env del profilo).
pub fn run_with_env(
    program: &str,
    args: &[String],
    dir: Option<&Path>,
    timeout: Duration,
    env: &[(String, String)],
) -> io::Result<ProcessOutput> {
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;
    let mut output = collect(&mut child, started, timeout)?;
    output.program = program.to_string();
    output.args = args.to_vec();
    Ok(output)
}

/// Come [`run_cancellable`], ma con variabili d'ambiente aggiuntive.
pub fn run_cancellable_with_env(
    program: &str,
    args: &[String],
    dir: Option<&Path>,
    timeout: Duration,
    handle: &CancelHandle,
    env: &[(String, String)],
) -> io::Result<ProcessOutput> {
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let stdout_reader = thread::spawn(move || read_all(stdout));
    let stderr_reader = thread::spawn(move || read_all(stderr));

    let mut timed_out = false;
    let mut cancelled = false;
    if let Ok(mut slot) = handle.child.lock() {
        *slot = Some(child);
    }
    let status = loop {
        let mut slot = handle.child.lock().expect("maniglia build");
        let Some(child) = slot.as_mut() else {
            break None;
        };
        if handle.is_cancelled() {
            cancelled = true;
            kill_tree(child);
            break child.wait().ok();
        }
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(error) => {
                kill_tree(child);
                let _ = child.wait();
                drop(slot);
                let _ = stdout_reader.join();
                let _ = stderr_reader.join();
                let _ = handle.child.lock().map(|mut slot| slot.take());
                return Err(error);
            }
        }
        if started.elapsed() >= timeout {
            timed_out = true;
            kill_tree(child);
            break child.wait().ok();
        }
        drop(slot);
        thread::sleep(Duration::from_millis(20));
    };
    if let Ok(mut slot) = handle.child.lock() {
        *slot = None;
    }

    let stdout = stdout_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    let stderr = stderr_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    Ok(ProcessOutput {
        program: program.to_string(),
        args: args.to_vec(),
        status: status.and_then(|status| status.code()),
        stdout,
        stderr,
        timed_out,
        cancelled,
        duration: started.elapsed(),
    })
}

/// Come [`run_cancellable_with_env`], ma ogni riga di output viene
/// consegnata a `on_chunk` man mano che arriva (stdout e stderr
/// mescolati in ordine di arrivo), così la UI può mostrare il build
/// in tempo reale. Bufferizza comunque l'output completo per
/// l'esito finale. Bloccante: va eseguita in un thread dedicato.
pub fn run_streaming_with_env<F>(
    program: &str,
    args: &[String],
    dir: Option<&Path>,
    timeout: Duration,
    handle: &CancelHandle,
    env: &[(String, String)],
    on_chunk: &mut F,
) -> io::Result<ProcessOutput>
where
    F: FnMut(&str),
{
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;
    let stdout_pipe = child.stdout.take().expect("stdout piped");
    let stderr_pipe = child.stderr.take().expect("stderr piped");
    let (sender, receiver) = std::sync::mpsc::channel::<(bool, String)>();
    let mut readers = vec![
        spawn_line_reader(stdout_pipe, false, sender.clone()),
        spawn_line_reader(stderr_pipe, true, sender.clone()),
    ];
    drop(sender);

    if let Ok(mut slot) = handle.child.lock() {
        *slot = Some(child);
    }
    let mut stdout_text = String::new();
    let mut stderr_text = String::new();
    let mut timed_out = false;
    let mut cancelled = false;
    let mut status: Option<std::process::ExitStatus> = None;
    loop {
        match receiver.recv_timeout(Duration::from_millis(10)) {
            Ok((is_stderr, line)) => {
                if is_stderr {
                    stderr_text.push_str(&line);
                } else {
                    stdout_text.push_str(&line);
                }
                on_chunk(&line);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if status.is_none() {
            let mut slot = handle.child.lock().expect("maniglia build");
            let Some(child) = slot.as_mut() else {
                break;
            };
            if handle.is_cancelled() {
                cancelled = true;
                kill_tree(child);
                status = child.wait().ok();
            } else {
                match child.try_wait() {
                    Ok(Some(exited)) => status = Some(exited),
                    Ok(None) => {
                        if started.elapsed() >= timeout {
                            timed_out = true;
                            kill_tree(child);
                            status = child.wait().ok();
                        }
                    }
                    Err(error) => {
                        kill_tree(child);
                        let _ = child.wait();
                        drop(slot);
                        for reader in readers.drain(..) {
                            let _ = reader.join();
                        }
                        if let Ok(mut slot) = handle.child.lock() {
                            *slot = None;
                        }
                        return Err(error);
                    }
                }
            }
        }
    }
    if status.is_none() {
        loop {
            let mut slot = handle.child.lock().expect("maniglia build");
            let Some(child) = slot.as_mut() else {
                break;
            };
            match child.try_wait() {
                Ok(Some(exited)) => {
                    status = Some(exited);
                    break;
                }
                Ok(None) => {
                    if started.elapsed() >= timeout {
                        timed_out = true;
                        kill_tree(child);
                        status = child.wait().ok();
                        break;
                    }
                }
                Err(error) => {
                    drop(slot);
                    for reader in readers.drain(..) {
                        let _ = reader.join();
                    }
                    if let Ok(mut slot) = handle.child.lock() {
                        *slot = None;
                    }
                    return Err(error);
                }
            }
            drop(slot);
            thread::sleep(Duration::from_millis(10));
        }
    }
    if let Ok(mut slot) = handle.child.lock() {
        *slot = None;
    }
    for reader in readers {
        let _ = reader.join();
    }
    Ok(ProcessOutput {
        program: program.to_string(),
        args: args.to_vec(),
        status: status.and_then(|status| status.code()),
        stdout: stdout_text,
        stderr: stderr_text,
        timed_out,
        cancelled,
        duration: started.elapsed(),
    })
}

fn spawn_line_reader<R: Read + Send + 'static>(
    reader: R,
    is_stderr: bool,
    sender: std::sync::mpsc::Sender<(bool, String)>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut source = BufReader::new(reader);
        loop {
            let mut line = Vec::new();
            match source.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if sender
                        .send((is_stderr, String::from_utf8_lossy(&line).into_owned()))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    })
}

/// Come [`run`], ma alimenta lo stdin del figlio con `input` da un
/// thread dedicato (per i formatter stile `black -`/`latexindent -`):
/// i lettori di stdout/stderr girano in parallelo, niente deadlock
/// su pipe piene. Bloccante, timeout incluso.
pub fn run_with_stdin(
    program: &str,
    args: &[String],
    input: &str,
    timeout: Duration,
) -> io::Result<ProcessOutput> {
    let started = Instant::now();
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;
    let mut stdin = child.stdin.take().expect("stdin piped");
    let input_owned = input.to_string();
    let writer = thread::spawn(move || {
        use std::io::Write;
        let _ = stdin.write_all(input_owned.as_bytes());
    });
    let stdout_pipe = child.stdout.take().expect("stdout piped");
    let stderr_pipe = child.stderr.take().expect("stderr piped");
    let stdout_reader = thread::spawn(move || read_all(stdout_pipe));
    let stderr_reader = thread::spawn(move || read_all(stderr_pipe));

    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if started.elapsed() >= timeout {
            timed_out = true;
            kill_tree(&mut child);
            break child.wait().ok();
        }
        thread::sleep(Duration::from_millis(10));
    };
    let _ = writer.join();
    let stdout = stdout_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    let stderr = stderr_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    Ok(ProcessOutput {
        program: program.to_string(),
        args: args.to_vec(),
        status: status.and_then(|status| status.code()),
        stdout,
        stderr,
        timed_out,
        cancelled: false,
        duration: started.elapsed(),
    })
}

fn collect(
    child: &mut std::process::Child,
    started: Instant,
    timeout: Duration,
) -> io::Result<ProcessOutput> {
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let stdout_reader = thread::spawn(move || read_all(stdout));
    let stderr_reader = thread::spawn(move || read_all(stderr));

    let mut timed_out = false;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break Some(status);
        }
        if started.elapsed() >= timeout {
            timed_out = true;
            kill_tree(child);
            break child.wait().ok();
        }
        thread::sleep(Duration::from_millis(20));
    };

    let stdout = stdout_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    let stderr = stderr_reader.join().unwrap_or_else(|_| Ok(String::new()))?;
    Ok(ProcessOutput {
        program: String::new(),
        args: Vec::new(),
        status: status.and_then(|status| status.code()),
        stdout,
        stderr,
        timed_out,
        cancelled: false,
        duration: started.elapsed(),
    })
}

fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        // Il figlio è capo di un gruppo di processi (`process_group(0)`):
        // uccidere il gruppo chiude anche i comandi lanciati dalla shell.
        let group = -(child.id() as i32);
        let _ = nix::sys::signal::kill(
            nix::unistd::Pid::from_raw(group),
            nix::sys::signal::Signal::SIGKILL,
        );
    }
    let _ = child.kill();
}

fn read_all(mut reader: impl Read) -> io::Result<String> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_stdout_stderr_and_status() {
        let output = run(
            "sh",
            &[
                "-c".into(),
                "printf 'ciao\\n'; printf 'errore\\n' >&2; exit 3".into(),
            ],
            None,
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(output.status, Some(3));
        assert!(!output.success());
        assert_eq!(output.stdout, "ciao\n");
        assert_eq!(output.stderr, "errore\n");
        assert_eq!(output.combined(), "ciao\nerrore\n");
        assert!(!output.timed_out);
    }

    #[test]
    fn kills_a_command_after_the_timeout() {
        let output = run(
            "sh",
            &["-c".into(), "sleep 3; echo tardi".into()],
            None,
            Duration::from_millis(120),
        )
        .unwrap();
        assert!(output.timed_out);
        assert!(output.duration < Duration::from_secs(2));
    }

    #[test]
    fn cancel_kills_the_running_process() {
        let handle = CancelHandle::new();
        let worker = {
            let handle = handle.clone();
            thread::spawn(move || {
                run_cancellable(
                    "sh",
                    &["-c".into(), "sleep 5; echo tardi".into()],
                    None,
                    Duration::from_secs(10),
                    &handle,
                )
            })
        };
        thread::sleep(Duration::from_millis(120));
        assert!(handle.cancel());
        let output = worker.join().unwrap().unwrap();
        assert!(output.cancelled);
        assert!(!output.timed_out);
        assert!(output.duration < Duration::from_secs(3));
    }

    #[test]
    fn streaming_delivers_chunks_and_full_output() {
        let mut chunks: Vec<String> = Vec::new();
        let output = run_streaming_with_env(
            "sh",
            &[
                "-c".into(),
                "printf 'uno\\n'; printf 'due\\n' >&2; printf 'tre'".into(),
            ],
            None,
            Duration::from_secs(5),
            &CancelHandle::new(),
            &[],
            &mut |line: &str| chunks.push(line.to_string()),
        )
        .unwrap();
        assert!(output.success(), "{output:?}");
        assert_eq!(output.stdout, "uno\ntre");
        assert_eq!(output.stderr, "due\n");
        // L'ordine fra i due flussi dipende dallo scheduling dei
        // lettori: conta l'insieme dei chunk, non l'interleaving.
        let mut sorted = chunks.clone();
        sorted.sort();
        assert_eq!(sorted, ["due\n", "tre", "uno\n"]);
    }

    #[test]
    fn missing_program_is_an_io_error() {
        assert!(
            run(
                "oxi-programma-che-non-esiste",
                &[],
                None,
                Duration::from_secs(1)
            )
            .is_err()
        );
    }

    #[test]
    fn stdin_is_fed_to_child() {
        let output = run_with_stdin(
            "sh",
            &["-c".into(), "tr a-z A-Z".into()],
            "ciao mondo\n",
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(output.success(), "{output:?}");
        assert_eq!(output.stdout, "CIAO MONDO\n");
    }

    #[test]
    fn extra_environment_is_forwarded() {
        let output = run_with_env(
            "sh",
            &["-c".into(), "printf '%s' \"$OXIPAD_TEST\"".into()],
            None,
            Duration::from_secs(5),
            &[("OXIPAD_TEST".into(), "ciao".into())],
        )
        .unwrap();
        assert_eq!(output.stdout, "ciao");
    }
}

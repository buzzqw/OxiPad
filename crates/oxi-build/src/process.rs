//! Esecuzione di comandi esterni con timeout e cattura completa di stdout/stderr.
//!
//! Serve ai pannelli Build e Terminale. I lettori girano in thread separati,
//! così un comando che scrive molto non riempie la pipe e non blocca il figlio.

use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use std::os::unix::process::CommandExt;

/// Esito di un processo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessOutput {
    pub program: String,
    pub args: Vec<String>,
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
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
}

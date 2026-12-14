//! Istanza singola, come `core/single_instance.py` dell'upstream: un secondo
//! avvio consegna i file alla finestra aperta attraverso un socket locale e
//! termina. Solo sui sistemi Unix; altrove ogni avvio resta indipendente.

use std::path::PathBuf;
use std::sync::Mutex;

use futures::channel::mpsc;

use super::*;

static INBOX: Mutex<Option<mpsc::UnboundedReceiver<Vec<PathBuf>>>> = Mutex::new(None);

#[cfg(unix)]
mod socket {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use futures::channel::mpsc;

    const MAX_PAYLOAD: u64 = 64 * 1024;
    const TIMEOUT: Duration = Duration::from_secs(2);

    /// Uno per cartella di configurazione ed eseguibile: un `OXIPAD_HOME`
    /// diverso o un'altra compilazione non si rubano i file.
    pub fn address() -> PathBuf {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let config = crate::paths::config_dir();
        config.hash(&mut hasher);
        std::env::current_exe().ok().hash(&mut hasher);
        std::env::var_os("XDG_RUNTIME_DIR")
            .map_or(config, PathBuf::from)
            .join(format!("oxipad-{:016x}.sock", hasher.finish()))
    }

    /// `true` se un'istanza aperta ha preso in carico i file.
    pub fn send(address: &Path, paths: &[PathBuf]) -> bool {
        let Ok(mut stream) = UnixStream::connect(address) else {
            return false;
        };
        let timeouts = stream
            .set_read_timeout(Some(TIMEOUT))
            .and(stream.set_write_timeout(Some(TIMEOUT)));
        let Ok(mut payload) = serde_json::to_vec(&serde_json::json!({ "paths": paths })) else {
            return false;
        };
        payload.push(b'\n');
        if timeouts.is_err() || stream.write_all(&payload).is_err() {
            return false;
        }
        let mut ack = String::new();
        BufReader::new(stream.take(MAX_PAYLOAD))
            .read_line(&mut ack)
            .is_ok()
            && ack.trim() == r#"{"ok":true}"#
    }

    fn receive(stream: UnixStream, inbox: &mpsc::UnboundedSender<Vec<PathBuf>>) {
        #[derive(serde::Deserialize)]
        struct Payload {
            paths: Vec<PathBuf>,
        }
        if stream.set_read_timeout(Some(TIMEOUT)).is_err() {
            return;
        }
        let Ok(mut reply) = stream.try_clone() else {
            return;
        };
        let mut line = String::new();
        if BufReader::new(stream.take(MAX_PAYLOAD))
            .read_line(&mut line)
            .is_err()
        {
            return;
        }
        if let Ok(payload) = serde_json::from_str::<Payload>(&line)
            && inbox.unbounded_send(payload.paths).is_ok()
        {
            let _ = reply.write_all(b"{\"ok\":true}\n");
        }
    }

    /// Avvia l'ascolto, sostituendo un socket rimasto da un arresto brusco.
    pub fn listen(address: &Path) -> Option<mpsc::UnboundedReceiver<Vec<PathBuf>>> {
        let listener = UnixListener::bind(address).ok().or_else(|| {
            if UnixStream::connect(address).is_ok() {
                return None;
            }
            std::fs::remove_file(address).ok()?;
            UnixListener::bind(address).ok()
        })?;
        let (sender, receiver) = mpsc::unbounded();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                receive(stream, &sender);
            }
        });
        Some(receiver)
    }
}

/// Da chiamare prima di aprire la finestra: `true` se questo avvio deve
/// terminare perché i file sono passati all'istanza già aperta.
pub fn hand_over(args: &[String]) -> bool {
    #[cfg(unix)]
    {
        let paths: Vec<PathBuf> = args
            .iter()
            .filter_map(|arg| std::path::absolute(arg).ok())
            .collect();
        let address = socket::address();
        if socket::send(&address, &paths) {
            return true;
        }
        if let Some(parent) = address.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Some(inbox) = socket::listen(&address)
            && let Ok(mut slot) = INBOX.lock()
        {
            *slot = Some(inbox);
        }
    }
    #[cfg(not(unix))]
    let _ = args;
    false
}

fn inbox() -> futures::stream::BoxStream<'static, Vec<PathBuf>> {
    use futures::StreamExt;
    match INBOX.lock().ok().and_then(|mut slot| slot.take()) {
        Some(inbox) => inbox.boxed(),
        None => futures::stream::pending().boxed(),
    }
}

pub fn subscription() -> iced::Subscription<Msg> {
    iced::Subscription::run(inbox).map(Msg::Forwarded)
}

/// Apre i file ricevuti e porta avanti la finestra.
pub fn open(state: &mut State, paths: Vec<PathBuf>) -> Task<Msg> {
    let paths: Vec<PathBuf> = paths.into_iter().filter(|path| path.exists()).collect();
    if !paths.is_empty() {
        let events = state.model.apply(Command::OpenPaths(paths));
        state.handle_events(events);
    }
    iced::window::latest()
        .and_then(|id| iced::window::minimize::<Msg>(id, false).chain(iced::window::gain_focus(id)))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_hands_its_files_to_the_first() {
        let address = std::env::temp_dir().join(format!("oxipad-si-{}.sock", std::process::id()));
        let paths = vec![PathBuf::from("/tmp/a b.tex")];
        // Nessuno in ascolto, poi un socket orfano: si riparte.
        assert!(!socket::send(&address, &paths));
        std::fs::write(&address, "").unwrap();
        let mut inbox = socket::listen(&address).expect("ascolto");
        assert!(socket::send(&address, &paths));
        assert_eq!(inbox.try_recv().ok(), Some(paths));
        assert!(
            socket::listen(&address).is_none(),
            "il socket è già servito"
        );
        let _ = std::fs::remove_file(address);
    }
}

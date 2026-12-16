//! Istanza singola, come `core/single_instance.py` dell'upstream: un secondo
//! avvio consegna i file alla finestra aperta attraverso un socket locale e
//! termina. Solo sui sistemi Unix; altrove ogni avvio resta indipendente.

use std::path::PathBuf;
use std::sync::Mutex;

use futures::channel::mpsc;

use super::*;

/// Consegna di un secondo avvio: percorsi posizionali, destinazioni `-g`
/// e coppia `-d/--diff`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliDelivery {
    pub paths: Vec<PathBuf>,
    pub gotos: Vec<crate::cli::GotoSpec>,
    pub diff: Option<(PathBuf, PathBuf)>,
}

/// Formato sul socket (v2): il campo `paths` resta quello della v1, così
/// un payload senza `gotos` si legge ancora.
#[cfg_attr(not(unix), allow(dead_code))]
#[derive(serde::Serialize, serde::Deserialize)]
struct Payload {
    paths: Vec<PathBuf>,
    #[serde(default)]
    gotos: Vec<crate::cli::GotoSpec>,
    #[serde(default)]
    diff: Option<(PathBuf, PathBuf)>,
}

static INBOX: Mutex<Option<mpsc::UnboundedReceiver<CliDelivery>>> = Mutex::new(None);

#[cfg(unix)]
mod socket {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use futures::channel::mpsc;

    use super::{CliDelivery, Payload};

    const MAX_PAYLOAD: u64 = 64 * 1024;
    const TIMEOUT: Duration = Duration::from_secs(2);

    /// Uno per cartella di configurazione ed eseguibile: un `OXIPAD_HOME`
    /// diverso o un'altra compilazione non si rubano i file.
    pub fn address() -> PathBuf {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let config = crate::paths::config_dir();
        config.hash(&mut hasher);
        // Istanza isolata (`-n`): socket proprio, mai quello principale.
        crate::paths::instance_suffix().hash(&mut hasher);
        std::env::current_exe().ok().hash(&mut hasher);
        std::env::var_os("XDG_RUNTIME_DIR")
            .map_or(config, PathBuf::from)
            .join(format!("oxipad-{:016x}.sock", hasher.finish()))
    }

    /// `true` se un'istanza aperta ha preso in carico i file.
    pub fn send(address: &Path, payload: &Payload) -> bool {
        let Ok(mut stream) = UnixStream::connect(address) else {
            return false;
        };
        let timeouts = stream
            .set_read_timeout(Some(TIMEOUT))
            .and(stream.set_write_timeout(Some(TIMEOUT)));
        let Ok(mut payload) = serde_json::to_vec(payload) else {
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

    fn receive(stream: UnixStream, inbox: &mpsc::UnboundedSender<CliDelivery>) {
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
            && inbox
                .unbounded_send(CliDelivery {
                    paths: payload.paths,
                    gotos: payload.gotos,
                    diff: payload.diff,
                })
                .is_ok()
        {
            let _ = reply.write_all(b"{\"ok\":true}\n");
        }
    }

    /// Avvia l'ascolto, sostituendo un socket rimasto da un arresto brusco.
    pub fn listen(address: &Path) -> Option<mpsc::UnboundedReceiver<CliDelivery>> {
        use std::os::unix::fs::{FileTypeExt, PermissionsExt};
        let listener = UnixListener::bind(address).ok().or_else(|| {
            if UnixStream::connect(address).is_ok() {
                return None;
            }
            // Rimuove solo un vecchio socket, mai un file altrui o un link.
            let meta = std::fs::symlink_metadata(address).ok()?;
            if !meta.file_type().is_socket() {
                return None;
            }
            std::fs::remove_file(address).ok()?;
            UnixListener::bind(address).ok()
        })?;
        // Solo il proprietario (stesso utente) può consegnare percorsi.
        let _ = std::fs::set_permissions(address, std::fs::Permissions::from_mode(0o600));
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
pub fn hand_over(cli: &crate::cli::CliArgs) -> bool {
    #[cfg(unix)]
    {
        let paths: Vec<PathBuf> = cli
            .paths
            .iter()
            .filter_map(|path| std::path::absolute(path).ok())
            .collect();
        let gotos: Vec<crate::cli::GotoSpec> = cli
            .gotos
            .iter()
            .filter_map(|spec| {
                std::path::absolute(&spec.path)
                    .ok()
                    .map(|path| crate::cli::GotoSpec {
                        path,
                        line: spec.line,
                        col: spec.col,
                    })
            })
            .collect();
        let diff = cli.diff.as_ref().and_then(|(a, b)| {
            match (std::path::absolute(a), std::path::absolute(b)) {
                (Ok(a), Ok(b)) => Some((a, b)),
                _ => None,
            }
        });
        let payload = Payload { paths, gotos, diff };
        let address = socket::address();
        if socket::send(&address, &payload) {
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
    let _ = cli;
    false
}

fn inbox() -> futures::stream::BoxStream<'static, CliDelivery> {
    use futures::StreamExt;
    match INBOX.lock().ok().and_then(|mut slot| slot.take()) {
        Some(inbox) => inbox.boxed(),
        None => futures::stream::pending().boxed(),
    }
}

pub fn subscription() -> iced::Subscription<Msg> {
    iced::Subscription::run(inbox).map(Msg::Forwarded)
}

/// Apre i file ricevuti e porta avanti la finestra. Le cartelle diventano
/// la radice del file browser (la prima, se ce ne sono più); i file
/// esistenti passano da `OpenPaths`; infine ogni `-g` è applicato con
/// `apply_goto_spec`, che apre il file se non è già aperto: un file
/// passato solo con `-g` viene quindi aperto comunque.
pub fn open(state: &mut State, delivery: CliDelivery) -> Task<Msg> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut first_dir: Option<PathBuf> = None;
    for path in delivery.paths {
        if path.is_dir() {
            if first_dir.is_none() {
                first_dir = Some(path);
            }
        } else if path.exists() {
            files.push(path);
        }
    }
    if let Some(dir) = first_dir {
        state.file_browser_root = dir;
        state.expanded_dirs.clear();
    }
    if !files.is_empty() {
        let events = state.model.apply(Command::OpenPaths(files));
        state.handle_events(events);
    }
    for spec in &delivery.gotos {
        state.apply_goto_spec(spec);
    }
    // `-d A B`: A diventa la scheda attiva (sorgente A del confronto),
    // B è letta da file; il task di scroll del confronto va in coda.
    let mut scroll: Task<Msg> = Task::none();
    if let Some((a, b)) = delivery.diff {
        state.apply_goto_spec(&crate::cli::GotoSpec {
            path: a,
            line: 1,
            col: 1,
        });
        match compare_view::file_source(&b) {
            Ok(src) => {
                scroll = compare_view::open(state, Some(src));
            }
            Err(e) => state.status = e,
        }
    }
    iced::window::latest()
        .and_then(|id| iced::window::minimize::<Msg>(id, false).chain(iced::window::gain_focus(id)))
        .chain(scroll)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_hands_its_files_to_the_first() {
        let address = std::env::temp_dir().join(format!("oxipad-si-{}.sock", std::process::id()));
        let paths = vec![PathBuf::from("/tmp/a b.tex")];
        let payload = Payload {
            paths: paths.clone(),
            gotos: Vec::new(),
            diff: None,
        };
        // Nessuno in ascolto, poi un socket orfano (file di socket vero,
        // non un file qualsiasi: un file estraneo non va rimosso): si riparte.
        assert!(!socket::send(&address, &payload));
        drop(std::os::unix::net::UnixListener::bind(&address).unwrap());
        let mut inbox = socket::listen(&address).expect("ascolto");
        assert!(socket::send(&address, &payload));
        assert_eq!(
            inbox.try_recv().ok(),
            Some(CliDelivery {
                paths,
                gotos: Vec::new(),
                diff: None,
            })
        );
        assert!(
            socket::listen(&address).is_none(),
            "il socket è già servito"
        );
        let _ = std::fs::remove_file(address);
    }
}

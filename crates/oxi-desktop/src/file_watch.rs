//! Rilevamento quasi immediato delle modifiche esterne ai file aperti.
//!
//! Un polling leggero in una subscription dedicata controlla solo mtime e
//! dimensione dei file con una scheda aperta e produce `Msg::ExternalFilesChanged`
//! soltanto quando qualcosa cambia davvero: niente ridisegni periodici della UI.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use futures::stream::BoxStream;

use super::*;

type Stamp = (SystemTime, u64);

#[derive(Clone, Hash)]
struct WatchPaths(Vec<PathBuf>);

/// Avvia il watcher sui percorsi indicati (se ce ne sono).
pub fn subscription(paths: Vec<PathBuf>) -> iced::Subscription<Msg> {
    if paths.is_empty() {
        return iced::Subscription::none();
    }
    iced::Subscription::run_with(WatchPaths(paths), watch)
}

fn watch(targets: &WatchPaths) -> BoxStream<'static, Msg> {
    let paths = targets.0.clone();
    Box::pin(futures::stream::unfold(
        (paths, HashMap::<PathBuf, Stamp>::new()),
        |(paths, mut seen)| async move {
            loop {
                tokio::time::sleep(Duration::from_millis(600)).await;
                let mut changed = false;
                for path in &paths {
                    let Ok(meta) = std::fs::metadata(path) else {
                        continue;
                    };
                    let stamp = (
                        meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                        meta.len(),
                    );
                    match seen.get(path) {
                        Some(previous) if *previous != stamp => {
                            seen.insert(path.clone(), stamp);
                            changed = true;
                        }
                        None => {
                            seen.insert(path.clone(), stamp);
                        }
                        Some(_) => {}
                    }
                }
                if changed {
                    return Some((Msg::ExternalFilesChanged, (paths, seen)));
                }
            }
        },
    ))
}

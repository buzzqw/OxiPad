//! Directory temporanee private per i file di lavoro degli strumenti.
//!
//! I nomi basati su pid+timestamp dentro `/tmp` erano prevedibili: un
//! altro utente poteva piazzare un link simbolico e far scrivere l'editor
//! (o un processo esterno) su un file arbitrario. Qui si crea una
//! directory con `mkdir` (fallisce se il nome esiste, anche come link),
//! permessi 0700; i file all'interno nascono con `O_EXCL` e permessi 0600.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Directory temporanea cancellata automaticamente al `Drop`.
#[derive(Debug)]
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Crea `$TMPDIR/<prefix>-<pid>-<nanos>-<serial>` con permessi 0700.
    pub fn new(prefix: &str) -> io::Result<Self> {
        let base = std::env::temp_dir();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        for _ in 0..64 {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let candidate = base.join(format!("{prefix}-{}-{nanos}-{serial}", std::process::id()));
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&candidate) {
                Ok(()) => return Ok(Self { path: candidate }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "nessun nome temporaneo libero",
        ))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Scrive un file privato (0600, `O_EXCL`) dentro la directory.
    pub fn write_file(&self, name: &str, contents: impl AsRef<[u8]>) -> io::Result<PathBuf> {
        let path = self.path.join(name);
        write_private(&path, contents.as_ref())?;
        Ok(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Scrive `contents` in un file nuovo con permessi 0600 (senza seguire
/// link simbolici preesistenti).
pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    use std::io::Write as _;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(contents)?;
    Ok(())
}

/// Sincronizza sul disco la directory che contiene `path` (dopo un rename
/// atomico), così il nome del file sopravvive a un'interruzione di corrente.
/// Su Unix un errore non viene propagato: il file è già al suo posto e il
/// chiamante non deve riportare un salvataggio fallito per un `fsync` della
/// directory non supportato dal filesystem.
pub fn sync_parent_dir(path: &Path) {
    #[cfg(unix)]
    if let Some(parent) = path.parent()
        && let Ok(dir) = File::open(if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        })
    {
        let _ = dir.sync_all();
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Apre un file privato in creazione esclusiva (0600).
pub fn create_private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

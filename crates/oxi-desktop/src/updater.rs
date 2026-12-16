//! Installazione degli aggiornamenti scaricati da «Controlla aggiornamenti».
//!
//! Il flusso, come negli editor che si aggiornano da soli (VS Code, Zed):
//! controllo della versione (mai un downgrade), cartella scrivibile prima
//! di scaricare, SHA-256 obbligatorio, prova del nuovo binario
//! (`--version`) prima di toccare quello installato, sostituzione atomica
//! e riavvio solo su richiesta. Nessuna copia di backup accanto
//! all'eseguibile: il binario nuovo è verificato prima dello scambio.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Variabile con cui il processo che si riavvia passa il proprio pid al
/// successore: il nuovo processo aspetta che il vecchio sia uscito prima
/// di cercare l'istanza già aperta, altrimenti le consegnerebbe l'avvio e
/// uscirebbe subito (riavvio perso).
pub const WAIT_PID_ENV: &str = "OXIPAD_UPDATE_WAIT_PID";

/// Tempo massimo per `--version` del binario nuovo.
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);

/// Numeri di una versione `v1.2.3` / `1.2.3`; `None` se non numerica.
fn version_numbers(version: &str) -> Option<Vec<u64>> {
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    trimmed.split('.').map(|part| part.parse().ok()).collect()
}

/// Confronto fra la release `tag` e la versione in esecuzione; `None` se
/// una delle due non è una versione numerica.
pub fn compare_release(tag: &str, current: &str) -> Option<Ordering> {
    let mut release = version_numbers(tag)?;
    let mut running = version_numbers(current)?;
    let width = release.len().max(running.len());
    release.resize(width, 0);
    running.resize(width, 0);
    Some(release.cmp(&running))
}

/// Eseguibile da sostituire. Dopo un primo aggiornamento senza riavvio,
/// su Linux `current_exe` riporta il vecchio inode come `… (deleted)`:
/// il percorso da aggiornare resta quello senza il suffisso.
pub fn installed_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let text = exe.to_string_lossy();
    Ok(match text.strip_suffix(" (deleted)") {
        Some(clean) => PathBuf::from(clean),
        None => exe,
    })
}

/// Verifica, prima di scaricare, che la cartella dell'eseguibile sia
/// scrivibile: un'installazione di sistema (pacchetto, /usr/bin) va
/// aggiornata con il suo gestore, non sovrascritta dall'app.
pub fn check_writable(exe: &Path) -> Result<(), String> {
    let dir = exe.parent().ok_or("eseguibile senza cartella")?;
    let probe = dir.join(format!(".oxipad-update-probe-{}", std::process::id()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            Ok(())
        }
        Err(_) => Err(format!(
            "{} non è scrivibile: aggiorna OxiPad con il gestore di pacchetti o reinstallalo dalla pagina delle release",
            dir.display()
        )),
    }
}

/// Avvia `binary --version` e controlla che riporti `version`: scarta un
/// download che non parte su questo sistema (glibc troppo vecchia,
/// architettura sbagliata, file troncato).
fn probe(binary: &Path, version: &str) -> Result<(), String> {
    let mut child = std::process::Command::new(binary)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("il nuovo binario non parte: {error}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < PROBE_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("il nuovo binario non risponde a --version".to_string());
            }
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let expected = version.trim().trim_start_matches(['v', 'V']);
    if output.status.success() && stdout.split_whitespace().any(|word| word == expected) {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let detail = stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("nessun output")
        .to_string();
    Err(format!(
        "il nuovo binario non parte su questo sistema: {detail}"
    ))
}

/// Installa il binario scaricato in `download` al posto di `exe`: copia
/// accanto all'eseguibile, permessi, prova con `--version`, poi rename
/// atomico. Su Windows l'eseguibile in uso non si sovrascrive ma si
/// rinomina: il vecchio resta come `.old` e viene tolto al prossimo avvio.
pub fn install(download: &Path, exe: &Path, version: &str) -> Result<(), String> {
    let dir = exe.parent().ok_or("eseguibile senza cartella")?;
    let staged = dir.join(format!(".oxipad-update-{}.new", std::process::id()));
    let result = stage_and_swap(download, exe, &staged, version);
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    let _ = fs::remove_file(download);
    // Copia di sicurezza lasciata dalle versioni fino alla 1.0.65.
    let _ = fs::remove_file(dir.join("oxipad.bak"));
    result
}

fn stage_and_swap(download: &Path, exe: &Path, staged: &Path, version: &str) -> Result<(), String> {
    fs::copy(download, staged).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(staged, fs::Permissions::from_mode(0o755))
            .map_err(|error| error.to_string())?;
    }
    probe(staged, version)?;
    #[cfg(windows)]
    {
        let old = exe.with_extension("old");
        let _ = fs::remove_file(&old);
        fs::rename(exe, &old).map_err(|error| error.to_string())?;
        if let Err(error) = fs::rename(staged, exe) {
            let _ = fs::rename(&old, exe);
            return Err(error.to_string());
        }
        Ok(())
    }
    #[cfg(not(windows))]
    fs::rename(staged, exe).map_err(|error| error.to_string())
}

/// All'avvio: toglie l'eseguibile `.old` lasciato da un aggiornamento su
/// Windows (in uso fino all'uscita, quindi non rimovibile prima).
pub fn cleanup_previous() {
    if let Ok(exe) = installed_exe() {
        let _ = fs::remove_file(exe.with_extension("old"));
    }
}

/// All'avvio dopo un riavvio per aggiornamento: aspetta (al massimo 10 s)
/// che il processo `pid` sia uscito.
pub fn wait_for_exit(pid: &str) {
    let Ok(pid) = pid.trim().parse::<u32>() else {
        return;
    };
    let proc_dir = PathBuf::from(format!("/proc/{pid}"));
    let started = Instant::now();
    while proc_dir.exists() && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Avvia la nuova versione passando il pid corrente; l'uscita resta al
/// chiamante.
pub fn spawn_successor(exe: &Path) -> std::io::Result<()> {
    std::process::Command::new(exe)
        .env(WAIT_PID_ENV, std::process::id().to_string())
        .spawn()
        .map(|_| ())
}

/// Note di rilascio per il dialogo: al massimo 14 righe non vuote e 900
/// caratteri, senza la riga «Full Changelog».
pub fn notes_excerpt(body: &str) -> String {
    let mut out = String::new();
    let mut lines = 0usize;
    for line in body.lines().map(str::trim_end) {
        if line.trim().is_empty() || line.contains("Full Changelog") {
            continue;
        }
        if lines == 14 || out.len() + line.len() > 900 {
            out.push_str("…\n");
            break;
        }
        out.push_str(line.trim_start_matches('#').trim_start());
        out.push('\n');
        lines += 1;
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn releases_compare_numerically_and_never_downgrade() {
        assert_eq!(
            compare_release("v1.0.65", "1.0.64"),
            Some(Ordering::Greater)
        );
        assert_eq!(compare_release("v1.0.65", "1.0.65"), Some(Ordering::Equal));
        assert_eq!(compare_release("v1.0.65", "1.0.66"), Some(Ordering::Less));
        assert_eq!(
            compare_release("v1.0.100", "1.0.99"),
            Some(Ordering::Greater)
        );
        assert_eq!(compare_release("v1.1", "1.0.9"), Some(Ordering::Greater));
        assert_eq!(compare_release("v1.0", "1.0.0"), Some(Ordering::Equal));
        assert_eq!(compare_release("v2.3.0-oracle", "1.0.65"), None);
        assert_eq!(compare_release("?", "1.0.65"), None);
    }

    #[test]
    fn notes_skip_changelog_link_and_are_capped() {
        let body = "## Prestazioni\n\n- uno\n- due\n\n**Full Changelog**: https://x\n";
        assert_eq!(notes_excerpt(body), "Prestazioni\n- uno\n- due");
        let long: String = (0..40).map(|i| format!("- voce {i}\n")).collect();
        let excerpt = notes_excerpt(&long);
        assert_eq!(excerpt.lines().count(), 15);
        assert!(excerpt.ends_with('…'));
    }

    #[cfg(unix)]
    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn install_swaps_only_a_binary_that_reports_the_new_version() {
        let dir = std::env::temp_dir().join(format!("oxipad-updater-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let exe = script(&dir, "oxipad", "echo 'OxiPad 1.0.1 (vecchio)'");
        fs::write(dir.join("oxipad.bak"), b"vecchia copia").unwrap();

        // Binario che non parte: l'installato resta intatto.
        let broken = script(
            &dir,
            "rotto",
            "echo \"version 'GLIBC_2.44' not found\" >&2; exit 1",
        );
        let error = install(&broken, &exe, "v1.0.2").unwrap_err();
        assert!(error.contains("GLIBC_2.44"), "{error}");
        assert!(fs::read_to_string(&exe).unwrap().contains("1.0.1"));
        assert!(!broken.exists(), "download scartato");

        // Versione diversa da quella attesa: rifiutato.
        let wrong = script(&dir, "sbagliato", "echo 'OxiPad 1.0.3 (x)'");
        assert!(install(&wrong, &exe, "v1.0.2").is_err());
        assert!(fs::read_to_string(&exe).unwrap().contains("1.0.1"));

        // Binario buono: sostituito, nessun file accessorio rimasto.
        let good = script(&dir, "nuovo", "echo 'OxiPad 1.0.2 (abc)'");
        install(&good, &exe, "v1.0.2").unwrap();
        assert!(fs::read_to_string(&exe).unwrap().contains("1.0.2"));
        let mut left: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            vec!["oxipad".to_string()],
            "niente .bak/.new/download"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn writable_check_names_the_directory() {
        let dir = std::env::temp_dir();
        assert!(check_writable(&dir.join("oxipad")).is_ok());
        #[cfg(unix)]
        {
            let error = check_writable(Path::new("/proc/oxipad")).unwrap_err();
            assert!(error.starts_with("/proc non è scrivibile"), "{error}");
        }
    }
}

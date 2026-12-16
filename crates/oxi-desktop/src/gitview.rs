//! Git per la vista: marcatori del gutter e blame per riga.
//!
//! Le funzioni di parsing sono pure e testabili; [`inspect`] esegue `git`
//! una volta per documento e lascia vuoto il risultato fuori da un
//! repository o quando git non è installato (la vista resta utilizzabile).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use oxi_editor::GitMarks;

/// Info blame completa per riga: autore, commit breve, data, oggetto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BlameInfo {
    pub author: String,
    pub sha: String,
    pub time: i64,
    pub summary: String,
}

/// Marcatori e (opzionale) autore per riga di un file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitSnapshot {
    pub marks: GitMarks,
    pub blame: BTreeMap<u64, String>,
    pub blame_info: BTreeMap<u64, BlameInfo>,
}

/// `git diff --unified=0` → righe aggiunte/modificate/cancellate (0-based).
///
/// Le cancellazioni sono associate alla riga del nuovo file in cui il blocco
/// manca, come fall'upstream con `pending_del`.
pub fn parse_diff(diff: &str) -> GitMarks {
    let mut marks = GitMarks::default();
    let mut current_new = 0_u64;
    let mut pending_del: Vec<u64> = Vec::new();
    let flush = |marks: &mut GitMarks, pending_del: &mut Vec<u64>| {
        for line in pending_del.drain(..) {
            marks.deleted.insert(line);
        }
    };
    for line in diff.lines() {
        if line.starts_with("@@") {
            flush(&mut marks, &mut pending_del);
            if let Some(rest) = line.split(" +").nth(1) {
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(start) = digits.parse::<u64>() {
                    current_new = start.saturating_sub(1);
                }
            }
        } else if line.starts_with("+++") || line.starts_with("---") {
            continue;
        } else if line.starts_with('+') {
            if pending_del.pop().is_some() {
                marks.modified.insert(current_new);
            } else {
                marks.added.insert(current_new);
            }
            current_new += 1;
        } else if line.starts_with('-') {
            pending_del.push(current_new);
        } else {
            flush(&mut marks, &mut pending_del);
            current_new += 1;
        }
    }
    flush(&mut marks, &mut pending_del);
    marks
}

/// `git blame --line-porcelain` → info completa per riga (0-based).
pub fn parse_blame_full(output: &str) -> BTreeMap<u64, BlameInfo> {
    let mut infos = BTreeMap::new();
    let mut current = BlameInfo::default();
    let mut line = 0_u64;
    for raw in output.lines() {
        if raw.starts_with('\t') {
            infos.insert(line, current.clone());
            line += 1;
        } else if raw.len() > 40
            && raw.as_bytes()[40] == b' '
            && raw[..40].bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            current = BlameInfo {
                sha: raw[..40].to_string(),
                ..BlameInfo::default()
            };
        } else if let Some(value) = raw.strip_prefix("author ") {
            current.author = value.to_string();
        } else if let Some(value) = raw.strip_prefix("author-time ") {
            current.time = value.trim().parse().unwrap_or(0);
        } else if let Some(value) = raw.strip_prefix("summary ") {
            current.summary = value.to_string();
        }
    }
    infos
}

/// `git blame --line-porcelain` → autore per riga (0-based).
pub fn parse_blame(output: &str) -> BTreeMap<u64, String> {
    let mut authors = BTreeMap::new();
    let mut author = String::new();
    let mut line = 0_u64;
    for raw in output.lines() {
        if raw.starts_with('\t') {
            authors.insert(line, author.clone());
            line += 1;
        } else if let Some(value) = raw.strip_prefix("author ") {
            author = value.to_string();
        } else if raw.len() > 40
            && raw.as_bytes()[40] == b' '
            && raw[..40].bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            // Inizio di un nuovo blocco: l'autore non è ereditato.
            author.clear();
        }
    }
    authors
}

/// Voce di `git status --porcelain` (v1): `staged` è X (indice),
/// `unstaged` è Y (working tree); `??` in entrambi = file non tracciato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoEntry {
    pub path: String,
    /// Nome originale in caso di rinominazione/copia (`R`/`C` in X).
    pub orig_path: Option<String>,
    pub staged: char,
    pub unstaged: char,
}

impl RepoEntry {
    pub fn is_untracked(&self) -> bool {
        self.staged == '?' && self.unstaged == '?'
    }
}

/// `git status --porcelain` → voci. Gestisce rinominazioni
/// (`R  vecchio -> nuovo`), nomi quotati da git (`"file con spazi.txt"`)
/// e nomi non quotati contenenti spazi. Righe vuote/malformate: saltate.
pub fn parse_status_porcelain(output: &str) -> Vec<RepoEntry> {
    let mut entries = Vec::new();
    for line in output.lines() {
        let mut chars = line.chars();
        let (Some(x), Some(y)) = (chars.next(), chars.next()) else {
            continue;
        };
        let Some(rest) = line.get(3..) else { continue };
        if x == ' ' && y == ' ' && rest.trim().is_empty() {
            continue;
        }
        let (orig_path, path) = if x == 'R' || x == 'C' {
            match split_rename(rest) {
                Some((old, new)) => (Some(unquote_path(&old)), unquote_path(&new)),
                None => (None, unquote_path(rest)),
            }
        } else {
            (None, unquote_path(rest))
        };
        if path.is_empty() {
            continue;
        }
        entries.push(RepoEntry {
            path,
            orig_path,
            staged: x,
            unstaged: y,
        });
    }
    entries
}

/// Divide `vecchio -> nuovo` rispettando i nomi quotati da git:
/// `"vecchio nome" -> "nuovo nome"` oppure `vecchio -> nuovo`.
fn split_rename(rest: &str) -> Option<(String, String)> {
    if rest.starts_with('"') {
        // Primo token quotato: cerca la chiusura non escapata.
        let mut escaped = false;
        for (index, ch) in rest.char_indices().skip(1) {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                let old = &rest[..=index];
                let new = rest[index + 1..].strip_prefix(" -> ")?;
                return Some((old.to_string(), new.to_string()));
            }
        }
        None
    } else {
        let (old, new) = rest.split_once(" -> ")?;
        Some((old.to_string(), new.to_string()))
    }
}

/// Rimuove le virgolette C-style di git (`"file \"x\".txt"`, ottali `\303\251`).
fn unquote_path(raw: &str) -> String {
    let Some(inner) = raw
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    else {
        return raw.to_string();
    };
    let bytes = inner.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 1 < bytes.len() {
            let next = bytes[index + 1];
            // Ottale a tre cifre (prodotto da git per i byte non ASCII).
            if index + 3 < bytes.len()
                && (b'0'..=b'7').contains(&bytes[index + 1])
                && (b'0'..=b'7').contains(&bytes[index + 2])
                && (b'0'..=b'7').contains(&bytes[index + 3])
            {
                let value = (bytes[index + 1] - b'0') as u32 * 64
                    + (bytes[index + 2] - b'0') as u32 * 8
                    + (bytes[index + 3] - b'0') as u32;
                out.push(value as u8);
                index += 4;
                continue;
            }
            out.push(match next {
                b'n' => b'\n',
                b't' => b'\t',
                other => other,
            });
            index += 2;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn code_label(code: char) -> Option<&'static str> {
    match code {
        'M' => Some("modificato"),
        'A' => Some("aggiunto"),
        'D' => Some("eliminato"),
        'R' => Some("rinominato"),
        'C' => Some("copiato"),
        'U' => Some("conflitto"),
        '?' => Some("non tracciato"),
        _ => None,
    }
}

/// Resoconto testuale dello stato del repository (una voce per riga).
pub fn format_repo_status(entries: &[RepoEntry]) -> String {
    if entries.is_empty() {
        return "Repository Git pulito: nessuna modifica.".to_string();
    }
    let mut text = format!(
        "Stato Git ({} {}):\n",
        entries.len(),
        if entries.len() == 1 { "voce" } else { "voci" }
    );
    for entry in entries {
        let mut details = Vec::new();
        if entry.is_untracked() {
            details.push("non tracciato".to_string());
        } else {
            if let Some(label) = code_label(entry.staged) {
                details.push(format!("staged: {label}"));
            }
            if let Some(label) = code_label(entry.unstaged) {
                details.push(format!("worktree: {label}"));
            }
        }
        let name = match &entry.orig_path {
            Some(orig) => format!("{orig} -> {}", entry.path),
            None => entry.path.clone(),
        };
        text.push_str(&format!(
            "{}{} {} ({})\n",
            entry.staged,
            entry.unstaged,
            name,
            details.join(", ")
        ));
    }
    text.trim_end().to_string()
}

/// Voci di `git status --porcelain` per la directory data.
/// `None` fuori da un repository o con git assente/fallito.
pub fn repo_entries(directory: &Path) -> Option<Vec<RepoEntry>> {
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(directory)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| parse_status_porcelain(&String::from_utf8_lossy(&output.stdout)))
}

/// Resoconto Git per il pannello informativo: stato del repository del
/// file (o della directory) indicata; messaggio esplicito fuori repo.
pub fn status_report(path: &Path) -> String {
    let directory = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent()
            .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
    };
    match repo_entries(&directory) {
        Some(entries) => format_repo_status(&entries),
        None => format!(
            "Nessun repository Git per {} (git assente o directory fuori da un repository).",
            directory.display()
        ),
    }
}

/// Interroga git sul file: diff rispetto a HEAD e, se richiesto, blame.
/// Errori, file fuori da un repository o git assente danno un risultato vuoto.
pub fn inspect(path: &Path, with_blame: bool) -> GitSnapshot {
    let Some(directory) = path.parent() else {
        return GitSnapshot::default();
    };
    // `git diff HEAD -- <file non tracciato>` è vuoto per definizione:
    // senza questo controllo un file nuovo sembrava "pulito". Per gli
    // untracked il diff contro /dev/null marca tutte le righe come aggiunte.
    let untracked = run_git(directory, &["status", "--porcelain", "--"], path)
        .as_deref()
        .is_some_and(|out| {
            parse_status_porcelain(out)
                .iter()
                .any(RepoEntry::is_untracked)
        });
    let diff = if untracked {
        run_git(
            directory,
            &[
                "diff",
                "--no-index",
                "--unified=0",
                "--no-color",
                "--",
                "/dev/null",
            ],
            path,
        )
    } else {
        // Senza alcun commit HEAD non esiste: `diff HEAD` esce con 128 e
        // run_git dà None; ricadi sul diff dell'indice (file staged nuovi).
        run_git(
            directory,
            &["diff", "--unified=0", "--no-color", "HEAD", "--"],
            path,
        )
        .or_else(|| {
            run_git(
                directory,
                &["diff", "--cached", "--unified=0", "--no-color", "--"],
                path,
            )
        })
    };
    let mut snapshot = GitSnapshot {
        marks: diff.as_deref().map_or_else(GitMarks::default, parse_diff),
        blame: BTreeMap::new(),
        blame_info: BTreeMap::new(),
    };
    if with_blame
        && let Some(output) = run_git(directory, &["blame", "--line-porcelain", "--"], path)
    {
        snapshot.blame = parse_blame(&output);
        snapshot.blame_info = parse_blame_full(&output);
    }
    snapshot
}

/// Radice del repository contenente `directory` (`rev-parse --show-toplevel`).
pub fn repo_root(directory: &Path) -> Option<std::path::PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(directory)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then(|| std::path::PathBuf::from(text))
}

/// Esegue un comando git nella root; `Ok(stdout)` solo a successo,
/// altrimenti `Err` con stderr/i codici essenziali per la status bar.
fn git_ok(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| format!("git non disponibile: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stderr = stderr.trim();
    if output.status.success() {
        Ok(stdout)
    } else if stderr.is_empty() {
        Err(format!(
            "git {} uscito con {}",
            args.join(" "),
            output.status
        ))
    } else {
        Err(stderr.lines().next().unwrap_or_default().to_string())
    }
}

/// Branch corrente (`branch --show-current`); in HEAD detached, `HEAD:<sha7>`.
pub fn current_branch(root: &Path) -> Option<String> {
    let name = git_ok(root, &["branch", "--show-current"]).ok()?;
    let name = name.trim().to_string();
    if !name.is_empty() {
        return Some(name);
    }
    let sha = git_ok(root, &["rev-parse", "--short", "HEAD"]).ok()?;
    let sha = sha.trim().to_string();
    (!sha.is_empty()).then(|| format!("HEAD:{sha}"))
}

/// Elenco delle branche locali (`git branch --format=…`), ordinato.
pub fn local_branches(root: &Path) -> Vec<String> {
    match git_ok(root, &["branch", "--format=%(refname:short)"]) {
        Ok(out) => out
            .lines()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// True se ci sono modifiche staged o nel working tree (non conta gli
/// untracked: checkout con untracked è sicuro salvo conflitti di percorso).
pub fn is_dirty(entries: &[RepoEntry]) -> bool {
    entries
        .iter()
        .any(|e| (e.staged != ' ' && !e.is_untracked()) || e.unstaged != ' ')
}

/// Stage (`git add -- <rel>`) o unstage (`git reset -q -- <rel>`).
pub fn stage_path(root: &Path, relative: &Path, stage: bool) -> Result<(), String> {
    let rel = relative.to_string_lossy();
    if stage {
        git_ok(root, &["add", "--", &rel])?;
    } else {
        git_ok(root, &["reset", "-q", "--", &rel])?;
    }
    Ok(())
}

/// Prepara tutte le modifiche (`git add -A`).
pub fn stage_all(root: &Path) -> Result<String, String> {
    git_ok(root, &["add", "-A"])
}

/// Commit di tutto ciò che è in stage (solo test: il pannello usa
/// [`commit_files`]).
#[cfg(test)]
fn commit(root: &Path, message: &str) -> Result<String, String> {
    git_ok(root, &["commit", "-m", message])
}

/// Push della branca corrente (`git push`).
pub fn push(root: &Path) -> Result<String, String> {
    git_ok(root, &["push"])
}

/// Pull della branca corrente (`git pull`).
pub fn pull(root: &Path) -> Result<String, String> {
    git_ok(root, &["pull"])
}

/// Aggiorna i riferimenti remoti (`git fetch --prune`).
pub fn fetch(root: &Path) -> Result<String, String> {
    git_ok(root, &["fetch", "--prune"])
}

/// Salva le modifiche in uno stash (`git stash push -u`).
pub fn stash(root: &Path) -> Result<String, String> {
    git_ok(root, &["stash", "push", "-u", "-m", "OxiPad"])
}

/// Ripristina lo stash più recente (`git stash pop`).
pub fn stash_pop(root: &Path) -> Result<String, String> {
    git_ok(root, &["stash", "pop"])
}

/// Checkout di una branca esistente, con guardia sull'albero sporco.
pub fn checkout_branch(root: &Path, branch: &str) -> Result<(), String> {
    let entries = repo_entries(root).unwrap_or_default();
    if is_dirty(&entries) {
        return Err("Albero con modifiche non salvate: niente checkout".to_string());
    }
    git_ok(root, &["checkout", branch])?;
    Ok(())
}

/// Crea e passa a una nuova branca (`git checkout -b`), stessa guardia.
pub fn create_branch(root: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.contains(char::is_whitespace) {
        return Err("Nome branca non valido".to_string());
    }
    let entries = repo_entries(root).unwrap_or_default();
    if is_dirty(&entries) {
        return Err("Albero con modifiche non salvate: niente nuova branca".to_string());
    }
    git_ok(root, &["checkout", "-b", name])?;
    Ok(())
}

/// Voce del log (`git log`), come la tabella Hash/Data/Autore/Messaggio
/// dell'upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub hash: String,
    pub short: String,
    pub date: String,
    pub author: String,
    pub message: String,
}

/// Ultimi `count` commit.
pub fn log(root: &Path, count: usize) -> Result<Vec<LogEntry>, String> {
    let count = format!("-{count}");
    let output = git_ok(
        root,
        &[
            "log",
            &count,
            "--date=format:%Y-%m-%d %H:%M",
            "--pretty=format:%H%x1f%h%x1f%ad%x1f%an%x1f%s",
        ],
    )?;
    Ok(parse_log(&output))
}

pub fn parse_log(output: &str) -> Vec<LogEntry> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\u{1f}');
            Some(LogEntry {
                hash: parts.next()?.to_string(),
                short: parts.next()?.to_string(),
                date: parts.next()?.to_string(),
                author: parts.next()?.to_string(),
                message: parts.next().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Dettaglio di un commit (`git show --stat`).
pub fn show(root: &Path, hash: &str) -> Result<String, String> {
    git_ok(root, &["show", "--stat", "--format=fuller", hash])
}

/// Diff di un file o del repository, del worktree o dello stage.
pub fn diff(root: &Path, path: Option<&str>, staged: bool) -> Result<String, String> {
    let mut args = vec!["diff"];
    if staged {
        args.push("--cached");
    }
    if let Some(path) = path {
        args.push("--");
        args.push(path);
    }
    git_ok(root, &args)
}

/// File diversi dal remoto (`@{upstream}`, ref locale: niente rete) o, senza
/// upstream, da HEAD. I non tracciati non ci sono.
pub fn changed_files_vs_remote(root: &Path) -> Vec<String> {
    git_ok(root, &["diff", "--name-only", "@{upstream}"])
        .or_else(|_| git_ok(root, &["diff", "--name-only", "HEAD"]))
        .map(|out| {
            out.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Svuota lo stage (`git reset -q`).
pub fn unstage_all(root: &Path) -> Result<String, String> {
    git_ok(root, &["reset", "-q"])
}

/// Annulla le modifiche di un file tracciato (`git checkout -- file`).
pub fn discard_file(root: &Path, path: &str) -> Result<String, String> {
    git_ok(root, &["checkout", "--", path])
}

/// Commit dei soli file scelti: i non tracciati scelti vanno prima
/// aggiunti, poi `git commit -m msg -- file…` (pathspec: gli altri file in
/// stage restano fuori, come nell'upstream).
pub fn commit_files(root: &Path, message: &str, files: &[String]) -> Result<String, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("Messaggio di commit vuoto".to_string());
    }
    if files.is_empty() {
        return Err("Seleziona almeno un file da includere nel commit.".to_string());
    }
    let untracked: Vec<String> = repo_entries(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| entry.is_untracked() && files.contains(&entry.path))
        .map(|entry| entry.path)
        .collect();
    if !untracked.is_empty() {
        let mut args = vec!["add", "--"];
        args.extend(untracked.iter().map(String::as_str));
        git_ok(root, &args)?;
    }
    let mut args = vec!["commit", "-m", message, "--"];
    args.extend(files.iter().map(String::as_str));
    git_ok(root, &args)
}

/// Valore di configurazione del repository (`git config key`).
pub fn config_get(root: &Path, key: &str) -> String {
    git_ok(root, &["config", key])
        .map(|value| value.trim().to_string())
        .unwrap_or_default()
}

/// Imposta un valore di configurazione locale (`git config key value`).
pub fn config_set(root: &Path, key: &str, value: &str) -> Result<String, String> {
    git_ok(root, &["config", key, value])
}

/// Configurazione locale (`git config --local --list`).
pub fn local_config(root: &Path) -> String {
    git_ok(root, &["config", "--local", "--list"]).unwrap_or_default()
}

/// URL del remoto `origin`.
pub fn origin_url(root: &Path) -> Option<String> {
    git_ok(root, &["remote", "get-url", "origin"])
        .ok()
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty())
}

/// Pagina web del file sul remoto GitHub/GitLab (come l'upstream: SSH
/// `git@host:path` diventa `https://host/path`, poi `/blob/<branch>/<file>`).
pub fn web_url(remote: &str, branch: &str, file: &str) -> Option<String> {
    let remote = remote.trim();
    let base = if let Some(rest) = remote.strip_prefix("git@") {
        let (host, path) = rest.split_once(':')?;
        format!("https://{host}/{path}")
    } else if remote.starts_with("https://") {
        remote.to_string()
    } else {
        return None;
    };
    let base = base.strip_suffix(".git").unwrap_or(&base);
    Some(format!("{base}/blob/{branch}/{file}"))
}

/// Limite per i comandi git del margine: un repository enorme, un lock o
/// un hook bloccato non devono tenere occupato il worker per sempre.
const GIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

fn run_git(directory: &Path, args: &[&str], path: &Path) -> Option<String> {
    let mut argv: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    argv.push(path.to_string_lossy().into_owned());
    let output = oxi_build::process::run("git", &argv, Some(directory), GIT_TIMEOUT).ok()?;
    (!output.timed_out && matches!(output.status, Some(0 | 1))).then_some(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxi_editor::GitMarkKind;
    use std::fs;

    #[test]
    fn diff_marks_added_modified_deleted() {
        let diff = "\
diff --git a/x.txt b/x.txt
--- a/x.txt
+++ b/x.txt
@@ -1,0 +1,2 @@
+nuova
+nuova2
@@ -4,2 +6,1 @@
-modificata
+modificata2
@@ -9,1 +9,0 @@
-rimossa
";
        let marks = parse_diff(diff);
        assert!(marks.added.contains(&0));
        assert!(marks.added.contains(&1));
        assert!(marks.modified.contains(&5));
        assert!(marks.deleted.contains(&8));
        assert!(!marks.added.contains(&5));
    }

    #[test]
    fn diff_without_changes_is_empty() {
        assert!(parse_diff("").is_empty());
        assert!(parse_diff("diff --git a/x b/x\n--- a/x\n+++ b/x\n").is_empty());
    }

    #[test]
    fn blame_reads_author_per_line() {
        let output = "\
1111111111111111111111111111111111111111 1 1 1
author Ada
author-mail <ada@example.com>
summary prima
filename x.txt
\tuno
2222222222222222222222222222222222222222 2 2 1
author Bob
author-mail <bob@example.com>
summary seconda
filename x.txt
\tdue
";
        let authors = parse_blame(output);
        assert_eq!(authors.get(&0).map(String::as_str), Some("Ada"));
        assert_eq!(authors.get(&1).map(String::as_str), Some("Bob"));
    }

    #[test]
    fn kind_prefers_the_strongest_marker() {
        let mut marks = GitMarks::default();
        marks.added.insert(1);
        marks.modified.insert(1);
        marks.deleted.insert(1);
        assert_eq!(marks.kind(1), Some(GitMarkKind::Deleted));
    }

    #[test]
    fn file_outside_a_repository_has_no_marks() {
        let dir = std::env::temp_dir().join(format!("oxi-gitview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("fuori.txt");
        std::fs::write(&file, "ciao\n").unwrap();
        let snapshot = inspect(&file, true);
        assert!(snapshot.marks.is_empty());
        assert!(snapshot.blame.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn porcelain_modified_staged_and_both() {
        let entries = parse_status_porcelain(" M tracked.txt\nM  staged.txt\nMM entrambi.txt\n");
        assert_eq!(entries.len(), 3);
        assert_eq!((entries[0].staged, entries[0].unstaged), (' ', 'M'));
        assert_eq!(entries[0].path, "tracked.txt");
        assert!(!entries[0].is_untracked());
        assert_eq!((entries[1].staged, entries[1].unstaged), ('M', ' '));
        assert_eq!(entries[1].path, "staged.txt");
        assert_eq!((entries[2].staged, entries[2].unstaged), ('M', 'M'));
    }

    #[test]
    fn porcelain_untracked_added_and_spaces() {
        let entries = parse_status_porcelain(
            "?? untracked.txt\nA  nuovo.txt\n?? \"file con spazi.txt\"\n?? nome con spazi nudo.txt\n",
        );
        assert_eq!(entries.len(), 4);
        assert!(entries[0].is_untracked());
        assert_eq!(entries[0].path, "untracked.txt");
        assert_eq!((entries[1].staged, entries[1].unstaged), ('A', ' '));
        assert_eq!(entries[2].path, "file con spazi.txt");
        assert_eq!(entries[3].path, "nome con spazi nudo.txt");
    }

    #[test]
    fn porcelain_rename_plain_and_quoted() {
        let entries = parse_status_porcelain(
            "R  vecchio.txt -> nuovo.txt\nR  \"vecchio nome.txt\" -> \"nuovo nome.txt\"\n",
        );
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].orig_path.as_deref(), Some("vecchio.txt"));
        assert_eq!(entries[0].path, "nuovo.txt");
        assert_eq!(entries[1].orig_path.as_deref(), Some("vecchio nome.txt"));
        assert_eq!(entries[1].path, "nuovo nome.txt");
    }

    #[test]
    fn porcelain_empty_and_garbage_are_skipped() {
        assert!(parse_status_porcelain("").is_empty());
        assert!(parse_status_porcelain("\n\n").is_empty());
        let entries = parse_status_porcelain("x\n M ok.txt\n");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "ok.txt");
    }

    #[test]
    fn repo_status_report_lists_each_state() {
        let entries = vec![
            RepoEntry {
                path: "tracked.txt".into(),
                orig_path: None,
                staged: ' ',
                unstaged: 'M',
            },
            RepoEntry {
                path: "staged.txt".into(),
                orig_path: None,
                staged: 'M',
                unstaged: ' ',
            },
            RepoEntry {
                path: "untracked.txt".into(),
                orig_path: None,
                staged: '?',
                unstaged: '?',
            },
            RepoEntry {
                path: "nuovo.txt".into(),
                orig_path: Some("vecchio.txt".into()),
                staged: 'R',
                unstaged: ' ',
            },
        ];
        let report = format_repo_status(&entries);
        assert!(report.contains("4 voci"), "{report}");
        assert!(report.contains("tracked.txt"), "{report}");
        assert!(report.contains("worktree: modificato"), "{report}");
        assert!(report.contains("staged: modificato"), "{report}");
        assert!(report.contains("non tracciato"), "{report}");
        assert!(report.contains("vecchio.txt -> nuovo.txt"), "{report}");
        assert_eq!(
            format_repo_status(&[]),
            "Repository Git pulito: nessuna modifica."
        );
    }

    #[test]
    fn inspect_marks_untracked_and_staged_without_head() {
        fn git(dir: &Path, args: &[&str]) -> bool {
            Command::new("git")
                .args(args)
                .current_dir(dir)
                .status()
                .is_ok_and(|s| s.success())
        }
        let dir = std::env::temp_dir().join(format!("oxi-gitview-repo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        if !git(&dir, &["init", "-q"]) {
            let _ = std::fs::remove_dir_all(&dir);
            return; // git assente: gli altri test coprono il parsing puro
        }
        // Nessun commit: HEAD non esiste (diff HEAD fallisce, exit 128).
        let untracked = dir.join("nuovo.txt");
        std::fs::write(&untracked, "uno\ndue\n").unwrap();
        let staged = dir.join("staged.txt");
        std::fs::write(&staged, "in indice\n").unwrap();
        assert!(git(&dir, &["add", "staged.txt"]));
        let entries = repo_entries(&dir).expect("repository appena inizializzato");
        assert!(
            entries
                .iter()
                .any(|e| e.is_untracked() && e.path == "nuovo.txt"),
            "{entries:?}"
        );
        assert!(
            entries
                .iter()
                .any(|e| e.staged == 'A' && e.path == "staged.txt"),
            "{entries:?}"
        );
        assert!(inspect(&untracked, false).marks.added.contains(&0));
        assert!(inspect(&untracked, false).marks.added.contains(&1));
        assert!(inspect(&staged, false).marks.added.contains(&0));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn blame_full_reads_sha_time_summary() {
        let output = "\
1111111111111111111111111111111111111111 1 1 1
author Ada
author-time 1700000000
summary prima modifica
filename x.txt
\tuno
";
        let infos = parse_blame_full(output);
        let info = infos.get(&0).expect("riga 0");
        assert_eq!(info.author, "Ada");
        assert_eq!(info.sha, "1111111111111111111111111111111111111111");
        assert_eq!(info.time, 1_700_000_000);
        assert_eq!(info.summary, "prima modifica");
    }

    #[test]
    fn stage_unstage_and_branch_checkout() {
        fn git(dir: &Path, args: &[&str]) -> bool {
            Command::new("git")
                .args(args)
                .current_dir(dir)
                .env("GIT_AUTHOR_NAME", "Test")
                .env("GIT_AUTHOR_EMAIL", "test@example.com")
                .env("GIT_COMMITTER_NAME", "Test")
                .env("GIT_COMMITTER_EMAIL", "test@example.com")
                .status()
                .is_ok_and(|s| s.success())
        }
        let dir = std::env::temp_dir().join(format!("oxi-gitview-stage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        if !git(&dir, &["init", "-q"]) {
            let _ = fs::remove_dir_all(dir);
            return;
        }
        let file = dir.join("a.txt");
        fs::write(&file, "uno\n").unwrap();
        assert!(git(&dir, &["add", "a.txt"]));
        assert!(git(&dir, &["commit", "-qm", "iniziale"]));
        fs::write(&file, "due\n").unwrap();
        assert!(is_dirty(&repo_entries(&dir).unwrap()));
        assert!(checkout_branch(&dir, "trunk").is_err());
        stage_path(&dir, Path::new("a.txt"), true).unwrap();
        let entries = repo_entries(&dir).unwrap();
        assert!(entries.iter().any(|e| e.staged == 'M' && e.unstaged == ' '));
        stage_path(&dir, Path::new("a.txt"), false).unwrap();
        let entries = repo_entries(&dir).unwrap();
        assert!(entries.iter().any(|e| e.staged == ' ' && e.unstaged == 'M'));
        fs::write(&file, "uno\n").unwrap();
        create_branch(&dir, "feature-x").unwrap();
        assert_eq!(current_branch(&dir).as_deref(), Some("feature-x"));
        assert!(local_branches(&dir).iter().any(|b| b == "feature-x"));
        checkout_branch(&dir, "feature-x").unwrap();
        let _ = fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod action_tests {
    use super::*;

    #[test]
    fn pushes_and_pulls_through_a_local_bare_remote() {
        let base = std::env::temp_dir().join(format!("oxipad-git-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let remote = base.join("remote.git");
        std::fs::create_dir_all(&remote).unwrap();
        git_ok(&remote, &["init", "--bare", "-q"]).unwrap();
        let work = base.join("work");
        std::fs::create_dir_all(&work).unwrap();
        git_ok(&work, &["init", "-q"]).unwrap();
        git_ok(&work, &["config", "user.email", "test@example.invalid"]).unwrap();
        git_ok(&work, &["config", "user.name", "OxiPad Test"]).unwrap();
        std::fs::write(work.join("nota.txt"), "prima\n").unwrap();
        stage_all(&work).unwrap();
        commit(&work, "primo").unwrap();
        git_ok(
            &work,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        )
        .unwrap();
        git_ok(&work, &["push", "-u", "origin", "HEAD"]).unwrap();
        assert_eq!(
            git_ok(&remote, &["log", "-1", "--pretty=%s"])
                .unwrap()
                .trim(),
            "primo"
        );
        // Un secondo commit usa push() senza argomenti (upstream già impostato).
        std::fs::write(work.join("nota.txt"), "seconda\n").unwrap();
        stage_all(&work).unwrap();
        commit(&work, "secondo").unwrap();
        push(&work).unwrap();
        assert_eq!(
            git_ok(&remote, &["log", "-1", "--pretty=%s"])
                .unwrap()
                .trim(),
            "secondo"
        );
        // Clone separato: pull() porta il nuovo commit nel clone.
        git_ok(&base, &["clone", remote.to_str().unwrap(), "clone"]).unwrap();
        let clone = base.join("clone");
        git_ok(&clone, &["config", "user.email", "test@example.invalid"]).unwrap();
        git_ok(&clone, &["config", "user.name", "OxiPad Test"]).unwrap();
        std::fs::write(work.join("nota.txt"), "terza\n").unwrap();
        stage_all(&work).unwrap();
        commit(&work, "terzo").unwrap();
        push(&work).unwrap();
        pull(&clone).unwrap();
        assert_eq!(
            std::fs::read_to_string(clone.join("nota.txt")).unwrap(),
            "terza\n"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn stages_and_commits_in_a_temporary_repository() {
        let dir = std::env::temp_dir().join(format!("oxipad-git-actions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git_ok(&dir, &["init", "-q"]).unwrap();
        git_ok(&dir, &["config", "user.email", "test@example.invalid"]).unwrap();
        git_ok(&dir, &["config", "user.name", "OxiPad Test"]).unwrap();
        std::fs::write(dir.join("nota.txt"), "ciao\n").unwrap();
        stage_all(&dir).unwrap();
        let output = commit_files(&dir, "primo commit", &["nota.txt".to_string()]).unwrap();
        assert!(output.contains("primo commit"), "{output}");
        let log = git_ok(&dir, &["log", "-1", "--pretty=%s"]).unwrap();
        assert_eq!(log.trim(), "primo commit");
        std::fs::write(dir.join("nota.txt"), "ciao di nuovo\n").unwrap();
        stage_all(&dir).unwrap();
        let diff = git_ok(&dir, &["diff", "--cached", "--name-only"]).unwrap();
        assert!(diff.contains("nota.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

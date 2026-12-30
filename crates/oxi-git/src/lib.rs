//! Git per la vista: marcatori del gutter e blame per riga.
//!
//! Le funzioni di parsing sono pure e testabili; [`inspect`] esegue `git`
//! una volta per documento e lascia vuoto il risultato fuori da un
//! repository o quando git non è installato (la vista resta utilizzabile).

pub mod hunks;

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
    /// URL del remoto `origin`, se il file è in un repository.
    pub remote: Option<String>,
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
    // Le intestazioni `+++`/`---` esistono solo prima del primo `@@` di un
    // file: dentro un blocco la riga `+++x` è l'aggiunta di `++x` e `---x`
    // una cancellazione di `--x`.
    let mut in_hunk = false;
    for line in diff.lines() {
        if line.starts_with("diff --git") {
            flush(&mut marks, &mut pending_del);
            in_hunk = false;
        } else if line.starts_with("@@") {
            flush(&mut marks, &mut pending_del);
            in_hunk = true;
            if let Some(rest) = line.split(" +").nth(1) {
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(start) = digits.parse::<u64>() {
                    current_new = start.saturating_sub(1);
                }
            }
        } else if !in_hunk && (line.starts_with("+++") || line.starts_with("---")) {
            continue;
        } else if line.starts_with('\\') {
            // `\ No newline at end of file` non è una riga del file.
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
            // Stessi escape C di `quote_c_style` di Git.
            out.push(match next {
                b'a' => 0x07,
                b'b' => 0x08,
                b't' => b'\t',
                b'n' => b'\n',
                b'v' => 0x0b,
                b'f' => 0x0c,
                b'r' => b'\r',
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
        remote: repo_root(directory).and_then(|root| origin_url(&root)),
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

/// Come [`git_ok`], ma l'errore riporta anche le righe utili di stdout
/// (merge e rebase scrivono i `CONFLICT` lì, non su stderr).
fn git_full(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|error| format!("git non disponibile: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut lines: Vec<&str> = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines.truncate(6);
    if lines.is_empty() {
        Err(format!(
            "git {} uscito con {}",
            args.join(" "),
            output.status
        ))
    } else {
        Err(lines.join("\n"))
    }
}

/// Branca con i dati che mostra la vista delle branche (stile IntelliJ).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchInfo {
    /// Nome breve: `main` o `origin/main`.
    pub name: String,
    pub remote: bool,
    pub current: bool,
    /// Branca remota tracciata (solo per le locali), `origin/main`.
    pub upstream: String,
    pub ahead: u32,
    pub behind: u32,
    /// L'upstream non esiste più sul remoto.
    pub gone: bool,
    pub subject: String,
    pub date: String,
}

/// `git for-each-ref` → branche locali e remote (senza `origin/HEAD`).
pub fn parse_branches(output: &str) -> Vec<BranchInfo> {
    let mut list = Vec::new();
    for line in output.lines() {
        let fields: Vec<&str> = line.split('\u{1f}').collect();
        if fields.len() < 7 {
            continue;
        }
        let refname = fields[1];
        if refname.ends_with("/HEAD") {
            continue;
        }
        let remote = refname.starts_with("refs/remotes/");
        let (mut ahead, mut behind, mut gone) = (0, 0, false);
        for part in fields[4].split(',') {
            let part = part.trim();
            if part == "gone" {
                gone = true;
            } else if let Some(n) = part.strip_prefix("ahead ") {
                ahead = n.trim().parse().unwrap_or(0);
            } else if let Some(n) = part.strip_prefix("behind ") {
                behind = n.trim().parse().unwrap_or(0);
            }
        }
        list.push(BranchInfo {
            name: fields[2].to_string(),
            remote,
            current: fields[0].trim() == "*",
            upstream: fields[3].to_string(),
            ahead,
            behind,
            gone,
            subject: fields[5].to_string(),
            date: fields[6].to_string(),
        });
    }
    list
}

/// Branche locali e remote con upstream, ahead/behind e ultimo commit.
pub fn branches_detailed(root: &Path) -> Vec<BranchInfo> {
    let format = "--format=%(HEAD)%1f%(refname)%1f%(refname:short)%1f%(upstream:short)%1f\
                  %(upstream:track,nobracket)%1f%(contents:subject)%1f%(committerdate:relative)";
    git_ok(
        root,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            format,
            "refs/heads",
            "refs/remotes",
        ],
    )
    .map(|out| parse_branches(&out))
    .unwrap_or_default()
}

fn valid_branch_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name.contains(char::is_whitespace) || name.starts_with('-') {
        Err("Nome branca non valido".to_string())
    } else {
        Ok(name)
    }
}

/// Unisce `name` nella branca corrente (`git merge --no-edit`).
pub fn merge_branch(root: &Path, name: &str) -> Result<String, String> {
    let name = valid_branch_name(name)?;
    git_full(root, &["merge", "--no-edit", name])
}

/// Riapplica la branca corrente sopra `onto` (`git rebase`).
pub fn rebase_onto(root: &Path, onto: &str) -> Result<String, String> {
    let onto = valid_branch_name(onto)?;
    git_full(root, &["rebase", onto])
}

/// Elimina una branca locale; mai quella corrente.
pub fn delete_branch(root: &Path, name: &str, force: bool) -> Result<String, String> {
    let name = valid_branch_name(name)?;
    if current_branch(root).as_deref() == Some(name) {
        return Err("Non si può eliminare la branca corrente".to_string());
    }
    git_full(root, &["branch", if force { "-D" } else { "-d" }, name])
}

/// Rinomina una branca locale (`git branch -m`).
pub fn rename_branch(root: &Path, old: &str, new: &str) -> Result<String, String> {
    let old = valid_branch_name(old)?;
    let new = valid_branch_name(new)?;
    git_full(root, &["branch", "-m", old, new])
}

/// Crea una branca locale che traccia `remote_branch` (`origin/x`) e vi passa.
pub fn checkout_remote(root: &Path, remote_branch: &str) -> Result<String, String> {
    let remote_branch = valid_branch_name(remote_branch)?;
    let entries = repo_entries(root).unwrap_or_default();
    if is_dirty(&entries) {
        return Err("Albero con modifiche non salvate: niente checkout".to_string());
    }
    git_full(root, &["checkout", "--track", remote_branch])
}

/// Crea `name` a partire da `start` e vi passa (`git checkout -b name start`).
pub fn new_branch_from(root: &Path, name: &str, start: &str) -> Result<String, String> {
    let name = valid_branch_name(name)?;
    let start = valid_branch_name(start)?;
    let entries = repo_entries(root).unwrap_or_default();
    if is_dirty(&entries) {
        return Err("Albero con modifiche non salvate: niente nuova branca".to_string());
    }
    git_full(root, &["checkout", "-b", name, start])
}

/// Operazione di integrazione lasciata a metà.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Merge,
    Rebase,
}

/// `Some` se c'è un merge o un rebase in corso (da concludere o annullare).
pub fn pending_operation(root: &Path) -> Option<Pending> {
    let exists = |what: &str| {
        git_ok(root, &["rev-parse", "--git-path", what])
            .ok()
            .map(|path| {
                let path = path.trim();
                let full = Path::new(path);
                if full.is_absolute() {
                    full.exists()
                } else {
                    root.join(full).exists()
                }
            })
            .unwrap_or(false)
    };
    if exists("rebase-merge") || exists("rebase-apply") {
        Some(Pending::Rebase)
    } else if exists("MERGE_HEAD") {
        Some(Pending::Merge)
    } else {
        None
    }
}

/// Annulla il merge o il rebase in corso.
pub fn abort_pending(root: &Path) -> Result<String, String> {
    match pending_operation(root) {
        Some(Pending::Merge) => git_full(root, &["merge", "--abort"]),
        Some(Pending::Rebase) => git_full(root, &["rebase", "--abort"]),
        None => Err("Nessun merge o rebase in corso".to_string()),
    }
}

/// Prosegue dopo aver risolto i conflitti: commit del merge o `rebase --continue`.
pub fn continue_pending(root: &Path) -> Result<String, String> {
    match pending_operation(root) {
        Some(Pending::Merge) => git_full(root, &["commit", "--no-edit"]),
        Some(Pending::Rebase) => {
            let output = Command::new("git")
                .args(["rebase", "--continue"])
                .env("GIT_EDITOR", "true")
                .current_dir(root)
                .output()
                .map_err(|error| format!("git non disponibile: {error}"))?;
            let text = String::from_utf8_lossy(&output.stdout).into_owned();
            if output.status.success() {
                Ok(text)
            } else {
                let err = String::from_utf8_lossy(&output.stderr);
                Err(format!("{text}{err}")
                    .lines()
                    .take(6)
                    .collect::<Vec<_>>()
                    .join("\n"))
            }
        }
        None => Err("Nessun merge o rebase in corso".to_string()),
    }
}

/// Voce di `status` in conflitto di merge (`UU`, `AA`, `DD`, `AU`, `UA`, `DU`, `UD`).
pub fn is_conflict(entry: &RepoEntry) -> bool {
    matches!(
        (entry.staged, entry.unstaged),
        ('U', 'U') | ('A', 'A') | ('D', 'D') | ('A', 'U') | ('U', 'A') | ('D', 'U') | ('U', 'D')
    )
}

/// Un blocco `<<<<<<< … ======= … >>>>>>>` di un file in conflitto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictHunk {
    /// Indici di riga (0-based, inclusi) di `<<<<<<<` e `>>>>>>>`.
    pub start: usize,
    pub end: usize,
    pub ours_label: String,
    pub theirs_label: String,
    pub ours: Vec<String>,
    /// Antenato comune (solo con `merge.conflictStyle=diff3`).
    pub base: Vec<String>,
    pub theirs: Vec<String>,
}

/// Come risolvere un blocco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Ours,
    Theirs,
    Both,
}

/// Blocchi di conflitto presenti in `text`, in ordine.
pub fn parse_conflicts(text: &str) -> Vec<ConflictHunk> {
    #[derive(PartialEq)]
    enum Part {
        Ours,
        Base,
        Theirs,
    }
    let mut hunks = Vec::new();
    let mut current: Option<(ConflictHunk, Part)> = None;
    for (index, raw) in text.split_inclusive('\n').enumerate() {
        let line = raw.trim_end_matches(['\n', '\r']);
        match &mut current {
            None => {
                if let Some(label) = line.strip_prefix("<<<<<<<")
                    && (label.is_empty() || label.starts_with(' '))
                {
                    current = Some((
                        ConflictHunk {
                            start: index,
                            end: index,
                            ours_label: label.trim().to_string(),
                            theirs_label: String::new(),
                            ours: Vec::new(),
                            base: Vec::new(),
                            theirs: Vec::new(),
                        },
                        Part::Ours,
                    ));
                }
            }
            Some((hunk, part)) => {
                if line.starts_with("|||||||") && *part == Part::Ours {
                    *part = Part::Base;
                } else if line == "=======" && *part != Part::Theirs {
                    *part = Part::Theirs;
                } else if let Some(label) = line.strip_prefix(">>>>>>>")
                    && *part == Part::Theirs
                    && (label.is_empty() || label.starts_with(' '))
                {
                    hunk.end = index;
                    hunk.theirs_label = label.trim().to_string();
                    hunks.push(hunk.clone());
                    current = None;
                } else {
                    let entry = raw.to_string();
                    match part {
                        Part::Ours => hunk.ours.push(entry),
                        Part::Base => hunk.base.push(entry),
                        Part::Theirs => hunk.theirs.push(entry),
                    }
                }
            }
        }
    }
    hunks
}

/// Sostituisce il blocco `hunk` con la scelta fatta; il resto resta intatto.
pub fn resolve_hunk(text: &str, hunk: &ConflictHunk, choice: Resolution) -> String {
    let replacement: Vec<&String> = match choice {
        Resolution::Ours => hunk.ours.iter().collect(),
        Resolution::Theirs => hunk.theirs.iter().collect(),
        Resolution::Both => hunk.ours.iter().chain(hunk.theirs.iter()).collect(),
    };
    let mut out = String::with_capacity(text.len());
    for (index, raw) in text.split_inclusive('\n').enumerate() {
        if index == hunk.start {
            for line in &replacement {
                out.push_str(line);
            }
            // Un lato senza newline finale non deve incollarsi al seguito.
            if let Some(last) = replacement.last()
                && !last.ends_with('\n')
                && text.split_inclusive('\n').nth(hunk.end + 1).is_some()
            {
                out.push('\n');
            }
        } else if index > hunk.start && index <= hunk.end {
            continue;
        } else {
            out.push_str(raw);
        }
    }
    out
}

/// Risolve tutti i blocchi dallo stesso lato.
pub fn resolve_all(text: &str, choice: Resolution) -> String {
    let mut current = text.to_string();
    // Dal fondo, così gli indici dei blocchi precedenti restano validi.
    for hunk in parse_conflicts(text).iter().rev() {
        current = resolve_hunk(&current, hunk, choice);
    }
    current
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

/// Contesto del repository per l'AI: traccia/upstream, remoti e ultimi commit.
pub fn ai_overview(root: &Path) -> String {
    let mut out = String::new();
    if let Ok(text) = git_ok(
        root,
        &["status", "--short", "--branch", "--untracked-files=no"],
    ) && let Some(line) = text.lines().next()
    {
        out.push_str(&format!("Branca/upstream: {line}\n"));
    }
    if let Ok(text) = git_ok(root, &["remote", "-v"])
        && !text.trim().is_empty()
    {
        out.push_str(&format!("Remoti:\n{}\n", text.trim_end()));
    }
    if let Ok(text) = git_ok(root, &["log", "-8", "--format=%h %s (%an, %ar)"])
        && !text.trim().is_empty()
    {
        out.push_str(&format!("Ultimi commit:\n{}\n", text.trim_end()));
    }
    if let Ok(text) = git_ok(root, &["log", "@{upstream}..HEAD", "--format=%h %s"])
        && !text.trim().is_empty()
    {
        out.push_str(&format!(
            "Commit locali non ancora pubblicati:\n{}\n",
            text.trim_end()
        ));
    }
    out
}

/// Comando git proposto dall'AI, già validato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiCommand {
    /// Argomenti dopo `git` (nessuna shell di mezzo).
    pub args: Vec<String>,
    /// Vero se può modificare il repository: richiede conferma.
    pub write: bool,
    /// Vero se può perdere lavoro (force, reset, clean…).
    pub danger: bool,
    /// Anteprima breve dello stato/diff prima di eseguire (per la conferma).
    pub preview: String,
}

impl AiCommand {
    /// Il comando come lo si scriverebbe nel terminale.
    pub fn line(&self) -> String {
        let quoted: Vec<String> = self
            .args
            .iter()
            .map(|a| {
                if a.is_empty() || a.contains(char::is_whitespace) {
                    format!("\"{}\"", a.replace('"', "\\\""))
                } else {
                    a.clone()
                }
            })
            .collect();
        format!("git {}", quoted.join(" "))
    }
}

/// Righe di comando nei blocchi di codice `git`/`bash`/`sh` di una risposta.
pub fn parse_git_blocks(reply: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lang: Option<String> = None;
    for line in reply.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("```") {
            lang = match lang {
                Some(_) => None,
                None => Some(rest.trim().to_ascii_lowercase()),
            };
            continue;
        }
        let Some(kind) = &lang else { continue };
        if !matches!(kind.as_str(), "git" | "bash" | "sh" | "shell" | "console") {
            continue;
        }
        let command = trimmed.strip_prefix("$ ").unwrap_or(trimmed).trim();
        if command.is_empty() || command.starts_with('#') {
            continue;
        }
        let command = match command.strip_prefix("git ") {
            Some(rest) => rest,
            None if kind == "git" => command,
            None => continue,
        };
        if out.len() < 8 {
            out.push(command.trim().to_string());
        }
    }
    out
}

/// Separa gli argomenti come una shell semplice (apici singoli e doppi).
pub fn split_args(line: &str) -> Result<Vec<String>, String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    in_token = true;
                }
                c if c.is_whitespace() => {
                    if in_token {
                        args.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                }
                ';' | '|' | '&' | '<' | '>' | '`' | '$' => {
                    return Err("un solo comando git per riga, senza pipe o redirezioni".into());
                }
                c => {
                    current.push(c);
                    in_token = true;
                }
            },
        }
    }
    if quote.is_some() {
        return Err("apice non chiuso".into());
    }
    if in_token {
        args.push(current);
    }
    Ok(args)
}

/// Valida un comando dell'AI e dice se è di sola lettura, se scrive o se è rifiutato.
pub fn classify_ai_command(line: &str) -> Result<AiCommand, String> {
    let args = split_args(line)?;
    let Some(sub) = args.first().map(String::as_str) else {
        return Err("comando vuoto".into());
    };
    if sub.starts_with('-') {
        return Err("opzioni globali (-c, -C, --git-dir…) non ammesse".into());
    }
    let rest = &args[1..];
    let has = |names: &[&str]| {
        rest.iter().any(|a| {
            names
                .iter()
                .any(|n| a == n || (n.starts_with("--") && a.starts_with(&format!("{n}="))))
        })
    };
    if has(&[
        "--output",
        "--upload-pack",
        "--receive-pack",
        "--exec",
        "--open-files-in-pager",
        "--interactive",
        "--ext-diff",
        "--textconv",
    ]) {
        return Err("opzione non ammessa (scrive file, esegue programmi o è interattiva)".into());
    }
    let only = |allowed: &[&str]| rest.iter().all(|a| allowed.contains(&a.as_str()));
    let (write, mut danger) = match sub {
        "status" | "log" | "show" | "diff" | "ls-files" | "ls-tree" | "rev-parse" | "rev-list"
        | "blame" | "cat-file" | "check-ignore" | "describe" | "shortlog" | "merge-base"
        | "grep" | "name-rev" | "show-ref" | "ls-remote" | "diff-tree" | "diff-index"
        | "for-each-ref" | "count-objects" | "whatchanged" | "var" => (false, false),
        "reflog" => (
            rest.iter()
                .any(|a| matches!(a.as_str(), "expire" | "delete")),
            false,
        ),
        "branch" => (
            !(rest.is_empty()
                || only(&[
                    "-a",
                    "-r",
                    "-v",
                    "-vv",
                    "--list",
                    "-l",
                    "--show-current",
                    "--merged",
                    "--no-merged",
                    "--all",
                    "--remotes",
                    "--verbose",
                ])),
            has(&["-D", "--force", "-f"]),
        ),
        "remote" => (
            !(rest.is_empty() || only(&["-v", "--verbose"]) || rest[0] == "show"),
            has(&["remove", "rm"]),
        ),
        "tag" => (
            !(rest.is_empty() || has(&["-l", "--list"])),
            has(&["-d", "--delete", "-f", "--force"]),
        ),
        "config" => (
            !has(&["--get", "--get-all", "--get-regexp", "--list", "-l"]),
            false,
        ),
        "stash" => (
            !matches!(rest.first().map(String::as_str), Some("list" | "show")),
            matches!(rest.first().map(String::as_str), Some("drop" | "clear")),
        ),
        "add" | "mv" | "commit" | "switch" | "merge" | "cherry-pick" | "revert" | "fetch"
        | "pull" | "am" | "apply" => (true, false),
        "restore" | "rm" | "reset" | "checkout" | "rebase" | "clean" | "push" => (true, true),
        other => return Err(format!("sottocomando «{other}» non ammesso")),
    };
    if write && sub == "add" && has(&["-i", "-p", "--patch", "-e", "--edit"]) {
        return Err("modalità interattiva non ammessa".into());
    }
    if write && sub == "rebase" && has(&["-i"]) {
        return Err("rebase interattivo non ammesso".into());
    }
    danger |= has(&["--force", "-f", "--force-with-lease", "--hard", "--delete"]);
    Ok(AiCommand {
        args,
        write,
        danger: write && danger,
        preview: String::new(),
    })
}

/// Riepilogo breve (max 8 righe) di ciò che il comando modificherà.
pub fn command_preview(root: &Path, command: &AiCommand) -> String {
    let sub = command.args.first().map(String::as_str).unwrap_or("");
    let args: &[&str] = match sub {
        "commit" => &["diff", "--cached", "--stat"],
        "add" | "rm" | "restore" | "reset" | "checkout" | "clean" => &["status", "--short"],
        "push" | "pull" | "fetch" => &["status", "--short", "--branch"],
        _ => &["status", "--short"],
    };
    match git_ok(root, args) {
        Ok(text) => text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .take(8)
            .collect::<Vec<_>>()
            .join(
                "
",
            ),
        Err(_) => String::new(),
    }
}

/// Esegue un comando già validato; restituisce stdout+stderr (troncato).
pub fn run_ai_command(root: &Path, command: &AiCommand) -> Result<String, String> {
    let output = Command::new("git")
        .args(&command.args)
        .current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_PAGER", "cat")
        .env("GIT_SEQUENCE_EDITOR", "true")
        .output()
        .map_err(|error| format!("git non disponibile: {error}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(stderr.trim_end());
    }
    let text: String = text.chars().take(6000).collect();
    if output.status.success() {
        Ok(text)
    } else {
        Err(format!(
            "{}\n(uscito con {})",
            text.trim_end(),
            output.status
        ))
    }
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

/// Percent-encoding di un percorso URL, lasciando `/` tra i segmenti.
fn encode_path(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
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
    let host = base
        .strip_prefix("https://")
        .or_else(|| base.strip_prefix("http://"))
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("");
    // Gitea e Forgejo usano `/src/branch/<branch>/<file>`; GitHub e
    // GitLab restano sui rispettivi percorsi storici.
    let segment =
        if host.contains("codeberg.org") || host.contains("gitea") || host.contains("forgejo") {
            format!("src/branch/{}", encode_path(branch))
        } else if host.contains("gitlab") {
            format!("-/blob/{}", encode_path(branch))
        } else {
            format!("blob/{}", encode_path(branch))
        };
    Some(format!("{base}/{segment}/{}", encode_path(file)))
}

/// Link web al commit (GitHub/Gitea/Forgejo `/commit/`, GitLab `/-/commit/`).
pub fn commit_url(remote: &str, sha: &str) -> Option<String> {
    let remote = remote.trim();
    let base = if let Some(rest) = remote.strip_prefix("git@") {
        let (host, path) = rest.split_once(':')?;
        format!("https://{host}/{path}")
    } else if remote.starts_with("https://") || remote.starts_with("http://") {
        remote.to_string()
    } else {
        return None;
    };
    let base = base.strip_suffix(".git").unwrap_or(&base);
    let host = base
        .split_once("://")
        .map_or("", |(_, rest)| rest)
        .split('/')
        .next()
        .unwrap_or("");
    let short: String = sha.chars().take(40).collect();
    if short.is_empty() {
        return None;
    }
    if host.contains("gitlab") {
        Some(format!("{base}/-/commit/{short}"))
    } else {
        Some(format!("{base}/commit/{short}"))
    }
}

/// Contenuto di `path` in `HEAD` (`git show HEAD:<path>`), per aprire il
/// diff del file nel confronto affiancato editabile.
pub fn head_file(root: &Path, path: &str) -> Result<String, String> {
    let spec = format!("HEAD:{path}");
    let output = Command::new("git")
        .args(["show", &spec])
        .current_dir(root)
        .output()
        .map_err(|error| format!("git non disponibile: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Righe affiancate `(sinistra, destra)` di un diff unificato: le righe
/// rimosse e aggiunte vicine vengono appaiate, il contesto resta uguale.
pub fn split_rows(diff: &str) -> Vec<(String, String)> {
    fn flush(rows: &mut Vec<(String, String)>, removed: &mut Vec<String>, added: &mut Vec<String>) {
        let count = removed.len().max(added.len());
        for index in 0..count {
            rows.push((
                removed.get(index).cloned().unwrap_or_default(),
                added.get(index).cloned().unwrap_or_default(),
            ));
        }
        removed.clear();
        added.clear();
    }
    let mut rows = Vec::new();
    let mut removed = Vec::new();
    let mut added = Vec::new();
    for line in diff.lines() {
        if line.starts_with("diff --git")
            || line.starts_with("index ")
            || line.starts_with("--- ")
            || line.starts_with("+++ ")
            || line.starts_with("new file")
            || line.starts_with("deleted file")
            || line.starts_with("similarity ")
            || line.starts_with("rename ")
        {
            flush(&mut rows, &mut removed, &mut added);
            continue;
        }
        if line.starts_with("@@") {
            flush(&mut rows, &mut removed, &mut added);
            rows.push((line.to_string(), line.to_string()));
        } else if line.starts_with('+') {
            added.push(line.to_string());
        } else if line.starts_with('-') {
            removed.push(line.to_string());
        } else {
            flush(&mut rows, &mut removed, &mut added);
            rows.push((line.to_string(), line.to_string()));
        }
    }
    flush(&mut rows, &mut removed, &mut added);
    rows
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
    fn diff_content_lines_that_look_like_headers_are_counted() {
        let diff = "\
diff --git a/x.c b/x.c
--- a/x.c
+++ b/x.c
@@ -1,2 +1,2 @@
--- commento
+++incremento
@@ -5,1 +5,1 @@
-vecchia
\\ No newline at end of file
+nuova
";
        let marks = parse_diff(diff);
        assert!(marks.modified.contains(&0), "{marks:?}");
        assert!(marks.modified.contains(&4), "{marks:?}");
        assert!(!marks.added.contains(&0), "{marks:?}");
    }

    #[test]
    fn diff_handles_multiple_files() {
        let diff = "\
diff --git a/a b/a
--- a/a
+++ b/a
@@ -1,0 +1,1 @@
+uno
diff --git a/b b/b
--- a/b
+++ b/b
@@ -1,0 +2,1 @@
+due
";
        let marks = parse_diff(diff);
        assert!(marks.added.contains(&0), "{marks:?}");
        assert!(marks.added.contains(&1), "{marks:?}");
        assert_eq!(marks.added.len(), 2, "{marks:?}");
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
    fn porcelain_unquotes_c_style_escapes() {
        let output = "?? \"a\\tb\\a\\b\\f\\v\\r\\\"\\\\c.txt\"\n";
        let entries = parse_status_porcelain(output);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "a\tb\u{7}\u{8}\u{c}\u{b}\r\"\\c.txt");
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
    use std::fs;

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

    fn temp_repo(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "oxipad-gitview-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        fs::create_dir_all(&dir).unwrap();
        for args in [
            vec!["init", "-q", "-b", "main"],
            vec!["config", "user.name", "T"],
            vec!["config", "user.email", "t@example.com"],
            vec!["config", "commit.gpgsign", "false"],
        ] {
            git_ok(&dir, &args).unwrap();
        }
        dir
    }

    fn commit_file(dir: &Path, file: &str, content: &str, message: &str) {
        fs::write(dir.join(file), content).unwrap();
        git_ok(dir, &["add", "-A"]).unwrap();
        git_ok(dir, &["commit", "-q", "-m", message]).unwrap();
    }

    #[test]
    fn parses_branch_listing_with_tracking_and_skips_remote_head() {
        let sep = '\u{1f}';
        let out = format!(
            "*{sep}refs/heads/main{sep}main{sep}origin/main{sep}ahead 2, behind 1{sep}Fix{sep}2 days ago\n \
             {sep}refs/heads/old{sep}old{sep}origin/old{sep}gone{sep}Old{sep}3 weeks ago\n \
             {sep}refs/remotes/origin/HEAD{sep}origin{sep}{sep}{sep}x{sep}y\n \
             {sep}refs/remotes/origin/main{sep}origin/main{sep}{sep}{sep}Fix{sep}2 days ago\n"
        );
        let list = parse_branches(&out);
        assert_eq!(list.len(), 3);
        assert!(list[0].current && list[0].ahead == 2 && list[0].behind == 1);
        assert!(list[1].gone && !list[1].remote);
        assert!(list[2].remote && list[2].name == "origin/main");
    }

    #[test]
    fn merge_conflict_is_reported_and_resolvable() {
        let dir = temp_repo("merge");
        commit_file(&dir, "a.txt", "uno\ndue\ntre\n", "base");
        git_ok(&dir, &["checkout", "-q", "-b", "feature"]).unwrap();
        commit_file(&dir, "a.txt", "uno\nDUE-FEATURE\ntre\n", "feature");
        git_ok(&dir, &["checkout", "-q", "main"]).unwrap();
        commit_file(&dir, "a.txt", "uno\nDUE-MAIN\ntre\n", "main");

        let names: Vec<String> = branches_detailed(&dir)
            .into_iter()
            .map(|b| b.name)
            .collect();
        assert!(names.contains(&"feature".to_string()) && names.contains(&"main".to_string()));

        let error = merge_branch(&dir, "feature").unwrap_err();
        // Git è localizzato («CONFLICT» / «CONFLITTO»): niente parole fisse.
        assert!(error.to_uppercase().contains("CONFLI"), "{error}");
        assert_eq!(pending_operation(&dir), Some(Pending::Merge));
        let entries = repo_entries(&dir).unwrap();
        assert!(entries.iter().any(is_conflict), "{entries:?}");

        let text = fs::read_to_string(dir.join("a.txt")).unwrap();
        let hunks = parse_conflicts(&text);
        assert_eq!(hunks.len(), 1);
        assert_eq!(hunks[0].ours, vec!["DUE-MAIN\n"]);
        assert_eq!(hunks[0].theirs, vec!["DUE-FEATURE\n"]);
        let fixed = resolve_hunk(&text, &hunks[0], Resolution::Theirs);
        assert_eq!(fixed, "uno\nDUE-FEATURE\ntre\n");
        fs::write(dir.join("a.txt"), fixed).unwrap();
        git_ok(&dir, &["add", "a.txt"]).unwrap();
        continue_pending(&dir).unwrap();
        assert_eq!(pending_operation(&dir), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn abort_pending_restores_the_tree() {
        let dir = temp_repo("abort");
        commit_file(&dir, "a.txt", "1\n2\n", "base");
        git_ok(&dir, &["checkout", "-q", "-b", "f"]).unwrap();
        commit_file(&dir, "a.txt", "1\nF\n", "f");
        git_ok(&dir, &["checkout", "-q", "main"]).unwrap();
        commit_file(&dir, "a.txt", "1\nM\n", "m");
        assert!(merge_branch(&dir, "f").is_err());
        abort_pending(&dir).unwrap();
        assert_eq!(pending_operation(&dir), None);
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "1\nM\n");
        assert!(abort_pending(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rebase_conflict_continue_and_clean_rebase() {
        let dir = temp_repo("rebase");
        commit_file(&dir, "a.txt", "1\n2\n", "base");
        git_ok(&dir, &["checkout", "-q", "-b", "f"]).unwrap();
        commit_file(&dir, "a.txt", "1\nF\n", "f");
        git_ok(&dir, &["checkout", "-q", "main"]).unwrap();
        commit_file(&dir, "a.txt", "1\nM\n", "m");
        git_ok(&dir, &["checkout", "-q", "f"]).unwrap();
        assert!(rebase_onto(&dir, "main").is_err());
        assert_eq!(pending_operation(&dir), Some(Pending::Rebase));
        let text = fs::read_to_string(dir.join("a.txt")).unwrap();
        fs::write(dir.join("a.txt"), resolve_all(&text, Resolution::Both)).unwrap();
        git_ok(&dir, &["add", "a.txt"]).unwrap();
        continue_pending(&dir).unwrap();
        assert_eq!(pending_operation(&dir), None);
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "1\nM\nF\n");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn branch_delete_rename_and_new_from() {
        let dir = temp_repo("branches");
        commit_file(&dir, "a.txt", "x\n", "base");
        new_branch_from(&dir, "topic", "main").unwrap();
        assert_eq!(current_branch(&dir).as_deref(), Some("topic"));
        assert!(delete_branch(&dir, "topic", false).is_err(), "corrente");
        checkout_branch(&dir, "main").unwrap();
        rename_branch(&dir, "topic", "topic2").unwrap();
        assert!(local_branches(&dir).contains(&"topic2".to_string()));
        delete_branch(&dir, "topic2", false).unwrap();
        assert!(!local_branches(&dir).contains(&"topic2".to_string()));
        assert!(new_branch_from(&dir, "bad name", "main").is_err());
        assert!(merge_branch(&dir, "--evil").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn conflict_parser_handles_diff3_both_and_crlf() {
        let text = "a\r\n<<<<<<< HEAD\r\nmio\r\n||||||| base\r\nvecchio\r\n=======\r\nloro\r\n>>>>>>> feature\r\nz\r\n";
        let hunks = parse_conflicts(text);
        assert_eq!(hunks.len(), 1);
        assert_eq!(hunks[0].base, vec!["vecchio\r\n"]);
        assert_eq!(hunks[0].ours_label, "HEAD");
        assert_eq!(hunks[0].theirs_label, "feature");
        assert_eq!(
            resolve_hunk(text, &hunks[0], Resolution::Both),
            "a\r\nmio\r\nloro\r\nz\r\n"
        );
        let two = "<<<<<<< A\nx\n=======\ny\n>>>>>>> B\nmid\n<<<<<<< A\n1\n=======\n2\n>>>>>>> B\n";
        assert_eq!(resolve_all(two, Resolution::Ours), "x\nmid\n1\n");
        assert_eq!(resolve_all(two, Resolution::Theirs), "y\nmid\n2\n");
        assert!(parse_conflicts("niente\nqui\n").is_empty());
        // Un `<<<<<<<` senza chiusura non è un blocco.
        assert!(parse_conflicts("<<<<<<< A\nx\n").is_empty());
    }

    #[test]
    fn ai_git_blocks_and_classification() {
        let reply = "ok\n```git\nstatus --short\ncommit -m \"a b\"\n```\n```bash\n# c\ngit log -3\nls\n```\n```rust\ngit x\n```";
        assert_eq!(
            parse_git_blocks(reply),
            vec!["status --short", "commit -m \"a b\"", "log -3"]
        );
        assert!(!classify_ai_command("status -sb").unwrap().write);
        assert!(!classify_ai_command("branch -a").unwrap().write);
        assert!(classify_ai_command("branch nuova").unwrap().write);
        assert!(classify_ai_command("push --force").unwrap().danger);
        let commit = classify_ai_command("commit -m \"due parole\"").unwrap();
        assert!(commit.write && !commit.danger);
        assert_eq!(commit.args[2], "due parole");
        assert!(classify_ai_command("-c core.sshCommand=x fetch").is_err());
        assert!(classify_ai_command("log --output=x").is_err());
        assert!(classify_ai_command("status; rm -rf /").is_err());
        assert!(classify_ai_command("filter-branch").is_err());
        assert!(classify_ai_command("add -p").is_err());
        assert!(classify_ai_command("config --get user.name").is_ok_and(|c| !c.write));
        assert!(classify_ai_command("config user.name x").is_ok_and(|c| c.write));
    }

    #[test]
    fn forge_urls_and_commit_links() {
        assert_eq!(
            web_url("https://codeberg.org/ada/repo.git", "main", "a.rs").as_deref(),
            Some("https://codeberg.org/ada/repo/src/branch/main/a.rs")
        );
        assert_eq!(
            web_url("git@github.com:ada/repo.git", "main", "a.rs").as_deref(),
            Some("https://github.com/ada/repo/blob/main/a.rs")
        );
        assert_eq!(
            web_url(
                "https://github.com/ada/repo.git",
                "feature/à b",
                "docs/nota #1.md"
            )
            .as_deref(),
            Some("https://github.com/ada/repo/blob/feature/%C3%A0%20b/docs/nota%20%231.md")
        );
        assert_eq!(
            commit_url("git@github.com:ada/repo.git", "0123456789abcdef").as_deref(),
            Some("https://github.com/ada/repo/commit/0123456789abcdef")
        );
        assert_eq!(
            commit_url("https://gitlab.com/x/y.git", "deadbeef").as_deref(),
            Some("https://gitlab.com/x/y/-/commit/deadbeef")
        );
        assert_eq!(commit_url("/srv/repo", "deadbeef"), None);
    }

    #[test]
    fn split_rows_pairs_removed_and_added_lines() {
        let diff =
            "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n context\n-old\n+new\n other\n";
        let rows = split_rows(diff);
        assert!(rows.iter().any(|(a, b)| a == "-old" && b == "+new"));
        assert!(rows.iter().any(|(a, b)| a == " context" && b == " context"));
        assert!(rows.iter().any(|(a, _)| a.starts_with("@@")));
    }
}

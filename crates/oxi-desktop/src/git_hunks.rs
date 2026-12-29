//! Singoli blocchi di modifiche Git dal menu contestuale dell'editor:
//! aggiungi allo stage, togli dallo stage, annulla. Le patch passano a
//! `git apply` nei byte prodotti da `git diff`, senza conversioni.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use iced::Task;

use crate::{Msg, State, active_path, gitview, textops};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Op {
    Stage,
    Unstage,
    Discard,
}

/// Cosa si può fare con il blocco sotto il clic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Offer {
    /// Il testo non salvato non corrisponde alle righe viste da Git.
    SaveFirst,
    Ops {
        unstaged: bool,
        staged: bool,
    },
}

/// Blocco di un diff senza contesto. Righe da 1; con lunghezza zero
/// `start` è la riga dopo la quale sta il blocco, come in Git.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Hunk {
    old: (u64, u64),
    new: (u64, u64),
    /// Righe `-`, `+` e `\ No newline`, senza l'intestazione `@@`.
    body: Vec<u8>,
}

impl Hunk {
    /// Il blocco è quello segnato alla riga `line` del testo nuovo: una
    /// cancellazione è segnata sulla riga che la precede.
    fn covers(&self, line: u64) -> bool {
        let (start, len) = self.new;
        if len == 0 {
            line == start.max(1)
        } else {
            (start..start + len).contains(&line)
        }
    }
}

struct Diff {
    /// Intestazione del file, fino al primo `@@`.
    header: Vec<u8>,
    hunks: Vec<Hunk>,
}

impl Diff {
    /// Blocco alla riga `line`: prima le righe presenti, poi le cancellate.
    fn at(&self, line: u64) -> Option<&Hunk> {
        let mut found = self.hunks.iter().filter(|hunk| hunk.covers(line));
        let first = found.next()?;
        Some(if first.new.1 == 0 {
            found.next().unwrap_or(first)
        } else {
            first
        })
    }

    /// Riga del testo vecchio che corrisponde a `line`, che sta fuori dai blocchi.
    fn old_line(&self, line: u64) -> u64 {
        self.hunks
            .iter()
            .filter(|hunk| hunk.new.0 + hunk.new.1.max(1) <= line)
            .fold(line, |at, hunk| at + hunk.old.1 - hunk.new.1)
    }
}

fn range(text: &str) -> Option<(u64, u64)> {
    let text = text.get(1..)?;
    match text.split_once(',') {
        Some((start, len)) => Some((start.parse().ok()?, len.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    }
}

fn parse(diff: &[u8]) -> Diff {
    let mut parsed = Diff {
        header: Vec::new(),
        hunks: Vec::new(),
    };
    for line in diff.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(b"@@ ") {
            let text = String::from_utf8_lossy(line);
            let mut parts = text.split(' ').skip(1);
            if let (Some(old), Some(new)) =
                (parts.next().and_then(range), parts.next().and_then(range))
            {
                parsed.hunks.push(Hunk {
                    old,
                    new,
                    body: Vec::new(),
                });
            }
        } else if let Some(hunk) = parsed.hunks.last_mut() {
            hunk.body.extend_from_slice(line);
        } else if !line.starts_with(b"old mode ") && !line.starts_with(b"new mode ") {
            // I permessi del file non fanno parte del blocco.
            parsed.header.extend_from_slice(line);
        }
    }
    parsed
}

/// Patch del solo blocco. Senza contesto `git apply` si fida dei numeri
/// di riga: vanno riportati a un file in cui gli altri blocchi non ci sono.
fn patch(diff: &Diff, hunk: &Hunk, reverse: bool) -> Vec<u8> {
    let shifted = |(start, len): (u64, u64), other: u64| match (len, other) {
        (0, _) => start + 1,
        (_, 0) => start - 1,
        _ => start,
    };
    let (old, new) = if reverse {
        ((shifted(hunk.new, hunk.old.1), hunk.old.1), hunk.new)
    } else {
        (hunk.old, (shifted(hunk.old, hunk.new.1), hunk.new.1))
    };
    let mut out = diff.header.clone();
    out.extend(format!("@@ -{},{} +{},{} @@\n", old.0, old.1, new.0, new.1).into_bytes());
    out.extend(&hunk.body);
    out
}

fn diff(path: &Path, staged: bool) -> Result<Diff, String> {
    let mut args = vec![
        "diff",
        "--unified=0",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--src-prefix=a/",
        "--dst-prefix=b/",
    ];
    if staged {
        args.push("--cached");
    }
    args.push("--");
    let output = Command::new("git")
        .args(args)
        .arg(path)
        .current_dir(path.parent().ok_or("percorso senza cartella")?)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(parse(&output.stdout))
    } else {
        Err(first_line(&output.stderr))
    }
}

fn first_line(stderr: &[u8]) -> String {
    String::from_utf8_lossy(stderr)
        .lines()
        .next()
        .unwrap_or("git")
        .to_string()
}

fn apply_to_index(root: &Path, patch: &[u8], reverse: bool) -> Result<(), String> {
    let mut command = Command::new("git");
    command.args(["apply", "--cached", "--unidiff-zero", "--whitespace=nowarn"]);
    if reverse {
        command.arg("--reverse");
    }
    let mut child = command
        .arg("-")
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let written = child
        .stdin
        .take()
        .map_or(Ok(()), |mut stdin| stdin.write_all(patch));
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(first_line(&output.stderr));
    }
    written.map_err(|error| error.to_string())
}

/// Blocchi non in stage e in stage alla riga `line` (da 1) del file su disco.
fn locate(path: &Path, line: u64) -> Result<(Diff, Diff, u64), String> {
    let unstaged = diff(path, false)?;
    let staged = diff(path, true)?;
    let index_line = unstaged.old_line(line);
    Ok((unstaged, staged, index_line))
}

fn index_op(path: &Path, line: u64, op: Op) -> Result<(), String> {
    const NONE: &str = "nessun blocco su questa riga";
    let root = path
        .parent()
        .and_then(gitview::repo_root)
        .ok_or("nessun repository")?;
    let (unstaged, staged, index_line) = locate(path, line)?;
    if op == Op::Stage {
        let hunk = unstaged.at(line).ok_or(NONE)?;
        apply_to_index(&root, &patch(&unstaged, hunk, false), false)
    } else {
        let hunk = staged.at(index_line).ok_or(NONE)?;
        apply_to_index(&root, &patch(&staged, hunk, true), true)
    }
}

/// Sostituzione che riporta il blocco al testo dell'indice.
fn discard_edit(text: &str, hunk: &Hunk) -> Result<textops::Edit, String> {
    let body = std::str::from_utf8(&hunk.body)
        .map_err(|_| "il file non è UTF-8: usa «Scarta» nel pannello Git".to_string())?;
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut old = String::new();
    let mut last_is_old = false;
    for line in body.lines() {
        if let Some(content) = line.strip_prefix('-') {
            old.push_str(content);
            old.push_str(eol);
            last_is_old = true;
        } else if line.starts_with('\\') {
            if last_is_old {
                old.truncate(old.len() - eol.len());
            }
        } else {
            last_is_old = false;
        }
    }
    let (start, len) = hunk.new;
    let first = if len == 0 { start } else { start - 1 };
    let offset = |line: u64| {
        if line == 0 {
            return 0;
        }
        text.match_indices('\n')
            .nth(line as usize - 1)
            .map_or(text.len(), |(at, _)| at + 1)
    };
    let (start, end) = (offset(first), offset(first + len));
    Ok(textops::Edit {
        start,
        end,
        text: old,
        selection: (start, start),
    })
}

/// Voci da offrire per la riga `line` (da 0): solo dove il margine segna
/// una modifica, così gli altri clic non aspettano Git.
pub(crate) fn offer(state: &State, line: u64) -> Option<Offer> {
    let editor = state.active_editor()?;
    editor.git_marks().kind(line)?;
    let path = active_path(state)?;
    if editor.is_modified() {
        return Some(Offer::SaveFirst);
    }
    let (unstaged, staged, index_line) = locate(&path, line + 1).ok()?;
    let unstaged = unstaged.at(line + 1).is_some();
    let staged = staged.at(index_line).is_some();
    (unstaged || staged).then_some(Offer::Ops { unstaged, staged })
}

/// Esegue `op` sul blocco alla riga `line` (da 0). I blocchi si rileggono
/// qui: fra l'apertura del menu e la scelta il file può essere cambiato.
pub(crate) fn run(state: &mut State, op: Op, line: u64) -> Task<Msg> {
    let Some(path) = active_path(state) else {
        return Task::none();
    };
    if state
        .active_editor()
        .is_none_or(oxi_editor::Editor::is_modified)
    {
        state.status = "Blocco Git: salva prima il file".to_string();
        return Task::none();
    }
    let result = if op == Op::Discard {
        discard(state, &path, line)
    } else {
        index_op(&path, line + 1, op)
    };
    if let Err(error) = result {
        state.status = format!("Git: {error}");
        return Task::none();
    }
    let done = match op {
        Op::Stage => "Blocco aggiunto allo stage",
        Op::Unstage => "Blocco tolto dallo stage",
        Op::Discard => "Modifiche del blocco annullate: salva per confermare",
    };
    state.git_cache.clear();
    state.ensure_git();
    let task = if op != Op::Discard && state.panels.dock_open(6) {
        crate::update(state, Msg::GitRefresh)
    } else {
        Task::none()
    };
    state.status = done.to_string();
    task
}

/// Nell'editor e non su disco: Ctrl+Z riporta indietro le modifiche.
fn discard(state: &mut State, path: &Path, line: u64) -> Result<(), String> {
    let unstaged = diff(path, false)?;
    let hunk = unstaged
        .at(line + 1)
        .ok_or("nessun blocco su questa riga")?;
    let edit = discard_edit(state.active_editor().map_or("", |e| e.text()), hunk)?;
    if state.edit_with(|_, _| Some(edit)) {
        Ok(())
    } else {
        Err(state.status.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=Prova",
                "-c",
                "user.email=prova@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    /// Repository con `sotto/a.txt` = righe `1`…`12` già nel commit.
    fn repo(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("oxi-blocchi-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sotto")).unwrap();
        git(&dir, &["init", "-q"]);
        git(&dir, &["config", "core.autocrlf", "false"]);
        let file = dir.join("sotto/a.txt");
        fs::write(&file, numbers()).unwrap();
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "-qm", "base"]);
        (dir, file)
    }

    fn numbers() -> String {
        (1..=12).map(|n| format!("{n}\n")).collect()
    }

    fn index(dir: &Path) -> String {
        git(dir, &["show", ":sotto/a.txt"])
    }

    /// Quattro blocchi: due righe inserite, una cambiata, una cancellata,
    /// una aggiunta in fondo.
    const EDITED: &str = "1\nA\nB\n2\n3\nQUATTRO\n5\n6\n7\n9\n10\n11\n12\nfine\n";

    /// Ogni blocco si mette in stage da solo, nel punto giusto anche se
    /// quelli prima restano fuori, e se ne toglie da solo.
    #[test]
    fn each_hunk_is_staged_and_unstaged_alone() {
        let (dir, file) = repo("singoli");
        fs::write(&file, EDITED).unwrap();
        let cases = [
            (2, "1\nA\nB\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n"),
            (6, "1\n2\n3\nQUATTRO\n5\n6\n7\n8\n9\n10\n11\n12\n"),
            (9, "1\n2\n3\n4\n5\n6\n7\n9\n10\n11\n12\n"),
            (14, "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\nfine\n"),
        ];
        for (line, expected) in cases {
            index_op(&file, line, Op::Stage).unwrap();
            assert_eq!(index(&dir), expected, "stage riga {line}");
            index_op(&file, line, Op::Unstage).unwrap();
            assert_eq!(index(&dir), numbers(), "unstage riga {line}");
        }
        for (line, _) in cases {
            index_op(&file, line, Op::Stage).unwrap();
        }
        assert_eq!(index(&dir), EDITED);
        // Con tutto in stage se ne toglie uno in mezzo.
        index_op(&file, 9, Op::Unstage).unwrap();
        assert_eq!(index(&dir), EDITED.replace("7\n9", "7\n8\n9"));
        assert_eq!(fs::read_to_string(&file).unwrap(), EDITED);
        assert!(index_op(&file, 4, Op::Stage).is_err(), "riga senza blocco");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hunks_keep_bytes_crlf_and_missing_final_newline() {
        let (dir, file) = repo("byte");
        fs::write(&file, b"uno\r\n\xe8 vecchio\r\nfine").unwrap();
        git(&dir, &["commit", "-qam", "latin1"]);
        fs::write(&file, b"uno\r\n\xe9 nuovo\r\nfine!").unwrap();
        index_op(&file, 2, Op::Stage).unwrap();
        let staged = Command::new("git")
            .args(["show", ":sotto/a.txt"])
            .current_dir(&dir)
            .output()
            .unwrap()
            .stdout;
        assert_eq!(staged, b"uno\r\n\xe9 nuovo\r\nfine!");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn discarding_rebuilds_the_index_text() {
        let (dir, file) = repo("scarta");
        let undo = |text: &str, line: u64| {
            fs::write(&file, text).unwrap();
            let unstaged = diff(&file, false).unwrap();
            let edit = discard_edit(text, unstaged.at(line).unwrap()).unwrap();
            format!("{}{}{}", &text[..edit.start], edit.text, &text[edit.end..])
        };
        assert_eq!(undo(EDITED, 3), EDITED.replace("A\nB\n", ""));
        assert_eq!(undo(EDITED, 6), EDITED.replace("QUATTRO", "4"));
        assert_eq!(undo(EDITED, 9), EDITED.replace("7\n9", "7\n8\n9"));
        assert_eq!(undo(EDITED, 14), EDITED.replace("fine\n", ""));
        // Prima riga cancellata, e a capo finale tolto.
        assert_eq!(undo(&numbers()[2..], 1), numbers());
        assert_eq!(undo(numbers().trim_end(), 12), numbers());
        fs::remove_dir_all(&dir).unwrap();
    }
}

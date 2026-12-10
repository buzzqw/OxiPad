//! Git per la vista: marcatori del gutter e blame per riga.
//!
//! Le funzioni di parsing sono pure e testabili; [`inspect`] esegue `git`
//! una volta per documento e lascia vuoto il risultato fuori da un
//! repository o quando git non è installato (la vista resta utilizzabile).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use oxi_editor::GitMarks;

/// Marcatori e (opzionale) autore per riga di un file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitSnapshot {
    pub marks: GitMarks,
    pub blame: BTreeMap<u64, String>,
}

/// `git diff --unified=0` → righe aggiunte/modificate/cancellate (0-based).
///
/// Le cancellazioni sono associate alla riga del nuovo file in cui il blocco
/// manca, come fa NotePadPQ con `pending_del`.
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

/// Interroga git sul file: diff rispetto a HEAD e, se richiesto, blame.
/// Errori, file fuori da un repository o git assente danno un risultato vuoto.
pub fn inspect(path: &Path, with_blame: bool) -> GitSnapshot {
    let Some(directory) = path.parent() else {
        return GitSnapshot::default();
    };
    let diff = run_git(
        directory,
        &["diff", "--unified=0", "--no-color", "HEAD", "--"],
        path,
    );
    let mut snapshot = GitSnapshot {
        marks: diff.as_deref().map_or_else(GitMarks::default, parse_diff),
        blame: BTreeMap::new(),
    };
    if with_blame
        && let Some(output) = run_git(directory, &["blame", "--line-porcelain", "--"], path)
    {
        snapshot.blame = parse_blame(&output);
    }
    snapshot
}

fn run_git(directory: &Path, args: &[&str], path: &Path) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .arg(path)
        .current_dir(directory)
        .output()
        .ok()?;
    (output.status.success() || output.status.code() == Some(1))
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxi_editor::GitMarkKind;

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
}

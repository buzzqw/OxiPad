//! Rilevamento del test sotto il cursore e comandi per eseguirlo.
//!
//! Supporta i linguaggi con un runner standard: Rust (`cargo test`), Go
//! (`go test`), Python (`pytest`), JavaScript/TypeScript (`npm test`) e
//! C/C++ (`ctest`). I comandi girano nella scheda Task del pannello Build,
//! riusando runner, Stop e output streaming già esistenti.

use crate::*;

/// Test individuato: etichetta mostrata e comando da eseguire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestTarget {
    pub label: String,
    pub command: String,
}

/// Esegue il test sotto il cursore del documento attivo.
pub(crate) fn run_at_cursor(state: &mut State) -> Task<Msg> {
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let Some(editor) = state.active_editor() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let (line, _) = editor.cursor_position();
    let text = editor.text().to_string();
    match at_cursor(&path, &text, line as usize) {
        Some(target) => start(state, target),
        None => {
            state.status = "Nessun test sotto il cursore".to_string();
            Task::none()
        }
    }
}

/// Esegue l'intera suite di test del linguaggio del documento attivo.
pub(crate) fn run_all(state: &mut State) -> Task<Msg> {
    let Some(path) = active_path(state) else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    match all_for_path(&path) {
        Some(target) => start(state, target),
        None => {
            state.status = "Nessun runner di test per questo linguaggio".to_string();
            Task::none()
        }
    }
}

/// Prepara la scheda Task del pannello Build e avvia il comando.
fn start(state: &mut State, target: TestTarget) -> Task<Msg> {
    if state.build_task.running {
        state.status = "Un'esecuzione è già in corso nel pannello Build".to_string();
        return Task::none();
    }
    state.build_task.command = target.command.clone();
    state.build_task.output.clear();
    state.build_task.done = None;
    state.build_tab = 3;
    state.status = format!("Test: {} — {}", target.label, target.command);
    let panel = ensure_build_panel(state);
    let run = crate::update(state, Msg::BuildPanel(build_panel::Edit::TaskRun));
    Task::batch([panel, run])
}

/// Test al cursore (`cursor_line` è 0-based, come `Editor::cursor_position`).
pub(crate) fn at_cursor(path: &Path, text: &str, cursor_line: usize) -> Option<TestTarget> {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let lines: Vec<&str> = text.lines().collect();
    match extension.as_str() {
        "rs" => rust_test_at_lines(&lines, cursor_line).map(|name| TestTarget {
            label: format!("test {name}"),
            command: format!("cargo test {} -- --nocapture", shell_quote(&name)),
        }),
        "go" => function_test_at(&lines, cursor_line, go_test_name).map(|name| TestTarget {
            label: format!("test {name}"),
            command: format!(
                "go test -v -run {} ./...",
                shell_quote(&format!("^{name}$"))
            ),
        }),
        "py" | "pyw" => python_test_at(&lines, cursor_line).map(|name| TestTarget {
            label: format!("test {name}"),
            command: format!("python3 -m pytest -q -k {}", shell_quote(&name)),
        }),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => {
            js_test_at(&lines, cursor_line).map(|name| TestTarget {
                label: format!("test {name}"),
                command: format!("npm test -- -t {}", shell_quote(&name)),
            })
        }
        "c" | "cc" | "cpp" | "cxx" | "h" | "hh" | "hpp" | "hxx" => {
            function_test_at(&lines, cursor_line, cpp_test_name).map(|name| TestTarget {
                label: format!("test {name}"),
                command: format!(
                    "ctest --test-dir build --output-on-failure -R {}",
                    shell_quote(&name)
                ),
            })
        }
        _ => None,
    }
}

/// Comando per eseguire tutti i test del linguaggio del file.
pub(crate) fn all_for_path(path: &Path) -> Option<TestTarget> {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (label, command) = match extension.as_str() {
        "rs" => ("tutti i test Rust", "cargo test"),
        "go" => ("tutti i test Go", "go test ./..."),
        "py" | "pyw" => ("tutti i test Python", "python3 -m pytest -q"),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => ("tutti i test JS/TS", "npm test"),
        "c" | "cc" | "cpp" | "cxx" | "h" | "hh" | "hpp" | "hxx" => (
            "tutti i test C/C++",
            "ctest --test-dir build --output-on-failure",
        ),
        _ => return None,
    };
    Some(TestTarget {
        label: label.to_string(),
        command: command.to_string(),
    })
}

/// Quotatura per la shell usata dalla scheda Task.
fn shell_quote(value: &str) -> String {
    if cfg!(windows) {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Differenza di profondità di `{}` e `()` della riga, ignorando commenti
/// di riga e stringhe fra doppi apici/backtick (sufficiente per i confini
/// delle funzioni di test).
fn delimiter_delta(line: &str) -> (i32, i32) {
    let bytes = line.as_bytes();
    let mut braces = 0i32;
    let mut parens = 0i32;
    let mut quote: Option<u8> = None;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(active) = quote {
            if byte == b'\\' && active != b'`' {
                index += 2;
                continue;
            }
            if byte == active {
                quote = None;
            }
            index += 1;
            continue;
        }
        if byte == b'/' && index + 1 < bytes.len() && bytes[index + 1] == b'/' {
            break;
        }
        match byte {
            b'"' | b'`' => quote = Some(byte),
            b'{' => braces += 1,
            b'}' => braces -= 1,
            b'(' => parens += 1,
            b')' => parens -= 1,
            _ => {}
        }
        index += 1;
    }
    (braces, parens)
}

fn brace_delta(line: &str) -> i32 {
    delimiter_delta(line).0
}

fn rust_test_attribute(trimmed: &str) -> bool {
    let Some(inner) = trimmed
        .strip_prefix("#[")
        .and_then(|rest| rest.strip_suffix(']'))
    else {
        return false;
    };
    let head = inner.split('(').next().unwrap_or(inner).trim();
    head == "test" || head.ends_with("::test") || head == "rstest" || head == "test_case"
}

fn rust_fn_name(line: &str) -> Option<String> {
    let mut search = line.trim_start();
    loop {
        let index = search.find("fn ")?;
        let before_ok = index == 0 || !is_ident_byte(search.as_bytes()[index - 1]);
        if before_ok {
            let rest = &search[index + 3..];
            let name: String = rest
                .chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                .collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
        search = &search[index + 3..];
    }
}

fn rust_test_at_lines(lines: &[&str], cursor_line: usize) -> Option<String> {
    let mut depth = 0i32;
    let mut expect_attribute = false;
    let mut pending: Option<(String, usize, i32)> = None;
    let mut active: Option<(String, usize, i32)> = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if active.is_none() && pending.is_none() {
            if rust_test_attribute(trimmed) {
                expect_attribute = true;
            } else if expect_attribute {
                if let Some(name) = rust_fn_name(trimmed) {
                    pending = Some((name, index, depth));
                    expect_attribute = false;
                } else if !trimmed.is_empty()
                    && !trimmed.starts_with("//")
                    && !trimmed.starts_with("#[")
                {
                    expect_attribute = false;
                }
            }
        }
        depth += brace_delta(line);
        if let Some((name, start_line, base)) = active.take() {
            if depth <= base {
                if cursor_line >= start_line && cursor_line <= index {
                    return Some(name);
                }
            } else {
                active = Some((name, start_line, base));
            }
        } else if let Some((name, start_line, base)) = pending.take() {
            if depth > base {
                if cursor_line == start_line {
                    return Some(name);
                }
                active = Some((name, start_line, base));
            } else {
                pending = Some((name, start_line, base));
            }
        }
    }
    if let Some((name, start_line, _)) = pending
        && cursor_line == start_line
    {
        return Some(name);
    }
    if let Some((name, start_line, _)) = active
        && cursor_line >= start_line
    {
        return Some(name);
    }
    None
}

fn go_test_name(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix("func ")?;
    let name: String = rest
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
        .collect();
    if !(name.starts_with("Test") || name.starts_with("Benchmark") || name.starts_with("Example")) {
        return None;
    }
    let after = rest[name.len()..].trim_start();
    (after.starts_with('(') || after.starts_with('[')).then_some(name)
}

fn cpp_test_name(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    for macro_name in ["TYPED_TEST(", "TEST_F(", "TEST_P(", "TEST("] {
        let Some(rest) = trimmed.strip_prefix(macro_name) else {
            continue;
        };
        let args = rest.split(')').next()?;
        let mut parts = args.split(',');
        let suite = parts.next()?.trim();
        let name = parts.next()?.trim();
        if !suite.is_empty() && !name.is_empty() {
            return Some(format!("{suite}.{name}"));
        }
    }
    None
}

/// Funzione di test delimitata da graffe: la riga di intestazione viene
/// riconosciuta da `name_of`, il corpo si chiude quando la profondità
/// torna a quella iniziale.
fn function_test_at(
    lines: &[&str],
    cursor_line: usize,
    name_of: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let mut depth = 0i32;
    let mut pending: Option<(String, usize, i32)> = None;
    let mut active: Option<(String, usize, i32)> = None;
    for (index, line) in lines.iter().enumerate() {
        if active.is_none()
            && pending.is_none()
            && let Some(name) = name_of(line)
        {
            pending = Some((name, index, depth));
        }
        depth += brace_delta(line);
        if let Some((name, start_line, base)) = active.take() {
            if depth <= base {
                if cursor_line >= start_line && cursor_line <= index {
                    return Some(name);
                }
            } else {
                active = Some((name, start_line, base));
            }
        } else if let Some((name, start_line, base)) = pending.take() {
            if depth > base {
                if cursor_line == start_line {
                    return Some(name);
                }
                active = Some((name, start_line, base));
            } else {
                pending = Some((name, start_line, base));
            }
        }
    }
    if let Some((name, start_line, _)) = pending
        && cursor_line == start_line
    {
        return Some(name);
    }
    if let Some((name, start_line, _)) = active
        && cursor_line >= start_line
    {
        return Some(name);
    }
    None
}

fn line_indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

fn python_test_at(lines: &[&str], cursor_line: usize) -> Option<String> {
    for (index, line) in lines.iter().enumerate().take(cursor_line + 1).rev() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed
            .strip_prefix("def ")
            .or_else(|| trimmed.strip_prefix("async def "))
        else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
            .collect();
        if !name.starts_with("test") {
            continue;
        }
        let base_indent = line_indent(line);
        // Deve essere il def più interno che contiene il cursore.
        if index < cursor_line {
            let mut inside = true;
            for inner in &lines[index + 1..=cursor_line] {
                let inner_trimmed = inner.trim();
                if inner_trimmed.is_empty() || inner_trimmed.starts_with('#') {
                    continue;
                }
                if line_indent(inner) <= base_indent {
                    inside = false;
                    break;
                }
            }
            if !inside {
                return None;
            }
        }
        return Some(name);
    }
    None
}

fn js_test_call_name(line: &str) -> Option<String> {
    let mut search = line;
    loop {
        let mut found: Option<(usize, &str)> = None;
        for marker in [
            "test(",
            "it(",
            "test.only(",
            "it.only(",
            "test.skip(",
            "it.skip(",
        ] {
            if let Some(index) = search.find(marker) {
                let before_ok = index == 0 || !is_ident_byte(search.as_bytes()[index - 1]);
                if before_ok && found.is_none_or(|(best, _)| index < best) {
                    found = Some((index, marker));
                }
            }
        }
        let (index, marker) = found?;
        let rest = &search[index + marker.len()..];
        let trimmed = rest.trim_start();
        let quote = trimmed.chars().next()?;
        if matches!(quote, '\'' | '"' | '`') {
            let name: String = trimmed[quote.len_utf8()..]
                .chars()
                .take_while(|character| *character != quote)
                .collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
        search = &search[index + marker.len()..];
    }
}

fn js_test_at(lines: &[&str], cursor_line: usize) -> Option<String> {
    for (index, line) in lines.iter().enumerate().take(cursor_line + 1) {
        let Some(name) = js_test_call_name(line) else {
            continue;
        };
        // Trova la riga che chiude la chiamata contando le parentesi.
        let open = line.find("(").unwrap_or(0);
        let mut parens = delimiter_delta(&line[open..]).1;
        let mut end_line = index;
        if parens > 0 {
            for (offset, next) in lines[index + 1..].iter().enumerate() {
                parens += delimiter_delta(next).1;
                if parens <= 0 {
                    end_line = index + 1 + offset;
                    break;
                }
                end_line = index + 1 + offset;
            }
        }
        if cursor_line >= index && cursor_line <= end_line {
            return Some(name);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_tests_in_code_languages_and_builds_commands() {
        let rust = "fn helper() {}\n\n#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n\n#[tokio::test]\nasync fn later() {\n}\n";
        let lines: Vec<&str> = rust.lines().collect();
        assert_eq!(rust_test_at_lines(&lines, 4).as_deref(), Some("adds"));
        assert_eq!(rust_test_at_lines(&lines, 8).as_deref(), Some("later"));
        assert_eq!(rust_test_at_lines(&lines, 1), None);
        let target = at_cursor(Path::new("src/lib.rs"), rust, 4).unwrap();
        assert_eq!(target.command, "cargo test 'adds' -- --nocapture");

        let go = "package p\n\nfunc TestSum(t *testing.T) {\n    if Sum(1, 2) != 3 {\n        t.Fatal(\"bad\")\n    }\n}\n";
        let target = at_cursor(Path::new("sum_test.go"), go, 3).unwrap();
        assert_eq!(target.command, "go test -v -run '^TestSum$' ./...");
        assert!(at_cursor(Path::new("sum_test.go"), go, 0).is_none());

        let python = "def helper():\n    pass\n\ndef test_sum():\n    assert 1 == 1\n    def inner():\n        pass\n\ndef other():\n    pass\n";
        let lines: Vec<&str> = python.lines().collect();
        assert_eq!(python_test_at(&lines, 4).as_deref(), Some("test_sum"));
        assert_eq!(python_test_at(&lines, 2), None);
        let target = at_cursor(Path::new("test_sum.py"), python, 4).unwrap();
        assert_eq!(target.command, "python3 -m pytest -q -k 'test_sum'");

        let js = "test('sums', () => {\n  expect(1 + 1).toBe(2);\n});\n";
        let lines: Vec<&str> = js.lines().collect();
        assert_eq!(js_test_at(&lines, 1).as_deref(), Some("sums"));
        assert_eq!(js_test_at(&lines, 3), None);
        let target = at_cursor(Path::new("sum.test.ts"), js, 1).unwrap();
        assert_eq!(target.command, "npm test -- -t 'sums'");

        let cpp = "TEST(MathTest, Adds) {\n    EXPECT_EQ(1 + 1, 2);\n}\n";
        let lines: Vec<&str> = cpp.lines().collect();
        assert_eq!(
            function_test_at(&lines, 1, cpp_test_name).as_deref(),
            Some("MathTest.Adds")
        );
        let target = at_cursor(Path::new("math_test.cpp"), cpp, 1).unwrap();
        assert!(target.command.contains("-R 'MathTest.Adds'"));
    }

    #[test]
    fn all_tests_command_follows_the_language() {
        assert_eq!(
            all_for_path(Path::new("main.rs")).unwrap().command,
            "cargo test"
        );
        assert_eq!(
            all_for_path(Path::new("main.go")).unwrap().command,
            "go test ./..."
        );
        assert_eq!(
            all_for_path(Path::new("app.ts")).unwrap().command,
            "npm test"
        );
        assert_eq!(
            all_for_path(Path::new("app.py")).unwrap().command,
            "python3 -m pytest -q"
        );
        assert!(all_for_path(Path::new("notes.tex")).is_none());
    }
}

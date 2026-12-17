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

/// Voce del Test Explorer: file, nome del test e comando per eseguirlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestItem {
    pub file: PathBuf,
    pub name: String,
    pub command: String,
}

impl TestItem {
    pub(crate) fn key(&self) -> String {
        format!("{}::{}", self.file.display(), self.name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TestStatus {
    Running,
    Passed,
    Failed,
}

#[derive(Default)]
pub(crate) struct TestExplorerState {
    pub items: Vec<TestItem>,
    pub results: std::collections::HashMap<String, TestStatus>,
    pub root: Option<PathBuf>,
    pub running_key: Option<String>,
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

fn command_for_extension(extension: &str, name: &str) -> Option<TestTarget> {
    let label = format!("test {name}");
    let command = match extension {
        "rs" => format!("cargo test {} -- --nocapture", shell_quote(name)),
        "go" => format!(
            "go test -v -run {} ./...",
            shell_quote(&format!("^{name}$"))
        ),
        "py" | "pyw" => format!("python3 -m pytest -v -k {}", shell_quote(name)),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => {
            format!("npm test -- -t {}", shell_quote(name))
        }
        "c" | "cc" | "cpp" | "cxx" | "h" | "hh" | "hpp" | "hxx" => format!(
            "ctest --test-dir build --output-on-failure -R {}",
            shell_quote(name)
        ),
        _ => return None,
    };
    Some(TestTarget { label, command })
}

/// Test al cursore (`cursor_line` è 0-based, come `Editor::cursor_position`).
pub(crate) fn at_cursor(path: &Path, text: &str, cursor_line: usize) -> Option<TestTarget> {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let lines: Vec<&str> = text.lines().collect();
    let name = match extension.as_str() {
        "rs" => rust_test_at_lines(&lines, cursor_line),
        "go" => function_test_at(&lines, cursor_line, go_test_name),
        "py" | "pyw" => python_test_at(&lines, cursor_line),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => js_test_at(&lines, cursor_line),
        "c" | "cc" | "cpp" | "cxx" | "h" | "hh" | "hpp" | "hxx" => {
            function_test_at(&lines, cursor_line, cpp_test_name)
        }
        _ => None,
    }?;
    command_for_extension(&extension, &name)
}

/// Tutti i test definiti in un documento.
pub(crate) fn tests_in_text(path: &Path, text: &str) -> Vec<TestItem> {
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let lines: Vec<&str> = text.lines().collect();
    let names: Vec<String> = match extension.as_str() {
        "rs" => rust_test_names(&lines),
        "go" => lines.iter().filter_map(|line| go_test_name(line)).collect(),
        "py" | "pyw" => python_test_names(&lines),
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" => lines
            .iter()
            .filter_map(|line| js_test_call_name(line))
            .collect(),
        "c" | "cc" | "cpp" | "cxx" | "h" | "hh" | "hpp" | "hxx" => lines
            .iter()
            .filter_map(|line| cpp_test_name(line))
            .collect(),
        _ => Vec::new(),
    };
    let mut seen = std::collections::HashSet::new();
    names
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
        .filter_map(|name| {
            command_for_extension(&extension, &name).map(|target| TestItem {
                file: path.to_path_buf(),
                name,
                command: target.command,
            })
        })
        .collect()
}

/// Scopre i test nei file sorgente del progetto (limiti di profondità,
/// dimensione e numero per non bloccare l'interfaccia).
pub(crate) fn discover_tests(root: &Path) -> Vec<TestItem> {
    fn walk(directory: &Path, depth: usize, items: &mut Vec<TestItem>) {
        if depth > 5 || items.len() >= 500 {
            return;
        }
        let Ok(entries) = fs::read_dir(directory) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            if items.len() >= 500 {
                return;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                if matches!(
                    name.as_str(),
                    "target" | "node_modules" | "build" | "dist" | "out" | "vendor"
                ) {
                    continue;
                }
                walk(&path, depth + 1, items);
                continue;
            }
            let extension = path
                .extension()
                .and_then(OsStr::to_str)
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !matches!(
                extension.as_str(),
                "rs" | "go"
                    | "py"
                    | "pyw"
                    | "ts"
                    | "tsx"
                    | "js"
                    | "jsx"
                    | "mjs"
                    | "cjs"
                    | "c"
                    | "cc"
                    | "cpp"
                    | "cxx"
                    | "h"
                    | "hh"
                    | "hpp"
                    | "hxx"
            ) {
                continue;
            }
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.len() > 512 * 1024 {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            items.extend(tests_in_text(&path, &text));
        }
    }
    let mut items = Vec::new();
    walk(root, 0, &mut items);
    items.sort_by(|a, b| a.file.cmp(&b.file).then_with(|| a.name.cmp(&b.name)));
    items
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
        "py" | "pyw" => ("tutti i test Python", "python3 -m pytest -v"),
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
            } else if lines.get(start_line).is_some_and(|line| line.contains('{')) {
                // Corpo su una sola riga (`fn test() {}`).
                if cursor_line == start_line {
                    return Some(name);
                }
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
            } else if lines.get(start_line).is_some_and(|line| line.contains('{')) {
                if cursor_line == start_line {
                    return Some(name);
                }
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

fn rust_test_names(lines: &[&str]) -> Vec<String> {
    let mut names = Vec::new();
    let mut depth = 0i32;
    let mut expect_attribute = false;
    let mut pending: Option<(String, usize, i32)> = None;
    let mut active_base: Option<i32> = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if active_base.is_none() && pending.is_none() {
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
        if let Some((name, start_line, base)) = pending.take() {
            if depth > base {
                names.push(name);
                active_base = Some(base);
            } else if lines.get(start_line).is_some_and(|line| line.contains('{')) {
                names.push(name);
            } else {
                pending = Some((name, start_line, base));
            }
        } else if let Some(base) = active_base
            && depth <= base
        {
            active_base = None;
        }
    }
    names
}

fn python_test_names(lines: &[&str]) -> Vec<String> {
    let mut names = Vec::new();
    for line in lines {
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
        if name.starts_with("test") {
            names.push(name);
        }
    }
    names
}

/// Avvia un comando nella scheda Task (senza cambiare scheda se richiesto).
pub(crate) fn start_command(state: &mut State, command: String, show_task_tab: bool) -> Task<Msg> {
    if state.build_task.running {
        state.status = "Un'esecuzione è già in corso nel pannello Build".to_string();
        return Task::none();
    }
    state.build_task.command = command;
    state.build_task.output.clear();
    state.build_task.done = None;
    if show_task_tab {
        state.build_tab = 3;
    }
    let panel = ensure_build_panel(state);
    if show_task_tab {
        state.build_tab = 3;
    }
    let run = crate::update(state, Msg::BuildPanel(build_panel::Edit::TaskRun));
    Task::batch([panel, run])
}

/// Scopre (se necessario) i test del progetto attivo per il Test Explorer.
pub(crate) fn ensure_discovered(state: &mut State, force: bool) {
    let root = active_path(state)
        .map(|path| project_directory(&path))
        .unwrap_or_else(|| state.file_browser_root.clone());
    if !force && state.test_explorer.root.as_deref() == Some(root.as_path()) {
        return;
    }
    state.test_explorer.root = Some(root.clone());
    state.test_explorer.items = discover_tests(&root);
}

pub(crate) fn run_item(state: &mut State, index: usize) -> Task<Msg> {
    let Some(item) = state.test_explorer.items.get(index).cloned() else {
        return Task::none();
    };
    let key = item.key();
    state.test_explorer.running_key = Some(key.clone());
    state.test_explorer.results.insert(key, TestStatus::Running);
    state.status = format!("Test: {}", item.name);
    start_command(state, item.command, false)
}

fn project_test_command(root: &Path) -> Option<String> {
    if root.join("Cargo.toml").is_file() {
        return Some("cargo test".to_string());
    }
    if root.join("go.mod").is_file() {
        return Some("go test ./...".to_string());
    }
    if root.join("package.json").is_file() {
        return Some("npm test".to_string());
    }
    if root.join("CMakeLists.txt").is_file() {
        return Some("ctest --test-dir build --output-on-failure".to_string());
    }
    if root.join("pyproject.toml").is_file()
        || root.join("pytest.ini").is_file()
        || root.join("setup.cfg").is_file()
    {
        return Some("python3 -m pytest -v".to_string());
    }
    None
}

pub(crate) fn run_all_project(state: &mut State) -> Task<Msg> {
    ensure_discovered(state, false);
    let root = state
        .test_explorer
        .root
        .clone()
        .or_else(|| active_path(state).map(|path| project_directory(&path)))
        .unwrap_or_else(|| state.file_browser_root.clone());
    let Some(command) = project_test_command(&root) else {
        state.status = "Nessun runner di test per questo progetto".to_string();
        return Task::none();
    };
    for item in &state.test_explorer.items {
        state
            .test_explorer
            .results
            .insert(item.key(), TestStatus::Running);
    }
    state.test_explorer.running_key = None;
    state.status = format!("Test: {command}");
    start_command(state, command, false)
}

pub(crate) fn rerun_failed(state: &mut State) -> Task<Msg> {
    let failed: Vec<TestItem> = state
        .test_explorer
        .items
        .iter()
        .filter(|item| state.test_explorer.results.get(&item.key()) == Some(&TestStatus::Failed))
        .cloned()
        .collect();
    if failed.is_empty() {
        state.status = "Nessun test fallito da rieseguire".to_string();
        return Task::none();
    }
    for item in &failed {
        state
            .test_explorer
            .results
            .insert(item.key(), TestStatus::Running);
    }
    state.test_explorer.running_key = None;
    let command = failed
        .iter()
        .map(|item| item.command.as_str())
        .collect::<Vec<_>>()
        .join(" && ");
    state.status = format!("Rieseguo {} test falliti", failed.len());
    start_command(state, command, false)
}

/// Aggiorna lo stato del Test Explorer dopo la fine di un'esecuzione Task.
pub(crate) fn task_finished(state: &mut State, command: &str, output: &str, ok: bool) {
    let is_test_command = command.contains("cargo test")
        || command.contains("go test")
        || command.contains("pytest")
        || command.contains("npm test")
        || command.contains("ctest");
    if !is_test_command {
        return;
    }
    if let Some(key) = state.test_explorer.running_key.take() {
        state.test_explorer.results.insert(
            key,
            if ok {
                TestStatus::Passed
            } else {
                TestStatus::Failed
            },
        );
    }
    let mut updates: Vec<(String, TestStatus)> = Vec::new();
    for item in &state.test_explorer.items {
        let key = item.key();
        if let Some(status) = status_from_output(&item.name, output) {
            updates.push((key, status));
        } else if command.contains(&item.command) {
            // Comando singolo (anche concatenato con &&): l'esito globale
            // vale per il test se il comando lo contiene.
            if state.test_explorer.results.get(&key) == Some(&TestStatus::Running) {
                updates.push((
                    key,
                    if ok {
                        TestStatus::Passed
                    } else {
                        TestStatus::Failed
                    },
                ));
            }
        }
    }
    for (key, status) in updates {
        state.test_explorer.results.insert(key, status);
    }
}

fn status_from_output(name: &str, output: &str) -> Option<TestStatus> {
    for line in output.lines() {
        let trimmed = line.trim();
        // Rust: `test modulo::name ... ok` / `... FAILED`.
        if let Some(rest) = trimmed.strip_prefix("test ")
            && let Some((test_name, result)) = rest.split_once(" ... ")
        {
            let matches = test_name == name || test_name.ends_with(&format!("::{name}"));
            if matches {
                if result.starts_with("ok") {
                    return Some(TestStatus::Passed);
                }
                if result.starts_with("FAILED") {
                    return Some(TestStatus::Failed);
                }
            }
        }
        // Go: `--- PASS: TestName` / `--- FAIL: TestName`.
        let matches_go = |test_name: &str| {
            test_name == name
                || test_name
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.starts_with('/'))
        };
        if let Some(rest) = trimmed.strip_prefix("--- PASS: ")
            && rest.split_whitespace().next().is_some_and(matches_go)
        {
            return Some(TestStatus::Passed);
        }
        if let Some(rest) = trimmed.strip_prefix("--- FAIL: ")
            && rest.split_whitespace().next().is_some_and(matches_go)
        {
            return Some(TestStatus::Failed);
        }
        // pytest -v: `path::test_name PASSED` / `FAILED`.
        if trimmed.contains(&format!("::{name}")) {
            if trimmed.ends_with("PASSED") || trimmed.contains(" PASSED ") {
                return Some(TestStatus::Passed);
            }
            if trimmed.ends_with("FAILED") || trimmed.contains(" FAILED ") {
                return Some(TestStatus::Failed);
            }
        }
        // CTest: `1/1 Test #1: Suite.Name ... Passed`.
        if trimmed.contains(&format!(": {name} ")) && trimmed.ends_with("Passed") {
            return Some(TestStatus::Passed);
        }
        if trimmed.contains(&format!(": {name} ")) && trimmed.ends_with("Failed") {
            return Some(TestStatus::Failed);
        }
        // Jest/Vitest: `✓ name` / `✗ name` / `× name`.
        if (trimmed.starts_with('✓') || stripped_mark(trimmed).starts_with(name))
            && trimmed.contains(name)
            && (trimmed.starts_with('✓') || trimmed.contains("PASS"))
        {
            return Some(TestStatus::Passed);
        }
        if (trimmed.starts_with('✗') || trimmed.starts_with('×')) && trimmed.contains(name) {
            return Some(TestStatus::Failed);
        }
    }
    None
}

fn stripped_mark(line: &str) -> &str {
    line.trim_start_matches(['✓', '✗', '×', ' '])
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
        assert_eq!(target.command, "python3 -m pytest -v -k 'test_sum'");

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
    fn discovers_all_tests_in_a_document() {
        let rust = "#[test]\nfn adds() {}\n#[test]\nfn subs() {\n}\nfn helper() {}\n";
        let items = tests_in_text(Path::new("src/lib.rs"), rust);
        let names: Vec<&str> = items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, vec!["adds", "subs"]);
        assert!(items[0].command.contains("cargo test 'adds'"));

        let python = "def test_one():\n    pass\ndef test_two():\n    pass\n";
        let names: Vec<String> = tests_in_text(Path::new("t.py"), python)
            .into_iter()
            .map(|item| item.name)
            .collect();
        assert_eq!(names, vec!["test_one", "test_two"]);

        let go = "func TestA(t *testing.T) {}\nfunc helper() {}\n";
        let items = tests_in_text(Path::new("a_test.go"), go);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "TestA");
    }

    #[test]
    fn parses_test_output_statuses() {
        assert_eq!(
            status_from_output("adds", "test module::adds ... ok\n"),
            Some(TestStatus::Passed)
        );
        assert_eq!(
            status_from_output("adds", "test adds ... FAILED\n"),
            Some(TestStatus::Failed)
        );
        assert_eq!(
            status_from_output("TestSum", "--- PASS: TestSum (0.00s)\n"),
            Some(TestStatus::Passed)
        );
        assert_eq!(
            status_from_output("test_sum", "tests/test_sum.py::test_sum PASSED\n"),
            Some(TestStatus::Passed)
        );
        assert_eq!(
            status_from_output("TestSum", "--- PASS: TestSum/case (0.00s)\n"),
            Some(TestStatus::Passed)
        );
        assert_eq!(
            status_from_output("sums", "  ✓ sums (2 ms)\n"),
            Some(TestStatus::Passed)
        );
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
            "python3 -m pytest -v"
        );
        assert!(all_for_path(Path::new("notes.tex")).is_none());
    }
}

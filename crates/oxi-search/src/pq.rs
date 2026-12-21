//! Motore di «Ricerca avanzata» (`plugins/search_results_plugin.py` dell'upstream):
//! ricerca nel testo in tre modalità (testo «smart» con AND/NOT, regex,
//! LIKE SQL), filtro dei risultati (grep AND/NOT, regex, LIKE), ricerca
//! nei file con glob e sostituzione su disco con scrittura atomica.
//!
//! Le regex hanno la semantica di Python (`oxi_regex::python_compat`),
//! come upstream; gli offset sono in **byte** dentro la riga.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use oxi_regex::python_compat::{self, CompiledRegex, Flags};
use oxi_regex::text_search::literal_search_source;

/// Come `_FILE_SEARCH_RESULT_LIMIT`.
pub const RESULT_LIMIT: usize = 10_000;
/// Come `_FILE_SEARCH_BATCH_SIZE`.
pub const BATCH_SIZE: usize = 100;
/// Come `_FILE_REPLACE_MAX_BYTES`.
pub const REPLACE_MAX_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Text,
    Regex,
    Like,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Text, Mode::Regex, Mode::Like];
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Mode::Text => "Testo (smart)",
            Mode::Regex => "Regex",
            Mode::Like => "LIKE (SQL)",
        })
    }
}

/// `_like_to_regex`: `%` → `.*`, `_` → `.`, il resto letterale.
pub fn like_source(pattern: &str) -> String {
    let mut out = String::new();
    for ch in pattern.chars() {
        match ch {
            '%' => out.push_str(".*"),
            '_' => out.push('.'),
            c => out.push_str(&literal_search_source(&c.to_string())),
        }
    }
    out
}

fn compile(source: &str, flags: Flags) -> Result<CompiledRegex, String> {
    CompiledRegex::new(source, flags).map_err(|e| e.to_string())
}

/// Errore della regex, o `None` se valida (indicatore in tempo reale).
pub fn regex_error(pattern: &str) -> Option<String> {
    compile(pattern, Flags::default()).err()
}

/// Tokenizza la query «smart»: parole separate da spazi (AND implicito),
/// prefisso `-`/`!` per escludere (NOT), virgolette doppie per una frase
/// esatta e `\` per letteralizzare il carattere successivo.
fn smart_tokens(query: &str) -> Vec<(bool, String)> {
    let chars: Vec<char> = query.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let mut negated = false;
        if chars[i] == '-' || chars[i] == '!' {
            negated = true;
            i += 1;
        }
        let mut word = String::new();
        let mut in_quotes = false;
        while i < chars.len() {
            let c = chars[i];
            if c == '\\' {
                if i + 1 < chars.len() {
                    i += 1;
                    word.push(chars[i]);
                } else {
                    word.push('\\');
                }
                i += 1;
                continue;
            }
            if c == '"' {
                in_quotes = !in_quotes;
                i += 1;
                continue;
            }
            if c.is_whitespace() && !in_quotes {
                break;
            }
            word.push(c);
            i += 1;
        }
        if !word.is_empty() {
            out.push((negated, word));
        }
    }
    out
}

/// Ricerca compilata.
pub struct Matcher {
    must: Vec<CompiledRegex>,
    not: Vec<CompiledRegex>,
    smart: bool,
    /// Pattern per evidenziare e sostituire (`_compile_query_pattern`).
    replace_source: String,
    replace: CompiledRegex,
    flags: Flags,
}

impl std::fmt::Debug for Matcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Matcher")
            .field("replace", &self.replace_source)
            .field("smart", &self.smart)
            .finish_non_exhaustive()
    }
}

impl Matcher {
    pub fn new(query: &str, mode: Mode, case: bool, word: bool) -> Result<Self, String> {
        if query.is_empty() {
            return Err("ricerca vuota".into());
        }
        let flags = Flags {
            case_insensitive: !case,
            dot_all: mode == Mode::Like,
            ..Flags::default()
        };
        let bounded = |source: String| {
            if word {
                format!(r"\b(?:{source})\b")
            } else {
                source
            }
        };
        let (must, not, smart, replace_source) = match mode {
            Mode::Regex => (
                vec![query.to_string()],
                Vec::new(),
                false,
                query.to_string(),
            ),
            Mode::Like => {
                let source = like_source(query);
                (vec![source.clone()], Vec::new(), false, source)
            }
            Mode::Text => {
                let tokens = smart_tokens(query);
                let mut must = Vec::new();
                let mut not = Vec::new();
                for (negated, word) in &tokens {
                    let source = bounded(literal_search_source(word));
                    if *negated {
                        not.push(source);
                    } else {
                        must.push(source);
                    }
                }
                if must.is_empty() && not.is_empty() {
                    // Solo spazi o segni di negazione: si cerca il testo
                    // così com'è.
                    must.push(literal_search_source(query));
                }
                let first = tokens
                    .iter()
                    .find(|(negated, _)| !*negated)
                    .map_or(query, |(_, word)| word.as_str());
                (must, not, true, bounded(literal_search_source(first)))
            }
        };
        let compile_all = |list: &[String]| -> Result<Vec<CompiledRegex>, String> {
            list.iter().map(|s| compile(s, flags)).collect()
        };
        Ok(Self {
            must: compile_all(&must)?,
            not: compile_all(&not)?,
            smart,
            replace: compile(&replace_source, flags)?,
            replace_source,
            flags,
        })
    }

    fn is_match(re: &CompiledRegex, line: &str) -> bool {
        re.is_match(line).unwrap_or(false)
    }

    /// Tutti i termini positivi presenti e nessun escluso (solo testo smart).
    fn matches_terms(&self, line: &str) -> bool {
        self.must.iter().all(|re| Self::is_match(re, line))
            && !self.not.iter().any(|re| Self::is_match(re, line))
    }

    /// Colonne (byte) dei risultati della riga: in modalità testo una sola
    /// per riga (tutte le parole presenti, nessuna esclusa), altrimenti una
    /// per occorrenza.
    pub fn columns(&self, line: &str) -> Vec<usize> {
        let mut out = Vec::new();
        self.for_each_column(line, |col| out.push(col));
        out
    }

    /// Come [`Self::columns`] ma senza allocare un vettore per riga.
    pub fn for_each_column(&self, line: &str, mut on_column: impl FnMut(usize)) {
        if self.smart {
            if !self.matches_terms(line) {
                return;
            }
            let col = self
                .must
                .first()
                .and_then(|re| re.find(line).ok().flatten())
                .map_or(0, |(start, _)| start);
            on_column(col);
            return;
        }
        let _ = self.must[0].find_iter(line, |start, _| on_column(start));
    }

    /// Occorrenza da evidenziare a partire da `col` (o la prima della riga).
    pub fn span_at(&self, line: &str, col: usize) -> Option<(usize, usize)> {
        let col = col.min(line.len());
        let found = if line.is_char_boundary(col) {
            self.replace.find_at(line, col).ok().flatten()
        } else {
            None
        };
        found
            .or_else(|| self.replace.find(line).ok().flatten())
            .filter(|(start, end)| end > start)
    }

    /// Tutte le occorrenze non vuote del pattern di sostituzione.
    pub fn spans(&self, text: &str) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let _ = self.replace.find_iter(text, |start, end| {
            if end > start {
                out.push((start, end));
            }
        });
        out
    }

    /// Sostituzione su un singolo frammento già selezionato (una riga o
    /// un'occorrenza), senza riapplicare i termini AND/NOT.
    pub fn replace_slice(&self, text: &str, replacement: &str) -> Result<(String, usize), String> {
        python_compat::sub(&self.replace_source, replacement, text, self.flags)
            .map(|r| (r.text, r.count))
            .map_err(|e| e.to_string())
    }

    /// Sostituisce nel testo **riga per riga**, con la stessa semantica
    /// della ricerca: in modalità Testo i termini AND/NOT decidono quali
    /// righe sono sostituite, e i fine riga (LF/CRLF) restano intatti.
    pub fn replace_all(&self, text: &str, replacement: &str) -> Result<(String, usize), String> {
        let mut out = String::with_capacity(text.len());
        let mut count = 0usize;
        for (index, part) in text.split('\n').enumerate() {
            if index > 0 {
                out.push('\n');
            }
            let (line, cr) = match part.strip_suffix('\r') {
                Some(line) => (line, "\r"),
                None => (part, ""),
            };
            if self.smart && !self.matches_terms(line) {
                out.push_str(line);
                out.push_str(cr);
                continue;
            }
            let (piece, replaced) = self.replace_slice(line, replacement)?;
            out.push_str(&piece);
            out.push_str(cr);
            count += replaced;
        }
        Ok((out, count))
    }

    /// Sostituisce solo l'occorrenza `start..end` (già trovata nel testo).
    pub fn replace_one(
        &self,
        text: &str,
        start: usize,
        end: usize,
        replacement: &str,
    ) -> Result<String, String> {
        let (piece, _) = self.replace_slice(&text[start..end], replacement)?;
        Ok(format!("{}{piece}{}", &text[..start], &text[end..]))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterMode {
    #[default]
    Grep,
    Regex,
    Like,
}

impl FilterMode {
    pub const ALL: [FilterMode; 3] = [FilterMode::Grep, FilterMode::Regex, FilterMode::Like];
}

impl std::fmt::Display for FilterMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            FilterMode::Grep => "Grep (AND/NOT)",
            FilterMode::Regex => "Regex",
            FilterMode::Like => "LIKE (SQL)",
        })
    }
}

/// Filtro «Filtra nei risultati» (sempre senza distinzione di maiuscole).
pub struct Filter {
    must: Vec<CompiledRegex>,
    not: Vec<CompiledRegex>,
}

impl Filter {
    /// `None` se vuoto o non valido (nessun filtro attivo).
    pub fn new(text: &str, mode: FilterMode) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let flags = Flags {
            case_insensitive: true,
            dot_all: mode == FilterMode::Like,
            ..Flags::default()
        };
        match mode {
            FilterMode::Regex => Some(Self {
                must: vec![compile(text, flags).ok()?],
                not: Vec::new(),
            }),
            FilterMode::Like => Some(Self {
                must: vec![compile(&like_source(text), flags).ok()?],
                not: Vec::new(),
            }),
            FilterMode::Grep => {
                let mut must = Vec::new();
                let mut not = Vec::new();
                for (negated, word) in smart_tokens(text) {
                    let re = compile(&literal_search_source(&word), flags).ok()?;
                    if negated { not.push(re) } else { must.push(re) }
                }
                (!must.is_empty() || !not.is_empty()).then_some(Self { must, not })
            }
        }
    }

    pub fn matches(&self, line: &str) -> bool {
        self.must
            .iter()
            .all(|re| re.is_match(line).unwrap_or(false))
            && !self.not.iter().any(|re| re.is_match(line).unwrap_or(false))
    }

    /// Porzioni da evidenziare (le parole escluse no).
    pub fn spans(&self, line: &str) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for re in &self.must {
            let _ = re.find_iter(line, |start, end| {
                if end > start {
                    out.push((start, end));
                }
            });
        }
        out.sort_unstable();
        out
    }
}

/// Un risultato: file, riga (da 0), colonna (byte), intervallo da
/// evidenziare nella riga e testo della riga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub file: PathBuf,
    pub line: usize,
    pub col: usize,
    pub span: (usize, usize),
    pub text: String,
}

/// Risultati di un testo già in memoria (documento o selezione).
pub fn search_lines<'a>(
    matcher: &Matcher,
    file: &Path,
    lines: impl Iterator<Item = (usize, &'a str)>,
) -> Vec<Hit> {
    search_lines_limit(matcher, file, lines, RESULT_LIMIT)
}

/// Come [`search_lines`] con un limite esplicito (per «Carica altri»).
pub fn search_lines_limit<'a>(
    matcher: &Matcher,
    file: &Path,
    lines: impl Iterator<Item = (usize, &'a str)>,
    limit: usize,
) -> Vec<Hit> {
    let mut out = Vec::new();
    for (line, text) in lines {
        let mut hit = false;
        matcher.for_each_column(text, |col| {
            if out.len() < limit {
                let span = matcher
                    .span_at(text, col)
                    .unwrap_or((col.min(text.len()), col.min(text.len())));
                out.push(Hit {
                    file: file.to_path_buf(),
                    line,
                    col,
                    span,
                    text: text.to_string(),
                });
                hit = true;
            }
        });
        if hit && out.len() >= limit {
            return out;
        }
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesOutcome {
    pub files: usize,
    pub results: usize,
    pub limited: bool,
    pub cancelled: bool,
    pub error: String,
}

/// Evento della ricerca nei file.
#[derive(Debug, Clone)]
pub enum FilesEvent {
    Batch(Vec<Hit>),
    Progress(usize),
}

fn hidden_below(path: &Path, base: &Path) -> bool {
    path.strip_prefix(base).is_ok_and(|rel| {
        rel.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    })
}

/// Il glob come `Path.glob`/`rglob`: senza `/` si confronta il nome del
/// file, con `/` il percorso relativo alla base.
fn glob_matcher(glob: &str) -> Result<(globset::GlobMatcher, bool), String> {
    let glob = if glob.trim().is_empty() {
        "*"
    } else {
        glob.trim()
    };
    let by_path = glob.contains('/');
    let matcher = globset::GlobBuilder::new(glob)
        .literal_separator(true)
        .build()
        .map_err(|e| e.to_string())?
        .compile_matcher();
    Ok((matcher, by_path))
}

/// Quali file: glob (vuoto = tutti), sottocartelle, file nascosti ed
/// esclusioni (glob separati da spazi o virgole).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub glob: String,
    pub recursive: bool,
    pub hidden: bool,
    pub exclude: String,
    /// File aperti da visitare per primi (tempo al primo risultato).
    pub priority: Vec<PathBuf>,
}

/// Cartelle sempre saltate nella ricerca nei file: le stesse di Find in
/// Files, più `target`.
fn skipped_dir(name: &str) -> bool {
    name == "target" || crate::SKIP_SEARCH_DIRS.contains(&name)
}

fn exclude_matchers(exclude: &str) -> Result<Vec<(globset::GlobMatcher, bool)>, String> {
    let mut out = Vec::new();
    for pattern in exclude
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|pattern| !pattern.is_empty())
    {
        let by_path = pattern.contains('/');
        let matcher = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .map_err(|e| format!("esclusione non valida «{pattern}»: {e}"))?
            .compile_matcher();
        out.push((matcher, by_path));
    }
    Ok(out)
}

fn excluded(rel: &Path, matchers: &[(globset::GlobMatcher, bool)]) -> bool {
    matchers.iter().any(|(matcher, by_path)| {
        if *by_path {
            matcher.is_match(rel)
        } else {
            rel.components()
                .any(|component| matcher.is_match(component.as_os_str()))
        }
    })
}

/// Cerca nei file della base (o nel file indicato), un thread a parte.
pub fn search_files(
    base: &Path,
    scope: &Scope,
    matcher: &Matcher,
    limit: usize,
    cancel: &AtomicBool,
    mut on_event: impl FnMut(FilesEvent),
) -> FilesOutcome {
    let (glob, recursive, hidden) = (scope.glob.as_str(), scope.recursive, scope.hidden);
    let mut outcome = FilesOutcome::default();
    let (globber, by_path) = match glob_matcher(glob) {
        Ok(g) => g,
        Err(e) => {
            outcome.error = e;
            return outcome;
        }
    };
    let excludes = match exclude_matchers(&scope.exclude) {
        Ok(matchers) => matchers,
        Err(error) => {
            outcome.error = error;
            return outcome;
        }
    };
    let candidates: Box<dyn Iterator<Item = PathBuf>> = if base.is_file() {
        Box::new(std::iter::once(base.to_path_buf()))
    } else {
        let mut walk = ignore::WalkBuilder::new(base);
        walk.standard_filters(false)
            .hidden(!hidden)
            .follow_links(false);
        if !recursive && !by_path {
            walk.max_depth(Some(1));
        }
        let base = base.to_path_buf();
        Box::new(
            walk.build()
                .filter_map(Result::ok)
                .filter_map(move |entry| {
                    let path = entry.into_path();
                    let rel = path.strip_prefix(&base).ok()?.to_path_buf();
                    if rel
                        .components()
                        .any(|component| component.as_os_str().to_str().is_some_and(skipped_dir))
                        || excluded(&rel, &excludes)
                    {
                        return None;
                    }
                    let ok = if by_path {
                        globber.is_match(&rel)
                    } else {
                        path.file_name().is_some_and(|n| globber.is_match(n))
                    };
                    ok.then_some(path)
                }),
        )
    };
    let mut files: Vec<PathBuf> = candidates
        .filter(|path| path.is_file() && (hidden || !hidden_below(path, base)))
        .collect();
    if !scope.priority.is_empty() {
        files.sort_by_key(|path| {
            !scope
                .priority
                .iter()
                .any(|prio| prio == path || prio.canonicalize().ok().is_some_and(|p| p == *path))
        });
    }
    outcome.files = files.len();
    if files.is_empty() {
        outcome.cancelled = cancel.load(Ordering::Relaxed);
        return outcome;
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .min(4)
        .min(files.len());
    let next_file = std::sync::atomic::AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    let (sender, receiver) = std::sync::mpsc::channel::<(usize, Vec<Hit>)>();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let sender = sender.clone();
            let files = &files;
            let next_file = &next_file;
            let stop = &stop;
            scope.spawn(move || {
                loop {
                    if cancel.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let index = next_file.fetch_add(1, Ordering::Relaxed);
                    if index >= files.len() {
                        break;
                    }
                    let hits = file_hits(&files[index], matcher, limit, cancel, stop);
                    if sender.send((index, hits)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        let mut pending = std::collections::BTreeMap::new();
        let mut next_emit = 0usize;
        let mut batch = Vec::new();
        while let Ok((index, hits)) = receiver.recv() {
            pending.insert(index, hits);
            while let Some(mut hits) = pending.remove(&next_emit) {
                for hit in hits.drain(..) {
                    if outcome.results >= limit {
                        outcome.limited = true;
                        stop.store(true, Ordering::Relaxed);
                        break;
                    }
                    batch.push(hit);
                    outcome.results += 1;
                    if batch.len() >= BATCH_SIZE {
                        on_event(FilesEvent::Batch(std::mem::take(&mut batch)));
                    }
                    if outcome.results >= limit {
                        outcome.limited = true;
                        stop.store(true, Ordering::Relaxed);
                    }
                }
                next_emit += 1;
                if outcome.limited {
                    break;
                }
                if next_emit % 25 == 0 {
                    on_event(FilesEvent::Progress(next_emit));
                }
            }
            if outcome.limited {
                break;
            }
        }
        if !batch.is_empty() {
            on_event(FilesEvent::Batch(batch));
        }
    });
    outcome.cancelled = cancel.load(Ordering::Relaxed) && !outcome.limited;
    outcome
}

/// Cerca in un singolo file, riga per riga, fermandosi al limite o
/// all'annullamento. Usata dai worker paralleli.
fn file_hits(
    path: &Path,
    matcher: &Matcher,
    limit: usize,
    cancel: &AtomicBool,
    stop: &AtomicBool,
) -> Vec<Hit> {
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut reader = std::io::BufReader::with_capacity(64 * 1024, file);
    let mut head = Vec::new();
    while head.len() < 8192 {
        let Ok(filled) = std::io::BufRead::fill_buf(&mut reader) else {
            break;
        };
        if filled.is_empty() {
            break;
        }
        let take = filled.len().min(8192 - head.len());
        head.extend_from_slice(&filled[..take]);
        std::io::BufRead::consume(&mut reader, take);
    }
    if head.contains(&0) {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut index = 0usize;
    let process = |raw: &[u8], index: usize, hits: &mut Vec<Hit>| -> bool {
        if cancel.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) {
            return true;
        }
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        let line = String::from_utf8_lossy(raw);
        let mut stop_here = false;
        matcher.for_each_column(&line, |col| {
            if stop_here || hits.len() >= limit {
                stop_here = true;
                return;
            }
            let span = matcher
                .span_at(&line, col)
                .unwrap_or((col.min(line.len()), col.min(line.len())));
            hits.push(Hit {
                file: path.to_path_buf(),
                line: index,
                col,
                span,
                text: line.to_string(),
            });
            if hits.len() >= limit {
                stop_here = true;
            }
        });
        stop_here
    };
    let mut carry: Vec<u8> = Vec::new();
    let mut chunks = head.split(|byte| *byte == b'\n').peekable();
    let mut saw_line = false;
    while let Some(chunk) = chunks.next() {
        if chunks.peek().is_none() {
            carry.extend_from_slice(chunk);
            break;
        }
        saw_line = true;
        if process(chunk, index, &mut hits) {
            return hits;
        }
        index += 1;
    }
    if !saw_line && head.is_empty() {
        // File vuoto: `split('\n')` produce una riga vuota.
        let _ = process(&[], 0, &mut hits);
        return hits;
    }
    loop {
        if cancel.load(Ordering::Relaxed) || stop.load(Ordering::Relaxed) {
            break;
        }
        let mut line = std::mem::take(&mut carry);
        match std::io::BufRead::read_until(&mut reader, b'\n', &mut line) {
            Ok(0) => {
                if !line.is_empty() {
                    let _ = process(&line, index, &mut hits);
                }
                break;
            }
            Ok(_) => {
                let had_newline = line.last() == Some(&b'\n');
                if had_newline {
                    line.pop();
                }
                if process(&line, index, &mut hits) {
                    break;
                }
                index += 1;
                if !had_newline {
                    carry = line;
                }
            }
            Err(_) => break,
        }
    }
    hits
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplaceOutcome {
    pub count: usize,
    pub changed: Vec<PathBuf>,
    pub errors: Vec<String>,
    pub cancelled: bool,
}

fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    a.len() == b.len() && a.modified().ok() == b.modified().ok() && {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            a.ino() == b.ino()
        }
        #[cfg(not(unix))]
        {
            true
        }
    }
}

fn replace_file(path: &Path, matcher: &Matcher, replacement: &str) -> Result<usize, String> {
    let link = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if link.file_type().is_symlink() || !link.is_file() {
        return Err("non è un file normale".into());
    }
    if link.len() > REPLACE_MAX_BYTES {
        return Err(format!(
            "oltre il limite di sicurezza ({REPLACE_MAX_BYTES} byte)"
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes[..bytes.len().min(8192)].contains(&0) {
        return Err("file binario (byte NUL): saltato".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "non è UTF-8: saltato".to_string())?;
    let (new_text, count) = matcher.replace_all(&text, replacement)?;
    if count == 0 {
        return Ok(0);
    }
    let changed = || -> Result<(), String> {
        let now = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if same_file(&now, &link) {
            Ok(())
        } else {
            Err("il file è cambiato durante la sostituzione".into())
        }
    };
    changed()?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    use std::sync::atomic::AtomicU64;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = dir.join(format!(
        ".{name}.oxipq-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let write = || -> std::io::Result<()> {
        use std::io::Write;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        let mut file = options.open(&temp)?;
        file.write_all(new_text.as_bytes())?;
        file.sync_all()?;
        std::fs::set_permissions(&temp, link.permissions())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(&temp);
        return Err(e.to_string());
    }
    if let Err(e) = changed() {
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    std::fs::rename(&temp, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        e.to_string()
    })?;
    Ok(count)
}

/// Sostituisce su disco in ogni file (scrittura atomica, file binari,
/// non UTF-8, collegamenti e file cambiati nel frattempo saltati).
pub fn replace_in_files(
    files: &[PathBuf],
    matcher: &Matcher,
    replacement: &str,
    cancel: &AtomicBool,
) -> ReplaceOutcome {
    let mut outcome = ReplaceOutcome::default();
    for path in files {
        if cancel.load(Ordering::Relaxed) {
            outcome.cancelled = true;
            break;
        }
        match replace_file(path, matcher, replacement) {
            Ok(0) => {}
            Ok(count) => {
                outcome.count += count;
                outcome.changed.push(path.clone());
            }
            Err(e) => outcome.errors.push(format!("{}: {e}", path.display())),
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_mode_is_and_not_and_regex_like_report_every_match() {
        let m = Matcher::new("foo -bar", Mode::Text, false, false).unwrap();
        assert_eq!(m.columns("x FOO y"), vec![2]);
        assert!(m.columns("foo bar").is_empty());
        assert!(m.columns("nothing").is_empty());
        let both = Matcher::new("alfa beta", Mode::Text, false, false).unwrap();
        assert_eq!(both.columns("beta e alfa"), vec![7]);
        assert!(both.columns("solo alfa").is_empty());
        let word = Matcher::new("foo", Mode::Text, true, true).unwrap();
        assert!(word.columns("foobar").is_empty());
        assert!(word.columns("a Foo").is_empty(), "maiuscole distinte");
        assert_eq!(word.columns("a foo"), vec![2]);
        let re = Matcher::new(r"\d+", Mode::Regex, false, false).unwrap();
        assert_eq!(re.columns("a1 b22 c333"), vec![1, 4, 8]);
        let like = Matcher::new("a_c%", Mode::Like, false, false).unwrap();
        assert_eq!(like.columns("xxABCdef"), vec![2]);
        assert!(Matcher::new("(", Mode::Regex, false, false).is_err());
        assert!(regex_error("(").is_some() && regex_error("a+").is_none());
        // Sostituzione con i gruppi alla Python.
        let re = Matcher::new(r"(\w+)@(\w+)", Mode::Regex, false, false).unwrap();
        assert_eq!(
            re.replace_all("ada@x e bo@y", r"\2:\1").unwrap(),
            ("x:ada e y:bo".to_string(), 2)
        );
        assert_eq!(re.span_at("zz ada@x", 0), Some((3, 8)));
        assert_eq!(re.replace_one("a@b c@d", 4, 7, r"\1").unwrap(), "a@b c");
        // Varianti tipografiche come upstream.
        let dots = Matcher::new("...", Mode::Text, false, false).unwrap();
        assert_eq!(dots.columns("x…"), vec![1]);
        // Frasi esatte e escape in modalità testo.
        let phrase = Matcher::new("\"ciao mondo\" -addio", Mode::Text, false, false).unwrap();
        assert_eq!(phrase.columns("x ciao mondo y"), vec![2]);
        assert!(phrase.columns("ciao  mondo").is_empty());
        assert!(phrase.columns("ciao mondo addio").is_empty());
        let escaped = Matcher::new(r#"\-foo \"bar\""#, Mode::Text, false, false).unwrap();
        assert_eq!(escaped.columns("x -foo \"bar\" y"), vec![2]);
        assert!(escaped.columns("x foo bar y").is_empty());
    }

    #[test]
    fn replace_uses_the_same_line_semantics_as_search() {
        // Testo smart: si sostituisce solo sulle righe che soddisfano
        // AND/NOT, mai sulle righe escluse da -gamma.
        let smart = Matcher::new("alfa beta -gamma", Mode::Text, false, false).unwrap();
        let (out, count) = smart
            .replace_all(
                "alfa beta\nbeta alfa gamma\nalfa solo\nalfa beta gamma",
                "X",
            )
            .unwrap();
        assert_eq!(out, "X beta\nbeta alfa gamma\nalfa solo\nalfa beta gamma");
        assert_eq!(count, 1);
        // Regex: ancore per riga e fine riga preservati.
        let anchored = Matcher::new("^alfa", Mode::Regex, false, false).unwrap();
        let (out, count) = anchored
            .replace_all("alfa uno\r\nalfa due\r\n", "X")
            .unwrap();
        assert_eq!(out, "X uno\r\nX due\r\n");
        assert_eq!(count, 2);
        // LIKE: % non attraversa gli a capo nella sostituzione.
        let like = Matcher::new("a%b", Mode::Like, false, false).unwrap();
        let (out, count) = like.replace_all("a\nb", "X").unwrap();
        assert_eq!((out.as_str(), count), ("a\nb", 0));
    }

    #[test]
    fn filters() {
        let f = Filter::new("Alfa -beta", FilterMode::Grep).unwrap();
        assert!(f.matches("ALFA gamma") && !f.matches("alfa BETA") && !f.matches("gamma"));
        assert_eq!(f.spans("x alfa alfa"), vec![(2, 6), (7, 11)]);
        assert!(Filter::new("  ", FilterMode::Grep).is_none());
        assert!(Filter::new("(", FilterMode::Regex).is_none());
        let like = Filter::new("%.rs", FilterMode::Like).unwrap();
        assert!(like.matches("MAIN.RS"));
    }

    #[test]
    fn files_glob_hidden_binary_limit_and_replace() {
        let dir = std::env::temp_dir().join(format!("oxi-pq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(dir.join(".nascosta")).unwrap();
        std::fs::create_dir_all(dir.join("node_modules")).unwrap();
        std::fs::create_dir_all(dir.join("target")).unwrap();
        std::fs::write(dir.join("a.txt"), "uno foo\ndue\r\nfoo foo\n").unwrap();
        std::fs::write(dir.join("sub/b.txt"), "foo\n").unwrap();
        std::fs::write(dir.join("sub/c.md"), "foo\n").unwrap();
        std::fs::write(dir.join(".nascosta/d.txt"), "foo\n").unwrap();
        std::fs::write(dir.join("node_modules/n.txt"), "foo\n").unwrap();
        std::fs::write(dir.join("target/t.txt"), "foo\n").unwrap();
        std::fs::write(dir.join("e.bin"), b"foo\0foo").unwrap();
        let m = Matcher::new("foo", Mode::Regex, false, false).unwrap();
        let cancel = AtomicBool::new(false);
        let run = |glob: &str, recursive: bool, hidden: bool, limit: usize| {
            run_scope(&dir, glob, recursive, hidden, "", &m, limit, &cancel)
        };
        let (out, hits) = run("*.txt", false, false, RESULT_LIMIT);
        assert_eq!((out.files, out.results), (1, 3));
        assert_eq!(hits[2].line, 2);
        assert_eq!(hits[2].col, 4);
        assert_eq!(hits[2].span, (4, 7));
        let (out, _) = run("*.txt", true, false, RESULT_LIMIT);
        assert_eq!(out.files, 2, "node_modules e target si saltano");
        let (out, _) = run("*.txt", true, true, RESULT_LIMIT);
        assert_eq!(out.files, 3, "nascosti inclusi");
        let (out, _) = run("", true, false, RESULT_LIMIT);
        assert_eq!(out.results, 5, "il binario si salta");
        let (out, _) = run("sub/*.md", false, false, RESULT_LIMIT);
        assert_eq!(out.files, 1);
        let (out, hits) = run("*", true, false, 2);
        assert!(out.limited && hits.len() == 2);
        // Esclusioni personalizzate.
        let (out, _) = run_scope(
            &dir,
            "*.txt",
            true,
            false,
            "sub/*",
            &m,
            RESULT_LIMIT,
            &cancel,
        );
        assert_eq!(out.files, 1, "sub/b.txt escluso");
        let (out, hits) = run_scope(&dir, "*.md", true, false, "c.md", &m, RESULT_LIMIT, &cancel);
        assert_eq!((out.files, hits.len()), (0, 0));

        let files = vec![dir.join("a.txt"), dir.join("sub/b.txt"), dir.join("e.bin")];
        let out = replace_in_files(&files, &m, "bar", &cancel);
        assert_eq!(out.count, 4);
        assert_eq!(out.changed.len(), 2);
        assert_eq!(out.errors.len(), 1, "{:?}", out.errors);
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "uno bar\ndue\r\nbar bar\n",
            "a capo CRLF intatti"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[allow(clippy::too_many_arguments)]
    fn run_scope(
        dir: &Path,
        glob: &str,
        recursive: bool,
        hidden: bool,
        exclude: &str,
        matcher: &Matcher,
        limit: usize,
        cancel: &AtomicBool,
    ) -> (FilesOutcome, Vec<Hit>) {
        let mut hits = Vec::new();
        let scope = Scope {
            glob: glob.to_string(),
            recursive,
            hidden,
            exclude: exclude.to_string(),
            priority: Vec::new(),
        };
        let out = search_files(dir, &scope, matcher, limit, cancel, |e| {
            if let FilesEvent::Batch(b) = e {
                hits.extend(b);
            }
        });
        (out, hits)
    }
}

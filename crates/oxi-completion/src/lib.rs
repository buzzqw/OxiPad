//! Motore di completamento locale (port dei livelli upstream
//! `editor/autocomplete.py`): parole documento/tutti i tab, snippet,
//! dizionari API statici, comandi pacchetti via CWL, comandi custom
//! dell'indice LaTeX e contesti speciali (`\begin{}`, opzioni `[...]`,
//! argomenti `\ref{}`, `\cite{}`, `\usepackage{}`, percorsi file).
//! Il completamento LSP resta un livello separato, richiesto solo
//! quando abilitato nelle Preferenze.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use oxi_cwl::CwlModel;
use oxi_latex::index::LatexIndex;

pub mod code;
pub mod data;
pub mod matching;

pub const MAX_CANDIDATES: usize = 80;

/// Una voce del popup di completamento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Testo mostrato.
    pub label: String,
    /// Testo inserito al posto del prefisso.
    pub insert: String,
    /// Descrizione secondaria mostrata nel popup.
    pub detail: String,
    /// Offset in byte dentro `insert` dove atterra il cursore.
    pub caret_at: Option<usize>,
    /// Lunghezza da selezionare a `caret_at` (tabstop snippet).
    pub select_len: usize,
    /// Tabstop snippet (offset relativi, in ordine di visita Tab).
    pub tabstops: Vec<(usize, usize)>,
    /// Sorgente della voce (debug e test).
    pub kind: &'static str,
    /// Indice in `State::lsp_completions` per le voci LSP.
    pub lsp_index: Option<usize>,
}

impl Candidate {
    fn new(label: String, insert: String, detail: String, kind: &'static str) -> Self {
        let (caret_at, tabstops) = if insert.starts_with('\\') {
            (caret_inside_pairs(&insert), argument_stops(&insert))
        } else {
            (None, Vec::new())
        };
        Self {
            label,
            insert,
            detail,
            caret_at,
            select_len: 0,
            tabstops,
            kind,
            lsp_index: None,
        }
    }
}

/// Contesto editoriale rilevato sulla riga prima del cursore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detected {
    /// Parola/comando generico: prefisso `[\\w\\]*$`.
    Word,
    /// `\begin{prefix` / `\end{prefix`.
    Environment { is_end: bool },
    /// Dentro `[...]` ancora aperta dopo un comando/ambiente.
    Options { command: String },
    /// Dentro `\cmd{prefix` (argomento contestuale).
    Brace { command: String },
    /// `\begin{minted}{prefix` o `\mintinline{...}{prefix`: linguaggio.
    CodeLanguage,
    /// `language=prefix` in `\lstset{...}`.
    ListingsLanguage,
}

/// Risultato del rilevamento: contesto, prefisso e inizio (byte nella
/// riga) della porzione da sostituire.
#[derive(Debug, Clone)]
pub struct DetectedContext {
    pub detected: Detected,
    pub prefix: String,
    pub replace_start_in_line: usize,
}

fn word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '\\' || ch == '@'
}

/// Ultimo indice (in byte) di `needle` in `haystack`.
fn rfind(haystack: &str, needle: &str) -> Option<usize> {
    haystack.rfind(needle)
}

fn last_token_start(line: &str) -> usize {
    let mut start = line.len();
    for (index, ch) in line.char_indices().rev() {
        if ch == '\\' {
            // Il backslash apre un comando: fa parte del token e lo chiude.
            return index;
        }
        if word_char(ch) {
            start = index;
        } else {
            break;
        }
    }
    start
}

/// Token del testo per le parole del documento: lettere, cifre, `_` e `@`,
/// con al più un `\\` iniziale (comando). Upstream usava `[\w\\]{2,}`,
/// che attaccava il `\\\\` di fine riga alla parola (`incantatore\\\\`
/// tra i suggerimenti); qui un backslash chiude la parola e ne apre una
/// nuova. Solo token di almeno 2 caratteri.
fn word_tokens(text: &str) -> impl Iterator<Item = &str> {
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        loop {
            let (start, first) = chars.next()?;
            if !word_char(first) {
                continue;
            }
            let mut end = start + first.len_utf8();
            let mut count = 1usize;
            // Il nome di un comando TeX è fatto di sole lettere (e `@`):
            // `\\pm2` è `\\pm` seguito da 2, non un comando `\\pm2`.
            let command = first == '\\';
            while let Some(&(index, ch)) = chars.peek() {
                if ch == '\\' || !word_char(ch) {
                    break;
                }
                if command && !(ch.is_alphabetic() || ch == '@') {
                    break;
                }
                end = index + ch.len_utf8();
                count += 1;
                chars.next();
            }
            if count >= 2 {
                return Some(&text[start..end]);
            }
        }
    })
}

/// Vero se nel testo resta una `{` non chiusa.
fn has_open_brace(text: &str) -> bool {
    let mut depth = 0i32;
    for ch in text.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth > 0
}

/// Rileva il contesto di completamento dalla riga prima del cursore
/// (equivalente di `_show_context_completion` + `_completion_prefix`
/// upstream). `rest_of_line` serve solo per `\usepackage[opts]{pkg}`.
#[must_use]
pub fn detect_context(line_before_caret: &str) -> Option<DetectedContext> {
    let line = line_before_caret;
    // 1) Opzioni in una `[` ancora aperta dopo `\comando` o `\begin{env}`.
    // Un comando con graffa aperta dentro la `[` (`\\item[\\textbf{`) è
    // un argomento, non un'opzione: lo gestisce il punto 4.
    if let Some(start) = rfind(line, "[")
        && line
            .get(start + 1..)
            .is_some_and(|rest| !rest.contains(']') && !has_open_brace(rest))
    {
        let before = &line[..start];
        let command = command_before_bracket(before);
        if let Some(command) = command {
            let token_start = line[start + 1..]
                .rfind(',')
                .map_or(start + 1, |comma| start + 1 + comma + 1);
            let prefix = line[token_start..].trim_start().to_string();
            let replace =
                token_start + (line[token_start..].len() - line[token_start..].trim_start().len());
            return Some(DetectedContext {
                detected: Detected::Options { command },
                prefix,
                replace_start_in_line: replace,
            });
        }
    }
    // 2) Nome ambiente in \begin{...} / \end{...} (anche senza '{').
    for (word, is_end) in [("begin", false), ("end", true)] {
        let needle = format!("\\{word}{{");
        if let Some(open) = rfind(line, &needle) {
            let prefix = &line[open + needle.len()..];
            if !prefix.contains('}') {
                return Some(DetectedContext {
                    detected: Detected::Environment { is_end },
                    prefix: prefix.to_string(),
                    replace_start_in_line: open + needle.len(),
                });
            }
        }
    }
    // 3) Minted: \begin{minted}{linguaggio
    if let Some(open) = rfind(line, "\\begin{minted}") {
        let rest = &line[open + "\\begin{minted}".len()..];
        let rest = rest.strip_prefix('[').map_or(rest, |after| {
            after.find(']').map_or(after, |close| &after[close + 1..])
        });
        if let Some(prefix) = rest.strip_prefix('{') {
            return Some(DetectedContext {
                detected: Detected::CodeLanguage,
                prefix: prefix.to_string(),
                replace_start_in_line: line.len() - prefix.len(),
            });
        }
    }
    // 3a) Argomento obbligatorio dopo \begin{env}{...} (o [opts]{...}):
    // `\begin{multicols}{` -> valori dell'argomento (Brace sull'ambiente).
    if let Some(open) = rfind(line, "\\begin{") {
        let rest = &line[open + "\\begin{".len()..];
        if let Some(close) = rest.find('}') {
            let env = &rest[..close];
            let mut after = &rest[close + 1..];
            if let Some(bracket) = after.strip_prefix('[')
                && let Some(end) = bracket.find(']')
            {
                after = &after[end + 2..];
            }
            if let Some(prefix) = after.strip_prefix('{')
                && !prefix.contains('}')
                && !env.is_empty()
            {
                return Some(DetectedContext {
                    detected: Detected::Brace {
                        command: env.to_string(),
                    },
                    prefix: prefix.to_string(),
                    replace_start_in_line: line.len() - prefix.len(),
                });
            }
        }
    }
    // 3b) \mintinline{linguaggio}{...} / \mint{linguaggio}{...}
    for cmd in ["mint", "mintinline", "inputminted", "newminted"] {
        let needle = format!("\\{cmd}{{");
        if let Some(open) = rfind(line, &needle) {
            let prefix = &line[open + needle.len()..];
            if !prefix.contains('}') {
                return Some(DetectedContext {
                    detected: Detected::CodeLanguage,
                    prefix: prefix.to_string(),
                    replace_start_in_line: open + needle.len(),
                });
            }
        }
    }
    // 3c) language= in \lstset{...}
    if let Some(eq) = line.rfind("language") {
        let after = &line[eq + "language".len()..];
        if after.trim_start().starts_with('=') && line[..eq].contains("\\lstset") {
            let value_start = eq + "language".len() + after.len() - after.trim_start().len() + 1;
            if value_start <= line.len() {
                let prefix = &line[value_start.min(line.len())..];
                return Some(DetectedContext {
                    detected: Detected::ListingsLanguage,
                    prefix: prefix.to_string(),
                    replace_start_in_line: eq,
                });
            }
        }
    }
    // 4) Argomento \cmd{...} (con eventuali [opzioni] in mezzo).
    if let Some(found) = brace_context(line) {
        // Dentro gli argomenti di comandi che *definiscono* comandi
        // (\newcommand{\foo}, \newenvironment{...}) si completano
        // ancora i comandi disponibili.
        if let Detected::Brace { command } = &found.detected
            && matches!(
                command.as_str(),
                "newcommand"
                    | "renewcommand"
                    | "providecommand"
                    | "DeclareRobustCommand"
                    | "newenvironment"
                    | "renewenvironment"
                    | "DeclareMathOperator"
                    | "DeclareMathOperator*"
                    | "NewDocumentCommand"
                    | "RenewDocumentCommand"
                    | "NewDocumentEnvironment"
                    | "lstnewenvironment"
            )
            && found.prefix.trim_start().starts_with('\\')
        {
            let trimmed = found.prefix.trim_start().to_string();
            let offset = found.prefix.len() - found.prefix.trim_start().len();
            return Some(DetectedContext {
                detected: Detected::Word,
                prefix: trimmed,
                replace_start_in_line: found.replace_start_in_line + offset,
            });
        }
        return Some(found);
    }
    // 5) \begin / \end ancora senza '{' (popup ambienti dedicato).
    let start = last_token_start(line);
    let word = &line[start..];
    if let Some(name) = word.strip_prefix('\\') {
        let is_end = "end".starts_with(name) && !name.is_empty();
        if name.len() >= 2 && ("begin".starts_with(name) || "end".starts_with(name)) {
            // Si sostituisce il token parziale (`\\beg`): l'accettazione
            // inserisce `\\begin{env}` intero.
            return Some(DetectedContext {
                detected: Detected::Environment { is_end },
                prefix: String::new(),
                replace_start_in_line: start,
            });
        }
    }
    // 6) Generico: parola/comando corrente.
    let start = last_token_start(line);
    Some(DetectedContext {
        detected: Detected::Word,
        prefix: line[start..].to_string(),
        replace_start_in_line: start,
    })
}

fn command_before_bracket(before: &str) -> Option<String> {
    let trimmed = before.trim_end();
    // \begin{env}[
    if let Some(env_open) = trimmed.rfind("\\begin{")
        && trimmed.ends_with('}')
    {
        let env = &trimmed[env_open + "\\begin{".len()..trimmed.len() - 1];
        return Some(format!("\\begin{{{env}}}"));
    }
    // \comando[
    let start = last_token_start(trimmed);
    let token = &trimmed[start..];
    if token.starts_with('\\') && token.len() > 1 {
        return Some(token.to_string());
    }
    None
}

fn brace_context(line: &str) -> Option<DetectedContext> {
    let open = rfind(line, "{")?;
    let after = &line[open + 1..];
    if after.contains('}') {
        return None;
    }
    let before = &line[..open];
    // Facoltativi [..] fra comando e graffa.
    let before = if before.ends_with(']') {
        let bracket = rfind(before, "[")?;
        &before[..bracket]
    } else {
        before
    };
    let before = before.trim_end();
    let start = last_token_start(before);
    let token = &before[start..];
    let name = token.strip_prefix('\\')?;
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '@') {
        return None;
    }
    let last_comma = after.rfind(',').map_or(0, |comma| comma + 1);
    let raw = &after[last_comma..];
    let prefix = raw.trim_start().to_string();
    let replace = open + 1 + last_comma + (raw.len() - raw.trim_start().len());
    Some(DetectedContext {
        detected: Detected::Brace {
            command: name.to_string(),
        },
        prefix,
        replace_start_in_line: replace,
    })
}

/// Posizione del cursore dentro la prima coppia vuota `{}`/`[]`/`()`
/// di un inserimento LaTeX (come `_place_caret_inside_completion`).
#[must_use]
pub fn caret_inside_pairs(insert: &str) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for pair in ["{}", "[]", "()"] {
        if let Some(index) = insert.find(pair) {
            let candidate = (index, index + 1);
            if best.is_none_or(|current| candidate.0 < current.0) {
                best = Some(candidate);
            }
        }
    }
    best.map(|(_, at)| at)
}

/// Tabstop per un comando con più argomenti: dentro ogni coppia vuota
/// `{}`/`[]`, in ordine, più la fine dell'inserimento, così Tab passa
/// all'argomento successivo e infine esce dal comando. Con un solo
/// argomento nessun tabstop (Tab resta il tasto normale).
fn argument_stops(insert: &str) -> Vec<(usize, usize)> {
    let stops: Vec<(usize, usize)> = insert
        .match_indices("{}")
        .chain(insert.match_indices("[]"))
        .map(|(at, _)| (at + 1, 0))
        .collect();
    if stops.len() < 2 {
        return Vec::new();
    }
    let mut stops = stops;
    stops.sort_unstable();
    stops.push((insert.len(), 0));
    stops
}

/// Estrae le parole del documento (`[\w\\]{2,}` upstream, deduplicate
/// in ordine di apparizione).
#[must_use]
#[cfg(test)]
pub fn extract_words(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    word_tokens(text)
        .filter(|word| seen.insert(*word))
        .map(str::to_string)
        .collect()
}

/// Come [`extract_words`] ma conserva le occorrenze reali di ogni
/// token nel documento (`token -> n`, solo token da ≥2 caratteri,
/// stessa tokenizzazione). È il segnale `docfreq` di
/// [`Scoring`]: nessun ranking per frequenze esisteva upstream
/// (le parole documento erano un insieme), è un miglioramento
/// locale, non un port.
/// Usata dal glue per alimentare `Scoring::docfreq` (wiring in
/// `main.rs`, vedi `candidates_with_scoring`).
#[allow(dead_code)]
#[must_use]
pub fn extract_word_counts(text: &str) -> HashMap<String, u32> {
    let mut counts: HashMap<String, u32> = HashMap::new();
    for word in word_tokens(text) {
        // Nessuna allocazione per le parole già viste.
        if let Some(count) = counts.get_mut(word) {
            *count += 1;
        } else {
            counts.insert(word.to_string(), 1);
        }
    }
    counts
}

/// Parole del documento tenute aggiornate a blocchi: il testo si divide in
/// blocchi di ~32 KB chiusi a fine riga, e a ogni modifica si rianalizzano
/// solo i blocchi il cui contenuto è cambiato (riconosciuti per hash).
/// Prima ogni tasto rileggeva tutto il documento: 70–230 ms per tasto su
/// OBSSv2.tex (3 MB), misurati nell'app vera.
#[derive(Debug, Default)]
pub struct WordIndex {
    revision: Option<u64>,
    /// Hash e lunghezza dei blocchi del testo, in ordine.
    chunks: Vec<(u64, usize)>,
    /// Conteggi di ogni blocco presente, per hash.
    chunk_counts: HashMap<u64, HashMap<String, u32>>,
    /// Somma dei conteggi di tutti i blocchi.
    counts: Arc<HashMap<String, u32>>,
    /// Gli stessi conteggi per parola in minuscolo.
    lower: Arc<HashMap<String, u32>>,
    /// Parole distinte in ordine alfabetico; ricostruite al più ogni
    /// `WORDS_REFRESH`: la parola che si sta scrivendo non serve subito.
    words: Arc<Vec<String>>,
    words_built: Option<std::time::Instant>,
    /// Parole comparse o sparite dall'ultima `words`.
    words_changed: HashSet<String>,
}

const WORD_CHUNK_BYTES: usize = 32 * 1024;
const WORDS_REFRESH: std::time::Duration = std::time::Duration::from_millis(1500);
/// Oltre questo numero di parole cambiate l'elenco si ricostruisce.
const MAX_WORD_PATCHES: usize = 512;

/// Blocchi di ~32 KB chiusi dopo un `\n`: una parola non attraversa mai
/// due blocchi. L'ultimo arriva a 48 KB invece di lasciare un avanzo.
fn word_chunks(text: &str) -> impl Iterator<Item = &str> {
    let mut start = 0usize;
    std::iter::from_fn(move || {
        if start >= text.len() {
            return None;
        }
        let target = start + WORD_CHUNK_BYTES;
        let end = if target + WORD_CHUNK_BYTES / 2 >= text.len() {
            text.len()
        } else {
            text.as_bytes()[target..]
                .iter()
                .position(|&b| b == b'\n')
                .map_or(text.len(), |at| target + at + 1)
        };
        let chunk = &text[start..end];
        start = end;
        Some(chunk)
    })
}

fn apply_count(counts: &mut HashMap<String, u32>, word: String, change: i64) {
    let total = i64::from(counts.get(&word).copied().unwrap_or(0)) + change;
    if total <= 0 {
        counts.remove(&word);
    } else {
        counts.insert(word, u32::try_from(total).unwrap_or(u32::MAX));
    }
}

fn chunk_hash(chunk: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = rustc_hash::FxHasher::default();
    chunk.hash(&mut hasher);
    hasher.finish()
}

impl WordIndex {
    /// Porta l'indice al testo della revisione `revision`.
    #[cfg(test)]
    pub fn update(&mut self, text: &str, revision: u64) {
        self.update_from(text, revision, 0);
    }

    /// Revisione a cui è aggiornato l'indice.
    #[must_use]
    pub fn revision(&self) -> Option<u64> {
        self.revision
    }

    /// Indice completo costruito fuori dal thread dell'interfaccia. Non è
    /// legato a una revisione: il primo aggiornamento confronta i blocchi
    /// col testo attuale e rianalizza solo quelli diversi.
    #[must_use]
    pub fn detached(text: &str) -> Self {
        let mut index = Self::default();
        index.update_from(text, 0, 0);
        let _ = index.words();
        index.revision = None;
        index
    }

    /// Come [`Self::update`], sapendo che i primi `unchanged` byte sono
    /// quelli dell'ultima revisione vista: quei blocchi non si rileggono.
    pub fn update_from(&mut self, text: &str, revision: u64, unchanged: usize) {
        if self.revision == Some(revision) {
            return;
        }
        self.revision = Some(revision);
        // Un blocco chiuso da un `\n` dentro la parte invariata si richiude
        // nello stesso punto; l'ultimo può invece allungarsi.
        let mut kept = 0usize;
        let mut start = 0usize;
        for (_, len) in self.chunks.iter().rev().skip(1).rev() {
            if start + len > unchanged {
                break;
            }
            start += len;
            kept += 1;
        }
        // Dal fondo: i blocchi dopo la modifica restano quelli di prima.
        // Ridividendo da capo, un confine spostato di una riga spostava
        // tutti i successivi: mezzo documento riletto (40 ms su 2,5 MB)
        // ogni qualche decina di tasti.
        let mut tail = self.chunks.len();
        let mut stop = text.len();
        while tail > kept {
            let (hash, len) = self.chunks[tail - 1];
            let Some(from) = stop.checked_sub(len).filter(|from| *from >= start) else {
                break;
            };
            // Il confine deve seguire ancora un a capo.
            if from > start && text.as_bytes()[from - 1] != b'\n' {
                break;
            }
            if !text
                .get(from..stop)
                .is_some_and(|chunk| chunk_hash(chunk) == hash)
            {
                break;
            }
            stop = from;
            tail -= 1;
        }
        let mut fresh = Vec::new();
        let mut delta: HashMap<u64, i64> = HashMap::new();
        for chunk in word_chunks(&text[start..stop]) {
            let hash = chunk_hash(chunk);
            self.chunk_counts
                .entry(hash)
                .or_insert_with(|| extract_word_counts(chunk));
            *delta.entry(hash).or_default() += 1;
            fresh.push((hash, chunk.len()));
        }
        for (hash, _) in &self.chunks[kept..tail] {
            *delta.entry(*hash).or_default() -= 1;
        }
        // Differenza per parola: fra il blocco vecchio e il nuovo cambiano
        // una o due parole su migliaia, le altre si annullano.
        let mut words: HashMap<&str, i64> = HashMap::new();
        for (hash, times) in delta {
            if times == 0 {
                continue;
            }
            let Some(chunk) = self.chunk_counts.get(&hash) else {
                continue;
            };
            for (word, count) in chunk {
                *words.entry(word).or_default() += i64::from(*count) * times;
            }
        }
        let track = !self.words.is_empty();
        let counts = Arc::make_mut(&mut self.counts);
        let lower = Arc::make_mut(&mut self.lower);
        for (word, change) in words {
            if change == 0 {
                continue;
            }
            let before = counts.len();
            apply_count(counts, word.to_string(), change);
            if track && counts.len() != before {
                self.words_changed.insert(word.to_string());
            }
            apply_count(lower, word.to_lowercase(), change);
        }
        self.chunks.splice(kept..tail, fresh);
        // Solo i blocchi presenti: la memoria non cresce con le modifiche.
        let live: HashSet<u64> = self.chunks.iter().map(|(hash, _)| *hash).collect();
        self.chunk_counts.retain(|hash, _| live.contains(hash));
    }

    /// Come [`Self::counts`], per parola in minuscolo.
    #[must_use]
    pub fn lower_counts(&self) -> Arc<HashMap<String, u32>> {
        Arc::clone(&self.lower)
    }

    /// Occorrenze di ogni parola (≥2 caratteri) nel testo attuale.
    #[must_use]
    pub fn counts(&self) -> Arc<HashMap<String, u32>> {
        Arc::clone(&self.counts)
    }

    /// Parole distinte, in ordine alfabetico.
    pub fn words(&mut self) -> Arc<Vec<String>> {
        let due = self
            .words_built
            .is_none_or(|built| built.elapsed() >= WORDS_REFRESH);
        if self.words.is_empty() || self.words_changed.len() > MAX_WORD_PATCHES {
            if self.words.is_empty() || due {
                let mut words: Vec<String> = self.counts.keys().cloned().collect();
                words.sort_unstable();
                self.words = Arc::new(words);
                self.words_built = Some(std::time::Instant::now());
                self.words_changed.clear();
            }
        } else if due && !self.words_changed.is_empty() {
            // Poche parole nuove o sparite: si ritocca l'elenco ordinato
            // invece di ricopiare e riordinare decine di migliaia di voci.
            let words = Arc::make_mut(&mut self.words);
            for word in self.words_changed.drain() {
                match (words.binary_search(&word), self.counts.contains_key(&word)) {
                    (Ok(at), false) => {
                        words.remove(at);
                    }
                    (Err(at), true) => words.insert(at, word),
                    _ => {}
                }
            }
            self.words_built = Some(std::time::Instant::now());
        }
        Arc::clone(&self.words)
    }
}

/// Punteggio fuzzy delle citazioni (port di `_fuzzy_match_score`).
#[must_use]
pub fn fuzzy_score(needle: &str, haystack: &str) -> i32 {
    let needle = needle.trim().to_lowercase();
    let haystack = haystack.to_lowercase();
    if needle.is_empty() {
        return 1;
    }
    if haystack.starts_with(&needle) {
        return 100;
    }
    if let Some(pos) = haystack.find(&needle) {
        return (80 - pos as i32).max(20);
    }
    let mut index: Option<usize> = None;
    let mut gaps = 0usize;
    for ch in needle.chars() {
        let from = index.map_or(0, |i| i + ch.len_utf8());
        match haystack[from..].find(ch) {
            Some(at) => {
                index = Some(from + at);
                gaps += from + at;
            }
            None => return 0,
        }
    }
    (50 - gaps as i32).max(5)
}

/// Espansione snippet: tabstop `${n:default}`, `${n}`, `$n`, `$0`,
/// variabili `${FILENAME}`/`${DATE}`/`${CLIPBOARD}` da `vars`.
/// I tabstop uguali sono specchi (stesso default del primo) e sono
/// TUTTI restituiti, raggruppati per indice crescente (1..n, poi
/// 0/finale), in ordine di documento dentro ogni gruppo.
/// I default possono contenere placeholder annidati
/// (`${1:a${2:b}c}`), espansi ricorsivamente, e gli escape
/// `\$`, `\}` e `\\` producono i caratteri letterali `$`, `}`, `\`.
/// Come [`expand_snippet`] ma restituisce tutti i tabstop in ordine
/// di visita (1..n, poi 0/finale): `(testo, tabstops)`.
#[must_use]
pub fn expand_snippet_full(
    body: &str,
    vars: &HashMap<&str, String>,
) -> (String, Vec<(usize, usize)>) {
    let (text, _, _, stops) = expand_snippet_inner(body, vars);
    (text, stops)
}

/// Espande uno snippet LSP (`insertTextFormat = 2`): `$1`, `${1:default}`,
/// `${1|a,b|}` (prima scelta) e `$0`, senza variabili d'ambiente.
/// Restituisce `(testo, caret, lunghezza selezione, tabstop)`.
#[must_use]
pub fn expand_lsp_snippet(body: &str) -> (String, usize, usize, Vec<(usize, usize)>) {
    let vars = HashMap::new();
    expand_snippet_inner(body, &vars)
}

/// Indice della `}` che chiude il `${` il cui contenuto inizia a
/// `start`. Conta la profondità dei `${` annidati e rispetta gli
/// escape `\$`, `\}` ed `\\` (un `\}` non chiude, un `\\` consuma
/// la seconda barra così la `}` seguente chiude regolarmente).
fn find_placeholder_close(body: &str, start: usize) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth = 1usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if i + 1 < bytes.len() && matches!(bytes[i + 1], b'$' | b'}' | b'\\') => {
                i += 2;
            }
            b'$' if i + 1 < bytes.len() && bytes[i + 1] == b'{' => {
                depth += 1;
                i += 2;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// Espande un frammento di snippet (l'intero corpo o il default di
/// un placeholder). Restituisce `(testo, tabstop, finale)`: i
/// tabstop sono `(nome, inizio, lunghezza)` con offset relativi al
/// frammento, in ordine di documento (ogni occorrenza, specchi
/// inclusi); `finale` è l'offset relativo di `$0`, se presente.
/// `defaults` è condivisa fra richiami annidati: la prima
/// occorrenza di un nome ne definisce il valore (dopo espansione
/// ricorsiva del default), le successive lo riusano come specchio.
fn expand_snippet_fragment(
    body: &str,
    vars: &HashMap<&str, String>,
    defaults: &mut HashMap<String, String>,
) -> (String, Vec<(String, usize, usize)>, Option<usize>) {
    let mut out = String::with_capacity(body.len());
    let mut stops: Vec<(String, usize, usize)> = Vec::new();
    let mut final_stop: Option<usize> = None;
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < body.len() {
        // Escape LSP: `\$`, `\}`, `\\` -> carattere letterale. Ogni
        // altro `\x` resta com'è (i comandi LaTeX `\begin` ecc.).
        if bytes[i] == b'\\' && i + 1 < body.len() && matches!(bytes[i + 1], b'$' | b'}' | b'\\') {
            out.push(bytes[i + 1] as char);
            i += 2;
            continue;
        }
        if bytes[i] == b'$' && i + 1 < body.len() {
            if bytes[i + 1] == b'{' {
                if let Some(close) = find_placeholder_close(body, i + 2) {
                    let inner = &body[i + 2..close];
                    // LSP: `${n:default}`, `${n}` oppure `${n|a,b|}` (la
                    // sintassi a scelta usa la prima voce come default).
                    let (name, default): (&str, std::borrow::Cow<'_, str>) =
                        if let Some((n, rest)) = inner.split_once('|') {
                            let choices = rest.strip_suffix('|').unwrap_or(rest);
                            (
                                n,
                                std::borrow::Cow::Borrowed(
                                    choices.split(',').next().unwrap_or_default(),
                                ),
                            )
                        } else if let Some((n, d)) = inner.split_once(':') {
                            (n, std::borrow::Cow::Borrowed(d))
                        } else {
                            (inner, std::borrow::Cow::Borrowed(""))
                        };
                    let numeric = !name.is_empty() && name.chars().all(|c| c.is_ascii_digit());
                    if let Some(var) = vars.get(name) {
                        let at = out.len();
                        if name == "0" {
                            final_stop = Some(at);
                        } else if numeric {
                            stops.push((name.to_string(), at, var.len()));
                        }
                        out.push_str(var);
                    } else if name == "0" || !defaults.contains_key(name) {
                        // Prima occorrenza (o `$0`): il default va
                        // espanso ricorsivamente (annidati ed escape);
                        // il testo espanso diventa il valore negli
                        // specchi successivi. `$0` non entra mai in
                        // `defaults` e resta il tabstop finale.
                        let at = out.len();
                        let (text, inner_stops, inner_final) =
                            expand_snippet_fragment(default.as_ref(), vars, defaults);
                        if name == "0" {
                            for (n, s, l) in inner_stops {
                                stops.push((n, at + s, l));
                            }
                            final_stop = Some(at);
                        } else {
                            defaults.insert(name.to_string(), text.clone());
                            if numeric {
                                stops.push((name.to_string(), at, text.len()));
                            }
                            for (n, s, l) in inner_stops {
                                stops.push((n, at + s, l));
                            }
                            if let Some(f) = inner_final {
                                final_stop = Some(at + f);
                            }
                        }
                        out.push_str(&text);
                    } else {
                        // Specchio: riusa il default già espanso del
                        // primo tabstop con questo nome, senza
                        // riespandere (né ritabstoppare) l'annidato.
                        let value = defaults.get(name).cloned().unwrap_or_default();
                        let at = out.len();
                        if numeric {
                            stops.push((name.to_string(), at, value.len()));
                        }
                        out.push_str(&value);
                    }
                    i = close + 1;
                    continue;
                }
            } else if bytes[i + 1].is_ascii_digit() {
                let num = (bytes[i + 1] - b'0').to_string();
                let at = out.len();
                if num == "0" {
                    final_stop = Some(at);
                } else {
                    let value = defaults.get(&num).cloned().unwrap_or_default();
                    stops.push((num, at, value.len()));
                    out.push_str(&value);
                }
                i += 2;
                continue;
            }
        }
        let ch_len = body[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&body[i..i + ch_len]);
        i += ch_len;
    }
    (out, stops, final_stop)
}

fn expand_snippet_inner(
    body: &str,
    vars: &HashMap<&str, String>,
) -> (String, usize, usize, Vec<(usize, usize)>) {
    let mut defaults: HashMap<String, String> = HashMap::new();
    let (text, mut stops, final_stop) = expand_snippet_fragment(body, vars, &mut defaults);
    // Caret/select: primo tabstop in ordine di documento (prima
    // dell'ordinamento per indice qui sotto), come prima.
    let (caret, select) = stops
        .first()
        .map_or((final_stop.unwrap_or(text.len()), 0), |(_, at, len)| {
            (*at, *len)
        });
    // Ordine di visita: indici crescenti, `$0` per ultimo. La
    // sort è stabile, quindi gli specchi dello stesso indice
    // restano in ordine di documento e NESSUNO viene deduplicato.
    stops.sort_by_key(|(name, _, _)| name.parse::<usize>().unwrap_or(usize::MAX));
    let mut ordered: Vec<(usize, usize)> = stops.iter().map(|(_, at, len)| (*at, *len)).collect();
    if let Some(end) = final_stop
        && !ordered.iter().any(|(at, _)| *at == end)
    {
        ordered.push((end, 0));
    }
    if ordered.is_empty() {
        ordered.push((caret, select));
    }
    (text, caret, select, ordered)
}

struct ParsedTerm {
    label: String,
    detail: String,
    /// Priorità `?N` upstream (numero più basso = priorità più alta);
    /// `None` se il termine non la dichiara.
    priority: Option<u32>,
}

/// Spezza un termine dei dizionari API (`nome?N\ndoc`, `nome?N`, `nome`).
fn parse_api_term(term: &str) -> ParsedTerm {
    let (first, doc) = match term.split_once('\n') {
        Some((head, tail)) => (head, tail.trim().to_string()),
        None => (term, String::new()),
    };
    let (label, priority) = match first.rsplit_once('?') {
        Some((name, prio)) if !prio.is_empty() && prio.chars().all(|c| c.is_ascii_digit()) => {
            (name.to_string(), prio.parse().ok())
        }
        _ => (first.to_string(), None),
    };
    ParsedTerm {
        label,
        detail: doc,
        priority,
    }
}

/// Input per la generazione dei candidati (tutto già caricato dal glue
/// in `main.rs`: cache documento/indice/CWL).
pub struct Inputs<'a> {
    pub words: &'a [String],
    /// `words` è in ordine alfabetico (di byte): si guarda solo la parte
    /// che può cominciare come il prefisso.
    pub words_sorted: bool,
    pub all_words: &'a [String],
    pub api_terms: &'a [&'static str],
    pub snippets_enabled: bool,
    pub language: &'a str,
    pub latex_index: Option<&'a LatexIndex>,
    /// Se `false`, i comandi/ambienti definiti nel documento non sono
    /// proposti (preferenza `latex/user_constructs`).
    pub user_constructs: bool,
    pub cwl: Option<&'a CwlModel>,
    pub packages: &'a [&'a str],
    /// Candidati file già calcolati dal glue per gli argomenti `\input` ecc.
    pub file_candidates: &'a [String],
    /// Opzioni già calcolate dal glue per il contesto `[...]`.
    pub option_candidates: &'a [String],
    /// Ambienti aperti prima del cursore (per `\end{`), dal più interno.
    pub open_environments: &'a [String],
    /// Conteggii uso completamento (`categoria:valore -> n`).
    pub usage: &'a std::collections::HashMap<String, i64>,
    /// Conteggii uso ambienti (`ambiente -> n`).
    pub env_usage: &'a std::collections::HashMap<String, i64>,
    /// Variabili snippet (`FILENAME`, `TM_FILENAME`, `DATE`, …) dal glue.
    pub snippet_vars: &'a std::collections::HashMap<&'a str, String>,
    /// Contesto LaTeX al cursore (formula, tipo di riferimento atteso…).
    pub latex: &'a LatexContext,
}

/// Contesto LaTeX al cursore calcolato dal glue. Il default non cambia
/// nulla nell'ordinamento.
#[derive(Debug, Clone, Default)]
pub struct LatexContext {
    /// Il cursore è in una formula.
    pub in_math: bool,
    /// Tipo di etichetta atteso da `\ref{` (`fig`, `tab`, `eq`, …).
    pub ref_kind: Option<&'static str>,
    /// Proposte per `\label{` (`sec:titolo`, `fig:didascalia`).
    pub label_proposals: Vec<String>,
    /// Riga del cursore e righe delle etichette del file corrente, per
    /// proporre prima le etichette vicine.
    pub caret_line: usize,
    pub label_lines: HashMap<String, usize>,
    /// Argomenti già usati con il comando corrente, dal più frequente
    /// (`\\textbf{` → `Livello` ×365), e quali seguono quali.
    pub arguments: Arc<crate::matching::ArgumentModel>,
    /// Passi prima del comando corrente: l'ultimo argomento dello stesso
    /// comando (`arg:Livello`) e il comando subito prima
    /// (`cmd:\\incantesimo`).
    pub argument_steps: (Option<String>, Option<String>),
    /// Comando completo più vicino prima del cursore (`\\item`,
    /// `\\begin{description}`): il successivo più probabile sale.
    pub previous_command: Option<String>,
    /// Il cursore è prima di `\\begin{document}` (o non ce n'è).
    pub in_preamble: bool,
    /// Per `\\end{`: l'ambiente aperto più interno, sempre primo.
    pub innermost_environment: Option<String>,
}

/// Segnali di scoring aggiuntivi, retro-compatibili: [`candidates`]
/// usa i default (nessun docfreq, dizionario API attivo), così i
/// call site esistenti non cambiano. Il glue può passare
/// [`candidates_with_scoring`] con le frequenze reali nel documento
/// e lo stato del toggle `autocomplete/api_dict`.
///
/// Score composito (dichiarato, solo ordinamento):
/// `10000·accept + min(100·ln(1+docfreq), 5000) + bonus_?N`
/// dove `bonus_?N` vale al massimo 45 (vedi `rank_candidates`):
/// l'accettazione resta il segnale primario, docfreq è un termine
/// logaritmico limitato (< un punto di accettazione) e la priorità
/// `?N` dei termini API è solo un tie-breaker finale.
#[derive(Debug, Clone)]
pub struct Scoring {
    /// Occorrenze reali delle parole nel documento corrente
    /// (da [`extract_word_counts`]), chiave = token esatto.
    pub docfreq: std::sync::Arc<std::collections::HashMap<String, u32>>,
    /// Le stesse frequenze per parola in minuscolo (somma delle varianti),
    /// tenute dall'indice: prima si ricostruivano a ogni tasto.
    pub docfreq_lower: std::sync::Arc<std::collections::HashMap<String, u32>>,
    /// Toggle `autocomplete/api_dict`: `false` esclude i termini
    /// del dizionario API statico (`inputs.api_terms`).
    pub api_dict_enabled: bool,
}

impl Default for Scoring {
    fn default() -> Self {
        Self {
            docfreq: std::sync::Arc::new(std::collections::HashMap::new()),
            docfreq_lower: std::sync::Arc::new(std::collections::HashMap::new()),
            api_dict_enabled: true,
        }
    }
}

impl Scoring {
    /// Scoring con sole frequenze documentali (API attiva).
    #[allow(dead_code)] // wiring in `main.rs` (patch documentata)
    #[must_use]
    pub fn from_docfreq(docfreq: std::collections::HashMap<String, u32>) -> Self {
        Self {
            docfreq: std::sync::Arc::new(docfreq),
            docfreq_lower: std::sync::Arc::new(std::collections::HashMap::new()),
            api_dict_enabled: true,
        }
    }
}

const KNOWN_PACKAGES: &[&str] = &[
    "amsmath",
    "amssymb",
    "amsthm",
    "mathtools",
    "bm",
    "unicode-math",
    "inputenc",
    "fontenc",
    "babel",
    "polyglossia",
    "lmodern",
    "fontawesome5",
    "microtype",
    "geometry",
    "layout",
    "fullpage",
    "a4wide",
    "graphicx",
    "graphics",
    "epsfig",
    "wrapfig",
    "xcolor",
    "color",
    "soul",
    "hyperref",
    "url",
    "cleveref",
    "varioref",
    "natbib",
    "biblatex",
    "cite",
    "booktabs",
    "tabularx",
    "tabulary",
    "longtable",
    "xltabular",
    "tabularray",
    "multicoltab",
    "makecell",
    "threeparttable",
    "multirow",
    "multicol",
    "array",
    "dcolumn",
    "hhline",
    "colortbl",
    "fancyhdr",
    "titlesec",
    "tocloft",
    "tocbibind",
    "caption",
    "subcaption",
    "float",
    "placeins",
    "pdflscape",
    "listings",
    "minted",
    "verbatim",
    "fancyvrb",
    "tikz",
    "pgf",
    "pgfplots",
    "pgfplotstable",
    "tikz-cd",
    "forest",
    "algorithm2e",
    "algorithmicx",
    "algpseudocode",
    "siunitx",
    "physics",
    "braket",
    "tensor",
    "mhchem",
    "tcolorbox",
    "mdframed",
    "framed",
    "shadethm",
    "enumitem",
    "paralist",
    "tasks",
    "imakeidx",
    "makeidx",
    "index",
    "appendix",
    "glossaries",
    "nomencl",
    "acronym",
    "todonotes",
    "changes",
    "ulem",
    "soulpos",
    "parskip",
    "setspace",
    "leading",
    "csquotes",
    "epigraph",
    "pdfpages",
    "pdflscape",
    "rotating",
    "datetime2",
    "datenumber",
    "xparse",
    "expl3",
    "l3keys2e",
    "etoolbox",
    "ifthen",
    "calc",
];

const DOCUMENT_CLASSES: &[&str] = &[
    "article",
    "book",
    "report",
    "letter",
    "slides",
    "beamer",
    "memoir",
    "scrartcl",
    "scrbook",
    "scrreprt",
    "IEEEtran",
    "acmart",
    "llncs",
    "revtex4-2",
    "amsart",
    "amsproc",
    "amsbook",
    "standalone",
    "subfiles",
    "tufte-book",
    "tufte-handout",
    "extarticle",
    "extbook",
    "extreport",
];

/// Il candidato corrisponde al prefisso: per prefisso, per inizio di
/// segmento (`cap` → `sec:capitolo`), o per sottosequenza per comandi ed
/// etichette composte (`\\tbf` → `\\textbf`). Le parole semplici del
/// testo restano a prefisso e segmento: la sottosequenza lì è rumore.
fn starts_with_ci(label: &str, prefix_key: &str) -> bool {
    match_candidate(label, prefix_key).is_some()
}

fn match_candidate(label: &str, prefix_key: &str) -> Option<crate::matching::Match> {
    let fuzzy = prefix_key.starts_with('\\') || label.contains([':', '-', '_', '.', '/']);
    crate::matching::match_label(prefix_key, label, fuzzy)
}

#[allow(clippy::too_many_arguments)]
fn push_candidate(
    out: &mut Vec<Candidate>,
    seen: &mut HashSet<String>,
    exact: &mut Option<Candidate>,
    prefix_key: &str,
    label: String,
    insert: String,
    detail: String,
    kind: &'static str,
    caret_at: Option<usize>,
    select_len: usize,
) {
    // Nessun cap qui: il limite (`MAX_CANDIDATES`, o 20 a prefisso
    // vuoto) si applica in `candidates` DOPO il ranking, così i
    // candidati più usati non vengono tagliati fuori dalle
    // sorgenti inserite per prime.
    let key = label.to_lowercase();
    if key == prefix_key {
        if exact.is_none() {
            let mut cand = Candidate::new(label, insert, detail, kind);
            if caret_at.is_some() {
                cand.caret_at = caret_at;
            }
            cand.select_len = select_len;
            *exact = Some(cand);
        }
        return;
    }
    if !seen.insert(key) {
        return;
    }
    let mut cand = Candidate::new(label, insert, detail, kind);
    if caret_at.is_some() {
        cand.caret_at = caret_at;
    }
    cand.select_len = select_len;
    out.push(cand);
}

fn table_lookup<'a>(
    table: &'a [(&'static str, &'static [&'static str])],
    key: &str,
) -> &'a [&'static str] {
    let key = key.to_lowercase();
    table
        .iter()
        .find(|(name, _)| name.to_lowercase() == key)
        .map_or(&[], |(_, values)| values)
}

/// Genera i candidati per il contesto rilevato. `force` abbassa la
/// soglia a 0 (Ctrl+Spazio esplicito, come upstream).
/// Retro-compatibile: equivale a [`candidates_with_scoring`] con
/// [`Scoring::default`] (nessun docfreq, API attiva).
#[must_use]
#[allow(dead_code)]
pub fn candidates(
    detected: &DetectedContext,
    inputs: &Inputs<'_>,
    threshold: usize,
    force: bool,
) -> Vec<Candidate> {
    candidates_with_scoring(detected, inputs, &Scoring::default(), threshold, force)
}

/// Come [`candidates`] ma con i segnali aggiuntivi di [`Scoring`]
/// (docfreq reale nel documento, toggle dizionario API).
#[must_use]
pub fn candidates_with_scoring(
    detected: &DetectedContext,
    inputs: &Inputs<'_>,
    scoring: &Scoring,
    threshold: usize,
    force: bool,
) -> Vec<Candidate> {
    let prefix = &detected.prefix;
    if !force && prefix.chars().count() < threshold {
        return Vec::new();
    }
    let prefix_key = prefix.to_lowercase();
    let mut out: Vec<Candidate> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut exact: Option<Candidate> = None;

    match &detected.detected {
        Detected::Environment { is_end } => {
            let envs = available_environments(inputs);
            let ordered: Vec<String> = if *is_end {
                let mut v: Vec<String> = inputs.open_environments.to_vec();
                for env in &envs {
                    if !v.contains(env) {
                        v.push(env.clone());
                    }
                }
                v
            } else {
                envs
            };
            for env in ordered {
                if starts_with_ci(&env, &prefix_key) {
                    push_candidate(
                        &mut out,
                        &mut seen,
                        &mut exact,
                        &prefix_key,
                        env.clone(),
                        env,
                        String::new(),
                        "environment",
                        None,
                        0,
                    );
                }
            }
        }
        Detected::Options { .. } => {
            for option in option_filter(inputs.option_candidates, prefix) {
                let insert = option.clone();
                push_candidate(
                    &mut out,
                    &mut seen,
                    &mut exact,
                    &prefix_key,
                    option,
                    insert,
                    String::new(),
                    "option",
                    None,
                    0,
                );
            }
        }
        Detected::CodeLanguage | Detected::ListingsLanguage => {
            for term in code_language_terms() {
                if starts_with_ci(&term, &prefix_key) {
                    let insert = if matches!(detected.detected, Detected::ListingsLanguage) {
                        format!("language={term}")
                    } else {
                        term.to_string()
                    };
                    let replace = if matches!(detected.detected, Detected::ListingsLanguage) {
                        // Il glue imposta replace_start sul token intero;
                        // qui l'inserimento riscrive `language=<term>`.
                        insert.clone()
                    } else {
                        term.to_string()
                    };
                    push_candidate(
                        &mut out,
                        &mut seen,
                        &mut exact,
                        &prefix_key,
                        term.to_string(),
                        replace,
                        String::new(),
                        "language",
                        None,
                        0,
                    );
                }
            }
        }
        Detected::Brace { command } => {
            brace_candidates(
                command, prefix, inputs, scoring, &mut out, &mut seen, &mut exact,
            );
        }
        Detected::Word => {
            word_candidates(prefix, inputs, scoring, &mut out, &mut seen, &mut exact);
        }
    }

    // La voce «identica» lo è solo con le stesse maiuscole: `\\Re` non è
    // `\\re` già scritto, va ordinata come le altre.
    if let Some(other_case) = exact.take_if(|candidate| candidate.label != *prefix) {
        out.push(other_case);
    }
    // Ranking PRIMA dei cap (upstream `_sort_by_usage`, esteso con
    // docfreq/`?N`): prima il limite scattava in `push_candidate`
    // e a prefisso vuoto, tagliando fuori i candidati più usati
    // provenienti dalle sorgenti tardive (CWL dopo API/pacchetti).
    rank_candidates(&mut out, &detected.detected, inputs, scoring, &prefix_key);
    merge_command_variants(&mut out);
    out.truncate(if prefix.is_empty() {
        20
    } else {
        MAX_CANDIDATES
    });
    // La voce identica al prefisso resta in cima solo per i comandi
    // LaTeX (upstream); se è l'unica, nessun popup.
    // La voce identica da sola non apre il popup (upstream); con altre
    // voci presenti resta in cima solo per i prefissi LaTeX.
    if let Some(exact_cand) = exact
        && prefix.starts_with('\\')
        && !out.is_empty()
    {
        // `\\sec` (secante) fuori formula: chi scrive `\\sec` vuole
        // `\\section`, la voce identica va in coda.
        if crate::matching::is_math_command(&exact_cand.label) && !inputs.latex.in_math {
            out.push(exact_cand);
        } else {
            out.insert(0, exact_cand);
        }
    }
    out
}

/// Una voce per comando: `\\textbf` e `\\textbf{}` diventano una sola,
/// nella posizione migliore e con la forma che inserisce gli argomenti.
fn merge_command_variants(out: &mut Vec<Candidate>) {
    let mut first: HashMap<String, usize> = HashMap::new();
    let mut keep: Vec<Candidate> = Vec::with_capacity(out.len());
    for cand in out.drain(..) {
        if !cand.label.starts_with('\\') || cand.kind == "snippet" {
            keep.push(cand);
            continue;
        }
        let name = usage_command(&cand.label).to_lowercase();
        match first.get(&name) {
            Some(&at) => {
                let kept = &mut keep[at];
                // Forma preferita: più argomenti obbligatori, poi meno
                // opzionali (`\\caption{}` più di `\\caption[]{}`).
                let shape = |text: &str| {
                    (
                        text.matches("{}").count(),
                        std::cmp::Reverse(text.matches("[]").count()),
                    )
                };
                if kept.kind != "snippet" && shape(&cand.insert) > shape(&kept.insert) {
                    let detail = std::mem::take(&mut kept.detail);
                    *kept = Candidate {
                        detail: if cand.detail.is_empty() {
                            detail
                        } else {
                            cand.detail.clone()
                        },
                        ..cand
                    };
                } else if kept.detail.is_empty() {
                    kept.detail = cand.detail;
                }
            }
            None => {
                first.insert(name, keep.len());
                keep.push(cand);
            }
        }
    }
    *out = keep;
}

/// Riduce un'etichetta al nome comando per i conteggi uso upstream.
pub fn usage_command(value: &str) -> &str {
    let text = value.split("  [").next().unwrap_or(value).trim();
    let mut end = text.len();
    for separator in ['[', '{', '(', '<'] {
        if let Some(at) = text.find(separator)
            && at > 0
        {
            end = end.min(at);
        }
    }
    &text[..end]
}

/// Categoria di ranking per contesto (nomi upstream).
pub fn usage_category(detected: &Detected) -> Option<&'static str> {
    match detected {
        Detected::Word => Some("cmd"),
        Detected::Options { .. } => Some("option"),
        Detected::CodeLanguage | Detected::ListingsLanguage => Some("language"),
        Detected::Environment { .. } => None,
        Detected::Brace { command } => {
            let cmd = command.to_lowercase();
            match cmd.as_str() {
                "ref" | "eqref" | "pageref" | "autoref" | "cref" | "crefs" | "crefrange"
                | "nameref" | "namecrefs" | "lcnamecref" | "vref" | "vpageref" | "cpageref"
                | "labelcref" | "hyperlink" | "hypertarget" => Some("label"),
                "cite" | "citep" | "citet" | "citeauthor" | "citeyear" | "parencite"
                | "footcite" | "textcite" | "autocite" | "fullcite" | "citetitle" | "citealt"
                | "citealp" | "footfullcite" | "citenum" => Some("cite"),
                "usepackage" => Some("package"),
                "documentclass" => Some("class"),
                "input" | "include" | "subfile" | "subinputfrom" | "includefrom" | "subimport"
                | "includegraphics" | "includesvg" | "includeinkscape" | "bibliography"
                | "addbibresource" => Some("file"),
                _ => Some("cmd"),
            }
        }
    }
}

/// Priorità `?N` dei termini API/custom per etichetta minuscola
/// (numero più basso = priorità più alta, formato upstream).
fn api_priorities(inputs: &Inputs<'_>) -> HashMap<String, u32> {
    let mut map: HashMap<String, u32> = HashMap::new();
    let mut collect = |terms: &[&str]| {
        for term in terms {
            let parsed = parse_api_term(term);
            if let Some(priority) = parsed.priority {
                map.entry(parsed.label.to_lowercase()).or_insert(priority);
            }
        }
    };
    collect(inputs.api_terms);
    if matches!(inputs.language, "latex" | "bibtex")
        && inputs.user_constructs
        && let Some(index) = inputs.latex_index
    {
        let terms: Vec<&str> = index
            .custom_command_completions
            .iter()
            .map(String::as_str)
            .collect();
        collect(&terms);
    }
    map
}

/// Occorrenze nel documento per un candidato: prova chiave esatta
/// (valore normalizzato, poi label), poi ripiego case-insensitive
/// sulla mappa minuscola costruita una sola volta per ranking.
/// Frequenze per parola in minuscolo: somma delle varianti di maiuscole.
fn lower_counts(counts: &HashMap<String, u32>) -> HashMap<String, u32> {
    let mut lower: HashMap<String, u32> = HashMap::new();
    for (word, count) in counts {
        let entry = lower.entry(word.to_lowercase()).or_insert(0);
        *entry = entry.saturating_add(*count);
    }
    lower
}

fn docfreq_lookup<'a>(
    scoring: &'a Scoring,
    lowered: &'a HashMap<String, u32>,
    value: &str,
    label: &str,
) -> u32 {
    let exact = scoring
        .docfreq
        .get(value)
        .or_else(|| scoring.docfreq.get(label))
        .copied();
    // I comandi TeX distinguono le maiuscole: `\\foreach` non conta per
    // `\\ForEach`.
    if value.starts_with('\\') {
        return exact.unwrap_or(0);
    }
    exact.unwrap_or_else(|| {
        lowered
            .get(&value.to_lowercase())
            .or_else(|| lowered.get(&label.to_lowercase()))
            .copied()
            .unwrap_or(0)
    })
}

/// Ordina stabilmente per score composito decrescente (upstream
/// `_sort_by_usage` esteso). Score intero scalato (vedi
/// [`Scoring`]): `10000·accept + min(100·ln(1+docfreq), 5000) +
/// bonus_?N`, con `bonus_?N = (10 − min(N,10))·5` (0 se assente).
/// I pareggi restano nell'ordine di inserimento (sort stabile).
fn rank_candidates(
    out: &mut [Candidate],
    detected: &Detected,
    inputs: &Inputs<'_>,
    scoring: &Scoring,
    prefix_key: &str,
) {
    let is_environment = matches!(detected, Detected::Environment { .. });
    let category = if is_environment {
        None
    } else {
        match usage_category(detected) {
            Some(category) => Some(category),
            None => return,
        }
    };
    let priorities = api_priorities(inputs);
    let computed;
    let lowered_docfreq: &HashMap<String, u32> =
        if scoring.docfreq.is_empty() || !scoring.docfreq_lower.is_empty() {
            &scoring.docfreq_lower
        } else {
            computed = lower_counts(&scoring.docfreq);
            &computed
        };
    out.sort_by_cached_key(|cand| {
        let (tier, match_score) = match_candidate(&cand.label, prefix_key)
            .map_or((3, 0), |found| (found.tier, found.score));
        let (accept, value): (i64, String) = if is_environment {
            (
                inputs
                    .env_usage
                    .get(cand.label.as_str())
                    .copied()
                    .unwrap_or(0),
                cand.label.clone(),
            )
        } else {
            let category = category.unwrap_or("cmd");
            let value = if category == "cmd" {
                usage_command(&cand.label).to_string()
            } else {
                cand.label
                    .split("  [")
                    .next()
                    .unwrap_or(&cand.label)
                    .trim()
                    .to_string()
            };
            let accept = inputs
                .usage
                .get(&format!("{category}:{value}"))
                .copied()
                .unwrap_or(0);
            (accept, value)
        };
        let docfreq = docfreq_lookup(scoring, lowered_docfreq, &value, &cand.label);
        let docfreq_term = (((1.0 + f64::from(docfreq)).ln() * 100.0).min(5_000.0)) as i64;
        let priority_bonus = priorities.get(&value.to_lowercase()).map_or(0, |priority| {
            i64::from(10_u32.saturating_sub((*priority).min(10))) * 5
        });
        let tier_score = if tier == 0 { 0 } else { i64::from(match_score) };
        // Argomenti e ambienti si ordinano per uso con quel comando, non
        // per frequenza della parola nel testo.
        let docfreq_term = if matches!(cand.kind, "argument" | "environment") {
            0
        } else {
            docfreq_term
        };
        let context = context_bonus(cand, inputs);
        (
            tier,
            std::cmp::Reverse(
                accept * 10_000 + docfreq_term + priority_bonus + context + tier_score,
            ),
        )
    });
}

/// Bonus di contesto: comandi matematici in
/// formula sopra, fuori sotto; etichette del tipo atteso e vicine al
/// cursore prima.
fn context_bonus(cand: &Candidate, inputs: &Inputs<'_>) -> i64 {
    use crate::matching::{is_math_command, label_kind};
    let context = inputs.latex;
    let mut bonus = 0i64;
    if cand.label.starts_with('\\') && is_math_command(&cand.label) {
        // In formula prima di tutto; fuori solo uno spareggio (`\\bar`,
        // `\\sec` hanno anche usi legittimi altrove).
        bonus += if context.in_math { 3_000 } else { -200 };
    }
    // Quanto spesso, nel documento, `next` segue il passo precedente:
    // probabilità (fino a 8000, quasi un'accettazione) più un termine
    // logaritmico sul numero di volte.
    let succession = |followers: Option<&HashMap<String, u32>>, next: &str| -> i64 {
        let Some(followers) = followers else { return 0 };
        let Some(count) = followers.get(next) else {
            return 0;
        };
        let total: u32 = followers.values().sum();
        (8_000.0 * f64::from(*count) / f64::from(total.max(1))
            + 300.0 * (1.0 + f64::from(*count)).ln()) as i64
    };
    let value_count = |value: &str| {
        context
            .arguments
            .values
            .iter()
            .find(|(known, _)| known == value)
            .map_or(0, |(_, count)| *count)
    };
    let same_followers = context
        .argument_steps
        .0
        .as_ref()
        .and_then(|step| context.arguments.next.get(step));
    let previous_followers = context
        .argument_steps
        .1
        .as_ref()
        .and_then(|step| context.arguments.next.get(step));
    let steps =
        |value: &str| succession(same_followers, value) + succession(previous_followers, value) / 2;
    let command_followers = context
        .previous_command
        .as_ref()
        .and_then(|previous| inputs.latex_index?.command_bigrams.get(previous));
    if cand.kind == "environment" {
        if context.innermost_environment.as_deref() == Some(cand.label.as_str()) {
            bonus += 50_000;
        }
        bonus += ((1.0 + f64::from(value_count(&cand.label))).ln() * 300.0) as i64;
        bonus += steps(&cand.label);
        bonus += succession(command_followers, &format!("\\begin{{{}}}", cand.label));
    } else if cand.kind == "argument" {
        bonus += 2_000 + ((1.0 + f64::from(value_count(&cand.label))).ln() * 300.0) as i64;
        bonus += steps(&cand.label);
    } else if cand.label.starts_with('\\') {
        bonus += succession(command_followers, usage_command(&cand.label));
        // I comandi LaTeX standard (nucleo e pacchetti, dai dizionari e
        // dai CWL) vengono prima delle macro del documento a parità di
        // contesto: valgono più della frequenza nel testo (≤ ~1000).
        if matches!(cand.kind, "api" | "cwl" | "package-command" | "snippet") {
            bonus += 1_500;
        }
        let name = usage_command(&cand.label);
        bonus += crate::matching::common_command_prior(name);
        if crate::matching::is_preamble_command(name) {
            bonus += if context.in_preamble { 1_500 } else { -2_500 };
        }
    }
    if cand.kind == "label" {
        if let Some(wanted) = context.ref_kind
            && label_kind(&cand.label, &cand.detail) == Some(wanted)
        {
            bonus += 3_000;
        }
        if let Some(line) = context.label_lines.get(&cand.label) {
            let distance = line.abs_diff(context.caret_line) as i64;
            bonus += 1_000 * 40 / (40 + distance);
        }
    }
    bonus
}

fn available_environments(inputs: &Inputs<'_>) -> Vec<String> {
    let mut envs: Vec<String> = data::STANDARD_ENVIRONMENTS
        .iter()
        .map(|s| s.to_string())
        .collect();
    if let Some(index) = inputs.latex_index {
        if inputs.user_constructs {
            for env in &index.custom_environments {
                if !envs.contains(env) {
                    envs.push(env.clone());
                }
            }
        }
        for package in inputs.packages {
            for env in table_lookup(data::PACKAGE_ENVIRONMENTS, package) {
                if !envs.iter().any(|e| e == env) {
                    envs.push((*env).to_string());
                }
            }
        }
    }
    if let Some(model) = inputs.cwl {
        for env in model.environments_for(inputs.packages) {
            if !envs.contains(&env.name) {
                envs.push(env.name);
            }
        }
    }
    envs.sort();
    envs
}

/// Semantica opzioni upstream (`key=value` → valori della chiave;
/// senza `=` → filtra per prefisso sull'ultimo token).
#[must_use]
pub fn option_filter(options: &[String], token: &str) -> Vec<String> {
    let token = token.rsplit(',').next().unwrap_or(token).trim();
    let (candidates, prefix): (Vec<String>, String) =
        if let Some((key, value)) = token.split_once('=') {
            let key = key.to_lowercase();
            (
                options
                    .iter()
                    .filter_map(|option| {
                        let (k, v) = option.split_once('=')?;
                        (k.to_lowercase() == key).then(|| v.to_string())
                    })
                    .collect(),
                value.to_lowercase(),
            )
        } else {
            (options.to_vec(), token.to_lowercase())
        };
    if prefix.is_empty() {
        // Senza prefisso conserva l'ordine dichiarato (upstream).
        candidates
    } else {
        let mut filtered: Vec<String> = candidates
            .into_iter()
            .filter(|c| !c.is_empty() && c.to_lowercase().starts_with(&prefix))
            .collect();
        filtered.sort();
        filtered.dedup();
        filtered
    }
}

fn code_language_terms() -> Vec<String> {
    // Alias Pygments upstream via le tabelle `oxi-syntax` (33 linguaggi).
    let mut terms: Vec<String> = oxi_syntax::languages::LANGUAGES
        .iter()
        .map(|language| language.alias.to_string())
        .collect();
    for extra in ["tex", "latex", "bibtex", "text"] {
        if !terms.iter().any(|t| t == extra) {
            terms.push(extra.to_string());
        }
    }
    terms
}

fn brace_candidates(
    command: &str,
    prefix: &str,
    inputs: &Inputs<'_>,
    scoring: &Scoring,
    out: &mut Vec<Candidate>,
    seen: &mut HashSet<String>,
    exact: &mut Option<Candidate>,
) {
    let prefix_key = prefix.to_lowercase();
    let cmd = command.to_lowercase();
    let index = inputs.latex_index;
    match cmd.as_str() {
        "ref" | "eqref" | "pageref" | "autoref" | "cref" | "crefs" | "Cref" | "Crefs"
        | "crefrange" | "nameref" | "namecrefs" | "lcnamecref" | "vref" | "vpageref"
        | "cpageref" | "labelcref" => {
            if let Some(index) = index {
                for (key_name, hint) in &index.label_contexts {
                    if starts_with_ci(key_name, &prefix_key) {
                        let detail = if hint != "label" && !hint.is_empty() {
                            hint.clone()
                        } else {
                            String::new()
                        };
                        push_candidate(
                            out,
                            seen,
                            exact,
                            &prefix_key,
                            key_name.clone(),
                            key_name.clone(),
                            detail,
                            "label",
                            None,
                            0,
                        );
                    }
                }
            }
        }
        "cite" | "citep" | "citet" | "citeauthor" | "citeyear" | "parencite" | "footcite"
        | "textcite" | "autocite" | "fullcite" | "citetitle" | "citealt" | "citealp"
        | "footfullcite" | "citenum" => {
            if let Some(index) = index {
                let mut scored: Vec<(i32, usize, String)> = index
                    .bibtex_keys
                    .iter()
                    .enumerate()
                    .filter_map(|(i, key)| {
                        let score = fuzzy_score(prefix, key);
                        if score > 0 {
                            return Some((-score, i, key.clone()));
                        }
                        // Autore, anno o titolo (almeno 3 caratteri).
                        let detail = index.bibtex_details.get(key)?;
                        (prefix.chars().count() >= 3 && detail.to_lowercase().contains(&prefix_key))
                            .then_some((0, i, key.clone()))
                    })
                    .collect();
                scored.sort();
                for (_, _, key) in scored {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        key.clone(),
                        key.clone(),
                        index.bibtex_details.get(&key).cloned().unwrap_or_default(),
                        "citation",
                        None,
                        0,
                    );
                }
            }
        }
        "label" => {
            for proposal in &inputs.latex.label_proposals {
                if starts_with_ci(proposal, &prefix_key) || prefix.is_empty() {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        proposal.clone(),
                        proposal.clone(),
                        "nuova etichetta".to_string(),
                        "label-proposal",
                        None,
                        0,
                    );
                }
            }
        }
        "index" => {
            if let Some(index) = index {
                for key in &index.index_entries {
                    if starts_with_ci(key, &prefix_key) {
                        push_candidate(
                            out,
                            seen,
                            exact,
                            &prefix_key,
                            key.clone(),
                            key.clone(),
                            String::new(),
                            "index-entry",
                            None,
                            0,
                        );
                    }
                }
            }
        }
        "hyperlink" | "hypertarget" => {
            if let Some(index) = index {
                for key in &index.hypertargets {
                    if starts_with_ci(key, &prefix_key) {
                        push_candidate(
                            out,
                            seen,
                            exact,
                            &prefix_key,
                            key.clone(),
                            key.clone(),
                            String::new(),
                            "hypertarget",
                            None,
                            0,
                        );
                    }
                }
            }
        }
        "begin" | "end" => {
            for env in available_environments(inputs) {
                if starts_with_ci(&env, &prefix_key) {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        env.clone(),
                        env,
                        String::new(),
                        "environment",
                        None,
                        0,
                    );
                }
            }
        }
        "input" | "include" | "subfile" | "subinputfrom" | "includefrom" | "subimport"
        | "includegraphics" | "includesvg" | "includeinkscape" | "bibliography"
        | "addbibresource" => {
            for file in inputs.file_candidates {
                if starts_with_ci(file, &prefix_key) {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        file.clone(),
                        file.clone(),
                        String::new(),
                        "file",
                        None,
                        0,
                    );
                }
            }
        }
        "usepackage" => {
            let mut pkgs: Vec<String> = data::PACKAGE_COMMANDS
                .iter()
                .map(|(name, _)| (*name).to_string())
                .collect();
            pkgs.extend(KNOWN_PACKAGES.iter().map(|s| s.to_string()));
            if let Some(model) = inputs.cwl {
                pkgs.extend(model.package_names().iter().map(|s| s.to_string()));
            }
            pkgs.sort();
            pkgs.dedup();
            for package in pkgs {
                if starts_with_ci(&package, &prefix_key) {
                    let detail = inputs
                        .cwl
                        .and_then(|model| model.package(&package))
                        .and_then(|pkg| {
                            (!pkg.description.is_empty()).then(|| pkg.description.clone())
                        })
                        .unwrap_or_default();
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        package.clone(),
                        package,
                        detail,
                        "package",
                        None,
                        0,
                    );
                }
            }
        }
        "documentclass" => {
            for class in DOCUMENT_CLASSES {
                if starts_with_ci(class, &prefix_key) {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        (*class).to_string(),
                        (*class).to_string(),
                        String::new(),
                        "class",
                        None,
                        0,
                    );
                }
            }
        }
        "multicols" | "multicols*" => {
            // Numero di colonne obbligatorio: \begin{multicols}{n}
            for value in ["2", "3", "4", "5"] {
                if starts_with_ci(value, &prefix_key) {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        value.to_string(),
                        value.to_string(),
                        String::new(),
                        "argument",
                        None,
                        0,
                    );
                }
            }
        }
        _ => {
            // Argomento generico: prima gli argomenti già usati con lo
            // stesso comando (dal più frequente), poi le parole.
            for (value, count) in &inputs.latex.arguments.values {
                // L'argomento che si sta scrivendo conta già una volta.
                if *count <= 1 && value == prefix {
                    continue;
                }
                if starts_with_ci(value, &prefix_key) {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        value.clone(),
                        value.clone(),
                        format!("{count}×"),
                        "argument",
                        None,
                        0,
                    );
                }
            }
            // Ad argomento vuoto le parole del testo sono solo rumore (e
            // migliaia): bastano gli argomenti già usati.
            if !prefix.is_empty() || inputs.latex.arguments.values.is_empty() {
                word_candidates(prefix, inputs, scoring, out, seen, exact);
            }
        }
    }
}

/// Le parti di `words` (in ordine di byte) le cui parole possono cominciare
/// con `first` senza distinguere maiuscole, nell'ordine dell'elenco. Quelle
/// che cominciano con un carattere non ASCII restano sempre: alcuni hanno
/// una minuscola ASCII.
fn words_starting_like(words: &[String], first: Option<char>) -> [&[String]; 3] {
    let Some(first) = first.filter(char::is_ascii) else {
        return [words, &[], &[]];
    };
    let range = |byte: u8| {
        let from = words.partition_point(|word| word.as_bytes().first() < Some(&byte));
        let to = words.partition_point(|word| word.as_bytes().first() <= Some(&byte));
        &words[from..to]
    };
    let ascii = words.partition_point(|word| word.as_bytes().first() < Some(&0x80));
    let (low, up) = (first as u8, first.to_ascii_uppercase() as u8);
    let upper = if up == low { &[][..] } else { range(up) };
    [upper, range(low), &words[ascii..]]
}

fn word_candidates(
    prefix: &str,
    inputs: &Inputs<'_>,
    scoring: &Scoring,
    out: &mut Vec<Candidate>,
    seen: &mut HashSet<String>,
    exact: &mut Option<Candidate>,
) {
    let prefix_key = prefix.to_lowercase();
    // Snippet del linguaggio (trigger come etichetta).
    if inputs.snippets_enabled {
        for (lang, defs) in data::SNIPPETS.iter().chain(crate::code::SNIPPETS.iter()) {
            if *lang != inputs.language {
                continue;
            }
            for def in *defs {
                if starts_with_ci(def.trigger, &prefix_key) {
                    let mut cand = Candidate::new(
                        def.trigger.to_string(),
                        def.trigger.to_string(),
                        def.description.to_string(),
                        "snippet",
                    );
                    let (text, stops) = expand_snippet_full(def.body, inputs.snippet_vars);
                    let (caret, select) = stops.first().copied().unwrap_or((text.len(), 0));
                    cand.insert = text;
                    cand.caret_at = Some(caret);
                    cand.select_len = select;
                    cand.tabstops = stops;
                    let key = cand.label.to_lowercase();
                    if key == prefix_key {
                        if exact.is_none() {
                            *exact = Some(cand);
                        }
                    } else if seen.insert(key) {
                        out.push(cand);
                    }
                }
            }
        }
    }
    // Dizionario API statico del linguaggio (toggle
    // `autocomplete/api_dict` via `Scoring::api_dict_enabled`).
    for term in inputs.api_terms.iter().filter(|_| scoring.api_dict_enabled) {
        let parsed = parse_api_term(term);
        if starts_with_ci(&parsed.label, &prefix_key) {
            push_candidate(
                out,
                seen,
                exact,
                &prefix_key,
                parsed.label.clone(),
                parsed.label,
                parsed.detail,
                "api",
                None,
                0,
            );
        }
    }
    // Comandi LaTeX: pacchetti caricati (statici + CWL) e custom.
    if inputs.language == "latex" || inputs.language == "bibtex" {
        if let Some(index) = inputs.latex_index
            && inputs.user_constructs
        {
            for term in &index.custom_command_completions {
                let parsed = parse_api_term(term);
                if starts_with_ci(&parsed.label, &prefix_key) {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        parsed.label.clone(),
                        parsed.label,
                        parsed.detail,
                        "custom-command",
                        None,
                        0,
                    );
                }
            }
            for env in &index.custom_environments {
                for begin in [format!("\\begin{{{env}}}"), format!("\\end{{{env}}}")] {
                    if starts_with_ci(&begin, &prefix_key) {
                        push_candidate(
                            out,
                            seen,
                            exact,
                            &prefix_key,
                            begin.clone(),
                            begin,
                            String::new(),
                            "custom-env",
                            None,
                            0,
                        );
                    }
                }
            }
        }
        for package in inputs.packages {
            for term in table_lookup(data::PACKAGE_COMMANDS, package) {
                let parsed = parse_api_term(term);
                if starts_with_ci(&parsed.label, &prefix_key) {
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        parsed.label.clone(),
                        parsed.label,
                        parsed.detail,
                        "package-command",
                        None,
                        0,
                    );
                }
            }
        }
        if let Some(model) = inputs.cwl {
            for command in model.command_refs_for(inputs.packages) {
                let insert = command.completion();
                if starts_with_ci(&insert, &prefix_key) {
                    let detail = if !command.description.is_empty() {
                        command.description.clone()
                    } else {
                        command.signature.clone()
                    };
                    push_candidate(
                        out,
                        seen,
                        exact,
                        &prefix_key,
                        insert.clone(),
                        insert,
                        detail,
                        "cwl",
                        None,
                        0,
                    );
                }
            }
        }
    }
    // Parole del documento, poi di tutti i tab (se abilitato dal glue).
    // La parola che si sta scrivendo è già nel documento una volta: non
    // va proposta a sé stessa.
    let typed_once = scoring.docfreq.get(prefix).is_none_or(|count| *count <= 1);
    // Decine di migliaia di parole: per la prosa basta il prefisso, che si
    // scarta quasi sempre al primo carattere; i segmenti e le
    // sottosequenze servono ai comandi.
    let command_query = prefix_key.starts_with('\\');
    let candidates = if inputs.words_sorted {
        words_starting_like(inputs.words, prefix_key.chars().next())
    } else {
        [inputs.words, &[], &[]]
    };
    // Primo comando con ciascun nome: la ricerca lineare per ogni parola
    // costava millisecondi con `\` appena digitato.
    let known_commands: HashMap<&str, &oxi_cwl::CwlCommand> = match inputs.cwl {
        Some(model) if command_query => {
            let mut known = HashMap::with_capacity(model.commands.len());
            for command in &model.commands {
                known.entry(command.name.as_str()).or_insert(command);
            }
            known
        }
        _ => HashMap::new(),
    };
    for word in candidates
        .into_iter()
        .flatten()
        .chain(inputs.all_words.iter())
    {
        if typed_once && word == prefix {
            continue;
        }
        let matched = if command_query {
            word.starts_with('\\') && starts_with_ci(word, &prefix_key)
        } else {
            crate::matching::starts_with_lower(word, &prefix_key)
        };
        if matched {
            // Un comando usato nel documento ma di un pacchetto non
            // dichiarato (es. `\\hyperlink` caricato da `bookmark`): se un
            // CWL lo conosce, si inseriscono anche i suoi argomenti.
            let known = known_commands.get(word.as_str());
            let (label, detail, kind) = match known {
                Some(command) => (command.completion(), command.description.clone(), "cwl"),
                None => (word.clone(), String::new(), "word"),
            };
            push_candidate(
                out,
                seen,
                exact,
                &prefix_key,
                label.clone(),
                label,
                detail,
                kind,
                None,
                0,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_index_follows_edits_like_a_full_scan() {
        let unit = "\\section{Prima} parola città perché\nriga_due altro testo x\n";
        let mut text = unit.repeat(3_000);
        let mut index = WordIndex::default();
        index.update(&text, 1);
        assert_eq!(*index.counts(), extract_word_counts(&text));
        // Modifiche in punti diversi: inserimento, cancellazione, a capo.
        let edits: [(usize, usize, &str); 5] = [
            (10, 0, "nuova"),
            (text.len() / 2, 0, "\nmetà inserita\n"),
            (text.len() - 5, 3, ""),
            (40_000, 10, "zz"),
            (0, 0, "inizio "),
        ];
        for (revision, (at, remove, insert)) in edits.into_iter().enumerate() {
            let at = (0..=at).rev().find(|&i| text.is_char_boundary(i)).unwrap();
            let mut end = at + remove;
            while !text.is_char_boundary(end) {
                end += 1;
            }
            text.replace_range(at..end, insert);
            index.update(&text, revision as u64 + 2);
            assert_eq!(
                *index.counts(),
                extract_word_counts(&text),
                "modifica {revision}"
            );
            assert_eq!(
                *index.lower_counts(),
                lower_counts(&extract_word_counts(&text)),
                "minuscole {revision}"
            );
        }
        let words = index.words();
        let mut expected: Vec<String> = extract_words(&text);
        expected.sort_unstable();
        assert_eq!(*words, expected);
    }

    #[test]
    fn word_index_skips_the_unchanged_prefix() {
        let unit = "\\section{Prima} parola città perché\nriga_due altro testo x\n";
        let mut text = unit.repeat(4_000);
        let mut index = WordIndex::default();
        index.update(&text, 1);
        let _ = index.words();
        let edits = [
            (text.len() / 2, "nuova"),
            (3, "z"),
            (text.len(), " coda"),
            (70_000, "\n"),
        ];
        for (revision, (at, insert)) in edits.into_iter().enumerate() {
            let at = (0..=at).rev().find(|&i| text.is_char_boundary(i)).unwrap();
            text.insert_str(at, insert);
            index.update_from(&text, revision as u64 + 2, at);
            assert_eq!(*index.counts(), extract_word_counts(&text), "{revision}");
            index.words_built = None;
            let mut expected = extract_words(&text);
            expected.sort_unstable();
            assert_eq!(*index.words(), expected, "{revision}");
        }
        // Cancellare tutto toglie le parole dall'elenco.
        index.update_from("ultima riga", 9, 0);
        index.words_built = None;
        assert_eq!(*index.words(), ["riga", "ultima"]);
    }

    #[test]
    fn typing_rereads_only_the_edited_chunk() {
        // Righe di lunghezza diversa: i confini non si riallineano da soli.
        let mut text = String::new();
        for line in 0..12_000usize {
            text.push_str(&"parola ".repeat(1 + line * 7 % 23));
            text.push_str(&format!("riga{line}\n"));
        }
        let mut index = WordIndex::default();
        index.update(&text, 1);
        let at = text[..text.len() / 2].rfind(' ').unwrap();
        for step in 0..600usize {
            let before: Vec<u64> = index.chunks.iter().map(|(hash, _)| *hash).collect();
            text.insert_str(at, if step % 40 == 39 { "\n" } else { "x" });
            index.update_from(&text, step as u64 + 2, at);
            let changed = index
                .chunks
                .iter()
                .filter(|(hash, _)| !before.contains(hash))
                .count();
            assert!(changed <= 2, "tasto {step}: {changed} blocchi riletti");
        }
        assert_eq!(*index.counts(), extract_word_counts(&text));
        // Togliere l'a capo che chiude un blocco unisce due parole.
        let first = index.chunks[0].1;
        text.remove(first - 1);
        index.update_from(&text, 900, first - 1);
        assert_eq!(*index.counts(), extract_word_counts(&text));
    }

    #[test]
    fn detached_index_catches_up_with_later_edits() {
        let mut text = "alfa beta gamma\n".repeat(9_000);
        let mut index = WordIndex::detached(&text);
        assert_eq!(index.revision(), None);
        text.insert_str(70_000, " delta ");
        index.update_from(&text, 0, 0);
        assert_eq!(*index.counts(), extract_word_counts(&text));
    }

    #[test]
    fn sorted_words_give_the_same_candidates() {
        let mut words: Vec<String> = [
            "Alfa", "alba", "beta", "\\alpha", "\\Alpha", "àncora", "1a", "Zeta", "all-a",
        ]
        .map(String::from)
        .to_vec();
        words.sort_unstable();
        for prefix in ["al", "AL", "\\al", "à", "1", "z", "\\"] {
            let detected = detect_context(prefix).unwrap();
            let mut inp = inputs(&words, None, None, &[]);
            let labels = |inp: &Inputs<'_>| -> Vec<String> {
                candidates_with_scoring(&detected, inp, &Scoring::default(), 0, true)
                    .into_iter()
                    .map(|candidate| candidate.label)
                    .collect()
            };
            let plain = labels(&inp);
            inp.words_sorted = true;
            assert_eq!(labels(&inp), plain, "{prefix}");
        }
    }

    fn inputs<'a>(
        words: &'a [String],
        index: Option<&'a LatexIndex>,
        cwl: Option<&'a CwlModel>,
        packages: &'a [&'a str],
    ) -> Inputs<'a> {
        Inputs {
            words,
            words_sorted: false,
            all_words: &[],
            api_terms: &[],
            snippets_enabled: true,
            language: "latex",
            latex_index: index,
            user_constructs: true,
            cwl,
            packages,
            file_candidates: &[],
            option_candidates: &[],
            open_environments: &[],
            usage: Box::leak(Box::new(std::collections::HashMap::new())),
            env_usage: Box::leak(Box::new(std::collections::HashMap::new())),
            snippet_vars: Box::leak(Box::new(std::collections::HashMap::new())),
            latex: Box::leak(Box::new(LatexContext::default())),
        }
    }

    #[test]
    fn detects_contexts() {
        let word = detect_context("\\incl").unwrap();
        assert_eq!(word.detected, Detected::Word);
        assert_eq!(word.prefix, "\\incl");
        let env = detect_context("text \\begin{it").unwrap();
        assert_eq!(env.detected, Detected::Environment { is_end: false });
        assert_eq!(env.prefix, "it");
        let end = detect_context("\\end{ite").unwrap();
        assert_eq!(end.detected, Detected::Environment { is_end: true });
        let brace = detect_context("\\ref{sec:un").unwrap();
        assert_eq!(
            brace.detected,
            Detected::Brace {
                command: "ref".to_string()
            }
        );
        assert_eq!(brace.prefix, "sec:un");
        let def = detect_context("\\newcommand{\\fo").unwrap();
        assert_eq!(def.detected, Detected::Word);
        assert_eq!(def.prefix, "\\fo");
        let opt = detect_context("\\includegraphics[wid").unwrap();
        assert_eq!(
            opt.detected,
            Detected::Options {
                command: "\\includegraphics".to_string()
            }
        );
        assert_eq!(opt.prefix, "wid");
    }

    #[test]
    fn multicols_argument_offers_column_counts() {
        let detected = detect_context("\\begin{multicols}{").unwrap();
        assert_eq!(
            detected.detected,
            Detected::Brace {
                command: "multicols".to_string()
            }
        );
        let inp = inputs(&[], None, None, &[]);
        let out = candidates(&detected, &inp, 0, true);
        let labels: Vec<&str> = out.iter().map(|c| c.label.as_str()).collect();
        assert!(
            labels.contains(&"2") && labels.contains(&"3") && labels.contains(&"5"),
            "{labels:?}"
        );
    }

    #[test]
    fn latex_command_candidates_from_bundled_cwl() {
        let model = oxi_cwl::load_model(&[]);
        assert!(!model.package_names().is_empty(), "CWL bundled assenti");
        let detected = detect_context("\\incl").unwrap();
        let words: Vec<String> = Vec::new();
        let packages = ["graphicx"];
        let inp = inputs(&words, None, Some(&model), &packages);
        let out = candidates(&detected, &inp, 0, false);
        assert!(
            out.iter()
                .any(|c| c.label.contains("includegraphics") && c.insert.contains("{}")),
            "manca \\includegraphics: {:?}",
            out.iter().map(|c| &c.label).take(10).collect::<Vec<_>>()
        );
    }

    #[test]
    fn environment_candidates_include_standard_and_open_first() {
        let detected = detect_context("\\begin{it").unwrap();
        let words: Vec<String> = Vec::new();
        let mut inp = inputs(&words, None, None, &[]);
        let open_envs = ["itemize".to_string()];
        inp.open_environments = &open_envs;
        let out = candidates(&detected, &inp, 0, false);
        assert!(out.iter().any(|c| c.label == "itemize"));
        let end = detect_context("\\end{it").unwrap();
        let out = candidates(&end, &inp, 0, false);
        assert_eq!(out.first().map(|c| c.label.as_str()), Some("itemize"));
    }

    #[test]
    fn option_filter_handles_key_value() {
        let options = vec![
            "width=\\textwidth".to_string(),
            "height=2cm".to_string(),
            "draft".to_string(),
        ];
        assert_eq!(option_filter(&options, "wid"), vec!["width=\\textwidth"]);
        assert_eq!(option_filter(&options, "width=2"), Vec::<String>::new());
        assert_eq!(option_filter(&options, "width="), vec!["\\textwidth"]);
        assert_eq!(option_filter(&options, ""), options);
    }

    #[test]
    fn snippet_expansion_places_caret_on_first_tabstop() {
        let (text, stops) =
            expand_snippet_full("def ${1:nome}(${2:args}):\n    ${0:pass}", &HashMap::new());
        assert_eq!(text, "def nome(args):\n    pass");
        let (caret, select) = stops[0];
        assert_eq!(&text[caret..caret + select], "nome");
        assert_eq!(stops.len(), 3);
    }

    #[test]
    fn snippet_mirrored_tabstops_all_returned_grouped_by_index() {
        // Specchi braced e bare: TUTTE le occorrenze, non solo la
        // prima per indice, in ordine di documento nel gruppo.
        let (text, stops) = expand_snippet_full("${1:foo} and $1 and ${1}", &HashMap::new());
        assert_eq!(text, "foo and foo and foo");
        assert_eq!(stops, vec![(0, 3), (8, 3), (16, 3)]);

        // Raggruppamento per indice crescente anche se nel testo
        // l'indice 2 precede l'1; `$0` sempre per ultimo.
        let (text, stops) = expand_snippet_full("${2:b} ${1:a} $2 $1 $0", &HashMap::new());
        assert_eq!(text, "b a b a ");
        assert_eq!(stops, vec![(2, 1), (6, 1), (0, 1), (4, 1), (8, 0)]);
    }

    #[test]
    fn snippet_nested_placeholders_expand_recursively() {
        // Il default esterno è il testo dell'annidato già espanso;
        // entrambi i tabstop compaiono (esterno prima: indice 1 < 2).
        let (text, stops) = expand_snippet_full("${1:a${2:b}c}", &HashMap::new());
        assert_eq!(text, "abc");
        assert_eq!(stops, vec![(0, 3), (1, 1)]);

        let (text, stops) = expand_snippet_full("${1:${2:x}}", &HashMap::new());
        assert_eq!(text, "x");
        assert_eq!(stops, vec![(0, 1), (0, 1)]);

        // Il default annidato entra nella mappa specchi: `$2`
        // dopo l'annidato vale `x` e produce il suo tabstop.
        let (text, stops) = expand_snippet_full("${1:${2:x}} $2", &HashMap::new());
        assert_eq!(text, "x x");
        assert_eq!(stops, vec![(0, 1), (0, 1), (2, 1)]);
    }

    #[test]
    fn snippet_escapes_produce_literal_characters() {
        // `\$` non apre un tabstop.
        let (text, stops) = expand_snippet_full(r"\$1", &HashMap::new());
        assert_eq!(text, "$1");
        assert_eq!(stops, vec![(2, 0)]);

        // `\}` dentro un default non lo chiude e vale `}` letterale.
        let (text, stops) = expand_snippet_full(r"${1:a\}b} rest", &HashMap::new());
        assert_eq!(text, "a}b rest");
        assert_eq!(stops, vec![(0, 3)]);

        // `\\` vale `\` e lascia attivo il `$1` che segue.
        let (text, stops) = expand_snippet_full(r"\\$1", &HashMap::new());
        assert_eq!(text, "\\");
        assert_eq!(stops, vec![(1, 0)]);

        // Escape anche nel corpo: `\$` letterale, poi tabstop vero.
        let (text, stops) = expand_snippet_full(r"\$${1:x}", &HashMap::new());
        assert_eq!(text, "$x");
        assert_eq!(stops, vec![(1, 1)]);

        // Un `\` non di escape (LaTeX `\b`) resta intatto.
        let (text, stops) = expand_snippet_full(r"\begin{x}", &HashMap::new());
        assert_eq!(text, r"\begin{x}");
        assert_eq!(stops, vec![(text.len(), 0)]);
    }

    #[test]
    fn snippet_basic_cases_and_variables_unchanged() {
        // Variabile da `vars`, con precedenza sul default.
        let vars: HashMap<&str, String> = HashMap::from([("FILENAME", "main.tex".to_string())]);
        let (text, stops) = expand_snippet_full("${FILENAME:ignored} $0", &vars);
        assert_eq!(text, "main.tex ");
        assert_eq!(stops, vec![(9, 0)]);

        // Solo `$0`: finale a lunghezza zero in fondo.
        let (text, stops) = expand_snippet_full("x$0", &HashMap::new());
        assert_eq!(text, "x");
        assert_eq!(stops, vec![(1, 0)]);

        // Nessun tabstop: un solo stop vuoto a fine testo.
        let (text, stops) = expand_snippet_full("plain", &HashMap::new());
        assert_eq!(text, "plain");
        assert_eq!(stops, vec![(5, 0)]);
    }

    #[test]
    fn exact_latex_word_alone_opens_no_popup() {
        let words = vec!["\\vfill".to_string()];
        let detected = detect_context("\\vfill").unwrap();
        let inp = inputs(&words, None, None, &[]);
        let out = candidates(&detected, &inp, 0, false);
        assert!(out.is_empty(), "popup da sola voce esatta: {out:?}");
    }

    #[test]
    fn label_and_citation_candidates_from_index() {
        let source = oxi_latex::index::IndexedSource::new(
            None,
            "\\section{A}\\label{sec:uno}\n\\cite{knuth1984}\n\\begin{customenv}x\\end{customenv}\n"
                .to_string(),
        );
        let bib = oxi_latex::index::IndexedSource::new(
            Some(std::path::PathBuf::from("refs.bib")),
            "@book{knuth1984, author={Donald Knuth}, year={1984}}\n".to_string(),
        );
        let index = LatexIndex::build(vec![source, bib], None);
        let words: Vec<String> = Vec::new();
        let inp = inputs(&words, Some(&index), None, &[]);
        let ref_ctx = detect_context("\\ref{sec:u").unwrap();
        let out = candidates(&ref_ctx, &inp, 0, false);
        assert!(out.iter().any(|c| c.label == "sec:uno"), "{out:?}");
        let cite_ctx = detect_context("\\cite{knu").unwrap();
        let out = candidates(&cite_ctx, &inp, 0, false);
        assert!(out.iter().any(|c| c.label == "knuth1984"), "{out:?}");
    }

    #[test]
    fn ranking_before_cap_keeps_most_used_late_candidate() {
        // >MAX_CANDIDATES parole: il target, inserito per ultimo ma
        // con uso alto, deve sopravvivere al cap e salire in cima
        // (prima il cap in `push_candidate` lo tagliava fuori).
        let mut words: Vec<String> = (0..100).map(|i| format!("\\w{i:03}")).collect();
        words.push("\\wzz".to_string());
        let mut usage = std::collections::HashMap::new();
        usage.insert("cmd:\\wzz".to_string(), 50);
        let detected = detect_context("\\w").unwrap();
        let mut inp = inputs(&words, None, None, &[]);
        inp.usage = Box::leak(Box::new(usage));
        let out = candidates(&detected, &inp, 0, false);
        assert_eq!(out.len(), MAX_CANDIDATES, "{out:?}");
        assert_eq!(out.first().map(|c| c.label.as_str()), Some("\\wzz"));
    }

    #[test]
    fn ranking_before_empty_prefix_truncate_keeps_most_used() {
        // A prefisso vuoto il limite resta 20, ma DOPO il ranking:
        // il target con uso alto (inserito per ultimo, dopo snippet
        // e decine di parole) deve entrare nei 20 ed essere primo.
        let mut words: Vec<String> = (0..50).map(|i| format!("tok{i:02}")).collect();
        words.push("zztarget".to_string());
        let mut usage = std::collections::HashMap::new();
        usage.insert("cmd:zztarget".to_string(), 99);
        let detected = detect_context("testo ").unwrap();
        assert!(detected.prefix.is_empty());
        let mut inp = inputs(&words, None, None, &[]);
        inp.usage = Box::leak(Box::new(usage));
        let out = candidates(&detected, &inp, 0, true);
        assert_eq!(out.len(), 20, "{out:?}");
        assert_eq!(out.first().map(|c| c.label.as_str()), Some("zztarget"));
    }

    #[test]
    fn extract_word_counts_counts_occurrences() {
        let counts = extract_word_counts("foo bar foo \\baz \\baz \\baz x");
        assert_eq!(counts.get("foo"), Some(&2));
        assert_eq!(counts.get("\\baz"), Some(&3));
        assert_eq!(counts.get("bar"), Some(&1));
        assert!(!counts.contains_key("x"), "token <2 caratteri: {counts:?}");
        assert_eq!(extract_words("foo bar foo"), vec!["foo", "bar"]);
        // Il `\\\\` di fine riga non resta attaccato alla parola.
        let counts = extract_word_counts("incantatore\\\\ prova\\textbf{x} \\\\");
        assert_eq!(counts.get("incantatore"), Some(&1));
        assert_eq!(counts.get("prova"), Some(&1));
        assert_eq!(counts.get("\\textbf"), Some(&1));
        assert!(
            counts.keys().all(|word| !word[1..].contains('\\')),
            "{counts:?}"
        );
    }

    #[test]
    fn docfreq_is_tiebreaker_but_accept_count_stays_primary() {
        let words = vec!["\\alpha".to_string(), "\\beta".to_string()];
        let detected = detect_context("\\").unwrap();
        // Solo docfreq: \\beta (10 occorrenze) batte \\alpha (1).
        let mut inp = inputs(&words, None, None, &[]);
        let scoring = Scoring::from_docfreq(HashMap::from([
            ("\\alpha".to_string(), 1),
            ("\\beta".to_string(), 10),
        ]));
        let out = candidates_with_scoring(&detected, &inp, &scoring, 0, false);
        assert_eq!(
            out.first().map(|c| c.label.as_str()),
            Some("\\beta"),
            "{out:?}"
        );
        // Accettazione primaria: un uso di \\alpha batte qualunque
        // docfreq di \\beta (termine logaritmico limitato a 5000
        // contro i 10000 di un singolo punto di accettazione).
        let mut usage = std::collections::HashMap::new();
        usage.insert("cmd:\\alpha".to_string(), 1);
        inp.usage = Box::leak(Box::new(usage));
        let scoring = Scoring::from_docfreq(HashMap::from([
            ("\\alpha".to_string(), 1),
            ("\\beta".to_string(), 100_000),
        ]));
        let out = candidates_with_scoring(&detected, &inp, &scoring, 0, false);
        assert_eq!(
            out.first().map(|c| c.label.as_str()),
            Some("\\alpha"),
            "{out:?}"
        );
    }

    #[test]
    fn environments_follow_document_use_and_the_open_one_closes_first() {
        let words: Vec<String> = Vec::new();
        let mut inp = inputs(&words, None, None, &[]);
        let context = LatexContext {
            arguments: Arc::new(crate::matching::ArgumentModel {
                values: vec![
                    ("description".to_string(), 839),
                    ("tabularx".to_string(), 146),
                ],
                ..Default::default()
            }),
            ..LatexContext::default()
        };
        inp.latex = Box::leak(Box::new(context.clone()));
        let detected = detect_context("\\begin{").unwrap();
        let out = candidates(&detected, &inp, 0, true);
        assert_eq!(
            out.first().map(|c| c.label.as_str()),
            Some("description"),
            "{detected:?} {out:?}"
        );
        let open = vec!["itemize".to_string()];
        inp.open_environments = Box::leak(Box::new(open));
        inp.latex = Box::leak(Box::new(LatexContext {
            innermost_environment: Some("itemize".to_string()),
            ..context
        }));
        let detected = detect_context("\\end{").unwrap();
        let out = candidates(&detected, &inp, 0, true);
        assert_eq!(out.first().map(|c| c.label.as_str()), Some("itemize"));
    }

    #[test]
    fn api_priority_breaks_ties_and_api_dict_toggle_gates_terms() {
        static TERMS: &[&str] = &["\\foo?2\ndoc foo", "\\qux?1\ndoc qux"];
        let words: Vec<String> = Vec::new();
        let detected = detect_context("\\").unwrap();
        let mut inp = inputs(&words, None, None, &[]);
        inp.api_terms = TERMS;
        // ?1 (\\qux) batte ?2 (\\foo) a parità di uso/docfreq.
        let out = candidates(&detected, &inp, 0, false);
        assert_eq!(
            out.first().map(|c| c.label.as_str()),
            Some("\\qux"),
            "{out:?}"
        );
        // Toggle api_dict spento (via Scoring): nessun termine API.
        let scoring = Scoring {
            api_dict_enabled: false,
            ..Scoring::default()
        };
        let out = candidates_with_scoring(&detected, &inp, &scoring, 0, false);
        assert!(out.is_empty(), "api_dict spento: {out:?}");
    }

    #[test]
    fn expands_lsp_snippets_and_choices() {
        let (text, caret, select, stops) =
            expand_lsp_snippet("fn ${1:name}(${2}) -> ${3:()} {\n    ${0}\n}");
        assert_eq!(text, "fn name() -> () {\n    \n}");
        assert_eq!(&text[caret..caret + select], "name");
        assert!(!stops.is_empty());
        let (text, caret, select, _) = expand_lsp_snippet("pub ${1|fn,struct,enum|} ${2:name}");
        assert_eq!(text, "pub fn name");
        assert_eq!(caret, 4);
        assert_eq!(select, 2);
    }

    #[test]
    fn code_languages_have_snippets_and_api_terms() {
        for language in ["c++", "go", "rust", "typescript"] {
            assert!(
                crate::code::SNIPPETS
                    .iter()
                    .any(|(lang, defs)| *lang == language && !defs.is_empty()),
                "snippet mancanti per {language}"
            );
        }
        for language in ["go", "rust"] {
            assert!(
                crate::code::API_TERMS
                    .iter()
                    .any(|(lang, terms)| *lang == language && !terms.is_empty()),
                "termini API mancanti per {language}"
            );
        }
    }
}

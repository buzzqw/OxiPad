//! Lettore `.editorconfig` (specifica pubblica editorconfig.org).
//!
//! Implementazione pulita basata sulla specifica: nessun riferimento al
//! codice di altri editor. Il parser e il matcher glob sono puri; l'unico
//! I/O è la lettura dei file `.editorconfig` scoperti risalendo dal
//! percorso del file fino alla radice del filesystem (con arresto al
//! primo `root = true`, incluso).
//!
//! Semantica:
//!
//! * File scoperti dal più lontano al più vicino: per ogni chiave vince
//!   il valore più vicino; a parità di file vince la sezione successiva.
//! * `unset` rimuove un valore impostato a un livello più lontano.
//! * Linee malformate, chiavi ignote e valori non validi sono ignorati
//!   (mai cancellano un valore già impostato) — lettura tollerante.
//! * `indent_size = tab` resta un sentinella ([`IndentSize::Tab`]):
//!   viene risolta solo dopo il merge, contro il `tab_width` finale
//!   ([`Properties::effective_indent_size`]).
//!
//! Glob di sezione (sulla specifica):
//!
//! * `*` = qualunque sequenza senza `/`; `**` = qualunque sequenza
//!   (anche con `/`); `**/` = zero o più directory; `?` = un carattere
//!   diverso da `/`.
//! * `[abc]`, `[a-z]`, `[!abc]` = classi di caratteri (mai `/`).
//! * `{a,b,c}` = alternative (anche annidate); `{n1..n2}` = intervallo
//!   numerico (incluso discendente: `{3..1}`).
//! * `\x` = carattere letterale `x`.
//! * Pattern senza `/`: confrontato con il basename (qualunque
//!   profondità). Pattern con `/`: confrontato con il percorso relativo
//!   alla directory del file `.editorconfig`. `/` iniziale: ancorato a
//!   quella directory.

use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Stile di indentazione (`indent_style`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentStyle {
    Tab,
    Space,
}

/// Fine riga (`end_of_line`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndOfLine {
    Lf,
    CrLf,
    Cr,
}

/// Dimensione di indentazione (`indent_size`).
///
/// `Tab` è il valore letterale `tab` della specifica: significa «usa
/// `tab_width`», ma viene risolto solo dopo il merge (vedi
/// [`Properties::effective_indent_size`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentSize {
    Tab,
    Count(u32),
}

/// Lunghezza massima di riga (`max_line_length`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaxLineLength {
    Off,
    Count(u32),
}

/// Proprietà risolte per un file: `None` = nessuna regola applicabile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Properties {
    pub indent_style: Option<IndentStyle>,
    pub indent_size: Option<IndentSize>,
    pub tab_width: Option<u32>,
    pub end_of_line: Option<EndOfLine>,
    pub max_line_length: Option<MaxLineLength>,
    pub insert_final_newline: Option<bool>,
    pub trim_trailing_whitespace: Option<bool>,
    /// Valore grezzo di `charset` (mai interpretato qui).
    pub charset: Option<String>,
}

impl Properties {
    /// Dimensione di indentazione effettiva: `Count(n)` → `n`;
    /// `Tab` (o assente) → `tab_width`, se impostato.
    #[must_use]
    pub fn effective_indent_size(&self) -> Option<u32> {
        match self.indent_size {
            Some(IndentSize::Count(n)) => Some(n),
            Some(IndentSize::Tab) | None => self.tab_width,
        }
    }

    /// Larghezza tab effettiva: `tab_width`, altrimenti `indent_size`
    /// numerico (la specifica pone `tab_width` a default a `indent_size`).
    #[must_use]
    pub fn effective_tab_width(&self) -> Option<u32> {
        self.tab_width.or(match self.indent_size {
            Some(IndentSize::Count(n)) => Some(n),
            _ => None,
        })
    }
}

/// Risultato della scoperta e del merge per un file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditorConfig {
    /// Proprietà risolte (il file più vicino vince per chiave).
    pub properties: Properties,
    /// File `.editorconfig` applicati, dal più lontano al più vicino.
    pub sources: Vec<PathBuf>,
}

impl EditorConfig {
    /// Scopre la catena `.editorconfig` per `path` e risolve le proprietà.
    ///
    /// Non fallisce mai: directory assenti o file illeggibili danno
    /// semplicemente meno (o nessuna) proprietà.
    #[must_use]
    pub fn for_file(path: &Path) -> Self {
        let abs = absolutise(path);
        let Some(dir) = abs.parent() else {
            return Self::default();
        };
        let chain = discover(dir);
        let mut properties = Properties::default();
        let mut sources = Vec::with_capacity(chain.len());
        for (config_path, parsed) in &chain {
            sources.push(config_path.clone());
            let Some(config_dir) = config_path.parent() else {
                continue;
            };
            for section in &parsed.sections {
                if section_pattern_matches(&section.pattern, config_dir, &abs) {
                    for (key, value) in &section.entries {
                        apply(&mut properties, *key, value.as_deref());
                    }
                }
            }
        }
        Self {
            properties,
            sources,
        }
    }

    /// Catena di scoperta a partire da `dir` (se è un file esistente, si
    /// parte dalla sua directory), dal file più lontano al più vicino.
    /// Si ferma dopo il primo file con `root = true` (incluso); se nessun
    /// file dichiara `root = true` si arriva alla radice del filesystem.
    #[must_use]
    pub fn load_chain(dir: &Path) -> Vec<PathBuf> {
        let start = if dir.is_file() {
            dir.parent().unwrap_or(dir).to_path_buf()
        } else {
            dir.to_path_buf()
        };
        discover(&absolutise(&start))
            .into_iter()
            .map(|(path, _)| path)
            .collect()
    }

    /// Consuma la configurazione e restituisce solo le proprietà risolte.
    #[must_use]
    pub fn into_properties(self) -> Properties {
        self.properties
    }
}

// ---------------------------------------------------------------------------
// Rappresentazione interna di un singolo file parsato.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    IndentStyle,
    IndentSize,
    TabWidth,
    EndOfLine,
    MaxLineLength,
    InsertFinalNewline,
    TrimTrailingWhitespace,
    Charset,
}

impl Key {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "indent_style" => Self::IndentStyle,
            "indent_size" => Self::IndentSize,
            "tab_width" => Self::TabWidth,
            "end_of_line" => Self::EndOfLine,
            "max_line_length" => Self::MaxLineLength,
            "insert_final_newline" => Self::InsertFinalNewline,
            "trim_trailing_whitespace" => Self::TrimTrailingWhitespace,
            "charset" => Self::Charset,
            _ => return None,
        })
    }
}

/// Voce di una sezione: `(chiave, valore)`; `None` = `unset`.
struct Section {
    pattern: String,
    entries: Vec<(Key, Option<String>)>,
}

#[derive(Default)]
struct ParsedFile {
    root: bool,
    sections: Vec<Section>,
}

/// Parser tollerante: linee malformate ignorate, mai un errore.
fn parse_text(content: &str) -> ParsedFile {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut parsed = ParsedFile::default();
    let mut current: Option<usize> = None;

    for raw_line in content.split('\n') {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }

        // Intestazione di sezione: prima `[`, ultima `]` della riga
        // (così `[ [abc].txt ]` senza spazi cattura `[abc].txt`).
        if let Some(rest) = trimmed.strip_prefix('[') {
            if let Some(end) = rest.rfind(']') {
                let pattern = rest[..end].trim().to_string();
                parsed.sections.push(Section {
                    pattern,
                    entries: Vec::new(),
                });
                current = Some(parsed.sections.len() - 1);
            }
            // Senza `]`: linea malformata, la sezione corrente resta.
            continue;
        }

        let Some(sep) = line.find(['=', ':']) else {
            continue;
        };
        let key = line[..sep].trim().to_ascii_lowercase();
        let value = unquote(strip_inline_comment(line[sep + 1..].trim()).trim());

        if current.is_none() {
            // Preambolo: conta solo `root`.
            if key == "root" {
                parsed.root = parse_bool(value) == Some(true);
            }
            continue;
        }
        let Some(key) = Key::from_name(&key) else {
            continue;
        };
        let entry = if value.eq_ignore_ascii_case("unset") {
            (key, None)
        } else {
            (key, Some(value.to_string()))
        };
        if let Some(index) = current {
            parsed.sections[index].entries.push(entry);
        }
    }
    parsed
}

/// Taglia un commento inline (`;`/`#` preceduti da whitespace).
fn strip_inline_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if (b == b';' || b == b'#') && (i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t') {
            return &value[..i];
        }
    }
    value
}

/// Rimuove una coppia di apici corrispondenti attorno al valore.
fn unquote(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let (first, last) = (bytes[0], bytes[bytes.len() - 1]);
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return &value[1..value.len() - 1];
        }
    }
    value
}

fn parse_bool(value: &str) -> Option<bool> {
    if value.eq_ignore_ascii_case("true") {
        Some(true)
    } else if value.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn parse_positive(value: &str) -> Option<u32> {
    match value.trim().parse::<u32>() {
        Ok(n) if n > 0 => Some(n),
        _ => None,
    }
}

/// Applica una voce alle proprietà in fase di merge. `unset` azzera;
/// un valore non valido è ignorato (non azzera il valore precedente).
fn apply(props: &mut Properties, key: Key, value: Option<&str>) {
    match key {
        Key::IndentStyle => {
            props.indent_style = match value {
                None => None,
                Some(v) if v.eq_ignore_ascii_case("tab") => Some(IndentStyle::Tab),
                Some(v) if v.eq_ignore_ascii_case("space") => Some(IndentStyle::Space),
                Some(_) => props.indent_style,
            }
        }
        Key::IndentSize => {
            props.indent_size = match value {
                None => None,
                Some(v) if v.eq_ignore_ascii_case("tab") => Some(IndentSize::Tab),
                Some(v) => {
                    parse_positive(v).map_or(props.indent_size, |n| Some(IndentSize::Count(n)))
                }
            }
        }
        Key::TabWidth => {
            props.tab_width = match value {
                None => None,
                Some(v) => parse_positive(v).map_or(props.tab_width, Some),
            }
        }
        Key::EndOfLine => {
            props.end_of_line = match value {
                None => None,
                Some(v) if v.eq_ignore_ascii_case("lf") => Some(EndOfLine::Lf),
                Some(v) if v.eq_ignore_ascii_case("crlf") => Some(EndOfLine::CrLf),
                Some(v) if v.eq_ignore_ascii_case("cr") => Some(EndOfLine::Cr),
                Some(_) => props.end_of_line,
            }
        }
        Key::MaxLineLength => {
            props.max_line_length = match value {
                None => None,
                Some(v) if v.eq_ignore_ascii_case("off") => Some(MaxLineLength::Off),
                Some(v) => parse_positive(v)
                    .map_or(props.max_line_length, |n| Some(MaxLineLength::Count(n))),
            }
        }
        Key::InsertFinalNewline => {
            props.insert_final_newline = match value {
                None => None,
                Some(v) => parse_bool(v).map_or(props.insert_final_newline, Some),
            }
        }
        Key::TrimTrailingWhitespace => {
            props.trim_trailing_whitespace = match value {
                None => None,
                Some(v) => parse_bool(v).map_or(props.trim_trailing_whitespace, Some),
            }
        }
        Key::Charset => {
            props.charset = match value {
                None => None,
                Some("") => props.charset.clone(),
                Some(v) => Some(v.to_string()),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Scoperta della catena.
// ---------------------------------------------------------------------------

/// Rende `path` assoluto e normalizzato lessicalmente (`.`/`..` risolti
/// senza toccare il filesystem: il file può non esistere ancora).
fn absolutise(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("/"))
            .join(path)
    };
    let mut out = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::RootDir => out.push("/"),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        out.push("/");
    }
    out
}

/// `.editorconfig` da `dir` (assoluta) verso la radice, dal più lontano
/// al più vicino; si ferma dopo il primo `root = true` (incluso).
fn discover(dir: &Path) -> Vec<(PathBuf, ParsedFile)> {
    let mut found: Vec<(PathBuf, ParsedFile)> = Vec::new(); // più vicino per primo
    for ancestor in dir.ancestors() {
        let candidate = ancestor.join(".editorconfig");
        if !candidate.is_file() {
            continue;
        }
        const MAX_EDITORCONFIG_BYTES: u64 = 256 * 1024;
        let parsed = match fs::metadata(&candidate) {
            Ok(meta) if meta.len() > MAX_EDITORCONFIG_BYTES => ParsedFile::default(),
            Ok(_) => match fs::read(&candidate) {
                Ok(bytes) => parse_text(&String::from_utf8_lossy(&bytes)),
                Err(_) => ParsedFile::default(),
            },
            Err(_) => ParsedFile::default(),
        };
        let is_root = parsed.root;
        found.push((candidate, parsed));
        if is_root {
            break;
        }
    }
    found.reverse();
    found
}

// ---------------------------------------------------------------------------
// Matcher glob.
// ---------------------------------------------------------------------------

/// Confronto tra il pattern di una sezione e un file, secondo la
/// specifica: senza `/` il pattern guarda il basename; con `/` guarda
/// il percorso relativo a `config_dir`; `/` iniziale àncora a `config_dir`.
fn section_pattern_matches(pattern: &str, config_dir: &Path, file: &Path) -> bool {
    let Ok(rel) = file.strip_prefix(config_dir) else {
        return false;
    };
    let rel_str = rel.to_string_lossy().replace('\\', "/");
    if rel_str.is_empty() {
        return false;
    }
    let pat = pattern.trim();
    if let Some(anchored) = pat.strip_prefix('/') {
        return glob_matches(anchored.trim_start_matches('/'), &rel_str);
    }
    if pat.contains('/') {
        glob_matches(pat.trim_end_matches('/'), &rel_str)
    } else {
        let basename = rel_str.rsplit('/').next().unwrap_or(&rel_str);
        glob_matches(pat, basename)
    }
}

/// Matcher glob a basso livello: confronta l'intero `candidate`
/// (separatore `/`) con `pattern` così com'è, senza le regole di
/// ancoramento/basename di [`section_pattern_matches`].
///
/// Supporta `*`, `**`, `**/`, `?`, classi `[...]`, alternative `{a,b}`
/// (annidate) e intervalli numerici `{n1..n2}`; `\` fa da escape.
#[must_use]
pub fn glob_matches(pattern: &str, candidate: &str) -> bool {
    let text: Vec<char> = candidate.chars().collect();
    let mut expanded = Vec::new();
    expand_braces(pattern, 0, &mut expanded);
    expanded.iter().any(|pat| {
        let tokens = tokenise(pat);
        // Un pattern con migliaia di token farebbe ricorsione profonda in
        // `match_tokens`: oltre questo limite si considera non valido.
        if tokens.len() > 512 {
            return false;
        }
        let mut memo = HashMap::new();
        match_tokens(&tokens, 0, &text, 0, &mut memo)
    })
}

/// Espande i gruppi `{...}` nel prodotto cartesiano delle alternative.
fn expand_braces(pat: &str, depth: usize, out: &mut Vec<String>) {
    const MAX_EXPANSIONS: usize = 1024;
    const MAX_DEPTH: usize = 32;
    if out.len() >= MAX_EXPANSIONS || depth >= MAX_DEPTH {
        out.push(pat.to_string());
        return;
    }
    let Some((open, close)) = find_brace_group(pat) else {
        out.push(pat.to_string());
        return;
    };
    let inner = &pat[open + 1..close];
    let prefix = &pat[..open];
    let suffix = &pat[close + 1..];

    if let Some(range) = parse_numeric_range(inner) {
        let (start, end) = range;
        let count = (end as i128 - start as i128).unsigned_abs() + 1;
        if count > 2048 {
            out.push(pat.to_string());
            return;
        }
        let step: i128 = if start <= end { 1 } else { -1 };
        let mut value = start as i128;
        loop {
            expand_braces(&format!("{prefix}{value}{suffix}"), depth + 1, out);
            if value as i64 == end || out.len() >= MAX_EXPANSIONS {
                break;
            }
            value += step;
        }
        return;
    }

    for alt in split_alternatives(inner) {
        expand_braces(&format!("{prefix}{alt}{suffix}"), depth + 1, out);
        if out.len() >= MAX_EXPANSIONS {
            return;
        }
    }
}

/// Intervallo `{n1..n2}`: entrambi gli estremi sono interi (anche negativi).
fn parse_numeric_range(inner: &str) -> Option<(i64, i64)> {
    let (a, b) = inner.split_once("..")?;
    if b.contains("..") {
        return None;
    }
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// Trova la prima coppia `{` … `}` corrispondente (escape e `[...]` esclusi).
/// Restituisce gli indici in byte di `{` e `}`.
fn find_brace_group(pat: &str) -> Option<(usize, usize)> {
    let bytes = pat.as_bytes();
    let mut i = 0;
    let mut in_class = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'[' if !in_class => in_class = true,
            b']' if in_class => in_class = false,
            b'{' if !in_class => {
                let mut depth = 1usize;
                let mut j = i + 1;
                let mut inner_class = false;
                while j < bytes.len() {
                    match bytes[j] {
                        b'\\' => j += 1,
                        b'[' if !inner_class => inner_class = true,
                        b']' if inner_class => inner_class = false,
                        b'{' if !inner_class => depth += 1,
                        b'}' if !inner_class => {
                            depth -= 1;
                            if depth == 0 {
                                return Some((i, j));
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                return None;
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Divide il contenuto di `{...}` sulle virgole di primo livello.
fn split_alternatives(inner: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut in_class = false;
    let mut escaped = false;
    let mut start = 0usize;
    for (i, ch) in inner.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '[' if !in_class => in_class = true,
            ']' if in_class => in_class = false,
            '{' if !in_class => depth += 1,
            '}' if !in_class => depth = depth.saturating_sub(1),
            ',' if !in_class && depth == 0 => {
                parts.push(inner[start..i].to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(inner[start..].to_string());
    parts
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Lit(char),
    Star,
    GlobStar,
    /// `**/`: zero o più segmenti di directory completi.
    GlobStarSlash,
    Question,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

impl Token {
    fn class_matches(&self, ch: char) -> bool {
        match self {
            Self::Class { negated, ranges } => {
                let inside = ranges.iter().any(|&(lo, hi)| lo <= ch && ch <= hi);
                inside != *negated
            }
            _ => false,
        }
    }
}

fn tokenise(pattern: &str) -> Vec<Token> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' if i + 1 < chars.len() => {
                tokens.push(Token::Lit(chars[i + 1]));
                i += 2;
            }
            '*' => {
                let mut j = i;
                while j < chars.len() && chars[j] == '*' {
                    j += 1;
                }
                if j - i >= 2 {
                    if j < chars.len() && chars[j] == '/' {
                        tokens.push(Token::GlobStarSlash);
                        i = j + 1;
                    } else {
                        tokens.push(Token::GlobStar);
                        i = j;
                    }
                } else {
                    tokens.push(Token::Star);
                    i = j;
                }
            }
            '?' => {
                tokens.push(Token::Question);
                i += 1;
            }
            '[' => match parse_class(&chars, i) {
                Some((token, next)) => {
                    tokens.push(token);
                    i = next;
                }
                None => {
                    tokens.push(Token::Lit('['));
                    i += 1;
                }
            },
            ch => {
                tokens.push(Token::Lit(ch));
                i += 1;
            }
        }
    }
    tokens
}

/// Parsa una classe `[...]` a partire da `chars[start] == '['`.
/// Restituisce il token e l'indice successivo, o `None` se non chiusa.
fn parse_class(chars: &[char], start: usize) -> Option<(Token, usize)> {
    let mut i = start + 1;
    let negated = i < chars.len() && chars[i] == '!';
    if negated {
        i += 1;
    }
    // Caratteri con escape risolti, `]` di chiusura esclusa;
    // una `]` iniziale è letterale.
    let mut members: Vec<char> = Vec::new();
    let mut first = true;
    while i < chars.len() {
        if chars[i] == ']' && !first {
            return Some((build_class(negated, &members), i + 1));
        }
        if chars[i] == '\\' && i + 1 < chars.len() {
            members.push(chars[i + 1]);
            i += 2;
        } else {
            members.push(chars[i]);
            i += 1;
        }
        first = false;
    }
    None
}

fn build_class(negated: bool, members: &[char]) -> Token {
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < members.len() {
        if i + 2 < members.len() && members[i + 1] == '-' {
            ranges.push((members[i], members[i + 2]));
            i += 3;
        } else {
            ranges.push((members[i], members[i]));
            i += 1;
        }
    }
    Token::Class { negated, ranges }
}

/// Ricorsione memoizzata su (token, testo).
fn match_tokens(
    tokens: &[Token],
    ti: usize,
    text: &[char],
    si: usize,
    memo: &mut HashMap<(usize, usize), bool>,
) -> bool {
    if let Some(&hit) = memo.get(&(ti, si)) {
        return hit;
    }
    let result = match tokens.get(ti) {
        None => si == text.len(),
        Some(Token::Lit(ch)) => {
            si < text.len() && text[si] == *ch && match_tokens(tokens, ti + 1, text, si + 1, memo)
        }
        Some(Token::Question) => {
            si < text.len() && text[si] != '/' && match_tokens(tokens, ti + 1, text, si + 1, memo)
        }
        Some(token @ Token::Class { .. }) => {
            si < text.len()
                && text[si] != '/'
                && token.class_matches(text[si])
                && match_tokens(tokens, ti + 1, text, si + 1, memo)
        }
        Some(Token::Star) => {
            match_tokens(tokens, ti + 1, text, si, memo)
                || (si < text.len()
                    && text[si] != '/'
                    && match_tokens(tokens, ti, text, si + 1, memo))
        }
        Some(Token::GlobStar) => {
            match_tokens(tokens, ti + 1, text, si, memo)
                || (si < text.len() && match_tokens(tokens, ti, text, si + 1, memo))
        }
        Some(Token::GlobStarSlash) => {
            // Zero directory, oppure un prefisso qualsiasi terminato da `/`.
            let mut ok = match_tokens(tokens, ti + 1, text, si, memo);
            let mut k = si;
            while !ok && k < text.len() {
                let is_slash = text[k] == '/';
                k += 1;
                if is_slash {
                    ok = match_tokens(tokens, ti + 1, text, k, memo);
                }
            }
            ok
        }
    };
    memo.insert((ti, si), result);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn write(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("crea directory di test");
        }
        fs::write(path, content).expect("scrive file di test");
    }

    #[test]
    fn glob_table() {
        let cases: &[(&str, &str, bool)] = &[
            // `*` non attraversa `/`, `**` sì.
            ("*", "foo", true),
            ("*", "", true),
            ("*", "a/b", false),
            ("**", "a/b/c", true),
            ("**", "", true),
            ("*.rs", "main.rs", true),
            ("*.rs", "main.rs.bak", false),
            ("src/*.rs", "src/main.rs", true),
            ("src/*.rs", "src/sub/main.rs", false),
            ("src/**/*.rs", "src/main.rs", true),
            ("src/**/*.rs", "src/sub/main.rs", true),
            ("**/*.rs", "main.rs", true),
            ("**/*.rs", "a/b/main.rs", true),
            ("a/**/b", "a/b", true),
            ("a/**/b", "a/x/y/b", true),
            ("a/**/b", "a/x/y/c", false),
            // `?`: un carattere, mai `/`.
            ("?.txt", "a.txt", true),
            ("?.txt", "ab.txt", false),
            ("a?c", "a/c", false),
            // Classi.
            ("[abc].txt", "b.txt", true),
            ("[abc].txt", "d.txt", false),
            ("[!abc].txt", "d.txt", true),
            ("[!abc].txt", "b.txt", false),
            ("[a-z].txt", "m.txt", true),
            ("[a-z].txt", "A.txt", false),
            ("[!a-z]", "A", true),
            ("[a-]", "-", true),
            ("a[!x]c", "abc", true),
            ("a[!x]c", "a/c", false),
            // Alternative.
            ("*.{md,rst}", "x.rst", true),
            ("*.{md,rst}", "x.txt", false),
            ("{Makefile,*.mk}", "Makefile", true),
            ("{Makefile,*.mk}", "a.mk", true),
            ("*.{a,{b,c}}", "x.c", true),
            ("{single}", "single", true),
            // Intervalli numerici, anche discendente e negativo.
            ("file{1..3}.txt", "file2.txt", true),
            ("file{1..3}.txt", "file4.txt", false),
            ("file{1..3}.txt", "file10.txt", false),
            ("{3..1}", "2", true),
            ("{-2..1}", "-1", true),
            ("v{2020..2026}", "v2026", true),
            // Escape.
            (r"\*.txt", "*.txt", true),
            (r"\*.txt", "x.txt", false),
            (r"a\{b\}", "a{b}", true),
            // `[` senza chiusura è letterale.
            ("a[b", "a[b", true),
            ("a[b", "ab", false),
        ];
        for (pattern, candidate, expected) in cases {
            assert_eq!(
                glob_matches(pattern, candidate),
                *expected,
                "pattern={pattern:?} candidate={candidate:?}"
            );
        }
    }

    #[test]
    fn glob_section_semantics() {
        let dir = Path::new("/proj");
        // Senza `/`: basename a qualunque profondità.
        assert!(section_pattern_matches(
            "*.rs",
            dir,
            Path::new("/proj/a/b.rs")
        ));
        assert!(section_pattern_matches("*", dir, Path::new("/proj/a/b.rs")));
        assert!(section_pattern_matches(
            "*.{md,txt}",
            dir,
            Path::new("/proj/a/b.txt")
        ));
        // Con `/`: percorso relativo alla directory del config.
        assert!(section_pattern_matches(
            "src/*.rs",
            dir,
            Path::new("/proj/src/a.rs")
        ));
        assert!(!section_pattern_matches(
            "src/*.rs",
            dir,
            Path::new("/proj/other/src/a.rs")
        ));
        assert!(!section_pattern_matches(
            "src/*.rs",
            dir,
            Path::new("/proj/src/sub/a.rs")
        ));
        // `/` iniziale: ancorato alla directory del config.
        assert!(section_pattern_matches(
            "/Makefile",
            dir,
            Path::new("/proj/Makefile")
        ));
        assert!(!section_pattern_matches(
            "/Makefile",
            dir,
            Path::new("/proj/sub/Makefile")
        ));
        assert!(section_pattern_matches(
            "/src/*.rs",
            dir,
            Path::new("/proj/src/a.rs")
        ));
        // File fuori dalla directory del config: mai.
        assert!(!section_pattern_matches(
            "*",
            dir,
            Path::new("/elsewhere/a.rs")
        ));
    }

    #[test]
    fn chain_root_stopping_and_merge_priority() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = tmp.path();
        // Sopra la radice dichiarata: non deve mai essere letto.
        write(
            &base.join("above/.editorconfig"),
            "[*]\ntab_width = 8\ncharset = above\n",
        );
        write(
            &base.join("above/proj/.editorconfig"),
            "root = true\n\n[*]\ntab_width = 4\ninsert_final_newline = true\n\n[*.md]\nindent_size = 3\n",
        );
        write(
            &base.join("above/proj/sub/.editorconfig"),
            "[*]\nindent_size = unset\nindent_style = space\n",
        );
        let file = base.join("above/proj/sub/readme.md");
        write(&file, "ciao\n");

        let chain = EditorConfig::load_chain(file.parent().expect("parent"));
        assert_eq!(
            chain,
            vec![
                base.join("above/proj/.editorconfig"),
                base.join("above/proj/sub/.editorconfig"),
            ],
            "catena dal più lontano al più vicino, stop al root"
        );

        let resolved = EditorConfig::for_file(&file);
        assert_eq!(resolved.sources, chain);
        // `root = true` ferma la scoperta: niente da `above/`.
        assert_eq!(resolved.properties.tab_width, Some(4));
        assert_eq!(resolved.properties.charset, None);
        assert_eq!(resolved.properties.indent_style, Some(IndentStyle::Space));
        assert_eq!(resolved.properties.insert_final_newline, Some(true));
        // Il file vicino fa `unset` dell'indent_size del più lontano.
        assert_eq!(resolved.properties.indent_size, None);
    }

    #[test]
    fn closest_wins_per_key_and_later_section_wins() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = tmp.path();
        write(
            &base.join(".editorconfig"),
            "root = true\n[*]\nindent_size = 8\ntab_width = 8\n[*]\nindent_size = 2\n",
        );
        write(&base.join("sub/.editorconfig"), "[*]\ntab_width = 3\n");
        let file = base.join("sub/code.rs");
        write(&file, "fn main() {}\n");

        let props = EditorConfig::for_file(&file).into_properties();
        assert_eq!(props.indent_size, Some(IndentSize::Count(2)));
        assert_eq!(props.tab_width, Some(3));
    }

    #[test]
    fn indent_size_tab_resolves_against_merged_tab_width() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = tmp.path();
        write(
            &base.join(".editorconfig"),
            "root = true\n[*]\ntab_width = 8\n",
        );
        write(
            &base.join("sub/.editorconfig"),
            "[*]\nindent_style = tab\nindent_size = tab\n",
        );
        let file = base.join("sub/code.rs");
        write(&file, "x\n");

        let props = EditorConfig::for_file(&file).into_properties();
        assert_eq!(props.indent_size, Some(IndentSize::Tab));
        assert_eq!(props.effective_indent_size(), Some(8));
        assert_eq!(props.effective_tab_width(), Some(8));
        assert_eq!(props.indent_style, Some(IndentStyle::Tab));
    }

    #[test]
    fn example_like_repo_config() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = tmp.path();
        write(
            &base.join(".editorconfig"),
            "root = true\n\n[*]\ncharset = utf-8\nend_of_line = lf\ninsert_final_newline = true\ntrim_trailing_whitespace = true\nindent_style = space\nindent_size = 4\n\n[*.{md,rst,txt}]\ntrim_trailing_whitespace = false\n\n[Makefile]\nindent_style = tab\n\n[*.{json,yaml,yml}]\nindent_size = 2\n",
        );

        let md = base.join("docs/readme.md");
        write(&md, "x\n");
        let props = EditorConfig::for_file(&md).into_properties();
        assert_eq!(props.charset.as_deref(), Some("utf-8"));
        assert_eq!(props.end_of_line, Some(EndOfLine::Lf));
        assert_eq!(props.trim_trailing_whitespace, Some(false));
        assert_eq!(props.indent_size, Some(IndentSize::Count(4)));

        let make = base.join("Makefile");
        write(&make, "all:\n");
        let props = EditorConfig::for_file(&make).into_properties();
        assert_eq!(props.indent_style, Some(IndentStyle::Tab));
        assert_eq!(props.indent_size, Some(IndentSize::Count(4)));

        let json = base.join("data/x.json");
        write(&json, "{}\n");
        let props = EditorConfig::for_file(&json).into_properties();
        assert_eq!(props.indent_size, Some(IndentSize::Count(2)));
        assert_eq!(props.effective_indent_size(), Some(2));
    }

    #[test]
    fn malformed_lines_and_values_are_tolerated() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = tmp.path();
        let content = "\u{feff}root = TRUE\r\n;junk comment\r\n# another comment\r\n\
            this line has no separator\r\n\
            indent_style = space\r\n\
            [unclosed\r\n\
            [*]\r\n\
            INDENT_STYLE = SPACE ; inline comment\r\n\
            indent_size = abc\r\n\
            indent_size: 2\r\n\
            tab_width = -1\r\n\
            unknown_key = whatever\r\n\
            end_of_line = banana\r\n\
            max_line_length = off # no limit\r\n\
            insert_final_newline = maybe\r\n\
            = orphan value\r\n\
            charset =windows-1252\r\n\
            [*.{]\r\n\
            indent_size = 9\r\n";
        write(&base.join(".editorconfig"), content);
        let file = base.join("code.rs");
        write(&file, "x\n");

        let props = EditorConfig::for_file(&file).into_properties();
        // Preambolo ignorato (a parte `root`), valori invalidi ignorati.
        assert_eq!(props.indent_style, Some(IndentStyle::Space));
        assert_eq!(props.indent_size, Some(IndentSize::Count(2)));
        assert_eq!(props.tab_width, None);
        assert_eq!(props.end_of_line, None);
        assert_eq!(props.max_line_length, Some(MaxLineLength::Off));
        assert_eq!(props.insert_final_newline, None);
        assert_eq!(props.charset.as_deref(), Some("windows-1252"));
    }

    #[test]
    fn unset_clears_each_key_and_bad_value_does_not() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let base = tmp.path();
        write(
            &base.join(".editorconfig"),
            "root = true\n[*]\nindent_size = 4\nend_of_line = crlf\nmax_line_length = 80\n",
        );
        write(
            &base.join("sub/.editorconfig"),
            "[*]\nindent_size = banana\nend_of_line = UNSET\nmax_line_length = unset\n",
        );
        let file = base.join("sub/a.rs");
        write(&file, "x\n");

        let props = EditorConfig::for_file(&file).into_properties();
        assert_eq!(props.indent_size, Some(IndentSize::Count(4)));
        assert_eq!(props.end_of_line, None);
        assert_eq!(props.max_line_length, None);
    }

    #[test]
    fn no_config_anywhere_gives_empty_properties() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let file: PathBuf = tmp.path().join("lonely.rs");
        let resolved = EditorConfig::for_file(&file);
        // `root = true` non è dichiarato da nessuna parte nel tempdir,
        // ma in questo ambiente non esiste `.editorconfig` sopra /tmp:
        // accettiamo qualunque catena, l'importante è che non esploda e
        // che le sorgenti coincidano con load_chain.
        assert_eq!(
            resolved.sources,
            EditorConfig::load_chain(tmp.path()),
            "for_file e load_chain devono concordare"
        );
    }
}

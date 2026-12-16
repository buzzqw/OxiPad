//! Controllo ortografico come nell'upstream: le parole da controllare sono
//! quelle della prosa (`editor/spellcheck.py`, `iter_spell_words`), non i
//! comandi, le chiavi, la matematica o i commenti LaTeX; la revisione è il
//! dialogo di `ui/spell_check_dialog.py`.

use super::*;
use iced::widget::{column, row};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// Una parola da controllare, con gli estremi in byte nel testo originale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

const OPAQUE_ENVIRONMENTS: &str = "verbatim verbatim* Verbatim Verbatim* BVerbatim lstlisting \
    minted comment filecontents filecontents* alltt math displaymath equation equation* align \
    align* alignat alignat* flalign flalign* gather gather* multline multline* eqnarray \
    eqnarray* split cases array matrix pmatrix bmatrix vmatrix Vmatrix smallmatrix tikzpicture \
    pgfpicture pspicture axis";

/// Argomenti obbligatori da saltare: chiavi, percorsi, colori, lunghezze.
fn skipped_arguments(name: &str) -> usize {
    const ONE: &str = "label ref eqref pageref autoref nameref vref vpageref cpageref labelcref \
        namecref nameCref namecrefs lcnamecref fullref cref Cref crefrange Crefrange cite citep \
        citet citealp citeauthor citeyear citeyearpar parencite textcite autocite footcite \
        smartcite supercite nocite bibitem newlabel usepackage RequirePackage documentclass \
        PassOptionsToPackage PassOptionsToClass input include includeonly includegraphics \
        includepdf lstinputlisting bibliography bibliographystyle addbibresource bibinput color \
        pagecolor textcolor colorbox cellcolor rowcolor columncolor arrayrulecolor hypertarget \
        captionof url nolinkurl path href hyperlink newcounter hyphenation index glossary \
        graphicspath geometry hypersetup lstset tikzset usetikzlibrary pgfplotsset sisetup \
        captionsetup ctexset setmainfont setsansfont setmonofont num unit ang ensuremath ce \
        chemfig bm mathbb mathcal mathrm mathbf mathit mathsf mathtt mathfrak boldsymbol pmb \
        cline cmidrule hhline parbox raisebox scalebox rotatebox gls glspl Gls Glss Glspl \
        acrshort acrlong acrfull acrpl Acrshort Acrlong Acrfull";
    const TWO: &str = "inputminted colorlet fcolorbox setlength addtolength setcounter \
        addtocounter newcommand renewcommand providecommand DeclareRobustCommand \
        DeclareMathOperator newtheorem newcolumntype fontsize setkomafont addtokomafont \
        KOMAoption newglossaryentry SI qty multicolumn multirow resizebox rule";
    const THREE: &str = "definecolor rowcolors newenvironment renewenvironment newacronym";
    let has = |list: &str| list.split_whitespace().any(|entry| entry == name);
    if has(ONE) {
        1
    } else if has(TWO) {
        2
    } else if has(THREE) {
        3
    } else if name == "titleformat" {
        5
    } else {
        0
    }
}

static TOKEN: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"\A(?:\p{L}+|\d+|\s+|[\\$]|[^\s\w])").expect("espressione costante")
});
static URL: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"\A(?i:(?:(?:https?|ftp|file)://|www\.)\S+|[\w.+-]+@[\w-]+(?:\.[\w-]+)+)")
        .expect("espressione costante")
});
static PATH: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\A(?:[^\s/]+/)+[\w.-]+").expect("espressione costante"));

struct Scanner<'a> {
    text: &'a str,
}

impl Scanner<'_> {
    fn char_at(&self, index: usize) -> Option<char> {
        self.text.get(index..).and_then(|rest| rest.chars().next())
    }

    fn skip_space(&self, index: usize) -> usize {
        let rest = &self.text[index..];
        index + (rest.len() - rest.trim_start().len())
    }

    /// Estremi del contenuto di un gruppo bilanciato che inizia in `start`.
    fn group(&self, start: usize, opening: u8) -> Option<(usize, usize)> {
        let bytes = self.text.as_bytes();
        let closing = if opening == b'{' { b'}' } else { b']' };
        if bytes.get(start) != Some(&opening) {
            return None;
        }
        let (mut depth, mut index) = (1usize, start + 1);
        while index < bytes.len() {
            let byte = bytes[index];
            if byte == b'%' && !self.escaped(index) {
                // `%20` negli URL non è un commento TeX: trattarlo come tale
                // faceva consumare il resto del documento fino a fine file.
                let encoded = bytes.get(index + 1).is_some_and(u8::is_ascii_hexdigit)
                    && bytes.get(index + 2).is_some_and(u8::is_ascii_hexdigit);
                if !encoded {
                    index = self.text[index..]
                        .find('\n')
                        .map_or(bytes.len(), |at| index + at + 1);
                    continue;
                }
            }
            if byte == b'\\' {
                index += 2;
                continue;
            }
            if byte == opening {
                depth += 1;
            } else if byte == closing {
                depth -= 1;
                if depth == 0 {
                    return Some((start + 1, index));
                }
            }
            index += 1;
        }
        None
    }

    fn escaped(&self, index: usize) -> bool {
        self.text.as_bytes()[..index]
            .iter()
            .rev()
            .take_while(|byte| **byte == b'\\')
            .count()
            % 2
            == 1
    }

    fn skip_optional(&self, mut index: usize) -> usize {
        loop {
            let start = self.skip_space(index);
            if self.char_at(start) != Some('[') {
                return start;
            }
            let Some(group) = self.group(start, b'[') else {
                return start;
            };
            index = group.1 + 1;
        }
    }

    fn skip_environment(&self, index: usize, begin: bool) -> usize {
        let index = self.skip_space(index);
        if self.char_at(index) != Some('{') {
            return index;
        }
        let Some((from, to)) = self.group(index, b'{') else {
            return index + 1;
        };
        let name = self.text[from..to].trim();
        if !begin {
            return to + 1;
        }
        let after = self.skip_optional(to + 1);
        if OPAQUE_ENVIRONMENTS
            .split_whitespace()
            .any(|opaque| opaque == name)
        {
            let pattern = format!(r"\\end\s*\{{\s*{}\s*\}}", regex::escape(name));
            return regex::Regex::new(&pattern)
                .ok()
                .and_then(|end| end.find_at(self.text, after))
                .map_or(self.text.len(), |hit| hit.end());
        }
        after
    }

    fn skip_verbatim(&self, index: usize, name: &str) -> usize {
        let mut index = self.skip_space(index);
        if self.char_at(index) == Some('*') {
            index = self.skip_space(index + 1);
        }
        if name == "mintinline" {
            index = self.skip_optional(index);
            if let Some((_, to)) = self.group(index, b'{') {
                index = self.skip_space(to + 1);
            }
        } else if name == "lstinline" {
            index = self.skip_optional(index);
        }
        let Some(delimiter) = self.char_at(index) else {
            return self.text.len();
        };
        if delimiter == '{' {
            return self
                .group(index, b'{')
                .map_or(self.text.len(), |(_, to)| to + 1);
        }
        let from = index + delimiter.len_utf8();
        self.text[from..]
            .find(delimiter)
            .map_or(self.text.len(), |at| from + at + delimiter.len_utf8())
    }

    /// Salta un comando LaTeX e gli argomenti che non contengono prosa.
    fn skip_backslash(&self, index: usize) -> usize {
        let position = index + 1;
        let Some(first) = self.char_at(position) else {
            return self.text.len();
        };
        if first.is_alphabetic() || first == '@' {
            let mut end = position
                + self.text[position..]
                    .find(|c: char| !(c.is_alphabetic() || c == '@'))
                    .unwrap_or(self.text.len() - position);
            let name = &self.text[position..end];
            if matches!(name, "verb" | "Verb" | "lstinline" | "mintinline") {
                return self.skip_verbatim(end, name);
            }
            if name == "begin" || name == "end" {
                return self.skip_environment(end, name == "begin");
            }
            let starred = self.skip_space(end);
            if self.char_at(starred) == Some('*') {
                end = starred + 1;
            }
            end = self.skip_optional(end);
            let wanted = skipped_arguments(name);
            let mut skipped = 0;
            while skipped < wanted {
                let argument = self.skip_space(end);
                match self.char_at(argument) {
                    Some('[') => end = self.skip_optional(argument),
                    Some('{') => {
                        let Some((_, to)) = self.group(argument, b'{') else {
                            // Argomento non chiuso: continua dal contenuto
                            // invece di saltare tutto il resto del documento.
                            return argument + 1;
                        };
                        end = to + 1;
                        skipped += 1;
                    }
                    _ => break,
                }
            }
            if wanted > 0 {
                end = self.skip_optional(end);
            }
            return end;
        }
        let close = match first {
            '(' => Some("\\)"),
            '[' => Some("\\]"),
            _ => None,
        };
        match close {
            Some(close) => self.text[position + 1..]
                .find(close)
                .map_or(self.text.len(), |at| position + 1 + at + 2),
            None => position + first.len_utf8(),
        }
    }

    fn skip_math(&self, index: usize) -> usize {
        if self.text[index..].starts_with("$$") {
            return self.text[index + 2..]
                .find("$$")
                .map_or(self.text.len(), |at| index + 2 + at + 2);
        }
        let bytes = self.text.as_bytes();
        let mut position = index + 1;
        while position < bytes.len() {
            match bytes[position] {
                b'\\' => position += 2,
                b'$' => return position + 1,
                _ => position += 1,
            }
        }
        self.text.len()
    }

    /// `\'e` o `\'{e}`: la lettera accentata e la fine.
    fn accent(&self, index: usize) -> Option<(String, usize)> {
        if self.char_at(index) != Some('\\') {
            return None;
        }
        let command = self.char_at(index + 1)?;
        let mark = match command {
            '\'' => '\u{301}',
            '`' => '\u{300}',
            '^' => '\u{302}',
            '"' => '\u{308}',
            '~' => '\u{303}',
            '=' => '\u{304}',
            '.' => '\u{307}',
            'u' => '\u{306}',
            'v' => '\u{30c}',
            'H' => '\u{30b}',
            'c' => '\u{327}',
            'k' => '\u{328}',
            'r' => '\u{30a}',
            'b' => '\u{331}',
            'd' => '\u{323}',
            _ => return None,
        };
        let position = index + 1 + command.len_utf8();
        let compose = |letter: char| [letter, mark].into_iter().nfc().collect::<String>();
        if self.char_at(position)? == '{' {
            let (from, to) = self.group(position, b'{')?;
            let mut content = self.text[from..to].chars();
            let letter = content.next().filter(|c| c.is_alphabetic())?;
            return content.next().is_none().then(|| (compose(letter), to + 1));
        }
        let letter = self.char_at(position).filter(|c| c.is_alphabetic())?;
        Some((compose(letter), position + letter.len_utf8()))
    }

    /// Una parola, ricomponendo gli accenti in sintassi LaTeX.
    fn word(&self, start: usize) -> (String, usize) {
        let mut word = String::new();
        let mut position = start;
        while position < self.text.len() {
            if let Some(token) = TOKEN.find(&self.text[position..])
                && token.as_str().starts_with(char::is_alphabetic)
            {
                word.push_str(token.as_str());
                position += token.end();
                continue;
            }
            let Some((letter, end)) = self.accent(position) else {
                break;
            };
            word.push_str(&letter);
            position = end;
        }
        (word, position)
    }
}

/// Le parole da controllare.
pub fn words(text: &str) -> Vec<Word> {
    let scanner = Scanner { text };
    let mut found = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let Some(token) = TOKEN.find(&text[index..]) else {
            index += scanner.char_at(index).map_or(1, char::len_utf8);
            continue;
        };
        let after = index + token.end();
        let first = token.as_str().chars().next().unwrap_or(' ');
        match first {
            '\\' => index = scanner.skip_backslash(index),
            '$' => index = scanner.skip_math(index),
            '%' => {
                index = text[index..]
                    .find('\n')
                    .map_or(text.len(), |at| index + at + 1)
            }
            _ if !first.is_alphabetic() => index = after,
            _ => {
                if let Some(skip) = URL
                    .find(&text[index..])
                    .or_else(|| PATH.find(&text[index..]))
                {
                    index += skip.end();
                    continue;
                }
                let (word, end) = scanner.word(index);
                if word.is_empty() {
                    index = after.max(index + 1);
                    continue;
                }
                // Elisione: in «dell'articolo» si controlla solo «articolo».
                if let Some(quote @ ('\'' | '’')) = scanner.char_at(end)
                    && scanner
                        .char_at(end + quote.len_utf8())
                        .is_some_and(char::is_alphabetic)
                {
                    index = end + quote.len_utf8();
                    continue;
                }
                if word.chars().count() > 2 {
                    found.push(Word {
                        start: index,
                        end,
                        text: word.nfc().collect(),
                    });
                }
                index = end;
            }
        }
    }
    found
}

/// Nome del dizionario hunspell per la lingua scelta. I codici corti
/// storici (`it`, `en`, ...) si espandono alla variante di default;
/// uno stem completo da dizionario installato (`en_GB`, `pt_BR`)
/// passa com'è; il resto ricade su `it_IT`.
#[must_use]
pub fn dictionary(language: &str) -> String {
    match language {
        "en" => "en_US".to_string(),
        "de" => "de_DE".to_string(),
        "fr" => "fr_FR".to_string(),
        "es" => "es_ES".to_string(),
        "pl" => "pl_PL".to_string(),
        other
            if (other.contains('_') || other.contains('@'))
                && other
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_@-.".contains(c)) =>
        {
            other.to_string()
        }
        _ => "it_IT".to_string(),
    }
}

/// Cartelle di ricerca dei dizionari hunspell (le stesse del percorso
/// di hunspell: `$DICPATH`, poi XDG/home e le directory di sistema).
fn dictionary_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(dicpath) = std::env::var("DICPATH") {
        dirs.extend(
            dicpath
                .split(':')
                .filter(|d| !d.is_empty())
                .map(std::path::PathBuf::from),
        );
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        dirs.push(std::path::PathBuf::from(xdg).join("hunspell"));
    }
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(std::path::PathBuf::from(home).join(".local/share/hunspell"));
    }
    for dir in [
        "/usr/local/share/hunspell",
        "/usr/share/hunspell",
        "/usr/share/myspell/dicts",
        "/usr/share/myspell",
    ] {
        dirs.push(std::path::PathBuf::from(dir));
    }
    dirs
}

/// Nome nativo leggibile per uno stem (`en_GB` → «English (GB)»,
/// `it_IT` → «Italiano», `ca_ES@valencia` → «Català (@valencia)»).
fn dictionary_label(stem: &str) -> String {
    let (lang, rest) = match stem.split_once(['_', '@']) {
        Some((lang, rest)) => (lang, Some(rest)),
        None => (stem, None),
    };
    let name = match lang {
        "it" => "Italiano",
        "en" => "English",
        "de" => "Deutsch",
        "fr" => "Français",
        "es" => "Español",
        "pl" => "Polski",
        "pt" => "Português",
        "ca" => "Català",
        "ru" => "Русский",
        "zh" => "中文",
        "ja" => "日本語",
        "ko" => "한국어",
        "nl" => "Nederlands",
        "sv" => "Svenska",
        "da" => "Dansk",
        "nb" | "nn" => "Norsk",
        "fi" => "Suomi",
        "cs" => "Čeština",
        "sk" => "Slovenčina",
        "hu" => "Magyar",
        "ro" => "Română",
        "tr" => "Türkçe",
        "uk" => "Українська",
        "el" => "Ελληνικά",
        "he" => "עברית",
        "ar" => "العربية",
        "hi" => "हिन्दी",
        "id" => "Bahasa Indonesia",
        other if other.len() == 2 => return other.to_uppercase(),
        other => return other.to_string(),
    };
    let default_stem = match lang {
        "it" => "it_IT",
        "en" => "en_US",
        "de" => "de_DE",
        "fr" => "fr_FR",
        "es" => "es_ES",
        "pl" => "pl_PL",
        _ => "",
    };
    if stem == default_stem {
        return name.to_string();
    }
    match rest {
        Some(rest) if rest.contains('@') => {
            let (region, variant) = rest.split_once('@').unwrap_or((rest, ""));
            if region.is_empty() {
                format!("{name} (@{variant})")
            } else {
                format!("{name} ({region}@{variant})")
            }
        }
        Some(rest) if !rest.is_empty() => format!("{name} ({rest})"),
        _ => name.to_string(),
    }
}

/// `(stem, etichetta)` dei dizionari `*.dic` presenti in `dirs`,
/// deduplicati per stem e ordinati per etichetta.
fn dictionaries_in_dirs(dirs: &[std::path::PathBuf]) -> Vec<(String, String)> {
    let mut seen = std::collections::HashSet::new();
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".dic") else {
                continue;
            };
            if stem.is_empty()
                || !stem
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_@-.".contains(c))
                || !seen.insert(stem.to_string())
            {
                continue;
            }
            found.push((stem.to_string(), dictionary_label(stem)));
        }
    }
    found.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    found
}

/// Dizionari hunspell installati sulla macchina (scansione cachata per
/// sessione: installare un dizionario a app aperta richiede il riavvio).
/// Senza nessun dizionario, i sei codici storici come riserva.
pub fn installed_dictionaries() -> &'static [(&'static str, &'static str)] {
    static CACHE: std::sync::OnceLock<Vec<(&'static str, &'static str)>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        let found = dictionaries_in_dirs(&dictionary_dirs());
        let pairs: Vec<(String, String)> = if found.is_empty() {
            LANGUAGES
                .iter()
                .map(|(code, label)| (dictionary(code), (*label).to_string()))
                .collect()
        } else {
            found
        };
        pairs
            .into_iter()
            .map(|(code, label)| {
                (
                    Box::leak(code.into_boxed_str()) as &'static str,
                    Box::leak(label.into_boxed_str()) as &'static str,
                )
            })
            .collect()
    })
}

pub const LANGUAGES: [(&str, &str); 6] = [
    ("it", "Italiano"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("es", "Español"),
    ("pl", "Polski"),
];

/// Parole sconosciute e suggerimenti dalle risposte di `hunspell -a`.
pub fn parse_pipe(output: &str) -> HashMap<String, Vec<String>> {
    output
        .lines()
        .filter_map(|line| {
            let (kind, rest) = line.split_once(' ')?;
            match kind {
                "#" => Some((rest.split(' ').next()?.to_string(), Vec::new())),
                "&" => {
                    let (head, suggestions) = rest.split_once(": ")?;
                    Some((
                        head.split(' ').next()?.to_string(),
                        suggestions
                            .split(", ")
                            .take(10)
                            .map(str::to_string)
                            .collect(),
                    ))
                }
                _ => None,
            }
        })
        .collect()
}

/// Cache dei verdetti «parola nota» per lingua, nella sessione: come
/// gli altri editor (dizionario in-process), una parola già accettata
/// da hunspell non viene riprocessata a ogni controllo. Le parole
/// ignote non sono in cache: i suggerimenti possono servire di nuovo.
fn known_cache() -> &'static std::sync::Mutex<HashMap<(String, String), ()>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<(String, String), ()>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Le parole non ancora note al dizionario `language` (cache di sessione).
#[must_use]
pub fn filter_known_words(words: &[String], language: &str) -> Vec<String> {
    let cache = known_cache().lock().unwrap_or_else(|e| e.into_inner());
    words
        .iter()
        .filter(|word| !cache.contains_key(&(language.to_string(), (*word).clone())))
        .cloned()
        .collect()
}

/// Segna come note le parole di `words` assenti da `unknown`.
pub fn remember_known_words(
    words: &[String],
    unknown: &std::collections::HashSet<String>,
    language: &str,
) {
    let mut cache = known_cache().lock().unwrap_or_else(|e| e.into_inner());
    for word in words {
        if !unknown.contains(word) {
            cache.insert((language.to_string(), word.clone()), ());
        }
    }
}

/// Interroga hunspell una volta sola con tutte le parole.
pub fn check(words: &[String], language: &str) -> Result<HashMap<String, Vec<String>>, String> {
    use std::io::Write;
    let pending = filter_known_words(words, language);
    if pending.is_empty() {
        return Ok(HashMap::new());
    }
    let mut child = std::process::Command::new("hunspell")
        .args(["-a", "-i", "utf-8", "-d", dictionary(language).as_str()])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("hunspell: {error}"))?;
    // `^` protegge le parole che iniziano con un carattere di comando.
    let input: String = pending.iter().map(|word| format!("^{word}\n")).collect();
    let mut stdin = child
        .stdin
        .take()
        .ok_or("hunspell: stdin non disponibile")?;
    // Scrivere altrove: con molte parole la risposta riempie il tubo.
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child
        .wait_with_output()
        .map_err(|error| format!("hunspell: {error}"))?;
    let _ = writer.join();
    if !output.status.success() {
        return Err(format!(
            "hunspell ({}): {}",
            dictionary(language),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let unknown = parse_pipe(&String::from_utf8_lossy(&output.stdout));
    let unknown_words: std::collections::HashSet<String> = unknown.keys().cloned().collect();
    remember_known_words(&pending, &unknown_words, language);
    Ok(unknown)
}

/// La revisione: un errore alla volta.
#[derive(Debug, Default)]
pub struct Review {
    /// Parole errate con i loro suggerimenti.
    pub unknown: HashMap<String, Vec<String>>,
    pub errors: Vec<Word>,
    pub current: usize,
    pub replacement: String,
    ignored: HashSet<String>,
    pub busy: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Language(String),
    Checked(Result<HashMap<String, Vec<String>>, String>),
    Replacement(String),
    Ignore,
    IgnoreAll,
    Replace,
    ReplaceAll,
    Add,
    Close,
}

impl Review {
    pub fn word(&self) -> Option<&Word> {
        self.errors.get(self.current)
    }

    fn suggestions(&self) -> &[String] {
        self.word()
            .and_then(|word| self.unknown.get(&word.text))
            .map_or(&[], Vec::as_slice)
    }

    /// Rilegge il testo e riparte dall'errore che segue `from`.
    fn scan(&mut self, text: &str, from: usize) {
        self.errors = words(text)
            .into_iter()
            .filter(|word| {
                self.unknown.contains_key(&word.text)
                    && !self.ignored.contains(&word.text.to_lowercase())
                    && word.text.chars().any(char::is_lowercase)
            })
            .collect();
        self.current = self
            .errors
            .iter()
            .position(|word| word.start >= from)
            .unwrap_or(self.errors.len());
        self.propose();
    }

    fn propose(&mut self) {
        self.replacement = self.suggestions().first().cloned().unwrap_or_else(|| {
            self.word()
                .map_or_else(String::new, |word| word.text.clone())
        });
    }
}

/// Parole uniche di `text` da sottoporre al dizionario, fuori dal
/// thread UI: la scansione LaTeX di un documento grande costa più
/// dell'interrogazione stessa.
fn unique_words(text: &str, user_words: &std::collections::HashSet<String>) -> Vec<String> {
    let mut list: Vec<String> = words(text)
        .into_iter()
        .map(|word| word.text)
        .filter(|word| !user_words.contains(word))
        .collect();
    list.sort();
    list.dedup();
    list
}

fn check_task(state: &mut State) -> Task<Msg> {
    let text = state
        .active_editor()
        .map_or_else(String::new, |editor| editor.text().to_string());
    let user_words: std::collections::HashSet<String> =
        state.settings.spell_user_words().into_iter().collect();
    let language = state.settings.dictionary_language();
    if let Some(review) = &mut state.spell_review {
        review.busy = true;
    }
    Task::perform(
        async move {
            let list = unique_words(&text, &user_words);
            check(&list, &language)
        },
        |result| Msg::Spell(Edit::Checked(result)),
    )
}

/// «Revisione ortografica…».
pub fn open(state: &mut State) -> Task<Msg> {
    if state.active_editor().is_none() {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    }
    state.spell_review = Some(Review {
        ignored: state.spell_ignored.clone(),
        ..Review::default()
    });
    state.set_editor_keyboard(false);
    check_task(state)
}

/// Sostituisce le parole indicate (dall'ultima alla prima).
fn replace(state: &mut State, targets: &[Word], replacement: &str) {
    state.edit_with(|source, _| {
        let mut text = source.to_string();
        for word in targets.iter().rev() {
            text.replace_range(word.start..word.end, replacement);
        }
        let caret = targets.first()?.start + replacement.len();
        Some(textops::Edit {
            start: 0,
            end: source.len(),
            text,
            selection: (caret, caret),
        })
    });
}

/// La parola non va più sottolineata, per questa sessione.
fn forget(state: &mut State, word: &str) {
    let lower = word.to_lowercase();
    state.spell_words.retain(|w| w.to_lowercase() != lower);
    state.spell_ignored.insert(lower);
    state.spell_last_run = None;
    state.update_editor_diagnostics();
}

/// Mostra nell'editor la parola in esame.
fn reveal(state: &mut State) {
    let Some(word) = state.spell_review.as_ref().and_then(Review::word).cloned() else {
        return;
    };
    if let Some(editor) = state.active_editor_mut() {
        editor.set_selection(Selection {
            anchor: ByteOffset(word.start as u64),
            head: ByteOffset(word.end as u64),
        });
        editor.ensure_cursor_visible();
    }
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    let text = state
        .active_editor()
        .map(|editor| editor.text().to_string())
        .unwrap_or_default();
    let Some(review) = &mut state.spell_review else {
        return Task::none();
    };
    match edit {
        Edit::Language(name) => {
            if let Some((code, _)) = LANGUAGES.iter().find(|(_, label)| *label == name) {
                state.settings.set_dictionary_language(code);
                return check_task(state);
            }
        }
        Edit::Checked(result) => {
            review.busy = false;
            match result {
                Ok(unknown) => {
                    review.unknown = unknown;
                    review.error = None;
                    review.scan(&text, 0);
                }
                Err(error) => review.error = Some(error),
            }
        }
        Edit::Replacement(value) => review.replacement = value,
        Edit::Ignore => {
            review.current += 1;
            review.propose();
        }
        Edit::IgnoreAll => {
            if let Some(word) = review.word().cloned() {
                review.ignored.insert(word.text.to_lowercase());
                review.scan(&text, word.start);
                forget(state, &word.text);
            }
        }
        Edit::Add => {
            if let Some(word) = review.word().cloned() {
                review.ignored.insert(word.text.to_lowercase());
                review.scan(&text, word.start);
                state.settings.add_spell_user_word(&word.text);
                forget(state, &word.text);
            }
        }
        Edit::Replace | Edit::ReplaceAll => {
            let Some(word) = review.word().cloned() else {
                return Task::none();
            };
            let replacement = review.replacement.trim().to_string();
            if replacement.is_empty() {
                return Task::none();
            }
            let targets: Vec<Word> = if matches!(edit, Edit::ReplaceAll) {
                words(&text)
                    .into_iter()
                    .filter(|other| other.text == word.text)
                    .collect()
            } else {
                vec![word.clone()]
            };
            let next = word.start + replacement.len();
            replace(state, &targets, &replacement);
            let text = state
                .active_editor()
                .map(|editor| editor.text().to_string())
                .unwrap_or_default();
            if let Some(review) = &mut state.spell_review {
                review.scan(&text, next);
            }
        }
        Edit::Close => {
            state.spell_review = None;
            state.set_editor_keyboard(true);
            return Task::none();
        }
    }
    reveal(state);
    Task::none()
}

pub fn overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(review) = &state.spell_review else {
        return Space::new().into();
    };
    let language = state.settings.dictionary_language();
    let mut languages = row![text("Lingua del dizionario:").size(12).color(c.text)]
        .spacing(4)
        .align_y(iced::alignment::Vertical::Center);
    for (code, label) in LANGUAGES {
        languages = languages.push(dynamic_button(
            c,
            &format!("{} {label}", if code == language { "●" } else { "○" }),
            Msg::Spell(Edit::Language(label.to_string())),
        ));
    }
    let mut body = column![
        text("Revisione Ortografica").size(14).color(c.text),
        languages,
    ]
    .spacing(8);
    let source = state.active_editor().map_or("", |editor| editor.text());
    match review.word() {
        Some(word)
            if !review.busy
                && word.start <= word.end
                && word.end <= source.len()
                && source.is_char_boundary(word.start)
                && source.is_char_boundary(word.end) =>
        {
            // Contesto: una quarantina di caratteri per parte.
            let before: Vec<char> = source[..word.start].chars().rev().take(40).collect();
            let before: String = before.into_iter().rev().collect();
            let after: String = source[word.end..].chars().take(40).collect();
            let flat = |part: &str| part.replace(['\r', '\n'], " ");
            let red = Color::from_rgb8(0xcc, 0x33, 0x33);
            let context = row![
                text(flat(&before))
                    .size(12)
                    .color(c.text)
                    .font(Font::MONOSPACE),
                text(source[word.start..word.end].to_string())
                    .size(12)
                    .color(red)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..Font::MONOSPACE
                    }),
                text(flat(&after))
                    .size(12)
                    .color(c.text)
                    .font(Font::MONOSPACE),
            ];
            let mut suggestions = column![].spacing(1);
            for suggestion in review.suggestions() {
                suggestions = suggestions.push(dynamic_button(
                    c,
                    suggestion,
                    Msg::Spell(Edit::Replacement(suggestion.clone())),
                ));
            }
            let button = |label: &'static str, edit: Edit| {
                iced::widget::button(text(label).size(12).color(c.text))
                    .width(Length::Fixed(180.0))
                    .on_press(Msg::Spell(edit))
                    .padding(Padding::from([6.0, 10.0]))
                    .style(chrome_button_style(c, 4.0))
            };
            body = body
                .push(
                    text("Parola non trovata nel dizionario")
                        .size(12)
                        .color(c.text_dim),
                )
                .push(text(word.text.clone()).size(17).color(red))
                .push(text("Contesto").size(12).color(c.text_dim))
                .push(context)
                .push(
                    row![
                        column![
                            text("Sostituisci con").size(12).color(c.text_dim),
                            text_input("", &review.replacement)
                                .on_input(|value| Msg::Spell(Edit::Replacement(value)))
                                .on_submit(Msg::Spell(Edit::Replace))
                                .style(qt_line_edit_style(c))
                                .padding(Padding::from([4.0, 8.0])),
                            text("Suggerimenti").size(12).color(c.text_dim),
                            scrollable(suggestions)
                                .height(Length::Fixed(180.0))
                                .width(Length::Fill),
                        ]
                        .spacing(4)
                        .width(Length::Fill),
                        column![
                            button("Ignora", Edit::Ignore),
                            button("Ignora tutto", Edit::IgnoreAll),
                            button("Sostituisci", Edit::Replace),
                            button("Sostituisci tutto", Edit::ReplaceAll),
                            button("Aggiungi al dizionario", Edit::Add),
                        ]
                        .spacing(8),
                    ]
                    .spacing(12),
                )
                .push(
                    text(format!(
                        "Errori rimanenti: {}",
                        review.errors.len() - review.current
                    ))
                    .size(11)
                    .color(c.text_dim),
                );
        }
        _ => {
            let message = if review.busy {
                "Controllo in corso…".to_string()
            } else {
                review
                    .error
                    .clone()
                    .unwrap_or_else(|| "Controllo ortografico completato.".to_string())
            };
            body = body.push(text(message).size(13).color(c.text));
        }
    }
    body = body.push(row![
        Space::new().width(Length::Fill),
        settings_button(c, "Chiudi", Msg::Spell(Edit::Close)),
    ]);
    let panel = container(body)
        .width(Length::Fixed(670.0))
        .padding(Padding::from(16))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::Spell(Edit::Close))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le stesse parole di `iter_spell_words` dell'upstream
    /// (`tools/npq_spell_oracle.py`).
    #[test]
    fn words_match_upstream() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/ui/npq_spell_words.json"))
                .unwrap();
        for case in cases.as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let expected: Vec<Word> = case["words"]
                .as_array()
                .unwrap()
                .iter()
                .map(|word| Word {
                    start: word[0].as_u64().unwrap() as usize,
                    end: word[1].as_u64().unwrap() as usize,
                    text: word[2].as_str().unwrap().to_string(),
                })
                .collect();
            assert_eq!(words(text), expected, "{text:?}");
        }
    }

    #[test]
    fn hunspell_answers_give_words_and_suggestions() {
        let found = parse_pipe("@(#) Ispell\n*\n\n& casaa 2 1: cassa, casa\n\n# xqzt 1\n");
        assert_eq!(found["casaa"], ["cassa", "casa"]);
        assert!(found["xqzt"].is_empty());
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn real_hunspell_finds_italian_typos_when_installed() {
        let installed = std::process::Command::new("hunspell")
            .args(["-d", "it_IT", "-l"])
            .stdin(std::process::Stdio::null())
            .output()
            .is_ok_and(|output| output.status.success());
        if !installed {
            return;
        }
        let words: Vec<String> = ["casa", "perché", "casaa", "città"]
            .iter()
            .map(ToString::to_string)
            .collect();
        let unknown = check(&words, "it").expect("hunspell");
        assert!(unknown.contains_key("casaa"), "{unknown:?}");
        assert!(
            unknown["casaa"].iter().any(|s| s == "casa" || s == "cassa"),
            "{unknown:?}"
        );
        for good in ["casa", "perché", "città"] {
            assert!(!unknown.contains_key(good), "{good}: {unknown:?}");
        }
    }

    #[test]
    fn dictionary_list_comes_from_installed_dic_files() {
        assert_eq!(dictionary("it"), "it_IT");
        assert_eq!(dictionary("en_GB"), "en_GB");
        assert_eq!(dictionary("roba;rm -rf"), "it_IT");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("oxi-dicts-{stamp}"));
        let other = std::env::temp_dir().join(format!("oxi-dicts-b-{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        for name in [
            "it_IT.dic",
            "en_GB.dic",
            "en_US.dic",
            "note.txt",
            "bad name.dic",
        ] {
            std::fs::write(dir.join(name), "").unwrap();
        }
        std::fs::write(other.join("it_IT.dic"), "").unwrap();
        std::fs::write(other.join("pt_BR.dic"), "").unwrap();
        let found = dictionaries_in_dirs(&[dir.clone(), other.clone()]);
        assert_eq!(
            found,
            vec![
                ("en_US".to_string(), "English".to_string()),
                ("en_GB".to_string(), "English (GB)".to_string()),
                ("it_IT".to_string(), "Italiano".to_string()),
                ("pt_BR".to_string(), "Português (BR)".to_string()),
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&other).unwrap();
    }

    #[test]
    fn latex_url_percent_escape_does_not_skip_the_rest_of_the_document() {
        let text = "Liberamente ispirato da \\href{https://example.com/Old%20School%20Primer.pdf}{ \\textbf{Quick Primer}}\n\nmammma belllla\n";
        let found: Vec<String> = words(text).into_iter().map(|word| word.text).collect();
        for expected in ["mammma", "belllla", "Quick", "Primer"] {
            assert!(
                found.iter().any(|word| word == expected),
                "{expected} mancante: {found:?}"
            );
        }
    }

    #[test]
    fn unclosed_latex_argument_does_not_hide_following_words() {
        let text = "\\href{https://example.com/a\n\nmammma belllla\n";
        let found: Vec<String> = words(text).into_iter().map(|word| word.text).collect();
        for expected in ["mammma", "belllla"] {
            assert!(
                found.iter().any(|word| word == expected),
                "{expected} mancante: {found:?}"
            );
        }
    }

    #[test]
    fn review_skips_ignored_and_uppercase_words() {
        let mut review = Review {
            unknown: parse_pipe("# ABC 1\n# zzz 1\n# qqq 1\n"),
            ..Review::default()
        };
        review.scan("ABC zzz qqq zzz", 0);
        let texts: Vec<&str> = review.errors.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["zzz", "qqq", "zzz"]);
        review.ignored.insert("zzz".into());
        review.scan("ABC zzz qqq zzz", 0);
        assert_eq!(review.word().map(|w| w.text.as_str()), Some("qqq"));
    }
}

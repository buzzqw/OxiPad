//! Corrispondenza, contesto matematico e proposte di etichetta per
//! l'autocompletamento LaTeX (vedi `docs/completion.md`).
//!
//! Tutto è senza allocazioni per candidato tranne le proposte `\label{`,
//! calcolate una volta per richiesta.

/// Qualità della corrispondenza: `tier` più basso = migliore
/// (0 prefisso, 1 inizio di un segmento, 2 sottosequenza); `score` ordina
/// dentro lo stesso livello (più alto = migliore).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub tier: u8,
    pub score: i32,
}

fn lower(ch: char) -> char {
    if ch.is_ascii() {
        ch.to_ascii_lowercase()
    } else {
        ch.to_lowercase().next().unwrap_or(ch)
    }
}

/// `label` comincia con `query` (già in minuscolo), senza distinguere
/// maiuscole e senza allocare.
pub fn starts_with_lower(label: &str, query: &str) -> bool {
    let mut label = label.chars();
    for wanted in query.chars() {
        match label.next() {
            Some(ch) if lower(ch) == wanted => {}
            _ => return false,
        }
    }
    true
}

/// Inizio di un segmento: dopo `:` `-` `_` `.` `/` o spazio, all'inizio di
/// una serie di cifre, o su una maiuscola dopo una minuscola.
fn segment_start(previous: char, current: char) -> bool {
    matches!(previous, ':' | '-' | '_' | '.' | '/' | ' ')
        || (current.is_ascii_digit() && !previous.is_ascii_digit())
        || (current.is_alphabetic() && previous.is_ascii_digit())
        || (current.is_uppercase() && previous.is_lowercase())
}

/// Confronta `query` (in minuscolo) con `label`. Una query che comincia con
/// `\` trova solo comandi. La sottosequenza (`fuzzy`) richiede almeno due
/// caratteri oltre al `\` e lo stesso primo carattere.
#[must_use]
pub fn match_label(query: &str, label: &str, fuzzy: bool) -> Option<Match> {
    if query.is_empty() {
        return Some(Match { tier: 0, score: 0 });
    }
    if query.starts_with('\\') && !label.starts_with('\\') {
        return None;
    }
    if starts_with_lower(label, query) {
        // Più corto = più vicino alla query.
        let extra = label.chars().count().saturating_sub(query.chars().count());
        return Some(Match {
            tier: 0,
            score: -(extra.min(1000) as i32),
        });
    }
    // Il `\` iniziale è già stato confrontato: i segmenti valgono dopo.
    let (query_body, label_body) = match (query.strip_prefix('\\'), label.strip_prefix('\\')) {
        (Some(query), Some(label)) => (query, label),
        _ => (query, label),
    };
    if query_body.is_empty() {
        return None;
    }
    let mut previous = None;
    for (at, ch) in label_body.char_indices() {
        if let Some(prev) = previous
            && segment_start(prev, ch)
            && starts_with_lower(&label_body[at..], query_body)
        {
            return Some(Match {
                tier: 1,
                score: -(at.min(1000) as i32),
            });
        }
        previous = Some(ch);
    }
    if !fuzzy || query_body.chars().count() < 2 {
        return None;
    }
    // Sottosequenza ancorata all'inizio o a un inizio di segmento
    // (`cap399` → `sec:capitolo3999`); più è lontano, meno vale.
    let first = query_body.chars().next().map(lower)?;
    let mut best: Option<i32> = None;
    let mut previous: Option<char> = None;
    for (at, ch) in label_body.char_indices() {
        let anchor = previous.is_none_or(|prev| segment_start(prev, ch));
        if anchor
            && lower(ch) == first
            && let Some(score) = subsequence(query_body, &label_body[at..])
        {
            let score = score - (at.min(100) as i32) / 4;
            best = Some(best.map_or(score, |current: i32| current.max(score)));
        }
        previous = Some(ch);
    }
    best.map(|score| Match { tier: 2, score })
}

/// Sottosequenza ancorata al primo carattere, con premi per caratteri
/// consecutivi e inizi di segmento e penalità per i buchi.
fn subsequence(query: &str, label: &str) -> Option<i32> {
    let mut wanted = query.chars();
    let first = wanted.next()?;
    let mut chars = label.chars();
    let head = chars.next()?;
    if lower(head) != first {
        return None;
    }
    let mut score = 0i32;
    let mut previous = head;
    let mut consecutive = true;
    let mut next = wanted.next();
    for ch in chars {
        let Some(target) = next else { break };
        if lower(ch) == target {
            score += if consecutive { 6 } else { 0 };
            if segment_start(previous, ch) {
                score += 8;
            }
            consecutive = true;
            next = wanted.next();
        } else {
            score -= 1;
            consecutive = false;
        }
        previous = ch;
    }
    next.is_none().then_some(score)
}

const MATH_ENVIRONMENTS: &[&str] = &[
    "equation",
    "equation*",
    "align",
    "align*",
    "alignat",
    "alignat*",
    "flalign",
    "flalign*",
    "gather",
    "gather*",
    "multline",
    "multline*",
    "eqnarray",
    "eqnarray*",
    "math",
    "displaymath",
    "dmath",
    "dmath*",
];

/// Comandi che tornano in modo testo dentro una formula.
const TEXT_IN_MATH: &[&str] = &[
    "text",
    "textrm",
    "textbf",
    "textit",
    "textsf",
    "texttt",
    "mbox",
    "intertext",
    "hbox",
    "label",
    "tag",
];

/// Vero se il cursore è in una formula. Si legge all'indietro fino alla
/// riga vuota precedente (una formula non attraversa un paragrafo), al più
/// 16 KB, e si segue `$`, `$$`, `\(`…`\)`, `\[`…`\]`, gli ambienti
/// matematici e `\text{…}` che torna al testo.
#[must_use]
pub fn math_mode_at(text: &str, caret: usize) -> bool {
    let mut caret = caret.min(text.len());
    while !text.is_char_boundary(caret) {
        caret -= 1;
    }
    let mut start = caret.saturating_sub(16 * 1024);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let window = &text[start..caret];
    // Inizio del paragrafo: dopo l'ultima riga vuota (o solo spazi).
    let mut paragraph = 0usize;
    let mut line_start = window.len();
    for (at, _) in window
        .match_indices('\n')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let line = &window[at + 1..line_start];
        if line.trim().is_empty() && at + 1 < window.len() {
            paragraph = at + 1;
            break;
        }
        line_start = at;
    }
    let bytes = window.as_bytes();
    let mut i = paragraph;
    let mut inline = false;
    let mut display = false;
    let mut environments = 0usize;
    // Profondità delle graffe e, per ogni `\text{`, la profondità a cui
    // si torna in formula.
    let mut depth = 0usize;
    let mut text_groups: Vec<usize> = Vec::new();
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                // Commento fino a fine riga.
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                if text_groups.last() == Some(&depth) {
                    text_groups.pop();
                }
                depth = depth.saturating_sub(1);
            }
            b'$' => {
                if bytes.get(i + 1) == Some(&b'$') {
                    display = !display;
                    i += 2;
                    continue;
                }
                inline = !inline;
            }
            b'\\' => {
                let rest = &window[i + 1..];
                let name_len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
                if name_len == 0 {
                    match bytes.get(i + 1) {
                        Some(b'(' | b'[') => display = true,
                        Some(b')' | b']') => {
                            display = false;
                            inline = false;
                        }
                        _ => {}
                    }
                    // `\$`, `\%`, `\{`…: carattere protetto.
                    i += 2;
                    continue;
                }
                let name = &rest[..name_len];
                let after = &rest[name_len..];
                let in_math = inline || display || environments > 0;
                if (name == "begin" || name == "end")
                    && let Some(inner) = after.strip_prefix('{')
                    && let Some(close) = inner.find('}')
                {
                    let environment = &inner[..close];
                    if MATH_ENVIRONMENTS.contains(&environment) {
                        if name == "begin" {
                            environments += 1;
                        } else {
                            environments = environments.saturating_sub(1);
                        }
                    }
                } else if in_math && TEXT_IN_MATH.contains(&name) && after.starts_with('{') {
                    text_groups.push(depth + 1);
                }
                i += 1 + name_len;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    (inline || display || environments > 0) && text_groups.is_empty()
}

/// Comandi che hanno senso solo in formula (lettere greche, operatori,
/// accenti matematici, simboli). Elenco per nome senza `\`.
const MATH_COMMANDS: &[&str] = &[
    "alpha",
    "beta",
    "gamma",
    "delta",
    "epsilon",
    "varepsilon",
    "zeta",
    "eta",
    "theta",
    "vartheta",
    "iota",
    "kappa",
    "lambda",
    "mu",
    "nu",
    "xi",
    "pi",
    "varpi",
    "rho",
    "varrho",
    "sigma",
    "varsigma",
    "tau",
    "upsilon",
    "phi",
    "varphi",
    "chi",
    "psi",
    "omega",
    "Gamma",
    "Delta",
    "Theta",
    "Lambda",
    "Xi",
    "Pi",
    "Sigma",
    "Upsilon",
    "Phi",
    "Psi",
    "Omega",
    "frac",
    "dfrac",
    "tfrac",
    "sqrt",
    "sum",
    "prod",
    "coprod",
    "int",
    "iint",
    "iiint",
    "oint",
    "lim",
    "limsup",
    "liminf",
    "infty",
    "partial",
    "nabla",
    "cdot",
    "cdots",
    "ldots",
    "vdots",
    "ddots",
    "times",
    "div",
    "pm",
    "mp",
    "leq",
    "le",
    "geq",
    "ge",
    "neq",
    "ne",
    "approx",
    "equiv",
    "sim",
    "simeq",
    "cong",
    "propto",
    "in",
    "notin",
    "ni",
    "subset",
    "subseteq",
    "supset",
    "supseteq",
    "cup",
    "cap",
    "bigcup",
    "bigcap",
    "setminus",
    "forall",
    "exists",
    "nexists",
    "neg",
    "lnot",
    "land",
    "lor",
    "wedge",
    "vee",
    "rightarrow",
    "leftarrow",
    "Rightarrow",
    "Leftarrow",
    "leftrightarrow",
    "Leftrightarrow",
    "longrightarrow",
    "Longrightarrow",
    "mapsto",
    "to",
    "gets",
    "implies",
    "iff",
    "hat",
    "widehat",
    "bar",
    "vec",
    "dot",
    "ddot",
    "tilde",
    "widetilde",
    "overline",
    "underline",
    "overbrace",
    "underbrace",
    "overrightarrow",
    "mathbb",
    "mathcal",
    "mathrm",
    "mathbf",
    "mathit",
    "mathsf",
    "mathtt",
    "mathfrak",
    "mathscr",
    "boldsymbol",
    "bm",
    "binom",
    "dbinom",
    "tbinom",
    "left",
    "right",
    "big",
    "Big",
    "bigg",
    "Bigg",
    "log",
    "ln",
    "lg",
    "exp",
    "sin",
    "cos",
    "tan",
    "sec",
    "csc",
    "cot",
    "arcsin",
    "arccos",
    "arctan",
    "sinh",
    "cosh",
    "tanh",
    "det",
    "dim",
    "ker",
    "max",
    "min",
    "sup",
    "inf",
    "arg",
    "deg",
    "gcd",
    "Pr",
    "bmod",
    "pmod",
    "operatorname",
    "ell",
    "hbar",
    "Re",
    "Im",
    "aleph",
    "emptyset",
    "varnothing",
    "angle",
    "perp",
    "parallel",
    "mid",
    "circ",
    "bullet",
    "star",
    "dagger",
    "oplus",
    "otimes",
    "odot",
    "leqslant",
    "geqslant",
    "ll",
    "gg",
    "prec",
    "succ",
    "langle",
    "rangle",
    "lfloor",
    "rfloor",
    "lceil",
    "rceil",
    "lvert",
    "rvert",
    "lVert",
    "rVert",
    "cdotp",
    "colon",
    "prime",
    "backslash",
    "triangle",
    "square",
    "Box",
    "uparrow",
    "downarrow",
    "nearrow",
    "searrow",
    "hookrightarrow",
    "rightharpoonup",
    "overset",
    "underset",
    "stackrel",
    "substack",
    "displaystyle",
    "textstyle",
    "scriptstyle",
    "dd",
    "dv",
    "pdv",
    "abs",
    "norm",
    "ket",
    "bra",
    "braket",
    "expval",
    "qty",
    "grad",
    "curl",
];

/// Vero se il comando (con `\`, eventualmente con argomenti) è solo
/// matematico.
#[must_use]
pub fn is_math_command(label: &str) -> bool {
    let Some(name) = label.strip_prefix('\\') else {
        return false;
    };
    let name: &str = &name[..name
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(name.len())];
    if name.starts_with("text") || name == "mbox" {
        return false;
    }
    MATH_COMMANDS.contains(&name)
}

/// Comandi LaTeX standard più usati nei documenti reali, dal più comune
/// (ordine indicativo da corpora di articoli, libri e tesi). Servono come
/// conoscenza a priori quando il documento non dice ancora nulla.
const COMMON_COMMANDS: &[&str] = &[
    "textbf",
    "item",
    "section",
    "begin",
    "end",
    "label",
    "ref",
    "cite",
    "emph",
    "textit",
    "subsection",
    "includegraphics",
    "caption",
    "centering",
    "footnote",
    "frac",
    "usepackage",
    "hline",
    "vspace",
    "subsubsection",
    "url",
    "href",
    "textwidth",
    "eqref",
    "newcommand",
    "noindent",
    "chapter",
    "paragraph",
    "texttt",
    "linewidth",
    "mathbf",
    "mathrm",
    "left",
    "right",
    "hspace",
    "small",
    "multicolumn",
    "toprule",
    "midrule",
    "bottomrule",
    "textsc",
    "underline",
    "newpage",
    "clearpage",
    "tableofcontents",
    "maketitle",
    "title",
    "author",
    "date",
    "documentclass",
    "bibliography",
    "bibliographystyle",
    "printbibliography",
    "footnotesize",
    "large",
    "Large",
    "LARGE",
    "huge",
    "normalsize",
    "scriptsize",
    "tiny",
    "smallskip",
    "medskip",
    "bigskip",
    "vfill",
    "hfill",
    "par",
    "today",
    "pageref",
    "textcolor",
    "color",
    "sqrt",
    "sum",
    "int",
    "alpha",
    "beta",
    "mathcal",
    "mathbb",
    "text",
    "quad",
    "qquad",
    "cdot",
    "ldots",
    "dots",
    "times",
    "infty",
    "partial",
    "leq",
    "geq",
    "neq",
    "approx",
    "rightarrow",
    "includepdf",
    "input",
    "include",
    "appendix",
    "addcontentsline",
    "setlength",
    "renewcommand",
    "def",
    "makebox",
    "parbox",
    "rule",
    "mbox",
    "linebreak",
    "pagebreak",
    "newline",
    "indent",
    "textrm",
    "textsf",
    "textup",
    "textsuperscript",
    "textsubscript",
    "footnotemark",
    "footnotetext",
    "thanks",
    "abstract",
    "listoffigures",
    "listoftables",
    "printindex",
    "index",
    "glossary",
    "hyperref",
    "hyperlink",
    "hypertarget",
    "autoref",
    "cref",
    "Cref",
    "nameref",
    "citep",
    "citet",
    "parencite",
    "textcite",
    "autocite",
];

/// Precedenza a priori di un comando standard (0 se non è tra i comuni):
/// da 1200 per il più comune a calare.
#[must_use]
pub fn common_command_prior(command: &str) -> i64 {
    let Some(name) = command.strip_prefix('\\') else {
        return 0;
    };
    COMMON_COMMANDS
        .iter()
        .position(|known| *known == name)
        .map_or(0, |rank| 1_200 - (rank as i64) * 6)
}

/// Comandi che hanno senso solo nel preambolo.
const PREAMBLE_COMMANDS: &[&str] = &[
    "documentclass",
    "usepackage",
    "RequirePackage",
    "newcommand",
    "renewcommand",
    "providecommand",
    "NewDocumentCommand",
    "RenewDocumentCommand",
    "DeclareDocumentCommand",
    "newenvironment",
    "renewenvironment",
    "NewDocumentEnvironment",
    "newcounter",
    "definecolor",
    "newtcolorbox",
    "newcolumntype",
    "DeclareMathOperator",
    "makeindex",
    "addbibresource",
    "hypersetup",
    "setmainfont",
    "setsansfont",
    "setmonofont",
    "newfontfamily",
    "geometry",
    "title",
    "author",
    "date",
    "newtheorem",
    "theoremstyle",
    "titleformat",
    "titlespacing",
    "captionsetup",
    "setlist",
    "newlength",
    "pagestyle",
    "fancyhf",
    "fancyhead",
    "fancyfoot",
    "bibliographystyle",
    "graphicspath",
    "newglossaryentry",
    "makeglossaries",
];

/// Vero per i comandi da preambolo (`\\usepackage`, `\\newcommand`, …).
#[must_use]
pub fn is_preamble_command(command: &str) -> bool {
    command
        .strip_prefix('\\')
        .is_some_and(|name| PREAMBLE_COMMANDS.contains(&name))
}

/// Tipo di etichetta atteso da un riferimento: da `\eqref`, o dalla parola
/// scritta subito prima (`Figura \ref{`, `Tab.~\ref{`, `sezione \ref{`).
#[must_use]
pub fn wanted_label_kind(command: &str, line_before_command: &str) -> Option<&'static str> {
    if command.eq_ignore_ascii_case("eqref") {
        return Some("eq");
    }
    let word: String = line_before_command
        .trim_end_matches(['~', ' ', '\t', '('])
        .rsplit(|c: char| !c.is_alphanumeric() && c != '.')
        .next()
        .unwrap_or("")
        .to_lowercase();
    let word = word.trim_end_matches('.');
    match word {
        "figura" | "figure" | "figura." | "fig" | "figg" | "figs" | "abbildung" | "abb" => {
            Some("fig")
        }
        "tabella" | "table" | "tab" | "tabelle" | "tabla" => Some("tab"),
        "equazione" | "equation" | "eq" | "eqs" | "formula" | "gleichung" => Some("eq"),
        "sezione" | "section" | "sec" | "sez" | "paragrafo" | "abschnitt" | "§" => Some("sec"),
        "capitolo" | "chapter" | "cap" | "ch" | "chap" | "kapitel" => Some("chap"),
        "listato" | "listing" | "lst" => Some("lst"),
        "teorema" | "theorem" | "thm" | "lemma" | "corollario" => Some("thm"),
        _ => None,
    }
}

/// Tipo di un'etichetta esistente, dal prefisso della chiave o dal
/// contesto in cui è definita (`hint` dell'indice, es. «equazione»).
#[must_use]
pub fn label_kind(key: &str, hint: &str) -> Option<&'static str> {
    let prefix = key.split_once(':').map_or("", |(prefix, _)| prefix);
    let from_prefix = match prefix.to_lowercase().as_str() {
        "fig" | "figure" | "figura" => Some("fig"),
        "tab" | "table" | "tabella" => Some("tab"),
        "eq" | "eqn" | "equation" | "equazione" => Some("eq"),
        "sec" | "subsec" | "ssec" | "section" | "sezione" | "sez" | "par" => Some("sec"),
        "chap" | "ch" | "cap" | "chapter" | "capitolo" => Some("chap"),
        "lst" | "listing" | "code" => Some("lst"),
        "thm" | "lem" | "cor" | "prop" | "def" => Some("thm"),
        _ => None,
    };
    from_prefix.or_else(|| {
        let hint = hint.to_lowercase();
        if hint.contains("figur") {
            Some("fig")
        } else if hint.contains("tab") {
            Some("tab")
        } else if hint.contains("equa") || hint.contains("align") || hint.contains("gather") {
            Some("eq")
        } else if hint.contains("capitol") || hint.contains("chapter") {
            Some("chap")
        } else if hint.contains("sezion") || hint.contains("section") || hint.contains("paragra") {
            Some("sec")
        } else {
            None
        }
    })
}

/// Testo di un titolo come parte di chiave: minuscolo, senza accenti, parole
/// unite da `-`, al più 32 caratteri e senza comandi LaTeX.
#[must_use]
pub fn slug(title: &str) -> String {
    let mut out = String::new();
    let mut chars = title.chars().peekable();
    let mut pending_dash = false;
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            // Salta il nome del comando (`\emph`, `\LaTeX`).
            while chars.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                chars.next();
            }
            pending_dash = !out.is_empty();
            continue;
        }
        let folded = match ch {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' => "a",
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => "e",
            'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => "i",
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ò' | 'Ó' | 'Ô' | 'Ö' => "o",
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "u",
            'ç' | 'Ç' => "c",
            'ñ' | 'Ñ' => "n",
            'ß' => "ss",
            _ => "",
        };
        if !folded.is_empty() || ch.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            if folded.is_empty() {
                out.push(ch.to_ascii_lowercase());
            } else {
                out.push_str(folded);
            }
            if out.len() >= 32 {
                break;
            }
        } else {
            pending_dash = !out.is_empty();
        }
    }
    out
}

/// Argomento `{…}` del comando `\name` più vicino prima di `before`
/// (es. il titolo dell'ultima `\section`), entro `before`.
fn last_argument<'a>(before: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("\\{name}");
    let mut search = before.len();
    while let Some(at) = before[..search].rfind(&needle) {
        let rest = &before[at + needle.len()..];
        let rest = rest.strip_prefix('*').unwrap_or(rest);
        // Salta un argomento opzionale `[titolo breve]`.
        let rest = match rest.strip_prefix('[') {
            Some(inner) => inner.find(']').map_or(rest, |close| &inner[close + 1..]),
            None => rest,
        };
        if let Some(inner) = rest.strip_prefix('{') {
            let mut depth = 1usize;
            for (index, ch) in inner.char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(&inner[..index]);
                        }
                    }
                    _ => {}
                }
            }
        }
        search = at;
    }
    None
}

/// Proposte per `\label{`: tipo dall'ambiente aperto (figura, tabella,
/// formula) o dall'ultima intestazione, più il titolo o la didascalia.
/// `before` è il testo prima del cursore (bastano gli ultimi KB);
/// `environment` l'ambiente aperto più interno.
#[must_use]
pub fn label_proposals(before: &str, environment: Option<&str>) -> Vec<String> {
    let mut start = before.len().saturating_sub(8 * 1024);
    while !before.is_char_boundary(start) {
        start += 1;
    }
    let before = &before[start..];
    let environment = environment.unwrap_or("");
    let base = environment.trim_end_matches('*');
    let mut out = Vec::new();
    let mut push = |kind: &str, title: Option<&str>| {
        let slug = title.map(slug).unwrap_or_default();
        let proposal = if slug.is_empty() {
            format!("{kind}:")
        } else {
            format!("{kind}:{slug}")
        };
        if !out.contains(&proposal) {
            out.push(proposal);
        }
    };
    match base {
        "figure" | "wrapfigure" | "subfigure" | "sidewaysfigure" => {
            push("fig", last_argument(before, "caption"));
        }
        "table" | "tabular" | "longtable" | "tabularx" | "xltabular" | "sidewaystable"
        | "wraptable" => push("tab", last_argument(before, "caption")),
        "equation" | "align" | "gather" | "multline" | "flalign" | "alignat" | "eqnarray"
        | "dmath" => push("eq", None),
        "lstlisting" | "listing" | "minted" => push("lst", last_argument(before, "caption")),
        "theorem" | "lemma" | "corollary" | "proposition" | "definition" | "teorema" => {
            push("thm", None);
        }
        _ => {}
    }
    // Intestazione più vicina prima del cursore.
    let headings = [
        ("chapter", "chap"),
        ("section", "sec"),
        ("subsection", "subsec"),
        ("subsubsection", "subsubsec"),
        ("paragraph", "par"),
    ];
    let nearest = headings
        .iter()
        .filter_map(|(command, kind)| {
            let needle = format!("\\{command}");
            // `\section` non deve trovare `\subsection`.
            let mut search = before.len();
            loop {
                let at = before[..search].rfind(&needle)?;
                let boundary =
                    at == 0 || !before[..at].ends_with(|c: char| c.is_ascii_alphabetic());
                let after = before[at + needle.len()..].chars().next();
                if boundary && matches!(after, Some('{' | '*' | '[')) {
                    return Some((at, *command, *kind));
                }
                search = at;
            }
        })
        .max_by_key(|(at, _, _)| *at);
    if let Some((at, command, kind)) = nearest {
        push(kind, last_argument(&before[at..], command));
    }
    out
}

/// Argomento semplice `{valore}` (o `[…]{valore}`, `*{valore}`) subito dopo
/// la posizione `at`: breve, su una riga, senza graffe annidate né `#`.
fn simple_argument(text: &str, at: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut cursor = at;
    if bytes.get(cursor) == Some(&b'*') {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'[') {
        let close = memchr::memchr(b']', &bytes[cursor..(cursor + 200).min(bytes.len())])?;
        cursor += close + 1;
    }
    if bytes.get(cursor) != Some(&b'{') {
        return None;
    }
    let start = cursor + 1;
    let window = &bytes[start..(start + 80).min(bytes.len())];
    let len = window
        .iter()
        .position(|b| matches!(b, b'}' | b'{' | b'#' | b'\n'))?;
    if window[len] != b'}' || len == 0 {
        return None;
    }
    let value = text.get(start..start + len)?.trim();
    (!value.is_empty()).then_some(value)
}

/// Chiavi del «passo precedente» per la previsione degli argomenti:
/// `arg:<valore>` dell'ultimo `\\command{…}` nella finestra (anche con altri
/// comandi in mezzo: `\\textbf{Livello} … \\rowcolor{…}\\textbf{`), e
/// `cmd:<comando>` del comando subito prima (`\\incantesimo{…}` → `\\textbf{`).
fn step_keys<'a>(
    text: &str,
    tokens: impl Iterator<Item = (usize, usize, &'a str)>,
    offset: usize,
    command: &str,
) -> (Option<String>, Option<String>) {
    let mut same = None;
    let mut last = None;
    for (_, end, token) in tokens {
        if let Some(value) = token_argument(text, offset + end, token, command) {
            same = Some(format!("arg:{value}"));
        } else if is_boundary(token) {
            // Un altro blocco: l'argomento di prima non dice più nulla;
            // conta quale valore apre di solito questo blocco.
            same = Some(format!("start:{token}"));
        }
        last = Some(format!("cmd:{token}"));
    }
    (same, last)
}

/// Confine di blocco: `\\begin{…}`, `\\end{…}`, intestazioni, `\\par`.
fn is_boundary(token: &str) -> bool {
    token.starts_with("\\begin{")
        || token.starts_with("\\end{")
        || matches!(
            token,
            "\\par" | "\\chapter" | "\\section" | "\\subsection" | "\\subsubsection"
        )
}

/// Argomento di un token del comando `command`: dopo `\\command`, o dentro
/// il token intero `\\begin{env}` / `\\end{env}`.
fn token_argument<'a>(text: &'a str, end: usize, token: &'a str, command: &str) -> Option<&'a str> {
    let name = token.strip_prefix('\\')?;
    if name == command {
        return simple_argument(text, end);
    }
    name.strip_prefix(command)?
        .strip_prefix('{')?
        .strip_suffix('}')
        .filter(|value| !value.is_empty())
}

/// Uso di `\\command{…}` nel documento: valori dal più frequente (al più
/// `limit`) e, per ogni passo precedente (vedi [`step_key`]), quali
/// valori seguono e quante volte.
#[derive(Debug, Clone, Default)]
pub struct ArgumentModel {
    pub values: Vec<(String, u32)>,
    pub next: std::collections::HashMap<String, std::collections::HashMap<String, u32>>,
}

/// Un solo passaggio sui comandi del testo (vedi `docs/completion.md`).
#[must_use]
pub fn argument_model(text: &str, command: &str, limit: usize) -> ArgumentModel {
    const MAX_GAP: usize = 400;
    let mut counts: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    let mut model = ArgumentModel::default();
    let mut previous: Option<(usize, &str)> = None;
    let mut previous_same: Option<(usize, String)> = None;
    let record = |model: &mut ArgumentModel, key: String, value: &str| {
        *model
            .next
            .entry(key)
            .or_default()
            .entry(value.to_string())
            .or_insert(0) += 1;
    };
    for (start, end, token) in oxi_latex::index::command_tokens(text) {
        if let Some(value) = token_argument(text, end, token, command) {
            *counts.entry(value).or_insert(0) += 1;
            if let Some((same_end, same_key)) = &previous_same
                && start.saturating_sub(*same_end) <= MAX_GAP
            {
                record(&mut model, same_key.clone(), value);
            }
            if let Some((previous_end, previous_token)) = previous
                && start.saturating_sub(previous_end) <= MAX_GAP
            {
                record(&mut model, format!("cmd:{previous_token}"), value);
            }
            previous_same = Some((end, format!("arg:{value}")));
        } else if is_boundary(token) {
            previous_same = Some((end, format!("start:{token}")));
        }
        previous = Some((end, token));
    }
    model.values = counts
        .into_iter()
        .map(|(value, count)| (value.to_string(), count))
        .collect();
    model
        .values
        .sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    model.values.truncate(limit);
    model
}

/// Passi precedenti (vedi [`step_keys`]) per un `\\command{` che comincia a
/// `command_start`.
#[must_use]
pub fn steps_before(
    text: &str,
    command_start: usize,
    command: &str,
) -> (Option<String>, Option<String>) {
    let mut from = command_start.saturating_sub(400);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let window = &text[from..command_start];
    step_keys(
        text,
        oxi_latex::index::command_tokens(window),
        from,
        command,
    )
}

/// Comando completo più vicino prima di `at` (entro 400 byte), per la
/// previsione del comando successivo.
#[must_use]
pub fn command_before(text: &str, at: usize) -> Option<String> {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let mut from = at.saturating_sub(400);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    oxi_latex::index::command_tokens(&text[from..at])
        .last()
        .map(|(_, _, token)| token.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_order_prefix_segment_and_fuzzy() {
        let prefix = match_label("\\sec", "\\section", true).unwrap();
        assert_eq!(prefix.tier, 0);
        // Segmento dopo `:` e dopo le cifre.
        assert_eq!(
            match_label("cap399", "sec:capitolo3999", true)
                .unwrap()
                .tier,
            2
        );
        assert_eq!(match_label("cap399", "sec:capitolo3999", false), None);
        assert_eq!(
            match_label("capitolo3", "sec:capitolo3999", true)
                .unwrap()
                .tier,
            1
        );
        assert_eq!(
            match_label("3999", "sec:capitolo3999", true).unwrap().tier,
            1
        );
        // Sottosequenza ancorata al primo carattere, solo con fuzzy.
        let fuzzy = match_label("\\tbf", "\\textbf", true).unwrap();
        assert_eq!(fuzzy.tier, 2);
        assert_eq!(match_label("\\tbf", "\\textbf", false), None);
        assert_eq!(
            match_label("\\bf", "\\textbf", true),
            None,
            "primo carattere diverso"
        );
        assert!(match_label("\\incgr", "\\includegraphics", true).is_some());
        // Una query con `\` trova solo comandi.
        assert_eq!(match_label("\\te", "testo", true), None);
        // Più compatto = punteggio migliore.
        let tight = match_label("\\sbs", "\\subsection", true).unwrap();
        let loose = match_label("\\sbs", "\\subsubsection", true).unwrap();
        assert!(tight.score >= loose.score, "{tight:?} {loose:?}");
    }

    #[test]
    fn math_mode_follows_delimiters_environments_and_text() {
        let check = |text: &str| math_mode_at(text, text.len());
        assert!(check("Sia $x + \\al"));
        assert!(!check("Sia $x$ e \\al"));
        assert!(check("\\[ a = \\fr"));
        assert!(!check("\\[ a \\] dopo"));
        assert!(check("\\begin{align}\n a &= \\su"));
        assert!(!check("\\begin{align}\n a \\end{align}\n te"));
        assert!(!check("$x = \\text{per ogni "));
        assert!(check("$x = \\text{per} \\al"));
        assert!(!check("costo \\$5 e \\te"));
        assert!(!check("% $ commento\nfuori"));
        // Un paragrafo nuovo chiude tutto (formula non chiusa sopra).
        assert!(!check("$ rotto\n\nnuovo \\te"));
    }

    #[test]
    fn math_commands_and_label_kinds() {
        assert!(is_math_command("\\alpha"));
        assert!(is_math_command("\\frac{}{}"));
        assert!(!is_math_command("\\textbf{}"));
        assert!(is_math_command("\\mathbb{}"));
        assert!(!is_math_command("\\section{}"));
        assert_eq!(wanted_label_kind("eqref", ""), Some("eq"));
        assert_eq!(wanted_label_kind("ref", "vedi la Figura~"), Some("fig"));
        assert_eq!(wanted_label_kind("ref", "come in Tab. "), Some("tab"));
        assert_eq!(wanted_label_kind("cref", "nella sezione "), Some("sec"));
        assert_eq!(wanted_label_kind("ref", "vedi "), None);
        assert_eq!(label_kind("fig:mappa", ""), Some("fig"));
        assert_eq!(label_kind("mappa", "figura"), Some("fig"));
        assert_eq!(label_kind("x", "equazione"), Some("eq"));
    }

    #[test]
    fn argument_model_counts_values_and_successions() {
        let block =
            "\\incantesimo{X}\n\\textbf{Livello} 1 \\textbf{Durata} 2 \\textbf{Gittata} 3\n\n";
        let text =
            format!("{block}{block}\\textbf{{a {{b}}}} \\textbfx{{no}} \\textbf*{{Livello}}");
        let model = argument_model(&text, "textbf", 10);
        assert_eq!(
            model.values,
            [
                ("Livello".to_string(), 3),
                ("Durata".to_string(), 2),
                ("Gittata".to_string(), 2)
            ]
        );
        let after = |key: &str| model.next.get(key).cloned().unwrap_or_default();
        assert_eq!(after("cmd:\\incantesimo").get("Livello"), Some(&2));
        assert_eq!(after("arg:Livello").get("Durata"), Some(&2));
        assert_eq!(after("arg:Durata").get("Gittata"), Some(&2));
        // Al cursore: dopo `\\textbf{Livello} 1 ` viene `\\textbf{`.
        let typing = "\\textbf{Livello} 1 \\textbf{";
        assert_eq!(
            steps_before(typing, typing.len() - 8, "textbf")
                .0
                .as_deref(),
            Some("arg:Livello")
        );
        let typing = "\\textbf{Livello} 1 \\\\\n\\rowcolor{gray}\\textbf{";
        assert_eq!(
            steps_before(typing, typing.len() - 8, "textbf"),
            (
                Some("arg:Livello".to_string()),
                Some("cmd:\\rowcolor".to_string())
            )
        );
        assert_eq!(
            command_before("\\begin{description}\n", 20).as_deref(),
            Some("\\begin{description}")
        );
        let environments =
            argument_model("\\begin{center}\\end{center}\\begin{itemize}", "begin", 10);
        assert_eq!(environments.values.len(), 2);
        assert_eq!(
            environments
                .next
                .get("cmd:\\end{center}")
                .and_then(|m| m.get("itemize")),
            Some(&1)
        );
    }

    #[test]
    fn label_proposals_from_heading_caption_and_environment() {
        assert_eq!(
            slug("La storia fino ad adesso..."),
            "la-storia-fino-ad-adesso"
        );
        assert_eq!(slug("Città \\emph{perché} è"), "citta-perche-e");
        let text = "\\section{Prima}\n\\subsection{Regole di Combattimento}\nTesto ";
        assert_eq!(
            label_proposals(text, None),
            ["subsec:regole-di-combattimento"]
        );
        let text = "\\section{Mappe}\n\\begin{figure}\n\\caption{Mappa del regno}\n";
        assert_eq!(
            label_proposals(text, Some("figure")),
            ["fig:mappa-del-regno", "sec:mappe"]
        );
        let text = "\\begin{equation}\n E = mc^2\n";
        assert_eq!(label_proposals(text, Some("equation")), ["eq:"]);
    }
}

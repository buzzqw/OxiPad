//! Evidenziazione sintattica delle sole righe visibili.
//!
//! Il widget disegna un numero limitato di righe a ogni frame; questo modulo
//! calcola gli stili solo per quella finestra, riusando i kernel già portati:
//!
//! - LaTeX: [`oxi_latex_lexer::style`] con lo stato (`mode`, ambienti) ripreso
//!   dall'ultimo checkpoint noto, così un `\begin{equation}` aperto molto più
//!   in alto resta math anche nella finestra visibile.
//! - Codice: [`oxi_syntax::style::style_bytes`] su una finestra che parte
//!   dall'ultima riga vuota utile (stato `root` nei lexer Pygments), al
//!   massimo 400 righe / 64 KiB a monte.
//!
//! Gli [`HighlightSpan`] sono offset in **byte relativi alla riga**, così il
//! widget può raggruppare i caratteri e disegnarli con il colore del tema.

use std::collections::BTreeMap;
use std::path::Path;

use oxi_latex_lexer::{self as latex, Mode};
use oxi_syntax::Style as CodeStyle;
use oxi_syntax::engine::Lexer;
use oxi_syntax::languages::{self, Language as CodeLanguage};
use oxi_syntax::style::style_bytes;
use typst_syntax::{LinkedNode, SyntaxKind};

/// Numero massimo di righe di contesto prima della finestra visibile.
const CODE_CONTEXT_LINES: usize = 400;
/// Numero massimo di byte di contesto prima della finestra visibile.
const CODE_CONTEXT_BYTES: usize = 64 * 1024;
/// Oltre questo numero di checkpoint LaTeX si potano quelli troppo vecchi.
const MAX_LATEX_CHECKPOINTS: usize = 8192;
/// Distanza fra gli stati LaTeX di lungo raggio (mai potati).
const LATEX_FAR_BYTES: usize = 256 * 1024;

/// Classe di evidenziazione, unione dei 17 stili Pygments e degli 11 stili
/// del lexer LaTeX. Ogni classe ha una chiave tema della 2.3.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum HighlightClass {
    #[default]
    Default = 0,
    // LaTeX (`editor/lexer_latex_custom.py::STYLE_TOKEN`).
    Command,
    Environment,
    MathCommand,
    Comment,
    Math,
    Operator,
    Option,
    RefArg,
    Special,
    Verbatim,
    // Codice (`oxi_syntax::Style`).
    Keyword,
    KeywordType,
    Builtin,
    CommentBlock,
    String,
    Number,
    Function,
    Class,
    Decorator,
    Namespace,
    Preprocessor,
    Escape,
    Error,
    CommentLine,
    // Markdown.
    Heading,
    Bold,
    Italic,
    Code,
    Link,
    List,
    Quote,
    // Parentesi/parentesi graffe colorate per profondità di annidamento.
    Bracket1,
    Bracket2,
    Bracket3,
    Bracket4,
    Bracket5,
}

impl HighlightClass {
    pub const COUNT: usize = 37;

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Chiave nel dizionario `tokens` del tema (2.3.0).
    pub const fn theme_key(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Command => "command",
            Self::Environment => "environment",
            Self::MathCommand => "math_command",
            Self::Comment => "comment",
            Self::Math => "math",
            Self::Operator => "operator",
            Self::Option => "string2",
            Self::RefArg => "identifier",
            Self::Special => "special_char",
            Self::Verbatim => "string",
            Self::Keyword => "keyword",
            Self::KeywordType => "keyword2",
            Self::Builtin => "identifier",
            Self::CommentBlock => "comment_block",
            Self::String => "string",
            Self::Number => "number",
            Self::Function => "function",
            Self::Class => "class_name",
            Self::Decorator => "decorator",
            Self::Namespace => "keyword",
            Self::Preprocessor => "preprocessor",
            Self::Escape => "string_raw",
            Self::Error => "unclosed_string",
            Self::CommentLine => "comment",
            // Markdown come `config/themes.py` dell'upstream per
            // QsciLexerMarkdown: ** keyword, * string, ` string2,
            // > string2, link string, elenchi operator.
            Self::Heading => "keyword",
            Self::Bold => "keyword",
            Self::Italic => "string",
            Self::Code => "string2",
            Self::Link => "string",
            Self::List => "operator",
            Self::Quote => "string2",
            Self::Bracket1 => "bracket1",
            Self::Bracket2 => "bracket2",
            Self::Bracket3 => "bracket3",
            Self::Bracket4 => "bracket4",
            Self::Bracket5 => "bracket5",
        }
    }

    fn bracket_depth_class(depth: usize) -> Self {
        match depth % 5 {
            0 => Self::Bracket1,
            1 => Self::Bracket2,
            2 => Self::Bracket3,
            3 => Self::Bracket4,
            _ => Self::Bracket5,
        }
    }

    /// Conversione dagli stili numerici del lexer LaTeX.
    pub const fn from_latex(style: u8) -> Self {
        match style {
            latex::S_COMMAND => Self::Command,
            latex::S_STRUCTURE => Self::Environment,
            latex::S_REFERENCE => Self::MathCommand,
            latex::S_COMMENT => Self::Comment,
            latex::S_MATH => Self::Math,
            latex::S_BRACE => Self::Operator,
            latex::S_OPTION => Self::Option,
            latex::S_REF_ARG => Self::RefArg,
            latex::S_SPECIAL => Self::Special,
            latex::S_VERBATIM => Self::Verbatim,
            _ => Self::Default,
        }
    }

    /// Conversione dagli stili di `oxi_syntax`.
    pub const fn from_code(style: CodeStyle) -> Self {
        match style {
            CodeStyle::Default => Self::Default,
            CodeStyle::Keyword => Self::Keyword,
            CodeStyle::KeywordType => Self::KeywordType,
            CodeStyle::Builtin => Self::Builtin,
            CodeStyle::Comment => Self::Comment,
            CodeStyle::DocString => Self::CommentBlock,
            CodeStyle::String => Self::String,
            CodeStyle::Number => Self::Number,
            CodeStyle::Operator => Self::Operator,
            CodeStyle::Function => Self::Function,
            CodeStyle::Class => Self::Class,
            CodeStyle::Decorator => Self::Decorator,
            CodeStyle::Namespace => Self::Namespace,
            CodeStyle::Preprocessor => Self::Preprocessor,
            CodeStyle::Escape => Self::Escape,
            CodeStyle::Error => Self::Error,
            CodeStyle::CommentLine => Self::CommentLine,
        }
    }
}

/// Linguaggio di evidenziazione di un documento.
#[derive(Debug, Clone, Copy)]
pub enum HighlightMode {
    Plain,
    Latex,
    Markdown,
    Typst,
    Code(&'static CodeLanguage),
}

impl PartialEq for HighlightMode {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Plain, Self::Plain)
            | (Self::Latex, Self::Latex)
            | (Self::Markdown, Self::Markdown)
            | (Self::Typst, Self::Typst) => true,
            (Self::Code(a), Self::Code(b)) => a.alias == b.alias,
            _ => false,
        }
    }
}

impl Eq for HighlightMode {}

impl HighlightMode {
    /// Sceglie il lexer dal nome o dall'estensione, come `editor/lexers.py`.
    pub fn for_path(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        // Pygments matches some file names, not only extensions.
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            let by_name = match name {
                "Makefile" | "makefile" | "GNUmakefile" => Some("make"),
                "CMakeLists.txt" => Some("cmake"),
                "Pipfile.lock" => Some("json"),
                ".editorconfig" => Some("ini"),
                ".bashrc" | "bashrc" | "zshrc" | ".zshrc" | ".kshrc" | "kshrc" | "PKGBUILD" => {
                    Some("bash")
                }
                "SConstruct" | "SConscript" | "BUCK" | "BUILD" | "BUILD.bazel" | "WORKSPACE" => {
                    Some("python")
                }
                _ if name.starts_with("Makefile.") => Some("make"),
                _ if name.starts_with(".bash_") || name.starts_with("bash_") => Some("bash"),
                _ => None,
            };
            if let Some(alias) = by_name
                && let Some(language) = languages::by_alias(alias)
            {
                return Self::Code(language);
            }
        }
        let Some(extension) = path.extension().and_then(|e| e.to_str()) else {
            return Self::Plain;
        };
        let extension = format!(".{}", extension.to_ascii_lowercase());
        match extension.as_str() {
            ".tex" | ".latex" | ".sty" | ".cls" => Self::Latex,
            ".md" | ".markdown" | ".mdown" | ".mkd" => Self::Markdown,
            ".typ" => Self::Typst,
            _ => languages::by_extension(&extension).map_or(Self::Plain, Self::Code),
        }
    }
}

/// Un tratto omogeneo di una riga.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HighlightSpan {
    /// Offset assoluto del primo byte (rispetto all'inizio della riga).
    pub start: usize,
    /// Offset assoluto di fine, escluso.
    pub end: usize,
    pub class: HighlightClass,
}

/// Una porzione visibile già espansa (tab in spazi), pronta da disegnare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledRun {
    /// Colonna di visualizzazione assoluta in cui inizia il tratto.
    pub column: u64,
    pub text: String,
    pub class: HighlightClass,
}

#[derive(Debug, Clone)]
struct LatexState {
    mode: Mode,
    envs: Vec<String>,
}

impl LatexState {
    fn initial() -> Self {
        Self {
            mode: Mode::Default,
            envs: Vec::new(),
        }
    }
}

struct Window {
    start: usize,
    end: usize,
    /// Un byte di stile per byte del testo (id del kernel).
    styles: Vec<u8>,
    /// Stack parentesi a `start` (solo finestra LaTeX): base per la
    /// colorazione per profondità senza riscansionare il prefisso.
    bracket_stack: Vec<u8>,
}

struct CodeState {
    lexer: std::sync::Arc<Lexer>,
    window: Option<Window>,
    /// Righe vuote dentro la finestra, `(inizio, fine contenuto)` in
    /// ordine: punti in cui il lexer riparte da `root` (la stessa
    /// assunzione di `code_window_start`). Una modifica tronca la
    /// finestra all'ultimo punto prima dell'edit; scorrendo la si
    /// prolunga da lì invece di ritokenizzare tutto il contesto.
    resumes: Vec<(usize, usize)>,
}

/// Stato di evidenziazione di un documento. Economico da svuotare: gli
/// oggetti costosi (il lexer compilato) restano tra una modifica e l'altra.
pub struct Highlighter {
    mode: HighlightMode,
    latex_states: BTreeMap<usize, LatexState>,
    latex_window: Option<Window>,
    /// Stati LaTeX ogni ~256 KB: sopravvivono alla potatura di
    /// `latex_states`, che tiene solo i dintorni della vista.
    latex_far_states: BTreeMap<usize, LatexState>,
    markdown_fences: BTreeMap<usize, bool>,
    code: Option<CodeState>,
    /// Sorgente Typst con l'albero sintattico: `Source::replace` ri-analizza
    /// solo la parte modificata invece dell'intero documento.
    typst: Option<typst_syntax::Source>,
    /// Il testo è cambiato dopo l'ultimo `Source::replace`.
    typst_dirty: bool,
    /// Punti di ripresa della scansione delle parentesi colorate (LaTeX).
    bracket_checkpoints: BTreeMap<usize, BracketScan>,
    /// Primo byte modificato dall'ultimo calcolo Markdown: gli stati dei
    /// blocchi di codice dalla sua riga in giù vanno ricalcolati.
    markdown_dirty_from: Option<usize>,
}

impl Highlighter {
    pub fn new(mode: HighlightMode) -> Self {
        let mut highlighter = Self {
            mode,
            latex_states: BTreeMap::new(),
            latex_window: None,
            latex_far_states: BTreeMap::new(),
            markdown_fences: BTreeMap::new(),
            code: None,
            typst: None,
            typst_dirty: false,
            bracket_checkpoints: BTreeMap::new(),
            markdown_dirty_from: None,
        };
        highlighter.configure();
        highlighter
    }

    pub fn mode(&self) -> HighlightMode {
        self.mode
    }

    /// Cambia linguaggio; se il lexer non compila resta `Plain`.
    pub fn set_mode(&mut self, mode: HighlightMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.latex_states.clear();
        self.latex_window = None;
        self.latex_far_states.clear();
        self.markdown_fences.clear();
        self.code = None;
        self.typst = None;
        self.typst_dirty = false;
        self.bracket_checkpoints.clear();
        self.configure();
    }

    fn configure(&mut self) {
        match self.mode {
            HighlightMode::Plain => {}
            HighlightMode::Latex => {
                self.latex_states.insert(0, LatexState::initial());
            }
            HighlightMode::Markdown => {
                self.markdown_fences.insert(0, false);
            }
            HighlightMode::Typst => {}
            HighlightMode::Code(language) => {
                // Linguaggi dell'utente: tabella generata dal loro TOML.
                // Gli incorporati sono condivisi fra i documenti aperti.
                let lexer = match oxi_syntax::user::tables_json(language.alias) {
                    Some(user) => {
                        Lexer::from_tables(&user, language.alias).map(std::sync::Arc::new)
                    }
                    None => Lexer::shared(language.alias),
                };
                match lexer {
                    Ok(lexer) => {
                        self.code = Some(CodeState {
                            lexer,
                            window: None,
                            resumes: Vec::new(),
                        })
                    }
                    Err(_) => self.mode = HighlightMode::Plain,
                }
            }
        }
    }

    /// Il testo è cambiato: gli stati a valle non sono più validi.
    pub fn invalidate(&mut self) {
        // Typst conserva l'albero e ri-analizza solo la modifica; gli altri
        // modi ripartono da zero.
        if self.mode == HighlightMode::Typst {
            self.typst_dirty = true;
        } else {
            self.typst = None;
        }
        self.bracket_checkpoints.clear();
        self.latex_far_states.clear();
        self.latex_window = None;
        self.latex_states.clear();
        if self.mode == HighlightMode::Latex {
            self.latex_states.insert(0, LatexState::initial());
        }
        if self.mode == HighlightMode::Markdown {
            self.markdown_fences.clear();
            self.markdown_fences.insert(0, false);
            self.markdown_dirty_from = None;
        }
        if let Some(code) = &mut self.code {
            code.window = None;
            code.resumes.clear();
        }
    }

    /// Il testo è cambiato a partire da `offset`: per il LaTeX conserva gli
    /// stati e la finestra di stile precedenti all'edit. Digitare in fondo a
    /// un documento grande non deve rileggere tutto il prefisso.
    pub fn invalidate_from(&mut self, offset: usize) {
        if self.mode == HighlightMode::Markdown {
            // Le righe prima dell'edit conservano numero e stato.
            self.markdown_dirty_from = Some(
                self.markdown_dirty_from
                    .map_or(offset, |dirty| dirty.min(offset)),
            );
            return;
        }
        if self.mode == HighlightMode::Typst {
            self.typst_dirty = true;
            return;
        }
        if matches!(self.mode, HighlightMode::Code(_)) {
            if let Some(code) = &mut self.code {
                code.invalidate_from(offset);
            }
            return;
        }
        if self.mode != HighlightMode::Latex {
            self.invalidate();
            return;
        }
        let mut drop_window = false;
        if let Some(window) = &mut self.latex_window {
            if offset <= window.start {
                drop_window = true;
            } else if offset < window.end {
                let keep = offset - window.start;
                window.styles.truncate(keep);
                window.end = offset;
            }
        }
        if drop_window {
            self.latex_window = None;
        }
        drop(self.latex_states.split_off(&(offset + 1)));
        drop(self.latex_far_states.split_off(&(offset + 1)));
        drop(self.bracket_checkpoints.split_off(&(offset + 1)));
        if self.latex_states.is_empty() {
            self.latex_states.insert(0, LatexState::initial());
        }
    }

    /// Stili delle righe `first..=last`, uno per riga e relativi alla riga.
    pub fn lines(
        &mut self,
        text: &str,
        line_starts: &[usize],
        first: usize,
        last: usize,
    ) -> Vec<Vec<HighlightSpan>> {
        let last = last.min(line_starts.len().saturating_sub(1));
        if first > last {
            return Vec::new();
        }
        let count = last - first + 1;
        match self.mode {
            HighlightMode::Plain => vec![Vec::new(); count],
            HighlightMode::Latex => self.latex_lines(text, line_starts, first, last),
            HighlightMode::Markdown => self.markdown_lines(text, line_starts, first, last),
            HighlightMode::Typst => {
                // `Source::replace` ri-analizza solo la modifica; le classi
                // si calcolano solo per la finestra visibile.
                if self.typst.is_none() {
                    self.typst = Some(typst_syntax::Source::detached(text));
                    self.typst_dirty = false;
                } else if self.typst_dirty {
                    if let Some(source) = self.typst.as_mut() {
                        source.replace(text);
                    }
                    self.typst_dirty = false;
                }
                typst_visible_lines(&self.typst, text, line_starts, first, last)
            }
            HighlightMode::Code(_) => self.code_lines(text, line_starts, first, last),
        }
    }

    fn latex_lines(
        &mut self,
        text: &str,
        line_starts: &[usize],
        first: usize,
        last: usize,
    ) -> Vec<Vec<HighlightSpan>> {
        let start = line_starts[first];
        let end = line_starts.get(last + 1).copied().unwrap_or(text.len());
        if start >= end {
            return vec![Vec::new(); last - first + 1];
        }

        let near = self.latex_states.range(..=start).next_back();
        let far = self.latex_far_states.range(..=start).next_back();
        let (mut checkpoint, mut state) = match (near, far) {
            (Some(near), Some(far)) if far.0 > near.0 => (*far.0, far.1.clone()),
            (Some(near), _) => (*near.0, near.1.clone()),
            (None, Some(far)) => (*far.0, far.1.clone()),
            (None, None) => (0, LatexState::initial()),
        };
        // Lunghi salti (Ctrl+End, vai alla riga): uno stato ogni 256 KB a
        // inizio riga, così il salto successivo non riparte da capo.
        while start - checkpoint > LATEX_FAR_BYTES {
            let Some(newline) = text.as_bytes()[checkpoint + LATEX_FAR_BYTES..start]
                .iter()
                .position(|&b| b == b'\n')
            else {
                break;
            };
            let next = checkpoint + LATEX_FAR_BYTES + newline + 1;
            let (mode, envs) =
                latex::scan_state(text.as_bytes(), checkpoint, next, state.mode, &state.envs);
            state = LatexState { mode, envs };
            checkpoint = next;
            self.latex_far_states.insert(checkpoint, state.clone());
        }
        let (mode, envs) = if checkpoint < start {
            latex::scan_state(text.as_bytes(), checkpoint, start, state.mode, &state.envs)
        } else {
            (state.mode, state.envs)
        };
        self.latex_states.insert(
            start,
            LatexState {
                mode,
                envs: envs.clone(),
            },
        );

        let reusable = self
            .latex_window
            .as_ref()
            .is_some_and(|window| window.start <= start && window.end >= end);
        if !reusable {
            let output = latex::style(text.as_bytes(), start, end, mode, &envs);
            for checkpoint in &output.checkpoints {
                self.latex_states.insert(
                    checkpoint.position,
                    LatexState {
                        mode: checkpoint.mode,
                        envs: checkpoint.envs.clone(),
                    },
                );
            }
            if self.latex_states.len() > MAX_LATEX_CHECKPOINTS {
                let floor = start.saturating_sub(CODE_CONTEXT_BYTES);
                self.latex_states.retain(|position, _| *position >= floor);
                self.latex_states.insert(
                    start,
                    LatexState {
                        mode,
                        envs: envs.clone(),
                    },
                );
            }
            self.latex_window = Some(Window {
                start: output.safe,
                end: output.safe + output.styles.len(),
                bracket_stack: bracket_stack_cached(
                    &mut self.bracket_checkpoints,
                    text,
                    output.safe,
                ),
                styles: output.styles,
            });
        }

        let window = self
            .latex_window
            .as_ref()
            .expect("finestra appena calcolata");
        let mut result = spans_for_lines(
            text,
            line_starts,
            first,
            last,
            window,
            HighlightClass::from_latex,
        );
        recolor_brackets(text, line_starts, first, &mut result, window);
        result
    }

    fn markdown_lines(
        &mut self,
        text: &str,
        line_starts: &[usize],
        first: usize,
        last: usize,
    ) -> Vec<Vec<HighlightSpan>> {
        if let Some(offset) = self.markdown_dirty_from.take() {
            let line = line_starts
                .partition_point(|&start| start <= offset)
                .saturating_sub(1);
            // `split_off` taglia solo la coda: `retain` visitava ogni riga.
            drop(self.markdown_fences.split_off(&(line + 1)));
            self.markdown_fences.entry(0).or_insert(false);
        }
        let (checkpoint, mut fenced) = self
            .markdown_fences
            .range(..=first)
            .next_back()
            .map(|(line, fenced)| (*line, *fenced))
            .unwrap_or((0, false));
        for line in checkpoint..first {
            fenced = markdown_fence_after(text, line_starts, line, fenced);
            // Un punto di ripresa ogni 64 righe basta: inserirne uno per
            // riga costava più della scansione stessa.
            if (line + 1) % 64 == 0 {
                self.markdown_fences.insert(line + 1, fenced);
            }
        }
        let mut lines = Vec::with_capacity(last - first + 1);
        for line in first..=last {
            let (spans, next) = markdown_line_text(text, line_starts, line, fenced);
            fenced = next;
            // Un punto di ripresa ogni 64 righe: prima si inseriva una voce
            // per ogni riga visibile a ogni frame, crescendo senza limite.
            if (line + 1) % 64 == 0 {
                self.markdown_fences.insert(line + 1, fenced);
            }
            lines.push(spans);
        }
        lines
    }

    fn code_lines(
        &mut self,
        text: &str,
        line_starts: &[usize],
        first: usize,
        last: usize,
    ) -> Vec<Vec<HighlightSpan>> {
        let start = code_window_start(text, line_starts, first);
        let end = line_starts.get(last + 1).copied().unwrap_or(text.len());
        if start >= end {
            return vec![Vec::new(); last - first + 1];
        }

        let Some(code) = &mut self.code else {
            return vec![Vec::new(); last - first + 1];
        };
        code.ensure(text, line_starts, start, end, last + 1 - first);
        let window = code.window.as_ref().expect("finestra appena calcolata");
        let mut lines = spans_for_lines(text, line_starts, first, last, window, |id| {
            CodeStyle::from_id(id).map_or(HighlightClass::Default, HighlightClass::from_code)
        });
        recolor_brackets_code(text, line_starts, first, &mut lines, window);
        lines
    }
}

/// Oltre questa dimensione la finestra non si prolunga più: si ricalcola
/// dal contesto della vista (memoria limitata scorrendo file enormi).
const CODE_WINDOW_MAX: usize = 4 * CODE_CONTEXT_BYTES;

impl CodeState {
    /// Garantisce stili validi per `start..end`. Prima: ogni modifica
    /// buttava la finestra e anche uno scroll di una riga (finestra
    /// diversa) ritokenizzava fino a 400 righe / 64 KiB di contesto.
    fn ensure(
        &mut self,
        text: &str,
        line_starts: &[usize],
        start: usize,
        end: usize,
        viewport_lines: usize,
    ) {
        if self
            .window
            .as_ref()
            .is_some_and(|window| window.start <= start && window.end >= end)
        {
            return;
        }
        // Una schermata in più a valle: lo scroll successivo è già pronto.
        let last_line = line_starts.partition_point(|&line| line < end);
        let ahead = line_starts
            .get(last_line + viewport_lines)
            .copied()
            .unwrap_or(text.len());
        let target = if ahead.saturating_sub(end) > CODE_CONTEXT_BYTES {
            end
        } else {
            ahead
        };
        // Prolungamento: la finestra parte prima della vista e ha un punto
        // di ripresa nel tratto richiesto (costa meno del ricalcolo).
        let resume = self.window.as_ref().and_then(|window| {
            if window.start > start || window.end >= target || window.styles.len() > CODE_WINDOW_MAX
            {
                return None;
            }
            let (point, _) = *self.resumes.last()?;
            (point >= start && point <= window.end).then_some(point)
        });
        let from = match (resume, self.window.as_mut()) {
            (Some(point), Some(window)) => {
                window.styles.truncate(point - window.start);
                point
            }
            _ => {
                self.window = Some(Window {
                    start,
                    end: start,
                    styles: Vec::new(),
                    bracket_stack: Vec::new(),
                });
                self.resumes.clear();
                start
            }
        };
        let source = &text[from..target];
        let styles = style_bytes(source, source.len(), &self.lexer);
        let window = self.window.as_mut().expect("finestra presente");
        window.styles.extend_from_slice(&styles);
        window.end = target;
        // Punti di ripresa nel tratto appena calcolato (`from` incluso solo
        // se è già l'ultimo noto: resta in elenco una volta sola).
        self.resumes.retain(|&(point, _)| point < from);
        let mut line = line_starts.partition_point(|&line| line < from);
        while line < line_starts.len() && line_starts[line] < target {
            let line_start = line_starts[line];
            let content_end = line_content_end(text, line_starts, line);
            if text[line_start..content_end].trim().is_empty() {
                self.resumes.push((line_start, content_end));
            }
            line += 1;
        }
    }

    /// Il testo è cambiato da `offset`: gli stili prima dell'ultima riga
    /// vuota intatta restano validi (il lexer vi riparte da `root`).
    fn invalidate_from(&mut self, offset: usize) {
        let Some(window) = &mut self.window else {
            return;
        };
        if offset > window.end {
            // Modifica a valle della finestra: niente da rifare.
            return;
        }
        let keep = if offset > window.start {
            self.resumes
                .iter()
                .rposition(|&(_, content_end)| content_end < offset)
        } else {
            None
        };
        match keep {
            Some(index) => {
                let point = self.resumes[index].0;
                self.resumes.truncate(index + 1);
                window.styles.truncate(point - window.start);
                window.end = point;
            }
            None => {
                self.window = None;
                self.resumes.clear();
            }
        }
    }
}

fn is_markdown_fence(trimmed: &str) -> bool {
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

/// Stato «dentro un blocco di codice» dopo la riga `line`, senza calcolare
/// i colori: per arrivare in fondo a un file grande basta questo.
fn markdown_fence_after(text: &str, line_starts: &[usize], line: usize, fenced: bool) -> bool {
    let start = line_starts[line];
    let end = line_content_end(text, line_starts, line);
    if end > start && is_markdown_fence(text[start..end].trim_start()) {
        !fenced
    } else {
        fenced
    }
}

fn markdown_line_text(
    text: &str,
    line_starts: &[usize],
    line: usize,
    fenced: bool,
) -> (Vec<HighlightSpan>, bool) {
    let start = line_starts[line];
    let end = line_content_end(text, line_starts, line);
    if end <= start {
        return (Vec::new(), fenced);
    }
    let line_text = &text[start..end];
    let trimmed = line_text.trim_start();
    let is_fence = is_markdown_fence(trimmed);
    if fenced {
        return (
            vec![HighlightSpan {
                start: 0,
                end: line_text.len(),
                class: HighlightClass::Code,
            }],
            !is_fence,
        );
    }
    if is_fence {
        return (
            vec![HighlightSpan {
                start: 0,
                end: line_text.len(),
                class: HighlightClass::Code,
            }],
            true,
        );
    }

    let mut classes = vec![HighlightClass::Default; line_text.len()];
    let bytes = line_text.as_bytes();
    // Titoli.
    if trimmed.starts_with('#') {
        let hashes = trimmed.bytes().take_while(|byte| *byte == b'#').count();
        if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
            classes.fill(HighlightClass::Heading);
            return (compress_spans(&classes), false);
        }
    }
    // Liste e citazioni.
    let indent = line_text.len() - trimmed.len();
    // Citazioni: solo i marcatori `>` come il lexer Markdown di upstream;
    // il testo citato conserva grassetto, codice e link.
    let quote_end = indent
        + trimmed
            .bytes()
            .take_while(|byte| matches!(byte, b'>' | b' '))
            .count();
    let quote = trimmed.starts_with('>');
    if quote {
        classes[indent..quote_end].fill(HighlightClass::Quote);
    }
    let mut marker_end = indent;
    let mut list = false;
    let mut ordered = false;
    if quote {
        // Niente elenchi dentro la citazione: il `-` dopo `>` resta testo.
    } else if matches!(bytes.get(marker_end), Some(b'-' | b'*' | b'+')) {
        marker_end += 1;
        list = true;
    } else {
        let digits = bytes[indent..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits > 0
            && matches!(bytes.get(indent + digits), Some(b'.' | b')'))
            && matches!(bytes.get(indent + digits + 1), Some(b' '))
        {
            marker_end = indent + digits + 1;
            list = true;
            ordered = true;
        }
    }
    if list {
        if matches!(bytes.get(marker_end), Some(b' ')) {
            marker_end += 1;
        }
        // Upstream: elenco puntato «operator», numerato «number».
        classes[indent..marker_end].fill(if ordered {
            HighlightClass::Number
        } else {
            HighlightClass::List
        });
    }

    // Setext heading (`===` / `---`) e tabelle.
    let setext = trimmed.len() >= 3
        && (trimmed.bytes().all(|byte| byte == b'=') || trimmed.bytes().all(|byte| byte == b'-'));
    if setext {
        classes.fill(if trimmed.starts_with('=') {
            HighlightClass::Heading
        } else {
            HighlightClass::Operator
        });
    }
    if line_text.contains('|') {
        for (position, byte) in bytes.iter().enumerate() {
            if *byte == b'|' && classes[position] == HighlightClass::Default {
                classes[position] = HighlightClass::Operator;
            }
        }
        let separator = trimmed
            .chars()
            .all(|character| matches!(character, '|' | '-' | ':' | ' '));
        if separator
            && classes
                .iter()
                .all(|class| *class == HighlightClass::Default)
        {
            classes.fill(HighlightClass::Operator);
        }
    }
    // Task list: `- [ ]` / `- [x]`.
    if list && bytes.get(marker_end) == Some(&b'[') && bytes.get(marker_end + 2) == Some(&b']') {
        classes[marker_end..marker_end + 3].fill(HighlightClass::Code);
    }
    // Codice inline e link, poi grassetto/corsivo.
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'`' {
            let run = bytes[index..]
                .iter()
                .take_while(|byte| **byte == b'`')
                .count();
            let mut close = index + run;
            let mut found = None;
            while close < bytes.len() {
                if bytes[close] == b'`' {
                    let close_run = bytes[close..]
                        .iter()
                        .take_while(|byte| **byte == b'`')
                        .count();
                    if close_run == run {
                        found = Some(close + run);
                        break;
                    }
                    close += close_run;
                } else {
                    close += 1;
                }
            }
            if let Some(end) = found {
                classes[index..end].fill(HighlightClass::Code);
                index = end;
                continue;
            }
        }
        if bytes[index] == b'['
            && let Some(close_text) = line_text[index..].find("](")
        {
            let close_text = index + close_text;
            if let Some(close_url) = line_text[close_text + 2..].find(')') {
                let end = close_text + 2 + close_url + 1;
                let start = if index > 0 && bytes[index - 1] == b'!' {
                    index - 1
                } else {
                    index
                };
                classes[start..end].fill(HighlightClass::Link);
                index = end;
                continue;
            }
        }
        index += 1;
    }
    // Tag HTML e autolink.
    let mut html = 0usize;
    while let Some(open) = line_text[html..].find('<') {
        let open = html + open;
        let Some(close) = line_text[open + 1..].find('>') else {
            break;
        };
        let end = open + 1 + close + 1;
        for slot in &mut classes[open..end] {
            if *slot == HighlightClass::Default {
                *slot = HighlightClass::Keyword;
            }
        }
        html = end;
    }
    for (marker, class) in [
        ("**", HighlightClass::Bold),
        ("__", HighlightClass::Bold),
        ("~~", HighlightClass::Italic),
        ("*", HighlightClass::Italic),
        ("_", HighlightClass::Italic),
    ] {
        let mut from = 0usize;
        while let Some(found) = line_text[from..].find(marker) {
            let open = from + found;
            let search = open + marker.len();
            let Some(found_close) = line_text[search..].find(marker) else {
                break;
            };
            let close = search + found_close;
            if close > open + marker.len() {
                for slot in &mut classes[open..close + marker.len()] {
                    if *slot == HighlightClass::Default {
                        *slot = class;
                    }
                }
                from = close + marker.len();
            } else {
                from = close + marker.len();
            }
        }
    }
    (compress_spans(&classes), false)
}

fn typst_class(kind: SyntaxKind) -> HighlightClass {
    use SyntaxKind::*;
    match kind {
        LineComment | BlockComment => HighlightClass::CommentLine,
        Heading | HeadingMarker => HighlightClass::Heading,
        Strong => HighlightClass::Bold,
        Emph => HighlightClass::Italic,
        Raw | RawLang | RawDelim | RawTrimmed | CodeBlock | Code => HighlightClass::Code,
        Str => HighlightClass::String,
        Int | Float | Numeric | Bool => HighlightClass::Number,
        Math | MathText | MathIdent | MathFieldAccess | MathShorthand | MathAlignPoint
        | MathCall | MathArgs | MathDelimited | MathAttach | MathPrimes | MathFrac | MathRoot
        | Equation => HighlightClass::Math,
        Link | Ref | Label => HighlightClass::Link,
        ListMarker | EnumMarker | TermMarker => HighlightClass::List,
        Let | Set | Show | If | Else | For | While | In | Import | Include | Return | Context => {
            HighlightClass::Keyword
        }
        _ => HighlightClass::Default,
    }
}

/// Classi dei soli byte visibili. `LinkedNode` porta con sé l'offset di ogni
/// nodo: si scende solo nei rami che intersecano `[start, end)`, quindi il
/// costo dipende dalla finestra, non dal documento.
fn typst_visible_lines(
    source: &Option<typst_syntax::Source>,
    text: &str,
    line_starts: &[usize],
    first: usize,
    last: usize,
) -> Vec<Vec<HighlightSpan>> {
    let start = line_starts[first];
    let text_end = line_starts.get(last + 1).copied().unwrap_or(text.len());
    let end = text_end.min(text.len());
    if start >= end {
        return vec![Vec::new(); last - first + 1];
    }
    let mut classes = vec![HighlightClass::Default; end - start];
    if let Some(source) = source {
        typst_visit(&LinkedNode::new(source.root()), start, end, &mut classes);
    }
    (first..=last)
        .map(|line| {
            let line_start = line_starts[line].saturating_sub(start).min(classes.len());
            let line_end = line_content_end(text, line_starts, line)
                .saturating_sub(start)
                .min(classes.len());
            if line_start >= line_end {
                Vec::new()
            } else {
                compress_spans(&classes[line_start..line_end])
            }
        })
        .collect()
}

fn typst_visit(node: &LinkedNode<'_>, base: usize, end: usize, classes: &mut [HighlightClass]) {
    let range = node.range();
    if range.end <= base || range.start >= end {
        return;
    }
    let class = typst_class(node.kind());
    if class != HighlightClass::Default && range.start < range.end {
        let low = range.start.max(base) - base;
        let high = range.end.min(end) - base;
        for slot in &mut classes[low..high] {
            if *slot == HighlightClass::Default {
                *slot = class;
            }
        }
    }
    for child in node.children() {
        if child.range().start >= end {
            break;
        }
        typst_visit(&child, base, end, classes);
    }
}

fn compress_spans(classes: &[HighlightClass]) -> Vec<HighlightSpan> {
    if classes.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    let mut start = 0usize;
    let mut current = classes[0];
    for (index, class) in classes.iter().copied().enumerate().skip(1) {
        if class != current {
            spans.push(HighlightSpan {
                start,
                end: index,
                class: current,
            });
            start = index;
            current = class;
        }
    }
    spans.push(HighlightSpan {
        start,
        end: classes.len(),
        class: current,
    });
    spans
}

/// Punto di ripartenza sicuro per un lexer Pygments: l'ultima riga vuota
/// entro il limite di contesto (lì lo stato è `root` per i linguaggi usuali).
fn code_window_start(text: &str, line_starts: &[usize], first: usize) -> usize {
    if first == 0 {
        return 0;
    }
    let mut base = first.saturating_sub(CODE_CONTEXT_LINES);
    while base < first && line_starts[first] - line_starts[base] > CODE_CONTEXT_BYTES {
        base += 1;
    }
    for line in (base..first).rev() {
        let start = line_starts[line];
        let end = line_content_end(text, line_starts, line);
        if text[start..end].trim().is_empty() {
            return start;
        }
    }
    line_starts[base]
}

fn line_content_end(text: &str, line_starts: &[usize], line: usize) -> usize {
    let mut end = line_starts
        .get(line + 1)
        .map(|next| next.saturating_sub(1))
        .unwrap_or(text.len());
    if end > line_starts[line] && text.as_bytes().get(end - 1) == Some(&b'\r') {
        end -= 1;
    }
    end.min(text.len())
}

fn matching_pair(open: u8, close: u8) -> bool {
    matches!((open, close), (b'{', b'}') | (b'(', b')') | (b'[', b']'))
}

/// Stato della scansione delle parentesi in un punto del testo: dipende
/// solo dal prefisso, quindi resta valido finché l'edit è più avanti.
#[derive(Debug, Clone, Default)]
struct BracketScan {
    stack: Vec<u8>,
    escaped: bool,
    in_comment: bool,
}

impl BracketScan {
    /// Avanza ignorando escape e commenti `%` (approssimazione dichiarata).
    fn feed(&mut self, bytes: &[u8]) {
        let mut at = 0;
        while at < bytes.len() {
            if self.in_comment {
                let Some(newline) = memchr::memchr(b'\n', &bytes[at..]) else {
                    return;
                };
                self.in_comment = false;
                at += newline + 1;
                continue;
            }
            if self.escaped {
                self.escaped = false;
                at += 1;
                continue;
            }
            let Some(skipped) = bytes[at..]
                .iter()
                .position(|&b| BRACKET_STOPS[usize::from(b)])
            else {
                return;
            };
            at += skipped + 1;
            match bytes[at - 1] {
                b'\\' => self.escaped = true,
                b'%' => self.in_comment = true,
                b @ (b'{' | b'(' | b'[') => self.stack.push(b),
                b if self.stack.last().is_some_and(|top| matching_pair(*top, b)) => {
                    self.stack.pop();
                }
                _ => {}
            }
        }
    }
}

/// Byte che contano per [`BracketScan`].
static BRACKET_STOPS: [bool; 256] = {
    let mut table = [false; 256];
    let stops = b"\\%{}()[]";
    let mut index = 0;
    while index < stops.len() {
        table[stops[index] as usize] = true;
        index += 1;
    }
    table
};

/// Distanza fra due punti di ripresa della scansione delle parentesi.
const BRACKET_CHECKPOINT_BYTES: usize = 64 * 1024;

/// Stack delle parentesi aperte in `text[..upto]`, ripartendo dal punto di
/// ripresa più vicino: prima si rileggeva tutto il prefisso a ogni tasto
/// (7 ms per 3 MB).
fn bracket_stack_cached(
    checkpoints: &mut BTreeMap<usize, BracketScan>,
    text: &str,
    upto: usize,
) -> Vec<u8> {
    let bytes = text.as_bytes();
    let upto = upto.min(bytes.len());
    let (mut position, mut scan) = checkpoints
        .range(..=upto)
        .next_back()
        .map(|(position, scan)| (*position, scan.clone()))
        .unwrap_or_default();
    while upto - position > BRACKET_CHECKPOINT_BYTES {
        let next = position + BRACKET_CHECKPOINT_BYTES;
        scan.feed(&bytes[position..next]);
        position = next;
        checkpoints.insert(position, scan.clone());
    }
    scan.feed(&bytes[position..upto]);
    scan.stack
}

#[cfg(test)]
fn bracket_stack_at(text: &str, upto: usize) -> Vec<u8> {
    let mut scan = BracketScan::default();
    scan.feed(&text.as_bytes()[..upto.min(text.len())]);
    scan.stack
}

/// Classe di profondità per una parentesi, aggiornando lo stack.
fn advance_bracket(stack: &mut Vec<u8>, b: u8) -> HighlightClass {
    match b {
        b'{' | b'(' | b'[' => {
            let depth = stack.len();
            stack.push(b);
            HighlightClass::bracket_depth_class(depth)
        }
        _ => {
            if stack.last().is_some_and(|top| matching_pair(*top, b)) {
                stack.pop();
            }
            HighlightClass::bracket_depth_class(stack.len())
        }
    }
}

/// Ricolora le parentesi (classi Operator/Default) per profondità
/// di annidamento, spezzando gli span ai caratteri parentesi.
/// Lo stack parte da quello salvato a inizio finestra e attraversa
/// il tratto fino alla prima riga richiesta.
fn recolor_brackets(
    text: &str,
    line_starts: &[usize],
    first: usize,
    lines: &mut [Vec<HighlightSpan>],
    window: &Window,
) {
    let bytes = text.as_bytes();
    let mut scan = BracketScan {
        stack: window.bracket_stack.clone(),
        ..BracketScan::default()
    };
    // Avanza lo stack da inizio finestra alla prima riga richiesta.
    let first_start = line_starts
        .get(first)
        .copied()
        .unwrap_or(window.start)
        .min(bytes.len());
    scan.feed(&bytes[window.start.min(bytes.len())..first_start]);
    let mut stack = scan.stack;
    recolor_bracket_spans(text, line_starts, first, lines, &mut stack);
}

/// Come [`recolor_brackets`] ma per il codice: lo stack delle parentesi
/// viene ricostruito dagli stili del lexer, così le parentesi dentro
/// stringhe e commenti non alterano la profondità.
fn recolor_brackets_code(
    text: &str,
    line_starts: &[usize],
    first: usize,
    lines: &mut [Vec<HighlightSpan>],
    window: &Window,
) {
    let bytes = text.as_bytes();
    let mut stack = Vec::new();
    let first_start = line_starts
        .get(first)
        .copied()
        .unwrap_or(window.start)
        .min(bytes.len());
    let scan_start = window.start.min(first_start);
    for (offset, &b) in bytes[scan_start..first_start].iter().enumerate() {
        let pos = scan_start + offset;
        if !matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']') {
            continue;
        }
        let style = window.styles.get(pos - window.start).copied().unwrap_or(0);
        let class =
            CodeStyle::from_id(style).map_or(HighlightClass::Default, HighlightClass::from_code);
        if matches!(class, HighlightClass::Operator | HighlightClass::Default) {
            advance_bracket(&mut stack, b);
        }
    }
    recolor_bracket_spans(text, line_starts, first, lines, &mut stack);
}

/// Ricolora le parentesi negli span delle righe richieste, partendo dallo
/// stack corrente (aggiornato in avanti).
fn recolor_bracket_spans(
    text: &str,
    line_starts: &[usize],
    first: usize,
    lines: &mut [Vec<HighlightSpan>],
    stack: &mut Vec<u8>,
) {
    let bytes = text.as_bytes();
    for (offset, spans) in lines.iter_mut().enumerate() {
        let line = first + offset;
        let Some(&line_start) = line_starts.get(line) else {
            continue;
        };
        let taken = std::mem::take(spans);
        let mut out: Vec<HighlightSpan> = Vec::with_capacity(taken.len());
        for span in taken {
            let eligible = matches!(
                span.class,
                HighlightClass::Operator | HighlightClass::Default
            );
            let mut seg_start = span.start;
            let mut pos = span.start;
            while pos < span.end {
                let b = bytes[line_start + pos];
                if eligible && matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']') {
                    if pos > seg_start {
                        out.push(HighlightSpan {
                            start: seg_start,
                            end: pos,
                            class: span.class,
                        });
                    }
                    let class = advance_bracket(stack, b);
                    out.push(HighlightSpan {
                        start: pos,
                        end: pos + 1,
                        class,
                    });
                    pos += 1;
                    seg_start = pos;
                } else {
                    pos += 1;
                }
            }
            if span.end > seg_start {
                out.push(HighlightSpan {
                    start: seg_start,
                    end: span.end,
                    class: span.class,
                });
            }
        }
        *spans = out;
    }
}

fn spans_for_lines(
    text: &str,
    line_starts: &[usize],
    first: usize,
    last: usize,
    window: &Window,
    map: impl Fn(u8) -> HighlightClass,
) -> Vec<Vec<HighlightSpan>> {
    let mut lines = Vec::with_capacity(last - first + 1);
    for line in first..=last {
        let start = line_starts[line];
        let end = line_content_end(text, line_starts, line);
        let from = start.saturating_sub(window.start);
        let to = end.saturating_sub(window.start).min(window.styles.len());
        if end <= start || from >= to {
            lines.push(Vec::new());
            continue;
        }
        let styles = &window.styles[from..to];
        let mut spans = Vec::new();
        let mut run_start = start;
        let mut current = styles[0];
        for (offset, style) in styles.iter().copied().enumerate().skip(1) {
            if style != current {
                spans.push(HighlightSpan {
                    start: run_start - start,
                    end: offset,
                    class: map(current),
                });
                run_start = start + offset;
                current = style;
            }
        }
        spans.push(HighlightSpan {
            start: run_start - start,
            end: styles.len(),
            class: map(current),
        });
        lines.push(spans);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Editor;

    fn expand(line: &str, spans: &[HighlightSpan]) -> Vec<HighlightClass> {
        let mut out = vec![HighlightClass::Default; line.len()];
        for span in spans {
            out[span.start..span.end].fill(span.class);
        }
        out
    }

    fn latex_expected(
        text: &str,
        line_starts: &[usize],
        first: usize,
        last: usize,
    ) -> Vec<Vec<HighlightClass>> {
        // Riferimento indipendente dalla cache: stato letto da capo, poi
        // colori delle sole righe richieste (`style` ha un tetto di 256 KB).
        let from = line_starts[first];
        let to = line_starts.get(last + 1).copied().unwrap_or(text.len());
        let (mode, envs) = latex::scan_state(text.as_bytes(), 0, from, Mode::Default, &[]);
        let output = latex::style(text.as_bytes(), from, to, mode, &envs);
        let mut lines = Vec::new();
        for line in first..=last {
            let start = line_starts[line];
            let end = line_content_end(text, line_starts, line);
            let mut classes = Vec::new();
            for byte in start..end {
                let index = byte.saturating_sub(output.safe);
                classes.push(
                    output
                        .styles
                        .get(index)
                        .copied()
                        .map_or(HighlightClass::Default, HighlightClass::from_latex),
                );
            }
            lines.push(classes);
        }
        // Stessa ricolorazione per profondità della produzione.
        let mut stack = bracket_stack_at(text, line_starts[first]);
        for (offset, classes) in lines.iter_mut().enumerate() {
            let line_start = line_starts[first + offset];
            for (pos, class) in classes.iter_mut().enumerate() {
                let b = text.as_bytes()[line_start + pos];
                if matches!(*class, HighlightClass::Operator | HighlightClass::Default)
                    && matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']')
                {
                    *class = advance_bracket(&mut stack, b);
                }
            }
        }
        lines
    }

    fn code_expected(
        text: &str,
        line_starts: &[usize],
        first: usize,
        last: usize,
        alias: &str,
    ) -> Vec<Vec<HighlightClass>> {
        let lexer = Lexer::from_tables(oxi_syntax::engine::TABLES_JSON, alias).expect("lexer");
        let styles = style_bytes(text, text.len(), &lexer);
        let style_class = |byte: usize| {
            CodeStyle::from_id(styles[byte])
                .map_or(HighlightClass::Default, HighlightClass::from_code)
        };
        let window_start = code_window_start(text, line_starts, first);
        let mut stack = Vec::new();
        for byte in window_start..line_starts[first] {
            let b = text.as_bytes()[byte];
            if matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']')
                && matches!(
                    style_class(byte),
                    HighlightClass::Operator | HighlightClass::Default
                )
            {
                advance_bracket(&mut stack, b);
            }
        }
        let mut lines = Vec::new();
        for line in first..=last {
            let start = line_starts[line];
            let end = line_content_end(text, line_starts, line);
            let mut classes = Vec::with_capacity(end - start);
            for byte in start..end {
                let mut class = style_class(byte);
                let b = text.as_bytes()[byte];
                if matches!(class, HighlightClass::Operator | HighlightClass::Default)
                    && matches!(b, b'{' | b'}' | b'(' | b')' | b'[' | b']')
                {
                    class = advance_bracket(&mut stack, b);
                }
                classes.push(class);
            }
            lines.push(classes);
        }
        lines
    }

    #[test]
    fn typst_highlights_markup_comments_code_and_math() {
        let text = "= Titolo\n// commento\n#let x = 1\n$ x^2 $\n";
        let mut editor = Editor::from_text(text);
        editor.set_highlight_mode(HighlightMode::Typst);
        let lines = editor.highlight_lines(0, 3);
        let classes: Vec<Vec<HighlightClass>> = (0..4)
            .map(|line| expand(editor.line_text(line as u64), &lines[line]))
            .collect();
        assert!(classes[0].contains(&HighlightClass::Heading));
        assert!(classes[1].contains(&HighlightClass::CommentLine));
        assert!(classes[2].contains(&HighlightClass::Keyword));
        assert!(classes[3].contains(&HighlightClass::Math));
    }

    #[test]
    fn typst_incremental_reparse_keeps_highlighting_after_edit() {
        let mut editor = Editor::from_text("= Titolo\n\n// commento\n#let x = 1\n");
        editor.set_highlight_mode(HighlightMode::Typst);
        let before = editor.highlight_lines(0, 3);
        assert!(expand(editor.line_text(0), &before[0]).contains(&HighlightClass::Heading));

        // Modifica in fondo: `Source::replace` deve ri-analizzare e la
        // finestra successiva deve vedere la nuova formula e i nodi vecchi.
        let end = editor.text().len() as u64;
        editor.set_selection(crate::Selection::caret(crate::ByteOffset(end)));
        assert!(editor.insert("$ x^2 $\n"));

        let after = editor.highlight_lines(0, 4);
        assert!(expand(editor.line_text(0), &after[0]).contains(&HighlightClass::Heading));
        assert!(expand(editor.line_text(2), &after[2]).contains(&HighlightClass::CommentLine));
        assert!(expand(editor.line_text(4), &after[4]).contains(&HighlightClass::Math));

        // Anche una modifica in testa non perde la coda.
        editor.set_selection(crate::Selection::caret(crate::ByteOffset(0)));
        assert!(editor.insert("= Nuovo\n"));
        let moved = editor.highlight_lines(0, 5);
        assert!(expand(editor.line_text(0), &moved[0]).contains(&HighlightClass::Heading));
        assert!(expand(editor.line_text(5), &moved[5]).contains(&HighlightClass::Math));
    }

    #[test]
    fn mode_is_chosen_from_the_extension() {
        assert_eq!(HighlightMode::for_path("a.TEX"), HighlightMode::Latex);
        assert_eq!(HighlightMode::for_path("a.cls"), HighlightMode::Latex);
        assert_eq!(
            HighlightMode::for_path("a.rs"),
            HighlightMode::Code(languages::by_alias("rust").unwrap())
        );
        assert_eq!(HighlightMode::for_path("a.txt"), HighlightMode::Plain);
        assert_eq!(
            HighlightMode::for_path("Makefile"),
            HighlightMode::Code(languages::by_alias("make").unwrap())
        );
        assert_eq!(
            HighlightMode::for_path("CMakeLists.txt"),
            HighlightMode::Code(languages::by_alias("cmake").unwrap())
        );
        assert_eq!(
            HighlightMode::for_path("script.py"),
            HighlightMode::Code(languages::by_alias("python").unwrap())
        );
        assert_eq!(
            HighlightMode::for_path("pagina.html"),
            HighlightMode::Code(languages::by_alias("html").unwrap())
        );
    }

    #[test]
    fn latex_window_inherits_math_state_from_above() {
        let mut text = String::new();
        for i in 0..40 {
            text.push_str(&format!("riga {i} % commento\n"));
        }
        text.push_str("\\begin{equation}\n");
        for i in 0..100 {
            text.push_str(&format!("x_{i} = {i} + \\alpha\n"));
        }
        text.push_str("\\end{equation}\n");
        text.push_str("\\section{Prova} testo con città è è\n");

        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(HighlightMode::Latex);
        let line_starts = editor.line_starts_for_tests();
        for (first, last) in [(45, 55), (95, 120), (140, 141)] {
            let actual: Vec<Vec<HighlightClass>> = editor
                .highlight_lines(first, last)
                .iter()
                .zip(first..=last)
                .map(|(spans, line)| expand(editor.line_text(line), spans))
                .collect();
            assert_eq!(
                actual,
                latex_expected(&text, &line_starts, first as usize, last as usize),
                "righe {first}..={last}"
            );
        }
        let section = (0..editor.line_count())
            .find(|line| editor.line_text(*line).contains("\\section"))
            .expect("riga della sezione");
        let classes = expand(
            editor.line_text(section),
            &editor.highlight_lines(section, section)[0],
        );
        assert!(classes.contains(&HighlightClass::Environment));
    }

    #[test]
    fn latex_window_handles_comments_options_and_utf8() {
        let mut text = String::new();
        for _ in 0..20 {
            text.push('\n');
        }
        text.push_str("\\documentclass[12pt]{article}\n");
        text.push_str("\\label{città}\n");
        text.push_str("% tutto commentato\n");
        text.push_str("\\verb|a\\\\b| dopo\n");
        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(HighlightMode::Latex);
        let line_starts = editor.line_starts_for_tests();
        let actual: Vec<Vec<HighlightClass>> = editor
            .highlight_lines(20, 23)
            .iter()
            .zip(20..=23)
            .map(|(spans, line)| expand(editor.line_text(line), spans))
            .collect();
        assert_eq!(actual, latex_expected(&text, &line_starts, 20, 23));
        assert!(actual[0].contains(&HighlightClass::Option));
        assert!(
            actual[2]
                .iter()
                .all(|class| *class == HighlightClass::Comment)
        );
        assert!(actual[3].contains(&HighlightClass::Verbatim));
    }

    #[test]
    fn code_restart_prefers_a_blank_line() {
        let text = "fn a() {}\n\nlet b = 1;\n";
        let starts = vec![0, 10, 11];
        assert_eq!(code_window_start(text, &starts, 2), 10);
        assert_eq!(code_window_start(text, &starts, 0), 0);
    }

    /// Salti lunghi in un documento grande (stati di lungo raggio e punti di
    /// ripresa delle parentesi) danno gli stessi colori di una lettura
    /// completa, anche dopo un edit che apre un ambiente matematico.
    #[test]
    fn latex_long_jumps_match_a_full_scan() {
        let mut text = String::new();
        let mut i = 0;
        while text.len() < 700 * 1024 {
            text.push_str(&format!(
                "\\section{{S{i}}} testo {{a [b] (c)}} $x_{i}$ % nota {{\n\\begin{{align}}\na &= {i} \\\\\n\\end{{align}}\n"
            ));
            i += 1;
        }
        text.push_str("\\begin{verbatim}\n{ $ \\x\n");
        for _ in 0..3 {
            text.push_str("riga finale {x}\n");
        }
        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(HighlightMode::Latex);
        let line_starts = editor.line_starts_for_tests();
        let last = editor.line_count() - 1;
        let mid = last / 2;
        let check = |editor: &Editor, first: u64, last: u64| {
            let actual: Vec<Vec<HighlightClass>> = editor
                .highlight_lines(first, last)
                .iter()
                .zip(first..=last)
                .map(|(spans, line)| expand(editor.line_text(line), spans))
                .collect();
            assert_eq!(
                actual,
                latex_expected(editor.text(), &line_starts, first as usize, last as usize),
                "righe {first}..={last}"
            );
        };
        check(&editor, last - 20, last);
        check(&editor, mid, mid + 20);
        check(&editor, 0, 10);
        check(&editor, last - 20, last);
        // Un edit a metà invalida gli stati e i punti di ripresa a valle.
        let at = line_starts[mid as usize];
        editor.set_selection(crate::Selection::caret(oxi_text::ByteOffset(at as u64)));
        editor.insert("{\\begin{equation}\n");
        let line_starts = editor.line_starts_for_tests();
        let last = editor.line_count() - 1;
        let actual: Vec<Vec<HighlightClass>> = editor
            .highlight_lines(last - 20, last)
            .iter()
            .zip(last - 20..=last)
            .map(|(spans, line)| expand(editor.line_text(line), spans))
            .collect();
        assert_eq!(
            actual,
            latex_expected(
                editor.text(),
                &line_starts,
                last as usize - 20,
                last as usize
            )
        );
    }

    #[test]
    fn latex_window_can_jump_backwards() {
        let mut text = String::new();
        for i in 0..60 {
            text.push_str(&format!("riga {i}\n"));
        }
        text.push_str("\\begin{equation}\nx = 1\n\\end{equation}\n");
        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(HighlightMode::Latex);
        let line_starts = editor.line_starts_for_tests();
        let last = editor.line_count() - 1;
        let forward = editor.highlight_lines(55, last);
        let _ = editor.highlight_lines(0, 5);
        let backward = editor.highlight_lines(55, last);
        assert_eq!(forward, backward);
        let actual: Vec<Vec<HighlightClass>> = backward
            .iter()
            .zip(55..=last)
            .map(|(spans, line)| expand(editor.line_text(line), spans))
            .collect();
        assert_eq!(
            actual,
            latex_expected(&text, &line_starts, 55, last as usize)
        );
    }

    #[test]
    fn code_window_matches_the_full_document() {
        let mut text = String::new();
        for i in 0..300 {
            text.push_str(&format!("let vecchia_{i} = {i};\n"));
        }
        text.push('\n');
        for i in 0..300 {
            text.push_str(&format!("let valore_{i} = \"ciao\";\n"));
        }
        text.push_str("fn target() { let s = \"città\"; } // nota\n");
        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(HighlightMode::Code(languages::by_alias("rust").unwrap()));
        let line_starts = editor.line_starts_for_tests();
        let last = editor.line_count() - 1;
        let first = last - 10;
        let actual: Vec<Vec<HighlightClass>> = editor
            .highlight_lines(first, last)
            .iter()
            .zip(first..=last)
            .map(|(spans, line)| expand(editor.line_text(line), spans))
            .collect();
        assert_eq!(
            actual,
            code_expected(&text, &line_starts, first as usize, last as usize, "rust")
        );
        assert!(
            actual
                .iter()
                .any(|line| line.contains(&HighlightClass::String))
        );
        assert!(
            actual
                .iter()
                .any(|line| line.contains(&HighlightClass::CommentLine))
        );
    }

    #[test]
    fn semantic_tokens_override_lexer_colours() {
        let mut editor = Editor::from_text("let x = 1;\n");
        editor.set_highlight_mode(HighlightMode::Code(languages::by_alias("rust").unwrap()));
        let before = expand(editor.line_text(0), &editor.highlight_lines(0, 0)[0]);
        assert!(before.contains(&HighlightClass::Keyword));
        editor.set_semantic_tokens(vec![(0, 3, HighlightClass::Function)]);
        let after = expand(editor.line_text(0), &editor.highlight_lines(0, 0)[0]);
        assert_eq!(&after[..3], &[HighlightClass::Function; 3]);
        assert_eq!(after[3], HighlightClass::Default);
        // I token oltre la riga richiesta non toccano le altre righe.
        editor.set_semantic_tokens(vec![
            (0, 3, HighlightClass::Function),
            (4, 5, HighlightClass::Class),
        ]);
        let lines = editor.highlight_lines(1, 1);
        assert!(lines[0].is_empty());
    }

    #[test]
    fn code_brackets_are_coloured_by_depth_except_in_strings_and_comments() {
        let text = "fn f() {\n    let a = (1 + [2]); // ) non conta\n    let s = \"} non conta\";\n    {\n    }\n}\n";
        let mut editor = Editor::from_text(text);
        editor.set_highlight_mode(HighlightMode::Code(languages::by_alias("rust").unwrap()));
        let lines = editor.highlight_lines(0, 5);
        let classes: Vec<Vec<HighlightClass>> = (0..6usize)
            .map(|line| expand(editor.line_text(line as u64), &lines[line]))
            .collect();
        // Riga 0: parentesi di f() e graffa della funzione, profondità 0.
        assert!(classes[0].contains(&HighlightClass::Bracket1));
        // Riga 1: '(' e '[' sono più annidate (Bracket2/Bracket3).
        assert!(classes[1].contains(&HighlightClass::Bracket2));
        assert!(classes[1].contains(&HighlightClass::Bracket3));
        // La parentesi nel commento resta commento, non viene ricolorata.
        let comment_pos = editor.line_text(1).find("non conta").unwrap() - 2;
        assert!(
            classes[1][comment_pos] == HighlightClass::CommentLine
                || classes[1][comment_pos] == HighlightClass::Comment,
            "parentesi nel commento: {:?}",
            classes[1][comment_pos]
        );
        let string_brace = editor.line_text(2).find('}').unwrap();
        assert_eq!(classes[2][string_brace], HighlightClass::String);
        // Le graffe annidate della riga 3/4 sono Bracket2, la chiusura finale Bracket1.
        let nested = editor.line_text(3).find('{').unwrap();
        assert_eq!(classes[3][nested], HighlightClass::Bracket2);
        let closing = editor.line_text(4).find('}').unwrap();
        assert_eq!(classes[4][closing], HighlightClass::Bracket2);
        let outer = editor.line_text(5).find('}').unwrap();
        assert_eq!(classes[5][outer], HighlightClass::Bracket1);
    }

    #[test]
    fn markdown_quote_colours_only_the_marker_and_keeps_inline_styles() {
        let mut editor = Editor::from_text("> citazione con **forte** e `x`\n");
        editor.set_highlight_mode(HighlightMode::Markdown);
        let spans = &editor.highlight_lines(0, 0)[0];
        let classes = expand(editor.line_text(0), spans);
        assert_eq!(
            &classes[..2],
            &[HighlightClass::Quote, HighlightClass::Quote]
        );
        assert_eq!(classes[2], HighlightClass::Default);
        assert!(classes.contains(&HighlightClass::Bold));
        assert!(classes.contains(&HighlightClass::Code));
    }

    #[test]
    fn markdown_numbered_list_markers_use_the_number_colour() {
        let mut editor = Editor::from_text("1. uno\n- due\n");
        editor.set_highlight_mode(HighlightMode::Markdown);
        let lines = editor.highlight_lines(0, 1);
        assert_eq!(
            expand(editor.line_text(0), &lines[0])[0],
            HighlightClass::Number
        );
        assert_eq!(
            expand(editor.line_text(1), &lines[1])[0],
            HighlightClass::List
        );
    }

    #[test]
    fn markdown_styles_fences_headings_and_inline() {
        let text = "# Titolo\n\nTesto **grassetto** e `codice` [link](https://example.org)\n\n```rust\nfn main() {}\n```\n";
        let mut editor = Editor::from_text(text);
        editor.set_highlight_mode(HighlightMode::Markdown);
        let lines = editor.highlight_lines(0, 6);
        assert!(
            lines[0]
                .iter()
                .any(|span| span.class == HighlightClass::Heading)
        );
        assert!(
            lines[2]
                .iter()
                .any(|span| span.class == HighlightClass::Bold)
        );
        assert!(
            lines[2]
                .iter()
                .any(|span| span.class == HighlightClass::Code)
        );
        assert!(
            lines[2]
                .iter()
                .any(|span| span.class == HighlightClass::Link)
        );
        assert!(
            lines[5]
                .iter()
                .all(|span| span.class == HighlightClass::Code)
        );
    }

    #[test]
    fn markdown_tables_tasks_images_and_html() {
        let text =
            "| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] fatto\n\n![alt](img.png)\n\n<span>x</span>\n";
        let mut editor = Editor::from_text(text);
        editor.set_highlight_mode(HighlightMode::Markdown);
        let lines = editor.highlight_lines(0, 8);
        assert!(
            lines[0]
                .iter()
                .any(|span| span.class == HighlightClass::Operator)
        );
        assert!(
            lines[1]
                .iter()
                .any(|span| span.class == HighlightClass::Operator)
        );
        assert!(
            lines[4]
                .iter()
                .any(|span| span.class == HighlightClass::Code)
        );
        assert!(
            lines[6]
                .iter()
                .any(|span| span.class == HighlightClass::Link)
        );
        assert!(
            lines[8]
                .iter()
                .any(|span| span.class == HighlightClass::Keyword)
        );
    }

    #[test]
    fn markdown_fence_state_survives_a_window_jump() {
        let mut text = String::new();
        for _ in 0..50 {
            text.push_str("testo\n");
        }
        text.push_str("```\ncodice\n```\n");
        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(HighlightMode::Markdown);
        let lines = editor.highlight_lines(50, 52);
        assert!(
            lines[0]
                .iter()
                .all(|span| span.class == HighlightClass::Code)
        );
        assert!(
            lines[1]
                .iter()
                .all(|span| span.class == HighlightClass::Code)
        );
    }

    #[test]
    fn editing_invalidates_cached_styles() {
        let mut editor = Editor::from_text("let a = 1;\n");
        editor.set_highlight_mode(HighlightMode::Code(languages::by_alias("rust").unwrap()));
        let before = editor.highlight_lines(0, 0);
        assert_eq!(before[0][0].class, HighlightClass::Keyword);
        editor.set_selection(crate::Selection::caret(oxi_text::ByteOffset(0)));
        editor.insert("// ");
        let after = editor.highlight_lines(0, 0);
        assert_eq!(after[0][0].class, HighlightClass::CommentLine);
    }

    /// Finestra Code incrementale: dopo modifiche sparse (prima, dentro e
    /// dopo la vista) e scroll di una riga, gli stili coincidono con quelli
    /// di un editor ricostruito da zero sullo stesso testo.
    #[test]
    fn code_incremental_window_matches_a_fresh_editor() {
        let rust = || HighlightMode::Code(languages::by_alias("rust").unwrap());
        let mut text = String::new();
        for block in 0..40 {
            text.push_str(&format!("/* blocco {block}\n   commento */\n"));
            for i in 0..6 {
                text.push_str(&format!("let v_{block}_{i} = \"s{i}\"; // n\n"));
            }
            text.push('\n');
        }
        let mut editor = Editor::from_text(&text);
        editor.set_highlight_mode(rust());
        let classes = |editor: &Editor, first: u64, last: u64| -> Vec<Vec<HighlightClass>> {
            editor
                .highlight_lines(first, last)
                .iter()
                .zip(first..=last)
                .map(|(spans, line)| expand(editor.line_text(line), spans))
                .collect()
        };
        let fresh = |editor: &Editor, first: u64, last: u64| {
            let mut other = Editor::from_text(editor.text());
            other.set_highlight_mode(rust());
            classes(&other, first, last)
        };
        let mut first = 100u64;
        for step in 0..12u64 {
            let last = (first + 30).min(editor.line_count() - 1);
            assert_eq!(
                classes(&editor, first, last),
                fresh(&editor, first, last),
                "passo {step}"
            );
            // Scroll di una riga: finestra prolungata, non ricalcolata.
            first += 1;
            let last = (first + 30).min(editor.line_count() - 1);
            assert_eq!(
                classes(&editor, first, last),
                fresh(&editor, first, last),
                "scroll {step}"
            );
            // Modifiche che non attraversano righe vuote (l'assunzione
            // `root` vale per entrambi): prima, dentro, dopo la vista.
            let line =
                [first + 5, first.saturating_sub(40), first + 200, first + 29][step as usize % 4];
            let line = line.min(editor.line_count() - 1);
            let at = editor.offset_for(line, 0);
            editor.set_selection(crate::Selection::caret(at));
            editor.insert(["/* c */ ", "\"a\" ", "x", "// "][step as usize % 4]);
        }
    }

    /// Dopo un edit LaTeX gli stili devono coincidere con quelli di un editor
    /// ricostruito da zero: la finestra parziale vale solo per il prefisso
    /// immutato.
    #[test]
    fn latex_incremental_styles_match_a_fresh_editor() {
        for offset in [0, 12, usize::MAX] {
            let mut editor = Editor::from_text("\\section{A}\nTesto $x$ e \\textbf{b}.\n");
            editor.set_highlight_mode(HighlightMode::Latex);
            let _ = editor.highlight_lines(0, 1);
            let at = offset.min(editor.text().len());
            editor.set_selection(crate::Selection::caret(oxi_text::ByteOffset(at as u64)));
            editor.insert("\\emph{Z} ");
            let fresh = {
                let mut fresh = Editor::from_text(editor.text());
                fresh.set_highlight_mode(HighlightMode::Latex);
                fresh
            };
            assert_eq!(
                editor.highlight_lines(0, 1),
                fresh.highlight_lines(0, 1),
                "edit a {at}"
            );
        }
    }

    /// Aprire un blocco di codice in cima cambia lo stile delle righe sotto:
    /// gli stati dei blocchi già calcolati non devono sopravvivere all'edit.
    #[test]
    fn markdown_edits_refresh_the_fence_state_below() {
        let text = "# A\n\ntesto **b**\n\nfine **c**\n";
        for (at, insert) in [(0usize, "```\n"), (4, "```\n"), (0, "")] {
            let mut editor = Editor::from_text(text);
            editor.set_highlight_mode(HighlightMode::Markdown);
            let _ = editor.highlight_lines(0, 5);
            editor.set_selection(crate::Selection::caret(oxi_text::ByteOffset(at as u64)));
            editor.insert(insert);
            let mut fresh = Editor::from_text(editor.text());
            fresh.set_highlight_mode(HighlightMode::Markdown);
            assert_eq!(
                editor.highlight_lines(3, 6),
                fresh.highlight_lines(3, 6),
                "inserito {insert:?} a {at}"
            );
        }
    }

    #[test]
    fn styled_runs_rebuild_the_visible_text() {
        let text = "\\textbf{città}\tfine\n";
        let mut editor = Editor::from_text(text);
        editor.set_highlight_mode(HighlightMode::Latex);
        let spans = &editor.highlight_lines(0, 0)[0];
        let runs = editor.styled_runs(0, 0, 80, spans);
        let rebuilt: String = runs.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(rebuilt, editor.visible_segment(0, 0, 80));
        assert!(runs.iter().any(|run| run.class == HighlightClass::Command));
        assert!(runs.iter().all(|run| !run.text.contains('\t')));
    }
    #[test]
    fn brackets_colored_by_nesting_depth() {
        let text = "\\section{a {b (c) d} e}\ntesto {x} fuori\n";
        let mut editor = Editor::from_text(text);
        editor.set_highlight_mode(HighlightMode::Latex);
        let spans = editor.highlight_lines(0, 1);
        let class_at = |line: usize, byte: usize| {
            spans[line]
                .iter()
                .find(|span| span.start <= byte && byte < span.end)
                .map(|span| span.class)
        };
        // \section{ -> Bracket1, {b -> Bracket2, (c -> Bracket3, chiusure speculari.
        assert_eq!(class_at(0, 8), Some(HighlightClass::Bracket1));
        assert_eq!(class_at(0, 11), Some(HighlightClass::Bracket2));
        assert_eq!(class_at(0, 14), Some(HighlightClass::Bracket3));
        assert_eq!(class_at(0, 16), Some(HighlightClass::Bracket3));
        assert_eq!(class_at(0, 19), Some(HighlightClass::Bracket2));
        assert_eq!(class_at(0, 22), Some(HighlightClass::Bracket1));
        // Seconda riga: profondita' ripartita da zero.
        let brace = text.lines().nth(1).unwrap().find('{').unwrap();
        assert_eq!(class_at(1, brace), Some(HighlightClass::Bracket1));
    }
}

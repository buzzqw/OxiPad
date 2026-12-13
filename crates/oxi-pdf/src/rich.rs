//! Impaginazione PDF di un documento strutturato (Markdown).
//!
//! Serve a «Esporta come PDF» della barra Markdown: NotePadPQ converte il
//! Markdown in HTML e lo stampa con QPrinter, qui i blocchi (titoli,
//! paragrafi, elenchi, tabelle, codice) vengono disposti direttamente con
//! krilla. Niente raster: il testo resta selezionabile e vettoriale.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use krilla::image::Image;
use krilla::text::Font;
use ttf_parser::Face;

/// Porzione di testo con la formattazione inline.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RichRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

/// Blocco del documento da impaginare.
#[derive(Debug, Clone, PartialEq)]
pub enum RichBlock {
    Heading {
        level: u8,
        runs: Vec<RichRun>,
    },
    Paragraph(Vec<RichRun>),
    Quote(Vec<RichBlock>),
    Code(String),
    List {
        ordered: bool,
        start: u64,
        items: Vec<Vec<RichBlock>>,
    },
    Table {
        header: Vec<Vec<RichRun>>,
        rows: Vec<Vec<Vec<RichRun>>>,
    },
    Image {
        path: String,
        alt: String,
    },
    Rule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FaceKind {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Mono,
}

impl FaceKind {
    fn of(run: &RichRun) -> Self {
        if run.code {
            Self::Mono
        } else {
            match (run.bold, run.italic) {
                (true, true) => Self::BoldItalic,
                (true, false) => Self::Bold,
                (false, true) => Self::Italic,
                (false, false) => Self::Regular,
            }
        }
    }
}

fn load_variant(
    weight: fontdb::Weight,
    style: fontdb::Style,
    fallback: fontdb::Family<'_>,
    mono: bool,
    cache: &'static OnceLock<fontdb::Database>,
) -> Option<(Arc<Vec<u8>>, u32)> {
    let db = cache.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db
    });
    let mut families = if mono {
        vec![
            fontdb::Family::Name("DejaVu Sans Mono"),
            fontdb::Family::Name("Noto Sans Mono"),
            fontdb::Family::Name("Liberation Mono"),
        ]
    } else {
        vec![
            fontdb::Family::Name("DejaVu Sans"),
            fontdb::Family::Name("Liberation Sans"),
            fontdb::Family::Name("Noto Sans"),
        ]
    };
    families.push(fallback);
    let id = db.query(&fontdb::Query {
        families: &families,
        weight,
        style,
        stretch: fontdb::Stretch::Normal,
    })?;
    db.with_face_data(id, |data, index| (Arc::new(data.to_vec()), index))
}

struct Fonts<'a> {
    regular: Face<'a>,
    bold: Face<'a>,
    italic: Face<'a>,
    bold_italic: Face<'a>,
    mono: Face<'a>,
    regular_font: Font,
    bold_font: Font,
    italic_font: Font,
    bold_italic_font: Font,
    mono_font: Font,
}

impl Fonts<'_> {
    fn face(&self, kind: FaceKind) -> &Face<'_> {
        match kind {
            FaceKind::Regular => &self.regular,
            FaceKind::Bold => &self.bold,
            FaceKind::Italic => &self.italic,
            FaceKind::BoldItalic => &self.bold_italic,
            FaceKind::Mono => &self.mono,
        }
    }

    fn font(&self, kind: FaceKind) -> &Font {
        match kind {
            FaceKind::Regular => &self.regular_font,
            FaceKind::Bold => &self.bold_font,
            FaceKind::Italic => &self.italic_font,
            FaceKind::BoldItalic => &self.bold_italic_font,
            FaceKind::Mono => &self.mono_font,
        }
    }

    fn width(&self, kind: FaceKind, text: &str, size: f32) -> f32 {
        super::text_width(self.face(kind), text, size)
    }
}

#[derive(Debug, Clone)]
struct Token {
    text: String,
    face: FaceKind,
    space: bool,
    line_break: bool,
}

fn tokens(runs: &[RichRun]) -> Vec<Token> {
    let mut out = Vec::new();
    for run in runs {
        let face = FaceKind::of(run);
        let mut word = String::new();
        let mut spaces = String::new();
        let flush_word = |out: &mut Vec<Token>, word: &mut String, face: FaceKind| {
            if !word.is_empty() {
                out.push(Token {
                    text: std::mem::take(word),
                    face,
                    space: false,
                    line_break: false,
                });
            }
        };
        let flush_spaces = |out: &mut Vec<Token>, spaces: &mut String, face: FaceKind| {
            if !spaces.is_empty() {
                out.push(Token {
                    text: std::mem::take(spaces),
                    face,
                    space: true,
                    line_break: false,
                });
            }
        };
        for ch in run.text.chars() {
            if ch == '\n' {
                flush_word(&mut out, &mut word, face);
                flush_spaces(&mut out, &mut spaces, face);
                out.push(Token {
                    text: String::new(),
                    face,
                    space: false,
                    line_break: true,
                });
            } else if ch.is_whitespace() {
                flush_word(&mut out, &mut word, face);
                spaces.push(' ');
            } else {
                flush_spaces(&mut out, &mut spaces, face);
                word.push(ch);
            }
        }
        flush_word(&mut out, &mut word, face);
        flush_spaces(&mut out, &mut spaces, face);
    }
    out
}

/// Spezza una parola più larga della colonna in pezzi che ci stanno.
fn split_long_word(fonts: &Fonts<'_>, token: &Token, size: f32, max_width: f32) -> Vec<Token> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    for ch in token.text.chars() {
        let candidate = format!("{current}{ch}");
        if !current.is_empty() && fonts.width(token.face, &candidate, size) > max_width {
            pieces.push(Token {
                text: std::mem::take(&mut current),
                face: token.face,
                space: false,
                line_break: false,
            });
        }
        current.push(ch);
    }
    if !current.is_empty() {
        pieces.push(Token {
            text: current,
            face: token.face,
            space: false,
            line_break: false,
        });
    }
    pieces
}

#[derive(Debug, Clone)]
struct Line {
    fragments: Vec<(String, FaceKind)>,
}

/// Dispone i token in righe entro `max_width`, con spazio fra le parole.
fn wrap_tokens(fonts: &Fonts<'_>, tokens: &[Token], size: f32, max_width: f32) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut current: Vec<(String, FaceKind)> = Vec::new();
    let mut width = 0.0f32;
    let mut pending_space: Option<(f32, FaceKind)> = None;
    let flush = |lines: &mut Vec<Line>, current: &mut Vec<(String, FaceKind)>| {
        if !current.is_empty() {
            lines.push(Line {
                fragments: std::mem::take(current),
            });
        }
    };
    for token in tokens {
        if token.line_break {
            flush(&mut lines, &mut current);
            width = 0.0;
            pending_space = None;
            continue;
        }
        if token.space {
            if !current.is_empty() && pending_space.is_none() {
                pending_space = Some((fonts.width(token.face, " ", size), token.face));
            }
            continue;
        }
        let mut pieces = vec![token.clone()];
        let token_width = fonts.width(token.face, &token.text, size);
        if token_width > max_width && !current.is_empty() {
            flush(&mut lines, &mut current);
            width = 0.0;
            pending_space = None;
        }
        if token_width > max_width {
            pieces = split_long_word(fonts, token, size, max_width);
        }
        for piece in pieces {
            let piece_width = fonts.width(piece.face, &piece.text, size);
            let space_width = pending_space.map_or(0.0, |(space, _)| space);
            if width + space_width + piece_width > max_width && !current.is_empty() {
                flush(&mut lines, &mut current);
                width = 0.0;
                pending_space = None;
            }
            if !current.is_empty()
                && let Some((space, face)) = pending_space.take()
            {
                current.push((" ".to_string(), face));
                width += space;
            }
            current.push((piece.text, piece.face));
            width += piece_width;
        }
    }
    flush(&mut lines, &mut current);
    if lines.is_empty() {
        lines.push(Line {
            fragments: Vec::new(),
        });
    }
    lines
}

#[derive(Debug, Clone)]
enum Primitive {
    Text {
        page: usize,
        x: f32,
        baseline: f32,
        text: String,
        face: FaceKind,
        size: f32,
    },
    Rect {
        page: usize,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        grey: bool,
    },
    Image {
        page: usize,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        image: Image,
    },
}

struct Layout<'a> {
    fonts: &'a Fonts<'a>,
    left: f32,
    top: f32,
    bottom: f32,
    width: f32,
    page: usize,
    y: f32,
    base: Option<PathBuf>,
    primitives: Vec<Primitive>,
}

impl<'a> Layout<'a> {
    fn new(fonts: &'a Fonts<'a>, left: f32, top: f32, bottom: f32, width: f32) -> Self {
        Self {
            fonts,
            left,
            top,
            bottom,
            width,
            page: 0,
            y: top,
            base: None,
            primitives: Vec::new(),
        }
    }

    fn ensure(&mut self, height: f32) {
        if self.y + height > self.bottom && self.y > self.top {
            self.page += 1;
            self.y = self.top;
        }
    }

    fn rect(&mut self, x: f32, y: f32, width: f32, height: f32, grey: bool) {
        self.primitives.push(Primitive::Rect {
            page: self.page,
            x,
            y,
            width,
            height,
            grey,
        });
    }

    fn text(&mut self, x: f32, baseline: f32, text: &str, face: FaceKind, size: f32) {
        self.primitives.push(Primitive::Text {
            page: self.page,
            x,
            baseline,
            text: text.to_string(),
            face,
            size,
        });
    }

    fn lines(&mut self, tokens: &[Token], size: f32, leading: f32, x: f32, max_width: f32) {
        let lines = wrap_tokens(self.fonts, tokens, size, max_width);
        for line in lines {
            self.ensure(leading);
            let baseline = self.y + size;
            let mut cursor = x;
            for (text, face) in &line.fragments {
                self.text(cursor, baseline, text, *face, size);
                cursor += self.fonts.width(*face, text, size);
            }
            self.y += leading;
        }
    }

    fn rule(&mut self) {
        self.ensure(8.0);
        self.y += 4.0;
        self.rect(self.left, self.y, self.width, 0.6, true);
        self.y += 6.0;
    }

    fn quote(&mut self, blocks: &[RichBlock], indent: f32) {
        let x = self.left + indent;
        let max_width = (self.width - indent).max(40.0);
        let mut inner = Vec::new();
        for block in blocks {
            match block {
                RichBlock::Paragraph(runs) => {
                    inner.extend(runs.iter().map(|run| RichRun {
                        italic: true,
                        ..run.clone()
                    }));
                }
                other => {
                    if !inner.is_empty() {
                        self.lines(&tokens(&inner), 11.0, 16.0, x, max_width);
                        inner.clear();
                    }
                    self.block(other, indent + 12.0);
                }
            }
        }
        if !inner.is_empty() {
            self.lines(&tokens(&inner), 11.0, 16.0, x, max_width);
        }
        self.y += 4.0;
    }

    fn code(&mut self, text: &str) {
        let size = 9.5;
        let leading = 12.5;
        let raw_lines: Vec<&str> = text.lines().collect();
        let lines: Vec<String> = if raw_lines.is_empty() {
            vec![String::new()]
        } else {
            raw_lines
                .iter()
                .flat_map(|line| {
                    if self.fonts.width(FaceKind::Mono, line, size) <= self.width - 12.0 {
                        vec![(*line).to_string()]
                    } else {
                        let mut chunks = Vec::new();
                        let mut current = String::new();
                        for ch in line.chars() {
                            let candidate = format!("{current}{ch}");
                            if !current.is_empty()
                                && self.fonts.width(FaceKind::Mono, &candidate, size)
                                    > self.width - 12.0
                            {
                                chunks.push(std::mem::take(&mut current));
                            }
                            current.push(ch);
                        }
                        chunks.push(current);
                        chunks
                    }
                })
                .collect()
        };
        self.y += 4.0;
        let height = lines.len() as f32 * leading + 6.0;
        self.ensure(height);
        let page = self.page;
        self.rect(self.left, self.y, self.width, height, true);
        self.y += 3.0;
        for line in &lines {
            if self.page != page {
                break;
            }
            self.text(self.left + 6.0, self.y + size, line, FaceKind::Mono, size);
            self.y += leading;
        }
        self.y += 5.0;
    }

    fn list(&mut self, items: &[Vec<RichBlock>], ordered: bool, start: u64, indent: f32) {
        let marker_width = 20.0;
        let x = self.left + indent + marker_width;
        let max_width = (self.width - indent - marker_width).max(40.0);
        for (index, item) in items.iter().enumerate() {
            self.ensure(16.0);
            let marker = if ordered {
                format!("{}.", start + index as u64)
            } else {
                "•".to_string()
            };
            self.text(
                self.left + indent,
                self.y + 11.0,
                &marker,
                FaceKind::Regular,
                11.0,
            );
            let mut first = true;
            for block in item {
                match block {
                    RichBlock::Paragraph(runs) => {
                        let leading = 16.0;
                        let lines = wrap_tokens(self.fonts, &tokens(runs), 11.0, max_width);
                        for line in lines {
                            self.ensure(leading);
                            let mut cursor = x;
                            for (text, face) in &line.fragments {
                                self.text(cursor, self.y + 11.0, text, *face, 11.0);
                                cursor += self.fonts.width(*face, text, 11.0);
                            }
                            self.y += leading;
                        }
                    }
                    RichBlock::List {
                        ordered,
                        start,
                        items,
                    } => self.list(items, *ordered, *start, indent + 18.0),
                    other => self.block(other, indent + marker_width),
                }
                first = false;
            }
            if first {
                self.y += 16.0;
            }
            self.y += 2.0;
        }
        self.y += 4.0;
    }

    fn table(&mut self, header: &[Vec<RichRun>], rows: &[Vec<Vec<RichRun>>]) {
        let columns = header
            .len()
            .max(rows.iter().map(Vec::len).max().unwrap_or(0));
        if columns == 0 {
            return;
        }
        let cell_padding = 4.0;
        let column_width = (self.width / columns as f32).max(40.0);
        let text_width = (column_width - cell_padding * 2.0).max(20.0);
        let size = 10.0;
        let leading = 13.0;
        let draw_row = |layout: &mut Self, cells: &[Vec<RichRun>], bold: bool, header_row: bool| {
            let prepared: Vec<Vec<Line>> = (0..columns)
                .map(|column| {
                    let runs = cells.get(column).cloned().unwrap_or_default();
                    let runs: Vec<RichRun> = runs
                        .iter()
                        .map(|run| RichRun {
                            bold: run.bold || bold,
                            ..run.clone()
                        })
                        .collect();
                    wrap_tokens(layout.fonts, &tokens(&runs), size, text_width)
                })
                .collect();
            let lines = prepared.iter().map(Vec::len).max().unwrap_or(1);
            let height = lines as f32 * leading + cell_padding * 2.0;
            layout.ensure(height);
            let top = layout.y;
            if header_row {
                layout.rect(layout.left, top, layout.width, height, true);
            }
            for (column, cell_lines) in prepared.iter().enumerate() {
                let x = layout.left + column as f32 * column_width;
                for (index, line) in cell_lines.iter().enumerate() {
                    let mut cursor = x + cell_padding;
                    for (text, face) in &line.fragments {
                        layout.text(
                            cursor,
                            top + cell_padding + size + index as f32 * leading,
                            text,
                            *face,
                            size,
                        );
                        cursor += layout.fonts.width(*face, text, size);
                    }
                }
                layout.rect(x, top, 0.5, height, true);
            }
            layout.rect(
                layout.left + columns as f32 * column_width,
                top,
                0.5,
                height,
                true,
            );
            layout.rect(layout.left, top, columns as f32 * column_width, 0.5, true);
            layout.y += height;
            layout.rect(
                layout.left,
                layout.y,
                columns as f32 * column_width,
                0.5,
                true,
            );
            layout.y += 1.0;
        };
        let start_page = self.page;
        if !header.is_empty() {
            draw_row(self, header, true, true);
        }
        for row in rows {
            let before = self.page;
            draw_row(self, row, false, false);
            if self.page != before && !header.is_empty() {
                draw_row(self, header, true, true);
            }
        }
        if self.page == start_page {
            self.y += 4.0;
        }
    }

    fn image(&mut self, path: &str, alt: &str, indent: f32) {
        let resolved = Path::new(path)
            .is_absolute()
            .then(|| PathBuf::from(path))
            .or_else(|| self.base.as_ref().map(|base| base.join(path)));
        let Some(resolved) = resolved.filter(|path| path.is_file()) else {
            self.alt_paragraph(alt);
            return;
        };
        let Ok(data) = std::fs::read(&resolved) else {
            self.alt_paragraph(alt);
            return;
        };
        let extension = resolved
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let image = match extension.as_str() {
            "png" => Image::from_png(data.into(), true),
            "jpg" | "jpeg" => Image::from_jpeg(data.into(), true),
            _ => Err("formato immagine non supportato".to_string()),
        };
        let Ok(image) = image else {
            self.alt_paragraph(alt);
            return;
        };
        let (pixels_w, pixels_h) = image.size();
        if pixels_w == 0 || pixels_h == 0 {
            self.alt_paragraph(alt);
            return;
        }
        let max_width = (self.width - indent).max(40.0);
        let max_height = (self.bottom - self.top) * 0.8;
        let scale = (max_width / pixels_w as f32)
            .min(max_height / pixels_h as f32)
            .min(2.0);
        let width = pixels_w as f32 * scale;
        let height = pixels_h as f32 * scale;
        self.y += 6.0;
        self.ensure(height + 8.0);
        self.primitives.push(Primitive::Image {
            page: self.page,
            x: self.left + indent,
            y: self.y,
            width,
            height,
            image,
        });
        self.y += height + 8.0;
    }

    fn alt_paragraph(&mut self, alt: &str) {
        let label = if alt.trim().is_empty() {
            "[immagine]"
        } else {
            alt
        };
        let run = RichRun {
            text: format!("[immagine: {label}]"),
            ..RichRun::default()
        };
        self.lines(&tokens(&[run]), 11.0, 16.0, self.left, self.width);
    }

    fn block(&mut self, block: &RichBlock, indent: f32) {
        let x = self.left + indent;
        let max_width = (self.width - indent).max(40.0);
        match block {
            RichBlock::Heading { level, runs } => {
                let size = match level {
                    1 => 20.0,
                    2 => 16.0,
                    3 => 14.0,
                    _ => 12.0,
                };
                let leading = size * 1.3;
                self.y += if *level <= 2 { 10.0 } else { 6.0 };
                let runs: Vec<RichRun> = runs
                    .iter()
                    .map(|run| RichRun {
                        bold: true,
                        ..run.clone()
                    })
                    .collect();
                self.lines(&tokens(&runs), size, leading, x, max_width);
                self.y += 3.0;
            }
            RichBlock::Paragraph(runs) => {
                self.lines(&tokens(runs), 11.0, 16.0, x, max_width);
                self.y += 5.0;
            }
            RichBlock::Quote(blocks) => self.quote(blocks, 12.0),
            RichBlock::Code(text) => self.code(text),
            RichBlock::List {
                ordered,
                start,
                items,
            } => self.list(items, *ordered, *start, indent),
            RichBlock::Table { header, rows } => self.table(header, rows),
            RichBlock::Image { path, alt } => self.image(path, alt, indent),
            RichBlock::Rule => self.rule(),
        }
    }
}

/// Genera il PDF impaginato dei blocchi, con carta e margini di
/// «Imposta pagina» (margini in punti, ordine alto/basso/sinistro/destro).
#[must_use]
pub fn rich_pdf(
    blocks: &[RichBlock],
    paper: &str,
    margins_pt: [f32; 4],
    landscape: bool,
) -> Vec<u8> {
    rich_pdf_with_base(blocks, paper, margins_pt, landscape, None)
}

/// Come [`rich_pdf`], con una cartella base per risolvere i percorsi
/// relativi delle immagini Markdown.
#[must_use]
pub fn rich_pdf_with_base(
    blocks: &[RichBlock],
    paper: &str,
    margins_pt: [f32; 4],
    landscape: bool,
    base: Option<&Path>,
) -> Vec<u8> {
    let (page_width, page_height) = super::paper_size_pt_oriented(paper, landscape);
    let [top, bottom, left, right] = margins_pt.map(|margin| margin.clamp(0.0, 400.0));
    let (left, right, top, bottom) =
        if page_width - left - right < 120.0 || page_height - top - bottom < 80.0 {
            (super::MARGIN, super::MARGIN, super::MARGIN, super::MARGIN)
        } else {
            (left, right, top, bottom)
        };
    static SANS: OnceLock<fontdb::Database> = OnceLock::new();
    static MONO: OnceLock<fontdb::Database> = OnceLock::new();
    let regular = load_variant(
        fontdb::Weight::NORMAL,
        fontdb::Style::Normal,
        fontdb::Family::SansSerif,
        false,
        &SANS,
    );
    let bold = load_variant(
        fontdb::Weight::BOLD,
        fontdb::Style::Normal,
        fontdb::Family::SansSerif,
        false,
        &SANS,
    );
    let italic = load_variant(
        fontdb::Weight::NORMAL,
        fontdb::Style::Italic,
        fontdb::Family::SansSerif,
        false,
        &SANS,
    );
    let bold_italic = load_variant(
        fontdb::Weight::BOLD,
        fontdb::Style::Italic,
        fontdb::Family::SansSerif,
        false,
        &SANS,
    );
    let mono = load_variant(
        fontdb::Weight::NORMAL,
        fontdb::Style::Normal,
        fontdb::Family::Monospace,
        true,
        &MONO,
    );
    let (
        Some((regular_data, regular_index)),
        Some((bold_data, bold_index)),
        Some((italic_data, italic_index)),
        Some((bold_italic_data, bold_italic_index)),
        Some((mono_data, mono_index)),
    ) = (regular, bold, italic, bold_italic, mono)
    else {
        return super::blank_pdf();
    };
    let (Ok(regular_face), Ok(bold_face), Ok(italic_face), Ok(bold_italic_face), Ok(mono_face)) = (
        Face::parse(&regular_data, regular_index),
        Face::parse(&bold_data, bold_index),
        Face::parse(&italic_data, italic_index),
        Face::parse(&bold_italic_data, bold_italic_index),
        Face::parse(&mono_data, mono_index),
    ) else {
        return super::blank_pdf();
    };
    let (
        Some(regular_font),
        Some(bold_font),
        Some(italic_font),
        Some(bold_italic_font),
        Some(mono_font),
    ) = (
        Font::new(regular_data.clone().into(), regular_index),
        Font::new(bold_data.clone().into(), bold_index),
        Font::new(italic_data.clone().into(), italic_index),
        Font::new(bold_italic_data.clone().into(), bold_italic_index),
        Font::new(mono_data.clone().into(), mono_index),
    )
    else {
        return super::blank_pdf();
    };
    let fonts = Fonts {
        regular: regular_face,
        bold: bold_face,
        italic: italic_face,
        bold_italic: bold_italic_face,
        mono: mono_face,
        regular_font,
        bold_font,
        italic_font,
        bold_italic_font,
        mono_font,
    };
    let mut layout = Layout::new(
        &fonts,
        left,
        top,
        page_height - bottom,
        page_width - left - right,
    );
    layout.base = base.map(Path::to_path_buf);
    layout.y += 4.0;
    for block in blocks {
        layout.block(block, 0.0);
    }
    let mut document = krilla::Document::new();
    let pages = layout
        .primitives
        .iter()
        .map(|primitive| match primitive {
            Primitive::Text { page, .. }
            | Primitive::Rect { page, .. }
            | Primitive::Image { page, .. } => *page,
        })
        .max()
        .unwrap_or(0)
        + 1;
    for page_index in 0..pages {
        let Some(settings) = krilla::page::PageSettings::from_wh(page_width, page_height) else {
            return super::blank_pdf();
        };
        let mut page = document.start_page_with(settings);
        let mut surface = page.surface();
        for primitive in &layout.primitives {
            if let Primitive::Rect {
                page,
                x,
                y,
                width,
                height,
                grey,
            } = primitive
                && *page == page_index
            {
                let value = if *grey { 235 } else { 0 };
                surface.set_fill(Some(krilla::paint::Fill {
                    paint: krilla::color::rgb::Color::new(value, value, value).into(),
                    opacity: krilla::num::NormalizedF32::ONE,
                    rule: Default::default(),
                }));
                let mut path = krilla::geom::PathBuilder::new();
                if let Some(rect) = krilla::geom::Rect::from_xywh(*x, *y, *width, *height) {
                    path.push_rect(rect);
                }
                if let Some(path) = path.finish() {
                    surface.draw_path(&path);
                }
            }
        }
        for primitive in &layout.primitives {
            if let Primitive::Image {
                page,
                x,
                y,
                width,
                height,
                image,
            } = primitive
                && *page == page_index
                && let Some(size) = krilla::geom::Size::from_wh(*width, *height)
            {
                surface.push_transform(&krilla::geom::Transform::from_translate(*x, *y));
                surface.draw_image(image.clone(), size);
                surface.pop();
            }
        }
        surface.set_fill(Some(krilla::paint::Fill {
            paint: krilla::color::rgb::Color::new(0, 0, 0).into(),
            opacity: krilla::num::NormalizedF32::ONE,
            rule: Default::default(),
        }));
        for primitive in &layout.primitives {
            if let Primitive::Text {
                page,
                x,
                baseline,
                text,
                face,
                size,
            } = primitive
                && *page == page_index
                && !text.is_empty()
            {
                surface.draw_text(
                    krilla::geom::Point::from_xy(*x, *baseline),
                    fonts.font(*face).clone(),
                    *size,
                    text,
                    false,
                    krilla::text::TextDirection::Auto,
                );
            }
        }
        surface.finish();
        page.finish();
    }
    document.finish().unwrap_or_else(|_| super::blank_pdf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<RichBlock> {
        vec![
            RichBlock::Heading {
                level: 1,
                runs: vec![RichRun {
                    text: "Titolo".to_string(),
                    bold: true,
                    ..RichRun::default()
                }],
            },
            RichBlock::Paragraph(vec![
                RichRun {
                    text: "Testo ".to_string(),
                    ..RichRun::default()
                },
                RichRun {
                    text: "forte".to_string(),
                    bold: true,
                    ..RichRun::default()
                },
            ]),
            RichBlock::List {
                ordered: false,
                start: 1,
                items: vec![vec![RichBlock::Paragraph(vec![RichRun {
                    text: "voce".to_string(),
                    ..RichRun::default()
                }])]],
            },
            RichBlock::Table {
                header: vec![vec![RichRun {
                    text: "A".to_string(),
                    ..RichRun::default()
                }]],
                rows: vec![vec![vec![RichRun {
                    text: "1".to_string(),
                    ..RichRun::default()
                }]]],
            },
            RichBlock::Code("fn main() {}".to_string()),
        ]
    }

    #[test]
    fn rich_pdf_is_a_valid_document() {
        let bytes = rich_pdf(&sample(), "A4", [40.0, 40.0, 40.0, 40.0], false);
        assert!(super::super::looks_like_pdf(&bytes), "PDF non valido");
        let document = super::super::PdfDocument::open(bytes).unwrap();
        assert!(document.page_count() >= 1);
    }

    #[test]
    fn embeds_images_resolved_from_the_base_directory() {
        let dir = std::env::temp_dir().join(format!("oxipad-rich-image-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let picture = image::RgbaImage::from_pixel(4, 4, image::Rgba([230, 30, 30, 255]));
        picture.save(dir.join("fig.png")).unwrap();
        let blocks = vec![RichBlock::Image {
            path: "fig.png".to_string(),
            alt: "figura".to_string(),
        }];
        let bytes = rich_pdf_with_base(&blocks, "A4", [40.0, 40.0, 40.0, 40.0], false, Some(&dir));
        assert!(super::super::looks_like_pdf(&bytes));
        assert!(
            bytes.windows(6).any(|window| window == b"/Image"),
            "oggetto immagine assente nel PDF"
        );
        let document = super::super::PdfDocument::open(bytes).unwrap();
        assert!(document.page_count() >= 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn long_content_paginates() {
        let blocks: Vec<RichBlock> = (0..400)
            .map(|index| {
                RichBlock::Paragraph(vec![RichRun {
                    text: format!("Riga {index} con abbastanza testo da occupare spazio."),
                    ..RichRun::default()
                }])
            })
            .collect();
        let bytes = rich_pdf(&blocks, "A4", [40.0, 40.0, 40.0, 40.0], false);
        let document = super::super::PdfDocument::open(bytes).unwrap();
        assert!(document.page_count() > 1, "attesa più di una pagina");
    }
}

//! Emulatore di terminale per il pannello Build/Terminale: lo stato dello
//! schermo (griglia, colori, cursore, schermo alternativo, cronologia) è
//! tenuto da `alacritty_terminal` (Apache-2.0, lo stesso motore di Zed),
//! che riceve i byte della PTY. Qui si traduce la griglia visibile in
//! segmenti colorati da disegnare e si raccolgono le risposte che il
//! terminale deve rimandare al programma (es. posizione del cursore).

use std::sync::{Arc, Mutex};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color as AnsiColor, CursorShape, NamedColor, Processor, Rgb};
use iced::Color;

/// Risposte del terminale da scrivere sulla PTY (`Event::PtyWrite`).
#[derive(Clone, Default)]
pub struct Listener(Arc<Mutex<Vec<u8>>>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        if let Event::PtyWrite(text) = event
            && let Ok(mut replies) = self.0.lock()
        {
            replies.extend_from_slice(text.as_bytes());
        }
    }
}

struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// Segmento di una riga con gli stessi attributi.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub fg: Color,
    /// `None` = sfondo del pannello.
    pub bg: Option<Color>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
}

/// Colori di base: primo piano e sfondo del pannello, cursore.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub foreground: Color,
    pub background: Color,
    pub dark: bool,
}

pub struct Emulator {
    term: Term<Listener>,
    parser: Processor,
    replies: Listener,
    size: (u16, u16),
}

/// Righe di cronologia conservate (come il predefinito di xterm.js ×10).
const HISTORY: usize = 10_000;

impl Emulator {
    pub fn new(columns: u16, lines: u16) -> Self {
        let replies = Listener::default();
        let config = Config {
            scrolling_history: HISTORY,
            ..Config::default()
        };
        let size = Size {
            columns: usize::from(columns.max(2)),
            lines: usize::from(lines.max(1)),
        };
        Self {
            term: Term::new(config, &size, replies.clone()),
            parser: Processor::new(),
            replies,
            size: (columns, lines),
        }
    }

    /// Elabora l'output del programma; restituisce le risposte da
    /// rimandare alla PTY.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        self.parser.advance(&mut self.term, bytes);
        self.replies
            .0
            .lock()
            .map(|mut replies| std::mem::take(&mut *replies))
            .unwrap_or_default()
    }

    pub fn size(&self) -> (u16, u16) {
        self.size
    }

    pub fn resize(&mut self, columns: u16, lines: u16) {
        if self.size == (columns, lines) {
            return;
        }
        self.size = (columns, lines);
        self.term.resize(Size {
            columns: usize::from(columns.max(2)),
            lines: usize::from(lines.max(1)),
        });
    }

    /// Scorre nella cronologia: positivo = verso l'alto.
    pub fn scroll(&mut self, lines: i32) {
        self.term.scroll_display(Scroll::Delta(lines));
    }

    pub fn scroll_to_bottom(&mut self) {
        self.term.scroll_display(Scroll::Bottom);
    }

    pub fn display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    pub fn history(&self) -> usize {
        self.term.grid().history_size()
    }

    /// Frecce in «modalità applicazione» (`ESC O A`), usata da vim, less…
    pub fn app_cursor(&self) -> bool {
        self.term.mode().contains(TermMode::APP_CURSOR)
    }

    pub fn bracketed_paste(&self) -> bool {
        self.term.mode().contains(TermMode::BRACKETED_PASTE)
    }

    #[cfg(test)]
    pub fn alternate_screen(&self) -> bool {
        self.term.mode().contains(TermMode::ALT_SCREEN)
    }

    /// Testo di una riga visibile (0 = prima in alto), senza spazi finali.
    pub fn row_text(&self, row: usize) -> String {
        let offset = self.display_offset() as i32;
        let line = Line(row as i32 - offset);
        let columns = self.term.columns();
        if columns == 0 {
            return String::new();
        }
        let text = self.term.bounds_to_string(
            Point::new(line, Column(0)),
            Point::new(line, Column(columns - 1)),
        );
        text.trim_end_matches(['\n', ' ']).to_string()
    }

    /// Tutto il testo: cronologia e schermo.
    pub fn text(&self) -> String {
        let top = Line(-(self.history() as i32));
        let bottom = Line(self.term.screen_lines() as i32 - 1);
        let columns = self.term.columns();
        if columns == 0 {
            return String::new();
        }
        self.term
            .bounds_to_string(
                Point::new(top, Column(0)),
                Point::new(bottom, Column(columns - 1)),
            )
            .lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
            .to_string()
    }

    /// Righe visibili in segmenti colorati; con `focused` il cursore è un
    /// blocco, altrimenti una sottolineatura.
    pub fn rows(&self, palette: Palette, focused: bool) -> Vec<Vec<Run>> {
        let content = self.term.renderable_content();
        let offset = content.display_offset as i32;
        let lines = self.term.screen_lines();
        let mut rows: Vec<Vec<Run>> = vec![Vec::new(); lines];
        let cursor_visible = content.mode.contains(TermMode::SHOW_CURSOR)
            && content.cursor.shape != CursorShape::Hidden;
        let cursor = content.cursor.point;
        for indexed in content.display_iter {
            let row = indexed.point.line.0 + offset;
            if row < 0 || row as usize >= lines {
                continue;
            }
            let cell = indexed.cell;
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let mut fg = resolve(cell.fg, content.colors, palette, true);
            let mut bg = match cell.bg {
                AnsiColor::Named(NamedColor::Background) => None,
                color => Some(resolve(color, content.colors, palette, false)),
            };
            if cell.flags.contains(Flags::INVERSE) {
                let back = bg.unwrap_or(palette.background);
                bg = Some(fg);
                fg = back;
            }
            if cell.flags.intersects(Flags::DIM | Flags::DIM_BOLD) {
                fg = Color { a: 0.66, ..fg };
            }
            if cell.flags.contains(Flags::HIDDEN) {
                fg = bg.unwrap_or(palette.background);
            }
            let mut underline = cell
                .flags
                .intersects(Flags::UNDERLINE | Flags::DOUBLE_UNDERLINE | Flags::UNDERCURL);
            if cursor_visible && indexed.point == cursor && offset == 0 {
                if focused {
                    let back = bg.unwrap_or(palette.background);
                    bg = Some(palette.foreground);
                    fg = back;
                } else {
                    underline = true;
                }
            }
            let run = Run {
                text: String::new(),
                fg,
                bg,
                bold: cell.flags.intersects(Flags::BOLD | Flags::DIM_BOLD),
                italic: cell.flags.contains(Flags::ITALIC),
                underline,
                strikethrough: cell.flags.contains(Flags::STRIKEOUT),
            };
            let line = &mut rows[row as usize];
            let ch = if cell.c == '\0' { ' ' } else { cell.c };
            match line.last_mut() {
                Some(last) if same_style(last, &run) => last.text.push(ch),
                _ => {
                    let mut run = run;
                    run.text.push(ch);
                    line.push(run);
                }
            }
            if let Some(extra) = cell.zerowidth()
                && let Some(last) = line.last_mut()
            {
                last.text.extend(extra.iter());
            }
        }
        // Spazi finali senza sfondo: inutili da disegnare.
        for line in &mut rows {
            while let Some(last) = line.last_mut() {
                if last.bg.is_none() && !last.underline {
                    let trimmed = last.text.trim_end_matches(' ').len();
                    last.text.truncate(trimmed);
                    if last.text.is_empty() {
                        line.pop();
                        continue;
                    }
                }
                break;
            }
        }
        rows
    }
}

fn same_style(a: &Run, b: &Run) -> bool {
    a.fg == b.fg
        && a.bg == b.bg
        && a.bold == b.bold
        && a.italic == b.italic
        && a.underline == b.underline
        && a.strikethrough == b.strikethrough
}

fn rgb(color: Rgb) -> Color {
    Color::from_rgb8(color.r, color.g, color.b)
}

/// Tavolozza ANSI a 16 colori (come il tema scuro di xterm.js usato da
/// NotePadPQ); in tema chiaro bianco e giallo sono scuriti per leggersi.
fn ansi16(index: usize, dark: bool) -> Color {
    const DARK: [(u8, u8, u8); 16] = [
        (0x00, 0x00, 0x00),
        (0xcd, 0x31, 0x31),
        (0x0d, 0xbc, 0x79),
        (0xe5, 0xe5, 0x10),
        (0x24, 0x72, 0xc8),
        (0xbc, 0x3f, 0xbc),
        (0x11, 0xa8, 0xcd),
        (0xe5, 0xe5, 0xe5),
        (0x66, 0x66, 0x66),
        (0xf1, 0x4c, 0x4c),
        (0x23, 0xd1, 0x8b),
        (0xf5, 0xf5, 0x43),
        (0x3b, 0x8e, 0xea),
        (0xd6, 0x70, 0xd6),
        (0x29, 0xb8, 0xdb),
        (0xe5, 0xe5, 0xe5),
    ];
    const LIGHT: [(u8, u8, u8); 16] = [
        (0x00, 0x00, 0x00),
        (0xcd, 0x31, 0x31),
        (0x00, 0xbc, 0x00),
        (0x94, 0x98, 0x00),
        (0x04, 0x51, 0xa5),
        (0xbc, 0x05, 0xbc),
        (0x05, 0x98, 0xbc),
        (0x55, 0x55, 0x55),
        (0x66, 0x66, 0x66),
        (0xcd, 0x31, 0x31),
        (0x14, 0xce, 0x14),
        (0xb5, 0xba, 0x00),
        (0x04, 0x51, 0xa5),
        (0xbc, 0x05, 0xbc),
        (0x05, 0x98, 0xbc),
        (0xa5, 0xa5, 0xa5),
    ];
    let (r, g, b) = if dark { DARK[index] } else { LIGHT[index] };
    Color::from_rgb8(r, g, b)
}

/// Colori 16–255: cubo 6×6×6 e scala di grigi di xterm.
fn ansi256(index: u8, palette: Palette) -> Color {
    match index {
        0..=15 => ansi16(usize::from(index), palette.dark),
        16..=231 => {
            let value = index - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color::from_rgb8(level(value / 36), level((value / 6) % 6), level(value % 6))
        }
        _ => {
            let gray = 8 + (index - 232) * 10;
            Color::from_rgb8(gray, gray, gray)
        }
    }
}

fn resolve(
    color: AnsiColor,
    colors: &alacritty_terminal::term::color::Colors,
    palette: Palette,
    foreground: bool,
) -> Color {
    match color {
        AnsiColor::Spec(value) => rgb(value),
        AnsiColor::Indexed(index) => colors[usize::from(index)]
            .map(rgb)
            .unwrap_or_else(|| ansi256(index, palette)),
        AnsiColor::Named(named) => {
            if let Some(value) = colors[named] {
                return rgb(value);
            }
            match named {
                NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => {
                    palette.foreground
                }
                NamedColor::DimForeground => Color {
                    a: 0.66,
                    ..palette.foreground
                },
                NamedColor::Background => {
                    if foreground {
                        palette.foreground
                    } else {
                        palette.background
                    }
                }
                other => {
                    let index = other as usize;
                    if index < 16 {
                        ansi16(index, palette.dark)
                    } else {
                        // Varianti «dim» (DimBlack…): colore base attenuato.
                        let base = (index - NamedColor::DimBlack as usize) % 8;
                        Color {
                            a: 0.66,
                            ..ansi16(base, palette.dark)
                        }
                    }
                }
            }
        }
    }
}

/// Byte da inviare alla PTY per un tasto, come xterm: frecce in modalità
/// applicazione se il programma la chiede, modificatori `;5` (Ctrl),
/// `;2` (Maiusc), `;3` (Alt) su frecce, Home/Fine e tasti funzione.
pub fn key_bytes(
    key: &iced::keyboard::Key,
    modifiers: iced::keyboard::Modifiers,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    use iced::keyboard::Key;
    use iced::keyboard::key::Named;
    let modifier_code = 1
        + u8::from(modifiers.shift())
        + 2 * u8::from(modifiers.alt())
        + 4 * u8::from(modifiers.control());
    let cursor = |letter: char| -> Vec<u8> {
        if modifier_code > 1 {
            format!("\x1b[1;{modifier_code}{letter}").into_bytes()
        } else if app_cursor {
            format!("\x1bO{letter}").into_bytes()
        } else {
            format!("\x1b[{letter}").into_bytes()
        }
    };
    let tilde = |number: u8| -> Vec<u8> {
        if modifier_code > 1 {
            format!("\x1b[{number};{modifier_code}~").into_bytes()
        } else {
            format!("\x1b[{number}~").into_bytes()
        }
    };
    let function = |letter: char| -> Vec<u8> {
        if modifier_code > 1 {
            format!("\x1b[1;{modifier_code}{letter}").into_bytes()
        } else {
            format!("\x1bO{letter}").into_bytes()
        }
    };
    match key {
        Key::Character(text) => {
            let ch = text.chars().next()?;
            if modifiers.control() && !modifiers.alt() {
                let byte = match ch.to_ascii_lowercase() {
                    letter @ 'a'..='z' => letter as u8 - b'a' + 1,
                    '@' | '2' | ' ' => 0,
                    '[' | '3' => 0x1b,
                    '\\' | '4' => 0x1c,
                    ']' | '5' => 0x1d,
                    '^' | '6' => 0x1e,
                    '_' | '-' | '7' => 0x1f,
                    '8' | '?' => 0x7f,
                    _ => return None,
                };
                Some(vec![byte])
            } else if modifiers.alt() && !modifiers.control() {
                let mut bytes = vec![0x1b];
                bytes.extend(text.bytes());
                Some(bytes)
            } else {
                Some(text.bytes().collect())
            }
        }
        Key::Named(named) => Some(match named {
            Named::Enter => {
                if modifiers.alt() {
                    b"\x1b\r".to_vec()
                } else {
                    b"\r".to_vec()
                }
            }
            Named::Tab if modifiers.shift() => b"\x1b[Z".to_vec(),
            Named::Tab => b"\t".to_vec(),
            Named::Backspace if modifiers.control() => vec![0x08],
            Named::Backspace if modifiers.alt() => b"\x1b\x7f".to_vec(),
            Named::Backspace => vec![0x7f],
            Named::Escape => vec![0x1b],
            Named::Space if modifiers.control() => vec![0],
            Named::Space => b" ".to_vec(),
            Named::ArrowUp => cursor('A'),
            Named::ArrowDown => cursor('B'),
            Named::ArrowRight => cursor('C'),
            Named::ArrowLeft => cursor('D'),
            Named::Home => cursor('H'),
            Named::End => cursor('F'),
            Named::Insert => tilde(2),
            Named::Delete => tilde(3),
            Named::PageUp => tilde(5),
            Named::PageDown => tilde(6),
            Named::F1 => function('P'),
            Named::F2 => function('Q'),
            Named::F3 => function('R'),
            Named::F4 => function('S'),
            Named::F5 => tilde(15),
            Named::F6 => tilde(17),
            Named::F7 => tilde(18),
            Named::F8 => tilde(19),
            Named::F9 => tilde(20),
            Named::F10 => tilde(21),
            Named::F11 => tilde(23),
            Named::F12 => tilde(24),
            _ => return None,
        }),
        _ => None,
    }
}

/// Testo incollato: tra `ESC[200~` e `ESC[201~` se il programma lo chiede
/// (così una shell non esegue le righe una alla volta).
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        let clean = text.replace("\x1b[201~", "");
        format!("\x1b[200~{clean}\x1b[201~").into_bytes()
    } else {
        text.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Palette {
        Palette {
            foreground: Color::WHITE,
            background: Color::BLACK,
            dark: true,
        }
    }

    #[test]
    fn colors_cursor_movement_and_overwrite() {
        let mut emu = Emulator::new(40, 5);
        emu.feed(b"ciao \x1b[31mrosso\x1b[0m fine\r\n");
        emu.feed(b"12345\rab\x1b[2C!\r\n");
        assert_eq!(emu.row_text(0), "ciao rosso fine");
        assert_eq!(emu.row_text(1), "ab34!");
        let rows = emu.rows(palette(), false);
        let red = rows[0]
            .iter()
            .find(|run| run.text == "rosso")
            .expect("rosso");
        assert_eq!(red.fg, Color::from_rgb8(0xcd, 0x31, 0x31));
    }

    #[test]
    fn alternate_screen_restores_the_shell_and_reports_cursor() {
        let mut emu = Emulator::new(20, 4);
        emu.feed(b"$ vim\r\n");
        emu.feed(b"\x1b[?1049h\x1b[H\x1b[2Jschermo vim");
        assert!(emu.alternate_screen());
        assert_eq!(emu.row_text(0), "schermo vim");
        emu.feed(b"\x1b[?1049l");
        assert!(!emu.alternate_screen());
        assert_eq!(emu.row_text(0), "$ vim");
        // Richiesta della posizione del cursore (DSR): la risposta va alla PTY.
        let reply = emu.feed(b"\x1b[6n");
        assert_eq!(reply, b"\x1b[2;1R");
    }

    #[test]
    fn history_scrolls_and_resize_keeps_text() {
        let mut emu = Emulator::new(20, 3);
        for n in 0..10 {
            emu.feed(format!("riga {n}\r\n").as_bytes());
        }
        assert!(emu.history() >= 7);
        emu.scroll(3);
        assert_eq!(emu.display_offset(), 3);
        assert!(emu.row_text(0).starts_with("riga "));
        emu.scroll_to_bottom();
        assert!(emu.text().contains("riga 0") && emu.text().contains("riga 9"));
        emu.resize(30, 6);
        assert_eq!(emu.size(), (30, 6));
        assert!(emu.text().contains("riga 9"));
    }

    #[test]
    fn keys_follow_xterm() {
        use iced::keyboard::key::Named;
        use iced::keyboard::{Key, Modifiers};
        let up = Key::Named(Named::ArrowUp);
        assert_eq!(
            key_bytes(&up, Modifiers::empty(), false).unwrap(),
            b"\x1b[A"
        );
        assert_eq!(key_bytes(&up, Modifiers::empty(), true).unwrap(), b"\x1bOA");
        assert_eq!(
            key_bytes(&up, Modifiers::CTRL, false).unwrap(),
            b"\x1b[1;5A"
        );
        let c = Key::Character("c".into());
        assert_eq!(key_bytes(&c, Modifiers::CTRL, false).unwrap(), vec![3]);
        assert_eq!(
            key_bytes(&Key::Named(Named::F5), Modifiers::empty(), false).unwrap(),
            b"\x1b[15~"
        );
        assert_eq!(paste_bytes("a\nb", true), b"\x1b[200~a\rb\x1b[201~");
    }
}

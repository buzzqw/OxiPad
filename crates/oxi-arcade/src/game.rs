//! Ciò che ogni gioco sa fare, e l'elenco dei giochi.

use crate::Translate;
use crate::assets::Assets;
use crate::paint::{Align, Button, DIM, LEAF, Layer, Painter, hex, hexa, rect};
use crate::records::Records;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Id {
    Tower,
    Snake,
    Blocks,
    G2048,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    A,
    D,
    W,
    S,
    Space,
    Enter,
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Il puntatore è in `Ctx::mouse`.
    Move,
    Click,
    RightClick,
    Release,
    Key(Key),
    KeyUp(Key),
    /// La finestra ha perso il fuoco: si va in pausa.
    Blur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Stay,
    Menu,
    Play(Id),
    Close,
}

pub struct Ctx<'a> {
    pub tr: Translate,
    pub records: &'a mut Records,
    pub mouse: (f32, f32),
    pub next: Next,
}

impl<'a> Ctx<'a> {
    pub fn idle(tr: Translate, records: &'a mut Records) -> Self {
        Self {
            tr,
            records,
            mouse: (-1.0, -1.0),
            next: Next::Stay,
        }
    }
}

pub trait Game {
    fn tick(&mut self, dt: f32, ctx: &mut Ctx);
    fn input(&mut self, input: &Input, ctx: &mut Ctx);
    fn draw(
        &self,
        layer: Layer,
        p: &mut Painter,
        tr: Translate,
        mouse: (f32, f32),
        records: &Records,
    );
    /// Vero se Esc è servito al gioco.
    fn escape(&mut self) -> bool;
    /// Falso quando la scena è ferma e non servono altri fotogrammi.
    fn moving(&self) -> bool;
    /// Vero se il puntatore è su qualcosa di premibile.
    fn pointing(&self, mouse: (f32, f32), tr: Translate) -> bool;
    /// Partita finita: tornando al menu non si conserva.
    fn over(&self) -> bool;
    /// A ogni fotogramma: terreni nuovi dopo un cambio di mappa.
    fn want(&mut self, _assets: &mut Assets) {}
}

pub fn start(id: Id, records: &Records) -> Box<dyn Game> {
    match id {
        Id::Tower => Box::new(crate::td::view::Tower::new_with_save(
            records.config,
            records.save_path(),
        )),
        Id::Snake => Box::new(crate::snake::Snake::new()),
        Id::Blocks => Box::new(crate::blocks::Blocks::new(records)),
        Id::G2048 => Box::new(crate::g2048::G2048::new(records.g2048_best)),
    }
}

/// `tr` con i segnaposto `{}` riempiti in ordine.
pub fn trf(tr: Translate, text: &'static str, values: &[&dyn std::fmt::Display]) -> String {
    let mut out = tr(text);
    for value in values {
        out = out.replacen("{}", &value.to_string(), 1);
    }
    out
}

/// Pausa e fine partita di Snake, blocchi e 2048.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Resume,
    Again,
    Menu,
    Close,
}

pub fn stop_buttons(tr: Translate, paused: bool) -> Vec<Button<Stop>> {
    let mut list = vec![
        (Stop::Again, "Nuova partita"),
        (Stop::Menu, "Altri giochi"),
        (Stop::Close, "Torna all'editor"),
    ];
    if paused {
        list.insert(0, (Stop::Resume, "Riprendi"));
    }
    list.into_iter()
        .enumerate()
        .map(|(i, (act, label))| {
            let r = rect(520.0, 368.0 + 54.0 * i as f32, 240.0, 44.0);
            let b = Button::new(act, r, tr(label));
            if i == 0 { b.primary() } else { b }
        })
        .collect()
}

/// Finestra di pausa o di fine partita, con due righe di testo.
pub fn draw_stop(
    p: &mut Painter,
    tr: Translate,
    mouse: (f32, f32),
    title: (&'static str, u32),
    lines: [(String, u32); 2],
    paused: bool,
) {
    p.flood(hexa(0x08_06_10, 0.6));
    p.panel(rect(400.0, 200.0, 480.0, 400.0), 20.0);
    p.text(
        (640.0, 246.0),
        36.0,
        hex(title.1),
        Align::Center,
        true,
        tr(title.0),
    );
    for (i, (line, color)) in lines.into_iter().enumerate() {
        let (y, size) = if i == 0 { (294.0, 20.0) } else { (328.0, 14.0) };
        p.text((640.0, y), size, hex(color), Align::Center, i == 0, line);
    }
    for b in stop_buttons(tr, paused) {
        b.draw(p, mouse);
    }
}

/// Riga del primato: verde se è appena stato battuto.
pub fn best_line(tr: Translate, new: bool, best: u32) -> (String, u32) {
    if new {
        (tr("Nuovo primato!"), LEAF)
    } else {
        (trf(tr, "Primato: {}", &[&grouped(best)]), DIM)
    }
}

/// Etichetta e valore uno sopra l'altro, per i pannelli laterali.
pub fn stat(p: &mut Painter, at: (f32, f32), label: String, value: String, color: u32) {
    p.text(at, 13.0, hex(DIM), Align::Center, false, label);
    p.text(
        (at.0, at.1 + 25.0),
        24.0,
        hex(color),
        Align::Center,
        true,
        value,
    );
}

/// Numero con uno spazio fra le migliaia.
pub fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{202F}');
        }
        out.push(c);
    }
    out
}

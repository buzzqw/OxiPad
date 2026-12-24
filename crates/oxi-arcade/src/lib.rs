//! Giochi nascosti di OxiPad: Tower Defense, Snake, blocchi e 2048.
//!
//! La logica di ogni gioco è pura e si prova senza finestra; la scena è
//! una pila di canvas. Lo stato avanza dentro il canvas, a ogni
//! fotogramma, senza messaggi: l'editor sotto non ricostruisce la sua
//! vista mentre si gioca.

mod assets;
mod blocks;
mod config;
mod g2048;
mod game;
mod menu;
mod paint;
mod records;
mod render_math;
mod rng;
mod snake;
mod td;
mod terrain;
mod v3;

use assets::Assets;
use game::{Ctx, Game, Input, Key, Next};
use iced::widget::canvas::{self, Canvas, Frame, Geometry};
use iced::{Element, Event, Length, Rectangle, Renderer, Theme, keyboard, mouse, window};
use paint::{Fit, Layer, Painter};
use records::Records;
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;

/// Traduce un testo italiano nella lingua dell'interfaccia.
pub type Translate = fn(&'static str) -> String;

struct Inner {
    assets: Assets,
    records: Records,
    game: Box<dyn Game>,
    mouse: (f32, f32),
    last: Option<Instant>,
    /// Le partite lasciate tornando al menu, pronte da riprendere.
    parked: Vec<(game::Id, Box<dyn Game>)>,
    playing: Option<game::Id>,
}

/// La sala giochi: vive nello stato dell'applicazione.
pub struct Arcade {
    inner: RefCell<Inner>,
    tr: Translate,
}

impl Arcade {
    /// `records` è il file dei primati; se manca si parte da zero.
    pub fn new(records: PathBuf, tr: Translate) -> Self {
        let assets = Assets::load();
        let records = Records::load(records);
        let game: Box<dyn Game> = Box::new(menu::Menu::new(Vec::new()));
        Self {
            inner: RefCell::new(Inner {
                assets,
                records,
                game,
                mouse: (-1.0, -1.0),
                last: None,
                parked: Vec::new(),
                playing: None,
            }),
            tr,
        }
    }

    /// Riapre dopo una pausa: ricarica gli sprite liberati.
    pub fn resume(&mut self) {
        let inner = self.inner.get_mut();
        inner.assets = Assets::load().with_ground_of(&mut inner.assets);
        inner.last = None;
    }

    /// Mette in pausa e libera le immagini: restano la partita e il suo
    /// terreno, il solo disegno lento da rifare.
    pub fn suspend(&mut self) {
        let inner = self.inner.get_mut();
        inner
            .game
            .input(&Input::Blur, &mut Ctx::idle(self.tr, &mut inner.records));
        inner.assets = Assets::empty().with_ground_of(&mut inner.assets);
        inner.last = None;
        inner.records.save();
    }

    /// Esc: vero se il gioco lo ha usato (pausa, annulla); falso se è
    /// ora di tornare all'editor.
    pub fn escape(&mut self) -> bool {
        let used = self.inner.get_mut().game.escape();
        if used {
            self.inner.get_mut().last = None;
        }
        used
    }

    /// `active` è falso se un altro dialogo copre la sala: il gioco va in
    /// pausa e non riceve più nulla.
    pub fn view<'a, M: Clone + 'a>(&'a self, close: M, active: bool) -> Element<'a, M> {
        let layers = Layer::ALL.map(|layer| {
            Canvas::new(Scene {
                arcade: self,
                layer,
                close: close.clone(),
                active,
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        });
        // Lo sfondo, benché trasparente, impedisce a iced di fondere questo
        // strato con quello sotto: deve essere una passata a sé.
        let wipe =
            iced::widget::container(Canvas::new(Wipe).width(Length::Fill).height(Length::Fill))
                .style(|_| iced::Color::TRANSPARENT.into());
        iced::widget::stack(layers)
            .push(wipe)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

impl Drop for Arcade {
    fn drop(&mut self) {
        self.inner.get_mut().records.save();
    }
}

/// Ultima passata, invisibile e grande quanto la finestra. Con OpenGL wgpu
/// aggiorna il buffer dell'antialiasing solo dentro l'ultimo ritaglio: a
/// sala chiusa, i piccoli disegni dell'editor vi lascerebbero attorno
/// l'ultimo pannello del gioco. Così resta sempre vuoto.
struct Wipe;

impl<M> canvas::Program<M> for Wipe {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(iced::Point::ORIGIN, bounds.size(), iced::Color::TRANSPARENT);
        vec![frame.into_geometry()]
    }
}

struct Scene<'a, M> {
    arcade: &'a Arcade,
    layer: Layer,
    close: M,
    active: bool,
}

impl Inner {
    /// Consegna un ingresso o il tempo al gioco ed esegue ciò che chiede;
    /// vero se si deve chiudere la sala.
    fn drive(&mut self, tr: Translate, act: impl FnOnce(&mut dyn Game, &mut Ctx)) -> bool {
        let mut ctx = Ctx {
            tr,
            records: &mut self.records,
            mouse: self.mouse,
            next: Next::Stay,
        };
        act(self.game.as_mut(), &mut ctx);
        match ctx.next {
            Next::Stay => {}
            Next::Close => return true,
            Next::Menu => {
                self.records.save();
                let left = self.playing.take().filter(|_| !self.game.over());
                let ids = self.parked.iter().map(|(id, _)| *id).chain(left).collect();
                let menu = Box::new(menu::Menu::new(ids));
                let game = std::mem::replace(&mut self.game, menu);
                self.parked.extend(left.map(|id| (id, game)));
            }
            Next::Play(id) => {
                let parked = self.parked.iter().position(|(other, _)| *other == id);
                self.game = match parked {
                    Some(at) => self.parked.swap_remove(at).1,
                    None => game::start(id, &self.records),
                };
                self.playing = Some(id);
            }
        }
        false
    }
}

/// Il tasto e se è stato premuto (o rilasciato). Le ripetizioni del
/// sistema si ignorano: chi ne ha bisogno ha i suoi tempi.
fn key(event: &keyboard::Event) -> Option<(Key, bool)> {
    use keyboard::key::{Code, Named, Physical};
    let (key, physical, down) = match event {
        keyboard::Event::KeyPressed {
            key,
            physical_key,
            repeat: false,
            ..
        } => (key, physical_key, true),
        keyboard::Event::KeyReleased {
            key, physical_key, ..
        } => (key, physical_key, false),
        _ => return None,
    };
    let named = match key.as_ref() {
        keyboard::Key::Named(Named::ArrowLeft) => Key::Left,
        keyboard::Key::Named(Named::ArrowRight) => Key::Right,
        keyboard::Key::Named(Named::ArrowUp) => Key::Up,
        keyboard::Key::Named(Named::ArrowDown) => Key::Down,
        keyboard::Key::Named(Named::Space) => Key::Space,
        keyboard::Key::Named(Named::Enter) => Key::Enter,
        // La posizione del tasto: WASD funziona su ogni tastiera.
        _ => match physical {
            Physical::Code(Code::KeyA) => Key::A,
            Physical::Code(Code::KeyD) => Key::D,
            Physical::Code(Code::KeyW) => Key::W,
            Physical::Code(Code::KeyS) => Key::S,
            Physical::Code(Code::Digit1) => Key::Char('1'),
            Physical::Code(Code::Digit2) => Key::Char('2'),
            Physical::Code(Code::Digit3) => Key::Char('3'),
            Physical::Code(Code::Digit4) => Key::Char('4'),
            Physical::Code(Code::Digit5) => Key::Char('5'),
            Physical::Code(Code::Digit6) => Key::Char('6'),
            Physical::Code(Code::Digit7) => Key::Char('7'),
            Physical::Code(Code::Digit8) => Key::Char('8'),
            _ => match key.as_ref() {
                keyboard::Key::Character(c) => Key::Char(c.chars().next()?.to_ascii_lowercase()),
                _ => return None,
            },
        },
    };
    Some((named, down))
}

impl<M: Clone> canvas::Program<M> for Scene<'_, M> {
    type State = ();

    fn update(
        &self,
        _state: &mut (),
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        // Riceve tutto lo strato in cima.
        if self.layer != Layer::Dialog {
            return None;
        }
        let mut inner = self.arcade.inner.borrow_mut();
        let inner = &mut *inner;
        let tr = self.arcade.tr;
        let fit = Fit::new(bounds.size());
        if !self.active {
            inner.last = None;
            let was = inner.game.moving();
            inner.drive(tr, |game, ctx| game.input(&Input::Blur, ctx));
            return (was && !inner.game.moving()).then(canvas::Action::request_redraw);
        }
        let input = match event {
            Event::Window(window::Event::RedrawRequested(now)) => {
                let dt = inner
                    .last
                    .map_or(0.0, |last| now.duration_since(last).as_secs_f32())
                    .min(0.1);
                inner.last = Some(*now);
                inner.assets.poll();
                let loading = !inner.assets.ready();
                if !loading {
                    inner.drive(tr, |game, ctx| game.tick(dt, ctx));
                }
                inner.game.want(&mut inner.assets);
                // Fermi, il fotogramma dopo arriva solo con un ingresso.
                return if loading || inner.game.moving() {
                    Some(canvas::Action::request_redraw())
                } else {
                    inner.last = None;
                    None
                };
            }
            Event::Window(window::Event::Unfocused) => Input::Blur,
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                inner.mouse = fit.to_virtual(cursor.position_in(bounds)?);
                Input::Move
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                inner.mouse = fit.to_virtual(cursor.position_in(bounds)?);
                match button {
                    mouse::Button::Left => Input::Click,
                    mouse::Button::Right => Input::RightClick,
                    _ => return Some(canvas::Action::capture()),
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Input::Release,
            Event::Mouse(mouse::Event::WheelScrolled { .. }) => {
                return Some(canvas::Action::capture());
            }
            // I modificatori li segue anche l'editor.
            Event::Keyboard(keyboard::Event::ModifiersChanged(_)) => return None,
            Event::Keyboard(event) => {
                // Esc lo gestisce la pila dei dialoghi, via `escape`.
                if let keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::Escape),
                    ..
                } = event
                {
                    return None;
                }
                match key(event) {
                    Some((key, true)) => Input::Key(key),
                    Some((key, false)) => Input::KeyUp(key),
                    None => return Some(canvas::Action::capture()),
                }
            }
            _ => return None,
        };
        if !inner.assets.ready() {
            return Some(canvas::Action::capture());
        }
        let was = inner.game.moving();
        if inner.drive(tr, |game, ctx| game.input(&input, ctx)) {
            return Some(canvas::Action::publish(self.close.clone()).and_capture());
        }
        if !was {
            inner.last = None;
        }
        let action = canvas::Action::request_redraw();
        // La finestra che perde il fuoco interessa anche all'editor, e il
        // rilascio del mouse può chiudere un trascinamento altrui.
        Some(match input {
            Input::Blur | Input::Release | Input::Move | Input::KeyUp(_) => action,
            _ => action.and_capture(),
        })
    }

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let inner = self.arcade.inner.borrow();
        let mut frame = Frame::new(renderer, bounds.size());
        let mut painter = Painter {
            frame: &mut frame,
            assets: &inner.assets,
            fit: Fit::new(bounds.size()),
        };
        if inner.assets.ready() {
            inner.game.draw(
                self.layer,
                &mut painter,
                self.arcade.tr,
                inner.mouse,
                &inner.records,
            );
        } else {
            menu::loading(self.layer, &mut painter, self.arcade.tr);
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &(),
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.layer != Layer::Dialog || !cursor.is_over(bounds) {
            return mouse::Interaction::None;
        }
        let inner = self.arcade.inner.borrow();
        if inner.assets.ready() && inner.game.pointing(inner.mouse, self.arcade.tr) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Idle
        }
    }
}

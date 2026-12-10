//! Apre un file (anche di GB) nella vista a viewport.
//!
//! ```bash
//! cargo run --release -p oxi-editor-view --example large -- /percorso/file.txt
//! # verifica automatica: salta inizio/metà/fine, stampa le righe e termina
//! cargo run --release -p oxi-editor-view --example large -- file.txt --smoke
//! ```

use std::time::{Duration, Instant};

use iced::widget::{column, container, text};
use iced::{Element, Length, Subscription, Task, Theme};
use oxi_editor_view::{EditorView, Message};

struct App {
    editor: EditorView,
    title: String,
    smoke: Option<usize>,
    last_step: Instant,
    opened_in: Duration,
}

#[derive(Debug, Clone)]
enum Msg {
    Editor(Message),
    Smoke,
}

fn boot() -> (App, Task<Msg>) {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| {
        eprintln!("uso: large <file> [--smoke]");
        std::process::exit(2);
    });
    let smoke = args.any(|a| a == "--smoke");
    let t0 = Instant::now();
    let editor = EditorView::open(&path).unwrap_or_else(|err| {
        eprintln!("impossibile aprire {path}: {err}");
        std::process::exit(1);
    });
    let opened_in = t0.elapsed();
    let file = editor.file();
    let title = format!(
        "{path} — {} righe, {} byte, indice {} voci, aperto in {:.1} ms{}",
        file.line_count(),
        file.byte_len(),
        file.index().checkpoint_count(),
        opened_in.as_secs_f64() * 1000.0,
        if editor.geometry().is_scaled() {
            ", scroll scalato"
        } else {
            ""
        },
    );
    println!("{title}");
    (
        App {
            editor,
            title,
            smoke: smoke.then_some(0),
            last_step: Instant::now(),
            opened_in,
        },
        Task::none(),
    )
}

fn update(app: &mut App, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Editor(message) => app.editor.update(message).map(Msg::Editor),
        Msg::Smoke => {
            let Some(step) = app.smoke else {
                return Task::none();
            };
            if app.last_step.elapsed() < Duration::from_millis(150) {
                return Task::none();
            }
            app.last_step = Instant::now();
            let lines = app.editor.file().line_count();
            let report = |app: &App, label: &str| {
                let top = app.editor.top_line();
                let first = app.editor.file().line_text(top, 80).unwrap_or_default();
                println!(
                    "SMOKE {label}: riga {} (visibili {:?}): {first:?}",
                    top + 1,
                    app.editor.visible_lines()
                );
            };
            app.smoke = Some(step + 1);
            match step {
                0 => report(app, "inizio"),
                1 => return app.editor.scroll_to_line(lines / 2).map(Msg::Editor),
                2 => report(app, "metà"),
                3 => return app.editor.scroll_to_line(u64::MAX).map(Msg::Editor),
                4 => report(app, "fine"),
                5 => {
                    return app
                        .editor
                        .scroll_to_offset(app.editor.file().byte_len() / 3)
                        .map(Msg::Editor);
                }
                6 => report(app, "byte/3"),
                _ => {
                    println!(
                        "SMOKE ok (open {:.1} ms)",
                        app.opened_in.as_secs_f64() * 1000.0
                    );
                    std::process::exit(0);
                }
            }
            Task::none()
        }
    }
}

fn view(app: &App) -> Element<'_, Msg> {
    column![
        container(text(&app.title).size(12))
            .padding(4)
            .width(Length::Fill),
        app.editor.view().map(Msg::Editor),
    ]
    .into()
}

fn subscription(app: &App) -> Subscription<Msg> {
    if app.smoke.is_some() {
        // `time::every` richiede un executor (tokio/smol): bastano i frame.
        iced::window::frames().map(|_| Msg::Smoke)
    } else {
        Subscription::none()
    }
}

fn main() -> iced::Result {
    iced::application(boot, update, view)
        .title("oxi-editor-view — large")
        .theme(|_: &App| Theme::Dark)
        .subscription(subscription)
        .window_size((1200.0, 800.0))
        .run()
}

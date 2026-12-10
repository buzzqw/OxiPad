//! Prova manuale: `cargo run --release -p oxi-editor --example edit -- FILE`.

use oxi_editor::{Editor, Message};

fn main() -> iced::Result {
    iced::application(boot, update, view)
        .title("oxi-editor")
        .run()
}

fn boot() -> Editor {
    match std::env::args_os().nth(1) {
        Some(path) => Editor::open(&path).unwrap_or_else(|error| {
            eprintln!("{}: {error}", path.to_string_lossy());
            std::process::exit(1)
        }),
        None => Editor::from_text("Scrivi qui.\nàèìòù — 日本語 — 🙂\n\tfine\n"),
    }
}

fn update(editor: &mut Editor, message: Message) -> iced::Task<Message> {
    editor.update(message)
}

fn view(editor: &Editor) -> iced::Element<'_, Message> {
    editor.view()
}

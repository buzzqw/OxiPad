//! MIRAGGIO: editor modificabile per iced 0.14 sopra `oxi-text` (ADR-0009).
//!
//! - [`Editor`]: buffer [`oxi_text::TextBuffer`], cursore e selezione in byte
//!   UTF-8, scroll verticale/orizzontale, undo/redo (una transazione
//!   `oxi-text` per tasto).
//! - Feature `view` (default): widget `canvas` che disegna solo le righe
//!   visibili, con numeri di riga, selezione e cursore.
//!
//! Non usa `text_editor` di iced né `oxi-editor-view`.
//!
//! Con la feature `view` (iced):
//!
//! ```no_run
//! # #[cfg(feature = "view")] {
//! use oxi_editor::{Editor, Message};
//!
//! struct App { editor: Editor }
//!
//! fn update(app: &mut App, message: Message) -> iced::Task<Message> {
//!     app.editor.update(message)
//! }
//!
//! fn view(app: &App) -> iced::Element<'_, Message> {
//!     app.editor.view()
//! }
//!
//! let editor = Editor::open("nota.txt").unwrap();
//! # }
//! ```

#![deny(unsafe_code)]

pub mod bench;
mod cells;
mod editor;
#[cfg(feature = "highlight")]
pub mod highlight;
mod line_index;
mod sticky;
#[cfg(feature = "view")]
mod view;
mod wrap_index;

pub use editor::{
    DEFAULT_COLUMNS, DEFAULT_ROWS, DiagKind, Diagnostic, Editor, GitMarkKind, GitMarks, Key,
    KeyInput, MAPPED_SNAPSHOT_MIN_BYTES, Message, Metrics, Selection, VimMode, find_matching_pair,
    materializations,
};
#[cfg(feature = "highlight")]
pub use highlight::{HighlightClass, HighlightMode, HighlightSpan, StyledRun};
#[cfg(feature = "highlight")]
pub use oxi_syntax::languages;
pub use oxi_syntax::user as user_languages;
pub use oxi_text::{BufferError, ByteOffset, TextBuffer};
#[cfg(feature = "view")]
pub use view::{
    AppKeyFilter, EditorWidget, Palette, effective_key, is_app_key, key_input, mark_color,
    set_app_keys,
};

#[cfg(test)]
mod tests;

//! # oxi-editor-view
//!
//! Vista **in sola lettura** per file di testo molto grandi (GB), per il
//! frontend desktop iced 0.14 di MIRAGGIO. Il file non viene caricato in RAM:
//!
//! 1. [`TextFile::open`] mappa il file con `memmap2` e costruisce una volta
//!    un [`LineIndex`] sparso (un checkpoint ogni [`index::CHECKPOINT`] righe);
//!    riga→offset è un salto nell'indice più al più 1023 `memchr`, offset→riga
//!    è una ricerca binaria sui checkpoint;
//! 2. [`EditorView`] costruisce a ogni `view` solo le righe visibili (numeri
//!    di riga + testo monospace su sfondo scuro) dentro uno `scrollable`
//!    con spacer superiore/inferiore, così la barra è proporzionale al file;
//! 3. sopra 2²² px di altezza virtuale la [`Geometry`] passa in modalità
//!    scalata: l'offset `f32` è solo una proporzione e la posizione esatta è
//!    la riga `u64` tenuta dal componente (vedi `geometry`).
//!
//! ## API
//!
//! ```no_run
//! # #[cfg(feature = "view")] {
//! use oxi_editor_view::{EditorView, Message};
//!
//! let mut editor = EditorView::open("dump.sql")?;
//! let _task: iced::Task<Message> = editor.scroll_to_line(1_000_000);
//! // in `update`: editor.update(msg)  → Task<Message>
//! // in `view`:   editor.view()       → Element<'_, Message>
//! # }
//! # Ok::<(), std::io::Error>(())
//! ```
//!
//! Senza la feature `view` (default attiva) il crate non dipende da iced ed
//! espone solo [`TextFile`], [`LineIndex`] e [`Geometry`].
//!
//! ## Limiti noti
//!
//! - sola lettura: nessun cursore, selezione, editing né highlight (U5/U6
//!   e il modello del buffer, D-03, restano da decidere);
//! - solo `\n` e `\r\n` spezzano le righe; un `\r` isolato resta nel testo;
//! - encoding: si mostra UTF-8 *lossy*, nessun rilevamento (D-15);
//! - righe oltre `ViewStyle::max_line_bytes` (4096) sono troncate e non c'è
//!   scroll orizzontale; i tab sono espansi contando caratteri, non larghezze
//!   (CJK/emoji occupano più colonne);
//! - l'indice si costruisce in modo sincrono in `open` (una passata `memchr`
//!   sul file: su 4 GB legge tutto il file una volta);
//! - mmap: se un altro processo tronca il file aperto, l'accesso può fallire
//!   (SIGBUS); le modifiche esterne non aggiornano l'indice;
//! - in modalità scalata la rotella è intercettata e muove di righe intere
//!   (niente scroll sub-riga) e trascinare la barra ha risoluzione
//!   `righe / 4·10⁶` righe per pixel virtuale.

pub mod geometry;
pub mod index;
#[cfg(feature = "view")]
mod view;

pub use geometry::{Geometry, MAX_VIRTUAL_HEIGHT};
pub use index::{LineIndex, Lines, TextFile, display_line, truncate_utf8};
#[cfg(feature = "view")]
pub use view::{EditorView, Message, ViewStyle};

#[cfg(test)]
mod tests;

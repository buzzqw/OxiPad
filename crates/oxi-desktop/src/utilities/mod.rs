//! Dialoghi degli strumenti, uno per modulo con stato, `Edit`,
//! `update` e `view` propri (A-04 fase 2, ADR 0018).

pub(crate) mod color_picker;
pub(crate) mod column_stats;
pub(crate) mod crypto_dialog;
pub(crate) mod keybinding_editor;
pub(crate) mod lorem;
pub(crate) mod number_converter;
pub(crate) mod regex_tester;
pub(crate) mod sort_dialog;
pub(crate) mod text_converter;

pub(crate) mod preferences;

pub(crate) use color_picker::ColorPickerState;
pub(crate) use column_stats::ColumnStatsState;
pub(crate) use crypto_dialog::CryptoDialog;
pub(crate) use keybinding_editor::KeybindingState;
pub(crate) use lorem::LoremState;
pub(crate) use number_converter::NumberConverterState;
pub(crate) use preferences::cancel_preferences;
pub(crate) use regex_tester::RegexTesterState;
pub(crate) use sort_dialog::SortChoice;
pub(crate) use text_converter::TextConverterState;

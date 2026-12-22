//! «Esporta come…» come `action_export_as` dell'upstream: DOCX, ODT, HTML e
//! LaTeX; la conversione (pandoc) è in un altro thread e si può annullare.

use std::path::{Path, PathBuf};

use oxi_build::export;
use oxi_build::process::CancelHandle;

use super::*;

/// Sorgenti con una struttura che la conversione conserva.
const RICH: [&str; 12] = [
    "md", "markdown", "html", "htm", "rst", "tex", "latex", "org", "textile", "lyx", "csv", "tsv",
];

fn source_extension(state: &State) -> String {
    active_path(state)
        .and_then(|path| path.extension().map(|e| e.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

fn busy(state: &State) -> bool {
    state.export_cancel.is_some()
}

fn is_markdown(state: &State) -> bool {
    matches!(source_extension(state).as_str(), "md" | "markdown")
        || state
            .active_editor()
            .is_some_and(|editor| editor.highlight_mode() == HighlightMode::Markdown)
}

/// Formati di «File › Esporta come…» coerenti con la scheda attiva.
pub fn formats_for(state: &State) -> &'static [ExportFormat] {
    let Some(tab) = state.active() else {
        return &[];
    };
    if state.sheet_tabs.contains_key(&tab) || state.spreadsheet_sources.contains_key(&tab) {
        return SPREADSHEET_EXPORT_FORMATS;
    }
    if matches!(source_extension(state).as_str(), "csv" | "tsv") {
        return SPREADSHEET_EXPORT_FORMATS;
    }
    if state.documents.contains_key(&tab) {
        return EXPORT_FORMATS;
    }
    &[]
}

/// Scelto il formato nel menu: avvisa se la formattazione andrebbe persa,
/// poi chiede dove salvare.
pub fn pick(state: &mut State, format: ExportFormat, confirmed: bool) -> Task<Msg> {
    let source = source_extension(state);
    let converts = matches!(
        format,
        ExportFormat::Docx | ExportFormat::Odt | ExportFormat::Tex
    );
    if !confirmed && converts && !RICH.contains(&source.as_str()) {
        let kind = if source.is_empty() {
            "Nessuna estensione".to_string()
        } else {
            format!(".{source}")
        };
        state.chooser = Some(Chooser {
            title: format!(
                "Esportazione come testo semplice ({kind}), la formattazione andrà persa. Continuare?"
            ),
            items: vec!["Sì".to_string()],
            kind: ChooserKind::ExportPlain,
            filter: String::new(),
            data: vec![format.extension().to_string()],
        });
        state.set_editor_keyboard(false);
        return Task::none();
    }
    state.set_editor_keyboard(true);
    let name = export_name_for(state, format);
    state.status = format!("Esporta come {}: scegli dove salvare...", format.label());
    Task::perform(save_as_dialog(name), move |path| {
        Msg::ExportFormatPicked(format, path)
    })
}

/// Esportazione nativa dal menu Markdown (DOCX/LaTeX): non passa da
/// pandoc, usa direttamente i convertitori Rust di `oxi-build`.
pub fn pick_native(state: &mut State, format: ExportFormat) -> Task<Msg> {
    if busy(state) {
        state.status = "Esportazione già in corso…".to_string();
        return Task::none();
    }
    if state.active_editor().is_none() {
        state.status = "Nessun documento da esportare".to_string();
        return Task::none();
    }
    state.set_editor_keyboard(true);
    let name = export_name_for(state, format);
    state.status = format!("Esporta come {}: scegli dove salvare...", format.label());
    Task::perform(save_as_dialog(name), move |path| {
        Msg::MarkdownExportPicked(format, path)
    })
}

/// Conversione Markdown → DOCX/LaTeX nativa (senza pandoc).
pub fn convert_native(state: &mut State, format: ExportFormat, path: PathBuf) -> Task<Msg> {
    if busy(state) {
        state.status = "Esportazione già in corso…".to_string();
        return Task::none();
    }
    let Some(text) = state.active_editor().map(|e| e.text().to_string()) else {
        state.status = "Nessun documento da esportare".to_string();
        return Task::none();
    };
    let path = path.with_extension(format.extension());
    let cancel = CancelHandle::new();
    state.export_cancel = Some(cancel.clone());
    state.status = "Esportazione in corso…".to_string();
    state.toast = Some((
        "Esportazione in corso… (clic per annullare)".to_string(),
        Instant::now(),
        Some(Box::new(Msg::ExportCancel)),
    ));
    let (sender, receiver) = futures::channel::oneshot::channel();
    let target = path.clone();
    let base_dir = active_path(state).and_then(|path| path.parent().map(Path::to_path_buf));
    std::thread::spawn(move || {
        let result = if cancel.is_cancelled() {
            Err("Esportazione annullata.".to_string())
        } else {
            match format {
                ExportFormat::Docx => {
                    oxi_build::markdown_doc::write_docx_in(&text, &target, base_dir.as_deref())
                }
                ExportFormat::Odt => {
                    oxi_build::markdown_doc::write_odt_in(&text, &target, base_dir.as_deref())
                }
                ExportFormat::Tex => oxi_build::markdown_doc::write_latex(&text, &target),
                _ => Err(format!("Formato non supportato: {}", format.label())),
            }
        };
        let _ = sender.send(result);
    });
    Task::perform(
        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err("Esportazione interrotta.".to_string()))
        },
        move |result| Msg::ExportDone(path.clone(), result),
    )
}

/// Esporta il foglio attivo (o un CSV aperto come testo) in Excel XLSX.
pub fn convert_xlsx(state: &mut State, path: PathBuf) -> Task<Msg> {
    if busy(state) {
        state.status = "Esportazione già in corso…".to_string();
        return Task::none();
    }
    let Some(tab) = state.active() else {
        state.status = "Nessun documento da esportare".to_string();
        return Task::none();
    };
    let path = path.with_extension("xlsx");
    let sheet = state.sheet_tabs.get(&tab).cloned();
    let csv = if sheet.is_none() {
        state.active_editor().map(|editor| {
            (
                active_path(state).unwrap_or_default(),
                editor.text().to_string(),
            )
        })
    } else {
        None
    };
    if sheet.is_none() && csv.is_none() {
        state.status = "Nessun documento da esportare".to_string();
        return Task::none();
    }
    let cancel = CancelHandle::new();
    state.export_cancel = Some(cancel.clone());
    state.status = "Esportazione in corso…".to_string();
    state.toast = Some((
        "Esportazione in corso… (clic per annullare)".to_string(),
        Instant::now(),
        Some(Box::new(Msg::ExportCancel)),
    ));
    let (sender, receiver) = futures::channel::oneshot::channel();
    let target = path.clone();
    std::thread::spawn(move || {
        let result = if cancel.is_cancelled() {
            Err("Esportazione annullata.".to_string())
        } else if let Some(sheet) = sheet {
            sheet_tab::write_xlsx(&sheet, &target)
        } else if let Some((source, text)) = csv {
            sheet_tab::SheetTab::from_csv(source, text)
                .and_then(|sheet| sheet_tab::write_xlsx(&sheet, &target))
        } else {
            Err("Nessun documento da esportare".to_string())
        };
        let _ = sender.send(result);
    });
    Task::perform(
        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err("Esportazione interrotta.".to_string()))
        },
        move |result| Msg::ExportDone(path.clone(), result),
    )
}

/// Avvia la conversione con pandoc.
pub fn convert(state: &mut State, format: ExportFormat, path: PathBuf) -> Task<Msg> {
    if busy(state) {
        state.status = "Esportazione già in corso…".to_string();
        return Task::none();
    }
    if is_markdown(state)
        && matches!(
            format,
            ExportFormat::Docx | ExportFormat::Odt | ExportFormat::Tex
        )
    {
        return convert_native(state, format, path);
    }
    let Some(text) = state.active_editor().map(|e| e.text().to_string()) else {
        state.status = "Nessun documento da esportare".to_string();
        return Task::none();
    };
    let source = source_extension(state);
    let input = export::pandoc_input_format(&format!(".{source}"));
    // Come upstream, l'estensione segue il formato scelto.
    let path = path.with_extension(format.extension());
    let cancel = CancelHandle::new();
    state.export_cancel = Some(cancel.clone());
    state.status = "Esportazione in corso…".to_string();
    state.toast = Some((
        "Esportazione in corso… (clic per annullare)".to_string(),
        Instant::now(),
        Some(Box::new(Msg::ExportCancel)),
    ));
    let (sender, receiver) = futures::channel::oneshot::channel();
    let target = path.clone();
    // Cartella del documento sorgente: le immagini locali del Markdown
    // si risolvono lì e vengono incorporate in DOCX/ODT.
    let base_dir = active_path(state).and_then(|path| path.parent().map(Path::to_path_buf));
    if source == "lyx" && format == ExportFormat::Tex {
        // Conversione nativa LyX → LaTeX, senza pandoc.
        std::thread::spawn(move || {
            let result = if cancel.is_cancelled() {
                Err("Esportazione annullata.".to_string())
            } else {
                oxi_lyx::to_latex(&text).and_then(|tex| {
                    std::fs::write(&target, tex).map_err(|error| {
                        format!("Scrittura non riuscita ({}): {error}", target.display())
                    })
                })
            };
            let _ = sender.send(result);
        });
    } else {
        std::thread::spawn(move || {
            let result =
                export::export_text_as_in(&text, input, &target, &cancel, base_dir.as_deref());
            let _ = sender.send(result);
        });
    }
    Task::perform(
        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err("Esportazione interrotta.".to_string()))
        },
        move |result| Msg::ExportDone(path.clone(), result),
    )
}

pub fn cancel(state: &mut State) {
    if let Some(cancel) = &state.export_cancel {
        cancel.cancel();
    }
}

pub fn done(state: &mut State, path: PathBuf, result: Result<(), String>) {
    let cancelled = state
        .export_cancel
        .take()
        .is_some_and(|cancel| cancel.is_cancelled());
    state.toast = None;
    let message = if cancelled {
        "Esportazione annullata.".to_string()
    } else {
        match result {
            Ok(()) => format!("Esportazione completata: {}", path.display()),
            Err(error) => error,
        }
    };
    state.status.clone_from(&message);
    if !cancelled {
        state.info = Some(("Esporta come…".to_string(), message));
    }
}

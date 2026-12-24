//! Barra di stato: contatori, vista e tooltip.
//!
//! Spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

/// Conteggi della barra di stato per una chiave
/// `(scheda, revisione, ancora, testa, cursori)`.
pub(crate) struct StatusCounts {
    pub(crate) key: (TabId, u64, u64, u64, u64),
    pub(crate) selection: Option<(usize, usize, usize)>,
    pub(crate) words: Option<usize>,
}

pub(crate) fn status_info(state: &State) -> statusbar::Info {
    let tab = state.active();
    let editor = tab.and_then(|tab| state.documents.get(&tab));
    let (line, column) = editor.map_or((0, 0), oxi_editor::Editor::cursor_position);
    let detection = tab.and_then(|tab| state.detections.get(&tab));
    let line_ending = editor.map_or_else(
        || state.settings.default_line_ending_name(),
        |editor| editor.line_ending_label(),
    );
    let language = editor.map_or("Text", |e| match highlight_mode_label(e.highlight_mode()) {
        "Plain" => "Text",
        label => label,
    });
    // Conteggi della selezione e delle parole: si rifanno solo quando
    // cambiano documento, revisione o selezione. Prima ogni ridisegno
    // copiava la selezione (Ctrl+A su 3 MB = 3 MB per fotogramma) e, con
    // un obiettivo di scrittura, contava le parole dell'intero file.
    let (selection, words) = match (tab, editor) {
        (Some(tab), Some(e)) => {
            let sel = e.selection();
            // Impronta dei cursori in più (multicursore): basta a capire se
            // la selezione composta è cambiata, senza allocare.
            let extra = e.extra_selections().iter().fold(0u64, |acc, s| {
                acc.wrapping_mul(1_000_003) ^ s.anchor.0 ^ s.head.0.rotate_left(32)
            });
            let key = (tab, e.revision(), sel.anchor.0, sel.head.0, extra);
            let mut cache = state.status_counts.borrow_mut();
            let stale = cache.as_ref().is_none_or(|cached| cached.key != key);
            if stale {
                let text = e.copy_text();
                let selection = (!text.is_empty()).then(|| {
                    let lines = text.matches('\n').count() + 1;
                    (text.chars().count(), lines, text.len())
                });
                *cache = Some(StatusCounts {
                    key,
                    selection,
                    words: None,
                });
            }
            let cached = cache.as_mut().expect("appena riempita");
            if state.writing_goal > 0 && cached.words.is_none() {
                cached.words = Some(e.text().split_whitespace().count());
            }
            (cached.selection, cached.words)
        }
        _ => (None, None),
    };
    let word_goal = (state.writing_goal > 0)
        .then_some(words)
        .flatten()
        .map(|words| (words, state.writing_goal));
    // Zoom: scarto dalla dimensione predefinita del carattere.
    let size = match &state.split {
        Some(split) => split.zoom[split.active_panel],
        None => state.settings.font_size(),
    };
    statusbar::Info {
        read_only: editor.is_some_and(oxi_editor::Editor::is_read_only),
        overwrite: editor.is_some_and(oxi_editor::Editor::insert_mode),
        vim: editor.map_or("", oxi_editor::Editor::vim_label),
        zoom: size - 11,
        line_ending,
        encoding: detection.map_or("UTF-8", |d| d.label).to_string(),
        language: language.to_string(),
        word_goal,
        selection,
        line: usize::try_from(line).unwrap_or(0) + 1,
        column: usize::try_from(column).unwrap_or(0) + 1,
        pdf: tab.and_then(|tab| state.pdf_tabs.get(&tab)).map(|pdf| {
            (
                pdf.page + 1,
                pdf.page_count(),
                (pdf.scale() * 100.0).round() as u32,
            )
        }),
    }
}

/// Larghezza di un campo vuoto della barra di stato (QLabel vuota di Qt).
pub(crate) const STATUS_EMPTY_W: f32 = 18.0;

/// Durata dei messaggi a sinistra, come nella 2.x.
pub(crate) const STATUS_TIMEOUT: Duration = Duration::from_secs(4);

pub(crate) fn status_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let message = if state.status_since.elapsed() < STATUS_TIMEOUT {
        state.status.as_str()
    } else {
        ""
    };
    // Il messaggio occupa lo spazio che resta e si taglia, su una riga:
    // un testo lungo non deve schiacciare i campi a destra.
    let mut bar = row![
        container(
            text(message)
                .size(12)
                .wrapping(iced::widget::text::Wrapping::None)
        )
        .width(Length::Fill)
        .clip(true)
    ]
    .spacing(10)
    .align_y(iced::alignment::Vertical::Center)
    .padding(Padding::from([4.0, 12.0]));
    if state.settings.git_blame_inline()
        && let Some(editor) = state.active_editor()
        && let Some(info) = state
            .active()
            .and_then(|tab| state.git_cache.get(&tab))
            .and_then(|cache| cache.snapshot.blame_info.get(&editor.cursor_position().0))
        && !info.author.is_empty()
    {
        let short_sha: String = info.sha.chars().take(7).collect();
        let date = chrono::DateTime::from_timestamp(info.time, 0)
            .map_or_else(String::new, |dt| dt.format("%Y-%m-%d").to_string());
        let commit_url = state
            .active()
            .and_then(|tab| state.git_cache.get(&tab))
            .and_then(|cache| cache.snapshot.remote.as_deref())
            .and_then(|remote| gitview::commit_url(remote, &info.sha));
        let mut tip = format!(
            "Ultima modifica della riga del cursore secondo git blame: commit \
             {short_sha} di {} del {date}.",
            info.author
        );
        if commit_url.is_some() {
            tip.push_str("\nClic per aprire il commit nel browser.");
        }
        let label: Element<'_, Msg> = text(format!("{} {short_sha} {date}", info.author))
            .size(12)
            .color(c.text_dim)
            .into();
        let label: Element<'_, Msg> = match commit_url {
            Some(url) => mouse_area(label).on_press(Msg::OpenExternalUrl(url)).into(),
            None => label,
        };
        bar = bar.push(status_tooltip(state, label, tip));
    }
    // Punto 12 / oxi-note 4.5: un file enorme aperto a pezzi spegne
    // alcune funzioni; la barra lo dice invece di lasciarle inerti.
    if state.active_editor().is_some_and(Editor::is_piecewise) {
        bar = bar.push(status_tooltip(
            state,
            text("⚠ File enorme")
                .size(12)
                .color(Color::from_rgb8(0xe0, 0x9a, 0x3a))
                .into(),
            crate::i18n::tr(
                "Documento oltre 64 MB aperto a pezzi: modifica, ricerca e salvataggio restano veloci; colori della sintassi, folding e completamento locale sono disattivati.",
            )
            .into_owned(),
        ));
    }
    let separator = move || {
        container(Space::new())
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(14.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.text_dim)),
                ..Default::default()
            })
    };
    let info = status_info(state);
    let fields = statusbar::fields(&info);
    let position = fields.len() - 1;
    for (index, field) in fields.into_iter().enumerate() {
        if index > 0 {
            bar = bar.push(separator());
        }
        // Come le QLabel di upstream: un campo vuoto conserva la sua
        // larghezza invece di ridursi a «| |».
        if field.is_empty() {
            bar = bar.push(Space::new().width(Length::Fixed(STATUS_EMPTY_W)));
            continue;
        }
        let mut label = text(field).size(12);
        if index == statusbar::GOAL_FIELD
            && let Some((words, goal)) = info.word_goal
        {
            let (r, g, b) = statusbar::goal_color(words, goal);
            let tip = format!(
                "{}% — {words} / {goal} parole",
                statusbar::percent(words, goal)
            );
            label = label.color(Color::from_rgb8(r, g, b));
            bar = bar.push(status_tooltip(state, label.into(), tip));
            continue;
        }
        // I campi non sembrano cliccabili (uno lo è: `arcade.rs`): il tooltip spiega cosa segnala il
        // valore (con la scheda PDF gli indici sono quelli dei 4 campi PDF).
        let tip = if info.pdf.is_some() {
            match index {
                0 => Some(
                    "Il documento attivo è in sola lettura (o è un PDF aperto in \
                     scheda): non è modificabile da questa finestra."
                        .to_string(),
                ),
                1 => Some(
                    "La scheda attiva mostra un PDF aperto: la barra indica pagina e \
                     zoom del PDF invece di cursore, codifica e modalità di inserimento."
                        .to_string(),
                ),
                2 => Some(
                    "Zoom corrente del PDF aperto in scheda, in percentuale: 100% \
                     corrisponde al fattore 1,0 applicato ai punti della pagina."
                        .to_string(),
                ),
                _ => Some(
                    "Pagina corrente del PDF aperto in scheda, sul totale delle sue \
                     pagine."
                        .to_string(),
                ),
            }
        } else {
            match index {
                0 => Some(
                    "Il documento attivo è in sola lettura: non è modificabile da \
                     questa finestra finché resta in questo stato."
                        .to_string(),
                ),
                1 => Some(
                    "Modalità di inserimento del testo: INS inserisce i caratteri, OVR \
                     (tasto Ins) sostituisce il carattere esistente sotto il cursore \
                     a ogni carattere digitato."
                        .to_string(),
                ),
                2 => Some(
                    "Modo Vim corrente dell'editor: NORMAL = comandi, INSERT = \
                     inserimento testo, VISUAL = selezione, COMMAND = comando Vim in \
                     attesa. Il campo è vuoto quando il modo Vim è spento."
                        .to_string(),
                ),
                3 => Some(format!(
                    "Dimensione dei caratteri dell'editor scostata di {:+} pt dal \
                     predefinito di 11 pt (dimensione effettiva: {} pt).",
                    info.zoom,
                    info.zoom + 11
                )),
                4 => Some(
                    "Tipo di fine riga del documento attivo (LF, CRLF o CR); se nel \
                     file non è stata rilevata, è l'impostazione predefinita."
                        .to_string(),
                ),
                5 => Some(
                    "Codifica con cui il documento attivo è stato letto; UTF-8 se \
                     non ne è stata rilevata una diversa."
                        .to_string(),
                ),
                6 => Some(
                    "Linguaggio usato per l'evidenziazione della sintassi del \
                     documento attivo."
                        .to_string(),
                ),
                8 => Some(
                    "Dimensioni della selezione corrente: caratteri (e byte, quando \
                     differiscono per via di caratteri multibyte come gli accenti) \
                     e numero di righe toccate."
                        .to_string(),
                ),
                _ => Some(
                    "Riga e colonna del cursore nel documento attivo, con conteggio \
                     a partire da 1."
                        .to_string(),
                ),
            }
        };
        let label: Element<'_, Msg> = if index == position {
            mouse_area(label).on_press(Msg::PositionClicked).into()
        } else {
            label.into()
        };
        match tip {
            Some(tip) => bar = bar.push(status_tooltip(state, label, tip)),
            None => bar = bar.push(label),
        }
    }
    if let Some(usage) = &state.usage {
        bar = bar.push(separator()).push(status_tooltip(
            state,
            text(usage.line()).size(12).into(),
            usage.tooltip(),
        ));
    }
    container(bar)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            ..Default::default()
        })
        .into()
}

pub(crate) fn status_tooltip<'a>(
    state: &State,
    content: Element<'a, Msg>,
    tip: String,
) -> Element<'a, Msg> {
    let c = chrome(state);
    iced::widget::tooltip(
        content,
        menu_view::tooltip_box(&tip, c.panel, c.border, c.text),
        iced::widget::tooltip::Position::Top,
    )
    .into()
}

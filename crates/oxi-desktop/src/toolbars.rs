//! Barre degli strumenti: principale e LaTeX/Markdown.
//!
//! Ricalcano NotePadPQ (`ui/language_toolbar.py`): pulsanti piatti in stile
//! Qt che si evidenziano al passaggio del mouse, gruppi divisi da separatori
//! verticali, pulsanti "split" (azione + freccia ▾ con menu a tendina). La
//! barra di formattazione compare solo per documenti LaTeX e Markdown.

use iced::widget::{mouse_area, row, text_input, tooltip};

use super::*;
use crate::menu::wrap_item;

/// Altezza della barra principale e di quella LaTeX/Markdown.
pub(crate) const TOOLBAR_H: f32 = 34.0;
pub(crate) const LANG_TOOLBAR_H: f32 = 30.0;
const PAD_X: f32 = 7.0;
const SEP_W: f32 = 9.0;

/// Pulsante configurabile della barra principale.
pub(crate) struct ToolItem {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
    pub icon: &'static str,
    pub action: Action,
}

/// Pulsanti disponibili nella barra principale, nell'ordine canonico.
pub(crate) fn toolbar_items() -> Vec<ToolItem> {
    vec![
        ToolItem {
            key: "new",
            group: "File",
            label: "Nuovo",
            tip: "Nuovo (Ctrl+N)",
            icon: "File\x1fNew",
            action: Action::New,
        },
        ToolItem {
            key: "open",
            group: "File",
            label: "Apri",
            tip: "Apri… (Ctrl+O)",
            icon: "File\x1fOpen...",
            action: Action::Open,
        },
        ToolItem {
            key: "save",
            group: "File",
            label: "Salva",
            tip: "Salva (Ctrl+S)",
            icon: "File\x1fSave",
            action: Action::Save,
        },
        ToolItem {
            key: "save_all",
            group: "File",
            label: "Tutti",
            tip: "Salva tutto (Ctrl+Shift+S)",
            icon: "File\x1fSave All",
            action: Action::SaveAll,
        },
        ToolItem {
            key: "find",
            group: "Cerca",
            label: "Trova",
            tip: "Trova (Ctrl+F)",
            icon: "Search\x1fFind...",
            action: Action::Find,
        },
        ToolItem {
            key: "replace",
            group: "Cerca",
            label: "Sostituisci",
            tip: "Sostituisci (Ctrl+H)",
            icon: "Search\x1fReplace...",
            action: Action::Replace,
        },
        ToolItem {
            key: "undo",
            group: "Modifica",
            label: "Annulla",
            tip: "Annulla (Ctrl+Z)",
            icon: "Edit\x1fUndo",
            action: Action::Undo,
        },
        ToolItem {
            key: "redo",
            group: "Modifica",
            label: "Ripeti",
            tip: "Ripeti (Ctrl+Y)",
            icon: "Edit\x1fRedo",
            action: Action::Redo,
        },
        ToolItem {
            key: "build",
            group: "Compila",
            label: "Compila",
            tip: "Compila (F6)",
            icon: "Build/Run\x1fCompile",
            action: Action::Build,
        },
        ToolItem {
            key: "preview",
            group: "Compila",
            label: "Anteprima",
            tip: "Anteprima (F12)",
            icon: "View\x1fShow/Hide Preview",
            action: Action::Preview,
        },
    ]
}

/// Elenco predefinito dei pulsanti della barra principale.
pub(crate) fn default_toolbar_items() -> Vec<String> {
    toolbar_items()
        .into_iter()
        .map(|item| item.key.to_string())
        .collect()
}

/// Elemento della barra LaTeX/Markdown.
pub(crate) enum Tool {
    Button {
        label: &'static str,
        tip: &'static str,
        action: Action,
    },
    /// Azione principale + freccia che apre `items`.
    Split {
        label: &'static str,
        tip: &'static str,
        action: Action,
        items: Vec<Entry>,
    },
    Sep,
}

fn button(label: &'static str, tip: &'static str, action: Action) -> Tool {
    Tool::Button { label, tip, action }
}

fn wrap(label: &'static str, tip: &'static str, before: &'static str, after: &'static str) -> Tool {
    button(label, tip, Action::Wrap(before, after))
}

/// Strumenti per il linguaggio del documento; vuoto se non serve una barra.
pub(crate) fn tools(mode: HighlightMode) -> Vec<Tool> {
    match mode {
        HighlightMode::Latex => latex_tools(),
        HighlightMode::Markdown => markdown_tools(),
        _ => Vec::new(),
    }
}

fn markdown_tools() -> Vec<Tool> {
    vec![
        wrap("H1", "Titolo 1", "# ", ""),
        wrap("H2", "Titolo 2", "## ", ""),
        wrap("H3", "Titolo 3", "### ", ""),
        Tool::Sep,
        wrap("B", "Grassetto  **…**", "**", "**"),
        wrap("I", "Corsivo  *…*", "*", "*"),
        wrap("U", "Sottolineato  <u>…</u>", "<u>", "</u>"),
        wrap("S", "Barrato  ~~…~~", "~~", "~~"),
        Tool::Sep,
        wrap(">", "Citazione", "> ", ""),
        wrap("`", "Codice in linea", "`", "`"),
        wrap("```", "Blocco di codice", "```\n", "\n```"),
        Tool::Sep,
        wrap("•", "Elenco puntato", "- ", ""),
        wrap("1.", "Elenco numerato", "1. ", ""),
        wrap("☐", "Elenco di attività", "- [ ] ", ""),
        wrap("—", "Linea orizzontale", "\n---\n", ""),
        Tool::Sep,
        Tool::Split {
            label: "Tabella",
            tip: "Inserisci tabella",
            action: Action::Wrap("| Colonna | Colonna |\n| --- | --- |\n| ", " |  |"),
            items: vec![
                wrap_item(
                    "Tabella 2 × 2",
                    "| Colonna | Colonna |\n| --- | --- |\n| ",
                    " |  |",
                ),
                wrap_item(
                    "Tabella 3 × 3",
                    "| Colonna | Colonna | Colonna |\n| --- | --- | --- |\n| ",
                    " |  |  |\n|  |  |  |",
                ),
                wrap_item(
                    "Tabella 4 × 3",
                    "| Colonna | Colonna | Colonna | Colonna |\n| --- | --- | --- | --- |\n| ",
                    " |  |  |  |\n|  |  |  |  |",
                ),
            ],
        },
        wrap("Link", "Link  [testo](url)", "[", "](https://)"),
        wrap("Img", "Immagine  ![alt](url)", "![", "]()"),
        Tool::Sep,
        wrap(
            "⇤",
            "Allinea a sinistra",
            "<div align=\"left\">\n\n",
            "\n\n</div>",
        ),
        wrap("⇹", "Centra", "<div align=\"center\">\n\n", "\n\n</div>"),
        wrap(
            "⇥",
            "Allinea a destra",
            "<div align=\"right\">\n\n",
            "\n\n</div>",
        ),
        Tool::Sep,
        button("Anteprima", "Anteprima Markdown (F12)", Action::Preview),
        button("Parole", "Conteggio parole", Action::WordCount),
    ]
}

fn latex_tools() -> Vec<Tool> {
    let section = |label: &str, cmd: &'static str| wrap_item(label, cmd, "}");
    let size = |label: &str, cmd: &'static str| wrap_item(label, cmd, "}");
    let env =
        |label: &str, before: &'static str, after: &'static str| wrap_item(label, before, after);
    vec![
        Tool::Split {
            label: "Sezione",
            tip: "Struttura: \\section{}",
            action: Action::Wrap("\\section{", "}"),
            items: vec![
                section("\\part", "\\part{"),
                section("\\chapter", "\\chapter{"),
                section("\\section", "\\section{"),
                section("\\subsection", "\\subsection{"),
                section("\\subsubsection", "\\subsubsection{"),
                section("\\paragraph", "\\paragraph{"),
                section("\\subparagraph", "\\subparagraph{"),
                Entry::Sep,
                section("\\part*", "\\part*{"),
                section("\\chapter*", "\\chapter*{"),
                section("\\section*", "\\section*{"),
                section("\\subsection*", "\\subsection*{"),
                section("\\subsubsection*", "\\subsubsection*{"),
                section("\\paragraph*", "\\paragraph*{"),
                section("\\subparagraph*", "\\subparagraph*{"),
            ],
        },
        Tool::Split {
            label: "Dimensione",
            tip: "Dimensione del testo: {\\large …}",
            action: Action::Wrap("{\\large ", "}"),
            items: vec![
                size("tiny", "{\\tiny "),
                size("scriptsize", "{\\scriptsize "),
                size("footnotesize", "{\\footnotesize "),
                size("small", "{\\small "),
                size("normalsize", "{\\normalsize "),
                size("large", "{\\large "),
                size("Large", "{\\Large "),
                size("LARGE", "{\\LARGE "),
                size("huge", "{\\huge "),
                size("Huge", "{\\Huge "),
            ],
        },
        Tool::Sep,
        wrap("B", "Grassetto  \\textbf{}", "\\textbf{", "}"),
        wrap("I", "Corsivo  \\textit{}", "\\textit{", "}"),
        wrap("U", "Sottolineato  \\underline{}", "\\underline{", "}"),
        Tool::Sep,
        Tool::Split {
            label: "$x$",
            tip: "Matematica in linea  $…$",
            action: Action::Wrap("$", "$"),
            items: vec![
                wrap_item("$…$  (in linea)", "$", "$"),
                wrap_item("\\[…\\]  (blocco)", "\\[\n  ", "\n\\]"),
                env(
                    "\\begin{equation}",
                    "\\begin{equation}\n  ",
                    "\n\\end{equation}",
                ),
                env("\\begin{align}", "\\begin{align}\n  ", "\n\\end{align}"),
                env("\\begin{gather}", "\\begin{gather}\n  ", "\n\\end{gather}"),
            ],
        },
        Tool::Sep,
        wrap(
            "Img",
            "Inserisci immagine (figure)",
            "\\begin{figure}[htbp]\n  \\centering\n  \\includegraphics[width=\\linewidth]{",
            "}\n  \\caption{}\n  \\label{fig:}\n\\end{figure}",
        ),
        Tool::Split {
            label: "Tabella",
            tip: "Inserisci tabella",
            action: Action::Wrap(
                "\\begin{table}[htbp]\n  \\centering\n  \\begin{tabular}{ll}\n    ",
                " & \\\\\n  \\end{tabular}\n  \\caption{}\n  \\label{tab:}\n\\end{table}",
            ),
            items: vec![
                env(
                    "table + tabular",
                    "\\begin{table}[htbp]\n  \\centering\n  \\begin{tabular}{ll}\n    ",
                    " & \\\\\n  \\end{tabular}\n  \\caption{}\n  \\label{tab:}\n\\end{table}",
                ),
                env(
                    "tabular",
                    "\\begin{tabular}{ll}\n  ",
                    " & \\\\\n\\end{tabular}",
                ),
                env(
                    "tabularx",
                    "\\begin{tabularx}{\\linewidth}{lX}\n  ",
                    " & \\\\\n\\end{tabularx}",
                ),
                env(
                    "longtable",
                    "\\begin{longtable}{ll}\n  ",
                    " & \\\\\n\\end{longtable}",
                ),
            ],
        },
        Tool::Sep,
        Tool::Split {
            label: "Ambiente",
            tip: "Avvolgi in ambiente (center)",
            action: Action::Wrap("\\begin{center}\n", "\n\\end{center}"),
            items: vec![
                env("center  (↔)", "\\begin{center}\n", "\n\\end{center}"),
                env(
                    "flushleft  (←)",
                    "\\begin{flushleft}\n",
                    "\n\\end{flushleft}",
                ),
                env(
                    "flushright  (→)",
                    "\\begin{flushright}\n",
                    "\n\\end{flushright}",
                ),
                Entry::Sep,
                env("figure", "\\begin{figure}[htbp]\n", "\n\\end{figure}"),
                env("table", "\\begin{table}[htbp]\n", "\n\\end{table}"),
                env(
                    "minipage",
                    "\\begin{minipage}{0.5\\linewidth}\n",
                    "\n\\end{minipage}",
                ),
                env("multicols", "\\begin{multicols}{2}\n", "\n\\end{multicols}"),
                Entry::Sep,
                env("framed", "\\begin{framed}\n", "\n\\end{framed}"),
                env("verbatim", "\\begin{verbatim}\n", "\n\\end{verbatim}"),
                env("itemize", "\\begin{itemize}\n  \\item ", "\n\\end{itemize}"),
                env(
                    "enumerate",
                    "\\begin{enumerate}\n  \\item ",
                    "\n\\end{enumerate}",
                ),
            ],
        },
        Tool::Sep,
        wrap("\\label", "\\label{}", "\\label{", "}"),
        wrap("\\ref", "\\ref{}", "\\ref{", "}"),
        wrap(
            "FN",
            "Nota a piè di pagina  \\footnote{}",
            "\\footnote{",
            "}",
        ),
        Tool::Split {
            label: "Cite",
            tip: "Citazione  \\cite{}",
            action: Action::Wrap("\\cite{", "}"),
            items: vec![
                wrap_item("\\cite{}", "\\cite{", "}"),
                wrap_item("\\citet{}", "\\citet{", "}"),
                wrap_item("\\citep{}", "\\citep{", "}"),
                wrap_item("\\nocite{*}", "\\nocite{*}", ""),
                Entry::Sep,
                wrap_item("\\bibliography{}", "\\bibliography{", "}"),
                wrap_item("\\bibliographystyle{}", "\\bibliographystyle{", "}"),
            ],
        },
        Tool::Sep,
        button("Compila", "Compila (F6)", Action::Build),
        button("Anteprima", "Anteprima PDF (F12)", Action::Preview),
        button(
            "SyncTeX",
            "Mostra la posizione nel PDF",
            Action::SyncTexForward,
        ),
    ]
}

/// Colori dei pulsanti piatti, coerenti con la menubar.
fn hover_fill(dark: bool) -> Color {
    if dark {
        Color::from_rgba8(0x30, 0x8c, 0xc6, 0.30)
    } else {
        Color::from_rgba8(0x30, 0x8c, 0xc6, 0.18)
    }
}

fn hover_border() -> Color {
    Color::from_rgb8(0x30, 0x8c, 0xc6)
}

/// Pulsante piatto: bordo e fondo appaiono solo al passaggio del mouse.
#[allow(clippy::too_many_arguments)]
fn flat<'a>(
    content: Element<'a, Msg>,
    id: u16,
    hovered: bool,
    dark: bool,
    height: f32,
    on_press: Msg,
    tip: &'static str,
    c: Chrome,
) -> Element<'a, Msg> {
    let face = container(content)
        .height(Length::Fixed(height - 6.0))
        .center_y(Length::Fixed(height - 6.0))
        .padding(Padding::from([0.0, PAD_X]))
        .style(move |_| container::Style {
            // Pulsanti strumento con bordo permanente (stile Qt upstream):
            // senza hoverlo il bordo è tenue, con hover si evidenzia.
            background: Some(Background::Color(if hovered {
                hover_fill(dark)
            } else {
                c.panel
            })),
            border: Border {
                color: if hovered { hover_border() } else { c.border },
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        });
    let area = mouse_area(face)
        .on_press(on_press)
        .on_enter(Msg::ToolHover(id))
        .on_exit(Msg::ToolLeave(id));
    if tip.is_empty() {
        return area.into();
    }
    tooltip(
        area,
        container(text(tip).size(12).color(c.text))
            .padding(Padding::from([3.0, 7.0]))
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel)),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            }),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}

fn separator<'a>(c: Chrome, height: f32) -> Element<'a, Msg> {
    container(
        container(
            Space::new()
                .width(Length::Fixed(1.0))
                .height(Length::Fixed(height - 12.0)),
        )
        .style(move |_| container::Style {
            background: Some(Background::Color(c.border)),
            ..Default::default()
        }),
    )
    .width(Length::Fixed(SEP_W))
    .height(Length::Fixed(height))
    .center_x(Length::Fixed(SEP_W))
    .center_y(Length::Fixed(height))
    .into()
}

fn bar_container<'a>(content: Element<'a, Msg>, c: Chrome, height: f32) -> Element<'a, Msg> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .padding(Padding::from([0.0, 4.0]))
        .center_y(Length::Fixed(height))
        .style(move |_| container::Style {
            background: Some(Background::Color(c.bar)),
            border: Border {
                color: c.border,
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Linea di 1 px sotto una barra, come il bordo inferiore di Qt.
pub(crate) fn hairline<'a>(c: Chrome) -> Element<'a, Msg> {
    container(Space::new().height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(c.border)),
            ..Default::default()
        })
        .into()
}

/// Barra principale, con i gruppi di NotePadPQ.
pub(crate) fn toolbar_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let selected = state.settings.toolbar_items();
    let mut bar = row![].spacing(1).align_y(iced::alignment::Vertical::Center);
    let mut current_group: Option<&'static str> = None;
    for (index, item) in toolbar_items()
        .into_iter()
        .filter(|item| selected.iter().any(|key| key == item.key))
        .enumerate()
    {
        if current_group.is_some_and(|group| group != item.group) {
            bar = bar.push(separator(c, TOOLBAR_H));
        }
        current_group = Some(item.group);
        let id = u16::try_from(index).unwrap_or(u16::MAX);
        let content: Element<'_, Msg> = match state.icon_set().get(item.icon) {
            Some(handle) => image(handle.clone())
                .width(Length::Fixed(18.0))
                .height(Length::Fixed(18.0))
                .into(),
            None => text(item.label).size(12).color(c.text).into(),
        };
        bar = bar.push(flat(
            content,
            id,
            state.tool_hover == Some(id),
            dark,
            TOOLBAR_H,
            Msg::Activate(item.action),
            item.tip,
            c,
        ));
    }
    if state.settings.quick_search() {
        if current_group.is_some() {
            bar = bar.push(separator(c, TOOLBAR_H));
        }
        bar = bar.push(quick_search_bar(state, 80));
    }
    bar_container(bar.into(), c, TOOLBAR_H)
}

/// Campo della barra di ricerca rapida con i pulsanti occorrenza
/// precedente/successiva. Riusa il motore di «Trova» (Invio = successiva).
fn quick_search_bar<'a>(state: &'a State, id: u16) -> Element<'a, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let input = text_input("Cerca… (Invio)", &state.quick_search_query)
        .id(super::QUICK_SEARCH_INPUT)
        .on_input(Msg::QuickSearchInput)
        .on_submit(Msg::QuickSearchSubmit)
        .size(12)
        .padding(3)
        .width(Length::Fixed(210.0));
    let input = mouse_area(input).on_press(Msg::QuickSearchFocus);
    let input = container(input)
        .height(Length::Fixed(TOOLBAR_H - 6.0))
        .center_y(Length::Fixed(TOOLBAR_H - 6.0));
    let previous = flat(
        text("◀").size(10).color(c.text).into(),
        id,
        state.tool_hover == Some(id),
        dark,
        TOOLBAR_H,
        Msg::QuickSearchStep(false),
        "Occorrenza precedente",
        c,
    );
    let next = flat(
        text("▶").size(10).color(c.text).into(),
        id + 1,
        state.tool_hover == Some(id + 1),
        dark,
        TOOLBAR_H,
        Msg::QuickSearchStep(true),
        "Occorrenza successiva",
        c,
    );
    row![input, previous, next]
        .spacing(2)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

fn label_width(label: &str) -> f32 {
    (menu_view::text_width(label, 13.0) + 2.0 * PAD_X).ceil()
}

/// Barra LaTeX/Markdown; `None` se il documento attivo non ne ha una.
pub(crate) fn lang_toolbar_view(state: &State) -> Option<Element<'_, Msg>> {
    if !state.settings.lang_toolbar() {
        return None;
    }
    let mode = state.active_editor()?.highlight_mode();
    let tools = tools(mode);
    if tools.is_empty() {
        return None;
    }
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut bar = row![].spacing(1).align_y(iced::alignment::Vertical::Center);
    // Le ascisse servono ad ancorare i menu a tendina sotto il pulsante.
    let mut x = 4.0;
    let popup_y = lang_toolbar_top(state) + LANG_TOOLBAR_H;
    for (index, tool) in tools.into_iter().enumerate() {
        let id = 100 + 2 * index as u16;
        match tool {
            Tool::Sep => {
                bar = bar.push(separator(c, LANG_TOOLBAR_H));
                x += SEP_W + 1.0;
            }
            Tool::Button { label, tip, action } => {
                let face = text(label).size(13).color(c.text);
                bar = bar.push(flat(
                    face.into(),
                    id,
                    state.tool_hover == Some(id),
                    dark,
                    LANG_TOOLBAR_H,
                    Msg::Activate(action),
                    tip,
                    c,
                ));
                x += label_width(label) + 1.0;
            }
            Tool::Split {
                label, tip, action, ..
            } => {
                let face = text(label).size(13).color(c.text);
                bar = bar.push(flat(
                    face.into(),
                    id,
                    state.tool_hover == Some(id),
                    dark,
                    LANG_TOOLBAR_H,
                    Msg::Activate(action),
                    tip,
                    c,
                ));
                let arrow_x = x;
                x += label_width(label) + 1.0;
                let arrow = text("▾").size(11).color(c.text_dim);
                bar = bar.push(flat(
                    arrow.into(),
                    id + 1,
                    state.tool_hover == Some(id + 1),
                    dark,
                    LANG_TOOLBAR_H,
                    Msg::OpenPopup {
                        tool: index,
                        x: arrow_x,
                        y: popup_y,
                    },
                    "",
                    c,
                ));
                x += label_width("▾") + 1.0;
            }
        }
    }
    Some(bar_container(bar.into(), c, LANG_TOOLBAR_H))
}

/// Ordinata della barra LaTeX/Markdown (sotto menubar e barra principale).
pub(crate) fn lang_toolbar_top(state: &State) -> f32 {
    let mut y = MENU_TOP + 1.0;
    if state.settings.toolbar() {
        y += TOOLBAR_H + 1.0;
    }
    y
}

/// Voci del menu a tendina dello strumento `tool` per il documento attivo.
pub(crate) fn popup_items(state: &State, tool: usize) -> Option<Vec<Entry>> {
    let mode = state.active_editor()?.highlight_mode();
    match tools(mode).into_iter().nth(tool)? {
        Tool::Split { items, .. } => Some(items),
        _ => None,
    }
}

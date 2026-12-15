//! Barre degli strumenti: principale e LaTeX/Markdown.
//!
//! Ricalcano upstream (`ui/language_toolbar.py`): pulsanti piatti in stile
//! Qt che si evidenziano al passaggio del mouse, gruppi divisi da separatori
//! verticali, pulsanti "split" (azione + freccia ▾ con menu a tendina). La
//! barra di formattazione compare solo per documenti LaTeX e Markdown.

use iced::widget::{mouse_area, row, text_input, tooltip};

use super::*;
use crate::icons;
use crate::langbar::{self, BarCmd, Snippet, TableOp};
use crate::menu::{Markup, action_item};

/// Altezza della barra principale e di quella LaTeX/Markdown.
pub(crate) const TOOLBAR_H: f32 = 34.0;
pub(crate) const LANG_TOOLBAR_H: f32 = 30.0;
const PAD_X: f32 = 7.0;
const SEP_W: f32 = 9.0;
/// Icone della barra principale: 20 px come i QToolButton di upstream.
const MAIN_ICON: f32 = 20.0;

/// Pulsante configurabile della barra principale.
pub(crate) struct ToolItem {
    pub key: &'static str,
    pub label: &'static str,
    pub action: Action,
}

/// Pulsanti disponibili nella barra principale, nell'ordine canonico.
pub(crate) fn toolbar_items() -> Vec<ToolItem> {
    vec![
        ToolItem {
            key: "new",
            label: "Nuovo",
            action: Action::New,
        },
        ToolItem {
            key: "open",
            label: "Apri",
            action: Action::Open,
        },
        ToolItem {
            key: "save",
            label: "Salva",
            action: Action::Save,
        },
        ToolItem {
            key: "save_all",
            label: "Tutti",
            action: Action::SaveAll,
        },
        ToolItem {
            key: "find",
            label: "Trova",
            action: Action::Find,
        },
        ToolItem {
            key: "replace",
            label: "Sostituisci",
            action: Action::Replace,
        },
        ToolItem {
            key: "undo",
            label: "Annulla",
            action: Action::Undo,
        },
        ToolItem {
            key: "redo",
            label: "Ripeti",
            action: Action::Redo,
        },
        ToolItem {
            key: "build",
            label: "Compila",
            action: Action::Build,
        },
        ToolItem {
            key: "run",
            label: "Esegui",
            action: Action::Run,
        },
        ToolItem {
            key: "preview",
            label: "Anteprima",
            action: Action::Preview,
        },
        // Catalogo esteso per il dialogo Personalizza (upstream: tutte le
        // azioni registrate; qui le statiche principali — i comandi con
        // payload dinamici restano raggiungibili da menu/palette).
        ToolItem {
            key: "cut",
            label: "Taglia",
            action: Action::Cut,
        },
        ToolItem {
            key: "copy",
            label: "Copia",
            action: Action::Copy,
        },
        ToolItem {
            key: "paste",
            label: "Incolla",
            action: Action::Paste,
        },
        ToolItem {
            key: "save_as",
            label: "Salva con nome",
            action: Action::SaveAs,
        },
        ToolItem {
            key: "close",
            label: "Chiudi",
            action: Action::Close,
        },
        ToolItem {
            key: "print",
            label: "Stampa",
            action: Action::Print,
        },
        ToolItem {
            key: "preferences",
            label: "Preferenze",
            action: Action::Preferences,
        },
        ToolItem {
            key: "find_next",
            label: "Trova successivo",
            action: Action::FindNext,
        },
        ToolItem {
            key: "find_previous",
            label: "Trova precedente",
            action: Action::FindPrevious,
        },
        ToolItem {
            key: "goto_line",
            label: "Vai alla riga",
            action: Action::GotoLine,
        },
        ToolItem {
            key: "zoom_in",
            label: "Aumenta zoom",
            action: Action::ZoomIn,
        },
        ToolItem {
            key: "zoom_out",
            label: "Riduci zoom",
            action: Action::ZoomOut,
        },
        ToolItem {
            key: "focus_mode",
            label: "Focus",
            action: Action::ToggleFocusMode,
        },
        ToolItem {
            key: "outline_panel",
            label: "Struttura",
            action: Action::LeftPanel(1),
        },
        ToolItem {
            key: "project_panel",
            label: "Progetto",
            action: Action::ToggleProjectManager,
        },
    ]
}

/// Elenco predefinito dei pulsanti della barra principale: quello upstream
/// (`customize_toolbar_dialog.DEFAULT_TOOLBAR`), separatori `"|"` inclusi.
pub(crate) fn default_toolbar_items() -> Vec<String> {
    [
        "new", "open", "save", "save_all", "|", "find", "replace", "|", "undo", "redo", "|",
        "build", "run",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

/// Elemento della barra LaTeX/Markdown.
pub(crate) enum Tool {
    Button {
        face: Face,
        tip: &'static str,
        action: Action,
        checked: bool,
    },
    /// Azione principale + freccia che apre `items`.
    Split {
        face: Face,
        tip: &'static str,
        action: Action,
        items: Vec<Entry>,
    },
    Sep,
}

/// Faccia di un pulsante: icona lucide (le stesse dell'upstream) o testo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Face {
    Icon(&'static str),
    Text(String),
}

/// Scelte correnti mostrate dai pulsanti split.
pub(crate) struct BarState {
    pub section: usize,
    pub size: usize,
    pub env: String,
    pub outline: bool,
}

impl Default for BarState {
    fn default() -> Self {
        Self {
            section: langbar::DEFAULT_SECTION,
            size: langbar::DEFAULT_SIZE,
            env: "center".to_string(),
            outline: false,
        }
    }
}

fn button(icon: &'static str, tip: &'static str, action: Action) -> Tool {
    Tool::Button {
        face: Face::Icon(icon),
        tip,
        action,
        checked: false,
    }
}

/// Pulsante con l'icona già assegnata all'azione.
fn shared(tip: &'static str, action: Action) -> Tool {
    let icon = icons::for_action(&action).unwrap_or("puzzle");
    button(icon, tip, action)
}

fn bar(icon: &'static str, tip: &'static str, command: BarCmd) -> Tool {
    button(icon, tip, Action::Bar(command))
}

fn insert(icon: &'static str, tip: &'static str, snippet: Snippet) -> Tool {
    bar(icon, tip, BarCmd::Do(snippet))
}

fn item(label: &str, command: BarCmd) -> Entry {
    action_item(label, Action::Bar(command))
}

fn choice(label: &str, snippet: Snippet) -> Entry {
    item(label, BarCmd::Do(snippet))
}

/// Menu «Tabella»: inserimento e modifica di righe e colonne.
fn table_menu(first: &str, command: BarCmd) -> Vec<Entry> {
    let op = |label: &str, op| item(label, BarCmd::Table(op));
    vec![
        item(first, command),
        Entry::Sep,
        op("Riga sopra", TableOp::RowAbove),
        op("Riga sotto", TableOp::RowBelow),
        op("Colonna sinistra", TableOp::ColumnLeft),
        op("Colonna destra", TableOp::ColumnRight),
        Entry::Sep,
        op("Elimina riga", TableOp::DeleteRow),
        op("Elimina colonna", TableOp::DeleteColumn),
    ]
}

/// Coda comune: anteprima, struttura, conteggio parole.
fn tail(state: &BarState) -> [Tool; 4] {
    [
        Tool::Sep,
        shared("Mostra/Nascondi anteprima (F12)", Action::Preview),
        Tool::Button {
            face: Face::Icon("list-tree"),
            tip: "Struttura",
            action: Action::LeftPanel(1),
            checked: state.outline,
        },
        shared("Conteggio parole", Action::WordCount),
    ]
}

/// Strumenti per il linguaggio del documento; vuoto se non serve una barra.
pub(crate) fn tools(mode: HighlightMode, state: &BarState) -> Vec<Tool> {
    let mut tools = match mode {
        HighlightMode::Latex => latex_tools(state),
        HighlightMode::Markdown => markdown_tools(),
        _ => return Vec::new(),
    };
    tools.extend(tail(state));
    tools
}

fn markdown_tools() -> Vec<Tool> {
    let markup = |tip, style| shared(tip, Action::Markup(style));
    let mut mermaid: Vec<Entry> = langbar::MERMAID
        .iter()
        .enumerate()
        .map(|(index, (label, _))| choice(label, Snippet::Mermaid(index)))
        .collect();
    mermaid.push(Entry::Sep);
    mermaid.push(item("Valida diagrammi Mermaid", BarCmd::MermaidValidate));
    vec![
        insert("heading-1", "Titolo 1", Snippet::Heading(1)),
        insert("heading-2", "Titolo 2", Snippet::Heading(2)),
        insert("heading-3", "Titolo 3", Snippet::Heading(3)),
        Tool::Sep,
        markup("Grassetto (Ctrl+B)", Markup::Bold),
        markup("Corsivo (Ctrl+I)", Markup::Italic),
        insert("underline", "Sottolineato", Snippet::Underline),
        markup("Barrato (Ctrl+Shift+X)", Markup::Strike),
        Tool::Sep,
        insert("quote", "Citazione", Snippet::Quote),
        insert("code", "Codice inline", Snippet::Code),
        insert("code-2", "Blocco di codice", Snippet::CodeBlock),
        Tool::Sep,
        insert("list", "Lista puntata", Snippet::BulletList),
        insert("list-ordered", "Lista numerata", Snippet::OrderedList),
        insert("list-checks", "Lista attività", Snippet::TaskList),
        insert("separator-horizontal", "Linea orizzontale", Snippet::Rule),
        Tool::Sep,
        Tool::Split {
            face: Face::Icon("table-2"),
            tip: "Tabella",
            action: Action::Bar(BarCmd::TableGrid),
            items: table_menu("Inserisci tabella…", BarCmd::TableGrid),
        },
        bar("link", "Link  Ctrl+Shift+K", BarCmd::AskLink),
        bar("image", "Immagine", BarCmd::AskMarkdownImage),
        Tool::Sep,
        button(
            "list-tree",
            "Inserisci/aggiorna indice Markdown",
            Action::MarkdownToc,
        ),
        Tool::Split {
            face: Face::Icon("git-branch"),
            tip: "Inserisci diagramma Mermaid",
            action: Action::Bar(BarCmd::Do(Snippet::Mermaid(0))),
            items: mermaid,
        },
        button("link", "Inserisci wikilink", Action::MarkdownWikilink),
        shared("Mostra backlink Markdown", Action::MarkdownBacklinks),
        Tool::Sep,
        insert("align-left", "Allinea a sinistra", Snippet::Align("left")),
        insert("align-center", "Centra", Snippet::Align("center")),
        insert("align-right", "Allinea a destra", Snippet::Align("right")),
        Tool::Sep,
        shared("Allinea tabella (Alt+T)", Action::AlignTable),
        Tool::Sep,
        bar("file-pdf", "Esporta come PDF", BarCmd::ExportPdf),
        bar("file-code", "Esporta come HTML", BarCmd::ExportHtml),
    ]
}

fn latex_tools(state: &BarState) -> Vec<Tool> {
    let sections = langbar::SECTIONS
        .iter()
        .enumerate()
        .map(|(index, (label, _))| choice(label, Snippet::Section(index)))
        .collect();
    let sizes = langbar::FONT_SIZES
        .iter()
        .enumerate()
        .map(|(index, (label, _))| choice(label, Snippet::FontSize(index)))
        .collect();
    let env = |label: &str, name: &str| choice(label, Snippet::Env(name.to_string()));
    let markup = |tip, style| shared(tip, Action::Markup(style));
    vec![
        Tool::Split {
            face: Face::Text(langbar::SECTIONS[state.section].0.to_string()),
            tip: "Struttura sezione",
            action: Action::Bar(BarCmd::Do(Snippet::Section(state.section))),
            items: sections,
        },
        Tool::Split {
            face: Face::Text(langbar::FONT_SIZES[state.size].0.to_string()),
            tip: "Dimensione testo",
            action: Action::Bar(BarCmd::Do(Snippet::FontSize(state.size))),
            items: sizes,
        },
        Tool::Sep,
        markup("Grassetto (Ctrl+B)", Markup::Bold),
        markup("Corsivo (Ctrl+I)", Markup::Italic),
        markup("Barrato (Ctrl+Shift+X)", Markup::Strike),
        Tool::Sep,
        Tool::Split {
            face: Face::Icon("sigma"),
            tip: "Matematica inline  $…$",
            action: Action::Bar(BarCmd::Do(Snippet::InlineMath)),
            items: vec![
                choice("$…$  (inline)", Snippet::InlineMath),
                choice("\\[…\\]  (blocco)", Snippet::DisplayMath),
                Entry::Sep,
                env("\\begin{equation}", "equation"),
                env("\\begin{align}", "align"),
                env("\\begin{gather}", "gather"),
            ],
        },
        Tool::Sep,
        bar("image", "Inserisci immagine", BarCmd::AskLatexImage),
        Tool::Split {
            face: Face::Icon("table"),
            tip: "Tabella",
            action: Action::Bar(BarCmd::TableRapid),
            items: table_menu("Tabella rapida…", BarCmd::TableRapid),
        },
        shared("Allinea tabella (Alt+T)", Action::AlignTable),
        Tool::Sep,
        Tool::Split {
            face: Face::Text("Ambiente".to_string()),
            tip: "Avvolgi in ambiente",
            action: Action::Bar(BarCmd::Do(Snippet::Env(state.env.clone()))),
            items: vec![
                env("center  (↔)", "center"),
                env("flushleft  (←)", "flushleft"),
                env("flushright  (→)", "flushright"),
                Entry::Sep,
                env("figure", "figure"),
                env("table", "table"),
                env("minipage", "minipage"),
                env("multicols", "multicols"),
                Entry::Sep,
                env("framed", "framed"),
                env("verbatim", "verbatim"),
                Entry::Sep,
                item("Personalizzato…", BarCmd::AskEnv),
            ],
        },
        Tool::Sep,
        bar("bookmark", "\\label{}", BarCmd::AskLabel),
        bar("link", "\\ref{}", BarCmd::AskRef),
        insert(
            "type",
            "Nota a piè di pagina  \\footnote{}",
            Snippet::Footnote,
        ),
        Tool::Split {
            face: Face::Text("Cita / Bib".to_string()),
            tip: "Cita / Bib",
            action: Action::Bar(BarCmd::AskCite("\\cite")),
            items: vec![
                item("\\cite{}", BarCmd::AskCite("\\cite")),
                item("\\citet{}", BarCmd::AskCite("\\citet")),
                item("\\citep{}", BarCmd::AskCite("\\citep")),
                choice("\\nocite{*}", Snippet::NociteAll),
                item("\\bibliography{}", BarCmd::AskBibliography),
                item("\\bibliographystyle{}", BarCmd::AskBibStyle),
            ],
        },
        Tool::Sep,
        shared("Compila (F6)", Action::Build),
        shared("Esegui (F5)", Action::Run),
        shared("Interrompi", Action::StopBuild),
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

/// Pulsante della barra principale: piatto come i QToolButton di
/// upstream, bordo e fondo solo al passaggio del mouse.
#[allow(clippy::too_many_arguments)]
fn main_tool<'a>(
    content: Element<'a, Msg>,
    id: u16,
    hovered: bool,
    dark: bool,
    on_press: Option<Msg>,
    tip: &str,
    c: Chrome,
) -> Element<'a, Msg> {
    let face = container(content)
        .width(Length::Fixed(TOOLBAR_H - 6.0))
        .height(Length::Fixed(TOOLBAR_H - 6.0))
        .center_x(Length::Fixed(TOOLBAR_H - 6.0))
        .center_y(Length::Fixed(TOOLBAR_H - 6.0))
        .style(move |_| container::Style {
            background: hovered.then(|| Background::Color(hover_fill(dark))),
            border: Border {
                color: if hovered {
                    hover_border()
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        });
    let mut area = mouse_area(face);
    if let Some(message) = on_press {
        area = area.on_press(message);
    }
    let area = area
        .on_enter(Msg::ToolHover(id))
        .on_exit(Msg::ToolLeave(id));
    if tip.is_empty() {
        return area.into();
    }
    tooltip(
        area,
        crate::menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4)
    .into()
}

/// Pulsante della barra del linguaggio: incorniciato come upstream.
#[allow(clippy::too_many_arguments)]
fn flat<'a>(
    content: Element<'a, Msg>,
    id: u16,
    hovered: bool,
    dark: bool,
    height: f32,
    on_press: Msg,
    tip: &str,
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
        crate::menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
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

/// Barra principale, con i gruppi dell'upstream.
pub(crate) fn toolbar_view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    // Ordine e separatori come salvati (`"|"` in lista = separatore);
    // le chiavi sconosciute (import upstream) sono ignorate.
    // Catalogo e suggerimenti dal registro (A-05): niente più ricostruzione
    // a ogni ridisegno, e la scorciatoia è quella effettiva.
    let registry = state.registry();
    let catalog = registry.toolbar();
    let mut bar = row![].spacing(1).align_y(iced::alignment::Vertical::Center);
    let mut shown_any = false;
    let mut last_was_separator = true;
    let mut index = 0usize;
    for key in state.settings.toolbar_items() {
        if key == "|" {
            if shown_any && !last_was_separator {
                bar = bar.push(separator(c, TOOLBAR_H));
                last_was_separator = true;
            }
            continue;
        }
        let Some(item) = catalog.iter().find(|candidate| candidate.key == key) else {
            continue;
        };
        let id = u16::try_from(index).unwrap_or(u16::MAX);
        index += 1;
        shown_any = true;
        last_was_separator = false;
        // Un comando che il menu mostra disabilitato lo è anche qui, come
        // le `QAction` condivise dell'upstream.
        let enabled = registry.enabled(&item.action);
        let ink = if enabled { c.text } else { c.text_dim };
        let content: Element<'_, Msg> = icons::for_action(&item.action)
            .and_then(|name| icons::view(name, MAIN_ICON, ink))
            .unwrap_or_else(|| text(item.label.clone()).size(12).color(ink).into());
        bar = bar.push(main_tool(
            content,
            id,
            enabled && state.tool_hover == Some(id),
            dark,
            enabled.then(|| Msg::Activate(item.action.clone())),
            &item.tip,
            c,
        ));
    }
    if state.settings.quick_search() {
        if shown_any {
            bar = bar.push(separator(c, TOOLBAR_H));
        }
        bar = bar.push(quick_search_bar(state, 80));
    }
    // Click destro sulla barra: come upstream, «Personalizza…» e la barra
    // di ricerca rapida (con la spunta).
    mouse_area(bar_container(bar.into(), c, TOOLBAR_H))
        .on_right_press(Msg::ToolbarContextMenu)
        .into()
}

/// Campo della barra di ricerca rapida con i pulsanti occorrenza
/// precedente/successiva. È la stessa barra incrementale: mostra la sua
/// query e clic/pulsanti la aprono (Ctrl+F, F3/Shift+F3 la scorrono).
fn quick_search_bar<'a>(state: &'a State, id: u16) -> Element<'a, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let query = state
        .incremental
        .as_ref()
        .map_or("", |bar| bar.query.as_str());
    let input = text_input("Cerca… (Ctrl+F)", query)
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
        "Occorrenza precedente (Shift+F3)",
        c,
    );
    let next = flat(
        text("▶").size(10).color(c.text).into(),
        id + 1,
        state.tool_hover == Some(id + 1),
        dark,
        TOOLBAR_H,
        Msg::QuickSearchStep(true),
        "Occorrenza successiva (F3)",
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

/// Disegna la faccia di un pulsante e ne restituisce la larghezza, che serve
/// ad ancorare il menu dei pulsanti split.
fn tool_face<'a>(c: Chrome, face: &Face) -> (Element<'a, Msg>, f32) {
    let label = match face {
        Face::Icon(name) => match icons::view(name, 20.0, c.text) {
            Some(icon) => return (icon, 20.0 + 2.0 * PAD_X),
            None => (*name).to_string(),
        },
        Face::Text(label) => label.clone(),
    };
    let width = label_width(&label);
    (
        text(label)
            .size(13)
            .font(iced::Font {
                weight: iced::font::Weight::Medium,
                ..Default::default()
            })
            .color(c.text)
            .into(),
        width,
    )
}

/// Scelte correnti dei pulsanti della barra.
fn bar_state(state: &State) -> BarState {
    BarState {
        section: state.bar_section,
        size: state.bar_size,
        env: state.bar_env.clone(),
        outline: state.panels.dock_open(1),
    }
}

/// Barra LaTeX/Markdown; `None` se il documento attivo non ne ha una.
pub(crate) fn lang_toolbar_view(state: &State) -> Option<Element<'_, Msg>> {
    if !state.settings.lang_toolbar() {
        return None;
    }
    let mode = state.active_editor()?.highlight_mode();
    let tools = tools(mode, &bar_state(state));
    if tools.is_empty() {
        return None;
    }
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut bar = row![].spacing(1).align_y(iced::alignment::Vertical::Center);
    // Le ascisse servono ad ancorare i menu a tendina sotto il pulsante.
    let mut x = 4.0;
    let popup_y = lang_toolbar_top(state) + LANG_TOOLBAR_H;
    let registry = state.registry();
    for (index, tool) in tools.into_iter().enumerate() {
        let id = 100 + 2 * index as u16;
        let (face, tip, action, checked, split) = match tool {
            Tool::Sep => {
                bar = bar.push(separator(c, LANG_TOOLBAR_H));
                x += SEP_W + 1.0;
                continue;
            }
            Tool::Button {
                face,
                tip,
                action,
                checked,
            } => (face, tip, action, checked, false),
            Tool::Split {
                face, tip, action, ..
            } => (face, tip, action, false, true),
        };
        let (face, face_width) = tool_face(c, &face);
        // Suggerimento tradotto e scorciatoia effettiva dal registro (A-05).
        let tip = registry.with_shortcut(&crate::i18n::tr(tip), &action);
        bar = bar.push(flat(
            face,
            id,
            checked || state.tool_hover == Some(id),
            dark,
            LANG_TOOLBAR_H,
            Msg::Activate(action),
            // Con un dialogo aperto il suggerimento gli finirebbe sopra.
            if state.dialog_open() { "" } else { &tip },
            c,
        ));
        let arrow_x = x;
        x += face_width + 1.0;
        if split {
            let arrow = text("▾")
                .size(13)
                .font(iced::Font {
                    weight: iced::font::Weight::Bold,
                    ..Default::default()
                })
                .color(c.text_dim);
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

/// Altezza delle fasce sopra l'area dell'editor: menubar, barra principale,
/// barra del linguaggio e striscia delle schede. Le zone di drop della vista
/// divisa partono da qui: coperte le schede, ogni trascinamento di tab
/// apriva lo split invece di riordinare.
pub(crate) fn editor_top(state: &State) -> f32 {
    let mut y = MENU_TOP + 1.0;
    if state.settings.toolbar() && !state.focus_mode {
        y += TOOLBAR_H + 1.0;
    }
    if !state.focus_mode && lang_toolbar_view(state).is_some() {
        y += LANG_TOOLBAR_H + 1.0;
    }
    y + 34.0
}

/// Voci del menu a tendina dello strumento `tool` per il documento attivo.
pub(crate) fn popup_items(state: &State, tool: usize) -> Option<Vec<Entry>> {
    let mode = state.active_editor()?.highlight_mode();
    match tools(mode, &bar_state(state)).into_iter().nth(tool)? {
        Tool::Split { items, .. } => Some(items),
        _ => None,
    }
}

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
        shared(
            "Mostra o nasconde il pannello di anteprima del documento (PDF per LaTeX, rendering per Markdown) accanto all'editor. Utile per controllare il risultato mentre scrivi, senza compilare a ogni modifica.",
            Action::Preview,
        ),
        Tool::Button {
            face: Face::Icon("list-tree"),
            tip: "Mostra o nasconde il pannello Struttura con le sezioni del documento. Utile per orientarsi e saltare da una sezione all'altra nei testi lunghi, o per vedere a colpo d'occhio l'organizzazione.",
            action: Action::LeftPanel(1),
            checked: state.outline,
        },
        shared(
            "Apre il conteggio di parole, caratteri e righe del documento corrente. Utile per rispettare un limite di lunghezza o per seguire un obiettivo di scrittura.",
            Action::WordCount,
        ),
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
        insert(
            "heading-1",
            "Imposta la riga corrente come titolo principale di livello 1 (`#`). Applicato di nuovo sullo stesso titolo, lo rimuove. Utile per il titolo del documento.",
            Snippet::Heading(1),
        ),
        insert(
            "heading-2",
            "Imposta la riga corrente come titolo di livello 2 (`##`). Applicato di nuovo sullo stesso titolo, lo rimuove. Utile per le sezioni principali.",
            Snippet::Heading(2),
        ),
        insert(
            "heading-3",
            "Imposta la riga corrente come titolo di livello 3 (`###`). Applicato di nuovo sullo stesso titolo, lo rimuove. Utile per le sottosezioni.",
            Snippet::Heading(3),
        ),
        Tool::Sep,
        markup(
            "Avvolge la selezione nel grassetto Markdown (`**…**`). Utile per dare enfasi a un termine senza cambiare riga.",
            Markup::Bold,
        ),
        markup(
            "Avvolge la selezione nel corsivo Markdown (`*…*`). Utile per titoli, forestierismi ed enfasi leggere.",
            Markup::Italic,
        ),
        insert(
            "underline",
            "Avvolge la selezione nei tag `<u>…</u>`, che il rendering HTML mostra sottolineata. Utile per marcare un passaggio da rivedere, senza usare il grassetto.",
            Snippet::Underline,
        ),
        markup(
            "Avvolge la selezione nel barrato Markdown (`~~…~~`). Utile per segnalare testo superato in una bozza, senza cancellarlo subito.",
            Markup::Strike,
        ),
        Tool::Sep,
        insert(
            "quote",
            "Aggiunge `> ` all'inizio di ogni riga selezionata, trasformandola in citazione. Utile per riportare un passaggio di un altro testo.",
            Snippet::Quote,
        ),
        insert(
            "code",
            "Avvolge la selezione nei backtick del codice inline (`` `…` ``). Utile per nomi di comandi, file o valori letterali dentro una frase.",
            Snippet::Code,
        ),
        insert(
            "code-2",
            "Racchiude la selezione in un blocco di codice Markdown con triple backtick. Utile per esempi di codice su più righe, da mostrare a parte.",
            Snippet::CodeBlock,
        ),
        Tool::Sep,
        insert(
            "list",
            "Aggiunge `- ` a ogni riga selezionata: elenco puntato Markdown. Utile per elenchi senza un ordine preciso.",
            Snippet::BulletList,
        ),
        insert(
            "list-ordered",
            "Numera le righe selezionate (`1.`, `2.`, …) come elenco ordinato. Utile per passi in sequenza o procedure.",
            Snippet::OrderedList,
        ),
        insert(
            "list-checks",
            "Trasforma le righe selezionate in attività (`- [ ]`), spuntabili in anteprima. Utile per liste di cose da fare dentro il documento.",
            Snippet::TaskList,
        ),
        insert(
            "separator-horizontal",
            "Inserisce una linea orizzontale (`---`) sotto la riga corrente, per separare visivamente le parti del documento.",
            Snippet::Rule,
        ),
        Tool::Sep,
        Tool::Split {
            face: Face::Icon("table-2"),
            tip: "Chiede righe e colonne e inserisce una tabella Markdown vuota al cursore. La freccia ▾ aggiunge o elimina righe e colonne della tabella in cui ti trovi. Utile per tabelle di dati senza scriverle a mano.",
            action: Action::Bar(BarCmd::TableGrid),
            items: table_menu("Inserisci tabella…", BarCmd::TableGrid),
        },
        bar(
            "link",
            "Chiede URL ed eventuale testo e inserisce un collegamento Markdown `[testo](url)`; se hai selezionato del testo, quello diventa il testo del collegamento. Utile per rimandare a pagine o file. (Ctrl+Shift+K)",
            BarCmd::AskLink,
        ),
        bar(
            "image",
            "Apre il selettore di file e inserisce l'immagine scelta nel documento (sintassi Markdown `![testo](percorso)`). Utile per figure, schemi e screenshot.",
            BarCmd::AskMarkdownImage,
        ),
        Tool::Sep,
        button(
            "list-tree",
            "Inserisce l'indice del documento nel punto del cursore, oppure aggiorna quello esistente con i titoli correnti. Utile dopo aver aggiunto o rinominato sezioni.",
            Action::MarkdownToc,
        ),
        Tool::Split {
            face: Face::Icon("git-branch"),
            tip: "Inserisce un blocco ```mermaid già impostato con il modello corrente (predefinito: flowchart); basta sostituire nodi ed etichette di esempio. La freccia ▾ offre gli altri tipi di diagramma e la validazione della sintassi.",
            action: Action::Bar(BarCmd::Do(Snippet::Mermaid(0))),
            items: mermaid,
        },
        button(
            "link",
            "Apre il selettore di file e inserisce un wikilink verso il documento scelto. Utile per collegare tra loro note e pagine della stessa raccolta.",
            Action::MarkdownWikilink,
        ),
        shared(
            "Cerca nella cartella del documento le pagine Markdown che contengono un collegamento a questa nota e le mostra (backlink). Utile per scoprire chi rimanda qui, senza cercare a mano.",
            Action::MarkdownBacklinks,
        ),
        Tool::Sep,
        insert(
            "align-left",
            "Avvolge la selezione in `<div align=\"left\">…</div>`, per allinearla a sinistra nel rendering HTML. Utile per normalizzare blocchi e immagini.",
            Snippet::Align("left"),
        ),
        insert(
            "align-center",
            "Avvolge la selezione in `<div align=\"center\">…</div>`, per centrarla nel rendering HTML. Utile per titoli, immagini e figure in evidenza.",
            Snippet::Align("center"),
        ),
        insert(
            "align-right",
            "Avvolge la selezione in `<div align=\"right\">…</div>`, per allinearla a destra nel rendering HTML. Utile per note laterali e blocchi secondari.",
            Snippet::Align("right"),
        ),
        Tool::Sep,
        shared(
            "Allinea le colonne della tabella in cui ti trovi, riformattando spazi e separatori. Utile quando le celle sono disallineate e illeggibili.",
            Action::AlignTable,
        ),
        Tool::Sep,
        bar(
            "file-pdf",
            "Esporta il documento corrente in un file PDF scelto con il dialogo di salvataggio. Utile per condividere o stampare una versione definitiva.",
            BarCmd::ExportPdf,
        ),
        bar(
            "file-code",
            "Esporta il documento corrente in un file HTML scelto con il dialogo di salvataggio. Utile per pubblicare la pagina o aprirla nel browser.",
            BarCmd::ExportHtml,
        ),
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
            tip: "Inserisce il comando di sezione corrente (predefinito \\section{…}) al cursore o attorno alla selezione. La freccia ▾ cambia il livello: parte, capitolo, sezione, paragrafo; le varianti con `*` non compaiono in indice. Utile per strutturare il documento.",
            action: Action::Bar(BarCmd::Do(Snippet::Section(state.section))),
            items: sections,
        },
        Tool::Split {
            face: Face::Text(langbar::FONT_SIZES[state.size].0.to_string()),
            tip: "Racchiude la selezione nella dimensione corrente (predefinita \\normalsize), per esempio per ridurla senza cambiare il contenuto. La freccia ▾ sceglie da tiny a Huge. Utile per note, didascalie o titoli locali.",
            action: Action::Bar(BarCmd::Do(Snippet::FontSize(state.size))),
            items: sizes,
        },
        Tool::Sep,
        markup(
            "Avvolge la selezione in \\textbf{…}: grassetto nel PDF. Utile per i termini chiave, senza cambiare riga.",
            Markup::Bold,
        ),
        markup(
            "Avvolge la selezione in \\textit{…}: corsivo nel PDF. Utile per titoli, forestierismi ed enfasi leggere.",
            Markup::Italic,
        ),
        markup(
            "Avvolge la selezione in \\sout{…}: barrato nel PDF (serve il pacchetto sout). Utile per mostrare cancellazioni in una bozza.",
            Markup::Strike,
        ),
        Tool::Sep,
        Tool::Split {
            face: Face::Icon("sigma"),
            tip: "Avvolge la selezione in $…$ per la matematica inline, o inserisce i delimitatori al cursore. La freccia ▾ offre il blocco \\[…\\] e gli ambienti equation, align e gather. Utile per formule dentro il testo.",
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
        bar(
            "image",
            "Apre il dialogo Immagine: scegli il file, le dimensioni ed eventualmente ambiente figure, didascalia ed etichetta, e inserisce \\includegraphics{…} al cursore. Utile per grafici e foto.",
            BarCmd::AskLatexImage,
        ),
        Tool::Split {
            face: Face::Icon("table"),
            tip: "Apre la tabella rapida LaTeX: dichiara colonne, righe e tipo di ambiente (tabular, longtable…) e inserisce la struttura al cursore. La freccia ▾ aggiunge o elimina righe e colonne della tabella in cui ti trovi. Utile per tabelle di dati senza scriverle a mano.",
            action: Action::Bar(BarCmd::TableRapid),
            items: table_menu("Tabella rapida…", BarCmd::TableRapid),
        },
        shared(
            "Allinea le colonne della tabella in cui ti trovi, riformattando spazi e separatori. Utile quando le celle sono disallineate e illeggibili.",
            Action::AlignTable,
        ),
        Tool::Sep,
        Tool::Split {
            face: Face::Text("Ambiente".to_string()),
            tip: "Avvolge la selezione nell'ambiente corrente (predefinito center), inserendo \\begin{…} e \\end{…}; a selezione vuota crea l'ambiente vuoto al cursore. La freccia ▾ sceglie allineamenti, figure, tabelle, minipage, multicols, framed, verbatim o un ambiente personalizzato.",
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
        bar(
            "bookmark",
            "Chiede la chiave e inserisce \\label{chiave} al cursore, dando un nome richiamabile a questa sezione, figura o formula. Utile prima di rimandarvi con un riferimento incrociato.",
            BarCmd::AskLabel,
        ),
        bar(
            "link",
            "Chiede la chiave di un \\label{} esistente e inserisce \\ref{chiave} al cursore, rinviando a quel punto con il numero corretto. Utile per sezioni, figure ed equazioni senza numeri scritti a mano.",
            BarCmd::AskRef,
        ),
        insert(
            "type",
            "Avvolge la selezione in \\footnote{…}, oppure inserisce la nota vuota al cursore. Utile per note a piè di pagina senza interrompere la frase.",
            Snippet::Footnote,
        ),
        Tool::Split {
            face: Face::Text("Cita / Bib".to_string()),
            tip: "Chiede la chiave bibliografica e inserisce \\cite{chiave} al cursore, con la selezione come argomento opzionale se presente. La freccia ▾ offre \\citet, \\citep, \\nocite{*}, \\bibliography{} e lo stile bibliografico. Utile per citare le voci del file .bib.",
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
        shared(
            "Compila il documento corrente con il profilo di build attivo e mostra esito ed eventuali errori nel pannello di build. Utile per generare il PDF e correggere gli errori indicati.",
            Action::Build,
        ),
        shared(
            "Esegue il documento compilato con il comando associato al profilo attivo. Utile soprattutto per script e progetti che non sono solo LaTeX.",
            Action::Run,
        ),
        shared(
            "Ferma la compilazione o l'esecuzione in corso, lasciando subito l'editor libero. Utile quando una build si blocca o hai scelto il profilo sbagliato.",
            Action::StopBuild,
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

/// Testo informativo dei pulsanti statici della barra principale, per
/// chiave del catalogo (`toolbar_items`): che cosa fa il comando e quando
/// è utile. La scorciatoia non sta nel testo: la aggiunge il registro
/// (`with_shortcut`), così segue gli override dell'utente.
fn main_tip_text(key: &str) -> Option<&'static str> {
    Some(match key {
        "new" => {
            "Crea un documento vuoto in una nuova scheda. Utile per iniziare un testo senza chiudere quello corrente."
        }
        "open" => {
            "Apre il dialogo per scegliere un file dal disco e aprirlo in una scheda. Utile per lavorare su un documento esistente."
        }
        "save" => {
            "Salva il documento corrente sovrascrivendo il suo file. Da usare dopo le modifiche, prima di chiudere o di compilare."
        }
        "save_all" => {
            "Salva tutti i documenti aperti che hanno modifiche non salvate. Utile quando hai modificato più file insieme."
        }
        "find" => {
            "Apre la ricerca nel documento corrente per trovare una parola o una frase. Utile per raggiungere subito un passaggio in un testo lungo."
        }
        "replace" => {
            "Apre cerca e sostituisci: trova il testo cercato e lo sostituisce, anche in tutte le occorrenze. Utile per correzioni ripetute in tutto il documento."
        }
        "undo" => {
            "Annulla l'ultima modifica nel documento corrente. Utile subito dopo una cancellazione o un inserimento sbagliato."
        }
        "redo" => {
            "Ripristina l'ultima modifica annullata. Utile se hai annullato per errore e vuoi tornare alla versione precedente."
        }
        "build" => {
            "Compila il documento corrente con il profilo di build attivo e mostra esito ed eventuali errori nel pannello di build. Utile per generare il PDF e correggere gli errori indicati."
        }
        "run" => {
            "Esegue il documento compilato con il comando associato al profilo attivo. Utile soprattutto per script e progetti che non sono solo LaTeX."
        }
        "preview" => {
            "Mostra o nasconde il pannello di anteprima (PDF o rendering Markdown) accanto all'editor. Utile per controllare l'impaginazione mentre scrivi."
        }
        "cut" => {
            "Taglia la selezione negli appunti, rimuovendola dal documento. Utile per spostare un blocco di testo in un altro punto."
        }
        "copy" => {
            "Copia la selezione negli appunti senza rimuoverla dal documento. Utile per riusare lo stesso testo altrove."
        }
        "paste" => {
            "Incolla il contenuto degli appunti al cursore, sostituendo l'eventuale selezione. Utile dopo Taglia o Copia."
        }
        "save_as" => {
            "Salva il documento corrente con un nome o in una cartella diversi, lasciando l'originale invariato. Utile per nuove versioni e copie di lavoro."
        }
        "close" => {
            "Chiude la scheda del documento corrente; se ci sono modifiche non salvate, chiede conferma. Utile per liberare spazio di lavoro."
        }
        "print" => {
            "Invia il documento corrente alla stampa tramite il dialogo di stampa. Utile per la versione cartacea."
        }
        "preferences" => {
            "Apre le preferenze di OxiPad (editor, tema, scorciatoie, plugin). Utile per cambiare il comportamento dell'applicazione."
        }
        "find_next" => {
            "Vai alla prossima occorrenza del testo cercato con Trova. Utile per scorrere tutti i risultati senza riaprire la ricerca."
        }
        "find_previous" => {
            "Vai all'occorrenza precedente del testo cercato con Trova. Utile per tornare ai risultati già superati senza ricominciare la ricerca."
        }
        "goto_line" => {
            "Chiede il numero di riga e sposta il cursore a quella riga. Utile nei documenti lunghi o quando un errore di compilazione indica una riga precisa."
        }
        "zoom_in" => {
            "Aumenta la dimensione del testo nell'editor, solo per la vista. Utile per leggere meglio su schermi piccoli o con testi densi."
        }
        "zoom_out" => {
            "Diminuisce la dimensione del testo nell'editor, solo per la vista. Utile per vedere più righe insieme nei documenti lunghi."
        }
        "focus_mode" => {
            "Mostra o nasconde la modalità Focus, che nasconde barre e pannelli per scrivere senza distrazioni. Utile per concentrarsi sul testo."
        }
        "outline_panel" => {
            "Mostra o nasconde il pannello Struttura con le sezioni del documento. Utile per orientarsi e saltare da una sezione all'altra nei testi lunghi."
        }
        "project_panel" => {
            "Mostra o nasconde il Project Manager del progetto corrente. Utile per gestire file e struttura del progetto."
        }
        _ => return None,
    })
}

/// Tooltip informativo di un pulsante della barra principale: testo
/// statico per i comandi noti, altrimenti il tooltip descrittivo del
/// registro i18n dell'azione; in entrambi i casi la scorciatoia effettiva
/// è quella del registro. Ultimo ripiego: l'etichetta con scorciatoia
/// (`fallback`, cioè `Choice.tip`).
fn toolbar_button_tip(
    lang: &str,
    registry: &crate::registry::Registry,
    key: &str,
    action: &Action,
    fallback: &str,
) -> String {
    if let Some(desc) = main_tip_text(key) {
        return registry.with_shortcut(&crate::i18n::tr(desc), action);
    }
    if let Action::LeftPanel(index) = action
        && let Some(name) = crate::menu::LEFT_TABS.get(*index).copied()
        && !name.is_empty()
    {
        let desc = crate::i18n::tr(format!(
            "Mostra o nasconde il pannello laterale «{name}». Utile per aprire rapidamente questa vista senza passare dai menu."
        ));
        return registry.with_shortcut(&desc, action);
    }
    if let Some(desc) = crate::i18n::tooltip_for_action(lang, action)
        && action.tooltip_key().is_some_and(|tip_key| desc != tip_key)
    {
        return registry.with_shortcut(&desc, action);
    }
    fallback.to_string()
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
    let lang = crate::i18n::effective_language(&state.settings);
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
        let tip = toolbar_button_tip(&lang, &registry, &item.key, &item.action, &item.tip);
        bar = bar.push(main_tool(
            content,
            id,
            enabled && state.tool_hover == Some(id),
            dark,
            enabled.then(|| Msg::Activate(item.action.clone())),
            &tip,
            c,
        ));
    }
    if state.settings.quick_search() || state.incremental.is_some() {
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

/// Barra unica di ricerca rapida/incrementale: campo, contatore, opzioni
/// Case / Regex / Word e pulsanti occorrenza precedente/successiva/chiudi.
/// Ctrl+F la mostra e le dà il fuoco; F3/Shift+F3 scorrono i risultati.
fn quick_search_bar<'a>(state: &'a State, id: u16) -> Element<'a, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let bar = state.incremental.as_ref();
    let query = bar.map_or("", |bar| bar.query.as_str());
    let input = text_input("Cerca… (Ctrl+F)", query)
        .id(super::QUICK_SEARCH_INPUT)
        .on_input(Msg::QuickSearchInput)
        .on_submit(Msg::QuickSearchSubmit)
        .size(12)
        .padding(3)
        .width(Length::Fixed(190.0));
    let input = mouse_area(input).on_press(Msg::QuickSearchFocus);
    let input: Element<'a, Msg> = container(input)
        .height(Length::Fixed(TOOLBAR_H - 6.0))
        .center_y(Length::Fixed(TOOLBAR_H - 6.0))
        .into();
    let input_tip = crate::i18n::tr(
        "Ricerca rapida nel documento corrente: digita qui, o premi Ctrl+F, per cercare mentre scrivi; Invio passa all'occorrenza successiva e i pulsanti ◀ ▶ scorrono i risultati; Esc chiude la ricerca incrementale.",
    );
    let input = tooltip(
        input,
        crate::menu_view::tooltip_box(&input_tip, c.panel_alt, c.border, c.text),
        tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(500))
    .gap(4);
    let (count, wrong, case, regex, word) = if let Some(bar) = bar {
        let count = if bar.invalid {
            "regex ✗".to_string()
        } else if bar.query.is_empty() {
            String::new()
        } else if bar.matches.is_empty() {
            "nessuno".to_string()
        } else {
            format!("{} / {}", bar.current + 1, bar.matches.len())
        };
        let wrong = bar.invalid || (!bar.query.is_empty() && bar.matches.is_empty());
        (count, wrong, bar.case, bar.regex, bar.word)
    } else {
        (String::new(), false, false, false, false)
    };
    let count: Element<'a, Msg> = container(text(count).size(11).width(Length::Fixed(74.0)).color(
        if wrong {
            Color::from_rgb8(0xcc, 0x33, 0x33)
        } else {
            c.text
        },
    ))
    .height(Length::Fixed(TOOLBAR_H))
    .center_y(Length::Fixed(TOOLBAR_H))
    .into();
    let toggle =
        |on: bool, label: &str, message: Msg, tip_text: &str, button_id: u16| -> Element<'a, Msg> {
            flat(
                text(format!("{} {label}", if on { "☑" } else { "☐" }))
                    .size(11)
                    .color(c.text)
                    .into(),
                button_id,
                state.tool_hover == Some(button_id),
                dark,
                TOOLBAR_H,
                message,
                tip_text,
                c,
            )
        };
    let case_button = toggle(
        case,
        "Aa",
        Msg::Incremental(incremental::Edit::Case),
        "Distingue maiuscole e minuscole nel confronto: con l'opzione attiva «Uno» non corrisponde a «uno», e le occorrenze evidenziate si ricalcolano subito.",
        id + 2,
    );
    let regex_button = toggle(
        regex,
        ".*",
        Msg::Incremental(incremental::Edit::Regex),
        "Interpreta il testo come espressione regolare (per esempio «u.o» o «\\d+») invece di cercarlo alla lettera: un pattern non valido è segnalato in rosso accanto al contatore.",
        id + 3,
    );
    let word_button = toggle(
        word,
        "\\b",
        Msg::Incremental(incremental::Edit::Word),
        "Accetta solo parole intere: «uno» trova la parola «uno» ma non le occorrenze dentro «unone» o simili.",
        id + 4,
    );
    let previous_tip = crate::i18n::tr(
        "Vai all'occorrenza precedente del testo cercato nella ricerca rapida. Utile per risalire ai risultati già superati senza ricominciare la ricerca. (Shift+F3)",
    );
    let previous = flat(
        text("◀").size(10).color(c.text).into(),
        id,
        state.tool_hover == Some(id),
        dark,
        TOOLBAR_H,
        Msg::QuickSearchStep(false),
        &previous_tip,
        c,
    );
    let next_tip = crate::i18n::tr(
        "Vai all'occorrenza successiva del testo cercato nella ricerca rapida, come Invio nel campo di ricerca. Utile per scorrere tutti i risultati in avanti. (F3)",
    );
    let next = flat(
        text("▶").size(10).color(c.text).into(),
        id + 1,
        state.tool_hover == Some(id + 1),
        dark,
        TOOLBAR_H,
        Msg::QuickSearchStep(true),
        &next_tip,
        c,
    );
    let close = flat(
        text("✕").size(10).color(c.text).into(),
        id + 5,
        state.tool_hover == Some(id + 5),
        dark,
        TOOLBAR_H,
        Msg::Incremental(incremental::Edit::Close),
        "Nasconde la barra, rimuove le evidenziazioni delle occorrenze e restituisce il focus all'editor, lasciando la selezione sull'ultima occorrenza raggiunta. Scorciatoia: Esc.",
        c,
    );
    row![
        input,
        count,
        case_button,
        regex_button,
        word_button,
        previous,
        next,
        close
    ]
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
            let arrow_tip = if state.dialog_open() {
                String::new()
            } else {
                crate::i18n::tr(
                    "Freccia di espansione: apre l'elenco delle scelte alternative di questo strumento; il pulsante principale applica invece la scelta corrente mostrata a sinistra. Utile per livelli di sezione, dimensioni, ambienti, tabelle e modelli di diagramma.",
                )
                .into_owned()
            };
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
                &arrow_tip,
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

/// Tooltip informativo di una voce dei menu a comparsa delle barre
/// (pulsanti split e menu contestuali generati). Le azioni della barra
/// (`Action::Bar`) non hanno una chiave i18n in `menu::Action::tooltip_key`,
/// quindi `menu_view` ripiega su questo aiuto, che descrive l'effetto
/// reale del comando in base a `BarCmd`/`Snippet`; per i comandi
/// contestuali avvolti in `Action::Context` vale il tooltip dell'azione
/// interna. Le stringhe con segnaposto passano da `tr` come gli altri
/// testi formattati dell'interfaccia.
pub(crate) fn bar_popup_tooltip(lang: &str, label: &str, action: &Action) -> Option<String> {
    use crate::i18n::tr;
    match action {
        Action::Context(crate::context_menu::Cmd::Run(inner)) => {
            crate::i18n::tooltip_for_action(lang, inner)
                .or_else(|| bar_popup_tooltip(lang, label, inner))
        }
        Action::Bar(BarCmd::Table(op)) => Some(match op {
            TableOp::RowAbove => tr("Inserisce una riga vuota sopra la riga della tabella in cui si trova il cursore. Utile per aggiungere una registrazione senza riscrivere la tabella.").into_owned(),
            TableOp::RowBelow => tr("Inserisce una riga vuota sotto la riga della tabella in cui si trova il cursore. Utile per aggiungere una registrazione in fondo a un gruppo di righe.").into_owned(),
            TableOp::ColumnLeft => tr("Inserisce una colonna vuota a sinistra della colonna della tabella in cui si trova il cursore. Utile per aggiungere un campo senza rifare l'intestazione.").into_owned(),
            TableOp::ColumnRight => tr("Inserisce una colonna vuota a destra della colonna della tabella in cui si trova il cursore. Utile per aggiungere un campo in fondo alla tabella.").into_owned(),
            TableOp::DeleteRow => tr("Elimina la riga della tabella in cui si trova il cursore. Utile per togliere una registrazione senza selezionarla a mano.").into_owned(),
            TableOp::DeleteColumn => tr("Elimina la colonna della tabella in cui si trova il cursore. Utile per togliere un campo senza selezionarlo a mano.").into_owned(),
        }),
        Action::Bar(BarCmd::TableGrid) => Some(
            tr("Chiede righe e colonne e inserisce una tabella Markdown vuota al cursore. Utile per tabelle di dati senza scriverle a mano.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::TableRapid) => Some(
            tr("Apre la tabella rapida LaTeX (tipo di ambiente, colonne e righe) e inserisce la struttura al cursore. Utile per tabelle di dati senza scriverle a mano.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::MermaidValidate) => Some(
            tr("Controlla la sintassi di tutti i blocchi Mermaid del documento e segnala quelli non validi o incompleti. Utile prima di compilare o condividere.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::ExportPdf) => Some(
            tr("Esporta il documento corrente in un file PDF scelto con il dialogo di salvataggio. Utile per condividere o stampare una versione definitiva.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::ExportHtml) => Some(
            tr("Esporta il documento corrente in un file HTML scelto con il dialogo di salvataggio. Utile per pubblicare la pagina o aprirla nel browser.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::AskLabel) => Some(
            tr("Chiede la chiave e inserisce \\label{chiave} al cursore, dando un nome richiamabile a questa sezione, figura o formula. Utile prima di rimandarvi con un riferimento incrociato.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::AskRef) => Some(
            tr("Chiede la chiave di un \\label{} esistente e inserisce \\ref{chiave} al cursore, rinviando a quel punto con il numero corretto. Utile per sezioni, figure ed equazioni senza numeri scritti a mano.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::AskCite(command)) => Some(
            tr(format!(
                "Chiede la chiave bibliografica e inserisce `{command}{{chiave}}` al cursore; la selezione diventa l'argomento opzionale tra [], se presente. Utile per citare una voce del file .bib."
            ))
            .into_owned(),
        ),
        Action::Bar(BarCmd::AskBibliography) => Some(
            tr("Chiede il nome del file .bib e inserisce \\bibliography{nome} al cursore, per stampare l'elenco delle referenze in quel punto. Utile una sola volta, di solito alla fine del documento.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::AskBibStyle) => Some(
            tr("Fa scegliere lo stile bibliografico e inserisce \\bibliographystyle{stile} al cursore, per decidere ordinamento e formato delle referenze.").into_owned(),
        ),
        Action::Bar(BarCmd::AskEnv) => Some(
            tr("Chiede il nome di un ambiente e lo inserisce con \\begin{…} e \\end{…} attorno alla selezione (vuoto al cursore, se non selezioni nulla). Utile per ambienti non proposti dalla freccia ▾.").into_owned(),
        ),
        Action::Bar(BarCmd::AskLink) => Some(
            tr("Chiede URL ed eventuale testo e inserisce un collegamento Markdown `[testo](url)`; se hai selezionato del testo, quello diventa il testo del collegamento.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::AskMarkdownImage) => Some(
            tr("Apre il selettore di file e inserisce l'immagine scelta nel documento (sintassi Markdown `![testo](percorso)`).")
                .into_owned(),
        ),
        Action::Bar(BarCmd::AskLatexImage) => Some(
            tr("Apre il dialogo Immagine e inserisce \\includegraphics{…} al cursore, con dimensioni ed eventuale ambiente figure, didascalia ed etichetta.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::Do(Snippet::Section(index))) => {
            let (name, command) = langbar::SECTIONS.get(*index)?;
            Some(
                tr(format!(
                    "Inserisce `{command}` (livello «{name}») al cursore o attorno alla selezione, come titolo di questa parte del documento."
                ))
                .into_owned(),
            )
        }
        Action::Bar(BarCmd::Do(Snippet::FontSize(index))) => {
            let (name, command) = langbar::FONT_SIZES.get(*index)?;
            Some(
                tr(format!(
                    "Racchiude la selezione nel comando `{command}` (dimensione «{name}»). Utile per note e didascalie più piccole, o titoli più grandi."
                ))
                .into_owned(),
            )
        }
        Action::Bar(BarCmd::Do(Snippet::Env(name))) => Some(
            tr(format!(
                "Avvolge la selezione negli ambienti \\begin{{{name}}} … \\end{{{name}}} (a selezione vuota li inserisce vuoti al cursore). Utile per il blocco «{name}» senza scrivere i comandi a mano."
            ))
            .into_owned(),
        ),
        Action::Bar(BarCmd::Do(Snippet::Mermaid(_))) => Some(
            tr(format!(
                "Inserisce un blocco Mermaid già impostato del tipo «{label}»: sostituisci nodi ed etichette di esempio con i contenuti reali, poi convalida la sintassi con «Valida diagrammi Mermaid» in questo menu."
            ))
            .into_owned(),
        ),
        Action::Bar(BarCmd::Do(Snippet::InlineMath)) => Some(
            tr("Avvolge la selezione in $…$ per la matematica inline dentro una frase, o inserisce i delimitatori vuoti al cursore.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::Do(Snippet::DisplayMath)) => Some(
            tr("Inserisce un blocco matematico \\[…\\] su righe proprie, con la selezione già dentro se presente. Utile per formule lunghe da mostrare in evidenza.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::Do(Snippet::NociteAll)) => Some(
            tr("Inserisce \\nocite{*} al cursore: cita tutte le voci della bibliografia senza mostrarle nel testo. Utile per l'elenco completo delle referenze in fondo.")
                .into_owned(),
        ),
        Action::Bar(BarCmd::Do(_)) => {
            if label.trim().is_empty() {
                None
            } else {
                Some(
                    tr(format!(
                        "Inserisce «{label}» nel documento, al cursore o attorno alla selezione."
                    ))
                    .into_owned(),
                )
            }
        }
        _ => None,
    }
}

/// Voci del menu a tendina dello strumento `tool` per il documento attivo.
pub(crate) fn popup_items(state: &State, tool: usize) -> Option<Vec<Entry>> {
    let mode = state.active_editor()?.highlight_mode();
    match tools(mode, &bar_state(state)).into_iter().nth(tool)? {
        Tool::Split { items, .. } => Some(items),
        _ => None,
    }
}

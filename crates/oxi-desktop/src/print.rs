//! «Impostazioni pagina», «Stampa», «Anteprima di stampa» e «Genera PDF»
//! come nell'upstream (`action_page_setup`, `action_print`,
//! `ui/print_options_dialog.py`): opzioni di intestazione e piè con i
//! segnaposto, poi stampante oppure anteprima navigabile.

use super::*;
use iced::widget::{column, row};
use oxi_pdf::{Band, PrintJob};

pub const PAPERS: [&str; 7] = ["A3", "A4", "A5", "B5", "Letter", "Legal", "Personalizzato"];
const UNITS: [(&str, &str, f32); 3] = [
    ("mm", "mm", 1.0),
    ("in", "pollici", 25.4),
    ("pt", "punti", 25.4 / 72.0),
];
const PER_SHEET: [u8; 6] = [1, 2, 4, 6, 9, 16];
/// Ordine delle pagine sul foglio, con i nomi di CUPS.
const ORDERS: [(&str, &str); 4] = [
    ("lrtb", "da sinistra, poi in basso"),
    ("rltb", "da destra, poi in basso"),
    ("tblr", "dall'alto, poi a destra"),
    ("tbrl", "dall'alto, poi a sinistra"),
];

const PAGE_OF: &str = "Pagina {page} di {pages}";
pub const PRESETS: [&str; 4] = [
    "Vuoto",
    "Nome file | Data | Pagina",
    "Solo pagina",
    "Percorso a sinistra | Ora a destra",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub preset: usize,
    pub header_on: bool,
    pub header: [String; 3],
    pub header_line: bool,
    pub footer_on: bool,
    pub footer: [String; 3],
    pub footer_line: bool,
    pub font: String,
    pub size: String,
}

impl Default for Options {
    fn default() -> Self {
        let mut options = Self {
            preset: 0,
            header_on: true,
            header: Default::default(),
            header_line: true,
            footer_on: true,
            footer: Default::default(),
            footer_line: true,
            font: "Sans Serif".into(),
            size: "8".into(),
        };
        options.apply_preset(1);
        options
    }
}

impl Options {
    pub fn apply_preset(&mut self, preset: usize) {
        self.preset = preset;
        let header = match preset {
            1 => ["{file}", "{date}", PAGE_OF],
            2 => ["", PAGE_OF, ""],
            3 => ["{path}", "", "{time}"],
            _ => ["", "", ""],
        };
        self.header = header.map(str::to_string);
        self.footer = ["", if preset == 0 { "" } else { PAGE_OF }, ""].map(str::to_string);
    }
}

/// Sostituisce i segnaposto di intestazione e piè.
pub fn resolve(
    template: &str,
    page: usize,
    pages: usize,
    path: Option<&Path>,
    now: chrono::DateTime<chrono::Local>,
) -> String {
    let untitled = "senza-nome";
    let name = path.and_then(Path::file_name).map_or_else(
        || untitled.into(),
        |name| name.to_string_lossy().into_owned(),
    );
    let full = path.map_or_else(|| untitled.into(), |path| path.display().to_string());
    template
        .replace("{file}", &name)
        .replace("{path}", &full)
        .replace("{date}", &now.format("%d/%m/%Y").to_string())
        .replace("{time}", &now.format("%H:%M").to_string())
        .replace("{page}", &page.to_string())
        .replace("{pages}", &pages.to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub paper: String,
    pub width: String,
    pub height: String,
    pub landscape: bool,
    pub unit: &'static str,
    /// Superiore, inferiore, sinistro, destro, nell'unità scelta.
    pub margins: [String; 4],
    pub per_sheet: u8,
    pub order: &'static str,
    pub error: Option<String>,
}

fn unit_mm(unit: &str) -> f32 {
    UNITS
        .iter()
        .find(|(code, ..)| *code == unit)
        .map_or(1.0, |(.., mm)| *mm)
}

fn number(value: f32) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn parse(value: &str) -> Option<f32> {
    value
        .trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite() && *value >= 0.0)
}

impl Setup {
    pub fn load(settings: &AppSettings) -> Self {
        let (stored, _) = settings.page_setup();
        let unit = UNITS
            .iter()
            .find(|(code, ..)| *code == settings.page_unit())
            .map_or("mm", |(code, ..)| code);
        let mm = unit_mm(unit);
        let custom = stored
            .strip_prefix("Custom:")
            .and_then(|size| size.split_once('x'))
            .and_then(|(w, h)| Some((parse(w)?, parse(h)?)));
        let (paper, size) = match custom {
            Some(size) => ("Personalizzato".to_string(), size),
            None => (stored, (210.0, 297.0)),
        };
        let order = settings.page_order();
        Self {
            paper,
            width: number(size.0 / mm),
            height: number(size.1 / mm),
            landscape: settings.page_landscape(),
            unit,
            margins: settings.page_margins_mm().map(|value| number(value / mm)),
            per_sheet: settings.pages_per_sheet(),
            order: ORDERS
                .iter()
                .find(|(code, _)| *code == order)
                .map_or("lrtb", |(code, _)| code),
            error: None,
        }
    }

    fn set_unit(&mut self, unit: &'static str) {
        let factor = unit_mm(self.unit) / unit_mm(unit);
        for value in self
            .margins
            .iter_mut()
            .chain([&mut self.width, &mut self.height])
        {
            if let Some(old) = parse(value) {
                *value = number(old * factor);
            }
        }
        self.unit = unit;
    }

    /// Formato come lo salva la configurazione e margini in mm.
    pub fn result(&self) -> Result<(String, [f32; 4]), String> {
        let mm = unit_mm(self.unit);
        let mut margins = [0.0; 4];
        for (slot, value) in margins.iter_mut().zip(&self.margins) {
            *slot = parse(value)
                .map(|value| value * mm)
                .filter(|value| *value <= 100.0)
                .ok_or("Margini non validi: da 0 a 100 mm")?;
        }
        let paper = if self.paper == "Personalizzato" {
            let side = |value: &str| {
                parse(value)
                    .map(|value| value * mm)
                    .filter(|value| (40.0..=2000.0).contains(value))
                    .ok_or("Dimensioni non valide: da 40 a 2000 mm")
            };
            format!(
                "Custom:{}x{}",
                number(side(&self.width)?),
                number(side(&self.height)?)
            )
        } else {
            self.paper.clone()
        };
        Ok((paper, margins))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    Print,
    Preview,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Printer {
    pub names: Vec<String>,
    pub name: String,
    pub copies: String,
    /// Intervallo di pagine («1-3,5»); vuoto = tutte.
    pub range: String,
}

pub struct Preview {
    pub pdf: Arc<oxi_pdf::PdfDocument>,
    pub page: usize,
    pub zoom: u16,
    pub image: Option<image::Handle>,
}

pub enum Dialog {
    Setup(Setup),
    Options(Goal, Options),
    Printer(Options, Printer),
    Preview(Options, Preview),
}

#[derive(Debug, Clone)]
pub enum Edit {
    Paper(String),
    Landscape(bool),
    Unit(&'static str),
    Width(String),
    Height(String),
    Margin(u8, String),
    PerSheet(u8),
    Order(&'static str),
    Preset(usize),
    HeaderOn,
    Header(u8, String),
    HeaderLine,
    FooterOn,
    Footer(u8, String),
    FooterLine,
    Font(String),
    Size(String),
    PrinterName(String),
    Copies(String),
    Range(String),
    Page(isize),
    Zoom(i16),
    /// Dall'anteprima alla scelta della stampante.
    ToPrinter,
    Accept,
    Cancel,
}

/// Stampanti di CUPS, con quella predefinita per prima.
fn printers() -> Vec<String> {
    // Nei test non si interroga CUPS: l'elenco dipende dall'host.
    if std::env::var_os("OXIPAD_NO_PRINT").is_some() {
        return Vec::new();
    }
    let run = |argument: &str| {
        std::process::Command::new("lpstat")
            .arg(argument)
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default()
    };
    let default = run("-d")
        .split(':')
        .nth(1)
        .map(|name| name.trim().to_string())
        .unwrap_or_default();
    let mut names: Vec<String> = run("-e")
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    names.sort_by_key(|name| *name != default);
    names
}

/// PDF del documento attivo con le opzioni di stampa.
pub fn document_pdf(state: &State, options: &Options) -> Option<Vec<u8>> {
    let editor = state.active_editor()?;
    let (paper, _) = state.settings.page_setup();
    let path = active_path(state);
    let now = chrono::Local::now();
    let band = |on: bool, fields: &[String; 3], line: bool| {
        on.then(|| Band {
            fields: fields.clone(),
            line,
        })
    };
    let family = state.settings.font_family().unwrap_or_default();
    let job = PrintJob {
        paper: &paper,
        landscape: state.settings.page_landscape(),
        margins_pt: state.settings.page_margins_mm().map(|mm| mm * 72.0 / 25.4),
        body_family: &family,
        body_size: state.settings.font_size() as f32,
        band_family: &options.font,
        band_size: parse(&options.size).unwrap_or(8.0),
        header: band(options.header_on, &options.header, options.header_line),
        footer: band(options.footer_on, &options.footer, options.footer_line),
    };
    Some(oxi_pdf::print_pdf(
        editor.text(),
        &job,
        &|field, page, pages| resolve(field, page, pages, path.as_deref(), now),
    ))
}

/// Argomenti di `lp` per stampante, copie, intervallo e pagine per foglio.
pub fn lp_arguments(printer: &Printer, per_sheet: u8, order: &str) -> Result<Vec<String>, String> {
    let mut arguments = Vec::new();
    if !printer.name.is_empty() {
        arguments.extend(["-d".to_string(), printer.name.clone()]);
    }
    let copies: u16 = printer
        .copies
        .trim()
        .parse()
        .ok()
        .filter(|copies| (1..=999).contains(copies))
        .ok_or("Copie non valide")?;
    arguments.extend(["-n".to_string(), copies.to_string()]);
    let range: String = printer
        .range
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if !range.is_empty() {
        let valid = range.split(',').all(|part| {
            let mut ends = part.split('-');
            ends.clone().count() <= 2
                && ends.all(|end| end.parse::<u32>().is_ok_and(|page| page > 0))
        });
        if !valid {
            return Err("Intervallo non valido (es. 1-3,5)".into());
        }
        arguments.extend(["-P".to_string(), range]);
    }
    if per_sheet > 1 {
        arguments.extend([
            "-o".to_string(),
            format!("number-up={per_sheet}"),
            "-o".to_string(),
            format!("number-up-layout={order}"),
        ]);
    }
    Ok(arguments)
}

/// Invia il PDF a CUPS. Nei test (`OXIPAD_NO_PRINT`) non parte nulla.
fn send(state: &State, options: &Options, printer: &Printer) -> Result<String, String> {
    let name = active_name(state);
    let arguments = lp_arguments(
        printer,
        state.settings.pages_per_sheet(),
        &state.settings.page_order(),
    )?;
    let pdf = document_pdf(state, options).ok_or("Nessun documento da stampare")?;
    if std::env::var_os("OXIPAD_NO_PRINT").is_some() {
        return Ok(format!(
            "Stampa simulata: {name} (lp {})",
            arguments.join(" ")
        ));
    }
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let path =
        std::env::temp_dir().join(format!("oxipad-print-{}-{stamp}.pdf", std::process::id()));
    fs::write(&path, pdf).map_err(|error| format!("Stampa: {error}"))?;
    let status = std::process::Command::new("lp")
        .args(&arguments)
        .arg(&path)
        .status();
    let _ = fs::remove_file(&path);
    match status {
        Ok(status) if status.success() => Ok(format!("Stampa inviata: {name}")),
        Ok(status) => Err(format!("Stampa non riuscita: lp è uscito con {status}")),
        Err(error) => Err(format!(
            "Stampa non riuscita: {error} — verifica che CUPS sia attivo (lpstat -d)"
        )),
    }
}

pub fn open_setup(state: &mut State) {
    state.print = Some(Dialog::Setup(Setup::load(&state.settings)));
    state.set_editor_keyboard(false);
}

pub fn open(state: &mut State, goal: Goal) {
    if state.active_editor().is_none() {
        state.status = "Nessun documento da stampare".to_string();
        return;
    }
    state.print = Some(Dialog::Options(goal, Options::default()));
    state.set_editor_keyboard(false);
}

fn close(state: &mut State) {
    state.print = None;
    state.set_editor_keyboard(true);
}

fn render(preview: &mut Preview) {
    let scale = f32::from(preview.zoom) / 100.0 * 1.5;
    preview.image = preview
        .pdf
        .render_page_png(preview.page, scale)
        .ok()
        .map(image::Handle::from_bytes);
}

fn printer_stage(options: Options) -> Dialog {
    let names = printers();
    let name = names.first().cloned().unwrap_or_default();
    Dialog::Printer(
        options,
        Printer {
            names,
            name,
            copies: "1".into(),
            range: String::new(),
        },
    )
}

fn accept(state: &mut State) {
    let Some(dialog) = state.print.take() else {
        return;
    };
    match dialog {
        Dialog::Setup(mut setup) => match setup.result() {
            Ok((paper, margins)) => {
                state.settings.note = None;
                state
                    .settings
                    .set_page_setup(&paper, margins.map(|mm| mm.round() as i64));
                state.settings.set_page_margins_mm(margins);
                state.settings.set_page_orientation(setup.landscape);
                state.settings.set_page_unit(setup.unit);
                state
                    .settings
                    .set_pages_per_sheet(setup.per_sheet, setup.order);
                if let Some(note) = state.settings.note.clone() {
                    setup.error = Some(note);
                    state.print = Some(Dialog::Setup(setup));
                } else {
                    state.status = format!("Impostazioni pagina salvate: {paper}");
                    close(state);
                }
            }
            Err(error) => {
                setup.error = Some(error);
                state.print = Some(Dialog::Setup(setup));
            }
        },
        Dialog::Options(Goal::Print, options) => state.print = Some(printer_stage(options)),
        Dialog::Options(Goal::Preview, options) => {
            let opened = document_pdf(state, &options)
                .and_then(|bytes| oxi_pdf::PdfDocument::open(bytes).ok());
            let Some(pdf) = opened else {
                state.status = "Anteprima di stampa non riuscita".to_string();
                close(state);
                return;
            };
            let mut preview = Preview {
                pdf: Arc::new(pdf),
                page: 0,
                zoom: 100,
                image: None,
            };
            render(&mut preview);
            state.print = Some(Dialog::Preview(options, preview));
        }
        Dialog::Printer(options, printer) => match send(state, &options, &printer) {
            Ok(note) => {
                state.status = note.clone();
                show_toast(state, note, None);
                close(state);
            }
            Err(error) => {
                state.status = error.clone();
                show_toast(state, error, None);
                state.print = Some(Dialog::Printer(options, printer));
            }
        },
        Dialog::Preview(..) => close(state),
    }
}

pub fn update(state: &mut State, edit: Edit) {
    if matches!(edit, Edit::Cancel) {
        close(state);
        return;
    }
    if matches!(edit, Edit::Accept) {
        accept(state);
        return;
    }
    if matches!(edit, Edit::ToPrinter) {
        if let Some(Dialog::Preview(options, _)) = state.print.take() {
            state.print = Some(printer_stage(options));
        }
        return;
    }
    let slot = |fields: &mut [String; 3], index: u8, value: String| {
        if let Some(field) = fields.get_mut(usize::from(index)) {
            *field = value;
        }
    };
    match &mut state.print {
        Some(Dialog::Setup(setup)) => {
            setup.error = None;
            match edit {
                Edit::Paper(paper) => setup.paper = paper,
                Edit::Landscape(value) => setup.landscape = value,
                Edit::Unit(unit) => setup.set_unit(unit),
                Edit::Width(value) => setup.width = value,
                Edit::Height(value) => setup.height = value,
                Edit::Margin(index, value) => {
                    if let Some(margin) = setup.margins.get_mut(usize::from(index)) {
                        *margin = value;
                    }
                }
                Edit::PerSheet(value) => setup.per_sheet = value,
                Edit::Order(value) => setup.order = value,
                _ => {}
            }
        }
        Some(Dialog::Options(_, options)) => match edit {
            Edit::Preset(preset) => options.apply_preset(preset),
            Edit::HeaderOn => options.header_on = !options.header_on,
            Edit::Header(index, value) => slot(&mut options.header, index, value),
            Edit::HeaderLine => options.header_line = !options.header_line,
            Edit::FooterOn => options.footer_on = !options.footer_on,
            Edit::Footer(index, value) => slot(&mut options.footer, index, value),
            Edit::FooterLine => options.footer_line = !options.footer_line,
            Edit::Font(value) => options.font = value,
            Edit::Size(value) => options.size = value,
            _ => {}
        },
        Some(Dialog::Printer(_, printer)) => match edit {
            Edit::PrinterName(name) => printer.name = name,
            Edit::Copies(value) => printer.copies = value,
            Edit::Range(value) => printer.range = value,
            _ => {}
        },
        Some(Dialog::Preview(_, preview)) => {
            match edit {
                Edit::Page(step) => {
                    let last = preview.pdf.page_count().saturating_sub(1);
                    preview.page = preview.page.saturating_add_signed(step).min(last);
                }
                Edit::Zoom(step) => {
                    preview.zoom = preview.zoom.saturating_add_signed(step).clamp(25, 300);
                }
                _ => return,
            }
            render(preview);
        }
        None => {}
    }
}

fn send_edit(edit: Edit) -> Msg {
    Msg::Print(edit)
}

fn choice<'a>(c: Chrome, on: bool, label: &str, edit: Edit) -> Element<'a, Msg> {
    let mark = if on { "●" } else { "○" };
    dynamic_button(c, &format!("{mark} {label}"), send_edit(edit))
}

fn check<'a>(c: Chrome, on: bool, label: &str, edit: Edit) -> Element<'a, Msg> {
    let mark = if on { "☑" } else { "☐" };
    dynamic_button(c, &format!("{mark} {label}"), send_edit(edit))
}

fn field<'a>(
    c: Chrome,
    hint: &str,
    value: &str,
    edit: impl Fn(String) -> Edit + 'a,
) -> iced::widget::TextInput<'a, Msg> {
    text_input(hint, value)
        .style(qt_line_edit_style(c))
        .on_input(move |value| Msg::Print(edit(value)))
        .on_submit(Msg::Print(Edit::Accept))
        .padding(Padding::from([4.0, 8.0]))
}

fn label<'a>(c: Chrome, value: &str) -> Element<'a, Msg> {
    text(value.to_string()).size(12).color(c.text).into()
}

/// Il foglio in scala con i margini.
fn thumbnail<'a>(c: Chrome, setup: &Setup) -> Element<'a, Msg> {
    let Ok((paper, margins)) = setup.result() else {
        return Space::new().into();
    };
    let (width, height) = oxi_pdf::paper_size_pt_oriented(&paper, setup.landscape);
    let scale = 120.0 / width.max(height);
    let [top, bottom, left, right] = margins.map(|mm| mm * 72.0 / 25.4 * scale);
    let sheet = container(
        container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| {
            container::Style {
                background: Some(Color::from_rgb8(0xc8, 0xd4, 0xe8).into()),
                ..container::Style::default()
            }
        }),
    )
    .width(Length::Fixed(width * scale))
    .height(Length::Fixed(height * scale))
    .padding(Padding {
        top,
        right,
        bottom,
        left,
    })
    .style(move |_| container::Style {
        background: Some(Color::WHITE.into()),
        border: iced::Border {
            color: c.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    });
    sheet.into()
}

fn setup_body<'a>(c: Chrome, setup: &'a Setup) -> iced::widget::Column<'a, Msg> {
    let mut papers = row![].spacing(4);
    for paper in PAPERS {
        papers = papers.push(choice(
            c,
            setup.paper == paper,
            paper,
            Edit::Paper(paper.into()),
        ));
    }
    let mut units = row![label(c, "Unità:")].spacing(4);
    for (code, name, _) in UNITS {
        units = units.push(choice(c, setup.unit == code, name, Edit::Unit(code)));
    }
    let mut margins = row![].spacing(8);
    for (index, name) in ["Superiore", "Inferiore", "Sinistro", "Destro"]
        .into_iter()
        .enumerate()
    {
        margins = margins.push(
            column![
                label(c, name),
                field(c, "", &setup.margins[index], move |value| {
                    Edit::Margin(index as u8, value)
                })
            ]
            .spacing(2)
            .width(Length::FillPortion(1)),
        );
    }
    let mut per_sheet = row![label(c, "Pagine per foglio:")].spacing(4);
    for value in PER_SHEET {
        per_sheet = per_sheet.push(choice(
            c,
            setup.per_sheet == value,
            &value.to_string(),
            Edit::PerSheet(value),
        ));
    }
    let mut orders = column![label(c, "Ordine delle pagine:")].spacing(2);
    for (code, name) in ORDERS {
        orders = orders.push(choice(c, setup.order == code, name, Edit::Order(code)));
    }
    let mut body = column![label(c, "Formato carta"), papers].spacing(8);
    if setup.paper == "Personalizzato" {
        body = body.push(
            row![
                label(c, "Larghezza:"),
                field(c, "", &setup.width, Edit::Width),
                label(c, "Altezza:"),
                field(c, "", &setup.height, Edit::Height),
            ]
            .spacing(6),
        );
    }
    body = body
        .push(
            row![
                label(c, "Orientamento:"),
                choice(c, !setup.landscape, "Verticale", Edit::Landscape(false)),
                choice(c, setup.landscape, "Orizzontale", Edit::Landscape(true)),
            ]
            .spacing(6),
        )
        .push(units)
        .push(label(c, "Margini"))
        .push(margins)
        .push(per_sheet)
        .push(row![orders.width(Length::Fill), thumbnail(c, setup)].spacing(12));
    if let Some(error) = &setup.error {
        body = body.push(
            text(error.clone())
                .size(12)
                .color(Color::from_rgb8(0xcc, 0x33, 0x33)),
        );
    }
    body
}

fn options_body<'a>(c: Chrome, options: &'a Options) -> iced::widget::Column<'a, Msg> {
    let mut presets = column![label(c, "Preset:")].spacing(2);
    for (index, name) in PRESETS.into_iter().enumerate() {
        presets = presets.push(choice(
            c,
            options.preset == index,
            name,
            Edit::Preset(index),
        ));
    }
    let band = |fields: &'a [String; 3], edit: fn(u8, String) -> Edit| {
        let mut line = row![label(c, "Testo:")].spacing(6);
        for (index, hint) in ["Sinistra", "Centro", "Destra"].into_iter().enumerate() {
            line = line.push(field(c, hint, &fields[index], move |value| {
                edit(index as u8, value)
            }));
        }
        line
    };
    column![
        presets,
        label(c, "Intestazione (header)"),
        check(c, options.header_on, "Abilita intestazione", Edit::HeaderOn),
        band(&options.header, Edit::Header),
        check(
            c,
            options.header_line,
            "Linea separatrice sotto l'intestazione",
            Edit::HeaderLine
        ),
        label(c, "Piè di pagina (footer)"),
        check(
            c,
            options.footer_on,
            "Abilita piè di pagina",
            Edit::FooterOn
        ),
        band(&options.footer, Edit::Footer),
        check(
            c,
            options.footer_line,
            "Linea separatrice sopra il piè di pagina",
            Edit::FooterLine
        ),
        row![
            label(c, "Carattere:"),
            field(c, "Sans Serif", &options.font, Edit::Font),
            label(c, "Dimensione:"),
            field(c, "8", &options.size, Edit::Size).width(Length::Fixed(60.0)),
        ]
        .spacing(6),
        text(
            "Token disponibili: {file} = Nome file  {path} = Percorso completo  {date} = Data  \
             {time} = Ora  {page} = Numero pagina  {pages} = Totale pagine"
        )
        .size(10)
        .color(c.text_dim),
    ]
    .spacing(6)
}

fn printer_body<'a>(c: Chrome, printer: &'a Printer) -> iced::widget::Column<'a, Msg> {
    let mut list = column![label(c, "Stampante:")].spacing(2);
    if printer.names.is_empty() {
        list = list.push(label(c, "Predefinita di sistema (CUPS)"));
    }
    for name in &printer.names {
        list = list.push(choice(
            c,
            *name == printer.name,
            name,
            Edit::PrinterName(name.clone()),
        ));
    }
    column![
        list,
        row![
            label(c, "Copie:"),
            field(c, "1", &printer.copies, Edit::Copies)
        ]
        .spacing(6),
        row![
            label(c, "Pagine:"),
            field(c, "tutte (es. 1-3,5)", &printer.range, Edit::Range)
        ]
        .spacing(6),
    ]
    .spacing(8)
}

fn preview_body<'a>(c: Chrome, preview: &'a Preview) -> iced::widget::Column<'a, Msg> {
    let pages = preview.pdf.page_count();
    let bar = row![
        dynamic_button(c, "⏮", send_edit(Edit::Page(-(pages as isize)))),
        dynamic_button(c, "◀", send_edit(Edit::Page(-1))),
        label(c, &format!("Pagina {} di {pages}", preview.page + 1)),
        dynamic_button(c, "▶", send_edit(Edit::Page(1))),
        dynamic_button(c, "⏭", send_edit(Edit::Page(pages as isize))),
        Space::new().width(Length::Fill),
        dynamic_button(c, "−", send_edit(Edit::Zoom(-25))),
        label(c, &format!("{}%", preview.zoom)),
        dynamic_button(c, "+", send_edit(Edit::Zoom(25))),
    ]
    .spacing(6);
    let page: Element<'a, Msg> = match &preview.image {
        Some(handle) => iced::widget::image(handle.clone())
            .content_fit(iced::ContentFit::None)
            .into(),
        None => label(c, "Pagina non disponibile"),
    };
    column![
        bar,
        scrollable(container(page).padding(8))
            .direction(iced::widget::scrollable::Direction::Both {
                vertical: iced::widget::scrollable::Scrollbar::new(),
                horizontal: iced::widget::scrollable::Scrollbar::new(),
            })
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .spacing(8)
}

pub fn overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(dialog) = &state.print else {
        return Space::new().into();
    };
    let (title, body, width, accept) = match dialog {
        Dialog::Setup(setup) => ("Impostazioni pagina", setup_body(c, setup), 620.0, "OK"),
        Dialog::Options(_, options) => ("Opzioni di stampa", options_body(c, options), 620.0, "OK"),
        Dialog::Printer(_, printer) => ("Stampa", printer_body(c, printer), 460.0, "Stampa"),
        Dialog::Preview(_, preview) => (
            "Anteprima di stampa",
            preview_body(c, preview),
            980.0,
            "Chiudi",
        ),
    };
    let mut buttons = row![Space::new().width(Length::Fill)].spacing(8);
    if matches!(dialog, Dialog::Preview(..)) {
        buttons = buttons.push(settings_button(c, "Stampa", send_edit(Edit::ToPrinter)));
    } else {
        buttons = buttons.push(settings_button(c, "Annulla", send_edit(Edit::Cancel)));
    }
    buttons = buttons.push(settings_button(c, accept, send_edit(Edit::Accept)));
    let mut content = column![text(title).size(15).color(c.text)].spacing(10);
    content = if matches!(dialog, Dialog::Preview(..)) {
        content.push(body.height(Length::Fixed(720.0)))
    } else {
        content.push(body)
    };
    let panel = container(content.push(buttons))
        .width(Length::Fixed(width))
        .padding(Padding::from(18))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::Print(Edit::Cancel))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_fill_header_and_footer_as_upstream() {
        let mut options = Options::default();
        assert_eq!(options.header, ["{file}", "{date}", PAGE_OF]);
        assert_eq!(options.footer, ["", PAGE_OF, ""]);
        options.apply_preset(3);
        assert_eq!(options.header, ["{path}", "", "{time}"]);
        options.apply_preset(0);
        assert_eq!(options.header, ["", "", ""]);
        assert_eq!(options.footer, ["", "", ""]);
    }

    #[test]
    fn tokens_are_replaced() {
        use chrono::TimeZone;
        let now = chrono::Local.with_ymd_and_hms(2026, 3, 5, 9, 7, 0).unwrap();
        let path = Path::new("/a/b.tex");
        assert_eq!(
            resolve(
                "{file} {path} {date} {time} {page}/{pages}",
                2,
                5,
                Some(path),
                now
            ),
            "b.tex /a/b.tex 05/03/2026 09:07 2/5"
        );
        assert_eq!(resolve("{file}", 1, 1, None, now), "senza-nome");
    }

    #[test]
    fn printer_choices_become_lp_arguments() {
        let mut printer = Printer {
            names: vec![],
            name: "Ufficio".into(),
            copies: "3".into(),
            range: "1-3, 5".into(),
        };
        assert_eq!(
            lp_arguments(&printer, 4, "rltb").unwrap(),
            [
                "-d",
                "Ufficio",
                "-n",
                "3",
                "-P",
                "1-3,5",
                "-o",
                "number-up=4",
                "-o",
                "number-up-layout=rltb"
            ]
        );
        printer.range = "1--2".into();
        assert!(lp_arguments(&printer, 1, "lrtb").is_err());
        printer.range.clear();
        printer.copies = "0".into();
        assert!(lp_arguments(&printer, 1, "lrtb").is_err());
    }

    #[test]
    fn units_convert_margins_and_custom_paper() {
        let mut setup = Setup {
            paper: "Personalizzato".into(),
            width: "101.6".into(),
            height: "203.2".into(),
            landscape: false,
            unit: "mm",
            margins: ["25.4", "0", "12,7", "10"].map(str::to_string),
            per_sheet: 1,
            order: "lrtb",
            error: None,
        };
        setup.set_unit("in");
        assert_eq!(setup.margins, ["1", "0", "0.5", "0.394"]);
        assert_eq!((setup.width.as_str(), setup.height.as_str()), ("4", "8"));
        let (paper, margins) = setup.result().unwrap();
        assert_eq!(paper, "Custom:101.6x203.2");
        assert!((margins[2] - 12.7).abs() < 0.01);
        setup.margins[0] = "9".into();
        assert!(setup.result().is_err());
    }
}

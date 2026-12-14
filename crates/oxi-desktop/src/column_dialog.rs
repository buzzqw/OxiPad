//! «Column editor» dell'upstream (`ui/column_editor.py`): numeri in sequenza o
//! testo fisso inseriti su tutte le righe della selezione, alla colonna di
//! inizio.

use super::*;
use iced::widget::{column, row};

pub const FORMATS: [&str; 4] = ["Decimale", "Esadecimale", "Ottale", "Binario"];

#[derive(Debug, Clone)]
pub struct Dialog {
    pub numbers: bool,
    pub initial: String,
    pub step: String,
    pub format: &'static str,
    pub padding: String,
    pub prefix: String,
    pub suffix: String,
    pub text: String,
}

impl Default for Dialog {
    fn default() -> Self {
        Self {
            numbers: true,
            initial: "1".into(),
            step: "1".into(),
            format: FORMATS[0],
            padding: "0".into(),
            prefix: String::new(),
            suffix: String::new(),
            text: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Edit {
    Numbers(bool),
    Initial(String),
    Step(String),
    Format(&'static str),
    Padding(String),
    Prefix(String),
    Suffix(String),
    Text(String),
    Accept,
    Cancel,
}

impl Dialog {
    fn number(&self, value: i64) -> String {
        let width = self.padding.trim().parse::<usize>().unwrap_or(0).min(20);
        // Il segno precede gli zeri, come `format` di Python.
        let sign = if value < 0 { "-" } else { "" };
        let magnitude = value.unsigned_abs();
        let digits = width.saturating_sub(sign.len());
        let body = match self.format {
            "Esadecimale" => format!("{magnitude:0digits$x}"),
            "Ottale" => format!("{magnitude:0digits$o}"),
            "Binario" => format!("{magnitude:0digits$b}"),
            _ => format!("{magnitude:0digits$}"),
        };
        format!("{}{sign}{body}{}", self.prefix, self.suffix)
    }

    /// Le stringhe da inserire, una per riga.
    pub fn values(&self, lines: usize) -> Vec<String> {
        if !self.numbers {
            return vec![self.text.clone(); lines];
        }
        let mut value = self.initial.trim().parse::<i64>().unwrap_or(1);
        let step = self.step.trim().parse::<i64>().unwrap_or(1);
        (0..lines)
            .map(|_| {
                let text = self.number(value);
                value = value.saturating_add(step);
                text
            })
            .collect()
    }
}

/// Inserisce i valori alla colonna di inizio della selezione (in caratteri),
/// su ogni riga che essa tocca; le righe corte vengono allungate con spazi.
pub fn insert(text: &str, sel: (usize, usize), dialog: &Dialog) -> Option<textops::Edit> {
    let (from, to) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let start = text[..from].rfind('\n').map_or(0, |at| at + 1);
    let column = text[start..from].chars().count();
    let end = text[to..].find('\n').map_or(text.len(), |at| to + at);
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let values = dialog.values(lines.len());
    let replaced = lines
        .into_iter()
        .zip(values)
        .map(|(line, value)| {
            let (line, eol) = line
                .strip_suffix('\r')
                .map_or((line, ""), |line| (line, "\r"));
            let length = line.chars().count();
            if column >= length {
                format!("{line}{}{value}{eol}", " ".repeat(column - length))
            } else {
                let at = line
                    .char_indices()
                    .nth(column)
                    .map_or(line.len(), |(at, _)| at);
                format!("{}{value}{}{eol}", &line[..at], &line[at..])
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(textops::Edit {
        start,
        end,
        text: replaced,
        selection: (from, from),
    })
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    let Some(dialog) = &mut state.column_dialog else {
        return Task::none();
    };
    match edit {
        Edit::Numbers(numbers) => dialog.numbers = numbers,
        Edit::Initial(value) => dialog.initial = value,
        Edit::Step(value) => dialog.step = value,
        Edit::Format(value) => dialog.format = value,
        Edit::Padding(value) => dialog.padding = value,
        Edit::Prefix(value) => dialog.prefix = value,
        Edit::Suffix(value) => dialog.suffix = value,
        Edit::Text(value) => dialog.text = value,
        Edit::Accept => {
            let dialog = dialog.clone();
            state.column_dialog = None;
            state.set_editor_keyboard(true);
            state.edit_with(|source, sel| insert(source, sel, &dialog));
        }
        Edit::Cancel => {
            state.column_dialog = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

fn input<'a>(
    c: Chrome,
    label: &'a str,
    hint: &str,
    value: &str,
    edit: fn(String) -> Edit,
) -> Element<'a, Msg> {
    row![
        text(label)
            .size(12)
            .color(c.text)
            .width(Length::Fixed(120.0)),
        text_input(hint, value)
            .on_input(move |value| Msg::ColumnDialog(edit(value)))
            .on_submit(Msg::ColumnDialog(Edit::Accept))
            .style(qt_line_edit_style(c))
            .padding(Padding::from([4.0, 8.0]))
            .size(13),
    ]
    .spacing(8)
    .align_y(iced::alignment::Vertical::Center)
    .into()
}

pub fn overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(dialog) = &state.column_dialog else {
        return Space::new().into();
    };
    let mode = |label: &str, on: bool, numbers: bool| {
        dynamic_button(
            c,
            &format!("{} {label}", if on { "●" } else { "○" }),
            Msg::ColumnDialog(Edit::Numbers(numbers)),
        )
    };
    let mut body = column![
        text("Column editor").size(14).color(c.text),
        row![
            mode("Numeri", dialog.numbers, true),
            mode("Testo", !dialog.numbers, false)
        ]
        .spacing(8),
    ]
    .spacing(8);
    if dialog.numbers {
        let mut formats = row![
            text("Formato:")
                .size(12)
                .color(c.text)
                .width(Length::Fixed(120.0))
        ]
        .spacing(4)
        .align_y(iced::alignment::Vertical::Center);
        for format in FORMATS {
            formats = formats.push(dynamic_button(
                c,
                &format!(
                    "{} {format}",
                    if dialog.format == format {
                        "●"
                    } else {
                        "○"
                    }
                ),
                Msg::ColumnDialog(Edit::Format(format)),
            ));
        }
        body = body
            .push(input(
                c,
                "Valore iniziale:",
                "1",
                &dialog.initial,
                Edit::Initial,
            ))
            .push(input(c, "Incremento:", "1", &dialog.step, Edit::Step))
            .push(formats)
            .push(input(
                c,
                "Padding (cifre):",
                "0",
                &dialog.padding,
                Edit::Padding,
            ))
            .push(input(
                c,
                "Prefisso:",
                "es. #, 0x, …",
                &dialog.prefix,
                Edit::Prefix,
            ))
            .push(input(
                c,
                "Suffisso:",
                "es. ,  ;  .",
                &dialog.suffix,
                Edit::Suffix,
            ));
    } else {
        body = body.push(input(
            c,
            "Testo:",
            "Testo da inserire su ogni riga",
            &dialog.text,
            Edit::Text,
        ));
    }
    let preview = if !dialog.numbers && dialog.text.is_empty() {
        vec!["(vuoto)".to_string(); 5]
    } else {
        dialog.values(5)
    };
    body = body
        .push(text("Anteprima:").size(12).color(c.text))
        .push(
            text(preview.join("\n"))
                .size(12)
                .font(Font::MONOSPACE)
                .color(c.text_dim),
        )
        .push(
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "OK", Msg::ColumnDialog(Edit::Accept)),
                settings_button(c, "Annulla", Msg::ColumnDialog(Edit::Cancel)),
            ]
            .spacing(8),
        );
    let panel = container(body)
        .width(Length::Fixed(460.0))
        .padding(Padding::from(16))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .on_press(Msg::ColumnDialog(Edit::Cancel))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialog() -> Dialog {
        Dialog {
            initial: "8".into(),
            step: "4".into(),
            format: "Esadecimale",
            padding: "3".into(),
            prefix: "#".into(),
            suffix: ";".into(),
            ..Dialog::default()
        }
    }

    #[test]
    fn numbers_follow_the_upstream_format() {
        assert_eq!(dialog().values(3), ["#008;", "#00c;", "#010;"]);
        let negative = Dialog {
            initial: "-1".into(),
            padding: "4".into(),
            ..Dialog::default()
        };
        assert_eq!(negative.values(2), ["-001", "0000"]);
    }

    #[test]
    fn values_land_on_every_selected_line_at_the_start_column() {
        let text = "aa bb\r\nc\r\ndd ee\r\n";
        // Selezione dalla colonna 3 della prima riga fino alla terza.
        let edit = insert(text, (3, text.find("ee").unwrap()), &Dialog::default()).unwrap();
        assert_eq!(edit.text, "aa 1bb\r\nc  2\r\ndd 3ee\r");
    }
}

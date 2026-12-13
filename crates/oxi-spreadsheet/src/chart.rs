//! Grafici della selezione come SVG (upstream usava matplotlib): Barre,
//! Linea, Torta. Prima colonna come etichette se non numerica, altrimenti
//! le righe numerate; ogni altra colonna è una serie. Torta: la prima
//! serie, al più 12 fette, valori assoluti. Messaggi come upstream:
//! «Nessun dato», «Nessun dato numerico nella selezione», «Valori tutti
//! zero».

use crate::formula::{Value, number};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Bar,
    Line,
    Pie,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Bar, Kind::Line, Kind::Pie];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Bar => "Barre",
            Kind::Line => "Linea",
            Kind::Pie => "Torta",
        }
    }
}

const COLORS: [&str; 10] = [
    "#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd", "#8c564b", "#e377c2", "#7f7f7f",
    "#bcbd22", "#17becf",
];
pub const WIDTH: f64 = 720.0;
pub const HEIGHT: f64 = 420.0;

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn message(text: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{HEIGHT}\" viewBox=\"0 0 {WIDTH} {HEIGHT}\">\
<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\
<text x=\"{}\" y=\"{}\" font-family=\"sans-serif\" font-size=\"16\" text-anchor=\"middle\">{}</text></svg>",
        WIDTH / 2.0,
        HEIGHT / 2.0,
        esc(text)
    )
}

/// Arrotondamento “bello” della scala: 1, 2, 5 × 10ⁿ.
fn nice_step(range: f64) -> f64 {
    let raw = range / 5.0;
    let magnitude = 10f64.powf(raw.abs().log10().floor());
    let residual = raw / magnitude;
    magnitude
        * if residual > 5.0 {
            10.0
        } else if residual > 2.0 {
            5.0
        } else if residual > 1.0 {
            2.0
        } else {
            1.0
        }
}

fn short(n: f64) -> String {
    crate::formula::format(&Value::Num((n * 1e6).round() / 1e6))
}

/// SVG del grafico; `header` e `rows` sono la selezione (valori mostrati).
pub fn svg(kind: Kind, header: &[String], rows: &[Vec<String>]) -> String {
    if rows.is_empty() {
        return message("Nessun dato");
    }
    let first_numeric = rows
        .iter()
        .take(5)
        .all(|row| row.first().is_some_and(|c| number(c).is_some()));
    let (labels, columns): (Vec<String>, Vec<usize>) = if !first_numeric && header.len() > 1 {
        (
            rows.iter()
                .map(|r| r.first().cloned().unwrap_or_default())
                .collect(),
            (1..header.len()).collect(),
        )
    } else {
        (
            (1..=rows.len()).map(|i| i.to_string()).collect(),
            (0..header.len()).collect(),
        )
    };
    let series: Vec<(String, Vec<f64>)> = columns
        .iter()
        .map(|&c| {
            let name = header
                .get(c)
                .cloned()
                .unwrap_or_else(|| format!("Col{}", c + 1));
            let values = rows
                .iter()
                .map(|r| r.get(c).and_then(|v| number(v)).unwrap_or(0.0))
                .collect();
            (name, values)
        })
        .collect();
    if series.is_empty() {
        return message("Nessun dato numerico nella selezione");
    }
    let labels: Vec<String> = labels
        .iter()
        .map(|l| l.chars().take(20).collect())
        .collect();
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{HEIGHT}\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" font-family=\"sans-serif\">\
<rect width=\"100%\" height=\"100%\" fill=\"white\"/>"
    );
    if kind == Kind::Pie {
        let (name, values) = &series[0];
        let values: Vec<f64> = values.iter().take(12).map(|v| v.abs()).collect();
        let total: f64 = values.iter().sum();
        if total == 0.0 {
            return message("Valori tutti zero");
        }
        let (cx, cy, r) = (WIDTH / 2.0 - 60.0, HEIGHT / 2.0 + 14.0, 160.0);
        out.push_str(&format!(
            "<text x=\"{}\" y=\"26\" font-size=\"16\" text-anchor=\"middle\">{}</text>",
            WIDTH / 2.0,
            esc(name)
        ));
        // Inizio in alto, senso antiorario come matplotlib con startangle=90.
        let mut angle = std::f64::consts::FRAC_PI_2;
        for (i, value) in values.iter().enumerate() {
            let sweep = value / total * std::f64::consts::TAU;
            let color = COLORS[i % COLORS.len()];
            let (x1, y1) = (cx + r * angle.cos(), cy - r * angle.sin());
            let end = angle + sweep;
            let (x2, y2) = (cx + r * end.cos(), cy - r * end.sin());
            if sweep >= std::f64::consts::TAU - 1e-9 {
                out.push_str(&format!(
                    "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{color}\"/>"
                ));
            } else if sweep > 0.0 {
                let large = u8::from(sweep > std::f64::consts::PI);
                out.push_str(&format!(
                    "<path d=\"M{cx},{cy} L{x1:.2},{y1:.2} A{r},{r} 0 {large} 0 {x2:.2},{y2:.2} Z\" fill=\"{color}\" stroke=\"white\"/>"
                ));
            }
            let mid = angle + sweep / 2.0;
            let (lx, ly) = (cx + r * 0.62 * mid.cos(), cy - r * 0.62 * mid.sin());
            out.push_str(&format!(
                "<text x=\"{lx:.1}\" y=\"{ly:.1}\" font-size=\"12\" text-anchor=\"middle\" fill=\"white\">{:.1}%</text>",
                value / total * 100.0
            ));
            let (tx, ty) = (cx + (r + 18.0) * mid.cos(), cy - (r + 18.0) * mid.sin());
            let anchor = if mid.cos() >= 0.0 { "start" } else { "end" };
            out.push_str(&format!(
                "<text x=\"{tx:.1}\" y=\"{ty:.1}\" font-size=\"12\" text-anchor=\"{anchor}\">{}</text>",
                esc(&labels[i])
            ));
            angle = end;
        }
        out.push_str("</svg>");
        return out;
    }
    let (left, right, top, bottom) = (64.0, 20.0, 20.0, 90.0);
    let (plot_w, plot_h) = (WIDTH - left - right, HEIGHT - top - bottom);
    let all = series.iter().flat_map(|(_, v)| v.iter().copied());
    let (mut lo, mut hi) = all.fold((0.0f64, 0.0f64), |(lo, hi), v| (lo.min(v), hi.max(v)));
    if hi == lo {
        hi = lo + 1.0;
    }
    let step = nice_step(hi - lo);
    lo = (lo / step).floor() * step;
    hi = (hi / step).ceil() * step;
    let y_of = |v: f64| top + plot_h - (v - lo) / (hi - lo) * plot_h;
    let mut tick = lo;
    while tick <= hi + step / 2.0 {
        let y = y_of(tick);
        out.push_str(&format!(
            "<line x1=\"{left}\" y1=\"{y:.1}\" x2=\"{}\" y2=\"{y:.1}\" stroke=\"#e0e0e0\"/>\
<text x=\"{}\" y=\"{:.1}\" font-size=\"11\" text-anchor=\"end\">{}</text>",
            left + plot_w,
            left - 6.0,
            y + 4.0,
            short(tick)
        ));
        tick += step;
    }
    out.push_str(&format!(
        "<line x1=\"{left}\" y1=\"{0:.1}\" x2=\"{1}\" y2=\"{0:.1}\" stroke=\"#333\"/>\
<line x1=\"{left}\" y1=\"{top}\" x2=\"{left}\" y2=\"{2}\" stroke=\"#333\"/>",
        y_of(0.0f64.clamp(lo, hi)),
        left + plot_w,
        top + plot_h
    ));
    let n = labels.len().max(1);
    let slot = plot_w / n as f64;
    let label_every = (n as f64 / 40.0).ceil().max(1.0) as usize;
    for (i, label) in labels.iter().enumerate() {
        if i % label_every != 0 {
            continue;
        }
        let x = left + slot * (i as f64 + 0.5);
        let y = top + plot_h + 12.0;
        out.push_str(&format!(
            "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"10\" text-anchor=\"end\" transform=\"rotate(-45 {x:.1} {y:.1})\">{}</text>",
            esc(label)
        ));
    }
    let count = series.len();
    for (s, (_, values)) in series.iter().enumerate() {
        let color = COLORS[s % COLORS.len()];
        if kind == Kind::Bar {
            let width = slot * 0.8 / count as f64;
            for (i, v) in values.iter().enumerate() {
                let x = left + slot * i as f64 + slot * 0.1 + width * s as f64;
                let (y0, y1) = (y_of(0.0f64.clamp(lo, hi)), y_of(*v));
                out.push_str(&format!(
                    "<rect x=\"{x:.1}\" y=\"{:.1}\" width=\"{width:.1}\" height=\"{:.1}\" fill=\"{color}\"/>",
                    y0.min(y1),
                    (y0 - y1).abs()
                ));
            }
        } else {
            let points: Vec<String> = values
                .iter()
                .enumerate()
                .map(|(i, v)| format!("{:.1},{:.1}", left + slot * (i as f64 + 0.5), y_of(*v)))
                .collect();
            out.push_str(&format!(
                "<polyline points=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"2\"/>",
                points.join(" ")
            ));
            for point in &points {
                let (x, y) = point.split_once(',').unwrap_or_default();
                out.push_str(&format!(
                    "<circle cx=\"{x}\" cy=\"{y}\" r=\"3\" fill=\"{color}\"/>"
                ));
            }
        }
    }
    if count > 1 || kind == Kind::Line {
        for (s, (name, _)) in series.iter().enumerate() {
            let y = top + 6.0 + s as f64 * 16.0;
            let x = left + plot_w - 150.0;
            out.push_str(&format!(
                "<rect x=\"{x}\" y=\"{y}\" width=\"12\" height=\"10\" fill=\"{}\"/>\
<text x=\"{}\" y=\"{}\" font-size=\"11\">{}</text>",
                COLORS[s % COLORS.len()],
                x + 16.0,
                y + 9.0,
                esc(name)
            ));
        }
    }
    out.push_str("</svg>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn charts_use_labels_and_report_missing_data() {
        let header = strings(&["mese", "entrate", "uscite"]);
        let rows = vec![strings(&["gen", "10", "4"]), strings(&["feb", "12,5", "6"])];
        let bars = svg(Kind::Bar, &header, &rows);
        assert_eq!(
            bars.matches("<rect x=").count(),
            4 + 2,
            "4 barre + 2 legende"
        );
        assert!(bars.contains(">gen<") && bars.contains(">uscite<"));
        let line = svg(Kind::Line, &header, &rows);
        assert_eq!(line.matches("<polyline").count(), 2);
        let pie = svg(Kind::Pie, &header, &rows);
        assert!(pie.contains(">entrate<") && pie.contains("44.4%"), "{pie}");
        assert!(svg(Kind::Bar, &header, &[]).contains("Nessun dato"));
        let zero = vec![strings(&["a", "0", "0"])];
        assert!(svg(Kind::Pie, &header, &zero).contains("Valori tutti zero"));
        assert!(nice_step(97.0) == 20.0 && nice_step(0.9) == 0.2);
    }
}

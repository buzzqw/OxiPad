//! Orologio e consumo di risorse, come nella 2.x: data e ora in alto a
//! destra, `RAM: … MB | CPU: …%` in fondo a destra.

use std::time::Instant;

/// Campione precedente per calcolare la CPU come media sull'intervallo.
#[derive(Debug, Clone, Copy)]
pub struct CpuSample {
    ticks: u64,
    at: Instant,
}

/// Memoria residente in MB da `/proc/self/statm` (seconda colonna, pagine).
#[must_use]
pub fn parse_statm_mb(statm: &str, page_size: u64) -> Option<f64> {
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    #[allow(clippy::cast_precision_loss)]
    Some((pages * page_size) as f64 / (1024.0 * 1024.0))
}

/// `utime + stime` (tick) da `/proc/self/stat`; il nome del processo tra
/// parentesi può contenere spazi, quindi si riparte dall'ultima `)`.
#[must_use]
pub fn parse_stat_ticks(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // Dopo ")" i campi partono da "state" (campo 3): utime=14, stime=15.
    let utime: u64 = fields.get(11)?.parse().ok()?;
    let stime: u64 = fields.get(12)?.parse().ok()?;
    Some(utime + stime)
}

/// Percentuale di CPU tra due campioni (`hz` tick al secondo).
#[must_use]
pub fn cpu_percent(before: CpuSample, ticks: u64, now: Instant, hz: f64) -> f64 {
    let elapsed = now.duration_since(before.at).as_secs_f64();
    if elapsed <= 0.0 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)]
    let used = ticks.saturating_sub(before.ticks) as f64 / hz;
    (used / elapsed * 100.0).max(0.0)
}

const GIORNI: [&str; 7] = [
    "lunedì",
    "martedì",
    "mercoledì",
    "giovedì",
    "venerdì",
    "sabato",
    "domenica",
];

/// `2026-12-10 giovedì 17:25`, come l'orologio della 2.x.
#[must_use]
pub fn clock_text(now: chrono::DateTime<chrono::Local>) -> String {
    use chrono::Datelike;
    let day = GIORNI[now.weekday().num_days_from_monday() as usize];
    format!("{} {day} {}", now.format("%Y-%m-%d"), now.format("%H:%M"))
}

/// Legge RAM e CPU del processo; `None` fuori da Linux o se `/proc` manca.
pub fn sample(previous: Option<CpuSample>) -> (Option<String>, Option<CpuSample>) {
    let now = Instant::now();
    let ram = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| parse_statm_mb(&s, 4096));
    let ticks = std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|s| parse_stat_ticks(&s));
    let Some(ticks) = ticks else {
        return (ram.map(|mb| format!("RAM: {mb:.1} MB")), None);
    };
    let cpu = previous.map(|before| cpu_percent(before, ticks, now, 100.0));
    let text = match (ram, cpu) {
        (Some(mb), Some(cpu)) => Some(format!("RAM: {mb:.1} MB | CPU: {cpu:.1}%")),
        (Some(mb), None) => Some(format!("RAM: {mb:.1} MB | CPU: …")),
        _ => None,
    };
    (text, Some(CpuSample { ticks, at: now }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn parses_proc_files() {
        assert_eq!(parse_statm_mb("1000 2560 300 1 0 500 0", 4096), Some(10.0));
        let stat = "1234 (oxi pad) S 1 1234 1234 0 -1 4194560 100 0 0 0 250 50 0 0 20 0";
        assert_eq!(parse_stat_ticks(stat), Some(300));
        assert_eq!(parse_stat_ticks("rotto"), None);
    }

    #[test]
    fn cpu_is_ticks_over_wall_time() {
        let at = Instant::now();
        let before = CpuSample { ticks: 100, at };
        // 50 tick a 100 Hz in 2 s = 25%.
        let cpu = cpu_percent(before, 150, at + Duration::from_secs(2), 100.0);
        assert!((cpu - 25.0).abs() < 1e-9);
    }

    #[test]
    fn clock_has_date_day_and_time() {
        use chrono::TimeZone;
        let t = chrono::Local
            .with_ymd_and_hms(2026, 12, 10, 17, 5, 0)
            .unwrap();
        assert_eq!(clock_text(t), "2026-12-10 giovedì 17:05");
    }

    #[test]
    fn reads_this_process() {
        let (first, sample1) = sample(None);
        assert!(first.is_some_and(|t| t.starts_with("RAM: ")));
        let (second, _) = sample(sample1);
        assert!(second.is_some_and(|t| t.contains("CPU: ") && t.ends_with('%')));
    }
}

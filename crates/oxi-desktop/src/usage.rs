//! Orologio e consumo di risorse, come nella 2.x: data e ora in alto a
//! destra, RAM e CPU (processo e sistema) in fondo a destra.

use std::time::Instant;

/// Campione precedente per calcolare la CPU come media sull'intervallo.
#[derive(Debug, Clone, Copy)]
pub struct CpuSample {
    ticks: u64,
    at: Instant,
    /// `(occupati, totali)` di tutto il sistema.
    system: (u64, u64),
}

/// Consumo del processo e del sistema.
#[derive(Debug, Clone, Copy)]
pub struct Usage {
    pub app_mb: f64,
    pub used_gb: f64,
    pub total_gb: f64,
    /// Riportata ai core, come in NotePadPQ.
    pub app_cpu: f64,
    pub system_cpu: f64,
}

impl Usage {
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "RAM: {:.0} MB / {:.1} / {:.0} GB | CPU: {:.1}% / {:.0}%",
            self.app_mb, self.used_gb, self.total_gb, self.app_cpu, self.system_cpu
        )
    }

    #[must_use]
    pub fn tooltip(&self) -> String {
        format!(
            "RAM applicazione:  {:.1} MB\nRAM usata sistema: {:.2} GB\nRAM totale:        {:.2} GB\nCPU applicazione:  {:.2}%\nCPU sistema:       {:.1}%",
            self.app_mb, self.used_gb, self.total_gb, self.app_cpu, self.system_cpu
        )
    }
}

/// `(usata, totale)` in GB da `/proc/meminfo`.
#[must_use]
pub fn parse_meminfo_gb(meminfo: &str) -> Option<(f64, f64)> {
    let field = |name: &str| -> Option<f64> {
        let line = meminfo.lines().find_map(|l| l.strip_prefix(name))?;
        line.split_whitespace().next()?.parse::<f64>().ok()
    };
    let total = field("MemTotal:")?;
    let available = field("MemAvailable:")?;
    let gb = 1024.0 * 1024.0;
    Some(((total - available) / gb, total / gb))
}

/// `(occupati, totali)` dalla prima riga di `/proc/stat`.
#[must_use]
pub fn parse_cpu_totals(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().next()?.strip_prefix("cpu ")?;
    let ticks: Vec<u64> = line
        .split_whitespace()
        .take(8)
        .filter_map(|v| v.parse().ok())
        .collect();
    let total: u64 = ticks.iter().sum();
    // Inattivi: idle e iowait.
    let idle = ticks.get(3)? + ticks.get(4)?;
    Some((total - idle, total))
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
    let raw = crate::i18n::tr(GIORNI[now.weekday().num_days_from_monday() as usize]);
    // NotePadPQ mostra il giorno con l'iniziale maiuscola (QLocale).
    let mut chars = raw.chars();
    let day = chars
        .next()
        .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default();
    format!("{} {day} {}", now.format("%Y-%m-%d"), now.format("%H:%M"))
}

/// Legge RAM e CPU; `None` fuori da Linux o se `/proc` manca.
pub fn sample(previous: Option<CpuSample>) -> (Option<Usage>, Option<CpuSample>) {
    let now = Instant::now();
    let read = |path: &str| std::fs::read_to_string(path).ok();
    let ram = read("/proc/self/statm").and_then(|s| parse_statm_mb(&s, 4096));
    let memory = read("/proc/meminfo").and_then(|s| parse_meminfo_gb(&s));
    let ticks = read("/proc/self/stat").and_then(|s| parse_stat_ticks(&s));
    let system = read("/proc/stat").and_then(|s| parse_cpu_totals(&s));
    let (Some(app_mb), Some((used_gb, total_gb)), Some(ticks), Some(system)) =
        (ram, memory, ticks, system)
    else {
        return (None, None);
    };
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    // Al primo campione non c'è intervallo: zero, come psutil.
    let (mut app_cpu, mut system_cpu) = (0.0, 0.0);
    if let Some(before) = previous {
        #[allow(clippy::cast_precision_loss)]
        {
            app_cpu = cpu_percent(before, ticks, now, 100.0) / cores as f64;
            let total = system.1.saturating_sub(before.system.1);
            if total > 0 {
                system_cpu = system.0.saturating_sub(before.system.0) as f64 / total as f64 * 100.0;
            }
        }
    }
    let usage = Usage {
        app_mb,
        used_gb,
        total_gb,
        app_cpu,
        system_cpu,
    };
    (
        Some(usage),
        Some(CpuSample {
            ticks,
            at: now,
            system,
        }),
    )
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
        let before = CpuSample {
            ticks: 100,
            at,
            system: (0, 0),
        };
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
        assert_eq!(clock_text(t), "2026-12-10 Giovedì 17:05");
    }

    #[test]
    fn resources_read_like_notepadpq() {
        let meminfo = "MemTotal:       32505856 kB\nMemFree: 1 kB\nMemAvailable:   26109542 kB\n";
        let (used, total) = parse_meminfo_gb(meminfo).unwrap();
        assert!((used - 6.1).abs() < 0.01 && (total - 31.0).abs() < 0.01);
        assert_eq!(
            parse_cpu_totals("cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1 1 1 1\n"),
            Some((150, 1000))
        );
        let usage = Usage {
            app_mb: 75.3,
            used_gb: used,
            total_gb: total,
            app_cpu: 1.24,
            system_cpu: 3.4,
        };
        assert_eq!(usage.line(), "RAM: 75 MB / 6.1 / 31 GB | CPU: 1.2% / 3%");
        assert_eq!(
            usage.tooltip(),
            "RAM applicazione:  75.3 MB\nRAM usata sistema: 6.10 GB\nRAM totale:        31.00 GB\nCPU applicazione:  1.24%\nCPU sistema:       3.4%"
        );
    }

    #[test]
    fn reads_this_process() {
        let (first, sample1) = sample(None);
        assert!(first.is_some_and(|u| u.app_mb > 0.0 && u.total_gb > u.used_gb));
        let (second, _) = sample(sample1);
        assert!(second.is_some_and(|u| u.line().contains("CPU: ")));
    }
}

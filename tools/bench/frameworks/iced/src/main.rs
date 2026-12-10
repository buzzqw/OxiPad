use std::fs::File;
use std::time::{Duration, Instant};

use iced::widget::{column, text};
use iced::{Element, Subscription, Task, Theme};
use memmap2::Mmap;

const LINES: u64 = 50;
const JUMPS: usize = 200;

#[derive(Debug, Clone)]
enum Msg {
    Jump,
    Frame(Instant),
}

struct Bench {
    map: Mmap,
    line_count: u64,
    first: u64,
    t0: Instant,
    started: bool,
    first_frame: Option<f64>,
    req: Option<Instant>,
    view_seen: std::cell::Cell<bool>,
    lat: Vec<f64>,
}

impl Bench {
    fn new(t0: Instant) -> Self {
        let path = std::env::var("PQ_BENCH_FILE").expect("PQ_BENCH_FILE");
        let file = File::open(path).expect("open");
        let map = unsafe { Mmap::map(&file).expect("mmap") };
        let line_count = (map.len() / 64) as u64;
        Self { map, line_count, first: 0, t0, started: false, first_frame: None, req: None, view_seen: std::cell::Cell::new(false), lat: Vec::new() }
    }
    fn line(&self, index: u64) -> String {
        let start = (index * 64) as usize;
        let text = std::str::from_utf8(&self.map[start..start + 63]).unwrap_or("");
        format!("{index:08} {text}")
    }
    fn report(&self, now: Instant) {
        let mut lat = self.lat.clone();
        lat.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let p = |q: f64| lat[((lat.len() as f64 - 1.0) * q) as usize];
        let rss = std::fs::read_to_string("/proc/self/status").ok()
            .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).map(str::to_string))
            .unwrap_or_default();
        println!(
            "RESULT {{\"framework\":\"iced\",\"file_bytes\":{},\"lines\":{},\"first_frame_ms\":{:.2},\"n\":{},\"p50_ms\":{:.2},\"p95_ms\":{:.2},\"max_ms\":{:.2},\"rss\":\"{}\",\"total_ms\":{:.1}}}",
            self.map.len(), self.line_count, self.first_frame.unwrap_or(-1.0), lat.len(),
            p(0.50), p(0.95), *lat.last().unwrap(), rss.trim(), (now - self.t0).as_secs_f64() * 1000.0
        );
        std::process::exit(0);
    }
}

fn main() -> iced::Result {
    let t0 = Instant::now();
    iced::application(move || Bench::new(t0), update, view)
        .title("oxi-bench-iced")
        .theme(theme)
        .window_size((1200.0, 800.0))
        .subscription(subscription)
        .run()
}

fn theme(_: &Bench) -> Theme { Theme::Dark }

fn subscription(_: &Bench) -> Subscription<Msg> {
    Subscription::batch([
        iced::time::every(Duration::from_millis(16)).map(|_| Msg::Jump),
        iced::window::frames().map(Msg::Frame),
    ])
}

fn update(state: &mut Bench, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Frame(now) => {
            if state.first_frame.is_none() {
                state.first_frame = Some((now - state.t0).as_secs_f64() * 1000.0);
                state.started = true;
            }
            if state.view_seen.replace(false) {
                if let Some(req) = state.req.take() {
                    state.lat.push((now - req).as_secs_f64() * 1000.0);
                    if state.lat.len() >= JUMPS {
                        state.report(now);
                    }
                }
            }
        }
        Msg::Jump => {
            if state.started && state.req.is_none() && state.line_count > LINES {
                state.req = Some(Instant::now());
                state.view_seen.set(false);
                state.first = (state.first + 1_234_567) % (state.line_count - LINES);
            }
        }
    }
    Task::none()
}

fn view(state: &Bench) -> Element<'_, Msg> {
    if state.req.is_some() {
        state.view_seen.set(true);
    }
    let end = (state.first + LINES).min(state.line_count);
    let mut lines = column![];
    for index in state.first..end {
        lines = lines.push(text(state.line(index)).size(14));
    }
    lines.into()
}

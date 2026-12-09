use std::fs::File;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, Window, WindowBounds, WindowOptions, div, px, rgb, size,
};
use gpui_platform::application;
use memmap2::Mmap;

const LINES: u64 = 50;
const JUMPS: usize = 200;

struct Bench {
    map: Mmap,
    line_count: u64,
    first: u64,
    t0: Instant,
    started: bool,
    first_frame: Option<f64>,
    req: Option<Instant>,
    lat: Vec<f64>,
}

impl Bench {
    fn new(t0: Instant, cx: &mut Context<Self>) -> Self {
        let path = std::env::var("PQ_BENCH_FILE").expect("PQ_BENCH_FILE");
        let file = File::open(path).expect("open");
        let map = unsafe { Mmap::map(&file).expect("mmap") };
        let line_count = (map.len() / 64) as u64;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(16)).await;
                let ok = this.update(cx, |state, cx| {
                    if state.started && state.req.is_none() && state.line_count > LINES {
                        state.req = Some(Instant::now());
                        state.first = (state.first + 1_234_567) % (state.line_count - LINES);
                        cx.notify();
                    }
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            map,
            line_count,
            first: 0,
            t0,
            started: false,
            first_frame: None,
            req: None,
            lat: Vec::new(),
        }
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
        let rss = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).map(str::to_string))
            .unwrap_or_default();
        println!(
            "RESULT {{\"framework\":\"gpui\",\"file_bytes\":{},\"lines\":{},\"first_frame_ms\":{:.2},\"n\":{},\"p50_ms\":{:.2},\"p95_ms\":{:.2},\"max_ms\":{:.2},\"rss\":\"{}\",\"total_ms\":{:.1}}}",
            self.map.len(),
            self.line_count,
            self.first_frame.unwrap_or(-1.0),
            lat.len(),
            p(0.50),
            p(0.95),
            *lat.last().unwrap(),
            rss.trim(),
            (now - self.t0).as_secs_f64() * 1000.0
        );
        std::process::exit(0);
    }
}

impl Render for Bench {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        if self.first_frame.is_none() {
            self.first_frame = Some((now - self.t0).as_secs_f64() * 1000.0);
            self.started = true;
        }
        if let Some(req) = self.req.take() {
            self.lat.push((now - req).as_secs_f64() * 1000.0);
            if self.lat.len() >= JUMPS {
                self.report(now);
            }
        }
        let end = (self.first + LINES).min(self.line_count);
        let mut lines = div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(0xffffff));
        for index in self.first..end {
            lines = lines.child(div().text_sm().child(self.line(index).to_string()));
        }
        lines
    }
}

fn main() {
    let t0 = Instant::now();
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1200.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_, cx| cx.new(move |cx| Bench::new(t0, cx)),
        )
        .detach();
        cx.activate(true);
    });
}

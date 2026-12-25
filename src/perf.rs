//! The PERFORMANCE tab of SYS: the game's own performance and connection figures, which it sends once a
//! second while Game Telemetry Debug Info is on, with two minutes of history.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use eframe::egui::{Align, Layout, RichText, Ui, vec2};
use sc_telemetry_proto::v1::{GameDebugInfo, TelemetryStreamResponse};

use crate::read::{Level, Reading, reading};
use crate::theme::{self, AMBER, BRIGHT, CYAN, DIM, FAINT, GREY, MUTED, sans};
use crate::widgets::{bar, graph, pair, readout, section};

/// How many samples the graphs hold: one a second for two minutes.
pub const SPAN: usize = 120;

/// The game refreshes the figures once a second; keep one sample a second.
const EVERY: Duration = Duration::from_secs(1);

/// A pause longer than this leaves a gap in the graphs.
const GAP_AFTER: Duration = Duration::from_millis(2500);

/// The figures the graphs draw, from one refresh. `None` is a gap or a figure the game left out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub fps: Option<f32>,
    pub server_fps: Option<f32>,
    pub ping_ms: Option<f32>,
}

/// The last two minutes of figures, kept whatever page is showing.
#[derive(Debug, Default)]
pub struct History {
    samples: VecDeque<Sample>,
    last: Option<Instant>,
}

impl History {
    /// Keeps the frame's figures if a second has passed since the last ones kept. After a pause
    /// (the option turned off, the game gone) it leaves a gap first.
    pub fn record(&mut self, frame: &TelemetryStreamResponse, now: Instant) {
        let Some(debug) = debug(frame) else {
            return;
        };
        if let Some(last) = self.last {
            let since = now.saturating_duration_since(last);
            if since < EVERY {
                return;
            }
            if since > GAP_AFTER {
                self.push(Sample::default());
            }
        }
        self.last = Some(now);
        self.push(Sample {
            fps: Some(debug.fps),
            server_fps: debug.server.as_ref().map(|s| s.fps),
            ping_ms: debug.network.as_ref().map(|n| n.ping_ms),
        });
    }

    fn push(&mut self, sample: Sample) {
        self.samples.push_back(sample);
        while self.samples.len() > SPAN {
            self.samples.pop_front();
        }
    }

    pub fn samples(&self) -> impl Iterator<Item = &Sample> {
        self.samples.iter()
    }

    fn series(&self, pick: impl Fn(&Sample) -> Option<f32>) -> Vec<Option<f32>> {
        self.samples.iter().map(pick).collect()
    }
}

pub fn debug(frame: &TelemetryStreamResponse) -> Option<&GameDebugInfo> {
    frame.game.as_ref()?.debug.as_ref()
}

/// Which part of the machine holds the frame rate back: the slowest of the main thread, the
/// render thread and the GPU.
pub fn limit(main_ms: f32, render_ms: f32, gpu_ms: Option<f32>) -> Option<&'static str> {
    let parts = [
        ("MAIN THREAD", Some(main_ms)),
        ("RENDER THREAD", Some(render_ms)),
        ("GPU", gpu_ms),
    ];
    parts
        .into_iter()
        .filter_map(|(name, ms)| Some((name, ms.filter(|ms| ms.is_finite() && *ms > 0.0)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(name, _)| name)
}

/// A data rate in bits a second, in the largest unit that keeps it above one.
pub fn rate(bits_per_second: u32) -> String {
    let bits = f64::from(bits_per_second);
    if bits >= 1_000_000.0 {
        format!("{:.2} Mbit/s", bits / 1_000_000.0)
    } else if bits >= 1_000.0 {
        format!("{:.0} kbit/s", bits / 1_000.0)
    } else {
        format!("{bits_per_second} bit/s")
    }
}

/// A whole number with commas between the thousands.
pub fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The top of a graph's scale: the highest value, at least `floor`, rounded up to `step`.
pub fn scale_top(values: impl Iterator<Item = f32>, floor: f32, step: f32) -> f32 {
    let high = values.filter(|v| v.is_finite()).fold(floor, f32::max);
    (high / step).ceil() * step
}

fn plain(text: String, fraction: Option<f64>, level: Level) -> Reading {
    Reading {
        text,
        number: None,
        fraction,
        level,
    }
}

pub fn page(ui: &mut Ui, frame: &TelemetryStreamResponse, history: &History) {
    let Some(debug) = debug(frame) else {
        off(ui);
        return;
    };
    let total = ui.available_width();
    let gap = 18.0;
    let left = ((total - gap) * 0.58).floor();
    let right = total - gap - left;
    let height = ui.available_height();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(left, height), Layout::top_down(Align::Min), |ui| {
            ui.set_width(left);
            frame_rate(ui, frame, debug, history);
        });
        ui.add_space(gap - ui.spacing().item_spacing.x);
        ui.allocate_ui_with_layout(vec2(right, height), Layout::top_down(Align::Min), |ui| {
            ui.set_width(right);
            connection(ui, frame, debug, history);
        });
    });
}

fn frame_rate(ui: &mut Ui, frame: &TelemetryStreamResponse, debug: &GameDebugInfo, history: &History) {
    let width = ui.available_width();
    section(ui, "FRAME RATE");
    ui.horizontal(|ui| {
        let w = (width - 2.0 * ui.spacing().item_spacing.x) / 3.0;
        readout(ui, w, "CLIENT", reading(frame, "fps").as_ref(), theme::BIG);
        readout(
            ui,
            w,
            "FRAME TIME",
            reading(frame, "frame_ms").as_ref(),
            theme::MID,
        );
        readout(ui, w, "SERVER", reading(frame, "server_fps").as_ref(), theme::MID);
    });
    let top = scale_top(
        history.samples().flat_map(|s| [s.fps, s.server_fps]).flatten(),
        60.0,
        30.0,
    );
    let guides: Vec<f32> = [30.0, 60.0, 120.0, 240.0]
        .into_iter()
        .filter(|g| *g < top)
        .collect();
    let client = history.series(|s| s.fps);
    let server = history.series(|s| s.server_fps);
    graph(
        ui,
        vec2(width, 118.0),
        SPAN,
        top,
        &guides,
        &[(&server, GREY), (&client, CYAN)],
    );
    ui.horizontal(|ui| {
        let small = |t: &str, c| RichText::new(t).font(sans(theme::SMALL)).color(c);
        ui.label(small("━ CLIENT", CYAN));
        ui.label(small("━ SERVER", GREY));
        ui.label(small("frames a second, last two minutes", DIM));
    });
    section(ui, "THREADS");
    let gpu = debug.gpu_ms;
    let slowest = [debug.main_thread_ms, debug.render_thread_ms, gpu.unwrap_or(0.0)]
        .into_iter()
        .fold(debug.frame_time_ms.max(1.0), f32::max);
    for (name, ms) in [
        ("MAIN THREAD", Some(debug.main_thread_ms)),
        ("RENDER THREAD", Some(debug.render_thread_ms)),
        ("GPU", gpu),
    ] {
        let shown = ms.map(|ms| {
            plain(
                format!("{ms:.1} ms"),
                Some(f64::from(ms / slowest)),
                Level::Normal,
            )
        });
        bar(ui, width, name, shown.as_ref());
    }
    let verdict = limit(debug.main_thread_ms, debug.render_thread_ms, gpu)
        .map(|name| plain(name.to_owned(), None, Level::Normal));
    readout(
        ui,
        width,
        "SLOWEST, HOLDING THE FRAME RATE",
        verdict.as_ref(),
        theme::BODY,
    );
}

fn connection(ui: &mut Ui, frame: &TelemetryStreamResponse, debug: &GameDebugInfo, history: &History) {
    let width = ui.available_width();
    let half = (width - ui.spacing().item_spacing.x) / 2.0;
    section(ui, "VIDEO MEMORY");
    let vram = debug.vram.as_ref().map(|v| {
        let fraction = (v.budget_mb > 0).then(|| f64::from(v.used_mb) / f64::from(v.budget_mb));
        let level = if fraction.is_some_and(|f| f >= 0.9) {
            Level::Warning
        } else {
            Level::Normal
        };
        let text = format!("{} / {} MB", thousands(v.used_mb), thousands(v.budget_mb));
        plain(text, fraction, level)
    });
    bar(ui, width, "USED / BUDGET", vram.as_ref());
    section(ui, "NETWORK");
    ui.horizontal(|ui| {
        readout(ui, half, "PING", reading(frame, "ping").as_ref(), theme::MID);
        readout(
            ui,
            half,
            "PACKET LOSS",
            reading(frame, "packet_loss").as_ref(),
            theme::MID,
        );
    });
    let net = debug.network.as_ref();
    ui.horizontal(|ui| {
        let down = net.map(|n| plain(rate(n.bits_per_second_in), None, Level::Normal));
        let up = net.map(|n| plain(rate(n.bits_per_second_out), None, Level::Normal));
        readout(ui, half, "IN", down.as_ref(), theme::BODY);
        readout(ui, half, "OUT", up.as_ref(), theme::BODY);
    });
    let ping = history.series(|s| s.ping_ms);
    let top = scale_top(ping.iter().flatten().copied(), 100.0, 50.0);
    let guides: Vec<f32> = [50.0, 100.0, 200.0].into_iter().filter(|g| *g < top).collect();
    graph(ui, vec2(width, 52.0), SPAN, top, &guides, &[(&ping, CYAN)]);
    section(ui, "SERVER");
    let server = debug.server.as_ref();
    ui.horizontal(|ui| {
        let spread = server.map(|s| {
            let text = format!("{:.0}–{:.0} ms", s.min_frame_time_ms, s.max_frame_time_ms);
            plain(text, None, Level::Normal)
        });
        let hitches = server.map(|s| {
            let level = if s.hitch_count > 0 {
                Level::Warning
            } else {
                Level::Normal
            };
            plain(s.hitch_count.to_string(), None, level)
        });
        readout(ui, half, "FRAME TIME", spread.as_ref(), theme::BODY);
        readout(ui, half, "HITCHES", hitches.as_ref(), theme::BODY);
    });
    let shard = debug.shard_name.as_deref().or(debug.shard_id.as_deref());
    pair(
        ui,
        "SHARD",
        shard.unwrap_or("—"),
        if shard.is_some() { BRIGHT } else { FAINT },
    );
    let universe = chrono::DateTime::from_timestamp_millis(debug.universe_time_unix_ms)
        .filter(|_| debug.universe_time_unix_ms != 0)
        .map(|t| t.format("%Y-%m-%d %H:%M").to_string());
    pair(
        ui,
        "UNIVERSE",
        universe.as_deref().unwrap_or("—"),
        if universe.is_some() { BRIGHT } else { FAINT },
    );
}

/// The page while the game sends no figures: what to turn on.
fn off(ui: &mut Ui) {
    ui.add_space(30.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("NO PERFORMANCE DATA")
                .font(sans(theme::BIG))
                .color(AMBER),
        );
        ui.add_space(12.0);
        for text in [
            "The game sends its performance figures only while",
            "Game Telemetry Debug Info is on. In Star Citizen:",
            "Options › Comms, FOIP, VR & Head Tracking › Game Telemetry Debug Info: Yes",
        ] {
            ui.label(RichText::new(text).color(BRIGHT));
        }
        ui.add_space(6.0);
        ui.label(RichText::new("or in user.cfg:  server.game.telemetry.debug.displayinfo = 1").color(MUTED));
        ui.add_space(12.0);
        ui.label(
            RichText::new(
                "Then this page shows the frame rate, thread and GPU times, video memory, ping, \
                 packet loss, data rates, the server's frame rate and the shard, once a second.",
            )
            .font(sans(theme::SMALL + 1.0))
            .color(DIM),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn history_keeps_one_sample_a_second() {
        let mut history = History::default();
        let start = Instant::now();
        let frame = demo::frame_at(30.0, 1);
        for tenth in 0..=30 {
            history.record(&frame, start + Duration::from_millis(tenth * 100));
        }
        assert_eq!(history.samples().count(), 4, "at 0, 1, 2 and 3 seconds");
        assert!(history.samples().all(|s| s.fps.is_some() && s.ping_ms.is_some()));
    }

    #[test]
    fn history_leaves_a_gap_after_a_pause_and_holds_two_minutes() {
        let mut history = History::default();
        let start = Instant::now();
        let frame = demo::frame_at(30.0, 1);
        history.record(&frame, start);
        history.record(&frame, start + Duration::from_secs(10));
        let gaps = history.samples().filter(|s| s.fps.is_none()).count();
        assert_eq!((history.samples().count(), gaps), (3, 1));
        for second in 11..400 {
            history.record(&frame, start + Duration::from_secs(second));
        }
        assert_eq!(history.samples().count(), SPAN);
    }

    #[test]
    fn history_skips_frames_without_figures() {
        let mut history = History::default();
        history.record(&TelemetryStreamResponse::default(), Instant::now());
        assert_eq!(history.samples().count(), 0);
    }

    #[test]
    fn the_slowest_part_holds_the_frame_rate() {
        assert_eq!(limit(11.2, 9.1, Some(15.9)), Some("GPU"));
        assert_eq!(limit(18.0, 9.1, Some(12.0)), Some("MAIN THREAD"));
        assert_eq!(limit(8.0, 13.0, None), Some("RENDER THREAD"));
        assert_eq!(limit(0.0, 0.0, None), None);
    }

    #[test]
    fn figures_read_well() {
        assert_eq!(rate(1_850_000), "1.85 Mbit/s");
        assert_eq!(rate(240_000), "240 kbit/s");
        assert_eq!(rate(800), "800 bit/s");
        assert_eq!(thousands(9_420), "9,420");
        assert_eq!(thousands(15_800), "15,800");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_000_000), "1,000,000");
        assert!((scale_top([41.0, 72.5].into_iter(), 60.0, 30.0) - 90.0).abs() < f32::EPSILON);
        assert!((scale_top(std::iter::empty(), 60.0, 30.0) - 60.0).abs() < f32::EPSILON);
    }
}

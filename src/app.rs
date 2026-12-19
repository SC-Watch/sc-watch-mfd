//! The window: soft keys along the top, the page in the middle, the link status along the bottom.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Frame, Key, Layout, Margin, RichText, Stroke, Ui,
};
use sc_telemetry_client::stream::ConnectionStatus;
use sc_telemetry_proto::v1::TelemetryStreamResponse;

use crate::link::{Link, Source};
use crate::pages::{self, Page, View};
use crate::report::{self, Report, Seen};
use crate::theme::{self, AMBER, BG, DIM, FAINT, GREEN, LINE, PANEL, RED, WHITE, mono};

/// With no new frame for this long while connected, the values on screen are old.
const STALE_AFTER: Duration = Duration::from_millis(1500);

pub struct Settings {
    pub addr: String,
    pub game_folders: Vec<std::path::PathBuf>,
    pub page: Option<Page>,
    /// Start the built-in demo from this many seconds into the flight.
    pub demo: Option<f64>,
}

pub struct App {
    link: Link,
    report: Report,
    page: Page,
    auto: bool,
    typed: String,
    typed_error: Option<String>,
    last_sequence: Option<u64>,
    last_new_frame: Instant,
    rate_from: Option<(Instant, u64)>,
    rate: f64,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        theme::install(&cc.egui_ctx);
        report::say(&format!(
            "SC Watch MFD {} started. Unofficial; it only reads the game's telemetry.",
            env!("CARGO_PKG_VERSION")
        ));
        let mut link = Link::new(settings.addr, settings.game_folders);
        match settings.demo {
            #[cfg(feature = "demo")]
            Some(from) => link.start_demo(from),
            // `main` refuses --demo in a build without the demo.
            #[cfg(not(feature = "demo"))]
            Some(_) | None => link.connect_automatically(),
            #[cfg(feature = "demo")]
            None => link.connect_automatically(),
        }
        Self {
            link,
            report: Report::default(),
            page: settings.page.unwrap_or(Page::System),
            auto: settings.page.is_none(),
            typed: String::new(),
            typed_error: None,
            last_sequence: None,
            last_new_frame: Instant::now(),
            rate_from: None,
            rate: 0.0,
        }
    }

    /// Prints what changed in the link, for a terminal or SC All-In-One's Output card.
    fn tell(&mut self, status: &ConnectionStatus) {
        let actions = self.link.actions();
        let seen = Seen {
            addr: &self.link.addr,
            status,
            source: self.link.source.as_ref(),
            problem: self.link.problem.as_deref(),
            actions: actions.as_deref(),
        };
        for line in self.report.changes(&seen) {
            report::say(&line);
        }
    }

    /// Notes when the sequence number last moved, and the frame rate over the last second.
    fn watch_sequence(&mut self, frame: Option<&TelemetryStreamResponse>) {
        let sequence = frame.and_then(|f| f.header.as_ref()).map(|h| h.sequence);
        let now = Instant::now();
        if sequence != self.last_sequence {
            self.last_sequence = sequence;
            self.last_new_frame = now;
        }
        match (sequence, self.rate_from) {
            (Some(seq), Some((since, first))) if seq >= first => {
                let elapsed = now.duration_since(since).as_secs_f64();
                if elapsed >= 1.0 {
                    #[allow(clippy::cast_precision_loss)]
                    let frames = (seq - first) as f64;
                    self.rate = frames / elapsed;
                    self.rate_from = Some((now, seq));
                }
            }
            (Some(seq), _) => self.rate_from = Some((now, seq)),
            (None, _) => {
                self.rate_from = None;
                self.rate = 0.0;
            }
        }
    }

    fn stale(&self, status: &ConnectionStatus) -> bool {
        *status == ConnectionStatus::Connected
            && self.last_sequence.is_some()
            && self.last_new_frame.elapsed() > STALE_AFTER
    }

    fn keys(&mut self, ui: &Ui) {
        ui.ctx().input(|i| {
            let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
            for (key, page) in digits.into_iter().zip(Page::ALL) {
                if i.key_pressed(key) {
                    self.page = page;
                    self.auto = false;
                }
            }
            if i.key_pressed(Key::A) {
                self.auto = true;
            }
        });
    }

    fn soft_keys(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for page in Page::ALL {
                if soft_key(ui, page.key(), self.page == page, !self.auto && self.page == page).clicked() {
                    self.page = page;
                    self.auto = false;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if soft_key(ui, "AUTO", self.auto, self.auto).clicked() {
                    self.auto = true;
                }
            });
        });
    }

    fn status_bar(&self, ui: &mut Ui, status: &ConnectionStatus, stale: bool) {
        let (word, colour) = match status {
            _ if stale => ("STALE", AMBER),
            ConnectionStatus::Connected => ("LINK", GREEN),
            ConnectionStatus::Connecting => ("CONNECTING", AMBER),
            ConnectionStatus::Unauthenticated => ("REFUSED", RED),
            ConnectionStatus::Disconnected { .. } | ConnectionStatus::Stale => ("NO LINK", RED),
        };
        ui.horizontal(|ui| {
            let pill = RichText::new(format!(" {word} "))
                .font(mono(theme::SMALL))
                .color(BG)
                .background_color(colour);
            ui.label(pill);
            let source = self
                .link
                .source
                .as_ref()
                .map_or_else(|| "no passphrase".to_owned(), Source::describe);
            ui.label(
                RichText::new(format!("{}  ·  {source}", self.link.addr))
                    .font(mono(theme::SMALL))
                    .color(DIM),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("unofficial fan tool")
                        .font(mono(theme::SMALL))
                        .color(FAINT),
                );
                if let Some(seq) = self.last_sequence {
                    let text = format!("#{seq}  {:.0} Hz", self.rate);
                    ui.label(RichText::new(text).font(mono(theme::SMALL)).color(DIM));
                }
            });
        });
    }

    fn link_lines(&self, status: &ConnectionStatus) -> Vec<(&'static str, String)> {
        let state = match status {
            ConnectionStatus::Connected => "connected".to_owned(),
            ConnectionStatus::Connecting => "connecting".to_owned(),
            ConnectionStatus::Unauthenticated => "passphrase refused".to_owned(),
            ConnectionStatus::Disconnected { last_error: Some(e) } => format!("down: {e}"),
            ConnectionStatus::Disconnected { last_error: None } | ConnectionStatus::Stale => {
                "down".to_owned()
            }
        };
        let mut lines = vec![
            ("ADDRESS", self.link.addr.clone()),
            (
                "PASS",
                self.link
                    .source
                    .as_ref()
                    .map_or_else(|| "none".to_owned(), Source::describe),
            ),
            ("STATE", state),
            ("RATE", format!("{:.1} frames/s", self.rate)),
            ("ACTIONS", actions_line(self.link.actions().as_deref())),
        ];
        if let Some(Source::Profile { file, .. }) = &self.link.source {
            lines.push(("PROFILE", file.display().to_string()));
        }
        lines
    }

    /// The screen when there are no frames: why, and what the player can do.
    fn no_link(&mut self, ui: &mut Ui, status: &ConnectionStatus) {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            let (title, colour, lines): (&str, Color32, Vec<String>) = match status {
                ConnectionStatus::Unauthenticated => (
                    "PASSPHRASE REFUSED",
                    RED,
                    vec![
                        "The game refused the passphrase.".to_owned(),
                        "In Star Citizen, open Options › Comms, FOIP, VR & Head Tracking,".to_owned(),
                        "copy the telemetry passphrase and paste it below.".to_owned(),
                    ],
                ),
                ConnectionStatus::Connecting => ("CONNECTING", AMBER, vec![format!("Calling the game at {}…", self.link.addr)]),
                ConnectionStatus::Connected => ("WAITING FOR DATA", AMBER, vec!["Connected. Waiting for the first frame.".to_owned()]),
                _ if !self.link.has_passphrase() && self.link.source.is_none() => (
                    "NO PASSPHRASE",
                    AMBER,
                    vec![
                        self.link.problem.clone().unwrap_or_else(|| "No passphrase yet.".to_owned()),
                        "Paste the passphrase from Options › Comms, FOIP, VR & Head Tracking,".to_owned(),
                        "or start the game once with telemetry on so the MFD can find it.".to_owned(),
                    ],
                ),
                ConnectionStatus::Disconnected { last_error } => (
                    "NO LINK",
                    RED,
                    vec![
                        format!("The game does not answer at {}.", self.link.addr),
                        "Start Star Citizen and turn telemetry on in Options › Comms, FOIP, VR & Head Tracking.".to_owned(),
                        last_error.clone().unwrap_or_default(),
                    ],
                ),
                ConnectionStatus::Stale => ("NO LINK", RED, Vec::new()),
            };
            ui.label(RichText::new(title).font(mono(theme::BIG)).color(colour));
            ui.add_space(10.0);
            for line in lines.iter().filter(|l| !l.is_empty()) {
                ui.label(RichText::new(line).color(WHITE));
            }
            let ask = *status == ConnectionStatus::Unauthenticated
                || (self.link.source.is_none() && self.link.problem.is_some());
            if ask && self.link.source != Some(Source::Demo) {
                ui.add_space(16.0);
                self.passphrase_prompt(ui);
            }
        });
    }

    fn passphrase_prompt(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let width = 300.0;
            ui.add_space(((ui.available_width() - width - 110.0) / 2.0).max(0.0));
            let edit = egui::TextEdit::singleline(&mut self.typed)
                .password(true)
                .hint_text("passphrase")
                .desired_width(width);
            let response = ui.add(edit);
            let entered = response.lost_focus() && ui.ctx().input(|i| i.key_pressed(Key::Enter));
            if ui.button("CONNECT").clicked() || entered {
                match self.link.connect_typed(&self.typed) {
                    Ok(()) => self.typed_error = None,
                    Err(e) => self.typed_error = Some(e),
                }
                // Keep the passphrase only inside the link, not in the text box.
                self.typed.clear();
            }
        });
        if let Some(error) = &self.typed_error {
            ui.label(RichText::new(error).color(AMBER));
        }
        ui.label(
            RichText::new("The passphrase is kept in memory only, never written to disk.")
                .font(mono(theme::SMALL))
                .color(DIM),
        );
    }
}

/// What the game offered when the session connected: the MFD lists actions, it doesn't send them.
fn actions_line(actions: Option<&[sc_telemetry_proto::v1::TriggerableAction]>) -> String {
    match actions {
        None => "—".to_owned(),
        Some([]) => "none offered (Game Telemetry Actions off?)".to_owned(),
        Some(list) => {
            let holdable = list.iter().filter(|a| a.holdable).count();
            format!("{} offered, {holdable} holdable", list.len())
        }
    }
}

fn soft_key(ui: &mut Ui, text: &str, selected: bool, pinned: bool) -> egui::Response {
    let (fill, colour) = if selected { (GREEN, BG) } else { (PANEL, GREEN) };
    let stroke = if pinned {
        Stroke::new(1.5, WHITE)
    } else {
        Stroke::new(1.0, LINE)
    };
    let button = egui::Button::new(RichText::new(text).font(mono(theme::BODY)).color(colour))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(3))
        .min_size(egui::vec2(72.0, 30.0));
    ui.add(button)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.link.tick();
        let status = self.link.status();
        self.tell(&status);
        let frame = self.link.frame();
        self.watch_sequence(frame.as_ref());
        let stale = self.stale(&status);
        if self.auto
            && let Some(frame) = &frame
        {
            self.page = pages::auto_page(frame);
        }
        self.keys(ui);

        let bar = Frame::new().fill(PANEL).inner_margin(Margin::symmetric(10, 6));
        egui::Panel::top("soft_keys")
            .frame(bar)
            .show(ui, |ui| self.soft_keys(ui));
        egui::Panel::bottom("status")
            .frame(bar)
            .show(ui, |ui| self.status_bar(ui, &status, stale));
        let body = Frame::new().fill(BG).inner_margin(Margin::same(12));
        egui::CentralPanel::default()
            .frame(body)
            .show(ui, |ui| match &frame {
                Some(frame) => {
                    let contract = self.link.contract();
                    let link = self.link_lines(&status);
                    let view = View {
                        frame,
                        contract: contract.as_ref(),
                        link: &link,
                    };
                    pages::draw(ui, self.page, &view);
                    if stale {
                        let rect = ui.max_rect();
                        ui.painter().text(
                            rect.right_top(),
                            Align2::RIGHT_TOP,
                            "NO NEW DATA",
                            mono(theme::MID),
                            AMBER,
                        );
                    }
                }
                None => self.no_link(ui, &status),
            });

        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
}

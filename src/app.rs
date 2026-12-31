//! The window: soft keys along the top, the page in the middle with its buttons under it, the
//! page's title bar and the link status along the bottom.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Key, Layout, Margin, Rect, RichText, ScrollArea, Stroke, Ui,
    UiBuilder,
};

use crate::perf::History;
use sc_telemetry_client::stream::ConnectionStatus;
use sc_telemetry_proto::v1::TelemetryStreamResponse;

use crate::alert;
use crate::blueprints::{self, Ask, Blueprints};
use crate::buttons::Hand;
use crate::cockpit::Cockpit;
use crate::config;
use crate::control::{Desk, Game, ship};
use crate::controls;
use crate::cstone::{self, Finder};
use crate::deck::{self, Keys, Situation, Tap, Watch};
use crate::demo;
use crate::emotes;
use crate::facts::Facts;
use crate::focus::Focus;
use crate::foot::{self, Foot};
use crate::gamelog::{Follower, Status};
use crate::hangar::Hangar;
use crate::link::{Link, Source};
use crate::mining::{self, Mining};
use crate::missions::{self, Missions};
use crate::pages::{self, Page, View};
use crate::received::Watcher;
use crate::report::{self, Report, Seen};
use crate::scale::Scale;
use crate::scan::Scan;
use crate::shops::{self, Shops};
use crate::stash::{self, Stash};
use crate::theme::{
    self, AMBER, BG, BRIGHT, CYAN, DIM, LINE, MUTED, PANEL, RED, ROUND, ROW, TEAL, mono, sans,
};
use crate::touch;
use crate::widgets::{paragraph, tabs, title_bar};

/// With no new frame for this long while connected, the values on screen are old.
const STALE_AFTER: Duration = Duration::from_millis(1500);

pub struct Settings {
    pub addr: String,
    pub game_folders: Vec<std::path::PathBuf>,
    pub page: Option<Page>,
    /// Start the built-in demo from this many seconds into the flight.
    pub demo: Option<f64>,
    /// Read the game's log, for the gear and injuries on the PLT page and the blueprints.
    pub game_log: bool,
    /// The player's folder of ship models, if they gave one.
    pub ship_models: Option<std::path::PathBuf>,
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
    perf: History,
    scale: Scale,
    /// What the player is doing, which picks the buttons, and the page in AUTO.
    watch: Watch,
    keys: Keys,
    desk: Desk,
    hand: Hand,
    tab: config::Tab,
    foot: Foot,
    cockpit: Cockpit,
    /// Reads the game's log. `None` in the demo, and when the player turned it off.
    log: Option<Follower>,
    /// Rocks, lasers and blueprints, or why they aren't there.
    facts: Result<Facts, String>,
    /// What the player hunts, has and mined.
    stash: Stash,
    mining: Mining,
    blueprints: Blueprints,
    missions: Missions,
    shops: Shops,
    /// Finds the blueprints the player received in the game's logs. `None` as for `log`.
    received: Option<Watcher>,
    scan: Scan,
    /// Keeps the game in focus, where the desktop lets the MFD.
    focus: Option<Focus>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings) -> Self {
        theme::install(&cc.egui_ctx);
        touch::install(&cc.egui_ctx);
        // `Scale` takes the zoom keys instead, so they add to the size that fits the window.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        report::say(&format!(
            "SC Watch MFD {} started. Unofficial; it sends the game only what you press.",
            env!("CARGO_PKG_VERSION")
        ));
        let log = (settings.game_log && settings.demo.is_none())
            .then(|| Follower::start(settings.game_folders.clone()));
        let facts = Facts::load();
        if let Err(problem) = &facts {
            report::say(problem);
        }
        let mut mining = Mining::default();
        let stash = if settings.demo.is_some() {
            mining.example();
            demo::stash(unix_ms())
        } else {
            Stash::load(stash::folder().map(|f| f.join("player.json")))
        };
        let shops = if settings.demo.is_some() {
            Shops::new(Finder::new(demo::site(), None), true)
        } else {
            Shops::new(Finder::new(cstone::web(), stash::folder()), false)
        };
        let received = log
            .is_some()
            .then(|| Watcher::start(settings.game_folders.clone(), stash.received().clone()));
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
            perf: History::default(),
            scale: Scale::default(),
            watch: Watch::default(),
            keys: Keys::default(),
            desk: Desk::default(),
            hand: Hand::default(),
            tab: config::Tab::default(),
            foot: Foot::default(),
            cockpit: Cockpit::new(Hangar::new(settings.ship_models)),
            log,
            facts,
            stash,
            mining,
            blueprints: Blueprints::default(),
            missions: Missions::default(),
            shops,
            received,
            scan: Scan::usual(),
            focus: Focus::find(),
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

    fn keyboard(&mut self, ui: &Ui) {
        // Typing a passphrase or a number is not picking pages.
        if ui.ctx().text_edit_focused() || self.typing() {
            return;
        }
        ui.ctx().input(|i| {
            let digits = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ];
            for (key, page) in digits.into_iter().zip(Page::ALL) {
                if i.key_pressed(key) {
                    self.page = page;
                    self.auto = false;
                }
            }
            if i.key_pressed(Key::A) {
                self.auto = true;
            }
            for (key, step) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
                if i.key_pressed(key) {
                    self.page = self.page.step(step);
                    self.auto = false;
                }
            }
        });
    }

    /// Whether the player is typing on the page shown.
    fn typing(&self) -> bool {
        match self.page {
            Page::Mining => self.mining.typing(),
            Page::Blueprints => self.blueprints.typing(),
            Page::Missions => self.missions.typing(),
            Page::Shops => self.shops.typing(),
            _ => false,
        }
    }

    /// The keys along the top. Returns the room between those for the pages and AUTO.
    fn soft_keys(&mut self, ui: &mut Ui) -> Rect {
        let wide = |text: &str| {
            let text = ui
                .painter()
                .layout_no_wrap(text.to_owned(), sans(theme::BODY), BRIGHT);
            text.size().x
        };
        let mut words: Vec<f32> = Page::ALL.iter().map(|p| wide(p.key())).collect();
        words.push(wide("AUTO"));
        let (width, padding) = tops(&words, ui.available_width(), ui.spacing().item_spacing.x);
        ui.horizontal(|ui| {
            ui.spacing_mut().button_padding.x = padding;
            for page in Page::ALL {
                let chosen = self.page.key() == page.key();
                if soft_key(ui, page.key(), chosen, !self.auto && chosen, width).clicked() {
                    self.page = page;
                    self.auto = false;
                }
            }
            let left = ui.cursor().left();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let auto = soft_key(ui, "AUTO", self.auto, self.auto, width);
                if auto.clicked() {
                    self.auto = true;
                    // Typing holds the page, but not against this key.
                    self.mining.leave();
                    self.blueprints.leave();
                    self.missions.leave();
                    self.shops.leave();
                }
                auto.rect.with_min_x(left).with_max_x(auto.rect.left() - 8.0)
            })
            .inner
        })
        .inner
    }

    fn status_bar(&self, ui: &mut Ui, status: &ConnectionStatus, stale: bool) {
        let (word, fill, colour) = match status {
            _ if stale => ("STALE", AMBER, BG),
            ConnectionStatus::Connected => ("LINK", TEAL, BRIGHT),
            ConnectionStatus::Connecting => ("CONNECTING", AMBER, BG),
            ConnectionStatus::Unauthenticated => ("REFUSED", RED, BG),
            ConnectionStatus::Disconnected { .. } | ConnectionStatus::Stale => ("NO LINK", RED, BG),
        };
        ui.horizontal(|ui| {
            let pill = RichText::new(format!(" {word} "))
                .font(mono(theme::SMALL))
                .color(colour)
                .background_color(fill);
            ui.label(pill);
            let source = self
                .link
                .source
                .as_ref()
                .map_or_else(|| "no passphrase".to_owned(), Source::describe);
            ui.label(
                RichText::new(format!("{}  ·  {source}", self.link.addr))
                    .font(mono(theme::SMALL))
                    .color(MUTED),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("unofficial fan tool")
                        .font(sans(theme::SMALL))
                        .color(DIM),
                );
                if let Some(seq) = self.last_sequence {
                    let text = format!("#{seq}  {:.0} Hz", self.rate);
                    ui.label(RichText::new(text).font(mono(theme::SMALL)).color(MUTED));
                }
            });
        });
    }

    /// What the game's log says of the player, or the demo in its place.
    fn game_log(&self, frame: &TelemetryStreamResponse) -> Status {
        match &self.log {
            Some(log) => log.status(),
            None if self.link.source == Some(Source::Demo) => demo::log(frame),
            None => Status::default(),
        }
    }

    /// Whether the player turned the game's log off.
    fn log_off(&self) -> bool {
        self.log.is_none() && self.link.source != Some(Source::Demo)
    }

    fn link_lines(&self, status: &ConnectionStatus, log: &Status) -> Vec<(&'static str, String)> {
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
            (
                "GAME LOG",
                log_line(log, self.log_off(), self.stash.received_count()),
            ),
            ("MODELS", self.cockpit.models()),
        ];
        if let Some(Source::Profile { file, .. }) = &self.link.source {
            lines.push(("PROFILE", file.display().to_string()));
        }
        lines
    }

    /// The page, with its buttons under it.
    fn page(&mut self, ui: &mut Ui, frame: &TelemetryStreamResponse, status: &ConnectionStatus, stale: bool) {
        let now = Instant::now();
        let doing = self.watch.now().unwrap_or(Situation::Menu);
        let deck = deck::of(self.page, doing);
        if deck.is_some() || self.page == Page::Config {
            self.link.look_for_actions();
        }
        let actions = self.link.actions();
        let game = Game {
            frame,
            actions: actions.as_deref().unwrap_or_default(),
            stale,
        };
        let room = ui.available_rect_before_wrap();
        let mut top = room;
        let mut press = None;
        if self.page != Page::Pilot {
            self.foot.wheel.close();
        }
        if self.page != Page::Ship {
            self.cockpit.wheel.close();
        }
        if let Some(deck) = deck {
            let foot = room.with_min_y(room.bottom() - Keys::height(room.height()));
            top = room.with_max_y(foot.top() - 8.0);
            let (keys, desk, hand) = (&mut self.keys, &mut self.desk, &mut self.hand);
            let (wheel, first) = if self.page == Page::Pilot {
                (&mut self.foot.wheel, emotes::GROUPS[0].name)
            } else {
                (&mut self.cockpit.wheel, controls::first(doing))
            };
            ui.scope_builder(UiBuilder::new().max_rect(foot), |ui| {
                match keys.page(ui, deck, room.height(), &game, desk, hand, wheel.open, now) {
                    Some(Tap::Press(pressed)) => press = Some(pressed),
                    Some(Tap::Wheel) if wheel.open => wheel.close(),
                    Some(Tap::Wheel) => wheel.open(first),
                    None => {}
                }
            });
        }
        if self.page.is_of_the_mfd() {
            ui.scope_builder(UiBuilder::new().max_rect(top), |ui| self.gathering(ui, frame));
        }
        let contract = self.link.contract();
        let (log, log_off) = (self.game_log(frame), self.log_off());
        let link = self.link_lines(status, &log);
        let view = View {
            frame,
            contract: contract.as_ref(),
            link: &link,
            perf: &self.perf,
        };
        ui.scope_builder(UiBuilder::new().max_rect(top), |ui| match self.page {
            Page::Config => press = config::page(ui, &mut self.tab, &game, &self.desk, now),
            Page::Ship => {
                let (desk, hand) = (&mut self.desk, &mut self.hand);
                let pressed = self.cockpit.page(ui, doing, &game, desk, hand, now);
                press = pressed.or(press);
            }
            Page::Pilot => {
                let view = foot::View {
                    frame,
                    contract: contract.as_ref(),
                    log: &log,
                    log_off,
                    stale,
                };
                let (desk, hand) = (&mut self.desk, &mut self.hand);
                let emote = self.foot.page(ui, &view, &game, desk, hand, now);
                if std::mem::take(&mut self.foot.contract) {
                    self.missions.open_tracked();
                    self.page = Page::Missions;
                    self.auto = false;
                }
                press = emote.or(press);
            }
            Page::System | Page::Performance => {
                let pages = [Page::System, Page::Performance];
                let chosen = usize::from(self.page == Page::Performance);
                if let Some(i) = tabs(ui, &["STATUS", "PERFORMANCE"], chosen) {
                    self.page = pages[i];
                    self.auto = false;
                }
                ui.add_space(4.0);
                pages::draw(ui, self.page, &view);
                if self.page == Page::System
                    && let Some(focus) = &mut self.focus
                {
                    ui.add_space(8.0);
                    focus.switch(ui);
                }
            }
            // Drawn above.
            Page::Mining | Page::Blueprints | Page::Missions | Page::Shops => {}
            Page::Nav => {
                // What doesn't fit over the buttons in a small window scrolls.
                ScrollArea::vertical()
                    .id_salt("nav")
                    .auto_shrink(false)
                    .show(ui, |ui| pages::draw(ui, Page::Nav, &view));
            }
        });
        self.hand.lift(ui.ctx());
        // The only place that sends anything to the game: a press by the player.
        if let Some(press) = press {
            let answer = self.link.trigger(press.action());
            self.desk.sent(press, answer, now);
        }
    }

    /// The pages for mining, blueprints, missions and shops, which the telemetry has nothing for.
    fn gathering(&mut self, ui: &mut Ui, frame: &TelemetryStreamResponse) {
        if self.page == Page::Shops {
            let view = shops::View {
                frame,
                facts: self.facts.as_ref().ok(),
                now: unix_ms(),
            };
            if let Some(blueprint) = self.shops.page(ui, &view) {
                self.blueprints.open(&blueprint);
                self.page = Page::Blueprints;
            }
            return;
        }
        let facts = match &self.facts {
            Ok(facts) => facts,
            Err(problem) => {
                let text = format!("{problem}\nInstall the MFD again to get it back.");
                let room = ui.available_width();
                let text = paragraph(ui.painter(), &text, sans(theme::BODY), AMBER, room, 6);
                ui.label(text);
                return;
            }
        };
        if self.page == Page::Mining {
            let now = unix_ms();
            let reader = match self.link.source {
                Some(Source::Demo) => &demo::reader(),
                _ => self.scan.look(now),
            };
            self.mining.hear(reader, facts, &self.stash);
            let view = mining::View {
                frame,
                facts,
                reader,
                now,
            };
            self.mining.page(ui, &view, &mut self.stash);
        } else if self.page == Page::Missions {
            let contract = self.link.contract();
            let view = missions::View {
                frame,
                facts,
                contract: contract.as_ref(),
            };
            if let Some(blueprint) = self.missions.page(ui, &view, &mut self.stash) {
                self.blueprints.open(&blueprint);
                self.page = Page::Blueprints;
            }
        } else {
            let sold = |id: &str| self.shops.is_sold(id);
            let view = blueprints::View {
                frame,
                facts,
                sold: &sold,
            };
            match self.blueprints.page(ui, &view, &mut self.stash) {
                Some(Ask::Shops { id, name }) => {
                    self.shops.show(&id, &name);
                    self.page = Page::Shops;
                }
                Some(Ask::Mission { mission, blueprint }) => {
                    self.missions.open(mission, &blueprint);
                    self.page = Page::Missions;
                }
                None => {}
            }
        }
        if let Some(problem) = &self.stash.problem {
            let at = ui.max_rect().center_bottom();
            let painter = ui.painter();
            painter.text(
                at,
                egui::Align2::CENTER_BOTTOM,
                problem,
                sans(theme::SMALL),
                AMBER,
            );
        }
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
            ui.label(RichText::new(title).font(sans(theme::BIG)).color(colour));
            ui.add_space(10.0);
            for line in lines.iter().filter(|l| !l.is_empty()) {
                ui.label(RichText::new(line).color(BRIGHT));
            }
            if self.asks(status) {
                ui.add_space(16.0);
                self.passphrase_prompt(ui);
            }
        });
        if let Some(focus) = &mut self.focus {
            ui.add_space(24.0);
            focus.switch(ui);
        }
    }

    /// Whether the player has to give the passphrase.
    fn asks(&self, status: &ConnectionStatus) -> bool {
        let none = self.link.source.is_none() && self.link.problem.is_some();
        (none || *status == ConnectionStatus::Unauthenticated) && self.link.source != Some(Source::Demo)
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
                .font(sans(theme::SMALL))
                .color(MUTED),
        );
    }
}

/// The time in Unix milliseconds.
fn unix_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// What the game offered when the session connected.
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

/// What came of reading the game's log.
fn log_line(log: &Status, off: bool, blueprints: usize) -> String {
    match &log.channel {
        _ if off => "off (--no-game-log)".to_owned(),
        None => "not found".to_owned(),
        Some(channel) => format!(
            "{channel}: {} gear, {} injury lines, {blueprints} blueprints",
            log.gear_lines, log.injury_lines
        ),
    }
}

/// How wide the keys along the top are at least, and the padding beside their words, so that all of them
/// fit in the `room` beside each other. The keys with short names give way first.
fn tops(words: &[f32], room: f32, gap: f32) -> (f32, f32) {
    let sum = |width: f32, padding: f32| -> f32 {
        let keys = words.iter().map(|w| (w + 2.0 * padding).ceil().max(width) + gap);
        keys.sum::<f32>() - gap
    };
    let mut width = 72.0;
    while width > 40.0 && sum(width, 8.0) > room {
        width -= 1.0;
    }
    let mut padding = 8.0;
    while padding > 1.0 && sum(width, padding) > room {
        padding -= 1.0;
    }
    (width, padding)
}

/// A key along the top, as the game's screens draw theirs: cyan on a dark key, filled teal when
/// chosen, with a bright edge when the player chose it rather than AUTO.
fn soft_key(ui: &mut Ui, text: &str, selected: bool, pinned: bool, least: f32) -> egui::Response {
    let (fill, colour) = if selected { (TEAL, BRIGHT) } else { (ROW, CYAN) };
    let stroke = if pinned {
        Stroke::new(1.5, BRIGHT)
    } else {
        Stroke::new(1.2, CYAN)
    };
    let button = egui::Button::new(RichText::new(text).font(sans(theme::BODY)).color(colour))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(ROUND)
        .min_size(egui::vec2(least, 36.0));
    ui.add(button)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.link.tick();
        let status = self.link.status();
        self.tell(&status);
        let frame = self.link.frame();
        self.watch_sequence(frame.as_ref());
        if let Some(frame) = &frame {
            self.perf.record(frame, Instant::now());
            if let Some(log) = &self.log {
                log.hear(frame);
            }
        }
        for line in self.desk.follow(frame.as_ref(), Instant::now()) {
            report::say(&line);
        }
        let stale = self.stale(&status);
        if let Some(frame) = &frame {
            // A finger that has just lifted counts as down: its press belongs to what was shown.
            let touching = ui
                .ctx()
                .input(|i| i.pointer.any_down() || i.pointer.any_released());
            self.cockpit.follow(frame);
            let situation = self.watch.follow(frame, Instant::now(), touching);
            if let Ok(facts) = &self.facts {
                self.mining.board(frame, facts, &mut self.stash);
            }
            // AUTO never picks SHOPS, so there it was just pressed.
            if self.auto && (self.page == Page::Shops || !self.typing()) {
                self.page = situation.page();
            }
        }
        if self.page != Page::Mining {
            self.mining.leave();
        }
        if self.page != Page::Blueprints {
            self.blueprints.leave();
        }
        if self.page != Page::Missions {
            self.missions.leave();
        }
        if self.page != Page::Shops {
            self.shops.leave();
        }
        while let Some(news) = self.received.as_ref().and_then(Watcher::news) {
            self.stash.hear(&news.channel, &news.names, &news.files);
        }
        let typing = frame.is_none() && self.asks(&status);
        if let Some(focus) = &mut self.focus {
            focus.typing(ui.ctx(), typing);
        }
        self.keyboard(ui);
        self.scale.update(ui.ctx());

        // A missile on its way turns the whole screen red, whichever page is shown.
        let window = ui.max_rect();
        let missile = !stale && frame.as_ref().is_some_and(alert::missile);
        let back = if missile { Color32::TRANSPARENT } else { BG };
        if missile {
            alert::glow(ui, window);
        }
        let keys = Frame::new().fill(back).inner_margin(Margin {
            left: 10,
            right: 10,
            top: 8,
            bottom: 2,
        });
        let sign = egui::Panel::top("soft_keys")
            .frame(keys)
            .show(ui, |ui| self.soft_keys(ui))
            .inner;
        let foot = Frame::new().fill(back).inner_margin(Margin {
            left: 10,
            right: 10,
            top: 0,
            bottom: 6,
        });
        egui::Panel::bottom("status").frame(foot).show(ui, |ui| {
            // In a vehicle the lights take the place of the page's name, which its key shows too.
            let step = match &frame {
                Some(frame) if ship(frame).is_some() => alert::strip(ui, frame),
                _ => title_bar(ui, self.page.title()),
            };
            if step != 0 {
                self.page = self.page.step(step);
                self.auto = false;
            }
            ui.add_space(2.0);
            self.status_bar(ui, &status, stale);
        });
        let body = Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(CornerRadius::same(6))
            .outer_margin(Margin::symmetric(10, 6))
            .inner_margin(Margin::same(12));
        egui::CentralPanel::default()
            .frame(body)
            .show(ui, |ui| match &frame {
                Some(frame) => {
                    self.page(ui, frame, &status, stale);
                    if stale {
                        alert::no_new_data(ui, ui.max_rect());
                    }
                }
                // These say what they say without the game too.
                None if self.page.is_of_the_mfd() => {
                    self.gathering(ui, &TelemetryStreamResponse::default());
                }
                None => self.no_link(ui, &status),
            });

        self.stash.save();
        if missile {
            alert::redden(ui.ctx(), ui.layer_id());
            alert::banner(ui, sign, window);
        }

        ui.ctx()
            .request_repaint_after(Duration::from_millis(if missile { 33 } else { 50 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_along_the_top_fit_beside_each_other() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut words = Vec::new();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let names = Page::ALL.iter().map(|p| p.key()).chain(["AUTO"]);
            let wide = |n: &str| {
                let text = ui
                    .painter()
                    .layout_no_wrap(n.to_owned(), sans(theme::BODY), BRIGHT);
                text.size().x
            };
            words = names.map(wide).collect();
        });
        output.textures_delta.clear();
        for (room, least) in [(1900.0, 72.0), (980.0, 72.0), (820.0, 60.0), (660.0, 40.0)] {
            let (width, padding) = tops(&words, room, 8.0);
            let keys = words.iter().map(|w| (w + 2.0 * padding).max(width));
            #[allow(clippy::cast_precision_loss)]
            let sum = keys.sum::<f32>() + 8.0 * (words.len() - 1) as f32;
            assert!(sum <= room, "{sum} in {room}");
            assert!(width >= least && padding >= 4.0, "{room}: {width}, {padding}");
        }
    }
}

//! The MFD's pages: their names and order, and the plain one, SYS. The SHIP page is in
//! [`crate::cockpit`], PLT in [`crate::foot`], MINING in [`crate::mining`], BLUEPRINTS in
//! [`crate::blueprints`], MISSIONS in [`crate::missions`], SHOPS in [`crate::shops`], and the
//! buttons under them in [`crate::deck`].

use eframe::egui::Ui;
use sc_telemetry_proto::v1::{ContractDetails, GameState, TelemetryStreamResponse};

use crate::perf::{self, History};
use crate::theme::{BRIGHT, FAINT};
use crate::widgets::{pair, section};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Ship,
    Pilot,
    Mining,
    Blueprints,
    Missions,
    Shops,
    System,
    /// The second tab of SYS.
    Performance,
}

impl Page {
    /// Those with a key of their own.
    pub const ALL: [Page; 7] = [
        Page::Ship,
        Page::Pilot,
        Page::Mining,
        Page::Blueprints,
        Page::Missions,
        Page::Shops,
        Page::System,
    ];

    /// The soft-key text.
    pub fn key(self) -> &'static str {
        match self {
            Page::Ship => "SHIP",
            Page::Pilot => "PLT",
            Page::Mining => "MINING",
            Page::Blueprints => "BLUEPRINTS",
            Page::Missions => "MISSIONS",
            Page::Shops => "SHOPS",
            Page::System | Page::Performance => "SYS",
        }
    }

    /// The name in the title bar along the foot of the screen.
    pub fn title(self) -> &'static str {
        match self {
            Page::Ship => "SHIP",
            Page::Pilot => "ON FOOT",
            Page::Mining => "MINING",
            Page::Blueprints => "BLUEPRINTS",
            Page::Missions => "MISSIONS",
            Page::Shops => "SHOPS",
            Page::System => "SYSTEM",
            Page::Performance => "PERFORMANCE",
        }
    }

    /// Whether the MFD has things of its own to show there, with the game or without.
    pub fn is_of_the_mfd(self) -> bool {
        matches!(
            self,
            Page::Mining | Page::Blueprints | Page::Missions | Page::Shops
        )
    }

    /// The page `step` places along, round the end.
    pub fn step(self, step: i32) -> Page {
        let here = Page::ALL.iter().position(|p| p.key() == self.key()).unwrap_or(0);
        #[allow(clippy::cast_possible_wrap, clippy::cast_possible_truncation)]
        let count = Page::ALL.len() as i32;
        #[allow(
            clippy::cast_possible_wrap,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let next = (here as i32 + step).rem_euclid(count) as usize;
        Page::ALL[next]
    }

    pub fn parse(name: &str) -> Option<Page> {
        let name = name.to_ascii_lowercase();
        match name.as_str() {
            "perf" | "performance" => return Some(Page::Performance),
            // Pages of their own before SHIP had it all.
            "flt" | "flight" | "wpn" | "weapons" | "nav" | "cfg" | "config" => return Some(Page::Ship),
            _ => {}
        }
        Page::ALL.into_iter().find(|p| {
            let long = format!("{p:?}").to_ascii_lowercase();
            name == p.key().to_ascii_lowercase() || name == long
        })
    }
}

/// What a page draws from.
pub struct View<'a> {
    pub frame: &'a TelemetryStreamResponse,
    /// Lines about the connection, for the SYS page.
    pub link: &'a [(&'static str, String)],
    /// The last two minutes of performance figures.
    pub perf: &'a History,
}

pub fn draw(ui: &mut Ui, page: Page, view: &View<'_>) {
    match page {
        Page::System => system(ui, view.frame, view.link),
        Page::Performance => perf::page(ui, view.frame, view.perf),
        // The app draws these: they take presses.
        Page::Ship | Page::Pilot | Page::Mining | Page::Blueprints | Page::Missions | Page::Shops => {}
    }
}

/// How long a contract has left, as `1:02:03` and in seconds, if it has a limit.
pub fn time_left(frame: &TelemetryStreamResponse, details: &ContractDetails) -> Option<(String, i64)> {
    let now = frame.header.as_ref()?.game_time_unix_ms;
    let left = (details.ends_at_unix_ms? - now).max(0) / 1000;
    let text = format!("{}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60);
    Some((text, left))
}

fn system(ui: &mut Ui, frame: &TelemetryStreamResponse, link: &[(&'static str, String)]) {
    let game = frame.game.as_ref();
    let state = game
        .and_then(|g| GameState::try_from(g.state).ok())
        .map_or("—", |s| match s {
            GameState::Unspecified => "UNKNOWN",
            GameState::FrontEnd => "MENUS",
            GameState::Loading => "LOADING",
            GameState::InGame => "IN GAME",
        });
    let debug = game.and_then(|g| g.debug.as_ref());
    ui.columns(2, |c| {
        section(&mut c[0], "GAME");
        kv(&mut c[0], "STATE", state);
        kv(
            &mut c[0],
            "MENU",
            game.map_or("—", |g| if g.menu_open { "OPEN" } else { "CLOSED" }),
        );
        kv(
            &mut c[0],
            "MODE",
            game.map(|g| g.game_mode.as_str())
                .filter(|m| !m.is_empty())
                .unwrap_or("—"),
        );
        let seat = frame.actor.as_ref().and_then(|a| a.state.as_ref());
        let seat = seat.map(|s| s.seat_name.trim()).filter(|s| !s.is_empty());
        kv(&mut c[0], "SEAT", seat.unwrap_or("—"));
        let shard = debug.and_then(|d| d.shard_name.as_deref().or(d.shard_id.as_deref()));
        kv(&mut c[0], "SHARD", shard.unwrap_or("—"));
        section(&mut c[1], "LINK");
        for (label, value) in link {
            kv(&mut c[1], label, value);
        }
    });
}

/// A key and its value on one line.
fn kv(ui: &mut Ui, key: &str, value: &str) {
    let colour = if value == "—" { FAINT } else { BRIGHT };
    pair(ui, key, value, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn page_names_parse() {
        assert_eq!(Page::parse("SHIP"), Some(Page::Ship));
        assert_eq!(Page::parse("flt"), Some(Page::Ship));
        assert_eq!(Page::parse("weapons"), Some(Page::Ship));
        assert_eq!(Page::parse("perf"), Some(Page::Performance));
        assert_eq!(Page::parse("performance"), Some(Page::Performance));
        assert_eq!(Page::parse("nav"), Some(Page::Ship), "it was a page once");
        assert_eq!(Page::parse("cfg"), Some(Page::Ship));
        assert_eq!(Page::parse("sys"), Some(Page::System));
        assert_eq!(Page::parse("radar"), None);
    }

    #[test]
    fn the_title_keys_step_round_the_pages() {
        assert_eq!(Page::Ship.step(1), Page::Pilot);
        assert_eq!(Page::Ship.step(-1), Page::System);
        assert_eq!(Page::System.step(1), Page::Ship);
        assert_eq!(Page::Performance.step(1), Page::Ship);
    }

    /// Draws every page for frames across the whole demo flight, and an empty frame. Any field
    /// id missing from the catalog panics in `read::def`.
    #[test]
    fn every_page_draws() {
        let ctx = eframe::egui::Context::default();
        let link = [("ADDR", "127.0.0.1:2942".to_owned())];
        let mut history = History::default();
        let start = std::time::Instant::now();
        for second in 0..30_u32 {
            let frame = demo::frame_at(f64::from(second), 1);
            history.record(&frame, start + std::time::Duration::from_secs(second.into()));
        }
        let mut frames: Vec<_> = (0..19).map(|i| demo::frame_at(f64::from(i) * 10.0, 1)).collect();
        frames.push(TelemetryStreamResponse::default());
        for frame in &frames {
            for page in Page::ALL.into_iter().chain([Page::Performance]) {
                let view = View {
                    frame,
                    link: &link,
                    perf: &history,
                };
                let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| draw(ui, page, &view));
                // No renderer here to upload the font atlas to.
                output.textures_delta.clear();
            }
        }
    }
}

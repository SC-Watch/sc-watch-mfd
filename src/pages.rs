//! The MFD's pages, and the rule that picks one from what the player is doing.

use eframe::egui::Ui;
use sc_telemetry_client::TrackedContract;
use sc_telemetry_proto::v1::{
    ActorCrewRole, ActorLocomotionState, ActorOperatorMode, GameState, QuantumTravelState,
    TelemetryStreamResponse, VehicleAnnunciator, vehicle_annunciator::AnnunciatorState,
};

use crate::perf::{self, History};
use crate::read::{self, reading, switch};
use crate::theme::{self, AMBER, BRIGHT, CYAN, DIM, FAINT, GREY, MUTED};
use crate::widgets::{bar, heading_tape, lamp, line, list_row, pair, readout, section, shield_plot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Flight,
    Ship,
    Weapons,
    Nav,
    Pilot,
    System,
    Performance,
    /// The ship's settings, which the player can change. Drawn by [`crate::config`].
    Config,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Flight,
        Page::Ship,
        Page::Weapons,
        Page::Nav,
        Page::Pilot,
        Page::System,
        Page::Performance,
        Page::Config,
    ];

    /// The soft-key text.
    pub fn key(self) -> &'static str {
        match self {
            Page::Flight => "FLT",
            Page::Ship => "SHIP",
            Page::Weapons => "WPN",
            Page::Nav => "NAV",
            Page::Pilot => "PLT",
            Page::System => "SYS",
            Page::Performance => "PERF",
            Page::Config => "CFG",
        }
    }

    /// The name in the title bar along the foot of the screen.
    pub fn title(self) -> &'static str {
        match self {
            Page::Flight => "FLIGHT",
            Page::Ship => "SHIP SYSTEMS",
            Page::Weapons => "WEAPONS",
            Page::Nav => "NAVIGATION",
            Page::Pilot => "PILOT",
            Page::System => "SYSTEM",
            Page::Performance => "PERFORMANCE",
            Page::Config => "CONFIGURATION",
        }
    }

    /// The page `step` places along, round the end.
    pub fn step(self, step: i32) -> Page {
        let here = Page::ALL.iter().position(|p| *p == self).unwrap_or(0);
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
        Page::ALL.into_iter().find(|p| {
            let long = format!("{p:?}").to_ascii_lowercase();
            name == p.key().to_ascii_lowercase() || name == long
        })
    }
}

/// The page that fits what the player is doing: quantum travel shows NAV, combat shows WPN,
/// the pilot's seat shows FLT, another seat SHIP, on foot PLT, and the menus SYS.
pub fn auto_page(frame: &TelemetryStreamResponse) -> Page {
    let in_game = frame
        .game
        .as_ref()
        .is_some_and(|g| g.state == GameState::InGame as i32);
    let Some(actor) = frame.actor.as_ref().and_then(|a| a.state.as_ref()) else {
        return Page::System;
    };
    if !in_game {
        return Page::System;
    }
    let vehicle = frame.vehicle.as_ref().and_then(|v| v.state.as_ref());
    let mode = actor
        .operator_mode
        .and_then(|m| ActorOperatorMode::try_from(m).ok());
    let qt = vehicle
        .and_then(|v| v.quantum_travel.as_ref())
        .and_then(|q| QuantumTravelState::try_from(q.state).ok());
    if matches!(
        qt,
        Some(QuantumTravelState::Aligning | QuantumTravelState::Traveling)
    ) || mode == Some(ActorOperatorMode::QuantumNavigation)
    {
        return Page::Nav;
    }
    if matches!(
        mode,
        Some(ActorOperatorMode::Combat | ActorOperatorMode::Turret | ActorOperatorMode::Missile)
    ) {
        return Page::Weapons;
    }
    let seated = ActorLocomotionState::try_from(actor.locomotion) == Ok(ActorLocomotionState::Seated);
    if !seated || vehicle.is_none() {
        return Page::Pilot;
    }
    match ActorCrewRole::try_from(actor.crew_role) {
        Ok(ActorCrewRole::Pilot) => Page::Flight,
        Ok(ActorCrewRole::Gunner) => Page::Weapons,
        _ => Page::Ship,
    }
}

/// What a page draws from.
pub struct View<'a> {
    pub frame: &'a TelemetryStreamResponse,
    pub contract: Option<&'a TrackedContract>,
    /// Lines about the connection, for the SYS page.
    pub link: &'a [(&'static str, String)],
    /// The last two minutes of performance figures, for the PERF page.
    pub perf: &'a History,
}

pub fn draw(ui: &mut Ui, page: Page, view: &View<'_>) {
    match page {
        Page::Flight => flight(ui, view.frame),
        Page::Ship => ship(ui, view.frame),
        Page::Weapons => weapons(ui, view.frame),
        Page::Nav => nav(ui, view.frame, view.contract),
        Page::Pilot => pilot(ui, view.frame),
        Page::System => system(ui, view.frame, view.link),
        Page::Performance => perf::page(ui, view.frame, view.perf),
        // The app draws it: it needs more than a view.
        Page::Config => {}
    }
}

/// Readouts of catalog fields in rows of `per_row`, each with the catalog's label.
fn readouts(ui: &mut Ui, frame: &TelemetryStreamResponse, ids: &[&str], per_row: usize, size: f32) {
    let gap = ui.spacing().item_spacing.x;
    #[allow(clippy::cast_precision_loss)]
    let width = (ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32;
    for row in ids.chunks(per_row) {
        ui.horizontal(|ui| {
            for id in row {
                readout(ui, width, read::label(id), reading(frame, id).as_ref(), size);
            }
        });
    }
}

/// Bars of catalog fields, one per line.
fn bars(ui: &mut Ui, frame: &TelemetryStreamResponse, ids: &[&str]) {
    let width = ui.available_width();
    for id in ids {
        bar(ui, width, read::label(id), reading(frame, id).as_ref());
    }
}

/// On/off boxes of catalog fields, as many per row as fit.
fn switches(ui: &mut Ui, frame: &TelemetryStreamResponse, ids: &[&str], per_row: usize) {
    let gap = ui.spacing().item_spacing.x;
    #[allow(clippy::cast_precision_loss)]
    let width = (ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32;
    for row in ids.chunks(per_row) {
        ui.horizontal(|ui| {
            for id in row {
                crate::widgets::switch(ui, width, read::label(id), switch(frame, id));
            }
        });
    }
}

fn flight(ui: &mut Ui, frame: &TelemetryStreamResponse) {
    let heading = reading(frame, "heading").and_then(|r| r.number);
    heading_tape(ui, ui.available_width(), heading);
    ui.add_space(4.0);
    ui.columns(3, |c| {
        let w = c[0].available_width();
        readout(
            &mut c[0],
            w,
            "SPEED",
            reading(frame, "speed").as_ref(),
            theme::BIG,
        );
        readouts(&mut c[0], frame, &["vsi", "g_current"], 1, theme::MID);
        readout(&mut c[1], w, "ALT", reading(frame, "alt").as_ref(), theme::BIG);
        readouts(&mut c[1], frame, &["radar_alt", "atmo_density"], 1, theme::MID);
        bars(&mut c[2], frame, &["h2_fuel", "qt_fuel", "boost_reserves"]);
        readouts(&mut c[2], frame, &["master_mode", "gear"], 2, theme::BODY);
        readouts(&mut c[2], frame, &["is_landed", "g_max"], 2, theme::BODY);
    });
    ui.add_space(4.0);
    section(ui, "IFCS");
    switches(
        ui,
        frame,
        &[
            "ifcs_coupled",
            "ifcs_esp",
            "ifcs_g_safe",
            "ifcs_cruise",
            "ifcs_speed_limiter",
            "ifcs_prox_assist",
            "ifcs_prox_assist_landing",
            "ifcs_stability",
            "ifcs_gravity_comp",
            "ifcs_wind_comp",
            "ifcs_core",
            "ifcs_command_behaviour",
        ],
        4,
    );
}

fn annunciators(frame: &TelemetryStreamResponse) -> Option<&VehicleAnnunciator> {
    frame.vehicle.as_ref()?.state.as_ref()?.annunciators.as_ref()
}

fn lamps(ui: &mut Ui, frame: &TelemetryStreamResponse, which: &[&str], per_row: usize) {
    let ann = annunciators(frame);
    let state = |label: &str| {
        let a = ann?;
        let raw = match label {
            "PWR" => a.pwr,
            "WPN" => a.wpn,
            "THR" => a.thr,
            "SHLD" => a.shld,
            "COOL" => a.cool,
            "QDRV" => a.qdrv,
            "RADR" => a.radr,
            "PROX" => a.prox,
            "HIT" => a.hit,
            "MISL" => a.misl,
            _ => return None,
        };
        AnnunciatorState::try_from(raw).ok()
    };
    let gap = ui.spacing().item_spacing.x;
    #[allow(clippy::cast_precision_loss)]
    let width = (ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32;
    for row in which.chunks(per_row) {
        ui.horizontal(|ui| {
            for label in row {
                lamp(ui, width, label, state(label));
            }
        });
    }
}

fn ship(ui: &mut Ui, frame: &TelemetryStreamResponse) {
    let name = read::text(frame, "veh_name");
    let maker = read::text(frame, "veh_manufacturer");
    let kind = read::text(frame, "veh_type");
    line(ui, format!("{name}  ·  {maker}  ·  {kind}"), BRIGHT);
    ui.add_space(4.0);
    ui.columns(2, |c| {
        let faces = ["shield_front", "shield_back", "shield_left", "shield_right"]
            .map(|id| reading(frame, id).and_then(|r| r.fraction));
        let side = c[0].available_width().min(190.0);
        c[0].vertical_centered(|ui| shield_plot(ui, side, faces));
        bars(&mut c[0], frame, &["shields", "hull"]);
        section(&mut c[1], "POWER");
        switches(
            &mut c[1],
            frame,
            &[
                "pwr_plants",
                "pwr_engines",
                "pwr_weapons",
                "pwr_shields",
                "pwr_shield_emitters",
                "pwr_coolers",
                "pwr_life_support",
                "pwr_gravity_gen",
                "pwr_sensors",
            ],
            3,
        );
        section(&mut c[1], "SYSTEMS");
        readouts(
            &mut c[1],
            frame,
            &["doors_open", "doors_lock", "lights"],
            3,
            theme::BODY,
        );
        readouts(
            &mut c[1],
            frame,
            &["gear", "vtol", "transformation"],
            3,
            theme::BODY,
        );
    });
    section(ui, "ANNUNCIATORS");
    lamps(
        ui,
        frame,
        &[
            "PWR", "WPN", "THR", "SHLD", "COOL", "QDRV", "RADR", "PROX", "HIT", "MISL",
        ],
        5,
    );
}

fn weapons(ui: &mut Ui, frame: &TelemetryStreamResponse) {
    ui.columns(2, |c| {
        readouts(
            &mut c[0],
            frame,
            &["master_mode", "master_spooled"],
            2,
            theme::MID,
        );
        readouts(&mut c[0], frame, &["wpn_preset_name"], 1, theme::MID);
        readouts(
            &mut c[0],
            frame,
            &["wpn_ready_count", "wpn_total_count"],
            2,
            theme::MID,
        );
        readouts(&mut c[0], frame, &["wpn_decoys", "wpn_noise"], 2, theme::BIG);
        section(&mut c[1], "WEAPONS");
        let list = frame
            .weapons
            .as_ref()
            .map(|w| w.weapons.as_slice())
            .unwrap_or_default();
        if list.is_empty() {
            line(&mut c[1], "No weapons", FAINT);
        }
        let width = c[1].available_width();
        for weapon in list.iter().take(10) {
            let (state, colour) = match (weapon.is_powered, weapon.ready_to_fire) {
                (true, true) => ("READY", CYAN),
                (true, false) => ("CHARGING", AMBER),
                (false, _) => ("OFF", GREY),
            };
            list_row(
                &mut c[1],
                width,
                weapon.contained_in_preset,
                &weapon.name,
                state,
                colour,
            );
        }
    });
    section(ui, "SETTINGS");
    switches(
        ui,
        frame,
        &[
            "wpn_gimbal",
            "wpn_stagger",
            "wpn_prec_lines",
            "wpn_magnified",
            "wpn_single_pip",
            "wpn_lag_pip",
            "wpn_pip_fade",
            "turret_light_amp",
        ],
        4,
    );
    section(ui, "WARNINGS");
    lamps(ui, frame, &["WPN", "MISL", "HIT", "SHLD", "RADR"], 5);
}

fn nav(ui: &mut Ui, frame: &TelemetryStreamResponse, contract: Option<&TrackedContract>) {
    section(ui, "LOCATION");
    let location = frame
        .actor
        .as_ref()
        .and_then(|a| a.state.as_ref())
        .and_then(|s| s.location.as_ref());
    let path = location
        .map(|l| {
            l.hierarchy
                .iter()
                .map(|n| n.display_name.as_str())
                .collect::<Vec<_>>()
                .join(" › ")
        })
        .filter(|p| !p.is_empty());
    line(
        ui,
        path.unwrap_or_else(|| sc_field_catalog::NO_DATA.to_owned()),
        BRIGHT,
    );
    readouts(
        ui,
        frame,
        &["location_system", "jurisdiction", "armistice_zone"],
        3,
        theme::BODY,
    );
    ui.add_space(4.0);
    section(ui, "QUANTUM");
    ui.columns(2, |c| {
        readouts(&mut c[0], frame, &["qt_state"], 1, theme::BIG);
        readouts(&mut c[0], frame, &["qt_dest"], 1, theme::BODY);
        readouts(&mut c[0], frame, &["qt_eta", "qt_dist"], 2, theme::MID);
        bars(&mut c[1], frame, &["qt_spool", "qt_calib", "qt_fuel"]);
    });
    ui.add_space(4.0);
    section(ui, "CONTRACT");
    contract_lines(ui, frame, contract);
}

fn contract_lines(ui: &mut Ui, frame: &TelemetryStreamResponse, contract: Option<&TrackedContract>) {
    let Some(contract) = contract else {
        line(ui, "No tracked contract", FAINT);
        return;
    };
    let Some(details) = contract.details.as_deref() else {
        line(ui, "Waiting for the contract details…", MUTED);
        return;
    };
    line(ui, &details.title, BRIGHT);
    let giver = if details.giver_name.is_empty() {
        "—"
    } else {
        &details.giver_name
    };
    line(ui, format!("From {giver}"), MUTED);
    if let Some(objective) = &details.current_objective {
        line(ui, format!("› {}", objective.text), CYAN);
    }
    let mut status = format!(
        "{}/{} objectives",
        details.objectives_completed, details.objectives_total
    );
    let now = frame.header.as_ref().map(|h| h.game_time_unix_ms);
    if let (Some(ends), Some(now)) = (details.ends_at_unix_ms, now) {
        let left = (ends - now).max(0) / 1000;
        status.push_str(&format!(
            "  ·  {}:{:02}:{:02} left",
            left / 3600,
            left / 60 % 60,
            left % 60
        ));
    }
    if contract.pending() {
        status.push_str("  ·  updating");
    }
    line(ui, status, MUTED);
}

fn pilot(ui: &mut Ui, frame: &TelemetryStreamResponse) {
    readouts(
        ui,
        frame,
        &["player_name", "locomotion", "crew_role", "operator_mode"],
        4,
        theme::BODY,
    );
    ui.add_space(4.0);
    ui.columns(2, |c| {
        section(&mut c[0], "VITALS");
        bars(&mut c[0], frame, &["health", "oxygen", "hunger", "thirst"]);
        readouts(&mut c[0], frame, &["body_temp", "heart_rate"], 2, theme::MID);
        section(&mut c[1], "ENVIRONMENT");
        readouts(
            &mut c[1],
            frame,
            &["ext_temp", "ambient_radiation"],
            2,
            theme::MID,
        );
        readouts(&mut c[1], frame, &["gravity", "pressure"], 2, theme::MID);
        readouts(&mut c[1], frame, &["breathable", "intoxication"], 2, theme::MID);
    });
    section(ui, "STATUS");
    readouts(
        ui,
        frame,
        &["seat_name", "uec", "crime_stat", "location"],
        4,
        theme::BODY,
    );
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
        let shard = debug.and_then(|d| d.shard_name.as_deref().or(d.shard_id.as_deref()));
        kv(&mut c[0], "SHARD", shard.unwrap_or("—"));
        section(&mut c[1], "LINK");
        for (label, value) in link {
            kv(&mut c[1], label, value);
        }
        section(&mut c[0], "PERFORMANCE");
        if debug.is_some() {
            readouts(&mut c[0], frame, &["fps", "frame_ms"], 2, theme::MID);
            readouts(&mut c[0], frame, &["ping", "server_fps"], 2, theme::BODY);
            line(&mut c[0], "More on the PERF page.", DIM);
        } else {
            line(&mut c[0], "Off. Turn on Game Telemetry", MUTED);
            line(&mut c[0], "Debug Info; see the PERF page.", MUTED);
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
    fn auto_page_follows_the_demo_flight() {
        let page_at = |t| auto_page(&demo::frame_at(t, 1));
        assert_eq!(page_at(2.0), Page::Pilot, "standing by the ship");
        assert_eq!(page_at(30.0), Page::Flight, "flying out");
        assert_eq!(page_at(80.0), Page::Weapons, "in a fight");
        assert_eq!(page_at(110.0), Page::Nav, "in quantum travel");
        assert_eq!(page_at(180.0), Page::Pilot, "walked off the ship");
    }

    #[test]
    fn page_names_parse() {
        assert_eq!(Page::parse("nav"), Some(Page::Nav));
        assert_eq!(Page::parse("FLT"), Some(Page::Flight));
        assert_eq!(Page::parse("weapons"), Some(Page::Weapons));
        assert_eq!(Page::parse("perf"), Some(Page::Performance));
        assert_eq!(Page::parse("performance"), Some(Page::Performance));
        assert_eq!(Page::parse("cfg"), Some(Page::Config));
        assert_eq!(Page::parse("config"), Some(Page::Config));
        assert_eq!(Page::parse("radar"), None);
    }

    #[test]
    fn the_title_keys_step_round_the_pages() {
        assert_eq!(Page::Flight.step(1), Page::Ship);
        assert_eq!(Page::Flight.step(-1), Page::Config);
        assert_eq!(Page::Config.step(1), Page::Flight);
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
            for page in Page::ALL {
                let view = View {
                    frame,
                    contract: None,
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

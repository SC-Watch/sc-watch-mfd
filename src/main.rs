//! SC Watch MFD: a multi-function display for Star Citizen's telemetry. It shows what the game
//! sends, with buttons for what the player is doing, and sends the game only what they press.
//!
//! This project is unofficial and independent. It is neither endorsed nor supported by
//! Roberts Space Industries or Cloud Imperium Games.

mod actions;
mod alert;
mod app;
mod blueprints;
mod breaking;
mod buttons;
mod cockpit;
mod contracts;
mod control;
mod controls;
mod cstone;
mod deck;
#[cfg_attr(not(feature = "demo"), allow(dead_code))]
mod demo;
mod emotes;
mod facts;
mod figure;
mod focus;
mod foot;
mod gamelog;
mod gear;
mod hangar;
mod holo;
mod hulls;
mod items;
mod link;
mod mining;
mod missions;
mod model;
mod pages;
mod panel;
mod perf;
mod profile;
mod read;
mod received;
mod report;
mod scale;
mod scan;
mod shops;
mod stash;
mod theme;
mod tiles;
mod touch;
mod wheel;
mod widgets;

use std::path::PathBuf;

use eframe::egui;

const DEFAULT_ADDR: &str = "127.0.0.1:2942";

const HELP: &str = "\
SC Watch MFD: a display for Star Citizen's telemetry, with buttons for the ship's controls.

Usage: sc-watch-mfd [options]

Options:
  --demo               Play a made-up demo flight instead of connecting to the game.
  --demo-at <seconds>  Start the demo this far into the flight (0-185).
  --address <host:port>
                       Where the game's telemetry server listens (default 127.0.0.1:2942).
  --game <folder>      A Star Citizen folder (StarCitizen or a channel such as LIVE) to look
                       in for the passphrase and the log. Can be given more than once.
  --no-game-log        Don't read the game's Game.log, where the gear and injuries on the
                       PLT page and the blueprints you received come from.
  --ship-models <folder>
                       Your own 3D models of ships (.glb files) for the SHIP page, instead of
                       the MFD's own shapes. The README says how. The MFD comes with none.
  --page <name>        Start on a page and stay there: ship, nav, plt, mining, blueprints,
                       shops, sys, cfg, or perf for the second tab of sys.
                       Without it the MFD picks the page from what you are doing.
  --list-actions       Ask the game which actions apps may trigger, print the list and save
                       it, then quit (no window). It triggers nothing.
  --out <file>         Where --list-actions saves the list: Markdown, or CSV for a .csv name.
                       Default: triggerable-actions-<date>.md in the current folder.
  -h, --help           Show this help.
  -V, --version        Show the version.

The passphrase comes from SC_TELEMETRY_PASSPHRASE if set, else from your game profile.
Keys: 1-8 pick a page, the arrow keys step through them, A goes back to automatic.
Everything grows with the window; Ctrl + and Ctrl - adjust the size, Ctrl 0 resets it.
On KDE Plasma, KEEP THE GAME IN FOCUS on the SYS page lets you tap the MFD while the game keeps
the keyboard. It adds a window rule to KDE's list; the keys above need it off.

This project is unofficial and independent. It is neither endorsed nor supported by
Roberts Space Industries or Cloud Imperium Games.";

struct Args {
    settings: app::Settings,
    /// `--list-actions`: save the game's action list and quit, with no window.
    list_actions: bool,
    out: Option<PathBuf>,
    help: bool,
    version: bool,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<Args, String> {
    let mut parsed = Args {
        settings: app::Settings {
            addr: DEFAULT_ADDR.to_owned(),
            game_folders: Vec::new(),
            page: None,
            demo: None,
            game_log: true,
            ship_models: None,
        },
        list_actions: false,
        out: None,
        help: false,
        version: false,
    };
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--demo" => parsed.settings.demo = Some(parsed.settings.demo.unwrap_or(0.0)),
            "--demo-at" => {
                let text = value("--demo-at")?;
                let at: f64 = text
                    .parse()
                    .map_err(|_| format!("--demo-at: `{text}` is not a number of seconds"))?;
                parsed.settings.demo = Some(at.clamp(0.0, demo::LENGTH));
            }
            "--address" => parsed.settings.addr = value("--address")?,
            "--game" => parsed.settings.game_folders.push(PathBuf::from(value("--game")?)),
            "--page" => {
                let text = value("--page")?;
                parsed.settings.page =
                    Some(pages::Page::parse(&text).ok_or_else(|| format!("--page: no page `{text}`"))?);
            }
            "--ship-models" => parsed.settings.ship_models = Some(PathBuf::from(value("--ship-models")?)),
            "--no-game-log" => parsed.settings.game_log = false,
            "--list-actions" => parsed.list_actions = true,
            "--out" => parsed.out = Some(PathBuf::from(value("--out")?)),
            "-h" | "--help" => parsed.help = true,
            "-V" | "--version" => parsed.version = true,
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    if parsed.out.is_some() && !parsed.list_actions {
        return Err("--out goes with --list-actions".to_owned());
    }
    if cfg!(not(feature = "demo")) && parsed.settings.demo.is_some() {
        return Err("this build has no demo: it was built without the `demo` feature".to_owned());
    }
    Ok(parsed)
}

fn main() -> eframe::Result {
    let args = match parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("sc-watch-mfd: {e}\n\n{HELP}");
            std::process::exit(2);
        }
    };
    if args.help {
        println!("{HELP}");
        return Ok(());
    }
    if args.version {
        println!("sc-watch-mfd {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.list_actions {
        let s = &args.settings;
        if let Err(e) = actions::run(&s.addr, &s.game_folders, args.out, s.demo.is_some()) {
            eprintln!("sc-watch-mfd: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    // For Windows and X11. On Wayland the desktop takes the icon from the menu entry named after
    // the app id, which SC All-In-One writes.
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("our own picture");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(focus::TITLE)
            .with_app_id("sc-watch-mfd")
            .with_icon(icon)
            .with_inner_size(scale::DEFAULT)
            .with_min_inner_size(scale::LEAST),
        ..Default::default()
    };
    let settings = args.settings;
    eframe::run_native(
        "SC Watch MFD",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, settings)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Result<Args, String> {
        parse(list.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn defaults_connect_to_the_local_game() {
        let parsed = args(&[]).expect("no options is fine");
        assert_eq!(parsed.settings.addr, DEFAULT_ADDR);
        assert_eq!(parsed.settings.demo, None);
        assert_eq!(parsed.settings.page, None);
        assert!(parsed.settings.game_log);
        assert!(!args(&["--no-game-log"]).expect("valid").settings.game_log);
        assert_eq!(parsed.settings.ship_models, None);
        let parsed = args(&["--ship-models", "/ships"]).expect("valid");
        assert_eq!(parsed.settings.ship_models, Some(PathBuf::from("/ships")));
        assert!(args(&["--ship-models"]).is_err());
    }

    #[test]
    fn options_parse() {
        let parsed = args(&["--demo-at", "100", "--page", "sys", "--game", "D:/StarCitizen"]).expect("valid");
        assert_eq!(parsed.settings.demo, Some(100.0));
        assert_eq!(parsed.settings.page, Some(pages::Page::System));
        let parsed_page = args(&["--page", "blueprints"]).expect("valid").settings.page;
        assert_eq!(parsed_page, Some(pages::Page::Blueprints));
        assert_eq!(
            parsed.settings.game_folders,
            vec![PathBuf::from("D:/StarCitizen")]
        );
    }

    #[test]
    fn list_actions_takes_an_output_file() {
        let parsed = args(&["--list-actions", "--out", "actions.csv"]).expect("valid");
        assert!(parsed.list_actions);
        assert_eq!(parsed.out, Some(PathBuf::from("actions.csv")));
        assert!(
            args(&["--out", "actions.csv"]).is_err(),
            "--out alone means nothing"
        );
    }

    #[test]
    fn bad_options_are_refused() {
        assert!(args(&["--page", "radar"]).is_err());
        assert!(args(&["--demo-at", "soon"]).is_err());
        assert!(args(&["--address"]).is_err());
        assert!(args(&["--fast"]).is_err());
    }
}

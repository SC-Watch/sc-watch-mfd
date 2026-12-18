//! `--list-actions`: asks the game which actions it lets apps trigger, prints them and saves them
//! to a file. It only reads the list: it triggers nothing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sc_telemetry_client::{ClientError, Passphrase, connect, list_triggerable_actions};
use sc_telemetry_proto::v1::TriggerableAction;

use crate::link::{self, Source};
use crate::profile;

/// Asks the game at `addr` for its list of triggerable actions, sorted by category, then name.
pub async fn fetch(addr: &str, passphrase: Option<&Passphrase>) -> Result<Vec<TriggerableAction>, String> {
    let explain = |error: ClientError| match error {
        ClientError::Unauthenticated => "The game refused the passphrase. Copy the current one from \
             Options > Comms, FOIP, VR & Head Tracking."
            .to_owned(),
        ClientError::Connect { .. } => format!(
            "The game does not answer at {addr}. Start Star Citizen and turn Game Telemetry on in \
             Options > Comms, FOIP, VR & Head Tracking. ({error})"
        ),
        other => format!("{other}. If Game Telemetry Actions is off, turn it on and try again."),
    };
    let channel = connect(addr, passphrase).await.map_err(explain)?;
    let mut actions = list_triggerable_actions(&channel).await.map_err(explain)?;
    actions.sort_by(|a, b| (&a.category, &a.action_name).cmp(&(&b.category, &b.action_name)));
    Ok(actions)
}

fn by_category(actions: &[TriggerableAction]) -> BTreeMap<&str, Vec<&TriggerableAction>> {
    let mut groups: BTreeMap<&str, Vec<&TriggerableAction>> = BTreeMap::new();
    for action in actions {
        groups.entry(action.category.as_str()).or_default().push(action);
    }
    groups
}

fn summary(actions: &[TriggerableAction]) -> String {
    let holdable = actions.iter().filter(|a| a.holdable).count();
    format!(
        "{} actions in {} categories, {holdable} holdable",
        actions.len(),
        by_category(actions).len()
    )
}

const EMPTY_HINT: &str = "The game offered no actions. Check that Game Telemetry Actions is on in \
                          Options > Comms, FOIP, VR & Head Tracking.";

/// The list as a Markdown document, one table per category.
pub fn markdown(actions: &[TriggerableAction], addr: &str, asked: &str) -> String {
    let mut out = String::from("# Star Citizen triggerable actions\n\n");
    out.push_str(&format!(
        "- Asked: {asked}\n- Game: {addr}\n- {}\n\n",
        summary(actions)
    ));
    out.push_str(
        "The game sent this list in answer to `ListTriggerableActions`: the actions an app may \
         trigger with `TriggerGameAction`. It can change with each game release.\n",
    );
    if actions.is_empty() {
        out.push_str(&format!("\n{EMPTY_HINT}\n"));
    }
    for (category, list) in by_category(actions) {
        out.push_str(&format!(
            "\n## {category} ({})\n\n| Action | Holdable |\n|---|---|\n",
            list.len()
        ));
        for action in list {
            let hold = if action.holdable { "yes" } else { "" };
            out.push_str(&format!("| `{}` | {hold} |\n", action.action_name));
        }
    }
    out
}

/// The list as CSV: `action,category,holdable`.
pub fn csv(actions: &[TriggerableAction]) -> String {
    let field = |text: &str| {
        if text.contains([',', '"', '\n']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text.to_owned()
        }
    };
    let mut out = String::from("action,category,holdable\n");
    for a in actions {
        out.push_str(&format!(
            "{},{},{}\n",
            field(&a.action_name),
            field(&a.category),
            a.holdable
        ));
    }
    out
}

/// The list for the terminal: a line per category.
pub fn console(actions: &[TriggerableAction]) -> String {
    let mut out = String::new();
    for (category, list) in by_category(actions) {
        let names: Vec<String> = list
            .iter()
            .map(|a| {
                if a.holdable {
                    format!("{} (hold)", a.action_name)
                } else {
                    a.action_name.clone()
                }
            })
            .collect();
        out.push_str(&format!("{category} ({}): {}\n", list.len(), names.join(", ")));
    }
    out
}

/// Writes CSV for a `.csv` path and Markdown for anything else.
pub fn save(path: &Path, actions: &[TriggerableAction], addr: &str, asked: &str) -> std::io::Result<()> {
    let is_csv = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    let text = if is_csv {
        csv(actions)
    } else {
        markdown(actions, addr, asked)
    };
    std::fs::write(path, text)
}

/// The UTC date and time now, as `2026-12-18 21:50 UTC`, and the date alone for file names.
fn now_utc() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (y, m, d) = civil_from_days(i64::try_from(secs / 86_400).unwrap_or(0));
    let (hh, mm) = (secs / 3600 % 24, secs / 60 % 60);
    (
        format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC"),
        format!("{y:04}-{m:02}-{d:02}"),
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// The passphrase for a one-off call: the environment variable, else the game profile.
fn passphrase(game_folders: &[PathBuf]) -> Result<(Option<Passphrase>, Source), String> {
    if let Some(found) = link::from_environment() {
        return found.map(|p| (p, Source::Environment));
    }
    let found = profile::lookup(game_folders).map_err(|miss| {
        format!(
            "{} You can also set SC_TELEMETRY_PASSPHRASE to the passphrase from \
             Options > Comms, FOIP, VR & Head Tracking.",
            miss.explain()
        )
    })?;
    Ok((
        Some(found.passphrase),
        Source::Profile {
            channel: found.channel,
            file: found.file,
        },
    ))
}

/// Runs `--list-actions`. With `demo`, asks the built-in demo server instead of the game.
pub fn run(addr: &str, game_folders: &[PathBuf], out: Option<PathBuf>, demo: bool) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("could not start: {e}"))?;
    let (actions, addr) = if demo {
        demo_list(&runtime)?
    } else {
        let (passphrase, source) = passphrase(game_folders)?;
        eprintln!("Asking the game at {addr} (passphrase {}).", source.describe());
        (
            runtime.block_on(fetch(addr, passphrase.as_ref()))?,
            addr.to_owned(),
        )
    };
    let (asked, date) = now_utc();
    print!("{}", console(&actions));
    println!("{}.", summary(&actions));
    if actions.is_empty() {
        println!("{EMPTY_HINT}");
    }
    let path = out.unwrap_or_else(|| PathBuf::from(format!("triggerable-actions-{date}.md")));
    save(&path, &actions, &addr, &asked).map_err(|e| format!("could not save {}: {e}", path.display()))?;
    println!("Saved to {}", path.display());
    Ok(())
}

#[cfg(feature = "demo")]
fn demo_list(runtime: &tokio::runtime::Runtime) -> Result<(Vec<TriggerableAction>, String), String> {
    let server = runtime.block_on(crate::demo::server(0.0));
    let addr = server.addr().to_string();
    let passphrase = Passphrase::parse(crate::demo::PASSPHRASE).ok().flatten();
    let actions = runtime.block_on(fetch(&addr, passphrase.as_ref()))?;
    Ok((actions, format!("{addr} (demo)")))
}

#[cfg(not(feature = "demo"))]
fn demo_list(_: &tokio::runtime::Runtime) -> Result<(Vec<TriggerableAction>, String), String> {
    Err("this build has no demo".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(name: &str, category: &str, holdable: bool) -> TriggerableAction {
        TriggerableAction {
            action_name: name.to_owned(),
            category: category.to_owned(),
            holdable,
        }
    }

    #[test]
    fn markdown_groups_by_category_and_marks_holdable() {
        let list = [
            action("v_invoke_ping", "spaceship_radar", true),
            action("v_lights", "lights_controller", false),
            action("v_lights_on", "lights_controller", false),
        ];
        let text = markdown(&list, "127.0.0.1:2942", "2026-12-18 21:50 UTC");
        assert!(text.contains("3 actions in 2 categories, 1 holdable"));
        let lights = text.find("## lights_controller (2)").expect("a lights section");
        let radar = text.find("## spaceship_radar (1)").expect("a radar section");
        assert!(lights < radar, "categories in name order");
        assert!(text.contains("| `v_invoke_ping` | yes |"));
        assert!(text.contains("| `v_lights` |  |"));
    }

    #[test]
    fn an_empty_list_says_why_it_may_be_empty() {
        assert!(markdown(&[], "x", "y").contains("Game Telemetry Actions"));
    }

    #[test]
    fn csv_quotes_only_what_needs_it() {
        let list = [
            action("v_lights", "lights, \"main\"", false),
            action("v_invoke_ping", "radar", true),
        ];
        assert_eq!(
            csv(&list),
            "action,category,holdable\nv_lights,\"lights, \"\"main\"\"\",false\nv_invoke_ping,radar,true\n"
        );
    }

    #[test]
    fn dates_come_out_right() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(20_805), (2026, 12, 18));
    }

    #[cfg(feature = "demo")]
    #[tokio::test]
    async fn the_list_comes_from_the_game() {
        let server = crate::demo::server(0.0).await;
        let passphrase = Passphrase::parse(crate::demo::PASSPHRASE).ok().flatten();
        let list = fetch(&server.addr().to_string(), passphrase.as_ref())
            .await
            .expect("the mock answers");
        assert_eq!(list.len(), crate::demo::ACTIONS.len());
        assert!(
            list.windows(2)
                .all(|w| (&w[0].category, &w[0].action_name) <= (&w[1].category, &w[1].action_name))
        );
        assert!(
            list.iter()
                .any(|a| a.action_name == "v_invoke_ping" && a.holdable)
        );
    }

    #[cfg(feature = "demo")]
    #[tokio::test]
    async fn a_wrong_passphrase_is_explained() {
        let server = crate::demo::server(0.0).await;
        let wrong = Passphrase::parse("not it").ok().flatten();
        let error = fetch(&server.addr().to_string(), wrong.as_ref())
            .await
            .expect_err("refused");
        assert!(error.contains("refused the passphrase"), "{error}");
    }

    #[tokio::test]
    async fn no_game_is_explained() {
        // Port 9 (discard) has nothing listening on a test machine.
        let error = fetch("127.0.0.1:9", None).await.expect_err("nothing listens");
        assert!(error.contains("does not answer"), "{error}");
    }

    #[test]
    fn save_picks_the_format_from_the_extension() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let list = [action("v_lights", "lights_controller", false)];
        let md = dir.path().join("actions.md");
        let csv_path = dir.path().join("actions.CSV");
        save(&md, &list, "a", "b").expect("saved");
        save(&csv_path, &list, "a", "b").expect("saved");
        assert!(
            std::fs::read_to_string(md)
                .expect("read")
                .starts_with("# Star Citizen")
        );
        assert!(
            std::fs::read_to_string(csv_path)
                .expect("read")
                .starts_with("action,category")
        );
    }
}

//! Keeping the game in focus on KDE Plasma. A tap on any window gives it the keyboard, so the game
//! stops hearing the player's keys. A program can't refuse that for its own window, but KDE's
//! window rules can. When the player presses the switch, this adds one such rule for the MFD to
//! KDE's own list, or takes it out again, and asks KDE to read the list anew.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui::{Context, Ui, ViewportCommand};

use crate::report;
use crate::theme::{AMBER, MUTED};
use crate::widgets::{Row, footnote, section, setting_row};

/// The window's title. The rule goes by it.
pub const TITLE: &str = "SC Watch MFD";
/// The title while the player has to type. The rule doesn't match it, so the MFD gets the keyboard.
const TITLE_TYPING: &str = "SC Watch MFD: passphrase";
/// The rule's name in KDE's System Settings.
const RULE: &str = "SC Watch MFD: keep the game in focus";
/// The rule's group in the file.
const GROUP: &str = "sc-watch-mfd-keep-game-focus";

const HEIGHT: f32 = 48.0;
const WIDEST: f32 = 560.0;
/// How often the switch looks whether the rule was changed in System Settings.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// KDE answers at once, or not at all.
const ANSWER_WITHIN: Duration = Duration::from_secs(3);

pub struct Focus {
    /// KDE's list of window rules.
    file: PathBuf,
    on: bool,
    looked: Instant,
    /// KDE's answer to being asked to read the rules, and since when it is awaited.
    asked: Option<(Receiver<bool>, Instant)>,
    problem: Option<String>,
    typing: bool,
}

impl Focus {
    /// On KDE Plasma, the switch; elsewhere there is nothing for it to do.
    pub fn find() -> Option<Self> {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if !cfg!(target_os = "linux") || !is_kde(&desktop) {
            return None;
        }
        let folder = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
        Some(Self::at(folder.join("kwinrulesrc")))
    }

    fn at(file: PathBuf) -> Self {
        Self {
            on: read(&file).is_ok_and(|text| is_on(&text)),
            file,
            looked: Instant::now(),
            asked: None,
            problem: None,
            typing: false,
        }
    }

    /// Lets the MFD have the keyboard while the player has to type, whatever the rule says.
    pub fn typing(&mut self, ctx: &Context, typing: bool) {
        if typing != self.typing {
            self.typing = typing;
            let title = if typing { TITLE_TYPING } else { TITLE };
            ctx.send_viewport_cmd(ViewportCommand::Title(title.to_owned()));
        }
    }

    /// The switch, with what it does under it.
    pub fn switch(&mut self, ui: &mut Ui) {
        self.look();
        section(ui, "TOUCH");
        let row = if self.asked.is_some() {
            Row::Waiting(Some(self.on))
        } else {
            Row::Ready(Some(self.on))
        };
        let width = ui.available_width().min(WIDEST);
        if setting_row(ui, width, HEIGHT, "KEEP THE GAME IN FOCUS", row) {
            self.set(!self.on);
        }
        let (text, colour) = match &self.problem {
            Some(problem) => (problem.as_str(), AMBER),
            None if self.on && self.typing => (
                "Waits while you type the passphrase. Then a tap here leaves the keyboard with the game.",
                MUTED,
            ),
            None if self.on => (
                "A tap here leaves the keyboard with the game. The MFD's own keys are off.",
                MUTED,
            ),
            None => (
                "A tap here takes the keyboard from the game. Turning this on adds a KDE window rule for the MFD.",
                MUTED,
            ),
        };
        footnote(ui, 20.0, text, colour);
    }

    /// Takes KDE's answer, and what the rules say now.
    fn look(&mut self) {
        if let Some((answer, since)) = &self.asked {
            let heard = match answer.try_recv() {
                Ok(heard) => heard,
                Err(TryRecvError::Empty) if since.elapsed() < ANSWER_WITHIN => return,
                Err(_) => false,
            };
            self.asked = None;
            if !heard {
                self.problem = Some("KDE did not answer. It takes effect when you next log in.".to_owned());
            }
        }
        if self.looked.elapsed() >= LOOK_EVERY {
            self.looked = Instant::now();
            if let Ok(text) = read(&self.file) {
                self.on = is_on(&text);
            }
        }
    }

    fn set(&mut self, on: bool) {
        self.problem = None;
        let done = read(&self.file).and_then(|text| {
            let new = if on { with_rule(&text) } else { without_rule(&text) };
            write(&self.file, &new)
        });
        match done {
            Ok(()) => {
                self.on = on;
                report::say(if on {
                    "Added a KDE window rule: a tap on the MFD leaves the game in focus."
                } else {
                    "Took the KDE window rule out: a tap on the MFD gives it the keyboard."
                });
                let (tell, answer) = channel();
                std::thread::spawn(move || tell.send(reload_rules()));
                self.asked = Some((answer, Instant::now()));
            }
            Err(e) => {
                let problem = format!("Can't change KDE's window rules: {e}");
                report::say(&problem);
                self.problem = Some(problem);
            }
        }
    }
}

fn is_kde(desktop: &str) -> bool {
    desktop.split(':').any(|d| d.eq_ignore_ascii_case("KDE"))
}

/// Asks KDE's window manager to read its settings, window rules included, for the open windows too.
#[cfg(target_os = "linux")]
fn reload_rules() -> bool {
    const KWIN: &str = "org.kde.KWin";
    zbus::blocking::Connection::session()
        .and_then(|bus| bus.call_method(Some(KWIN), "/KWin", Some(KWIN), "reconfigure", &()))
        .is_ok()
}

#[cfg(not(target_os = "linux"))]
fn reload_rules() -> bool {
    false
}

/// The rules file, empty if there is none yet.
fn read(file: &Path) -> io::Result<String> {
    match fs::read_to_string(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

/// Replaces the rules file in one step, so that it is never half written. Follows a link to the
/// real file, and keeps its permissions.
fn write(file: &Path, text: &str) -> io::Result<()> {
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("sc-watch-mfd-new");
    let done = fs::write(&new, text)
        .and_then(|()| match fs::metadata(&file) {
            Ok(old) => fs::set_permissions(&new, old.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| fs::rename(&new, &file));
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}

/// One `[name]` part of KDE's rules file, with its lines as they stand.
struct Part<'a> {
    /// None for what comes before the first name.
    name: Option<&'a str>,
    lines: Vec<String>,
}

impl Part<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().rev().find_map(|l| value(l, key))
    }

    /// Sets a key where it stands, or after the last line that isn't empty.
    fn set(&mut self, key: &str, to: &str) {
        let line = format!("{key}={to}");
        if let Some(old) = self.lines.iter_mut().rev().find(|l| value(l, key).is_some()) {
            *old = line;
        } else {
            let end = self.lines.iter().rposition(|l| !l.trim().is_empty());
            self.lines.insert(end.map_or(0, |i| i + 1), line);
        }
    }

    /// Whether this rule keeps the keyboard away from the MFD. KDE leaves out `acceptfocus=false`
    /// and `Enabled=true` when it saves, as they are the defaults.
    fn keeps_focus_away(&self) -> bool {
        self.get("title") == Some(TITLE)
            && self.get("titlematch") == Some("1")
            && self.get("acceptfocusrule") == Some("2")
            && self.get("acceptfocus") != Some("true")
            && self.get("Enabled") != Some("false")
    }

    /// Whether the rule says nothing any more but which window it is for.
    fn is_idle(&self) -> bool {
        const FOR: [&str; 7] = [
            "Description",
            "title",
            "wmclass",
            "windowrole",
            "clientmachine",
            "types",
            "tag",
        ];
        self.lines
            .iter()
            .filter_map(|l| l.split_once('='))
            .all(|(key, _)| FOR.iter().any(|f| key.starts_with(f)) || key.trim() == "Enabled")
    }
}

/// What a line sets `key` to, if it does.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (name, value) = line.split_once('=')?;
    (name.trim() == key).then(|| value.trim())
}

struct Rules<'a> {
    parts: Vec<Part<'a>>,
}

impl<'a> Rules<'a> {
    fn parse(text: &'a str) -> Self {
        let mut parts = vec![Part {
            name: None,
            lines: Vec::new(),
        }];
        for line in text.lines() {
            let name = line.trim().strip_prefix('[').and_then(|l| l.strip_suffix(']'));
            if name.is_some() {
                parts.push(Part {
                    name,
                    lines: Vec::new(),
                });
            } else if let Some(part) = parts.last_mut() {
                part.lines.push(line.to_owned());
            }
        }
        Self { parts }
    }

    fn part(&mut self, name: &str) -> Option<&mut Part<'a>> {
        self.parts.iter_mut().find(|p| p.name == Some(name))
    }

    /// The rules KDE uses, by the names of their parts. Old files only have their number.
    fn used(&mut self) -> Vec<String> {
        let Some(general) = self.part("General") else {
            return Vec::new();
        };
        let named: Vec<String> = general
            .get("rules")
            .unwrap_or_default()
            .split(',')
            .filter(|n| !n.is_empty())
            .map(str::to_owned)
            .collect();
        let count = general.get("count").and_then(|c| c.parse::<u32>().ok());
        match count {
            Some(count) if named.is_empty() => (1..=count).map(|n| n.to_string()).collect(),
            _ => named,
        }
    }

    fn use_only(&mut self, names: &[String]) {
        if self.part("General").is_none() {
            self.parts.push(Part {
                name: Some("General"),
                lines: Vec::new(),
            });
        }
        if let Some(general) = self.part("General") {
            general.set("count", &names.len().to_string());
            general.set("rules", &names.join(","));
        }
    }

    fn text(&self) -> String {
        let mut text = String::new();
        for part in &self.parts {
            if let Some(name) = part.name {
                if !text.is_empty() && !text.ends_with("\n\n") {
                    text.push('\n');
                }
                text.push_str(&format!("[{name}]\n"));
            }
            for line in &part.lines {
                text.push_str(line);
                text.push('\n');
            }
        }
        while text.ends_with("\n\n") {
            text.pop();
        }
        text
    }
}

fn is_on(text: &str) -> bool {
    let mut rules = Rules::parse(text);
    rules
        .used()
        .iter()
        .any(|name| rules.part(name).is_some_and(|rule| rule.keeps_focus_away()))
}

/// The rules with the MFD's added.
fn with_rule(text: &str) -> String {
    if is_on(text) {
        return text.to_owned();
    }
    let mut rules = Rules::parse(text);
    let mut used = rules.used();
    // One that was switched off or changed in System Settings makes room for the new one.
    let old = |p: &Part<'_>| p.name == Some(GROUP) || p.get("Description") == Some(RULE);
    for part in rules.parts.iter().filter(|p| old(p)) {
        used.retain(|name| Some(name.as_str()) != part.name);
    }
    rules.parts.retain(|p| !old(p));
    let mut rule = Part {
        name: Some(GROUP),
        lines: Vec::new(),
    };
    for (key, to) in [
        ("Description", RULE),
        ("acceptfocus", "false"),
        ("acceptfocusrule", "2"),
        ("title", TITLE),
        ("titlematch", "1"),
    ] {
        rule.set(key, to);
    }
    rules.parts.push(rule);
    used.push(GROUP.to_owned());
    rules.use_only(&used);
    rules.text()
}

/// The rules without any that keeps the keyboard away from the MFD. What else such a rule sets,
/// such as the screen the window opens on, stays.
fn without_rule(text: &str) -> String {
    let mut rules = Rules::parse(text);
    let mut used = rules.used();
    let mut gone = Vec::new();
    for name in &used {
        if let Some(rule) = rules.part(name).filter(|rule| rule.keeps_focus_away()) {
            rule.lines
                .retain(|l| value(l, "acceptfocus").is_none() && value(l, "acceptfocusrule").is_none());
            if rule.is_idle() {
                gone.push(name.clone());
            }
        }
    }
    used.retain(|name| !gone.contains(name));
    rules
        .parts
        .retain(|p| p.name.is_none_or(|name| !gone.iter().any(|g| g == name)));
    rules.use_only(&used);
    rules.text()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rules as Plasma's System Settings writes them.
    const OTHERS: &str = "[1a2b]\nDescription=Player on top\nabove=true\naboverule=2\ntitle=Player\n\
        titlematch=1\nwmclass=player\nwmclassmatch=1\n\n[3c4d]\nDescription=Game borderless\nnoborder=true\n\
        noborderrule=2\nwmclass=starcitizen.exe\nwmclassmatch=1\n\n[General]\ncount=2\nrules=1a2b,3c4d\n";

    #[test]
    fn a_first_rule_makes_the_file() {
        let on = with_rule("");
        assert!(is_on(&on));
        assert!(
            on.contains("count=1\nrules=sc-watch-mfd-keep-game-focus\n"),
            "{on}"
        );
        let off = without_rule(&on);
        assert!(!is_on(&off));
        assert!(!off.contains(TITLE), "{off}");
        assert!(off.contains("count=0\nrules=\n"), "{off}");
    }

    #[test]
    fn other_rules_stay_as_they_are() {
        let on = with_rule(OTHERS);
        assert!(is_on(&on));
        assert!(
            on.contains("count=3\nrules=1a2b,3c4d,sc-watch-mfd-keep-game-focus\n"),
            "{on}"
        );
        let (rules, _) = OTHERS.split_once("[General]").expect("has one");
        assert!(on.starts_with(rules), "{on}");
        assert_eq!(without_rule(&on), OTHERS);
        assert_eq!(with_rule(&on), on);
    }

    #[test]
    fn files_that_only_count_their_rules_keep_them() {
        let old = "[1]\nDescription=One\nabove=true\n\n[2]\nDescription=Two\n\n[General]\ncount=2\n";
        let on = with_rule(old);
        assert!(
            on.contains("count=3\nrules=1,2,sc-watch-mfd-keep-game-focus\n"),
            "{on}"
        );
    }

    /// The rule file handed out before this switch existed, after System Settings imported it: a
    /// name of KDE's own, and without `acceptfocus=false`, the default.
    #[test]
    fn a_rule_imported_by_hand_counts() {
        let imported = "[General]\ncount=1\nrules=7e57\n\n[7e57]\nDescription=SC Watch MFD: keep the game in \
            focus\nacceptfocusrule=2\ntitle=SC Watch MFD\ntitlematch=1\n";
        assert!(is_on(imported));
        assert_eq!(with_rule(imported), imported);
        let off = without_rule(imported);
        assert!(!off.contains("7e57"), "{off}");
    }

    #[test]
    fn a_rule_switched_off_in_system_settings_is_made_anew() {
        let on = with_rule(OTHERS);
        let disabled = on.replace("acceptfocus=false", "Enabled=false\nacceptfocus=false");
        assert!(!is_on(&disabled));
        assert_eq!(with_rule(&disabled), on);
    }

    #[test]
    fn a_rule_that_is_not_listed_does_nothing() {
        let on = with_rule("");
        assert!(!is_on(
            &on.replace("rules=sc-watch-mfd-keep-game-focus", "rules=other")
        ));
    }

    #[test]
    fn what_else_the_players_rule_sets_stays() {
        let both = "[7e57]\nDescription=MFD on the touch screen\nacceptfocusrule=2\nscreen=1\nscreenrule=2\n\
            title=SC Watch MFD\ntitlematch=1\n\n[General]\ncount=1\nrules=7e57\n";
        assert!(is_on(both));
        let off = without_rule(both);
        assert!(!is_on(&off));
        assert!(off.contains("screen=1\nscreenrule=2\n"), "{off}");
        assert!(off.contains("count=1\nrules=7e57\n"), "{off}");
    }

    #[test]
    fn the_title_for_typing_is_not_the_rules() {
        assert_ne!(TITLE, TITLE_TYPING);
    }

    #[test]
    fn kde_is_known_by_its_name() {
        assert!(is_kde("KDE"));
        assert!(is_kde("ubuntu:KDE"));
        assert!(!is_kde("GNOME"));
        assert!(!is_kde(""));
    }

    #[test]
    fn the_file_is_replaced_whole() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("config").join("kwinrulesrc");
        assert_eq!(read(&file).expect("none yet"), "");
        write(&file, "one\n").expect("written");
        write(&file, "two\n").expect("replaced");
        assert_eq!(read(&file).expect("there"), "two\n");
        let left = fs::read_dir(file.parent().expect("a folder"))
            .expect("read")
            .count();
        assert_eq!(left, 1, "nothing else is left behind");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_the_file_stays_a_link() {
        let folder = tempfile::tempdir().expect("a folder");
        let (real, link) = (folder.path().join("real"), folder.path().join("kwinrulesrc"));
        fs::write(&real, OTHERS).expect("written");
        std::os::unix::fs::symlink(&real, &link).expect("linked");
        write(&link, &with_rule(OTHERS)).expect("replaced");
        assert!(link.is_symlink());
        assert!(is_on(&read(&real).expect("there")));
    }
}

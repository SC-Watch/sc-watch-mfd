//! What SC Mining Overlay or SC Watch reads off the game's screen: the scan number, and what the
//! mining HUD says of the rock and of the laser. Whichever runs writes it to a small file in the player's folder
//! for such things, and this reads it from there: no network, and nothing of the screen itself.
//!
//! The rock costs them some work, so they only read it while they are asked to: with a second small
//! file beside the first, that is written again every few seconds and gone when nobody asks.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

/// What the reader says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Reader {
    /// None of the programs that read the number runs.
    #[default]
    Missing,
    /// One runs, and sees no number now.
    Looking(String),
    /// The number on the screen, and which program read it.
    Reads(u32, String),
}

impl Reader {
    pub fn number(&self) -> Option<u32> {
        match self {
            Reader::Reads(number, _) => Some(*number),
            _ => None,
        }
    }
}

/// What the mining HUD says of a rock. While the laser reaches it, the HUD also shows by how many
/// percent the laser changes a value, and the value has that change in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub name: String,
    pub mass: f64,
    /// In percent.
    pub resistance: f64,
    pub resistance_change: Option<f64>,
    pub instability: Option<f64>,
    pub instability_change: Option<f64>,
    /// The game's word for how hard it is: "EASY", "IMPOSSIBLE".
    pub verdict: String,
}

/// The rock, as far as the program that runs can tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Hud {
    /// None runs, or it is one that doesn't read the rock.
    #[default]
    Unread,
    /// It reads, and there is no rock on the HUD now.
    Empty,
    Shows(Measured),
}

impl Hud {
    pub fn rock(&self) -> Option<&Measured> {
        match self {
            Hud::Shows(rock) => Some(rock),
            _ => None,
        }
    }
}

/// What the mining HUD says is fitted, as it was read: a letter may be wrong.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gear {
    /// Empty where the HUD names none, as at the pilot's seat of a MOLE.
    pub laser: String,
    pub modules: Vec<Part>,
    /// When the HUD said so, in Unix milliseconds. The player may sit somewhere else since.
    pub at: i64,
}

/// A module, and what the HUD says it changes, in percent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub power: Option<f64>,
    /// The width of the window for the charge.
    pub window: Option<f64>,
}

/// All of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Says {
    pub reader: Reader,
    pub hud: Hud,
    pub gear: Option<Gear>,
}

const FORMAT: u64 = 1;
/// The programs write at least every five seconds. One that is this late has stopped.
const LATE_MS: u64 = 12_000;
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// They take an ask that is 12 seconds old for one of a program that has stopped.
const ASK_EVERY: Duration = Duration::from_secs(4);
/// Far more than such a file has.
const MOST_BYTES: u64 = 4096;
/// No laser has more modules.
const MOST_MODULES: usize = 3;

/// `scan.json`, where the programs that read the number leave it. It is gone after a restart.
fn usual_file() -> Option<PathBuf> {
    let folder = if cfg!(windows) {
        std::env::temp_dir()
    } else {
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?)
    };
    Some(folder.join("sc-watch").join("scan.json"))
}

#[derive(Default)]
pub struct Scan {
    file: Option<PathBuf>,
    looked: Option<Instant>,
    says: Says,
    /// When it last asked, while it does, and whether for the laser too.
    asked: Option<(Instant, bool)>,
}

impl Scan {
    pub fn usual() -> Self {
        Self::at(usual_file())
    }

    fn at(file: Option<PathBuf>) -> Self {
        let mut scan = Self::default();
        scan.file = file;
        scan
    }

    /// Looks at the file, at most four times a second. `now` is in Unix milliseconds.
    pub fn look(&mut self, now: i64) -> &Says {
        if self.looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
            self.looked = Some(Instant::now());
            self.says = self
                .file
                .as_deref()
                .and_then(|f| read(f, now))
                .unwrap_or_default();
        }
        &self.says
    }

    /// Asks for the rock, or no longer, and for the laser too where that is of use. Called at every
    /// frame. `now` is in Unix milliseconds.
    pub fn ask(&mut self, wanted: bool, laser: bool, now: i64) {
        let Some(file) = self.file.as_deref().map(|f| f.with_file_name("ask.json")) else {
            return;
        };
        if !wanted {
            if self.asked.take().is_some() {
                let _ = std::fs::remove_file(file);
            }
        } else if self
            .asked
            .is_none_or(|(at, with)| with != laser || at.elapsed() >= ASK_EVERY)
        {
            // Also when it couldn't be written: tried again in a while.
            self.asked = Some((Instant::now(), laser));
            let _ = write_ask(&file, laser, now);
        }
    }
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.ask(false, false, 0);
    }
}

/// Written beside it first, so that nobody reads half of it.
fn write_ask(file: &Path, laser: bool, now: i64) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let ask = serde_json::json!({
        "format": FORMAT,
        "program": "SC Watch MFD",
        "wants": if laser { &["rock", "laser"][..] } else { &["rock"] },
        "at": now,
    });
    let new = file.with_extension("json.new");
    std::fs::write(&new, format!("{ask}\n"))?;
    std::fs::rename(new, file)
}

fn read(file: &Path, now: i64) -> Option<Says> {
    // Nothing else belongs here, so anything large is not read.
    if std::fs::metadata(file).ok()?.len() > MOST_BYTES {
        return None;
    }
    parse(&std::fs::read_to_string(file).ok()?, now)
}

fn parse(text: &str, now: i64) -> Option<Says> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.get("format")?.as_u64()? != FORMAT {
        return None;
    }
    let at = value.get("at")?.as_i64()?;
    if now.checked_sub(at)?.unsigned_abs() > LATE_MS {
        return None;
    }
    let program: String = value.get("program")?.as_str()?.chars().take(40).collect();
    let signal = value.get("signal").and_then(Value::as_u64);
    let reader = match signal.and_then(|s| u32::try_from(s).ok()).filter(|s| *s > 0) {
        Some(number) => Reader::Reads(number, program),
        None => Reader::Looking(program),
    };
    let hud = match value.get("rock") {
        None => Hud::Unread,
        Some(rock) => measured(rock).map_or(Hud::Empty, Hud::Shows),
    };
    let gear = value.get("gear").and_then(fitted);
    Some(Says { reader, hud, gear })
}

/// A word off the screen, cut to a length that a name has.
fn word(value: &Value, key: &str) -> String {
    let text = value.get(key).and_then(Value::as_str).unwrap_or_default();
    text.chars().filter(|c| !c.is_control()).take(30).collect()
}

fn fitted(gear: &Value) -> Option<Gear> {
    gear.get("laser")?.as_str()?;
    let part = |m: &Value| {
        let number = |key: &str| m.get(key).and_then(Value::as_f64);
        Part {
            name: word(m, "name"),
            power: number("power"),
            window: number("window"),
        }
    };
    let modules = gear.get("modules")?.as_array()?;
    Some(Gear {
        laser: word(gear, "laser"),
        modules: modules.iter().take(MOST_MODULES).map(part).collect(),
        at: gear.get("at")?.as_i64()?,
    })
}

/// The rock, if its numbers can be true.
fn measured(rock: &Value) -> Option<Measured> {
    let number = |key: &str| rock.get(key).and_then(Value::as_f64);
    Some(Measured {
        name: word(rock, "name"),
        mass: number("mass").filter(|m| (0.0..1e7).contains(m))?,
        resistance: number("resistance").filter(|r| (0.0..=100.0).contains(r))?,
        resistance_change: number("resistance_change"),
        instability: number("instability").filter(|i| (0.0..1e7).contains(i)),
        instability_change: number("instability_change"),
        verdict: word(rock, "verdict"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    #[test]
    fn the_number_comes_from_a_program_that_runs() {
        let file = |signal: &str, ago: i64| {
            format!(
                "{{\"format\":1,\"program\":\"SC Mining Overlay\",\"signal\":{signal},\"at\":{}}}",
                NOW - ago
            )
        };
        let name = || "SC Mining Overlay".to_owned();
        let parse = |text: &str, now| parse(text, now).map(|says| says.reader);
        assert_eq!(parse(&file("3170", 100), NOW), Some(Reader::Reads(3170, name())));
        assert_eq!(parse(&file("null", 100), NOW), Some(Reader::Looking(name())));
        assert_eq!(parse(&file("3170", 60_000), NOW), None, "it has stopped");
        assert_eq!(parse(&file("3170", -60_000), NOW), None, "the clock was set back");
        for bad in ["", "{}", "[]", "{\"format\":2}"] {
            assert_eq!(parse(bad, NOW), None, "{bad}");
        }
        let never = format!(
            "{{\"format\":1,\"program\":\"x\",\"signal\":1,\"at\":{}}}",
            i64::MIN
        );
        assert_eq!(parse(&never, NOW), None);
        assert_eq!(parse(&file("99999999999", 0), NOW), Some(Reader::Looking(name())));
    }

    #[test]
    fn the_rock_comes_with_it_when_it_is_read() {
        let hud = |rock: &str| {
            let text = format!("{{\"format\":1,\"program\":\"x\",\"signal\":null,\"at\":{NOW}{rock}}}");
            parse(&text, NOW).map(|says| says.hud)
        };
        assert_eq!(hud(""), Some(Hud::Unread), "an older program");
        assert_eq!(hud(",\"rock\":null"), Some(Hud::Empty));
        let gold = ",\"rock\":{\"name\":\"GOLD (ORE)\",\"mass\":3122,\"resistance\":53,\
                    \"resistance_change\":24,\"instability\":164.12,\"instability_change\":null,\
                    \"verdict\":\"IMPOSSIBLE\"}";
        let is = Measured {
            name: "GOLD (ORE)".to_owned(),
            mass: 3122.0,
            resistance: 53.0,
            resistance_change: Some(24.0),
            instability: Some(164.12),
            instability_change: None,
            verdict: "IMPOSSIBLE".to_owned(),
        };
        assert_eq!(hud(gold), Some(Hud::Shows(is)));
        for bad in [
            gold.replace("53", "153"),
            gold.replace("3122", "-1"),
            gold.replace("3122", "\"much\""),
            ",\"rock\":7".to_owned(),
        ] {
            assert_eq!(hud(&bad), Some(Hud::Empty), "{bad}");
        }
    }

    #[test]
    fn what_is_fitted_comes_with_it_too() {
        let gear = |gear: &str| {
            let text = format!(
                "{{\"format\":1,\"program\":\"x\",\"signal\":null,\"at\":{NOW},\"rock\":null{gear}}}"
            );
            parse(&text, NOW).expect("a file").gear
        };
        assert_eq!(gear(""), None);
        let helix = ",\"gear\":{\"laser\":\"HELIX II\",\"modules\":[{\"name\":\"FOCUS III\",\
                     \"power\":-5,\"window\":null}],\"at\":7}";
        let is = Gear {
            laser: "HELIX II".to_owned(),
            modules: vec![Part {
                name: "FOCUS III".to_owned(),
                power: Some(-5.0),
                window: None,
            }],
            at: 7,
        };
        assert_eq!(gear(helix), Some(is));
        let none = ",\"gear\":{\"laser\":\"\",\"modules\":[],\"at\":7}";
        assert_eq!(gear(none).map(|g| g.laser), Some(String::new()));
        for bad in [
            helix.replace("\"at\":7", "\"at\":null"),
            helix.replace("\"HELIX II\"", "2"),
            ",\"gear\":null".to_owned(),
        ] {
            assert_eq!(gear(&bad), None, "{bad}");
        }
    }

    #[test]
    fn it_asks_for_the_rock_only_while_it_wants_it() {
        let dir = tempfile::tempdir().expect("a folder");
        let ask = dir.path().join("sc-watch").join("ask.json");
        let mut scan = Scan::at(Some(ask.with_file_name("scan.json")));
        scan.ask(false, true, NOW);
        assert!(!ask.exists());
        scan.ask(true, false, NOW);
        let text = std::fs::read_to_string(&ask).expect("written");
        let value: Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(value["wants"], serde_json::json!(["rock"]));
        assert_eq!(
            (value["format"].as_u64(), value["at"].as_i64()),
            (Some(1), Some(NOW))
        );
        // Not at every frame, but again and again.
        std::fs::write(&ask, "untouched").expect("written");
        scan.ask(true, false, NOW);
        assert_eq!(std::fs::read_to_string(&ask).expect("there"), "untouched");
        scan.asked = Instant::now().checked_sub(ASK_EVERY).map(|at| (at, false));
        scan.ask(true, false, NOW);
        assert_ne!(std::fs::read_to_string(&ask).expect("there"), "untouched");
        // But at once when it wants something else.
        scan.ask(true, true, NOW);
        let text = std::fs::read_to_string(&ask).expect("written");
        let value: Value = serde_json::from_str(&text).expect("JSON");
        assert_eq!(value["wants"], serde_json::json!(["rock", "laser"]));
        scan.ask(false, true, NOW);
        assert!(!ask.exists());
        scan.ask(true, true, NOW);
        drop(scan);
        assert!(!ask.exists(), "the MFD has closed");
        let left = std::fs::read_dir(dir.path().join("sc-watch"))
            .expect("there")
            .count();
        assert_eq!(left, 0);
    }

    #[test]
    fn without_the_file_the_reader_is_missing() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("scan.json");
        let mut scan = Scan::at(Some(file.clone()));
        assert_eq!(scan.look(NOW).reader, Reader::Missing);
        let text = format!("{{\"format\":1,\"program\":\"SC Watch\",\"signal\":4240,\"at\":{NOW}}}");
        std::fs::write(&file, text).expect("written");
        assert_eq!(scan.look(NOW).reader, Reader::Missing, "it looked a moment ago");
        scan.looked = None;
        assert_eq!(scan.look(NOW).reader.number(), Some(4240));
        std::fs::write(&file, " ".repeat(5000)).expect("written");
        scan.looked = None;
        assert_eq!(scan.look(NOW).reader, Reader::Missing);
    }
}

//! The scan number that SC Mining Overlay or SC Watch reads off the game's screen. Whichever runs
//! writes it to a small file in the player's folder for such things, and this reads it from there:
//! no network, and nothing of the screen itself.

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

const FORMAT: u64 = 1;
/// The programs write at least every five seconds. One that is this late has stopped.
const LATE_MS: u64 = 12_000;
const LOOK_EVERY: Duration = Duration::from_millis(250);
/// Far more than such a file has.
const MOST_BYTES: u64 = 4096;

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
    is: Reader,
}

impl Scan {
    pub fn usual() -> Self {
        Self {
            file: usual_file(),
            ..Self::default()
        }
    }

    /// Looks at the file, at most four times a second. `now` is in Unix milliseconds.
    pub fn look(&mut self, now: i64) -> &Reader {
        if self.looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
            self.looked = Some(Instant::now());
            self.is = self
                .file
                .as_deref()
                .and_then(|f| read(f, now))
                .unwrap_or_default();
        }
        &self.is
    }
}

fn read(file: &Path, now: i64) -> Option<Reader> {
    // Nothing else belongs here, so anything large is not read.
    if std::fs::metadata(file).ok()?.len() > MOST_BYTES {
        return None;
    }
    parse(&std::fs::read_to_string(file).ok()?, now)
}

fn parse(text: &str, now: i64) -> Option<Reader> {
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
    Some(
        match signal.and_then(|s| u32::try_from(s).ok()).filter(|s| *s > 0) {
            Some(number) => Reader::Reads(number, program),
            None => Reader::Looking(program),
        },
    )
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
    fn without_the_file_the_reader_is_missing() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("scan.json");
        let mut scan = Scan {
            file: Some(file.clone()),
            ..Scan::default()
        };
        assert_eq!(scan.look(NOW), &Reader::Missing);
        let text = format!("{{\"format\":1,\"program\":\"SC Watch\",\"signal\":4240,\"at\":{NOW}}}");
        std::fs::write(&file, text).expect("written");
        assert_eq!(scan.look(NOW), &Reader::Missing, "it looked a moment ago");
        scan.looked = None;
        assert_eq!(scan.look(NOW).number(), Some(4240));
        std::fs::write(&file, " ".repeat(5000)).expect("written");
        scan.looked = None;
        assert_eq!(scan.look(NOW), &Reader::Missing);
    }
}

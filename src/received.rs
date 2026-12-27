//! The blueprints the player has received. The game says so once, in a notice that it also writes
//! to its `Game.log`, and keeps the logs of earlier runs in `logbackups` next to it. This reads
//! them all, each only once, and then follows the newest.
//!
//! The notice is in the language of the game: only the English one is known here. It doesn't say
//! whose blueprint it is, so on a computer that several players share, all of theirs count.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use crate::profile;
use crate::stash::Received;

/// What the logs of a channel said since the last time.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct News {
    /// The channel's folder, such as `LIVE`.
    pub channel: String,
    pub names: Vec<String>,
    /// The old logs that are done with, each with its length.
    pub files: Vec<(String, u64)>,
}

/// Blueprints from before the game had this notice for good were wiped.
const SINCE: &str = "2026-03-01";

const NOTICE: &[u8] = b"<SHUDEvent_OnNotification> Added notification \"";
const RECEIVED: &str = "Received Blueprint: ";
/// How far into a line the notice begins at the latest: after the time and the level.
const START: usize = 80;

/// The name of the blueprint that a line of the log says was received.
fn received(line: &[u8]) -> Option<String> {
    let head = &line[..line.len().min(START + NOTICE.len())];
    let at = head.windows(NOTICE.len()).position(|w| w == NOTICE)?;
    let line = String::from_utf8_lossy(line);
    let time = line.strip_prefix('<')?;
    if time.get(..SINCE.len())? < SINCE {
        return None;
    }
    let notice = line.get(at + NOTICE.len()..)?.strip_prefix(RECEIVED)?;
    // A name can have quotes of its own: `Demeco "Purgatory Camo" LMG`.
    let name = notice.split_once(": \" [").map_or(notice, |n| n.0).trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Reads whole lines from `offset` on, and says where it got to.
fn read_from(file: &mut File, offset: u64, names: &mut Vec<String>) -> std::io::Result<u64> {
    file.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::with_capacity(1 << 18, file);
    let (mut line, mut offset) = (Vec::new(), offset);
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        // The game may be in the middle of writing the last line.
        if line.last() != Some(&b'\n') {
            return Ok(offset);
        }
        offset += read as u64;
        names.extend(received(&line));
    }
}

/// The game's current log, which it starts anew each time it runs.
struct Tail {
    file: PathBuf,
    /// How the file began, to tell a new one of the same name.
    head: Vec<u8>,
    offset: u64,
}

impl Tail {
    fn read(&mut self, names: &mut Vec<String>) -> std::io::Result<()> {
        let mut file = File::open(&self.file)?;
        let mut head = Vec::new();
        file.by_ref().take(256).read_to_end(&mut head)?;
        if !head.starts_with(&self.head) || file.metadata()?.len() < self.offset {
            self.offset = 0;
        }
        self.head = head;
        self.offset = read_from(&mut file, self.offset, names)?;
        Ok(())
    }
}

/// The old logs next to the current one that weren't read before, or have grown since.
fn old_logs(log: &Path, known: &BTreeMap<String, u64>) -> Vec<(PathBuf, String, u64)> {
    let Some(folder) = log.parent().map(|f| f.join("logbackups")) else {
        return Vec::new();
    };
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let length = entry.metadata().ok().filter(std::fs::Metadata::is_file)?.len();
            let log = Path::new(&name).extension()?.eq_ignore_ascii_case("log");
            (log && known.get(&name) != Some(&length)).then(|| (entry.path(), name, length))
        })
        .collect()
}

fn channel_name(log: &Path) -> String {
    let folder = log.parent().and_then(Path::file_name);
    folder
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Follows the logs in a thread of its own, until it is dropped.
pub struct Watcher {
    news: Receiver<News>,
    _alive: Arc<()>,
}

const READ_EVERY: Duration = Duration::from_secs(1);
/// How often to look for another channel's log.
const LOOK_EVERY: Duration = Duration::from_secs(5);

impl Watcher {
    /// `known`: what was read on earlier days.
    pub fn start(game_folders: Vec<PathBuf>, known: BTreeMap<String, Received>) -> Self {
        let (tell, news) = channel();
        let alive = Arc::new(());
        let watched = Arc::downgrade(&alive);
        // Without the thread the player says themself what they have, and nothing else is wrong.
        let _ = std::thread::Builder::new()
            .name("blueprints".to_owned())
            .spawn(move || follow(&watched, &tell, &game_folders, &known));
        Self { news, _alive: alive }
    }

    pub fn news(&self) -> Option<News> {
        self.news.try_recv().ok()
    }
}

fn follow(
    alive: &Weak<()>,
    tell: &Sender<News>,
    game_folders: &[PathBuf],
    known: &BTreeMap<String, Received>,
) {
    let mut channels = Vec::new();
    let mut tail: Option<Tail> = None;
    let mut looked: Option<Instant> = None;
    while alive.strong_count() > 0 {
        if looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
            looked = Some(Instant::now());
            // Looking for the game goes through every drive, so once is enough when it finds one.
            if channels.is_empty() {
                channels = profile::channels(game_folders);
            }
            let newest = profile::newest_log(&channels);
            if tail.as_ref().map(|t| &t.file) != newest.as_ref() {
                tail = newest.map(|file| Tail {
                    file,
                    head: Vec::new(),
                    offset: 0,
                });
                if let Some(tail) = &tail
                    && !old(&tail.file, tell, known)
                {
                    return;
                }
            }
        }
        if let Some(tail) = &mut tail {
            let mut names = Vec::new();
            // A log that can't be read now may be readable the next time.
            let _ = tail.read(&mut names);
            if !names.is_empty() {
                let news = News {
                    channel: channel_name(&tail.file),
                    names,
                    files: Vec::new(),
                };
                if tell.send(news).is_err() {
                    return;
                }
            }
        }
        std::thread::sleep(READ_EVERY);
    }
}

/// Says which channel is in use, and reads its old logs. Returns whether anyone listens.
fn old(log: &Path, tell: &Sender<News>, known: &BTreeMap<String, Received>) -> bool {
    let channel = channel_name(log);
    let news = |names, files| News {
        channel: channel.clone(),
        names,
        files,
    };
    if tell.send(news(Vec::new(), Vec::new())).is_err() {
        return false;
    }
    let nothing = BTreeMap::new();
    let known = known.get(&channel).map_or(&nothing, |r| &r.files);
    let mut logs = old_logs(log, known);
    logs.sort();
    logs.into_iter().all(|(path, name, length)| {
        let mut names = Vec::new();
        let read = File::open(path).and_then(|mut file| read_from(&mut file, 0, &mut names));
        // One that can't be read now is tried again the next time the MFD starts.
        let files = read.map(|_| (name, length)).into_iter().collect();
        tell.send(news(names, files)).is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    // Invented lines, in the shape that other tools' parsers document. No real log is in here.
    fn notice(date: &str, text: &str) -> String {
        format!(
            "<{date}T17:15:41.684Z> [Notice] <SHUDEvent_OnNotification> Added notification \"{text}: \" \
             [23] to queue. New queue size: 1, MissionId: [00000000-0000-0000-0000-000000000000] \
             [Team_CoreGameplayFeatures][Missions][Comms]\n"
        )
    }

    fn is(line: &str) -> Option<String> {
        received(line.as_bytes())
    }

    #[test]
    fn a_received_blueprint_is_found_by_its_name() {
        let line = |name| notice("2026-11-20", &format!("Received Blueprint: {name}"));
        assert_eq!(is(&line("OptiMax")), Some("OptiMax".to_owned()));
        assert_eq!(
            is(&line("Demeco \"Purgatory Camo\" LMG")),
            Some("Demeco \"Purgatory Camo\" LMG".to_owned())
        );
        assert_eq!(
            is(&line("Schrödinger Kühler")),
            Some("Schrödinger Kühler".to_owned())
        );
        assert_eq!(is(&line("")), None);
    }

    #[test]
    fn other_lines_are_passed_over() {
        let echo = notice("2026-11-20", "Received Blueprint: OptiMax")
            .replace("SHUDEvent_OnNotification> Added", "UpdateNotificationItem> Added");
        assert_eq!(is(&echo), None);
        assert_eq!(is(&notice("2026-11-20", "Contract Complete")), None);
        let before = notice("2026-02-20", "Received Blueprint: OptiMax");
        assert_eq!(is(&before), None, "from before the wipe");
        assert_eq!(is("Received Blueprint: OptiMax\n"), None);
        assert_eq!(is(""), None);
        // A player who types such a line in chat gives nobody a blueprint.
        let chat = format!(
            "<2026-11-20T17:15:41.684Z> [Notice] <Chat> somebody with quite a long name here says: {}",
            notice("2026-11-20", "Received Blueprint: OptiMax")
        );
        assert_eq!(is(&chat), None);
    }

    fn wait(watcher: &Watcher, done: impl Fn(&[News]) -> bool) -> Vec<News> {
        let start = Instant::now();
        let mut all = Vec::new();
        while !done(&all) {
            assert!(start.elapsed() < Duration::from_secs(20), "{all:?}");
            match watcher.news() {
                Some(news) => all.push(news),
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
        all
    }

    #[test]
    fn old_logs_are_read_once_and_the_new_one_is_followed() {
        let dir = tempfile::tempdir().expect("a folder");
        let live = dir.path().join("StarCitizen").join("LIVE");
        let backups = live.join("logbackups");
        fs::create_dir_all(&backups).expect("made");
        fs::create_dir_all(live.join("USER")).expect("made");
        let old = notice("2026-10-01", "Received Blueprint: Sabir");
        fs::write(backups.join("Game Build(1) 01 Oct 26.log"), &old).expect("written");
        fs::write(backups.join("read before.log"), &old).expect("written");
        fs::write(backups.join("notes.txt"), &old).expect("written");
        let log = live.join("Game.log");
        fs::write(&log, notice("2026-11-20", "Received Blueprint: OptiMax")).expect("written");
        let known = Received {
            files: BTreeMap::from([("read before.log".to_owned(), old.len() as u64)]),
            ..Received::default()
        };
        let known = BTreeMap::from([("LIVE".to_owned(), known)]);
        let watcher = Watcher::start(vec![dir.path().join("StarCitizen")], known);
        let names = |all: &[News]| all.iter().flat_map(|n| n.names.clone()).collect::<Vec<_>>();
        let all = wait(&watcher, |all| names(all).len() == 2);
        assert!(all.iter().all(|n| n.channel == "LIVE"));
        assert_eq!(names(&all), ["Sabir", "OptiMax"]);
        let files: Vec<_> = all.iter().flat_map(|n| &n.files).collect();
        assert_eq!(files.len(), 1, "{files:?}");
        assert_eq!(files[0].1, old.len() as u64);

        // One comes in while the MFD runs.
        let mut open = fs::OpenOptions::new().append(true).open(&log).expect("there");
        let line = notice("2026-11-21", "Received Blueprint: Okunis");
        open.write_all(line.as_bytes()).expect("written");
        let all = wait(&watcher, |all| !all.is_empty());
        assert_eq!(names(&all), ["Okunis"]);
        // The game starts again with a log of its own.
        fs::write(&log, notice("2026-11-22", "Received Blueprint: BoreMax")).expect("written");
        let all = wait(&watcher, |all| !all.is_empty());
        assert_eq!(names(&all), ["BoreMax"]);
    }
}

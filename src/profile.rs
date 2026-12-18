//! Finds the telemetry passphrase that the game saves in the player profile, so the player
//! doesn't have to copy it: `<channel>/USER/Client/<n>/Profiles/default/attributes.xml`, row
//! `<Attr name="GameTelemetryPassphrase" value="..."/>`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sc_telemetry_client::Passphrase;

const ATTRIBUTE: &str = "GameTelemetryPassphrase";
const GAME_EXES: &[&str] = &["StarCitizen.exe", "StarCitizenDev.exe"];

/// A passphrase read from a profile, and where it came from.
#[derive(Clone, Debug)]
pub struct Found {
    pub passphrase: Passphrase,
    /// The channel folder's name, such as `LIVE`.
    pub channel: String,
    pub file: PathBuf,
}

/// Why no passphrase was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// No game folder was found.
    NoGame,
    /// Game folders, but no player profile in them yet.
    NoProfile,
    /// Profiles, but none holds a passphrase: telemetry has never been turned on.
    NoPassphrase,
    /// A passphrase that isn't printable ASCII or is too long.
    Invalid,
}

impl Miss {
    pub fn explain(self) -> &'static str {
        match self {
            Miss::NoGame => "Star Citizen was not found. Start the game, or pass --game <folder>.",
            Miss::NoProfile => "No player profile yet. Start the game once.",
            Miss::NoPassphrase => {
                "No telemetry passphrase in the profile. In the game, set Options > Comms, FOIP, \
                 VR & Head Tracking > Game Telemetry to Yes."
            }
            Miss::Invalid => "The passphrase in the profile is not valid. Make a new one in the game.",
        }
    }
}

/// What one profile says.
#[derive(Debug, PartialEq, Eq)]
pub enum Lookup {
    Found(Passphrase),
    Missing,
    Invalid,
}

/// Reads the passphrase row of an `attributes.xml`. Unreadable XML counts as missing.
pub fn passphrase_in(xml: &str) -> Lookup {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Lookup::Missing;
    };
    let Some(row) = doc
        .descendants()
        .find(|n| n.has_tag_name("Attr") && n.attribute("name") == Some(ATTRIBUTE))
    else {
        return Lookup::Missing;
    };
    match Passphrase::parse(row.attribute("value").unwrap_or_default()) {
        Ok(Some(passphrase)) => Lookup::Found(passphrase),
        Ok(None) => Lookup::Missing,
        Err(_) => Lookup::Invalid,
    }
}

/// Every client's default profile under a channel folder.
pub fn profile_files(channel: &Path) -> Vec<PathBuf> {
    let Some(clients) = child(channel, "USER").and_then(|user| child(&user, "Client")) else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(clients) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|client| {
            let profiles = child(&client.path(), "Profiles")?;
            let file = child(&child(&profiles, "default")?, "attributes.xml")?;
            file.is_file().then_some(file)
        })
        .collect()
}

/// Looks through the profiles of these channel folders, newest profile first.
pub fn lookup_in(channels: &[PathBuf]) -> Result<Found, Miss> {
    if channels.is_empty() {
        return Err(Miss::NoGame);
    }
    let mut files: Vec<(Option<SystemTime>, PathBuf, &Path)> = channels
        .iter()
        .flat_map(|channel| {
            profile_files(channel)
                .into_iter()
                .map(move |file| (modified(&file), file, channel.as_path()))
        })
        .collect();
    if files.is_empty() {
        return Err(Miss::NoProfile);
    }
    // Newest first; files whose time cannot be read go last.
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    let mut saw_invalid = false;
    for (_, file, channel) in files {
        let Ok(xml) = fs::read_to_string(&file) else {
            continue;
        };
        match passphrase_in(&xml) {
            Lookup::Found(passphrase) => {
                return Ok(Found {
                    passphrase,
                    channel: folder_name(channel),
                    file,
                });
            }
            Lookup::Invalid => saw_invalid = true,
            Lookup::Missing => {}
        }
    }
    Err(if saw_invalid {
        Miss::Invalid
    } else {
        Miss::NoPassphrase
    })
}

/// Looks in the running game's channel first, then every install it can find.
pub fn lookup(extra: &[PathBuf]) -> Result<Found, Miss> {
    let mut channels = Vec::new();
    if let Some(channel) = running_channel() {
        channels.push(channel);
    }
    for folder in extra.iter().cloned().chain(install_folders()) {
        for channel in channels_in(&folder) {
            if !channels.contains(&channel) {
                channels.push(channel);
            }
        }
    }
    lookup_in(&channels)
}

/// A folder given as a channel (`.../StarCitizen/LIVE`) or as the folder that holds the
/// channels (`.../StarCitizen`).
pub fn channels_in(folder: &Path) -> Vec<PathBuf> {
    if child(folder, "USER").is_some() || child(folder, "Bin64").is_some() {
        return vec![folder.to_path_buf()];
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut channels: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && (child(p, "USER").is_some() || child(p, "Bin64").is_some()))
        .collect();
    channels.sort();
    channels
}

/// The usual places of the `StarCitizen` folder that holds the channels.
fn install_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if cfg!(windows) {
        for drive in 'C'..='Z' {
            folders.push(PathBuf::from(format!(
                r"{drive}:\Program Files\Roberts Space Industries\StarCitizen"
            )));
            folders.push(PathBuf::from(format!(
                r"{drive}:\Roberts Space Industries\StarCitizen"
            )));
        }
    } else {
        // Wine prefixes: the one in use, the LUG Helper's, the usual Lutris one, and Bottles.
        let mut prefixes: Vec<PathBuf> = Vec::new();
        if let Some(prefix) = std::env::var_os("WINEPREFIX") {
            prefixes.push(prefix.into());
        }
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            let lug = home.join(".config/starcitizen-lug/winedir.conf");
            if let Ok(text) = fs::read_to_string(lug)
                && let Some(line) = text.lines().map(str::trim).find(|l| !l.is_empty())
            {
                prefixes.push(PathBuf::from(line));
            }
            prefixes.push(home.join("Games/star-citizen"));
            if let Ok(bottles) = fs::read_dir(home.join(".local/share/bottles/bottles")) {
                prefixes.extend(bottles.flatten().map(|b| b.path()));
            }
        }
        for prefix in prefixes {
            folders.push(prefix.join("drive_c/Program Files/Roberts Space Industries/StarCitizen"));
        }
    }
    folders.retain(|f| f.is_dir());
    folders
}

/// The channel folder of the running game, when its program path can be read (Windows).
fn running_channel() -> Option<PathBuf> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let exe = system
        .processes()
        .values()
        .filter(|p| {
            let name = p.name().to_string_lossy();
            GAME_EXES.iter().any(|exe| exe.eq_ignore_ascii_case(&name))
        })
        .max_by_key(|p| p.start_time())?
        .exe()?
        .to_path_buf();
    // `<channel>/Bin64/StarCitizen.exe`. Under Wine the path is Wine's own program instead.
    let channel = exe.parent()?.parent()?.to_path_buf();
    child(&channel, "USER")
        .or(child(&channel, "Bin64"))
        .map(|_| channel)
}

fn modified(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).and_then(|m| m.modified()).ok()
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A child of `dir` by name in any letter case, as the game's folders differ in case.
fn child(dir: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn attributes(rows: &str) -> String {
        format!("<Attributes Version=\"35\">\n {rows}\n</Attributes>\n")
    }

    fn profile(channel: &Path, client: &str, xml: &str, age_secs: u64) -> PathBuf {
        let dir = channel.join("USER/Client").join(client).join("Profiles/default");
        fs::create_dir_all(&dir).expect("writable");
        let file = dir.join("attributes.xml");
        fs::write(&file, xml).expect("writable");
        let when = SystemTime::now() - Duration::from_secs(age_secs);
        fs::File::options()
            .write(true)
            .open(&file)
            .and_then(|f| f.set_modified(when))
            .expect("mtime is settable");
        file
    }

    fn pass(text: &str) -> Passphrase {
        Passphrase::parse(text).expect("valid").expect("not empty")
    }

    #[test]
    fn the_row_is_read_and_unescaped() {
        let xml = attributes(
            "<Attr name=\"Other\" value=\"x\"/>\n <Attr name=\"GameTelemetryPassphrase\" value=\"red&amp;green\"/>",
        );
        assert_eq!(passphrase_in(&xml), Lookup::Found(pass("red&green")));
    }

    #[test]
    fn missing_blank_broken_and_invalid_rows() {
        assert_eq!(
            passphrase_in(&attributes("<Attr name=\"Other\" value=\"x\"/>")),
            Lookup::Missing
        );
        assert_eq!(
            passphrase_in(&attributes(
                "<Attr name=\"GameTelemetryPassphrase\" value=\"  \"/>"
            )),
            Lookup::Missing
        );
        assert_eq!(passphrase_in("<Attributes><Attr name="), Lookup::Missing);
        assert_eq!(
            passphrase_in(&attributes(
                "<Attr name=\"GameTelemetryPassphrase\" value=\"blå\"/>"
            )),
            Lookup::Invalid
        );
    }

    #[test]
    fn the_newest_profile_wins_across_channels() {
        let dir = tempfile::tempdir().expect("temp dir");
        let live = dir.path().join("LIVE");
        let ptu = dir.path().join("PTU");
        profile(
            &live,
            "0",
            &attributes("<Attr name=\"GameTelemetryPassphrase\" value=\"old-one\"/>"),
            600,
        );
        profile(
            &ptu,
            "0",
            &attributes("<Attr name=\"GameTelemetryPassphrase\" value=\"new-one\"/>"),
            5,
        );
        let channels = channels_in(dir.path());
        assert_eq!(channels, vec![live, ptu]);
        let found = lookup_in(&channels).expect("found");
        assert_eq!(found.passphrase, pass("new-one"));
        assert_eq!(found.channel, "PTU");
    }

    #[test]
    fn folder_names_match_in_any_case() {
        let dir = tempfile::tempdir().expect("temp dir");
        let channel = dir.path().join("LIVE");
        let file = channel.join("user/client/0/profiles/Default");
        fs::create_dir_all(&file).expect("writable");
        fs::write(
            file.join("Attributes.xml"),
            attributes("<Attr name=\"GameTelemetryPassphrase\" value=\"abc\"/>"),
        )
        .expect("writable");
        assert_eq!(lookup_in(&[channel]).expect("found").passphrase, pass("abc"));
    }

    #[test]
    fn why_nothing_was_found() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert_eq!(lookup_in(&[]).unwrap_err(), Miss::NoGame);
        let channel = dir.path().join("LIVE");
        fs::create_dir_all(channel.join("Bin64")).expect("writable");
        assert_eq!(
            lookup_in(std::slice::from_ref(&channel)).unwrap_err(),
            Miss::NoProfile
        );
        profile(
            &channel,
            "0",
            &attributes("<Attr name=\"Other\" value=\"x\"/>"),
            0,
        );
        assert_eq!(lookup_in(&[channel]).unwrap_err(), Miss::NoPassphrase);
    }
}

//! What the player carries and where they are hurt. The telemetry has neither, but the game
//! writes both to its own `Game.log` as they happen, so this follows that file.
//!
//! The file is only read, and nothing of it is kept but this: the class, number and place of the
//! player's own items, and the part and tier of their injuries. Lines about other players are
//! passed over, which is why reading waits until the telemetry has said who the player is.
//!
//! CIG doesn't document the log and changes it between releases. A line this doesn't know is no
//! error: the page then shows less.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use sc_telemetry_proto::v1::TelemetryStreamResponse;
use sc_telemetry_proto::v1::game_event::GameEventType;

use crate::{items, profile};

/// A part of the body, as the game divides it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Head,
    Torso,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl Part {
    pub const ALL: [Part; 6] = [
        Part::Head,
        Part::Torso,
        Part::LeftArm,
        Part::RightArm,
        Part::LeftLeg,
        Part::RightLeg,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::Head => "HEAD",
            Part::Torso => "TORSO",
            Part::LeftArm => "LEFT ARM",
            Part::RightArm => "RIGHT ARM",
            Part::LeftLeg => "LEFT LEG",
            Part::RightLeg => "RIGHT LEG",
        }
    }

    /// From `Left arm` in a notice, or `leftArm` in a med bed's line.
    fn parse(text: &str) -> Option<Part> {
        let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        Part::ALL.into_iter().find(|p| {
            let name: String = p.name().chars().filter(|c| !c.is_whitespace()).collect();
            name.eq_ignore_ascii_case(&text)
        })
    }
}

/// Where the game puts an item on the player, for the places the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Hand,
    Primary,
    Secondary,
    Sidearm,
    Utility,
}

fn place(port: &str) -> Option<Place> {
    let port = port.to_ascii_lowercase();
    let port = port.strip_prefix("itemport_").unwrap_or(&port);
    if port.ends_with("hand_right") {
        Some(Place::Hand)
    } else if port.starts_with("wep_stocked") {
        Some(if port.ends_with('3') {
            Place::Secondary
        } else {
            Place::Primary
        })
    } else if port == "wep_sidearm" {
        Some(Place::Sidearm)
    } else if port.starts_with("utility_attach") || port.starts_with("gadget_attach") {
        Some(Place::Utility)
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    class: String,
    id: String,
    port: String,
    /// For an item in the hand, the place it was taken from.
    home: Option<String>,
    /// When the log says it came there, in milliseconds.
    at: i64,
}

/// One of the places the page shows, and what is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub label: &'static str,
    pub item: Option<String>,
    /// The item belongs here and is in the player's hand now.
    pub in_hand: bool,
}

/// How many cards [`Body::cards`] gives.
pub const CARDS: usize = 6;

/// What the log says of the player now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Body {
    items: Vec<Item>,
    injuries: Vec<(Part, u8)>,
}

/// How long before the body itself an item may be listed and still belong to it. The game lists
/// everything on the player when they enter the universe or respawn, and may take a while.
const SAME_LISTING_MS: i64 = 30_000;

impl Body {
    /// The injured parts, each with its tier: 1 is the worst, 3 the mildest.
    pub fn injuries(&self) -> &[(Part, u8)] {
        &self.injuries
    }

    pub fn tier(&self, part: Part) -> Option<u8> {
        self.injuries.iter().find(|i| i.0 == part).map(|i| i.1)
    }

    pub fn cards(&self) -> [Card; CARDS] {
        let at = |wanted: Place| {
            self.items
                .iter()
                .filter(move |i| i.home.as_deref().or(Some(&i.port)).and_then(place) == Some(wanted))
        };
        let card = |label, item: Option<&Item>| Card {
            label,
            item: item.map(|i| items::name(&i.class)),
            in_hand: item.is_some_and(|i| i.home.is_some()),
        };
        // The log doesn't say when something is put down, so a box or a drink would stay in the
        // hand for good. Weapons and tools go back to their places, which it does say.
        let hand = self
            .items
            .iter()
            .find(|i| place(&i.port) == Some(Place::Hand) && (i.home.is_some() || items::is_gear(&i.class)));
        let mut utility: Vec<&Item> = at(Place::Utility).collect();
        let port = |i: &Item| i.home.clone().unwrap_or_else(|| i.port.clone());
        // `utility_…` before `gadget_…`, then by number.
        utility.sort_by_key(|i| (port(i).starts_with('g'), port(i)));
        [
            Card {
                label: "IN HAND",
                item: hand.map(|i| items::name(&i.class)),
                in_hand: hand.is_some(),
            },
            card("PRIMARY", at(Place::Primary).next()),
            card("SECONDARY", at(Place::Secondary).next()),
            card("SIDEARM", at(Place::Sidearm).next()),
            card("UTILITY 1", utility.first().copied()),
            card("UTILITY 2", utility.get(1).copied()),
        ]
    }

    /// Puts an item in a place. The log has no line for one leaving a place, so an item is where
    /// it was last put, until another takes that place.
    pub fn receive(&mut self, class: &str, id: &str, port: &str, at: i64) {
        let before = self
            .items
            .iter()
            .position(|i| i.id == id && i.class == class)
            .map(|i| self.items.remove(i));
        self.items.retain(|i| i.port != port);
        let home = if place(port) == Some(Place::Hand) {
            before.and_then(|b| b.home.or((b.port != port).then_some(b.port)))
        } else {
            // Its place is taken, so what is in the hand has none any more.
            for item in &mut self.items {
                item.home.take_if(|home| home == port);
            }
            None
        };
        self.items.push(Item {
            class: class.to_owned(),
            id: id.to_owned(),
            port: port.to_owned(),
            home,
            at,
        });
    }

    pub fn injure(&mut self, part: Part, tier: u8) {
        self.injuries.retain(|i| i.0 != part);
        self.injuries.push((part, tier));
        self.injuries.sort_unstable();
    }

    fn apply(&mut self, line: Line<'_>, at: i64, player: &str) {
        let me = |name: &str| name.eq_ignore_ascii_case(player);
        match line {
            Line::Item { who, port, .. } if me(who) && port.eq_ignore_ascii_case("Body_ItemPort") => {
                // A new body: what was on the last one is gone, and it has no injuries.
                self.items.retain(|i| at - i.at < SAME_LISTING_MS);
                self.injuries.clear();
            }
            Line::Item { who, class, id, port } if me(who) => self.receive(class, id, port, at),
            Line::Injury { part, tier } => self.injure(part, tier),
            Line::Dead { who } if me(who) => *self = Body::default(),
            Line::Healed { who, parts } if me(who) => self.injuries.retain(|i| !parts.contains(&i.0)),
            Line::MedBed => self.injuries.clear(),
            _ => {}
        }
    }
}

/// The lines this reads.
#[derive(Debug, PartialEq, Eq)]
enum Line<'a> {
    Item {
        who: &'a str,
        class: &'a str,
        id: &'a str,
        port: &'a str,
    },
    Injury {
        part: Part,
        tier: u8,
    },
    Healed {
        who: &'a str,
        parts: Vec<Part>,
    },
    /// The notice of a med bed that has treated the player.
    MedBed,
    Dead {
        who: &'a str,
    },
}

/// What stands between two pieces of text.
fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    Some(text.split_once(open)?.1.split_once(close)?.0)
}

/// Splits `<time> [Notice] <Tag> text` into its time, tag and text.
fn split(line: &str) -> Option<(&str, &str, &str)> {
    let (time, rest) = line.strip_prefix('<')?.split_once("> ")?;
    let rest = match rest.strip_prefix('[') {
        Some(level) => level.split_once("] ")?.1,
        None => rest,
    };
    let (tag, text) = rest.strip_prefix('<')?.split_once('>')?;
    Some((time, tag, text))
}

fn parse<'a>(tag: &str, text: &'a str) -> Option<Line<'a>> {
    match tag {
        "AttachmentReceived" => {
            // `local` is the game's own guess until the server has answered.
            if between(text, "Status[", "]")? != "persistent" {
                return None;
            }
            let mut attachment = between(text, "Attachment[", "]")?.split(',').map(str::trim);
            Some(Line::Item {
                who: between(text, "Player[", "]")?,
                class: attachment.nth(1)?,
                id: attachment.next()?,
                port: between(text, "Port[", "]")?,
            })
        }
        "SHUDEvent_OnNotification" => {
            let notice = text.split_once("Added notification \"")?.1;
            if notice.starts_with("Medical Bed:") {
                return Some(Line::MedBed);
            }
            // `Minor Injury Detected - Left arm - Tier 3 Treatment Required`
            let mut parts = notice.split_once(" Injury Detected - ")?.1.split(" - ");
            let part = Part::parse(parts.next()?)?;
            let tier = parts
                .next()?
                .strip_prefix("Tier ")?
                .chars()
                .next()?
                .to_digit(10)?;
            Some(Line::Injury {
                part,
                tier: u8::try_from(tier).ok().filter(|t| (1..=3).contains(t))?,
            })
        }
        "MED BED HEAL" if text.contains("Perform surgery event Success") => Some(Line::Healed {
            who: text.split_once("Actor: ")?.1.split([' ', ',']).next()?,
            parts: ["head", "torso", "leftArm", "rightArm", "leftLeg", "rightLeg"]
                .into_iter()
                .filter(|part| text.contains(&format!("{part}: true")))
                .filter_map(Part::parse)
                .collect(),
        }),
        "[ActorState] Dead" => Some(Line::Dead {
            who: between(text, "Actor '", "'")?,
        }),
        _ => None,
    }
}

fn milliseconds(time: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(time).map_or(0, |t| t.timestamp_millis())
}

/// How far into a log this has read. The game starts a new file each time it runs.
struct Tail {
    file: PathBuf,
    /// How the file began, to tell a new one of the same name.
    head: Vec<u8>,
    offset: u64,
    body: Body,
    /// How many lines about gear and about injuries there were.
    gear_lines: usize,
    injury_lines: usize,
}

impl Tail {
    fn new(file: PathBuf) -> Self {
        Self {
            file,
            head: Vec::new(),
            offset: 0,
            body: Body::default(),
            gear_lines: 0,
            injury_lines: 0,
        }
    }

    /// Reads what the game has written since the last time.
    fn read(&mut self, player: &str) -> std::io::Result<()> {
        let mut file = File::open(&self.file)?;
        let mut head = Vec::new();
        file.by_ref().take(256).read_to_end(&mut head)?;
        if !head.starts_with(&self.head) || file.metadata()?.len() < self.offset {
            *self = Tail::new(std::mem::take(&mut self.file));
        }
        self.head = head;
        file.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::with_capacity(1 << 18, file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let read = reader.read_until(b'\n', &mut line)?;
            // The game may be in the middle of writing the last line.
            if line.last() != Some(&b'\n') {
                return Ok(());
            }
            self.offset += read as u64;
            // Most lines have no tag worth a closer look.
            let text = String::from_utf8_lossy(&line);
            let Some((time, tag, text)) = split(&text) else {
                continue;
            };
            let Some(line) = parse(tag, text) else {
                continue;
            };
            match &line {
                Line::Item { who, .. } if who.eq_ignore_ascii_case(player) => self.gear_lines += 1,
                Line::Injury { .. } => self.injury_lines += 1,
                _ => {}
            }
            self.body.apply(line, milliseconds(time), player);
        }
    }
}

/// What the page needs of the log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub body: Body,
    /// The channel folder of the log in use, such as `LIVE`. `None` while there is none.
    pub channel: Option<String>,
    pub gear_lines: usize,
    pub injury_lines: usize,
}

#[derive(Default)]
struct Shared {
    player: String,
    /// The telemetry said that the player died or respawned.
    new_body: bool,
    status: Status,
}

/// Follows the newest `Game.log` of the game's folders in a thread of its own.
pub struct Follower {
    shared: Arc<Mutex<Shared>>,
}

/// How often to look for new lines, and for another channel's log.
const READ_EVERY: Duration = Duration::from_millis(500);
const LOOK_EVERY: Duration = Duration::from_secs(5);

impl Follower {
    pub fn start(game_folders: Vec<PathBuf>) -> Self {
        let shared = Arc::<Mutex<Shared>>::default();
        let weak = Arc::downgrade(&shared);
        // Without the thread there is no gear to show, and nothing else is wrong.
        let _ = std::thread::Builder::new()
            .name("game log".to_owned())
            .spawn(move || follow(&weak, &game_folders));
        Self { shared }
    }

    /// Takes the player's name, and a death or respawn, from the telemetry.
    pub fn hear(&self, frame: &TelemetryStreamResponse) {
        let name = frame.actor.as_ref().and_then(|a| a.state.as_ref());
        let mut shared = self.shared.lock().expect("no panic while held");
        if let Some(name) = name.map(|s| s.player_name.trim()).filter(|n| !n.is_empty())
            && shared.player != name
        {
            name.clone_into(&mut shared.player);
        }
        let reborn = |kind: i32| {
            matches!(
                GameEventType::try_from(kind),
                Ok(GameEventType::ActorDead | GameEventType::ActorRespawn)
            )
        };
        if frame
            .events
            .iter()
            .flat_map(|e| &e.events)
            .any(|e| reborn(e.r#type))
        {
            shared.new_body = true;
            shared.status.body.injuries.clear();
        }
    }

    pub fn status(&self) -> Status {
        self.shared.lock().expect("no panic while held").status.clone()
    }
}

/// Runs until the follower is dropped.
fn follow(shared: &Weak<Mutex<Shared>>, game_folders: &[PathBuf]) {
    let mut tail: Option<Tail> = None;
    // Looking for the game goes through every drive, so once is enough when it finds one.
    let mut channels = Vec::new();
    let mut looked: Option<Instant> = None;
    let mut player = String::new();
    while let Some(shared) = shared.upgrade() {
        let new_body = {
            let mut shared = shared.lock().expect("no panic while held");
            if shared.player != player {
                player.clone_from(&shared.player);
                tail = None;
                looked = None;
            }
            std::mem::take(&mut shared.new_body)
        };
        if !player.is_empty() {
            if looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
                looked = Some(Instant::now());
                if channels.is_empty() {
                    channels = profile::channels(game_folders);
                }
                let newest = profile::newest_log(&channels);
                if tail.as_ref().map(|t| &t.file) != newest.as_ref() {
                    tail = newest.map(Tail::new);
                }
            }
            let mut status = Status::default();
            if let Some(tail) = &mut tail {
                if new_body {
                    tail.body.injuries.clear();
                }
                // A log that can't be read now may be readable the next time.
                let _ = tail.read(&player);
                status = Status {
                    body: tail.body.clone(),
                    channel: tail
                        .file
                        .parent()
                        .and_then(Path::file_name)
                        .map(|n| n.to_string_lossy().into_owned()),
                    gear_lines: tail.gear_lines,
                    injury_lines: tail.injury_lines,
                };
            }
            shared.lock().expect("no panic while held").status = status;
        }
        drop(shared);
        std::thread::sleep(READ_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    // Invented lines, in the shapes that other tools' parsers document. No real log is in here.
    fn item(time: &str, who: &str, class: &str, id: u64, port: &str) -> String {
        format!(
            "<2026-12-26T{time}.000Z> [Notice] <AttachmentReceived> Player[{who}] \
             Attachment[{class}_{id}, {class}, {id}] Status[persistent] Port[{port}] Elapsed[1.0] \
             [Team_CoreGameplayFeatures][Inventory]\n"
        )
    }

    fn notice(time: &str, text: &str) -> String {
        format!(
            "<2026-12-26T{time}.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \
             \"{text}: \" [7] to queue. [Team_CoreGameplayFeatures][Missions][Comms]\n"
        )
    }

    fn injury(time: &str, what: &str, part: &str, tier: u8) -> String {
        notice(
            time,
            &format!("{what} Injury Detected - {part} - Tier {tier} Treatment Required "),
        )
    }

    const RIFLE: &str = "behr_rifle_ballistic_01";
    const PISTOL: &str = "klwe_pistol_energy_01";

    fn body(lines: &[String]) -> Body {
        let mut tail = Tail::new(PathBuf::new());
        let folder = tempfile::tempdir().expect("a folder");
        tail.file = folder.path().join("Game.log");
        fs::write(&tail.file, lines.concat()).expect("written");
        tail.read("Me").expect("readable");
        tail.body
    }

    fn shown(body: &Body) -> Vec<(&'static str, Option<String>, bool)> {
        body.cards()
            .into_iter()
            .map(|c| (c.label, c.item, c.in_hand))
            .collect()
    }

    #[test]
    fn an_item_shows_in_its_place_and_in_the_hand() {
        let stowed = [
            item("10:00:00", "Me", RIFLE, 1, "wep_stocked_2"),
            item("10:00:00", "Me", PISTOL, 2, "wep_sidearm"),
        ];
        let rifle = Some(items::name(RIFLE));
        let pistol = Some(items::name(PISTOL));
        let now = shown(&body(&stowed));
        assert_eq!(now[0], ("IN HAND", None, false));
        assert_eq!(now[1], ("PRIMARY", rifle.clone(), false));
        assert_eq!(now[3], ("SIDEARM", pistol.clone(), false));

        let mut lines = stowed.to_vec();
        lines.push(item("10:01:00", "Me", RIFLE, 1, "weapon_attach_hand_right"));
        let now = shown(&body(&lines));
        assert_eq!(now[0], ("IN HAND", rifle.clone(), true));
        assert_eq!(now[1], ("PRIMARY", rifle.clone(), true), "still its place");

        // Putting it back empties the hand.
        lines.push(item("10:02:00", "Me", RIFLE, 1, "wep_stocked_2"));
        let now = shown(&body(&lines));
        assert_eq!(now[0], ("IN HAND", None, false));
        assert_eq!(now[1], ("PRIMARY", rifle.clone(), false));
        lines.push(item("10:03:00", "Me", PISTOL, 2, "weapon_attach_hand_right"));
        assert_eq!(shown(&body(&lines))[0].1, pistol);
    }

    #[test]
    fn a_place_holds_the_last_item_put_there() {
        let now = shown(&body(&[
            item("10:00:00", "Me", RIFLE, 1, "wep_stocked_3"),
            item("10:01:00", "Me", RIFLE, 1, "weapon_attach_hand_right"),
            item("10:02:00", "Me", "gmni_smg_ballistic_01", 3, "wep_stocked_3"),
        ]));
        assert_eq!(now[0].1, Some(items::name(RIFLE)));
        assert_eq!(now[1].1, None);
        assert_eq!(
            now[2],
            ("SECONDARY", Some(items::name("gmni_smg_ballistic_01")), false)
        );
    }

    #[test]
    fn what_is_carried_like_a_box_does_not_stay_in_the_hand() {
        let now = shown(&body(&[item(
            "10:00:00",
            "Me",
            "carryable_1h_box",
            1,
            "weapon_attach_hand_right",
        )]));
        assert_eq!(now[0].1, None);
    }

    #[test]
    fn other_players_and_unconfirmed_items_are_passed_over() {
        let guess = item("10:00:00", "Me", RIFLE, 1, "wep_stocked_2").replace("persistent", "local");
        let now = body(&[
            item("10:00:00", "SomeoneElse", RIFLE, 1, "wep_stocked_2"),
            guess,
            "<2026-12-26T10:00:00.000Z> [Notice] <[ActorState] Dead> Actor 'SomeoneElse' [5]\n".to_owned(),
        ]);
        assert_eq!(now, Body::default());
    }

    #[test]
    fn injuries_come_from_the_notices_and_go_with_treatment() {
        let hurt = [
            injury("10:00:00", "Minor", "Left arm", 3),
            injury("10:00:05", "Severe", "Torso", 1),
            injury("10:00:09", "Moderate", "Left arm", 2),
        ];
        assert_eq!(
            body(&hurt).injuries(),
            [(Part::Torso, 1), (Part::LeftArm, 2)],
            "the last word on a part counts"
        );
        let with = |line: String| {
            let mut lines = hurt.to_vec();
            lines.push(line);
            body(&lines)
        };
        let surgery = "<2026-12-26T10:05:00.000Z> [Notice] <MED BED HEAL> Actor: Me Perform surgery event \
                       Success head: false torso: false leftArm: true rightArm: false\n";
        assert_eq!(with(surgery.to_owned()).injuries(), [(Part::Torso, 1)]);
        let others = surgery.replace("Actor: Me", "Actor: You");
        assert_eq!(with(others).injuries().len(), 2);
        let hint = notice("10:05:00", "Medical Bed: The bed has restored your health");
        assert!(with(hint).injuries().is_empty());
        let death = "<2026-12-26T10:05:00.000Z> [Notice] <[ActorState] Dead> Actor 'Me' [5] ejected\n";
        assert_eq!(with(death.to_owned()), Body::default());
        // Something a player or a mission wrote is no injury.
        assert_eq!(with(notice("10:06:00", "Injury Detected")).injuries().len(), 2);
    }

    #[test]
    fn a_new_body_keeps_only_what_is_listed_with_it() {
        let now = body(&[
            item("10:00:00", "Me", RIFLE, 1, "wep_stocked_2"),
            injury("10:01:00", "Minor", "Head", 3),
            item("10:09:58", "Me", PISTOL, 2, "wep_sidearm"),
            item("10:10:00", "Me", "body_01_noMagicPocket", 9, "Body_ItemPort"),
            item("10:10:01", "Me", "grin_multitool_01", 3, "utility_attach_1"),
        ]);
        assert!(now.injuries().is_empty());
        let now = shown(&now);
        assert_eq!(now[1].1, None, "left with the old body");
        assert_eq!(now[3].1, Some(items::name(PISTOL)));
        assert_eq!(now[4].1, Some(items::name("grin_multitool_01")));
    }

    #[test]
    fn a_log_is_followed_as_it_grows_and_when_the_game_starts_again() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("Game.log");
        let first = item("10:00:00", "Me", RIFLE, 1, "wep_stocked_2");
        let second = injury("10:00:01", "Minor", "Head", 3);
        let (half, rest) = second.split_at(40);
        fs::write(&file, format!("{first}{half}")).expect("written");
        let mut tail = Tail::new(file.clone());
        tail.read("Me").expect("readable");
        assert_eq!(tail.gear_lines, 1);
        assert!(tail.body.injuries().is_empty(), "half a line is no line");
        let mut open = fs::OpenOptions::new().append(true).open(&file).expect("open");
        open.write_all(rest.as_bytes()).expect("written");
        tail.read("Me").expect("readable");
        assert_eq!(tail.body.injuries(), [(Part::Head, 3)]);
        assert_eq!(tail.gear_lines, 1, "no line is read twice");

        // A new run of the game, with a log that is longer already.
        let again = item("12:00:00", "Me", PISTOL, 2, "wep_sidearm");
        fs::write(&file, again.repeat(9)).expect("written");
        tail.read("Me").expect("readable");
        assert!(tail.body.injuries().is_empty());
        assert_eq!(shown(&tail.body)[1].1, None);
        assert_eq!(shown(&tail.body)[3].1, Some(items::name(PISTOL)));
    }

    #[test]
    fn odd_lines_do_no_harm() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("Game.log");
        let mut text = b"\xff\xfe\x00<<<>\n<a> \n<a> [b\n<a> [b] <AttachmentReceived>\n".to_vec();
        text.extend(b"<a> [b] <AttachmentReceived> Player[Me] Attachment[x] Status[persistent] Port[]\n");
        text.extend(b"<a> [b] <MED BED HEAL> Perform surgery event Success\n");
        text.extend(injury("10:00:00", "Minor", "Tail", 3).bytes());
        text.extend(injury("10:00:00", "Minor", "Head", 9).bytes());
        text.extend(injury("10:00:00", "Minor", "Head", 2).bytes());
        fs::write(&file, text).expect("written");
        let mut tail = Tail::new(file);
        tail.read("Me").expect("readable");
        assert_eq!(tail.body.injuries(), [(Part::Head, 2)]);
    }

    #[test]
    fn the_follower_finds_the_newest_log_once_it_knows_the_player() {
        use sc_telemetry_proto::v1::{EventsFrame, GameEvent};
        let folder = tempfile::tempdir().expect("a folder");
        for (channel, id) in [("PTU", 1), ("LIVE", 2)] {
            let channel = folder.path().join(channel);
            fs::create_dir_all(channel.join("Bin64")).expect("made");
            let mut text = item("10:00:00", "DemoPilot", RIFLE, id, "wep_stocked_2");
            text += &injury("10:00:01", "Minor", "Head", 3);
            fs::write(channel.join("Game.log"), text).expect("written");
            std::thread::sleep(Duration::from_millis(20));
        }
        let follower = Follower::start(vec![folder.path().to_owned()]);
        assert_eq!(follower.status(), Status::default());
        let mut frame = crate::demo::frame_at(3.0, 1);
        let wait = |want: &dyn Fn(&Status) -> bool| {
            for _ in 0..100 {
                if want(&follower.status()) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            false
        };
        follower.hear(&frame);
        assert!(wait(&|s| s.injury_lines == 1), "{:?}", follower.status());
        let status = follower.status();
        assert_eq!(status.channel.as_deref(), Some("LIVE"));
        assert_eq!(status.gear_lines, 1);
        // The telemetry says it when the log doesn't.
        frame.events = Some(EventsFrame {
            events: vec![GameEvent {
                r#type: GameEventType::ActorRespawn as i32,
            }],
        });
        follower.hear(&frame);
        assert!(follower.status().body.injuries().is_empty());
        std::thread::sleep(READ_EVERY * 3);
        assert!(follower.status().body.injuries().is_empty(), "and it stays so");
    }
}

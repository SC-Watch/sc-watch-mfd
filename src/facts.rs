//! What is known of the game's rocks, mining lasers and blueprints. The telemetry says nothing of
//! them, so this comes from `game-data.json`, which `scripts/game-data.py` makes from the
//! community's data. The file lies next to the program: without it the MFD works, but the MINING
//! and BLUEPRINTS pages have little to say.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// What it takes to mine a rock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Ship,
    /// A ROC or an ATLS GEO.
    Vehicle,
    /// The multi-tool, on foot.
    Hand,
}

/// Something a rock is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub ore: String,
    /// How much of the rock it is, in per cent.
    pub share: (u32, u32),
    /// The quality it can have, up to 1000, if known.
    pub quality: Option<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub system: String,
    /// How many of the rocks there are of this kind, in per cent. 0 where nobody knows.
    pub share: f32,
}

impl Place {
    /// Its name, with the system for one that several have.
    pub fn title(&self) -> String {
        let name = self.name.to_uppercase();
        match self.name.as_str() {
            "Lagrange points" | "Caves" if !self.system.is_empty() => {
                format!("{} {name}", self.system.to_uppercase())
            }
            _ => name,
        }
    }
}

/// A kind of rock.
#[derive(Clone, Debug, PartialEq)]
pub struct Rock {
    pub name: String,
    /// The scan number of one such rock. Several together show the sum.
    pub signal: u32,
    pub by: By,
    pub tier: String,
    pub space: bool,
    pub ground: bool,
    /// How many of them the game puts together.
    pub group: (u32, u32),
    /// The laser power it takes for each kilogram.
    pub per_kg: f64,
    /// The same ore in the rocks of Nyx I, if there is any.
    pub nyx: Option<Kind>,
    pub parts: Vec<Part>,
    /// Where it is, the most likely place first.
    pub places: Vec<Place>,
}

impl Rock {
    /// The rock as it is on Nyx I, or anywhere else.
    pub fn kind(&self, on_nyx: bool) -> Kind {
        self.nyx.filter(|_| on_nyx).unwrap_or(Kind {
            signal: self.signal,
            per_kg: self.per_kg,
        })
    }
}

/// What sets the rocks of Nyx I apart from others with the same ore in them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    pub signal: u32,
    pub per_kg: f64,
}

/// What a laser, module or gadget changes, in per cent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effects {
    pub resistance: f64,
    pub instability: f64,
    /// The width of the green zone.
    pub zone: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Laser {
    pub name: String,
    pub size: u32,
    /// The only vehicle that can have it.
    pub only: Option<String>,
    pub least: f64,
    pub power: f64,
    pub slots: usize,
    pub effects: Effects,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub name: String,
    /// It works only for a while after its key is pressed.
    pub active: bool,
    /// What it makes of the laser's power.
    pub power: f64,
    pub effects: Effects,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gadget {
    pub name: String,
    pub effects: Effects,
}

/// A vehicle that mines.
#[derive(Clone, Debug, PartialEq)]
pub struct Miner {
    pub name: String,
    pub class: String,
    /// The size of its lasers.
    pub size: u32,
    pub seats: usize,
    /// It takes no other laser than its own.
    pub own: bool,
    /// The laser it comes with.
    pub stock: String,
    /// How much ore it holds, in SCU. 0 if not known.
    pub hold: f64,
}

/// What a material's quality does to the thing made of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    pub name: String,
    /// The values are a change in per cent. Otherwise they are added.
    pub percent: bool,
    /// Straight lines between qualities.
    pub points: Vec<(f64, f64)>,
}

impl Effect {
    pub fn at(&self, quality: f64) -> f64 {
        let mut last = None;
        for &(q, value) in &self.points {
            if quality <= q {
                return match last {
                    Some((from, was)) if q > from => was + (value - was) * (quality - from) / (q - from),
                    _ => value,
                };
            }
            last = Some((q, value));
        }
        last.map_or(0.0, |l| l.1)
    }
}

/// An amount of a material: SCU, or pieces of what is picked up one by one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Scu(f64),
    Pieces(f64),
}

impl Amount {
    pub fn number(self) -> f64 {
        match self {
            Amount::Scu(n) | Amount::Pieces(n) => n,
        }
    }

    /// `number` in the same unit.
    pub fn with(self, number: f64) -> Self {
        match self {
            Amount::Scu(_) => Amount::Scu(number),
            Amount::Pieces(_) => Amount::Pieces(number),
        }
    }

    /// `0.36` or `7`.
    pub fn text(self) -> String {
        match self {
            Amount::Scu(n) => scu(n),
            Amount::Pieces(n) => format!("{n:.0}"),
        }
    }
}

/// An amount in SCU, no longer than it has to be.
pub fn scu(n: f64) -> String {
    let text = format!("{n:.2}");
    let short = text.trim_end_matches('0').trim_end_matches('.');
    if short.is_empty() || short == "-0" {
        "0".to_owned()
    } else {
        short.to_owned()
    }
}

/// A material of a blueprint.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    /// The part of the thing it is for.
    pub part: String,
    pub material: String,
    pub amount: Amount,
    /// The least quality it takes. 0 if any will do.
    pub quality: u32,
    pub effects: Vec<usize>,
}

/// A mission that gives a blueprint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    pub mission: usize,
    /// It gives one of this many.
    pub of: u32,
    /// How likely it gives one at all, from 0 to 1.
    pub chance: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub title: String,
    pub giver: String,
    /// The least standing with the giver.
    pub rank: String,
    pub systems: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Blueprint {
    pub name: String,
    /// The game's own id of the thing it makes.
    pub id: String,
    pub kind: String,
    pub size: Option<u32>,
    /// For a part of a ship: `A` to `D`, or `BESPOKE`.
    pub grade: Option<String>,
    /// For a part of a ship: `MILITARY`, `STEALTH` and so on.
    pub class: Option<String>,
    pub seconds: u32,
    pub needs: Vec<Need>,
    /// Everyone has it from the start.
    pub start: bool,
    /// An event gives it, not a mission.
    pub event: bool,
    pub from: Vec<Source>,
}

impl Blueprint {
    /// `MINING LASER · S1`, `SHIELD · S1 · STEALTH`.
    pub fn what(&self) -> String {
        match self.build() {
            build if build.is_empty() => self.kind.clone(),
            build => format!("{} · {build}", self.kind),
        }
    }

    /// `A` to `D`, for a part of a ship that has one of them.
    pub fn grade(&self) -> Option<char> {
        let mut letters = self.grade.as_deref()?.chars();
        letters.next().filter(|_| letters.next().is_none())
    }

    /// What there is to tell those of its kind apart: `S1 · STEALTH`.
    pub fn build(&self) -> String {
        let size = self.size.map(|s| format!("S{s}"));
        let bespoke = self.grade.clone().filter(|_| self.grade().is_none());
        let words: Vec<_> = [size, bespoke, self.class.clone()]
            .into_iter()
            .flatten()
            .collect();
        words.join(" · ")
    }

    /// Its name without what its kind already says.
    pub fn short(&self) -> &str {
        let mut name = self.name.as_str();
        for end in [" Mining Laser", " Module", " Repeater", " Cannon"] {
            name = name.strip_suffix(end).unwrap_or(name);
        }
        name
    }
}

/// How long something takes: `28 MIN`, `1 MIN 35 S`.
pub fn duration(seconds: u32) -> String {
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let mut parts = Vec::new();
    for (n, unit) in [(hours, "H"), (minutes, "MIN"), (rest, "S")] {
        if n > 0 {
            parts.push(format!("{n} {unit}"));
        }
    }
    parts.truncate(2);
    if parts.is_empty() {
        "0 S".to_owned()
    } else {
        parts.join(" ")
    }
}

/// What a scan number can be: a kind of rock, and how many of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub rock: usize,
    pub count: u32,
    /// They are the rocks of Nyx I.
    pub nyx: bool,
}

/// The most deposits together that a number is looked up for, of those mined on foot or by ROC.
const MOST_DEPOSITS: u32 = 25;

/// The laser power a kilogram of any rock takes that isn't one of Nyx I's.
pub const PER_KG: f64 = 0.2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The game's version these are of.
    pub version: String,
    pub rocks: Vec<Rock>,
    pub lasers: Vec<Laser>,
    pub modules: Vec<Module>,
    pub gadgets: Vec<Gadget>,
    pub miners: Vec<Miner>,
    pub effects: Vec<Effect>,
    pub missions: Vec<Mission>,
    pub blueprints: Vec<Blueprint>,
}

const FILE: &str = "game-data.json";

/// The places the file can be: next to the program, or in the project when run from there.
fn files() -> Vec<PathBuf> {
    let program = std::env::current_exe().ok();
    let beside = program.as_deref().and_then(Path::parent).map(|f| f.join(FILE));
    let project =
        cfg!(debug_assertions).then(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join(FILE));
    beside.into_iter().chain(project).collect()
}

impl Facts {
    /// Reads the file, or says why not.
    pub fn load() -> Result<Self, String> {
        let files = files();
        let Some(file) = files.iter().find(|f| f.is_file()) else {
            return Err(format!("{FILE} is missing. It belongs next to the program."));
        };
        let text = std::fs::read_to_string(file).map_err(|e| format!("{FILE} can't be read: {e}"))?;
        Self::parse(&text).ok_or_else(|| format!("{FILE} is damaged, or for another version of the MFD."))
    }

    fn parse(text: &str) -> Option<Self> {
        let whole: Value = serde_json::from_str(text).ok()?;
        if whole.get("format")?.as_u64()? != 1 {
            return None;
        }
        let facts = Self {
            version: string(whole.get("version")?)?,
            rocks: list(&whole, "rocks", rock)?,
            lasers: list(&whole, "lasers", laser)?,
            modules: list(&whole, "modules", module)?,
            gadgets: list(&whole, "gadgets", |v| {
                Some(Gadget {
                    name: text_of(v, "name")?,
                    effects: effects(v)?,
                })
            })?,
            miners: list(&whole, "miners", miner)?,
            effects: list(&whole, "effects", effect)?,
            missions: list(&whole, "missions", mission)?,
            blueprints: list(&whole, "blueprints", blueprint)?,
        };
        // Everything points to something that is there.
        let whole = facts.blueprints.iter().all(|b| {
            b.from.iter().all(|s| s.mission < facts.missions.len())
                && b.needs
                    .iter()
                    .all(|n| n.effects.iter().all(|e| *e < facts.effects.len()))
        });
        whole.then_some(facts)
    }

    /// Every number a rock's scan can begin with: its own, and that of the same ore on Nyx I.
    fn signals(&self) -> impl Iterator<Item = (Match, u32)> {
        self.rocks.iter().enumerate().flat_map(|(rock, r)| {
            let one = move |nyx| Match { rock, count: 1, nyx };
            let there = r.nyx.map(|k| (one(true), k.signal));
            [Some((one(false), r.signal)), there].into_iter().flatten()
        })
    }

    /// The number `count` of them show together.
    pub fn number(&self, of: Match) -> u32 {
        self.rocks[of.rock].kind(of.nyx).signal * of.count
    }

    /// What a scan number can be, the likeliest first. Empty if no rock has it. Two rocks of Nyx I
    /// can show what one shows elsewhere: `on_nyx` says where the player is.
    pub fn identify(&self, number: u32, on_nyx: bool) -> Vec<Match> {
        let mut found: Vec<Match> = self
            .signals()
            .filter_map(|(of, signal)| {
                let r = &self.rocks[of.rock];
                let count = number / signal.max(1);
                let most = if r.by == By::Ship {
                    r.group.1
                } else {
                    MOST_DEPOSITS
                };
                (number > 0 && number.is_multiple_of(signal.max(1)) && count <= most)
                    .then_some(Match { count, ..of })
            })
            .collect();
        let here = |m: &Match| m.nyx == on_nyx;
        if found.iter().any(here) {
            found.retain(here);
        }
        found.sort_by_key(|m| m.count);
        found
    }

    /// What the number may become once it is all typed: rocks whose number begins like this, those
    /// of where the player is first.
    pub fn beginning(&self, typed: &str, on_nyx: bool) -> Vec<Match> {
        let mut found = Vec::new();
        for count in 1..=6 {
            let of = self.signals().map(|(of, _)| Match { count, ..of });
            found.extend(
                of.filter(|m| count <= self.rocks[m.rock].group.1)
                    .filter(|m| self.number(*m).to_string().starts_with(typed)),
            );
        }
        found.sort_by_key(|m| m.nyx != on_nyx);
        found
    }

    /// The rock number nearest to one that no rock has, as after a wrong reading.
    pub fn nearest(&self, number: u32) -> Option<Match> {
        let all = self.signals().flat_map(|(of, _)| {
            let r = &self.rocks[of.rock];
            let most = if r.by == By::Ship { r.group.1 } else { 1 };
            (1..=most).map(move |count| Match { count, ..of })
        });
        all.min_by_key(|m| self.number(*m).abs_diff(number))
    }

    /// The rock to look for to get an ore.
    pub fn rock_of(&self, ore: &str) -> Option<usize> {
        self.rocks.iter().position(|r| r.name == ore)
    }

    /// The rock that the game's mining HUD calls this: `GOLD (ORE)`, `RAW SILICON`.
    pub fn rock_called(&self, name: &str) -> Option<usize> {
        let name = name.to_uppercase();
        let name = name.split('(').next().unwrap_or_default().trim();
        let name = match name.strip_prefix("RAW ").unwrap_or(name) {
            "ICE" => "PRESSURIZED ICE",
            name => name,
        };
        self.rocks.iter().position(|r| r.name.eq_ignore_ascii_case(name))
    }

    /// What the rocks of Nyx I take for each kilogram, whatever is in them.
    pub fn nyx_per_kg(&self) -> f64 {
        let kinds = self.rocks.iter().filter_map(|r| r.nyx);
        kinds.map(|k| k.per_kg).fold(PER_KG, f64::max)
    }

    pub fn blueprint(&self, name: &str) -> Option<&Blueprint> {
        self.blueprints.iter().find(|b| b.name.eq_ignore_ascii_case(name))
    }

    pub fn laser(&self, name: &str) -> Option<&Laser> {
        self.lasers.iter().find(|l| l.name == name)
    }

    pub fn module(&self, name: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.name == name)
    }

    pub fn miner(&self, name: &str) -> Option<&Miner> {
        self.miners.iter().find(|m| m.name == name)
    }

    /// The lasers a vehicle can have.
    pub fn lasers_for<'a>(&'a self, miner: &'a Miner) -> impl Iterator<Item = &'a Laser> {
        self.lasers.iter().filter(move |l| match &l.only {
            Some(only) => *only == miner.name,
            None => l.size == miner.size && !miner.own,
        })
    }
}

fn string(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    string(value.get(key)?)
}

fn number(value: &Value, key: &str) -> Option<f64> {
    value.get(key)?.as_f64()
}

fn whole(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok()
}

/// `value[key]` as a list, or nothing if one entry isn't as expected.
fn list<T>(value: &Value, key: &str, each: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    value.get(key)?.as_array()?.iter().map(each).collect()
}

fn effects(value: &Value) -> Option<Effects> {
    let numbers = list(value, "effects", Value::as_f64)?;
    let [resistance, instability, zone] = numbers[..] else {
        return None;
    };
    Some(Effects {
        resistance,
        instability,
        zone,
    })
}

fn rock(value: &Value) -> Option<Rock> {
    let group = list(value, "group", whole)?;
    let flag = |key| value.get(key).and_then(Value::as_bool);
    Some(Rock {
        name: text_of(value, "name")?,
        signal: whole(value.get("signal")?).filter(|s| *s > 0)?,
        by: match value.get("by")?.as_str()? {
            "ship" => By::Ship,
            "vehicle" => By::Vehicle,
            "hand" => By::Hand,
            _ => return None,
        },
        tier: text_of(value, "tier")?,
        space: flag("space")?,
        ground: flag("ground")?,
        group: (*group.first()?, *group.get(1)?),
        per_kg: number(value, "per_kg")?,
        nyx: match value.get("nyx") {
            Some(kind) => Some(Kind {
                signal: whole(kind.get("signal")?).filter(|s| *s > 0)?,
                per_kg: number(kind, "per_kg")?,
            }),
            None => None,
        },
        parts: list(value, "parts", |p| {
            let quality = (whole(p.get(3)?)?, whole(p.get(4)?)?);
            Some(Part {
                ore: string(p.get(0)?)?,
                share: (whole(p.get(1)?)?, whole(p.get(2)?)?),
                quality: (quality.1 > 0).then_some(quality),
            })
        })?,
        places: list(value, "places", |p| {
            #[allow(clippy::cast_possible_truncation)]
            let share = p.get(2)?.as_f64()? as f32;
            Some(Place {
                name: string(p.get(0)?)?,
                system: string(p.get(1)?)?,
                share,
            })
        })?,
    })
}

fn laser(value: &Value) -> Option<Laser> {
    Some(Laser {
        name: text_of(value, "name")?,
        size: whole(value.get("size")?)?,
        only: value.get("only").and_then(string),
        least: number(value, "least")?,
        power: number(value, "power").filter(|p| *p > 0.0)?,
        slots: whole(value.get("slots")?)? as usize,
        effects: effects(value)?,
    })
}

fn module(value: &Value) -> Option<Module> {
    Some(Module {
        name: text_of(value, "name")?,
        active: value.get("active")?.as_bool()?,
        power: number(value, "power")?,
        effects: effects(value)?,
    })
}

fn miner(value: &Value) -> Option<Miner> {
    Some(Miner {
        name: text_of(value, "name")?,
        class: text_of(value, "class")?,
        size: whole(value.get("size")?)?,
        seats: whole(value.get("seats")?).filter(|s| *s > 0)? as usize,
        own: value.get("own")?.as_bool()?,
        stock: text_of(value, "stock")?,
        hold: number(value, "hold")?,
    })
}

fn effect(value: &Value) -> Option<Effect> {
    let points = value.get(2)?.as_array()?;
    Some(Effect {
        name: string(value.get(0)?)?,
        percent: value.get(1)?.as_str()? == "%",
        points: points
            .iter()
            .map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?)))
            .collect::<Option<_>>()?,
    })
}

fn mission(value: &Value) -> Option<Mission> {
    Some(Mission {
        title: string(value.get(0)?)?,
        giver: string(value.get(1)?)?,
        rank: string(value.get(2)?)?,
        systems: value.get(3)?.as_array()?.iter().filter_map(string).collect(),
    })
}

fn blueprint(value: &Value) -> Option<Blueprint> {
    let flag = |key| value.get(key).and_then(Value::as_bool);
    let index = |v: &Value| whole(v).map(|n| n as usize);
    Some(Blueprint {
        name: text_of(value, "name")?,
        id: text_of(value, "id")?,
        kind: text_of(value, "kind")?,
        size: value.get("size").and_then(whole),
        grade: text_of(value, "grade").map(|g| g.to_uppercase()),
        class: text_of(value, "class").map(|c| c.to_uppercase()),
        seconds: whole(value.get("seconds")?)?,
        needs: list(value, "needs", |n| {
            let amount = match (n.get(2)?.as_f64(), n.get(3)?.as_f64()) {
                (Some(scu), _) => Amount::Scu(scu),
                (None, Some(pieces)) => Amount::Pieces(pieces),
                (None, None) => return None,
            };
            Some(Need {
                part: string(n.get(0)?)?,
                material: string(n.get(1)?)?,
                amount,
                quality: whole(n.get(4)?)?,
                effects: n.get(5)?.as_array()?.iter().map(index).collect::<Option<_>>()?,
            })
        })?,
        start: flag("start")?,
        event: flag("event")?,
        from: list(value, "from", |f| {
            Some(Source {
                mission: index(f.get(0)?)?,
                of: whole(f.get(1)?)?,
                chance: f.get(2)?.as_f64()?,
            })
        })?,
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn facts() -> Facts {
        Facts::load().expect("the project's own data file")
    }

    #[test]
    fn the_file_holds_what_the_pages_need() {
        let facts = facts();
        assert!(facts.version.starts_with("5."), "{}", facts.version);
        assert!(facts.rocks.len() > 30, "{} rocks", facts.rocks.len());
        assert!(facts.blueprints.len() > 1500);
        assert_eq!(facts.gadgets.len(), 6);
        // Every vehicle that mines has a laser it comes with, among those that fit it.
        let names: Vec<_> = facts.miners.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(
            names,
            ["PROSPECTOR", "MOLE", "GOLEM", "HYUN", "ROC", "ROC-DS", "ATLS GEO"]
        );
        for miner in &facts.miners {
            assert!(
                facts.lasers_for(miner).any(|l| l.name == miner.stock),
                "{} comes with {}",
                miner.name,
                miner.stock
            );
            assert!(miner.seats <= 3 && !miner.class.is_empty());
        }
        assert!(facts.lasers.iter().all(|l| l.slots <= 3));
        assert!(facts.blueprints.iter().all(|b| b.needs.len() <= 6));
    }

    #[test]
    fn a_scan_number_says_what_the_rock_is() {
        let facts = facts();
        let is = |number| {
            let found = facts.identify(number, false);
            let names: Vec<_> = found
                .iter()
                .map(|m| (facts.rocks[m.rock].name.as_str(), m.count))
                .collect();
            names.iter().map(|(n, c)| format!("{n} {c}")).collect::<Vec<_>>()
        };
        assert_eq!(is(3170), ["Quantainium 1"]);
        assert_eq!(is(6340), ["Quantainium 2"]);
        assert_eq!(is(25_620), ["Iron 6"]);
        assert!(is(9510).is_empty(), "there are never three");
        assert!(is(0).is_empty());
        assert!(is(3171).is_empty());
        assert!(is(3000).contains(&"Hadanite 1".to_owned()));
        assert!(is(8000).contains(&"Beradom 2".to_owned()));
        let near = facts.nearest(3171).expect("some rock");
        assert_eq!(facts.rocks[near.rock].name, "Quantainium");
        let next = facts.beginning("317", false);
        assert_eq!(facts.rocks[next[0].rock].name, "Quantainium");
        let gold = facts.beginning("178", true)[0];
        assert_eq!((facts.rocks[gold.rock].name.as_str(), gold.nyx), ("Gold", true));
        assert_eq!(facts.number(facts.nearest(1783).expect("some rock")), 1782);
    }

    /// Two kinds of rock for ships never share a number in one place, however many lie together.
    #[test]
    fn no_two_ship_rocks_are_mistaken_for_each_other() {
        let facts = facts();
        let ships = || (0..facts.rocks.len()).filter(|r| facts.rocks[*r].by == By::Ship);
        for (rock, nyx) in ships().flat_map(|r| [(r, false), (r, true)]) {
            let r = &facts.rocks[rock];
            for count in 1..=r.group.1 {
                if nyx && r.nyx.is_none() {
                    continue;
                }
                let of = Match { rock, count, nyx };
                assert_eq!(facts.identify(facts.number(of), nyx), [of], "{} {count}", r.name);
            }
        }
    }

    #[test]
    fn nyx_has_heavier_rocks_of_the_same_ores() {
        let facts = facts();
        let there: Vec<_> = facts.rocks.iter().filter_map(|r| Some((r, r.nyx?))).collect();
        assert_eq!(there.len(), 14);
        for (rock, kind) in there {
            assert!((kind.per_kg - 1.45).abs() < 1e-9 && (rock.per_kg - PER_KG).abs() < 1e-9);
            assert!(rock.places.iter().any(|p| p.name == "Nyx I"), "{}", rock.name);
        }
        assert!(facts.rocks.iter().all(|r| (r.per_kg - PER_KG).abs() < 1e-9));
        assert!((facts.nyx_per_kg() - 1.45).abs() < 1e-9);
        let called = |name| facts.rock_called(name).map(|r| facts.rocks[r].name.as_str());
        assert_eq!(called("GOLD (ORE)"), Some("Gold"));
        assert_eq!(called("HEPHAESTANITE (R)"), Some("Hephaestanite"));
        assert_eq!(called("RAW SILICON"), Some("Silicon"));
        assert_eq!(called("ICE"), Some("Pressurized Ice"));
        assert_eq!(called("FEYNMALINE"), Some("Feynmaline"));
        assert_eq!(called("SOMETHING"), None);
    }

    #[test]
    fn blueprints_are_as_the_game_shows_them() {
        let facts = facts();
        let helix = facts.blueprint("helix i mining laser").expect("in the file");
        assert_eq!(helix.what(), "MINING LASER · S1");
        assert_eq!(helix.short(), "Helix I");
        assert_eq!(duration(helix.seconds), "5 MIN");
        let needs: Vec<_> = helix
            .needs
            .iter()
            .map(|n| (n.material.as_str(), n.amount.text()))
            .collect();
        let expected = [("Iron", "0.36"), ("Sadaryx", "7"), ("Copper", "0.11")];
        assert_eq!(needs, expected.map(|(n, a)| (n, a.to_owned())));
        assert!(!helix.from.is_empty());
        // The ore of a recipe goes by the name of its rock.
        for ore in [
            "Iron",
            "Silicon",
            "Ouratite",
            "Hephaestanite",
            "Pressurized Ice",
            "Sadaryx",
        ] {
            assert!(facts.rock_of(ore).is_some(), "{ore}");
        }
        assert_eq!(facts.blueprints.iter().filter(|b| b.start).count(), 8);
    }

    #[test]
    fn parts_of_a_ship_have_a_grade_and_a_class() {
        let facts = facts();
        let parts = ["POWER PLANT", "COOLER", "SHIELD", "RADAR", "QUANTUM DRIVE"];
        let is_part = |b: &&Blueprint| parts.contains(&b.kind.as_str());
        let (graded, others): (Vec<_>, Vec<_>) = facts.blueprints.iter().partition(is_part);
        assert!(others.iter().all(|b| b.grade.is_none() && b.class.is_none()));
        for blueprint in &graded {
            assert!(blueprint.size.is_some(), "{}", blueprint.name);
            match blueprint.grade() {
                Some(grade) => assert!(('A'..='D').contains(&grade) && blueprint.class.is_some()),
                // The parts of the largest ships.
                None => assert_eq!(blueprint.size, Some(4), "{}", blueprint.name),
            }
        }
        let built = |name| facts.blueprint(name).expect("known").build();
        assert_eq!(built("Mirage"), "S1 · STEALTH");
        assert_eq!(built("Algid"), "S4 · BESPOKE · INDUSTRIAL");
        assert_eq!(built("Deterrent"), "S4");
        // Each makes a thing of its own.
        let mut ids: Vec<_> = facts.blueprints.iter().map(|b| b.id.as_str()).collect();
        assert!(ids.iter().all(|id| id.len() == 36));
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), facts.blueprints.len());
    }

    #[test]
    fn quality_changes_things_in_straight_lines() {
        let effect = Effect {
            name: "Laser Power".to_owned(),
            percent: true,
            points: vec![(0.0, -20.0), (500.0, 0.0), (501.0, 0.0), (1000.0, 20.0)],
        };
        assert!((effect.at(0.0) + 20.0).abs() < 1e-9);
        assert!((effect.at(250.0) + 10.0).abs() < 1e-9);
        assert!((effect.at(1000.0) - 20.0).abs() < 1e-9);
        assert!((effect.at(2000.0) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn amounts_and_times_are_short() {
        assert_eq!(scu(0.36), "0.36");
        assert_eq!(scu(2.0), "2");
        assert_eq!(scu(20.0), "20");
        assert_eq!(scu(0.0), "0");
        assert_eq!(scu(9.6), "9.6");
        assert_eq!(duration(95), "1 MIN 35 S");
        assert_eq!(duration(3900), "1 H 5 MIN");
        assert_eq!(duration(0), "0 S");
    }

    #[test]
    fn a_damaged_file_is_refused() {
        assert_eq!(Facts::parse(""), None);
        assert_eq!(Facts::parse("{}"), None);
        assert_eq!(Facts::parse("{\"format\":2}"), None);
    }
}

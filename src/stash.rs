//! What the MFD keeps for the player: the blueprints they hunt and have, the ores they are after,
//! their mining lasers, what is in the hold and at the refinery. The game tells none of it but the
//! blueprints, so the player touches it in.
//!
//! It is kept in one file in the player's own folder, not the program's: updates leave it alone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::facts::{Amount, Blueprint, Facts, Miner};

/// What is fitted at one seat of a mining vehicle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub laser: String,
    /// One for each slot. An empty name is an empty slot.
    pub modules: Vec<String>,
    /// Nobody fires it.
    pub out: bool,
}

/// Ore being refined.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub ores: Vec<(String, f64)>,
    /// When it was put in, and when it is done, in Unix milliseconds.
    pub from: i64,
    pub until: i64,
}

impl Job {
    /// The time left in milliseconds. 0 when it is done.
    pub fn left(&self, now: i64) -> i64 {
        (self.until - now).max(0)
    }

    pub fn done(&self, now: i64) -> f64 {
        let whole = (self.until - self.from).max(1);
        #[allow(clippy::cast_precision_loss)]
        let done = (now - self.from) as f64 / whole as f64;
        done.clamp(0.0, 1.0)
    }

    /// `Stileron 11 · Gold 3.4`.
    pub fn text(&self) -> String {
        let ores = self
            .ores
            .iter()
            .map(|(n, a)| format!("{n} {}", crate::facts::scu(*a)));
        ores.collect::<Vec<_>>().join(" · ")
    }
}

/// How the MFD knows that the player has a blueprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    /// The player said so.
    Told,
    /// The game's log said that they received it.
    Log,
    /// Everyone has it.
    Start,
}

/// A material that the hunted blueprints take, all together.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub material: String,
    pub amount: Amount,
    pub have: f64,
    /// The short names of the blueprints it is for.
    pub of: Vec<String>,
}

impl Wanted {
    pub fn enough(&self) -> bool {
        self.have + 1e-6 >= self.amount.number()
    }
}

/// What the logs of one of the game's channels said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Received {
    pub names: BTreeSet<String>,
    /// The old logs that were read, each with its length.
    pub files: BTreeMap<String, u64>,
}

#[derive(Debug, Default)]
pub struct Stash {
    /// Where it is kept. `None` in the demo, and if there is no such place.
    file: Option<PathBuf>,
    /// Something changed since it was last saved.
    changed: bool,
    /// Why it can't be read or saved.
    pub problem: Option<String>,

    targets: Vec<String>,
    hunts: Vec<String>,
    /// What the player said of a blueprint, over what the log says.
    told: BTreeMap<String, bool>,
    /// By the channel's folder, such as `LIVE`.
    received: BTreeMap<String, Received>,
    /// The channel in use.
    channel: String,
    /// Materials for crafting that the player has put away.
    store: BTreeMap<String, f64>,
    hold: Vec<(String, f64)>,
    jobs: Vec<Job>,
    miner: String,
    /// What the player set, by the vehicle.
    heads: BTreeMap<String, Vec<Head>>,
    /// What the mining HUD named last at each seat, by the vehicle.
    seen: BTreeMap<String, Vec<Option<Head>>>,
    /// The vehicles where only what the player set counts, whatever the HUD names.
    by_hand: BTreeSet<String>,
    /// Read the scan number by itself.
    auto_off: bool,
    /// The player's rank with those who give missions, as they set it.
    ranks: BTreeMap<String, String>,
    /// List the missions that give no blueprint too.
    other_missions: bool,
}

const FORMAT: u64 = 1;

/// The folder for what the MFD keeps of the player's own.
pub fn folder() -> Option<PathBuf> {
    let set = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let data = if cfg!(windows) {
        set("APPDATA")
    } else {
        set("XDG_DATA_HOME").or_else(|| Some(set("HOME")?.join(".local/share")))
    };
    Some(data?.join("sc-watch-mfd"))
}

impl Stash {
    /// Reads the player's file, if there is one.
    pub fn load(file: Option<PathBuf>) -> Self {
        let mut stash = Self::default();
        if let Some(path) = &file {
            match std::fs::read_to_string(path) {
                Ok(text) => match serde_json::from_str(&text).ok().and_then(|v| Self::parse(&v)) {
                    Some(read) => stash = read,
                    None => stash.set_aside(path),
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    stash.problem = Some(format!("{} can't be read: {e}", path.display()));
                    // Saving would write over what is there.
                    return stash;
                }
            }
        }
        stash.file = file;
        stash
    }

    /// Keeps a file that this can't make sense of, rather than writing over it.
    fn set_aside(&mut self, path: &Path) {
        let aside = path.with_extension("old.json");
        self.problem = Some(match std::fs::rename(path, &aside) {
            Ok(()) => format!("Your list was damaged. It is now {}.", aside.display()),
            Err(e) => format!("{} is damaged, and can't be moved: {e}", path.display()),
        });
    }

    /// Saves it if something changed. Call it once a frame.
    pub fn save(&mut self) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        let Some(path) = &self.file else {
            return;
        };
        // Written next to the old one first, so that a crash can't leave half a file.
        let fresh = path.with_extension("new.json");
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&fresh, format!("{:#}\n", self.to_json())))
            .and_then(|()| std::fs::rename(&fresh, path));
        self.problem = written.err().map(|e| format!("Your list can't be saved: {e}"));
    }

    fn to_json(&self) -> Value {
        let ores = |list: &[(String, f64)]| json!(list);
        let head = |h: &Head| json!({"laser": h.laser, "modules": h.modules, "out": h.out});
        let heads: Map<String, Value> = self
            .heads
            .iter()
            .map(|(miner, heads)| (miner.clone(), heads.iter().map(head).collect()))
            .collect();
        let seen: Map<String, Value> = self
            .seen
            .iter()
            .map(|(miner, heads)| {
                let heads = heads.iter().map(|h| h.as_ref().map_or(Value::Null, head));
                (miner.clone(), heads.collect())
            })
            .collect();
        let jobs: Vec<Value> = self
            .jobs
            .iter()
            .map(|j| json!({"ores": ores(&j.ores), "from": j.from, "until": j.until}))
            .collect();
        let received: Map<String, Value> = self
            .received
            .iter()
            .map(|(channel, r)| (channel.clone(), json!({"names": r.names, "files": r.files})))
            .collect();
        json!({
            "format": FORMAT,
            "targets": self.targets,
            "hunts": self.hunts,
            "told": self.told,
            "received": received,
            "store": self.store,
            "hold": ores(&self.hold),
            "refinery": jobs,
            "miner": self.miner,
            "lasers": heads,
            "lasers_seen": seen,
            "lasers_by_hand": self.by_hand,
            "auto_read": !self.auto_off,
            "ranks": self.ranks,
            "other_missions": self.other_missions,
        })
    }

    /// `None` for a file that isn't one of these. A part that is missing or odd is left out.
    fn parse(value: &Value) -> Option<Self> {
        if value.get("format")?.as_u64()? != FORMAT {
            return None;
        }
        let texts = |v: Option<&Value>| -> Vec<String> {
            let list = v.and_then(Value::as_array).into_iter().flatten();
            list.filter_map(Value::as_str).map(str::to_owned).collect()
        };
        let amount = |v: &Value| v.as_f64().filter(|n| n.is_finite() && *n >= 0.0);
        let ores = |v: Option<&Value>| -> Vec<(String, f64)> {
            let list = v.and_then(Value::as_array).into_iter().flatten();
            list.filter_map(|o| Some((o.get(0)?.as_str()?.to_owned(), amount(o.get(1)?)?)))
                .collect()
        };
        let each = |key: &str| value.get(key).and_then(Value::as_object).into_iter().flatten();
        let head = |v: &Value| {
            Some(Head {
                laser: v.get("laser")?.as_str()?.to_owned(),
                modules: texts(v.get("modules")),
                out: v.get("out").and_then(Value::as_bool).unwrap_or_default(),
            })
        };
        let jobs = value
            .get("refinery")
            .and_then(Value::as_array)
            .into_iter()
            .flatten();
        Some(Self {
            targets: texts(value.get("targets")),
            hunts: texts(value.get("hunts")),
            told: each("told")
                .filter_map(|(k, v)| Some((k.clone(), v.as_bool()?)))
                .collect(),
            received: each("received")
                .map(|(channel, v)| {
                    let files = v.get("files").and_then(Value::as_object).into_iter().flatten();
                    let received = Received {
                        names: texts(v.get("names")).iter().map(|n| same(n)).collect(),
                        files: files
                            .filter_map(|(k, v)| Some((k.clone(), v.as_u64()?)))
                            .collect(),
                    };
                    (channel.clone(), received)
                })
                .collect(),
            store: each("store")
                .filter_map(|(k, v)| Some((k.clone(), amount(v)?)))
                .collect(),
            hold: ores(value.get("hold")),
            jobs: jobs
                .filter_map(|j| {
                    Some(Job {
                        ores: ores(j.get("ores")),
                        from: j.get("from")?.as_i64()?,
                        until: j.get("until")?.as_i64()?,
                    })
                })
                .collect(),
            miner: value
                .get("miner")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            heads: each("lasers")
                .map(|(miner, v)| {
                    let heads = v.as_array().into_iter().flatten().filter_map(head);
                    (miner.clone(), heads.collect())
                })
                .collect(),
            seen: each("lasers_seen")
                .map(|(miner, v)| {
                    let heads = v.as_array().into_iter().flatten().map(head);
                    (miner.clone(), heads.collect())
                })
                .collect(),
            by_hand: texts(value.get("lasers_by_hand")).into_iter().collect(),
            auto_off: value.get("auto_read").and_then(Value::as_bool) == Some(false),
            ranks: each("ranks")
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect(),
            other_missions: value.get("other_missions").and_then(Value::as_bool) == Some(true),
            ..Self::default()
        })
    }

    // The ores the player is after.

    pub fn is_target(&self, ore: &str) -> bool {
        self.targets.iter().any(|t| t == ore)
    }

    pub fn toggle_target(&mut self, ore: &str) {
        toggle(&mut self.targets, ore);
        self.changed = true;
    }

    // Missions.

    /// The rank that the player says they have with a giver.
    pub fn rank(&self, giver: &str) -> Option<&str> {
        self.ranks.get(giver).map(String::as_str)
    }

    pub fn set_rank(&mut self, giver: &str, rank: Option<&str>) {
        match rank {
            Some(rank) => self.ranks.insert(giver.to_owned(), rank.to_owned()),
            None => self.ranks.remove(giver),
        };
        self.changed = true;
    }

    pub fn other_missions(&self) -> bool {
        self.other_missions
    }

    pub fn set_other_missions(&mut self, on: bool) {
        self.other_missions = on;
        self.changed = true;
    }

    // Blueprints.

    pub fn hunts(&self) -> &[String] {
        &self.hunts
    }

    pub fn is_hunted(&self, blueprint: &str) -> bool {
        self.hunts.iter().any(|h| h == blueprint)
    }

    pub fn toggle_hunt(&mut self, blueprint: &str) {
        toggle(&mut self.hunts, blueprint);
        self.changed = true;
    }

    /// Whether the player has a blueprint, and how the MFD knows.
    pub fn has(&self, blueprint: &Blueprint) -> Option<Known> {
        match self.told.get(&blueprint.name) {
            Some(true) => return Some(Known::Told),
            Some(false) => return None,
            None => {}
        }
        if blueprint.start {
            return Some(Known::Start);
        }
        let names = &self.received.get(&self.channel)?.names;
        names.contains(&same(&blueprint.name)).then_some(Known::Log)
    }

    /// The player says that they have it, or not.
    pub fn tell(&mut self, blueprint: &Blueprint, have: bool) {
        self.told.remove(&blueprint.name);
        if self.has(blueprint).is_some() != have {
            self.told.insert(blueprint.name.clone(), have);
        }
        self.changed = true;
    }

    /// What the logs of each channel said before.
    pub fn received(&self) -> &BTreeMap<String, Received> {
        &self.received
    }

    /// Takes what a channel's logs say now. That channel is the one in use.
    pub fn hear(&mut self, channel: &str, names: &[String], files: &[(String, u64)]) {
        channel.clone_into(&mut self.channel);
        if names.is_empty() && files.is_empty() {
            return;
        }
        let received = self.received.entry(channel.to_owned()).or_default();
        received.names.extend(names.iter().map(|n| same(n)));
        received.files.extend(files.iter().cloned());
        self.changed = true;
    }

    /// How many blueprints the log of the channel in use gave.
    pub fn received_count(&self) -> usize {
        self.received.get(&self.channel).map_or(0, |r| r.names.len())
    }

    // Materials.

    /// What the player has put away of a material.
    pub fn stored(&self, material: &str) -> f64 {
        self.store.get(material).copied().unwrap_or(0.0)
    }

    pub fn store(&mut self, material: &str, amount: f64) {
        if amount > 0.0 {
            self.store.insert(material.to_owned(), amount);
        } else {
            self.store.remove(material);
        }
        self.changed = true;
    }

    /// What the hunted blueprints take, all together: first what is still missing.
    pub fn wanted(&self, facts: &Facts) -> Vec<Wanted> {
        let mut all: Vec<Wanted> = Vec::new();
        for blueprint in self.hunts.iter().filter_map(|h| facts.blueprint(h)) {
            for need in &blueprint.needs {
                let short = blueprint.short().to_owned();
                match all.iter_mut().find(|w| w.material == need.material) {
                    Some(w) => {
                        w.amount = w.amount.with(w.amount.number() + need.amount.number());
                        if !w.of.contains(&short) {
                            w.of.push(short);
                        }
                    }
                    None => all.push(Wanted {
                        material: need.material.clone(),
                        amount: need.amount,
                        have: self.stored(&need.material),
                        of: vec![short],
                    }),
                }
            }
        }
        all.sort_by_key(Wanted::enough);
        all
    }

    /// Takes a crafted blueprint's materials out of the store and ends the hunt.
    pub fn crafted(&mut self, blueprint: &Blueprint) {
        for need in &blueprint.needs {
            let left = self.stored(&need.material) - need.amount.number();
            // Less than a thousandth of an SCU is only rounding.
            self.store(&need.material, if left < 1e-3 { 0.0 } else { left });
        }
        self.hunts.retain(|h| *h != blueprint.name);
        self.changed = true;
    }

    // The hold and the refinery.

    pub fn hold(&self) -> &[(String, f64)] {
        &self.hold
    }

    pub fn held(&self) -> f64 {
        self.hold.iter().map(|o| o.1).sum()
    }

    pub fn in_hold(&self, ore: &str) -> f64 {
        self.hold.iter().find(|o| o.0 == ore).map_or(0.0, |o| o.1)
    }

    /// Sets how much of an ore is in the hold. One set to nothing stays in the list, so that a
    /// row doesn't go from under the player's finger.
    pub fn set_hold(&mut self, ore: &str, amount: f64) {
        let amount = (amount.max(0.0) * 100.0).round() / 100.0;
        match self.hold.iter_mut().find(|o| o.0 == ore) {
            Some(o) => o.1 = amount,
            None => self.hold.push((ore.to_owned(), amount)),
        }
        self.changed = true;
    }

    pub fn empty_hold(&mut self) {
        self.hold.clear();
        self.changed = true;
    }

    pub fn jobs(&self) -> &[Job] {
        &self.jobs
    }

    /// Puts a job in, the one done first at the top.
    pub fn add_job(&mut self, job: Job) {
        self.jobs.push(job);
        self.jobs.sort_by_key(|j| j.until);
        self.changed = true;
    }

    /// Puts what a job gave into the store.
    pub fn pick_up(&mut self, job: usize) {
        if job >= self.jobs.len() {
            return;
        }
        for (ore, amount) in self.jobs.remove(job).ores {
            let have = self.stored(&ore);
            self.store(&ore, have + amount);
        }
        self.changed = true;
    }

    // The lasers.

    /// The vehicle the player mines with.
    pub fn miner<'a>(&self, facts: &'a Facts) -> Option<&'a Miner> {
        facts.miner(&self.miner).or_else(|| facts.miners.first())
    }

    pub fn set_miner(&mut self, name: &str) {
        if self.miner != name {
            name.clone_into(&mut self.miner);
            self.changed = true;
        }
    }

    /// What is fitted at each seat of a vehicle: what the mining HUD named there last, unless the
    /// player sets it by hand, or else what they set.
    pub fn heads(&self, miner: &Miner) -> Vec<Head> {
        let mut heads = self.picked(miner);
        for (seat, head) in heads.iter_mut().enumerate() {
            if let Some(seen) = self.seen(miner, seat) {
                head.laser.clone_from(&seen.laser);
                head.modules.clone_from(&seen.modules);
            }
        }
        heads
    }

    /// What the player set, or else what the vehicle comes with.
    fn picked(&self, miner: &Miner) -> Vec<Head> {
        let set = self.heads.get(&miner.name);
        (0..miner.seats)
            .map(|seat| {
                set.and_then(|s| s.get(seat)).cloned().unwrap_or_else(|| Head {
                    laser: miner.stock.clone(),
                    ..Head::default()
                })
            })
            .collect()
    }

    /// What the mining HUD named at a seat, if that is what counts there.
    pub fn seen(&self, miner: &Miner, seat: usize) -> Option<&Head> {
        let seen = self.seen.get(&miner.name).filter(|_| !self.by_hand(miner));
        seen?.get(seat)?.as_ref()
    }

    /// Takes what the mining HUD names at a seat now.
    pub fn see(&mut self, miner: &Miner, seat: usize, head: Head) {
        let seen = self.seen.entry(miner.name.clone()).or_default();
        if seat < miner.seats && seen.get(seat).and_then(Option::as_ref) != Some(&head) {
            seen.resize(miner.seats, None);
            seen[seat] = Some(head);
            self.changed = true;
        }
    }

    /// Whether only what the player set counts on this vehicle.
    pub fn by_hand(&self, miner: &Miner) -> bool {
        self.by_hand.contains(&miner.name)
    }

    pub fn set_by_hand(&mut self, miner: &Miner, on: bool) {
        if on {
            // Nothing set yet: it goes on from what counted until now.
            if !self.heads.contains_key(&miner.name) {
                let heads = self.heads(miner);
                self.heads.insert(miner.name.clone(), heads);
            }
            self.by_hand.insert(miner.name.clone());
        } else {
            self.by_hand.remove(&miner.name);
        }
        self.changed = true;
    }

    /// The player sets the laser and modules of a seat. Where the HUD named others, they know
    /// better: from then on only what they set counts, and it starts as what they saw.
    pub fn pick(&mut self, miner: &Miner, seat: usize, laser: String, modules: Vec<String>) {
        let heads = if self.seen(miner, seat).is_some() {
            let heads = self.heads(miner);
            self.by_hand.insert(miner.name.clone());
            heads
        } else {
            self.picked(miner)
        };
        self.set(miner, heads, seat, |head| {
            (head.laser, head.modules) = (laser, modules)
        });
    }

    /// Nobody fires the laser of a seat, or somebody does.
    pub fn set_out(&mut self, miner: &Miner, seat: usize, out: bool) {
        let heads = self.picked(miner);
        self.set(miner, heads, seat, |head| head.out = out);
    }

    fn set(&mut self, miner: &Miner, mut heads: Vec<Head>, seat: usize, to: impl FnOnce(&mut Head)) {
        if let Some(head) = heads.get_mut(seat) {
            to(head);
        }
        self.heads.insert(miner.name.clone(), heads);
        self.changed = true;
    }

    pub fn auto_read(&self) -> bool {
        !self.auto_off
    }

    pub fn set_auto_read(&mut self, on: bool) {
        self.auto_off = !on;
        self.changed = true;
    }
}

/// A blueprint's name as it is compared. The game has a few with odd spaces in them.
fn same(name: &str) -> String {
    let words: Vec<_> = name.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

fn toggle(list: &mut Vec<String>, name: &str) {
    match list.iter().position(|n| n == name) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(name.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::tests::facts;

    #[test]
    fn it_is_there_again_after_a_restart() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("sc-watch-mfd").join("player.json");
        let facts = facts();
        let mole = facts.miner("MOLE").expect("known");
        let mut stash = Stash::load(Some(file.clone()));
        assert_eq!(stash.problem, None, "no file yet is no problem");
        stash.save();
        assert!(!file.exists(), "nothing to save");
        stash.toggle_target("Quantainium");
        stash.toggle_hunt("OptiMax");
        stash.tell(facts.blueprint("Sabir").expect("known"), true);
        stash.hear(
            "LIVE",
            &["Defiance Helmet Tactical".to_owned()],
            &[("a.log".to_owned(), 9)],
        );
        stash.store("Copper", 0.1);
        stash.set_hold("Gold", 3.4);
        stash.add_job(Job {
            ores: vec![("Iron".to_owned(), 20.6)],
            from: 1000,
            until: 9000,
        });
        stash.set_miner("MOLE");
        let mut heads = stash.heads(mole);
        assert_eq!(heads.len(), 3);
        assert_eq!(heads[0].laser, "Arbor MH2");
        heads[1].laser = "Helix II".to_owned();
        heads[2].out = true;
        stash.pick(mole, 1, "Helix II".to_owned(), Vec::new());
        stash.set_out(mole, 2, true);
        assert_eq!(stash.heads(mole), heads);
        let seen = Head {
            laser: "Impact II".to_owned(),
            modules: vec!["Focus".to_owned()],
            out: false,
        };
        stash.see(mole, 0, seen.clone());
        heads[0] = seen;
        stash.set_by_hand(facts.miner("ROC").expect("known"), true);
        stash.set_auto_read(false);
        stash.set_rank("Eckhart Security", Some("Contractor"));
        stash.set_rank("Foxwell Enforcement", Some("Contractor"));
        stash.set_rank("Foxwell Enforcement", None);
        stash.set_other_missions(true);
        stash.save();
        assert_eq!(stash.problem, None);

        let mut again = Stash::load(Some(file.clone()));
        assert_eq!(again.problem, None);
        assert_eq!(again.to_json(), stash.to_json());
        assert_eq!(again.heads(mole), heads);
        assert_eq!(again.miner(&facts).map(|m| m.name.as_str()), Some("MOLE"));
        assert!(again.is_target("Quantainium") && again.is_hunted("OptiMax"));
        assert!(!again.auto_read() && again.other_missions());
        assert_eq!(again.rank("Eckhart Security"), Some("Contractor"));
        assert_eq!(again.rank("Foxwell Enforcement"), None);
        assert_eq!(again.received()["LIVE"].files["a.log"], 9);
        // Only what changes is written.
        std::fs::remove_file(&file).expect("there");
        again.save();
        assert!(!file.exists());
    }

    #[test]
    fn a_damaged_file_is_kept() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("player.json");
        std::fs::write(&file, "{\"format\": 1, \"hunts\": [").expect("written");
        let mut stash = Stash::load(Some(file.clone()));
        assert!(stash.problem.as_ref().is_some_and(|p| p.contains("damaged")));
        assert!(dir.path().join("player.old.json").exists());
        stash.toggle_hunt("OptiMax");
        stash.save();
        assert!(Stash::load(Some(file)).is_hunted("OptiMax"));
    }

    #[test]
    fn the_player_knows_better_than_the_log() {
        let facts = facts();
        let mut stash = Stash::default();
        let (rifle, sabir) = (
            facts.blueprints.iter().find(|b| b.start).expect("eight"),
            facts.blueprint("Sabir").expect("known"),
        );
        assert_eq!(stash.has(rifle), Some(Known::Start));
        assert_eq!(stash.has(sabir), None);
        stash.hear("LIVE", &["sabir".to_owned()], &[]);
        assert_eq!(stash.has(sabir), Some(Known::Log));
        stash.tell(sabir, false);
        assert_eq!(stash.has(sabir), None, "after a wipe, say");
        stash.tell(sabir, true);
        assert_eq!(stash.has(sabir), Some(Known::Log));
        // However it writes the space.
        stash.hear("LIVE", &["Lynx Legs".to_owned()], &[]);
        assert_eq!(
            stash.has(facts.blueprint("Lynx\u{a0}Legs").expect("known")),
            Some(Known::Log)
        );
        // Another channel has blueprints of its own.
        stash.hear("PTU", &[], &[]);
        assert_eq!(stash.has(sabir), None);
        stash.tell(sabir, true);
        assert_eq!(stash.has(sabir), Some(Known::Told));
    }

    #[test]
    fn a_hunt_says_what_is_missing_until_it_is_crafted() {
        let facts = facts();
        let mut stash = Stash::default();
        stash.toggle_hunt("Helix I Mining Laser");
        stash.toggle_hunt("OptiMax");
        let copper = |stash: &Stash| {
            let all = stash.wanted(&facts);
            all.into_iter()
                .find(|w| w.material == "Copper")
                .expect("both take it")
        };
        assert!((copper(&stash).amount.number() - 0.21).abs() < 1e-9);
        assert_eq!(copper(&stash).of, ["Helix I", "OptiMax"]);
        stash.store("Copper", 0.21);
        assert!(copper(&stash).enough());
        assert_eq!(stash.wanted(&facts).last().map(|w| w.enough()), Some(true));
        stash.store("Recycled Material Composite", 0.1);
        stash.crafted(facts.blueprint("OptiMax").expect("known"));
        assert_eq!(stash.hunts(), ["Helix I Mining Laser"]);
        assert!((stash.stored("Copper") - 0.11).abs() < 1e-9);
        assert_eq!(stash.stored("Recycled Material Composite"), 0.0);
        assert!(copper(&stash).enough());
    }

    #[test]
    fn what_the_hud_names_counts_until_the_player_sets_another() {
        let facts = facts();
        let mole = facts.miner("MOLE").expect("known");
        let lasers = |stash: &Stash| {
            let heads = stash.heads(mole).into_iter();
            heads.map(|h| h.laser).collect::<Vec<_>>().join(", ")
        };
        let head = |laser: &str| Head {
            laser: laser.to_owned(),
            ..Head::default()
        };
        let mut stash = Stash::default();
        stash.pick(mole, 0, "Lancet MH2".to_owned(), Vec::new());
        assert!(!stash.by_hand(mole), "the HUD has named none here");
        stash.see(mole, 1, head("Helix II"));
        assert_eq!(lasers(&stash), "Lancet MH2, Helix II, Arbor MH2");
        // Who fires is the player's to say, and says nothing of what is fitted.
        stash.set_out(mole, 1, true);
        assert!(!stash.by_hand(mole) && stash.heads(mole)[1].out);
        assert_eq!(lasers(&stash), "Lancet MH2, Helix II, Arbor MH2");
        // By hand only what they set counts, and it is still there after.
        stash.set_by_hand(mole, true);
        assert_eq!(lasers(&stash), "Lancet MH2, Arbor MH2, Arbor MH2");
        assert_eq!(stash.seen(mole, 1), None);
        stash.see(mole, 1, head("Impact II"));
        assert_eq!(lasers(&stash), "Lancet MH2, Arbor MH2, Arbor MH2");
        stash.set_by_hand(mole, false);
        assert_eq!(lasers(&stash), "Lancet MH2, Impact II, Arbor MH2");
        // Another one where the HUD named one: that is by hand, and the rest stays as it was seen.
        stash.see(mole, 2, head("Helix II"));
        stash.pick(mole, 1, "Klein-S2".to_owned(), Vec::new());
        assert!(stash.by_hand(mole));
        assert_eq!(lasers(&stash), "Lancet MH2, Klein-S2, Helix II");
        assert!(stash.heads(mole)[1].out);

        // Without anything set, MANUAL goes on from what was seen.
        let prospector = facts.miner("PROSPECTOR").expect("known");
        stash.see(prospector, 0, head("Helix I"));
        stash.see(prospector, 4, head("Helix I"));
        stash.set_by_hand(prospector, true);
        assert_eq!(stash.heads(prospector), [head("Helix I")]);
    }

    #[test]
    fn ore_goes_from_the_hold_through_the_refinery_into_the_store() {
        let mut stash = Stash::default();
        stash.set_hold("Gold", 5.0);
        stash.set_hold("Gold", 5.1);
        stash.set_hold("Iron", -1.0);
        assert!((stash.held() - 5.1).abs() < 1e-9);
        assert_eq!(stash.hold().len(), 2, "a row at nothing stays");
        let job = |ore: &str, until| Job {
            ores: vec![(ore.to_owned(), 3.0)],
            from: 0,
            until,
        };
        stash.add_job(job("Iron", 200));
        stash.add_job(job("Gold", 100));
        assert_eq!(stash.jobs()[0].text(), "Gold 3");
        assert_eq!((stash.jobs()[0].left(40), stash.jobs()[0].left(400)), (60, 0));
        assert!((stash.jobs()[0].done(25) - 0.25).abs() < 1e-9);
        stash.pick_up(0);
        stash.pick_up(7);
        assert!((stash.stored("Gold") - 3.0).abs() < 1e-9);
        assert_eq!(stash.jobs().len(), 1);
        stash.empty_hold();
        assert_eq!(stash.held(), 0.0);
    }
}

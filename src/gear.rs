//! The laser and modules that the mining HUD names, put to those the MFD knows.
//!
//! The names were read off the screen, so a letter may be another that looks like it, and a stroke
//! of a "III" may be missing. The HUD also says what a module changes, which tells a Focus II from
//! a Focus III where the name doesn't. What stays in doubt counts as not known: a laser that isn't
//! there would make the sum on the MINING page wrong without a word.

use crate::facts::{Facts, Miner, Module};
use crate::scan::{Gear, Part};
use crate::stash::Head;

/// What a reading comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    Fitted(Head),
    /// The HUD names no laser here, as at the pilot's seat of a MOLE.
    Nameless,
    /// It names something that can't be told.
    Unknown(String),
}

/// How far the next best name must be behind.
const LEAD: f64 = 0.75;
/// What it costs a module that the HUD gives another number.
const OTHER_NUMBER: f64 = 2.0;

pub fn reading(gear: &Gear, facts: &Facts, miner: &Miner) -> Reading {
    if gear.laser.is_empty() {
        return Reading::Nameless;
    }
    let lasers = facts.lasers_for(miner).map(|l| (l.name.as_str(), 0.0));
    let Some(laser) = nearest(&gear.laser, lasers) else {
        return Reading::Unknown(gear.laser.clone());
    };
    let mut modules = Vec::new();
    for part in &gear.modules {
        let all = facts.modules.iter().map(|m| (m.name.as_str(), others(part, m)));
        match nearest(&part.name, all) {
            Some(name) => modules.push(name.to_owned()),
            None => return Reading::Unknown(part.name.clone()),
        }
    }
    Reading::Fitted(Head {
        laser: laser.to_owned(),
        modules,
        out: false,
    })
}

/// What the numbers say against a module.
fn others(part: &Part, module: &Module) -> f64 {
    let other = |read: Option<f64>, is: f64| read.is_some_and(|read| (read - is).abs() > 1.01);
    let power = other(part.power, (module.power - 1.0) * 100.0);
    let window = other(part.window, module.effects.zone);
    OTHER_NUMBER * f64::from(u8::from(power) + u8::from(window))
}

/// The one of `names` that was read, each with what else speaks against it. `None` when none is
/// near enough, or two are.
fn nearest<'a>(read: &str, names: impl Iterator<Item = (&'a str, f64)>) -> Option<&'a str> {
    let read = plain(read);
    let mut all: Vec<(f64, f64, &str)> = names
        .map(|(name, against)| {
            let apart = apart(&read, &plain(name));
            (apart + against, apart, name)
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (cost, apart, name) = *all.first()?;
    #[allow(clippy::cast_precision_loss)]
    let most = (read.len() as f64 / 4.0).max(1.0);
    let clear = all.get(1).is_none_or(|next| next.0 - cost >= LEAD);
    (apart <= most && clear).then_some(name)
}

/// Its letters and digits alone.
fn plain(name: &str) -> Vec<char> {
    let kept = name.chars().filter(char::is_ascii_alphanumeric);
    kept.map(|c| c.to_ascii_uppercase()).collect()
}

/// How far a name that was read is from one that may be there: a letter wrong, missing or too many
/// is 1, one taken for its like less, and so is a missing stroke.
fn apart(read: &[char], name: &[char]) -> f64 {
    let missing = |c: char| if c == 'I' { 0.5 } else { 1.0 };
    let mut row: Vec<f64> = std::iter::once(0.0)
        .chain(name.iter().scan(0.0, |sum, c| {
            *sum += missing(*c);
            Some(*sum)
        }))
        .collect();
    for r in read {
        let mut before = row[0];
        row[0] += 1.0;
        for (i, n) in name.iter().enumerate() {
            let other = before + letter(*r, *n);
            before = row[i + 1];
            row[i + 1] = other.min(before + 1.0).min(row[i] + missing(*n));
        }
    }
    row.last().copied().unwrap_or_default()
}

fn letter(a: char, b: char) -> f64 {
    const LIKE: [&str; 6] = ["0ODQGC", "MNH", "1ILTA", "5S", "8B", "2Z"];
    if a == b {
        0.0
    } else if LIKE.iter().any(|l| l.contains(a) && l.contains(b)) {
        0.4
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::tests::facts;

    fn part(name: &str, power: Option<f64>, window: Option<f64>) -> Part {
        Part {
            name: name.to_owned(),
            power,
            window,
        }
    }

    fn read(miner: &str, laser: &str, modules: &[Part]) -> Reading {
        let facts = facts();
        let gear = Gear {
            laser: laser.to_owned(),
            modules: modules.to_vec(),
            at: 0,
        };
        reading(&gear, &facts, facts.miner(miner).expect("known"))
    }

    fn fitted(laser: &str, modules: &[&str]) -> Reading {
        Reading::Fitted(Head {
            laser: laser.to_owned(),
            modules: modules.iter().map(|m| (*m).to_owned()).collect(),
            out: false,
        })
    }

    #[test]
    fn letters_that_look_alike_do_no_harm() {
        let focus = part("FDCUS AII", Some(-5.0), Some(40.0));
        let rieger = part("RTEGER-C3", None, Some(-1.0));
        let golem = read("GOLEM", "PITHAN", &[focus.clone(), rieger.clone()]);
        assert_eq!(golem, fitted("Pitman", &["Focus III", "Rieger-C3"]));
        let mole = read("MOLE", "HELIX II", &[rieger.clone(), rieger, focus]);
        assert_eq!(mole, fitted("Helix II", &["Rieger-C3", "Rieger-C3", "Focus III"]));
        // Which Helix it is, the vehicle says: each has lasers of one size.
        assert_eq!(read("MOLE", "HELIX I", &[]), fitted("Helix II", &[]));
        assert_eq!(read("PROSPECTOR", "HELIX I", &[]), fitted("Helix I", &[]));
        assert_eq!(read("MOLE", "KLE1N-S2", &[]), fitted("Klein-S2", &[]));
    }

    #[test]
    fn every_name_is_its_own() {
        let facts = facts();
        for miner in &facts.miners {
            for laser in facts.lasers_for(miner) {
                let said = read(&miner.name, &laser.name.to_uppercase(), &[]);
                assert_eq!(said, fitted(&laser.name, &[]), "{}", miner.name);
            }
        }
        for module in &facts.modules {
            let power = ((module.power - 1.0) * 100.0).round();
            let said = part(
                &module.name.to_uppercase(),
                Some(power),
                Some(module.effects.zone),
            );
            let said = read("MOLE", "HELIX II", &[said]);
            assert_eq!(said, fitted("Helix II", &[&module.name]));
        }
    }

    #[test]
    fn the_numbers_tell_what_a_missing_stroke_hides() {
        let one = |name: &str, power, window| read("GOLEM", "PITMAN", &[part(name, power, window)]);
        let focus_3 = fitted("Pitman", &["Focus III"]);
        assert_eq!(one("FOCUS II", Some(-5.0), None), focus_3);
        assert_eq!(one("FOCUS II", None, Some(40.0)), focus_3);
        assert_eq!(
            one("FOCUS II", Some(-10.0), None),
            fitted("Pitman", &["Focus II"])
        );
        assert_eq!(
            one("FOCUS III", None, None),
            focus_3,
            "no stroke is ever too many"
        );
        let unsure = Reading::Unknown("FOCUS II".to_owned());
        assert_eq!(one("FOCUS II", None, None), unsure);
        // A patch may change them all.
        assert_eq!(
            one("RIEGER-C3", Some(30.0), Some(-2.0)),
            fitted("Pitman", &["Rieger-C3"])
        );
    }

    #[test]
    fn what_it_does_not_know_is_not_guessed() {
        assert_eq!(read("MOLE", "", &[]), Reading::Nameless);
        let new = Reading::Unknown("WHATNOT".to_owned());
        assert_eq!(read("MOLE", "WHATNOT", &[]), new);
        assert_eq!(read("MOLE", "HELIX II", &[part("WHATNOT", None, None)]), new);
        // A Pitman only fits the Golem.
        assert_eq!(read("MOLE", "PITMAN", &[]), Reading::Unknown("PITMAN".to_owned()));
    }
}

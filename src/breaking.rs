//! Whether the player's lasers break a rock, and how much of their power that takes.
//!
//! A rock's charge drains with its mass: a fifth of its kilograms, or 1.45 for each on Nyx I. It
//! gives way when more power than that gets into it, and doesn't even begin to charge below it.
//! Resistance keeps some of the power out, and the laser, its modules and a gadget on the rock
//! change that resistance. The game multiplies what a laser and its modules change, as its mining
//! HUD shows. For a gadget that hasn't been seen: some of the community's calculators add it,
//! others multiply. Both ways are worked out here, and where they differ the player is told the
//! worse one.

use crate::facts::{Effects, Facts, Gadget, Laser, Module};
use crate::stash::Head;

/// What is fitted at one seat.
#[derive(Clone, Debug)]
pub struct Fitted<'a> {
    pub laser: &'a Laser,
    pub modules: Vec<&'a Module>,
}

impl<'a> Fitted<'a> {
    pub fn of(facts: &'a Facts, head: &Head) -> Option<Self> {
        let laser = facts.laser(&head.laser)?;
        let named = head.modules.iter().take(laser.slots);
        Some(Self {
            laser,
            modules: named.filter_map(|m| facts.module(m)).collect(),
        })
    }

    /// Its modules that work now. Those with a key of their own only do once it is pressed.
    fn working(&self, active: bool) -> impl Iterator<Item = &'a Module> {
        self.modules.iter().copied().filter(move |m| active || !m.active)
    }

    pub fn active(&self) -> impl Iterator<Item = &'a Module> {
        self.modules.iter().copied().filter(|m| m.active)
    }

    fn power(&self, active: bool) -> f64 {
        self.laser.power * self.working(active).map(|m| m.power).product::<f64>()
    }
}

fn factor(percent: f64) -> f64 {
    1.0 + percent / 100.0
}

/// What the laser and its modules make of a value.
fn fitted_factor(fitted: &Fitted<'_>, active: bool, which: fn(&Effects) -> f64) -> f64 {
    let modules = fitted.working(active).map(|m| factor(which(&m.effects)));
    factor(which(&fitted.laser.effects)) * modules.product::<f64>()
}

/// The same with a gadget, the two ways it may come in, the smaller result first.
fn changes(
    fitted: &Fitted<'_>,
    gadget: Option<&Gadget>,
    active: bool,
    which: fn(&Effects) -> f64,
) -> (f64, f64) {
    let bare = fitted_factor(fitted, active, which);
    let gadget = gadget.map_or(0.0, |g| which(&g.effects));
    let added = f64::max(bare + gadget / 100.0, 0.0);
    let multiplied = f64::max(bare * factor(gadget), 0.0);
    (added.min(multiplied), added.max(multiplied))
}

/// What the player reads off the rock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deposit {
    /// In kilograms.
    pub mass: f64,
    /// In per cent.
    pub resistance: f64,
    /// The power it takes for each kilogram.
    pub per_kg: f64,
}

/// How much of the lasers' power a rock takes, in per cent: at best, and at worst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Takes {
    pub best: f64,
    pub worst: f64,
    /// Even at its least the laser gives more than the rock takes.
    pub weak: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Yes,
    /// It hangs on how the gadget comes in.
    Close,
    No,
}

impl Takes {
    pub fn verdict(&self) -> Verdict {
        if self.worst <= 100.0 {
            Verdict::Yes
        } else if self.best <= 100.0 {
            Verdict::Close
        } else {
            Verdict::No
        }
    }

    /// The one number to show: the worse, never rounded to a 100 that isn't.
    pub fn percent(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let percent = self.worst.min(9999.0).ceil() as u32;
        percent
    }
}

/// What it takes to break a rock with these lasers together. `active`: the modules that have a key
/// are on. `None` without a laser or a rock.
pub fn takes(rock: Deposit, lasers: &[Fitted<'_>], gadget: Option<&Gadget>, active: bool) -> Option<Takes> {
    if lasers.is_empty() || rock.mass <= 0.0 {
        return None;
    }
    let needed = rock.mass * rock.per_kg;
    let resistance = (rock.resistance / 100.0).clamp(0.0, 1.0);
    // How much gets in at worst and at best, at full power, and the least of any one laser.
    let (mut little, mut much, mut least) = (0.0, 0.0, f64::INFINITY);
    for fitted in lasers {
        let (low, high) = changes(fitted, gadget, active, |e| e.resistance);
        let through = |factor: f64| (1.0 - resistance * factor).max(0.0);
        let power = fitted.power(active);
        little += power * through(high);
        much += power * through(low);
        least = least.min(power * fitted.laser.least / fitted.laser.power * through(low));
    }
    let percent = |through: f64| {
        if through > 0.0 {
            needed / through * 100.0
        } else {
            f64::INFINITY
        }
    };
    Some(Takes {
        best: percent(much),
        worst: percent(little),
        weak: least > needed,
    })
}

/// The heaviest rock of this kind and resistance that the lasers break, in kilograms.
pub fn heaviest(rock: Deposit, takes: &Takes) -> f64 {
    (rock.mass * 100.0 / takes.worst).floor()
}

/// What the lasers and a gadget make of the rock's instability, at worst.
pub fn instability(of: f64, lasers: &[Fitted<'_>], gadget: Option<&Gadget>) -> f64 {
    let factors = lasers
        .iter()
        .map(|fitted| changes(fitted, gadget, false, |e| e.instability).1);
    of * factors
        .fold(None, |most: Option<f64>, f| Some(most.map_or(f, |m| m.max(f))))
        .unwrap_or(1.0)
}

/// What a rock has by itself, when the HUD shows `value` with the lasers' `change` in it, in per
/// cent. The HUD cuts the change to a whole number: 25 is shown as 24 or as 25. So where one of the
/// lasers has that change, its own number is taken.
pub fn own(value: f64, change: f64, lasers: &[Fitted<'_>], which: fn(&Effects) -> f64) -> f64 {
    let is_it = |f: &f64| {
        let percent = (f - 1.0) * 100.0;
        let cut = percent.abs() - change.abs();
        percent.signum() == change.signum() && (-0.01..1.01).contains(&cut)
    };
    let factor = lasers
        .iter()
        .flat_map(|fitted| [false, true].map(|active| fitted_factor(fitted, active, which)))
        .find(is_it)
        .unwrap_or_else(|| factor(change));
    if factor > 0.0 { value / factor } else { value }
}

/// What helps, in a word or two: `EASIER, WILDER`.
pub fn in_words(effects: &Effects) -> String {
    let word = |value: f64, less: &'static str, more: &'static str| {
        (value < 0.0).then_some(less).or((value > 0.0).then_some(more))
    };
    let words: Vec<_> = [
        word(effects.resistance, "EASIER", "HARDER"),
        word(effects.instability, "CALMER", "WILDER"),
        word(effects.zone, "NARROWER", "WIDER"),
    ]
    .into_iter()
    .flatten()
    .collect();
    if words.len() > 2 {
        // The width of the zone matters least.
        words[..2].join(", ")
    } else {
        words.join(", ")
    }
}

/// The best way to break a rock that the lasers alone don't, if there is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way<'a> {
    pub gadget: Option<&'a Gadget>,
    /// With the modules that have a key on.
    pub active: bool,
    pub takes: Takes,
}

/// Looks for the simplest help first: modules on board, then a gadget, then both.
pub fn way<'a>(rock: Deposit, lasers: &[Fitted<'_>], facts: &'a Facts) -> Option<Way<'a>> {
    let has_active = lasers.iter().any(|l| l.active().next().is_some());
    let with = |gadget: Option<&'a Gadget>, active: bool| {
        let takes = takes(rock, lasers, gadget, active)?;
        (takes.verdict() == Verdict::Yes).then_some(Way {
            gadget,
            active,
            takes,
        })
    };
    let best_gadget = |active: bool| {
        let ways = facts.gadgets.iter().filter_map(|g| with(Some(g), active));
        ways.min_by(|a, b| a.takes.worst.total_cmp(&b.takes.worst))
    };
    let modules = if has_active { with(None, true) } else { None };
    modules
        .or_else(|| best_gadget(false))
        .or_else(|| has_active.then(|| best_gadget(true)).flatten())
}

/// The fewest lasers that break the rock, by their place in `lasers`.
pub fn fewest(rock: Deposit, lasers: &[Fitted<'_>], gadget: Option<&Gadget>) -> Option<Vec<usize>> {
    let sets = (1_u32..1 << lasers.len()).map(|set| {
        (0..lasers.len())
            .filter(|i| set & (1 << i) != 0)
            .collect::<Vec<usize>>()
    });
    let enough = sets.filter_map(|set| {
        let chosen: Vec<_> = set.iter().map(|i| lasers[*i].clone()).collect();
        let takes = takes(rock, &chosen, gadget, false)?;
        (takes.verdict() == Verdict::Yes).then_some((set.len(), takes.worst, set))
    });
    enough
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|e| e.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::PER_KG;
    use crate::facts::tests::facts;

    fn head(laser: &str, modules: &[&str]) -> Head {
        Head {
            laser: laser.to_owned(),
            modules: modules.iter().map(|m| (*m).to_owned()).collect(),
            out: false,
        }
    }

    const ROCK: Deposit = Deposit {
        mass: 7000.0,
        resistance: 36.0,
        per_kg: PER_KG,
    };

    #[test]
    fn a_prospector_falls_short_until_a_gadget_helps() {
        let facts = facts();
        let laser = [Fitted::of(&facts, &head("Arbor MH1", &[])).expect("known")];
        let bare = takes(ROCK, &laser, None, false).expect("a sum");
        // 1400 needed; 2340 × (1 − 0.36 × 1.25) = 1287 get in.
        assert_eq!((bare.percent(), bare.verdict()), (109, Verdict::No));
        assert!((bare.best - bare.worst).abs() < 1e-9, "one change, so no doubt");
        assert!(!bare.weak);
        let gadget = |name| facts.gadgets.iter().find(|g| g.name == name);
        let with = takes(ROCK, &laser, gadget("OptiMax"), false).expect("a sum");
        assert!((90.0..91.0).contains(&with.best), "{with:?}");
        assert_eq!((with.percent(), with.verdict()), (94, Verdict::Yes));
        let way = way(ROCK, &laser, &facts).expect("a gadget");
        assert_eq!(way.gadget.map(|g| g.name.as_str()), Some("Sabir"));
        assert!(!way.active);
        assert_eq!(fewest(ROCK, &laser, None), None);
    }

    #[test]
    fn modules_with_a_key_only_count_when_on() {
        let facts = facts();
        let laser = [Fitted::of(&facts, &head("Arbor MH1", &["Surge"])).expect("known")];
        assert_eq!(takes(ROCK, &laser, None, false).map(|t| t.percent()), Some(109));
        let way = way(ROCK, &laser, &facts).expect("the module");
        assert!(way.active && way.gadget.is_none());
        assert!(way.takes.percent() < 80, "{way:?}");
        // A second module has no place on this laser.
        let two = Fitted::of(&facts, &head("Arbor MH1", &["Surge", "Stampede"])).expect("known");
        assert_eq!(two.modules.len(), 1);
    }

    #[test]
    fn a_mole_says_how_many_lasers_it_takes() {
        let facts = facts();
        let arbor = Fitted::of(&facts, &head("Arbor MH2", &[])).expect("known");
        let helix = Fitted::of(&facts, &head("Helix II", &["", "Rieger-C3"])).expect("known");
        let lasers = [arbor.clone(), arbor.clone(), helix];
        assert_eq!(fewest(ROCK, &lasers, None), Some(vec![2]));
        let large = Deposit {
            mass: 34_000.0,
            resistance: 20.0,
            per_kg: PER_KG,
        };
        assert_eq!(fewest(large, &lasers, None), Some(vec![2, 0]).map(sorted));
        assert_eq!(fewest(Deposit { mass: 1e6, ..ROCK }, &lasers, None), None);
        let one = takes(ROCK, std::slice::from_ref(&arbor), None, false).expect("a sum");
        let three = takes(ROCK, &lasers, None, false).expect("a sum");
        assert!(three.worst < one.worst);
    }

    fn sorted(mut v: Vec<usize>) -> Vec<usize> {
        v.sort_unstable();
        v
    }

    #[test]
    fn a_rock_the_game_calls_impossible_for_one_turret_takes_two() {
        let facts = facts();
        let helix = head("Helix II", &["Rieger-C3", "Rieger-C3", "Focus III"]);
        let one = Fitted::of(&facts, &helix).expect("known");
        // As a MOLE's HUD showed it: 67 % at the pilot's seat, 47 % (-29 %) in the turret.
        let lasers = [one.clone(), one];
        let own = own(47.0, -29.0, &lasers, |e| e.resistance).round();
        assert!((own - 67.0).abs() < 1e-9, "{own}");
        let rock = Deposit {
            mass: 27_024.0,
            resistance: own,
            per_kg: PER_KG,
        };
        let alone = takes(rock, &lasers[..1], None, false).expect("a sum");
        assert_eq!((alone.percent(), alone.verdict()), (140, Verdict::No));
        assert_eq!(fewest(rock, &lasers, None), Some(vec![0, 1]));
    }

    #[test]
    fn a_small_rock_is_too_weak_for_a_strong_laser() {
        let facts = facts();
        let helix = [Fitted::of(&facts, &head("Helix I", &[])).expect("known")];
        let small = Deposit {
            mass: 1500.0,
            resistance: 0.0,
            per_kg: PER_KG,
        };
        assert!(takes(small, &helix, None, false).expect("a sum").weak);
        // The small lasers and rocks of a ROC go by the same rule.
        let roc = [Fitted::of(&facts, &head("Arbor MHV", &[])).expect("known")];
        let gem = Deposit {
            mass: 2.0,
            resistance: 10.0,
            per_kg: PER_KG,
        };
        let takes = takes(gem, &roc, None, false).expect("a sum");
        assert_eq!(
            (takes.percent(), takes.verdict(), takes.weak),
            (56, Verdict::Yes, false)
        );
    }

    #[test]
    fn what_can_not_be_worked_out_is_not() {
        let facts = facts();
        let arbor = [Fitted::of(&facts, &head("Arbor MH1", &[])).expect("known")];
        assert!(Fitted::of(&facts, &head("Death Ray", &[])).is_none());
        assert_eq!(takes(ROCK, &[], None, false), None);
        assert_eq!(takes(Deposit { mass: 0.0, ..ROCK }, &arbor, None, false), None);
        // Nothing gets through.
        let solid = Deposit {
            resistance: 100.0,
            ..ROCK
        };
        let takes = takes(solid, &arbor, None, false).expect("a sum");
        assert_eq!((takes.verdict(), takes.percent()), (Verdict::No, 9999));
    }

    /// A rock on Nyx I on 2026-12-31: with all of the laser on it the charge didn't move at all.
    #[test]
    fn a_rock_of_nyx_takes_far_more_for_its_mass() {
        let facts = facts();
        let pitman = [Fitted::of(&facts, &head("Pitman", &["Focus III", "Rieger-C3"])).expect("known")];
        let gold = |mass, nyx| Deposit {
            mass,
            resistance: 42.0,
            per_kg: facts.rocks[facts.rock_of("Gold").expect("a rock")]
                .kind(nyx)
                .per_kg,
        };
        // 3900 × 0.95 × 1.25 × (1 − 0.42 × 1.25) = 2200 get in, and 3122 × 1.45 = 4527 are needed.
        let there = takes(gold(3122.0, true), &pitman, None, false).expect("a sum");
        assert_eq!((there.percent(), there.verdict()), (206, Verdict::No));
        assert_eq!(way(gold(3122.0, true), &pitman, &facts), None);
        // The same mass anywhere else takes 624.
        let elsewhere = takes(gold(3122.0, false), &pitman, None, false).expect("a sum");
        assert_eq!((elsewhere.percent(), elsewhere.verdict()), (29, Verdict::Yes));
        // What it could be instead.
        let most = heaviest(gold(3122.0, true), &there);
        assert!((most - 1517.0).abs() < 1e-9, "{most}");
        let that = takes(gold(most, true), &pitman, None, false).expect("a sum");
        assert_eq!((that.percent(), that.verdict()), (100, Verdict::Yes));
    }

    #[test]
    fn the_hud_has_the_laser_in_its_numbers() {
        // A rock seen in a Golem on 2026-12-31: 42 % and 121.57 from 61 m, 53 % (+24 %) and
        // 164.12 (+34 %) from 13 m.
        let facts = facts();
        let pitman = [Fitted::of(&facts, &head("Pitman", &["Focus III", "Rieger-C3"])).expect("known")];
        let resistance = own(53.0, 24.0, &pitman, |e| e.resistance);
        assert!((resistance - 42.4).abs() < 1e-9, "{resistance}");
        let instability = own(164.12, 34.0, &pitman, |e| e.instability);
        assert!((instability - 121.57).abs() < 0.001, "{instability}");
        assert!((own(164.12, 35.0, &pitman, |e| e.instability) - 121.57).abs() < 0.001);
        // Another laser than the one set here: what the HUD says is all there is.
        assert!((own(35.0, -30.0, &pitman, |e| e.resistance) - 50.0).abs() < 1e-9);
        assert!((own(62.0, 24.0, &[], |e| e.resistance) - 50.0).abs() < 1e-9);
        assert!((own(62.0, -100.0, &[], |e| e.resistance) - 62.0).abs() < 1e-9);
    }

    #[test]
    fn gadgets_are_told_apart_in_words() {
        let facts = facts();
        let words: Vec<_> = facts
            .gadgets
            .iter()
            .map(|g| (g.name.as_str(), in_words(&g.effects)))
            .collect();
        let of = |name| words.iter().find(|w| w.0 == name).map(|w| w.1.as_str());
        assert_eq!(of("Sabir"), Some("EASIER, WILDER"));
        assert_eq!(of("OptiMax"), Some("EASIER, NARROWER"));
        assert_eq!(of("Waveshift"), Some("CALMER, WIDER"));
        assert_eq!(of("BoreMax"), Some("HARDER, CALMER"));
        let arbor = [Fitted::of(&facts, &head("Arbor MH1", &[])).expect("known")];
        assert!((instability(200.0, &arbor, None) - 130.0).abs() < 1e-9);
    }
}

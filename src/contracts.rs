//! The game's missions, from the same file as [`crate::facts`]: who gives them, what they ask for
//! and which blueprints they can give. The game itself tells only of the contract the player tracks,
//! by its title and giver, so [`find`] looks up which of these that is.

use serde_json::Value;

use crate::facts::{Amount, list, string, text_of, whole};
use crate::tiles::thousands;

/// Something a mission asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub name: String,
    pub amount: Option<Amount>,
}

impl Want {
    /// `8 SCU` or `× 20`.
    pub fn much(&self) -> String {
        match self.amount {
            Some(Amount::Scu(_)) => format!("{} SCU", self.amount.map(Amount::text).unwrap_or_default()),
            Some(Amount::Pieces(n)) => format!("× {n:.0}"),
            None => String::new(),
        }
    }

    /// The name that a recipe and a rock have for it: `Jaclium` for `Jaclium (Ore)`.
    pub fn ore(&self) -> &str {
        let name = self.name.strip_prefix("Raw ").unwrap_or(&self.name);
        name.strip_suffix(" (Ore)").unwrap_or(name)
    }
}

/// The pools a mission gives from, where that depends on the place or the job.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// `NYX`, `NEAR ORBITUARY`. Empty if there is only this one.
    pub name: String,
    pub pools: Vec<usize>,
}

/// Blueprints of which a mission gives one.
#[derive(Clone, Debug, PartialEq)]
pub struct Pool {
    /// How likely it gives one at all, from 0 to 1.
    pub chance: f64,
    /// Their places among the blueprints.
    pub prints: Vec<usize>,
}

/// The game's own contracts that are this mission, and what is the same for them.
#[derive(Clone, Debug, PartialEq)]
struct Contracts {
    choice: Option<usize>,
    order: Option<usize>,
    /// The first eight characters of each one's id, with spaces between.
    ids: String,
}

/// A mission as the mobiGlas lists it. The same one in several places is one.
#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub title: String,
    /// Its titles, with what the game fills in between braces: `Wanted: {a target}`.
    titles: Vec<String>,
    /// Those as they are compared: with the braces and without.
    compared: Vec<(String, String)>,
    pub giver: String,
    /// The least standing with the giver, by name and in points.
    pub rank: String,
    pub rep: u32,
    /// What the rank is for: `Hauling`. Empty where the giver has only the one kind of ranks, or for the usual.
    pub ladder: String,
    pub kind: String,
    pub systems: Vec<String>,
    /// How long it takes, by the game's own estimate. This and the next are from the least to the most.
    pub minutes: Option<(u32, u32)>,
    pub foes: Option<(u32, u32)>,
    /// The standing it earns.
    pub gains: Option<(u32, u32)>,
    /// The pay, for the few that have a fixed one.
    pub pays: Option<(u32, u32)>,
    pub scrip: Option<(String, (u32, u32))>,
    pub illegal: bool,
    pub once: bool,
    /// Empty for one that gives no blueprint.
    pub choices: Vec<Choice>,
    /// What it asks for: one of these.
    pub orders: Vec<Vec<Want>>,
    contracts: Vec<Contracts>,
    /// All the blueprints it can give, each once.
    pub prints: Vec<usize>,
}

/// `72` or `12–89`.
pub fn span((least, most): (u32, u32)) -> String {
    let number = |n: u32| thousands(i64::from(n));
    if least == most {
        number(least)
    } else {
        format!("{}–{}", number(least), number(most))
    }
}

impl Mission {
    /// What it asks for with a choice of its pools: one of these.
    pub fn orders_of(&self, choice: Option<usize>) -> Vec<&[Want]> {
        let mut orders: Vec<usize> = self
            .contracts
            .iter()
            .filter(|c| choice.is_none() || c.choice == choice)
            .filter_map(|c| c.order)
            .collect();
        orders.sort_unstable();
        orders.dedup();
        orders.into_iter().map(|o| self.orders[o].as_slice()).collect()
    }

    /// Its other titles.
    pub fn others(&self) -> impl Iterator<Item = String> + '_ {
        self.titles.iter().skip(1).map(|t| shown(t))
    }

    /// How well a title from the game fits: 0 not at all, and more the more of it is this mission's own.
    fn fits(&self, title: &str) -> usize {
        let one = |(own, whole): &(String, String)| {
            if whole == title {
                return title.len() * 2 + 1;
            }
            let parts: Vec<&str> = own
                .split('{')
                .flat_map(|p| p.split_once('}').map_or(vec![p], |(_, p)| vec![p]))
                .collect();
            let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
                return 0;
            };
            let letters: usize = parts.iter().map(|p| p.trim().len()).sum();
            if parts.len() < 2 || letters < 4 {
                return 0;
            }
            let Some(mut rest) = title.strip_prefix(first).and_then(|t| t.strip_suffix(last)) else {
                return 0;
            };
            for part in &parts[1..parts.len() - 1] {
                match rest.split_once(part) {
                    Some((_, after)) => rest = after,
                    None => return 0,
                }
            }
            letters
        };
        self.compared.iter().map(one).max().unwrap_or(0)
    }
}

/// A title without the braces.
fn shown(title: &str) -> String {
    let title = title.replace(['{', '}'], "");
    let mut letters = title.chars();
    let first = letters.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + letters.as_str()
}

/// A text as it is compared: no matter the case, the spaces and the kind of quotes and dashes.
fn same(text: &str) -> String {
    let text = text
        .to_lowercase()
        .replace(['’', '‘'], "'")
        .replace(['–', '—'], "-");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which mission the player tracks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The one it is, or those it can be.
    pub missions: Vec<usize>,
    /// What is known of the first of them, if the game told the contract itself.
    pub choice: Option<usize>,
    pub order: Option<usize>,
}

/// Looks up a contract by the game's id for it, or by its title and giver. `None` if the file has none such.
pub fn find(missions: &[Mission], id: &str, title: &str, giver: &str) -> Option<Found> {
    let (title, giver) = (same(title), same(giver));
    let begins = id.get(..8).filter(|_| id.len() == 36).map(str::to_lowercase);
    if let Some(begins) = begins {
        let of = |m: &Mission| {
            m.contracts
                .iter()
                .position(|c| c.ids.split(' ').any(|i| i == begins))
        };
        // Two contracts may begin alike. The title then says which it is.
        let best = missions
            .iter()
            .enumerate()
            .filter_map(|(i, m)| Some((i, of(m)?)))
            .max_by_key(|(i, _)| missions[*i].fits(&title));
        if let Some((i, contract)) = best {
            let contract = &missions[i].contracts[contract];
            return Some(Found {
                missions: vec![i],
                choice: contract.choice,
                order: contract.order,
            });
        }
    }
    let fits = |m: &Mission| {
        let fit = m.fits(&title);
        if fit == 0 {
            return None;
        }
        let whole = fit > title.len() * 2;
        let known = !giver.is_empty() && !m.giver.is_empty();
        let giver = same(&m.giver) == giver;
        // A title that the game filled in is only sure together with its giver.
        (whole || giver || !known).then_some((giver, fit))
    };
    let all: Vec<_> = missions
        .iter()
        .enumerate()
        .filter_map(|(i, m)| Some((fits(m)?, i)))
        .collect();
    let best = all.iter().map(|(fit, _)| *fit).max()?;
    let missions = all.into_iter().filter(|(fit, _)| *fit == best).map(|(_, i)| i);
    Some(Found {
        missions: missions.collect(),
        ..Found::default()
    })
}

fn range(value: &Value, key: &str) -> Option<(u32, u32)> {
    let value = value.get(key)?;
    Some((whole(value.get(0)?)?, whole(value.get(1)?)?))
}

fn index(value: &Value) -> Option<usize> {
    whole(value).map(|n| n as usize)
}

/// `value[key]` as a list. Empty if it isn't there, `None` if one entry isn't as expected.
fn maybe<T>(value: &Value, key: &str, each: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
    if value.get(key).is_none() {
        return Some(Vec::new());
    }
    list(value, key, each)
}

pub fn pool(value: &Value) -> Option<Pool> {
    let all = value.as_array()?;
    Some(Pool {
        chance: all.first()?.as_f64()?,
        prints: all[1..].iter().map(index).collect::<Option<_>>()?,
    })
}

/// A mission of the file. `pools` are the file's.
pub fn mission(value: &Value, pools: &[Pool]) -> Option<Mission> {
    let flag = |key| value.get(key).and_then(Value::as_bool).unwrap_or_default();
    let mut titles = vec![text_of(value, "title")?];
    titles.extend(maybe(value, "also", string)?);
    let choices = maybe(value, "choices", |c| {
        Some(Choice {
            name: string(c.get(0)?)?,
            pools: c.get(1)?.as_array()?.iter().map(index).collect::<Option<_>>()?,
        })
    })?;
    let mut prints = Vec::new();
    for pool in choices.iter().flat_map(|c| &c.pools) {
        prints.extend(&pools.get(*pool)?.prints);
    }
    prints.sort_unstable();
    prints.dedup();
    let orders = maybe(value, "orders", |order| {
        let want = |w: &Value| {
            let scu = w.get(1)?.as_f64().map(Amount::Scu);
            Some(Want {
                name: string(w.get(0)?)?,
                amount: scu.or(w.get(2)?.as_f64().map(Amount::Pieces)),
            })
        };
        order.as_array()?.iter().map(want).collect::<Option<Vec<_>>>()
    })?;
    let contracts = list(value, "contracts", |c| {
        let known = |i: usize, count: usize| match c.get(i)? {
            Value::Null => Some(None),
            other => index(other).filter(|n| *n < count).map(Some),
        };
        Some(Contracts {
            choice: known(0, choices.len())?,
            order: known(1, orders.len())?,
            ids: string(c.get(2)?)?,
        })
    })?;
    Some(Mission {
        title: shown(&titles[0]),
        compared: titles.iter().map(|t| (same(t), same(&shown(t)))).collect(),
        titles,
        giver: text_of(value, "giver")?,
        rank: text_of(value, "rank")?,
        rep: value.get("rep").and_then(whole).unwrap_or(0),
        ladder: value.get("ladder").and_then(string).unwrap_or_default(),
        kind: text_of(value, "kind")?,
        systems: list(value, "systems", string)?,
        minutes: range(value, "minutes"),
        foes: range(value, "foes"),
        gains: range(value, "gains"),
        pays: range(value, "pays"),
        scrip: value
            .get("scrip")
            .and_then(|s| Some((string(s.get(0)?)?, (whole(s.get(1)?)?, whole(s.get(2)?)?)))),
        illegal: flag("illegal"),
        once: flag("once"),
        choices,
        orders,
        contracts,
        prints,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::tests::facts;

    /// A contract of the data: 8 SCU of Agricium for Shubin, in Nyx.
    const AGRICIUM: &str = "6071e7e0-2413-45d4-bc66-43e871ab7376";

    #[test]
    fn the_file_has_the_missions_with_blueprints_first() {
        let facts = facts();
        let with = facts.missions.iter().take_while(|m| !m.prints.is_empty()).count();
        assert!(with > 300, "{with}");
        assert!(facts.missions.len() - with > 1000);
        for mission in &facts.missions[with..] {
            assert!(
                mission.prints.is_empty() && mission.choices.is_empty(),
                "{}",
                mission.title
            );
        }
        for (i, mission) in facts.missions.iter().enumerate() {
            assert!(!mission.title.is_empty() && !mission.title.contains(['{', '}', '~']));
            // Where there are several, each has a name of its own.
            let mut names: Vec<_> = mission.choices.iter().map(|c| c.name.as_str()).collect();
            assert!(names.len() < 2 || !names.contains(&""), "{}", mission.title);
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), mission.choices.len(), "{}", mission.title);
            // What a blueprint says of the missions that give it is the same the other way round.
            for print in &mission.prints {
                assert!(facts.blueprints[*print].from.iter().any(|s| s.mission == i));
            }
        }
        assert!(facts.pools.iter().all(|p| !p.prints.is_empty() && p.chance > 0.0));
    }

    #[test]
    fn the_contract_itself_says_which_order_and_which_pools() {
        let facts = facts();
        // Whatever the game calls it.
        let found = find(&facts.missions, AGRICIUM, "", "").expect("in the file");
        let [mission] = found.missions[..] else {
            panic!("one mission, not {:?}", found.missions);
        };
        let mission = &facts.missions[mission];
        assert_eq!(mission.title, "Lrg. Purchase Order: Ship Mined Ore");
        assert_eq!(
            (mission.giver.as_str(), mission.rep),
            ("Shubin Interstellar", 1650)
        );
        let order = &mission.orders[found.order.expect("an order")];
        assert_eq!(
            (order[0].ore(), order[0].much()),
            ("Agricium", "8 SCU".to_owned())
        );
        assert_eq!(order.len(), 1);
        assert!(
            mission.choices[found.choice.expect("its pools")]
                .name
                .contains("NYX")
        );
    }

    #[test]
    fn a_title_and_a_giver_say_which_mission_it_is() {
        let facts = facts();
        let find = |title: &str, giver: &str| {
            let found = find(&facts.missions, "some-id", title, giver)?;
            assert!(found.choice.is_none() && found.order.is_none());
            Some(
                found
                    .missions
                    .iter()
                    .map(|m| &facts.missions[*m])
                    .collect::<Vec<_>>(),
            )
        };
        let vip = find("VIP Client  needs protection", "Eckhart Security").expect("in the file");
        assert_eq!(vip.len(), 1);
        assert_eq!(vip[0].rank, "Sr. Contractor");
        // What the game fills in may be anything.
        let wanted = find("Wanted: Some Body", "Headhunters").expect("in the file");
        assert!(
            wanted
                .iter()
                .all(|m| m.title == "Wanted: a target" && m.giver == "Headhunters")
        );
        assert!(find("Wanted: Some Body", "Nobody Known").is_none());
        // The same title at two ranks: it can be either.
        let ore = find("Lrg. Purchase Order: Ship Mined Ore", "Shubin Interstellar").expect("in the file");
        assert_eq!(ore.len(), 2);
        assert!(find("Medical supplies for Dustfall", "Harbor Logistics").is_none());
        assert!(find("", "").is_none());
    }

    #[test]
    fn every_title_finds_its_own_mission() {
        let facts = facts();
        for (i, mission) in facts.missions.iter().enumerate() {
            let found = find(&facts.missions, "", &mission.title, &mission.giver).expect("itself");
            assert!(
                found.missions.contains(&i),
                "{} by {}",
                mission.title,
                mission.giver
            );
        }
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!(span((72, 72)), "72");
        assert_eq!(span((950, 1650)), "950–1,650");
        let want = |name: &str, amount| Want {
            name: name.to_owned(),
            amount,
        };
        assert_eq!(want("Jaclium (Ore)", Some(Amount::Pieces(20.0))).ore(), "Jaclium");
        assert_eq!(want("Raw Silicon", None).ore(), "Silicon");
        assert_eq!(want("Iron", Some(Amount::Pieces(20.0))).much(), "× 20");
        assert_eq!(want("Iron", None).much(), "");
    }
}

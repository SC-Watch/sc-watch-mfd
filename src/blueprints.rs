//! The BLUEPRINTS page: every blueprint in the game, the missions that give it, what it is made
//! of and what better ore makes of it. One that the player hunts puts its ores on the MINING page.
//!
//! What the player has comes from the game's log ([`crate::received`]) and from their finger.

use std::collections::BTreeSet;

use eframe::egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, vec2,
};
use sc_telemetry_proto::v1::TelemetryStreamResponse;

use crate::cstone::plain;
use crate::facts::{Amount, Blueprint, By, Facts, Source, duration, scu};
use crate::missions::{Marks, cells};
use crate::panel::{
    AMBER_FILL, Counts, LETTERS, Look, Pad, Sure, Typed, bare, card, cell, columns, key, page_size, put,
    row_key, rows, search, star, take, tick,
};
use crate::read;
use crate::stash::{Known, Stash};
use crate::theme::{AMBER, BG, BRIGHT, CYAN, DIM, FAINT, LINE, MUTED, ON, ROW, STRIP, TEAL, mono, sans};
use crate::tiles::{heading, thousands};
use crate::widgets::{paragraph, pips_of};

/// The page's height where the window leaves it less: then it scrolls.
const LEAST: f32 = 400.0;
/// Narrower than this, the missions go under what the blueprint takes.
const NARROW: f32 = 760.0;
const GAP: f32 = 12.0;

pub struct View<'a> {
    pub frame: &'a TelemetryStreamResponse,
    pub facts: &'a Facts,
    /// Whether any shop sells what has this id, as far as that is known.
    pub sold: &'a dyn Fn(&str) -> Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Tab {
    #[default]
    Hunt,
    All,
    Mine,
}

/// The kinds of blueprint that one key shows.
struct Group {
    label: &'static str,
    kinds: &'static [&'static str],
}

const GROUPS: [Group; 7] = [
    Group {
        label: "ALL",
        kinds: &[],
    },
    Group {
        label: "SHIP GUNS",
        kinds: &["SHIP GUN"],
    },
    Group {
        label: "SHIP PARTS",
        kinds: &["SHIELD", "COOLER", "POWER PLANT", "QUANTUM DRIVE", "RADAR"],
    },
    Group {
        label: "MINING",
        kinds: &["MINING LASER", "MINING GADGET", "MINING MODULE", "ORE POD"],
    },
    Group {
        label: "HAND GUNS",
        kinds: &["HAND GUN", "ATTACHMENT"],
    },
    Group {
        label: "ARMOUR",
        kinds: &[
            "HELMET",
            "TORSO ARMOUR",
            "ARM ARMOUR",
            "LEG ARMOUR",
            "BACKPACK",
            "UNDERSUIT",
        ],
    },
    Group {
        label: "OTHER",
        kinds: &[
            "SALVAGE HEAD",
            "SALVAGE MODULE",
            "TRACTOR BEAM",
            "DOCKING COLLAR",
            "OTHER",
        ],
    },
];

/// The group whose blueprints have a grade, and a row of keys of their own.
const PARTS: usize = 2;
/// The names of its kinds, in their order: on a key, and over the list.
const PART_NAMES: [(&str, &str); 5] = [
    ("SHIELD", "SHIELDS"),
    ("COOLER", "COOLERS"),
    ("POWER", "POWER PLANTS"),
    ("QUANTUM", "QUANTUM DRIVES"),
    ("RADAR", "RADARS"),
];
const GRADES: [char; 4] = ['A', 'B', 'C', 'D'];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Order {
    #[default]
    Grade,
    Size,
    Name,
}

/// What the player picked of the parts of ships.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct Parts {
    /// A kind's place in its group, or all of them.
    kind: Option<usize>,
    /// None of them is all of them.
    grades: [bool; GRADES.len()],
    size: Option<u32>,
    order: Order,
}

/// What the keys for the parts of ships would find.
#[derive(Debug, Default, PartialEq, Eq)]
struct Found {
    kinds: [usize; PART_NAMES.len()],
    grades: [usize; GRADES.len()],
    sizes: BTreeSet<u32>,
    /// All of the kind picked, whatever their grade and size.
    of: usize,
}

impl Parts {
    /// Leaves those that the player picked in the list, and puts them in order.
    fn sift(&self, list: &mut Vec<&Blueprint>) -> Found {
        let kind_of = |b: &Blueprint| {
            let kinds = GROUPS[PARTS].kinds;
            kinds.iter().position(|k| *k == b.kind).unwrap_or_default()
        };
        // Those without one of the four come last.
        let grade_of = |b: &Blueprint| GRADES.iter().position(|g| Some(*g) == b.grade());
        let all_grades = !self.grades.contains(&true);
        let mut found = Found::default();
        list.retain(|b| {
            let kind = self.kind.is_none_or(|k| k == kind_of(b));
            let grade = all_grades || grade_of(b).is_some_and(|g| self.grades[g]);
            let size = self.size.is_none_or(|s| Some(s) == b.size);
            found.of += usize::from(kind);
            found.kinds[kind_of(b)] += usize::from(grade && size);
            if let Some(g) = grade_of(b) {
                found.grades[g] += usize::from(kind && size);
            }
            found.sizes.extend(b.size.filter(|_| kind && grade));
            kind && grade && size
        });
        // They are in the order of their names already, which stays where the rest is the same.
        let last = GRADES.len();
        match self.order {
            Order::Grade => list.sort_by_key(|b| (grade_of(b).unwrap_or(last), kind_of(b), b.size)),
            Order::Size => list.sort_by_key(|b| (b.size, kind_of(b), grade_of(b).unwrap_or(last))),
            Order::Name => {}
        }
        found
    }

    /// The size after this one, and after the last all of them.
    fn next_size(&self, found: &Found) -> Option<u32> {
        let larger = |s: &&u32| self.size.is_none_or(|now| **s > now);
        found.sizes.iter().find(larger).copied()
    }

    /// The row of keys. Returns whether one was pressed.
    fn keys(&mut self, ui: &Ui, rect: Rect, found: &Found) -> bool {
        let was = *self;
        let [kinds, mut grades, size, order] = columns(rect, 10.0, [4.6, 2.3, 1.15, 1.9]);
        for (i, (label, _)) in PART_NAMES.iter().enumerate() {
            let look = match (self.kind == Some(i), found.kinds[i]) {
                (true, _) => Look::Chosen,
                (false, 0) => Look::Dead,
                _ => Look::Plain,
            };
            let count = found.kinds[i].to_string();
            let area = cell(kinds, 5.0, PART_NAMES.len(), i);
            if key(ui, area, ("part", i), label, &count, look) {
                self.kind = (self.kind != Some(i)).then_some(i);
            }
        }
        if rect.width() > NARROW {
            let at = grades.left_center();
            let painter = ui.painter_at(grades);
            let label = put(
                &painter,
                at,
                Align2::LEFT_CENTER,
                "GRADE",
                sans(11.0),
                MUTED,
                60.0,
            );
            grades = grades.with_min_x(label.right() + 7.0);
        }
        for (i, letter) in GRADES.iter().enumerate() {
            let look = match (self.grades[i], found.grades[i]) {
                (true, _) => Look::Chosen,
                (false, 0) => Look::Dead,
                _ => Look::Plain,
            };
            let area = cell(grades, 5.0, GRADES.len(), i);
            if key(ui, area, ("grade", i), &letter.to_string(), "", look) {
                self.grades[i] = !self.grades[i];
            }
        }
        let (label, look) = match self.size {
            Some(size) => (format!("SIZE {size}"), Look::Chosen),
            None => ("ALL SIZES".to_owned(), Look::Plain),
        };
        if key(ui, size, "size", &label, "TOUCH TO STEP", look) {
            self.size = self.next_size(found);
        }
        let (label, word, next) = match self.order {
            Order::Grade => ("BEST GRADE FIRST", "OR BY SIZE, OR BY NAME", Order::Size),
            Order::Size => ("SMALLEST FIRST", "OR BY NAME, OR BY GRADE", Order::Name),
            Order::Name => ("BY NAME", "OR BY GRADE, OR BY SIZE", Order::Grade),
        };
        if key(ui, order, "order", label, word, Look::Opens) {
            self.order = next;
        }
        *self != was
    }
}

/// A grade's letter in a box, the brighter the better. `right` is the middle of its right edge.
pub fn badge(painter: &Painter, right: Pos2, grade: char) -> Rect {
    let area = Align2::RIGHT_CENTER.anchor_size(right, vec2(20.0, 20.0));
    let (fill, edge, colour) = match grade {
        'A' => (CYAN, CYAN, BG),
        'B' => (ROW, CYAN, CYAN),
        'C' => (ROW, MUTED, MUTED),
        _ => (ROW, FAINT, DIM),
    };
    card(painter, area, fill, edge);
    let at = area.center();
    painter.text(at, Align2::CENTER_CENTER, grade, sans(13.0), colour);
    area
}

/// Another page that the player wants to see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The shops of a thing.
    Shops { id: String, name: String },
    /// A mission, by its place in the facts, that gives a blueprint.
    Mission { mission: usize, blueprint: String },
}

pub struct Blueprints {
    tab: Tab,
    group: usize,
    parts: Parts,
    /// Only those that a mission gives.
    missions: bool,
    search: String,
    /// The letters are up.
    typing: bool,
    chosen: Option<String>,
    /// The quality that the player looks at, of 1000.
    quality: f64,
    pad: Option<(String, Pad)>,
    sure: Sure,
    /// The player is on Nyx I, where the ores have other scan numbers.
    on_nyx: bool,
}

impl Default for Blueprints {
    fn default() -> Self {
        Self {
            tab: Tab::Hunt,
            group: 0,
            parts: Parts::default(),
            missions: false,
            search: String::new(),
            typing: false,
            chosen: None,
            quality: 1000.0,
            pad: None,
            sure: Sure::default(),
            on_nyx: false,
        }
    }
}

/// A blueprint's materials, each once, with how much there is of it in the store.
fn materials(blueprint: &Blueprint, stash: &Stash) -> Vec<(String, Amount, f64)> {
    let mut all: Vec<(String, Amount, f64)> = Vec::new();
    for need in &blueprint.needs {
        match all.iter_mut().find(|m| m.0 == need.material) {
            Some(m) => m.1 = m.1.with(m.1.number() + need.amount.number()),
            None => all.push((need.material.clone(), need.amount, stash.stored(&need.material))),
        }
    }
    all
}

fn enough(material: &(String, Amount, f64)) -> bool {
    material.2 + 1e-6 >= material.1.number()
}

/// How to find a material where the player is: `SCAN 4,270`, `MINED ON FOOT`.
fn found_as(facts: &Facts, material: &str, on_nyx: bool) -> String {
    match facts.rock_of(material).map(|r| &facts.rocks[r]) {
        Some(rock) => match rock.by {
            By::Ship => format!("SCAN {}", thousands(i64::from(rock.kind(on_nyx).signal))),
            By::Vehicle => "ROC OR ATLS GEO".to_owned(),
            By::Hand => "MINED ON FOOT".to_owned(),
        },
        None => String::new(),
    }
}

/// The missions that give a blueprint, the likeliest in the player's system first.
pub fn sources<'a>(blueprint: &'a Blueprint, facts: &Facts, system: &str) -> Vec<&'a Source> {
    let mut all: Vec<_> = blueprint.from.iter().collect();
    let elsewhere = |s: &Source| {
        let systems = &facts.missions[s.mission].systems;
        !systems.iter().any(|x| x.eq_ignore_ascii_case(system))
    };
    all.sort_by(|a, b| {
        let one = |s: &Source| s.chance / f64::from(s.of.max(1));
        elsewhere(a)
            .cmp(&elsewhere(b))
            .then(one(b).total_cmp(&one(a)))
            .then(a.mission.cmp(&b.mission))
    });
    all
}

/// `+4.5%` or `−1`.
fn signed(value: f64, percent: bool) -> String {
    let text = scu(value.abs());
    let sign = match text.as_str() {
        "0" => "±",
        _ if value < 0.0 => "−",
        _ => "+",
    };
    format!("{sign}{text}{}", if percent { "%" } else { "" })
}

impl Blueprints {
    /// Whether the player is typing, so that no key picks a page.
    pub fn typing(&self) -> bool {
        self.typing || self.pad.is_some()
    }

    /// Puts away what the player was typing.
    pub fn leave(&mut self) {
        self.typing = false;
        self.pad = None;
    }

    /// Draws the page. Returns the other page that the player wants to see.
    pub fn page(&mut self, ui: &mut Ui, view: &View<'_>, stash: &mut Stash) -> Option<Ask> {
        let mut wanted = None;
        self.on_nyx = read::on_nyx(view.frame).unwrap_or(self.on_nyx);
        ScrollArea::vertical()
            .id_salt("blueprints")
            .auto_shrink(false)
            .show(ui, |ui| {
                let (mut rest, _) = ui.allocate_exact_size(page_size(ui, LEAST), Sense::hover());
                let top = take(&mut rest, 42.0, 8.0);
                self.tabs(ui, top, view.facts, stash);
                wanted = if self.tab == Tab::Hunt {
                    self.hunt(ui, rest, view, stash)
                } else {
                    self.list(ui, rest, view, stash)
                };
            });
        wanted
    }

    fn tabs(&mut self, ui: &Ui, rect: Rect, facts: &Facts, stash: &Stash) {
        let have = facts.blueprints.iter().filter(|b| stash.has(b).is_some()).count();
        let number = |n: usize| thousands(i64::try_from(n).unwrap_or_default());
        let hunted = match stash.hunts().len() {
            0 => "NOTHING YET".to_owned(),
            1 => "1 BLUEPRINT".to_owned(),
            n => format!("{n} BLUEPRINTS"),
        };
        let tabs = [
            (Tab::Hunt, "MY HUNT", hunted),
            (Tab::All, "ALL BLUEPRINTS", number(facts.blueprints.len())),
            (Tab::Mine, "WHAT I HAVE", number(have)),
        ];
        for (i, (tab, label, word)) in tabs.into_iter().enumerate() {
            let look = if tab == self.tab {
                Look::Chosen
            } else {
                Look::Plain
            };
            if key(ui, cell(rect, 6.0, 4, i), label, label, &word, look) {
                self.leave();
                self.tab = tab;
            }
        }
        let word = if self.search.is_empty() { "" } else { &self.search };
        let look = if self.typing { Look::Chosen } else { Look::Opens };
        if key(ui, cell(rect, 6.0, 4, 3), "search", "SEARCH", word, look) {
            self.typing = !self.typing;
            self.pad = None;
            if self.tab == Tab::Hunt {
                self.tab = Tab::All;
            }
        }
    }

    /// Shows a blueprint.
    pub fn open(&mut self, blueprint: &str) {
        self.tab = Tab::All;
        self.chosen = Some(blueprint.to_owned());
        self.leave();
    }

    // The hunt.

    fn hunt(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) -> Option<Ask> {
        let mut ask = None;
        let facts = view.facts;
        let [left, right] = columns(rect, GAP, [1.95, 1.0]);
        if let Some((material, mut pad)) = self.pad.take() {
            let body = heading(ui, left, "WHAT I HAVE OF IT", Some(("IN MY STORE, REFINED", DIM)));
            let body = body.with_max_x(body.left() + body.width().min(420.0));
            let typed = pad.draw(ui, body, "DONE");
            if typed != Typed::Nothing {
                stash.store(&material, pad.number().unwrap_or(0.0));
            }
            if typed != Typed::Done {
                self.pad = Some((material, pad));
            }
        } else {
            ask = self.cards(ui, left, view, stash);
        }

        let mut rest = heading(ui, right, "ALL I STILL NEED", Some(("TOUCH TO TYPE", DIM)));
        let add = rest.with_min_y(rest.bottom() - 44.0);
        rest = rest.with_max_y(add.top() - 6.0);
        if key(ui, add, "add", "ADD A BLUEPRINT", "", Look::Opens) {
            self.leave();
            self.tab = Tab::All;
        }
        let wanted = stash.wanted(facts);
        if wanted.is_empty() {
            let text = "The materials of what you hunt are added up here, and the ores among them are \
                        targets on the MINING page.";
            let text = paragraph(ui.painter(), text, sans(13.0), MUTED, rest.width(), 6);
            ui.painter().galley(rest.min, text, MUTED);
            return ask;
        }
        rows(ui, rest, "wanted", 46.0, wanted.len(), |ui, area, i| {
            let w = &wanted[i];
            let typed = self.pad.as_ref().is_some_and(|p| p.0 == w.material);
            if row_key(ui, area, &w.material, &w.material, typed.then_some(AMBER_FILL)) {
                let was = if w.have > 0.0 { scu(w.have) } else { String::new() };
                let (unit, counts) = match w.amount {
                    Amount::Scu(_) => ("SCU", Counts::Decimal(7)),
                    Amount::Pieces(_) => ("", Counts::Whole(4)),
                };
                let pad = Pad::new(w.material.to_uppercase(), unit, counts, &was);
                self.pad = Some((w.material.clone(), pad));
            }
            let painter = ui.painter_at(area);
            let area = area.shrink2(vec2(2.0, 0.0));
            let colour = if w.enough() { ON } else { AMBER };
            let y = area.top() + 13.0;
            let text = format!("{} / {}", scu(w.have), w.amount.text());
            let at = pos2(area.right(), y);
            let numbers = put(
                &painter,
                at,
                Align2::RIGHT_CENTER,
                &text,
                mono(14.0),
                colour,
                110.0,
            );
            let room = numbers.left() - area.left() - 8.0;
            let name = put(
                &painter,
                pos2(area.left(), y),
                Align2::LEFT_CENTER,
                &w.material,
                sans(14.0),
                BRIGHT,
                room,
            );
            let raw = stash.in_hold(&w.material);
            let hint = if raw > 0.0 && !w.enough() {
                format!("{} IN THE HOLD", scu(raw))
            } else {
                found_as(facts, &w.material, self.on_nyx)
            };
            let at = pos2(name.right() + 8.0, y + 1.0);
            let room = numbers.left() - at.x - 6.0;
            if room > 34.0 {
                put(&painter, at, Align2::LEFT_CENTER, &hint, sans(10.0), MUTED, room);
            }
            let track = Rect::from_min_max(pos2(area.left(), y + 13.0), pos2(area.right(), y + 21.0));
            pips_of(
                &painter,
                track,
                9.0,
                Some(w.have / w.amount.number().max(1e-9)),
                colour,
            );
        });
        ask
    }

    fn cards(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) -> Option<Ask> {
        let facts = view.facts;
        let body = heading(ui, rect, "MY HUNT", Some(("WHAT TO DO NEXT IS AMBER", DIM)));
        let hunts = stash.hunts().to_vec();
        if hunts.is_empty() {
            let text = "Nothing yet. Pick a blueprint under ALL BLUEPRINTS and touch HUNT IT. This page then \
                        says what to do next: the mission that gives it, the materials it takes, and when you \
                        can craft it.";
            let text = paragraph(ui.painter(), text, sans(14.0), MUTED, body.width(), 6);
            ui.painter().galley(body.min + vec2(0.0, 4.0), text, MUTED);
            return None;
        }
        let system = read::text(view.frame, "location_system");
        let mut ask = None;
        rows(ui, body, "hunts", 126.0, hunts.len(), |ui, area, i| {
            let area = area.with_max_y(area.bottom() - 7.0);
            let Some(blueprint) = facts.blueprint(&hunts[i]) else {
                self.gone(ui, area, &hunts[i], stash);
                return;
            };
            if let Some(mission) = self.card(ui, area, blueprint, facts, &system, stash) {
                ask = Some(Ask::Mission {
                    mission,
                    blueprint: blueprint.name.clone(),
                });
            }
        });
        ask
    }

    /// A hunt for something that the game has no more.
    fn gone(&mut self, ui: &Ui, rect: Rect, name: &str, stash: &mut Stash) {
        card(ui.painter(), rect, ROW, LINE);
        let inner = rect.shrink(12.0);
        put(
            ui.painter(),
            inner.min,
            Align2::LEFT_TOP,
            name,
            sans(16.0),
            BRIGHT,
            inner.width() * 0.7,
        );
        let text = "This version of the game has no blueprint of that name.";
        let at = inner.min + vec2(0.0, 26.0);
        put(
            ui.painter(),
            at,
            Align2::LEFT_TOP,
            text,
            sans(12.0),
            MUTED,
            inner.width() * 0.75,
        );
        let area = Rect::from_min_size(inner.right_top() - vec2(110.0, 0.0), vec2(110.0, 36.0));
        if key(ui, area, (name, "gone"), "LET IT GO", "", Look::Plain) {
            stash.toggle_hunt(name);
        }
    }

    /// What to do next for a blueprint. Returns its mission if the player wants to see that.
    fn card(
        &mut self,
        ui: &Ui,
        rect: Rect,
        blueprint: &Blueprint,
        facts: &Facts,
        system: &str,
        stash: &mut Stash,
    ) -> Option<usize> {
        let mut wanted = None;
        let painter = ui.painter_at(rect);
        card(&painter, rect, ROW, LINE);
        let has = stash.has(blueprint);
        let materials = materials(blueprint, stash);
        let there = materials.iter().filter(|m| enough(m)).count();
        let ready = there == materials.len();
        let inner = rect.shrink2(vec2(10.0, 7.0));
        let details = Rect::from_min_size(inner.right_top() - vec2(78.0, 0.0), vec2(78.0, 34.0));
        if key(
            ui,
            details,
            (&blueprint.name, "details"),
            "DETAILS",
            "",
            Look::Opens,
        ) {
            self.open(&blueprint.name);
        }
        let y = inner.top() + 13.0;
        star(&painter, pos2(inner.left() + 8.0, y), 8.0, AMBER, true);
        let left = inner.left() + 23.0;
        let room = details.left() - left - 8.0;
        let at = pos2(left, y);
        let name = put(
            &painter,
            at,
            Align2::LEFT_CENTER,
            &blueprint.name,
            sans(18.0),
            BRIGHT,
            room,
        );
        let at = pos2(name.right() + 9.0, y + 2.0);
        let room = details.left() - at.x - 8.0;
        if room > 60.0 {
            put(
                &painter,
                at,
                Align2::LEFT_CENTER,
                &blueprint.what(),
                sans(11.0),
                MUTED,
                room,
            );
        }

        let steps = Rect::from_min_max(pos2(inner.left(), inner.top() + 33.0), inner.right_bottom());
        let [first, second, third] = columns(steps, 10.0, [1.12, 1.12, 0.78]);
        let step = |rect: Rect, label: &str, title: &str, colour: Color32| {
            painter.rect_filled(rect.with_max_x(rect.left() + 2.0), 0, colour);
            let inner = rect.with_min_x(rect.left() + 9.0);
            put(
                &painter,
                inner.min,
                Align2::LEFT_TOP,
                label,
                sans(10.0),
                MUTED,
                inner.width(),
            );
            let at = inner.min + vec2(0.0, 12.0);
            put(
                &painter,
                at,
                Align2::LEFT_TOP,
                title,
                sans(15.0),
                colour,
                inner.width(),
            );
            inner.with_min_y(inner.top() + 33.0)
        };
        let lines = |rect: Rect, texts: &[String]| {
            let mut at = rect.min;
            for text in texts {
                put(
                    &painter,
                    at,
                    Align2::LEFT_TOP,
                    text,
                    sans(11.5),
                    BRIGHT,
                    rect.width(),
                );
                at.y += 14.0;
            }
        };

        let label = "1 · GET THE BLUEPRINT";
        if let Some(known) = has {
            let body = step(first, label, "YOU HAVE IT", ON);
            lines(body, &[how_known(known).to_owned()]);
        } else {
            let all = sources(blueprint, facts, system);
            let title = match all.first() {
                Some(_) => "RUN A MISSION",
                None if blueprint.event => "FROM AN EVENT",
                None => "NOT KNOWN HOW",
            };
            if let Some(source) = all.first() {
                let name = &facts.missions[source.mission].title;
                let area = first.expand2(vec2(0.0, 3.0));
                let response = bare(ui, area, (&blueprint.name, "mission"), name, Look::Plain);
                if response.clicked() {
                    wanted = Some(source.mission);
                }
                let at = pos2(first.right() - 9.0, first.top() + 21.0);
                let colour = if response.hovered() { BRIGHT } else { CYAN };
                put(&painter, at, Align2::RIGHT_CENTER, ">", sans(15.0), colour, 20.0);
            }
            let body = step(first, label, title, AMBER);
            if let Some(source) = all.first() {
                let mission = &facts.missions[source.mission];
                let who = [mission.giver.as_str(), mission.rank.as_str()];
                let who = who
                    .into_iter()
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                let mut odds = format!("1 of {} it can give", source.of);
                match all.len() - 1 {
                    0 => {}
                    1 => odds.push_str(" · 1 other"),
                    n => odds.push_str(&format!(" · {n} others")),
                }
                lines(body, &[mission.title.clone(), who, odds]);
            } else {
                let text = if blueprint.event {
                    "No mission gives it."
                } else {
                    "The data names no mission."
                };
                lines(body, &[text.to_owned()]);
            }
        }

        let (title, colour) = if ready {
            ("ALL THERE".to_owned(), ON)
        } else {
            // It is the next thing to do once the blueprint is there.
            let colour = if has.is_some() { AMBER } else { CYAN };
            (format!("{there} OF {}", materials.len()), colour)
        };
        let body = step(second, "2 · GET THE MATERIALS", &title, colour);
        let mut at = body.min;
        let mut sorted: Vec<_> = materials.iter().collect();
        sorted.sort_by_key(|m| enough(m));
        for material in sorted {
            let all = enough(material);
            let text = if all {
                format!("{} {}", material.0, material.1.text())
            } else {
                format!("{} {} of {}", material.0, scu(material.2), material.1.text())
            };
            let colour = if all { ON } else { AMBER };
            let width = body.width() - 14.0;
            let line = crate::widgets::fitted(&painter, &text, sans(11.5), colour, width);
            let whole = line.size().x + if all { 16.0 } else { 10.0 };
            if at.x > body.left() && at.x + whole > body.right() {
                at = pos2(body.left(), at.y + 14.0);
            }
            let end = at.x + line.size().x;
            painter.galley(at, line, colour);
            if all {
                tick(&painter, pos2(end + 7.0, at.y + 7.0), 6.0, ON);
            }
            at.x += whole + 4.0;
        }

        if ready && has.is_some() {
            let body = step(third, "3 · CRAFT IT", "READY", AMBER);
            let area = body.with_min_y(third.top() + 34.0);
            let word = duration(blueprint.seconds);
            let id = format!("crafted {}", blueprint.name);
            if self.sure.key(ui, area, &id, "CRAFTED", &word, Look::Wanted) {
                stash.crafted(blueprint);
            }
        } else {
            let body = step(third, "3 · CRAFT IT", &duration(blueprint.seconds), DIM);
            let text = match (has.is_some(), ready) {
                (true, _) => "after 2",
                (false, true) => "after 1",
                (false, false) => "after 1 and 2",
            };
            lines(body, &[text.to_owned()]);
        }
        wanted
    }

    // The list.

    fn shown<'a>(&self, facts: &'a Facts, stash: &Stash) -> (Vec<&'a Blueprint>, [usize; GROUPS.len()]) {
        let words: Vec<String> = self.search.split_whitespace().map(plain).collect();
        let mut counts = [0; GROUPS.len()];
        let list = facts.blueprints.iter().filter(|b| {
            if self.tab == Tab::Mine && stash.has(b).is_none() || self.missions && b.from.is_empty() {
                return false;
            }
            if !words.is_empty() {
                let name = plain(&b.name) + &plain(&b.kind);
                if !words.iter().all(|w| name.contains(w.as_str())) {
                    return false;
                }
            }
            let of = GROUPS.iter().position(|g| g.kinds.contains(&b.kind.as_str()));
            let of = of.unwrap_or(GROUPS.len() - 1);
            counts[0] += 1;
            counts[of] += 1;
            self.group == 0 || self.group == of
        });
        (list.collect(), counts)
    }

    fn list(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) -> Option<Ask> {
        let facts = view.facts;
        let mut rest = rect;
        let filters = take(&mut rest, 40.0, 7.0);
        let (mut list, counts) = self.shown(facts, stash);
        for (i, group) in GROUPS.iter().enumerate() {
            let area = cell(filters, 5.0, GROUPS.len() + 1, i);
            let look = match (i == self.group, counts[i]) {
                (true, _) => Look::Chosen,
                (false, 0) => Look::Dead,
                _ => Look::Plain,
            };
            let word = thousands(i64::try_from(counts[i]).unwrap_or_default());
            if key(ui, area, group.label, group.label, &word, look) {
                self.group = i;
                self.chosen = None;
            }
        }
        let area = cell(filters, 5.0, GROUPS.len() + 1, GROUPS.len());
        let (word, look) = if self.missions {
            ("ON", Look::Good)
        } else {
            ("OFF", Look::Plain)
        };
        if key(ui, area, "missions", "MISSIONS ONLY", word, look) {
            self.missions = !self.missions;
            self.chosen = None;
        }
        let mut of = None;
        if self.group == PARTS {
            let found = self.parts.sift(&mut list);
            let area = take(&mut rest, 34.0, 7.0);
            if self.parts.keys(ui, area, &found) {
                self.chosen = None;
                self.parts.sift(&mut list);
            }
            of = Some(found.of);
        }

        let narrow = rest.width() < NARROW;
        let shares = if narrow {
            [1.0, 1.35, 0.0]
        } else {
            [1.0, 1.12, 1.05]
        };
        let [left, mut middle, right] = if narrow {
            let [a, b] = columns(rest, GAP, [shares[0], shares[1]]);
            [a, b, b]
        } else {
            columns(rest, GAP, shares)
        };
        let chosen = self
            .chosen
            .as_deref()
            .and_then(|c| facts.blueprint(c))
            .or(list.first().copied());
        self.names(ui, left, &list, of, chosen, stash);
        if self.typing {
            self.keyboard(ui, middle.union(right), list.len());
            return None;
        }
        let Some(blueprint) = chosen else {
            let text = "Nothing here. Touch another key above, or clear the search.";
            let text = paragraph(ui.painter(), text, sans(14.0), MUTED, middle.width(), 4);
            ui.painter().galley(middle.min, text, MUTED);
            return None;
        };
        let system = read::text(view.frame, "location_system");
        let marks = Marks::of(facts, stash);
        let mission;
        let shops = if narrow {
            // One under the other, as there is no room beside.
            let missions = middle.with_min_y(middle.bottom() - (middle.height() * 0.32).max(100.0));
            middle = middle.with_max_y(missions.top() - 6.0);
            mission = missions_of(ui, missions, blueprint, facts, &system, &marks);
            self.item(ui, middle, blueprint, view, stash)
        } else {
            mission = missions_of(ui, right, blueprint, facts, &system, &marks);
            self.item(ui, middle, blueprint, view, stash)
        };
        if shops {
            return Some(Ask::Shops {
                id: blueprint.id.clone(),
                name: blueprint.name.clone(),
            });
        }
        mission.map(|mission| Ask::Mission {
            mission,
            blueprint: blueprint.name.clone(),
        })
    }

    fn names(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        list: &[&Blueprint],
        of: Option<usize>,
        chosen: Option<&Blueprint>,
        stash: &mut Stash,
    ) {
        let kind = self.parts.kind.filter(|_| self.group == PARTS);
        let title = match kind {
            _ if !self.search.is_empty() => "FOUND",
            Some(kind) => PART_NAMES[kind].1,
            None => GROUPS[self.group].label,
        };
        let note = match of {
            Some(of) => format!("{} OF {of}", list.len()),
            None => "GREEN: YOU HAVE IT".to_owned(),
        };
        let body = heading(ui, rect, title, Some((&note, DIM)));
        let filters = (self.group, self.parts, self.missions);
        let id = ("names", self.tab, filters, &self.search);
        let mut touched = None;
        rows(ui, body, id, 42.0, list.len(), |ui, area, i| {
            let blueprint = list[i];
            let is = chosen.is_some_and(|c| c.name == blueprint.name);
            let mark = area.with_min_x(area.right() - 44.0);
            let name = area.with_max_x(mark.left());
            // The star is a key of its own, over the row's.
            if row_key(ui, area, &blueprint.name, &blueprint.name, is.then_some(TEAL)) {
                touched = Some(blueprint.name.clone());
            }
            let hunted = stash.is_hunted(&blueprint.name);
            let star_id = ui.scope_id().with((&blueprint.name, "star"));
            if ui.interact(mark, star_id, Sense::click()).clicked() {
                stash.toggle_hunt(&blueprint.name);
                touched = Some(blueprint.name.clone());
            }
            let painter = ui.painter_at(area);
            let colour = if hunted { AMBER } else { MUTED };
            star(&painter, mark.center(), 8.0, colour, hunted);
            let y = area.center().y;
            let dot = if stash.has(blueprint).is_some() { ON } else { FAINT };
            painter.circle_filled(pos2(name.left() + 8.0, y - 7.0), 3.5, dot);
            let left = name.left() + 19.0;
            let mut right = name.right() - 2.0;
            if let Some(grade) = blueprint.grade() {
                right = badge(&painter, pos2(right, y), grade).left() - 6.0;
            }
            let room = right - left;
            let at = pos2(left, y + 2.0);
            put(
                &painter,
                at,
                Align2::LEFT_BOTTOM,
                &blueprint.name,
                sans(14.0),
                BRIGHT,
                room,
            );
            let tone = if is { BRIGHT } else { MUTED };
            // The heading says of what kind they are.
            let what = match kind {
                Some(_) => blueprint.build(),
                None => blueprint.what(),
            };
            put(&painter, at, Align2::LEFT_TOP, &what, sans(10.0), tone, room);
        });
        if let Some(name) = touched {
            self.chosen = Some(name);
            self.typing = false;
        }
    }

    fn keyboard(&mut self, ui: &mut Ui, rect: Rect, found: usize) {
        let note = match found {
            0 => "NOTHING FOUND".to_owned(),
            1 => "1 FOUND".to_owned(),
            n => format!("{} FOUND", thousands(i64::try_from(n).unwrap_or_default())),
        };
        let colour = if found == 0 { AMBER } else { ON };
        let rect = rect.with_max_y(rect.top() + rect.height().min(LETTERS * 1.3 + 81.0));
        match search(
            ui,
            rect,
            &mut self.search,
            "TYPE A PART OF ITS NAME",
            (&note, colour),
        ) {
            Typed::Nothing => {}
            // What is found may be of any kind.
            Typed::Changed => self.group = 0,
            Typed::Done => self.typing = false,
        }
    }

    /// What it takes and what it is good for. Returns whether the player wants to see its shops.
    fn item(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        blueprint: &Blueprint,
        view: &View<'_>,
        stash: &mut Stash,
    ) -> bool {
        let facts = view.facts;
        let title = blueprint.short().to_uppercase();
        let mut what = blueprint.what();
        if let Some(grade) = blueprint.grade() {
            what = format!("GRADE {grade} · {what}");
        }
        let mut rest = heading(ui, rect, &title, Some((&what, DIM)));
        let keys = take(&mut rest, 44.0, 7.0);
        let hunted = stash.is_hunted(&blueprint.name);
        let hunt = cell(keys, 6.0, 3, 0);
        let look = if hunted { Look::Wanted } else { Look::Opens };
        if bare(ui, hunt, "hunt", "HUNT IT", look).clicked() {
            stash.toggle_hunt(&blueprint.name);
        }
        let (label, colour) = if hunted {
            ("HUNTING", AMBER)
        } else {
            ("HUNT IT", CYAN)
        };
        let x = hunt.center().x - 36.0;
        star(ui.painter(), pos2(x, hunt.center().y), 8.0, colour, hunted);
        let at = pos2(x + 15.0, hunt.center().y);
        put(
            ui.painter(),
            at,
            Align2::LEFT_CENTER,
            label,
            sans(15.0),
            colour,
            hunt.width() * 0.6,
        );
        let has = stash.has(blueprint);
        let (word, look) = match has {
            Some(Known::Start) => ("FROM THE START", Look::Good),
            Some(Known::Log) => ("SEEN IN THE LOG", Look::Good),
            Some(Known::Told) => ("YOU SAID SO", Look::Good),
            None => ("NOT YET", Look::Plain),
        };
        if key(ui, cell(keys, 6.0, 3, 1), "have", "I HAVE IT", word, look) {
            stash.tell(blueprint, has.is_none());
        }
        let word = match (view.sold)(&blueprint.id) {
            Some(true) => "SOME SELL IT",
            Some(false) => "NONE SELLS IT",
            None => "WHO SELLS IT",
        };
        let shops = key(ui, cell(keys, 6.0, 3, 2), "shops", "SHOPS", word, Look::Opens);

        // Under the keys all scrolls, for the few that take much.
        ui.scope_builder(UiBuilder::new().max_rect(rest), |ui| {
            ScrollArea::vertical()
                .id_salt(("item", &blueprint.name))
                .auto_shrink(false)
                .show(ui, |ui| {
                    self.takes(ui, blueprint, facts, stash);
                    self.better(ui, blueprint, facts);
                });
        });
        shops
    }

    fn takes(&self, ui: &mut Ui, blueprint: &Blueprint, facts: &Facts, stash: &Stash) {
        const LINE_HIGH: f32 = 34.0;
        #[allow(clippy::cast_precision_loss)]
        let height = 27.0 + blueprint.needs.len() as f32 * LINE_HIGH;
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // A heading takes up room where it is drawn, so it goes into a part of its own.
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(area));
        let time = format!("CRAFTS IN {}", duration(blueprint.seconds));
        let mut rest = heading(ui, area, "WHAT IT TAKES", Some((&time, DIM)));
        let materials = materials(blueprint, stash);
        for need in &blueprint.needs {
            let line = take(&mut rest, LINE_HIGH, 0.0);
            let painter = ui.painter_at(line);
            painter.line_segment(
                [
                    line.left_bottom() - vec2(0.0, 0.5),
                    line.right_bottom() - vec2(0.0, 0.5),
                ],
                Stroke::new(1.0, FAINT),
            );
            let there = materials.iter().any(|m| m.0 == need.material && enough(m));
            let (word, colour) = if there {
                ("HAVE IT", ON)
            } else if stash.in_hold(&need.material) > 0.0 {
                ("IN THE HOLD", CYAN)
            } else {
                ("NEEDED", AMBER)
            };
            let y = line.center().y;
            let state = put(
                &painter,
                line.right_center(),
                Align2::RIGHT_CENTER,
                word,
                sans(11.0),
                colour,
                76.0,
            );
            let text = match need.amount {
                Amount::Scu(_) => format!("{} SCU", need.amount.text()),
                Amount::Pieces(_) => format!("{} PIECES", need.amount.text()),
            };
            let at = pos2(state.right() - 84.0, y);
            let amount = put(
                &painter,
                at,
                Align2::RIGHT_CENTER,
                &text,
                mono(13.5),
                BRIGHT,
                90.0,
            );
            let room = amount.left() - line.left() - 8.0;
            let at = pos2(line.left() + 2.0, y + 2.0);
            put(
                &painter,
                at,
                Align2::LEFT_BOTTOM,
                &need.material,
                sans(14.0),
                BRIGHT,
                room,
            );
            let mut words = vec![
                need.part.to_uppercase(),
                found_as(facts, &need.material, self.on_nyx),
            ];
            if need.quality > 0 {
                words.push(format!("QUALITY {} OR MORE", need.quality));
            }
            words.retain(|w| !w.is_empty());
            put(
                &painter,
                at,
                Align2::LEFT_TOP,
                &words.join(" · "),
                sans(9.5),
                MUTED,
                room,
            );
        }
    }

    /// What the quality of the ore does to the thing: slide to see.
    fn better(&mut self, ui: &mut Ui, blueprint: &Blueprint, facts: &Facts) {
        const LINE_HIGH: f32 = 18.0;
        let effects: Vec<_> = blueprint
            .needs
            .iter()
            .flat_map(|n| {
                n.effects
                    .iter()
                    .filter_map(move |e| Some((n, facts.effects.get(*e)?)))
            })
            .collect();
        if effects.is_empty() {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let height = 27.0 + 6.0 + 34.0 + 4.0 + effects.len() as f32 * LINE_HIGH;
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(area));
        let note = format!("QUALITY {:.0} OF 1000", self.quality);
        let mut rest = heading(
            ui,
            area.with_min_y(area.top() + 6.0),
            "WITH BETTER ORE",
            Some((&note, DIM)),
        );
        let slider = take(&mut rest, 34.0, 4.0);
        let response = ui.interact(slider, ui.scope_id().with("quality"), Sense::click_and_drag());
        let track = Rect::from_center_size(slider.center(), vec2(slider.width() - 24.0, 7.0));
        if let Some(at) = response.interact_pointer_pos() {
            let share = f64::from((at.x - track.left()) / track.width()).clamp(0.0, 1.0);
            // In steps of ten, which a finger can hit.
            self.quality = (share * 100.0).round() * 10.0;
        }
        let painter = ui.painter_at(area);
        #[allow(clippy::cast_possible_truncation)]
        let x = track.left() + track.width() * (self.quality / 1000.0) as f32;
        painter.rect_filled(track, CornerRadius::same(4), STRIP);
        painter.rect_filled(track.with_max_x(x), CornerRadius::same(4), CYAN);
        painter.circle_filled(pos2(x, track.center().y), 11.0, BRIGHT);
        for (need, effect) in effects {
            let line = take(&mut rest, LINE_HIGH, 0.0);
            let value = effect.at(self.quality);
            let text = signed(value, effect.percent);
            let colour = if text.starts_with('±') { MUTED } else { BRIGHT };
            let at = line.right_center();
            let number = put(
                &painter,
                at,
                Align2::RIGHT_CENTER,
                &text,
                mono(13.0),
                colour,
                80.0,
            );
            let at = line.left_center() + vec2(2.0, 0.0);
            let half = (number.left() - line.left()) * 0.6;
            let name = put(
                &painter,
                at,
                Align2::LEFT_CENTER,
                &effect.name,
                sans(13.0),
                BRIGHT,
                half,
            );
            let from = format!("FROM THE {}", need.material.to_uppercase());
            let at = pos2(name.right() + 8.0, line.center().y + 1.0);
            let room = number.left() - at.x - 8.0;
            put(&painter, at, Align2::LEFT_CENTER, &from, sans(9.5), MUTED, room);
        }
    }
}

fn how_known(known: Known) -> &'static str {
    match known {
        Known::Log => "Seen in the game's log",
        Known::Told => "You said so",
        Known::Start => "Everyone has it from the start",
    }
}

/// The missions that give a blueprint, a key for each. Returns the one touched.
fn missions_of(
    ui: &mut Ui,
    rect: Rect,
    blueprint: &Blueprint,
    facts: &Facts,
    system: &str,
    marks: &Marks,
) -> Option<usize> {
    let all = sources(blueprint, facts, system);
    let note = match all.len() {
        0 => "",
        1 => "TOUCH TO SEE ALL IT GIVES",
        _ => "TOUCH ONE TO SEE ALL IT GIVES",
    };
    let body = heading(ui, rect, "WHO GIVES IT", Some((note, DIM)));
    if all.is_empty() {
        let text = if blueprint.start {
            "Everyone has it from the start."
        } else if blueprint.event {
            "An event gives it, not a mission."
        } else {
            "The game's files name no mission that gives it. It may come from an event, or not be in the \
             game yet."
        };
        let text = paragraph(ui.painter(), text, sans(13.0), MUTED, body.width(), 5);
        ui.painter().galley(body.min, text, MUTED);
        return None;
    }
    let mut touched = None;
    rows(
        ui,
        body,
        ("missions", &blueprint.name),
        72.0,
        all.len(),
        |ui, area, i| {
            let source = all[i];
            let mission = &facts.missions[source.mission];
            let area = area.with_max_y(area.bottom() - 6.0);
            if bare(ui, area, ("mission", source.mission), &mission.title, Look::Opens).clicked() {
                touched = Some(source.mission);
            }
            let painter = ui.painter_at(area);
            let here = mission.systems.iter().any(|s| s.eq_ignore_ascii_case(system));
            let inner = area.shrink2(vec2(10.0, 6.0));
            let at = pos2(inner.right(), inner.top() + 8.0);
            let open = put(&painter, at, Align2::RIGHT_CENTER, ">", sans(15.0), CYAN, 20.0);
            let room = open.left() - inner.left() - 6.0;
            put(
                &painter,
                inner.min,
                Align2::LEFT_TOP,
                &mission.title,
                sans(13.5),
                BRIGHT,
                room,
            );
            let odds = if source.chance < 1.0 {
                format!("1 OF {}, {:.0}% OF THE TIME", source.of, source.chance * 100.0)
            } else if source.of <= 1 {
                "ALWAYS THIS ONE".to_owned()
            } else {
                format!("1 OF {}", source.of)
            };
            let y = inner.center().y + 1.0;
            let half = inner.width() * 0.5;
            let at = pos2(inner.right(), y);
            let odds = put(
                &painter,
                at,
                Align2::RIGHT_CENTER,
                &odds,
                sans(11.0),
                BRIGHT,
                half,
            );
            let at = pos2(inner.left(), y);
            let room = odds.left() - at.x - 8.0;
            put(
                &painter,
                at,
                Align2::LEFT_CENTER,
                &mission.giver,
                sans(12.0),
                CYAN,
                room,
            );

            let tally = marks.tally(&mission.prints);
            let foot = inner.right_bottom();
            let text = format!("{} YOURS", tally.text());
            let yours = put(
                &painter,
                foot,
                Align2::RIGHT_BOTTOM,
                &text,
                sans(10.5),
                MUTED,
                half,
            );
            let mut words = vec![mission.rank.to_uppercase()];
            words.retain(|w| !w.is_empty());
            let at = inner.left_bottom();
            let rank = put(
                &painter,
                at,
                Align2::LEFT_BOTTOM,
                &words.join(" "),
                sans(10.5),
                MUTED,
                half * 0.8,
            );
            let at = pos2(
                if words.is_empty() {
                    at.x
                } else {
                    rank.right() + 8.0
                },
                at.y,
            );
            let colour = if here { CYAN } else { MUTED };
            let systems = mission.systems.join(", ");
            let room = yours.left() - at.x - 8.0;
            let systems = put(
                &painter,
                at,
                Align2::LEFT_BOTTOM,
                &systems,
                sans(10.5),
                colour,
                room,
            );
            let right = pos2(yours.left() - 7.0, foot.y - 6.5);
            let room = right.x - systems.right() - 10.0;
            if room > 40.0 {
                cells(&painter, right, room, tally);
            }
        },
    );
    touched
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use crate::facts::tests::facts;
    use crate::panel::tests::Screen;

    fn names(page: &Blueprints, facts: &Facts, stash: &Stash) -> Vec<String> {
        page.shown(facts, stash)
            .0
            .iter()
            .map(|b| b.name.clone())
            .collect()
    }

    #[test]
    fn every_tab_draws_in_every_size() {
        let facts = facts();
        let frame = TelemetryStreamResponse::default();
        for size in Screen::SIZES {
            let screen = Screen::new(size);
            let (mut page, mut stash) = (Blueprints::default(), demo::stash(0));
            stash.toggle_hunt("No Such Thing");
            let draw = |page: &mut Blueprints, stash: &mut Stash| {
                screen.draw(Vec::new(), |ui| {
                    page.page(
                        ui,
                        &View {
                            frame: &frame,
                            facts: &facts,
                            sold: &|_| None,
                        },
                        stash,
                    );
                });
            };
            draw(&mut page, &mut stash);
            draw(&mut page, &mut Stash::default());
            for blueprint in facts.blueprints.iter().step_by(17) {
                page.open(&blueprint.name);
                draw(&mut page, &mut stash);
            }
            page.group = PARTS;
            for kind in 0..PART_NAMES.len() {
                page.parts.kind = Some(kind);
                page.chosen = None;
                draw(&mut page, &mut stash);
            }
            page.tab = Tab::Mine;
            draw(&mut page, &mut stash);
            page.typing = true;
            draw(&mut page, &mut stash);
            page.search = "NO SUCH THING".to_owned();
            draw(&mut page, &mut stash);
            assert!(page.typing());
            page.leave();
            assert!(!page.typing());
        }
    }

    #[test]
    fn a_search_needs_no_signs_and_no_order() {
        let facts = facts();
        let stash = Stash::default();
        let mut page = Blueprints {
            tab: Tab::All,
            ..Blueprints::default()
        };
        assert_eq!(names(&page, &facts, &stash).len(), facts.blueprints.len());
        page.search = "NDB30".to_owned();
        assert_eq!(names(&page, &facts, &stash), ["NDB-30 Repeater"]);
        page.search = "LASER HELIX ".to_owned();
        let found = names(&page, &facts, &stash);
        assert!(found.iter().any(|n| n == "Helix I Mining Laser"), "{found:?}");
        assert!(found.iter().all(|n| n.contains("Helix")), "{found:?}");
        page.search = "NO SUCH THING".to_owned();
        assert!(names(&page, &facts, &stash).is_empty());
    }

    #[test]
    fn every_kind_has_its_key() {
        let facts = facts();
        for blueprint in &facts.blueprints {
            let groups = GROUPS
                .iter()
                .filter(|g| g.kinds.contains(&blueprint.kind.as_str()));
            assert_eq!(groups.count(), 1, "{}", blueprint.kind);
        }
        let mut page = Blueprints {
            tab: Tab::All,
            ..Blueprints::default()
        };
        let counts = page.shown(&facts, &Stash::default()).1;
        assert_eq!(counts[0], counts[1..].iter().sum::<usize>());
        page.group = 3;
        assert_eq!(page.shown(&facts, &Stash::default()).0.len(), counts[3]);
        page.missions = true;
        assert!(page.shown(&facts, &Stash::default()).1[0] < counts[0]);
    }

    #[test]
    fn parts_of_a_ship_go_by_kind_grade_and_size() {
        let facts = facts();
        let mut page = Blueprints {
            tab: Tab::All,
            group: PARTS,
            ..Blueprints::default()
        };
        assert_eq!(GROUPS[PARTS].kinds.len(), PART_NAMES.len());
        let stash = Stash::default();
        let sift = |page: &Blueprints| {
            let mut list = page.shown(&facts, &stash).0;
            let found = page.parts.sift(&mut list);
            (list, found)
        };
        let (all, found) = sift(&page);
        assert_eq!((all.len(), found.of), (321, 321));
        assert_eq!(found.kinds.iter().sum::<usize>(), 321);
        assert_eq!(found.sizes.iter().copied().collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        // The best first, and those without a grade last.
        assert!(all[..found.grades[0]].iter().all(|b| b.grade() == Some('A')));
        assert!(all.last().expect("some").grade().is_none());

        page.parts.kind = Some(0);
        page.parts.grades = [true, true, false, false];
        let (list, found) = sift(&page);
        assert_eq!((list.len(), found.of), (found.kinds[0], 62));
        assert_eq!(list.len(), found.grades[0] + found.grades[1]);
        assert!(list.iter().all(|b| b.kind == "SHIELD"));
        let marks: Vec<_> = list.iter().map(|b| (b.grade(), b.size)).collect();
        assert!(marks.is_sorted(), "{marks:?}");
        assert!(marks.iter().all(|m| m.0 <= Some('B')));

        // Each size that there is, then all of them again.
        let mut sizes = Vec::new();
        for _ in 0..found.sizes.len() {
            page.parts.size = page.parts.next_size(&found);
            let size = page.parts.size.expect("one more");
            sizes.push(size);
            assert!(sift(&page).0.iter().all(|b| b.size == Some(size)));
            assert!(!sift(&page).0.is_empty());
        }
        assert!(sizes.is_sorted());
        assert_eq!(page.parts.next_size(&found), None);

        page.parts.size = None;
        page.parts.order = Order::Size;
        let marks: Vec<_> = sift(&page).0.iter().map(|b| (b.size, b.grade())).collect();
        assert!(marks.is_sorted(), "{marks:?}");
        page.parts.order = Order::Name;
        let names: Vec<_> = sift(&page).0.iter().map(|b| b.name.to_lowercase()).collect();
        assert!(names.is_sorted(), "{names:?}");
    }

    #[test]
    fn what_the_player_has_is_a_list_of_its_own() {
        let facts = facts();
        let mut stash = Stash::default();
        let page = Blueprints {
            tab: Tab::Mine,
            ..Blueprints::default()
        };
        let start = names(&page, &facts, &stash).len();
        assert_eq!(start, 8, "what everyone starts with");
        stash.hear("LIVE", &["OptiMax".to_owned()], &[]);
        assert_eq!(names(&page, &facts, &stash).len(), 9);
    }

    #[test]
    fn missions_in_the_players_system_come_first() {
        let facts = facts();
        let helix = facts.blueprint("Helix I Mining Laser").expect("known");
        for system in ["Pyro", "Nyx", "Stanton"] {
            let all = sources(helix, &facts, system);
            assert_eq!(all.len(), helix.from.len());
            let here = |s: &&Source| {
                let systems = &facts.missions[s.mission].systems;
                systems.iter().any(|x| x.eq_ignore_ascii_case(system))
            };
            let count = all.iter().filter(|s| here(s)).count();
            assert!(all[..count].iter().all(here), "{system}");
        }
    }

    #[test]
    fn a_material_taken_twice_is_added_up() {
        let facts = facts();
        let twice = facts
            .blueprints
            .iter()
            .find(|b| b.needs.len() > 1 && b.needs[1..].iter().any(|n| n.material == b.needs[0].material))
            .expect("some do");
        let all = materials(twice, &Stash::default());
        assert!(all.len() < twice.needs.len());
        let whole: f64 = twice.needs.iter().map(|n| n.amount.number()).sum();
        let added: f64 = all.iter().map(|m| m.1.number()).sum();
        assert!((whole - added).abs() < 1e-9);
    }

    #[test]
    fn changes_have_their_sign() {
        assert_eq!(signed(4.5, true), "+4.5%");
        assert_eq!(signed(-1.0, false), "−1");
        assert_eq!(signed(0.0001, true), "±0%");
    }
}

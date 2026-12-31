//! The MISSIONS page: every mission that gives blueprints, by who gives it and the rank it takes, and
//! for each its pools with what the player has of them. It opens on the contract that the player
//! tracks. The other missions of the game are a key away.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{
    Align2, CornerRadius, Painter, Pos2, Rect, Role, ScrollArea, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use sc_telemetry_client::TrackedContract;
use sc_telemetry_proto::v1::{ContractDetails, TelemetryStreamResponse};

use crate::blueprints::{badge, sources};
use crate::contracts::{self, Found, Mission, Want, span};
use crate::cstone::plain;
use crate::facts::{Amount, Blueprint, Facts};
use crate::pages::time_left;
use crate::panel::{
    AMBER_FILL, LETTERS, Look, Typed, bare, card, cell, columns, key, page_size, put, row_key, search, star,
    take, tick,
};
use crate::read;
use crate::stash::Stash;
use crate::theme::{
    AMBER, BRIGHT, CYAN, DIM, FAINT, LINE, MUTED, ON, ON_TRACK, PANEL, ROUND, ROW, STRIP, TEAL, mono, sans,
};
use crate::tiles::{heading, thousands};
use crate::widgets::{fitted, paragraph, shrunk};

/// The page's height where the window leaves it less: then it scrolls.
const LEAST: f32 = 380.0;
const GAP: f32 = 12.0;

pub struct View<'a> {
    pub frame: &'a TelemetryStreamResponse,
    pub facts: &'a Facts,
    pub contract: Option<&'a TrackedContract>,
}

// What the player has of the blueprints.

/// How the player stands to a blueprint. In the order they are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mark {
    Hunted,
    Missing,
    Mine,
}

/// The mark of every blueprint.
pub struct Marks(Vec<Mark>);

/// How many of some blueprints the player has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub mine: usize,
    /// Those among the missing that the player hunts.
    pub hunted: usize,
    pub missing: usize,
}

impl Tally {
    pub fn all(self) -> usize {
        self.mine + self.missing
    }

    /// `5 OF 16`.
    pub fn text(self) -> String {
        format!("{} OF {}", self.mine, self.all())
    }
}

impl Marks {
    pub fn of(facts: &Facts, stash: &Stash) -> Self {
        let mark = |b: &Blueprint| match stash.has(b) {
            Some(_) => Mark::Mine,
            None if stash.is_hunted(&b.name) => Mark::Hunted,
            None => Mark::Missing,
        };
        Self(facts.blueprints.iter().map(mark).collect())
    }

    pub fn tally<'a>(&self, prints: impl IntoIterator<Item = &'a usize>) -> Tally {
        let mut tally = Tally::default();
        for print in prints {
            match self.0[*print] {
                Mark::Mine => tally.mine += 1,
                Mark::Missing => tally.missing += 1,
                Mark::Hunted => {
                    tally.missing += 1;
                    tally.hunted += 1;
                }
            }
        }
        tally
    }
}

/// A small box for each blueprint: green for those the player has, amber for those they hunt. They end
/// at `right`. Where there is no `room` for as many it is one bar.
pub fn cells(painter: &Painter, right: Pos2, room: f32, tally: Tally) {
    const STEP: f32 = 7.2;
    const HIGH: f32 = 9.0;
    #[allow(clippy::cast_precision_loss)]
    let [count, mine, hunted] = [tally.all(), tally.mine, tally.hunted].map(|n| n as f32);
    if tally.all() == 0 || room < 12.0 {
        return;
    }
    let step = (room / count).min(STEP);
    let left = right.x - step * count;
    if step < 4.5 {
        let round = CornerRadius::same(2);
        let track = Rect::from_min_max(pos2(left, right.y - 2.5), pos2(right.x, right.y + 2.5));
        painter.rect_filled(track, round, LINE);
        for (until, colour) in [(mine + hunted, AMBER), (mine, ON)] {
            if until > 0.0 {
                painter.rect_filled(track.with_max_x(left + step * until), round, colour);
            }
        }
        return;
    }
    let mut area = Rect::from_min_size(pos2(left, right.y - HIGH / 2.0), vec2(step - 1.8, HIGH));
    let round = CornerRadius::same(1);
    for i in 0..tally.all() {
        if i < tally.mine {
            painter.rect_filled(area, round, ON);
        } else if i < tally.mine + tally.hunted {
            painter.rect_filled(area, round, AMBER);
        } else {
            card(painter, area, ROW, LINE);
        }
        area = area.translate(vec2(step, 0.0));
    }
}

// The lists.

/// Who gives missions, with all they give.
struct Giver<'a> {
    name: &'a str,
    missions: Vec<usize>,
    tally: Tally,
}

fn name_of(giver: &str) -> &str {
    if giver.is_empty() { "No name given" } else { giver }
}

/// The givers, those of the most blueprints first.
fn givers<'a>(facts: &'a Facts, marks: &Marks, others: bool) -> Vec<Giver<'a>> {
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, mission) in listed(facts, others) {
        by_name.entry(&mission.giver).or_default().push(i);
    }
    let mut all: Vec<_> = by_name
        .into_iter()
        .map(|(name, missions)| Giver {
            name,
            tally: together(facts, marks, &missions),
            missions,
        })
        .collect();
    let order = |g: &Giver<'_>| {
        (
            g.name.is_empty(),
            usize::MAX - g.tally.all(),
            usize::MAX - g.missions.len(),
        )
    };
    all.sort_by_key(order);
    all
}

/// The missions that the list has: those with blueprints, or all.
fn listed(facts: &Facts, others: bool) -> impl Iterator<Item = (usize, &Mission)> {
    let all = facts.missions.iter().enumerate();
    all.filter(move |(_, m)| others || !m.prints.is_empty())
}

/// What the player has of all that some missions give, each blueprint counted once.
fn together(facts: &Facts, marks: &Marks, missions: &[usize]) -> Tally {
    let prints: BTreeSet<usize> = missions
        .iter()
        .flat_map(|m| facts.missions[*m].prints.iter().copied())
        .collect();
    marks.tally(&prints)
}

/// Puts those first that have the most the player misses.
fn most_missing(facts: &Facts, marks: &Marks, missions: &mut [usize]) {
    missions.sort_by_cached_key(|m| {
        let tally = marks.tally(&facts.missions[*m].prints);
        (usize::MAX - tally.missing, usize::MAX - tally.hunted, *m)
    });
}

/// The missions that give something the player hunts, those that give the most of it first.
fn for_the_hunt(facts: &Facts, marks: &Marks) -> Vec<usize> {
    let tally = |m: usize| marks.tally(&facts.missions[m].prints);
    let mut all: Vec<_> = listed(facts, false)
        .map(|(i, _)| i)
        .filter(|m| tally(*m).hunted > 0)
        .collect();
    all.sort_by_cached_key(|m| {
        let tally = tally(*m);
        (usize::MAX - tally.hunted, usize::MAX - tally.missing, *m)
    });
    all
}

/// What some words find: titles first, then givers, then what a mission gives or asks for.
fn search_for(facts: &Facts, search: &str) -> Vec<usize> {
    let words: Vec<String> = search
        .split_whitespace()
        .map(plain)
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let has = |text: &str| words.iter().all(|w| text.contains(w.as_str()));
    let prints: BTreeSet<usize> = (0..facts.blueprints.len())
        .filter(|b| has(&plain(&facts.blueprints[*b].name)))
        .collect();
    let mut found: Vec<(u8, usize)> = Vec::new();
    for (i, mission) in facts.missions.iter().enumerate() {
        let mut name = plain(&mission.title);
        for other in mission.others() {
            name.push('/');
            name += &plain(&other);
        }
        let whose = format!("{name}/{}", plain(&mission.giver));
        let wants = || mission.orders.iter().flatten().any(|w| has(&plain(&w.name)));
        let rank = if has(&name) {
            0
        } else if has(&whose) {
            1
        } else if mission.prints.iter().any(|p| prints.contains(p)) {
            2
        } else if wants() {
            3
        } else {
            continue;
        };
        found.push((rank, i));
    }
    found.sort_unstable();
    found.into_iter().map(|(_, i)| i).collect()
}

/// `NYX · 17 MIN`.
fn where_and_when(mission: &Mission) -> String {
    let mut words = mission.systems.clone();
    words.extend(mission.minutes.map(|m| format!("{} MIN", span(m))));
    if mission.prints.is_empty() {
        words.extend(mission.pays.map(|p| format!("{} aUEC", span(p))));
    }
    words.join(" · ")
}

fn count(n: usize, one: &str, more: &str) -> String {
    let number = thousands(i64::try_from(n).unwrap_or_default());
    format!("{number} {}", if n == 1 { one } else { more })
}

/// The missions of a giver that take the same rank.
struct Rank<'a> {
    name: &'a str,
    /// What it is for, where the giver has several kinds of work with ranks of their own.
    ladder: &'a str,
    /// What it takes to reach it.
    rep: u32,
    missions: Vec<usize>,
    /// How many of them are shown.
    shown: usize,
}

impl Rank<'_> {
    const HEAD: f32 = 30.0;
    const LINE: f32 = 40.0;
    const MORE: f32 = 32.0;
    /// As many are shown until the player touches the rest.
    const FEW: usize = 2;

    /// Whether there is a key to see more of them, or fewer. For one more there is none: the mission itself
    /// takes little more room.
    fn more(&self) -> bool {
        self.missions.len() > Self::FEW + 1
    }

    /// `of` in this kind of work: a giver, whose ranks the player has one of in each, or a rank.
    fn key(&self, of: &str) -> String {
        if self.ladder.is_empty() {
            of.to_owned()
        } else {
            format!("{of}/{}", self.ladder)
        }
    }

    /// `HAULING · ROOKIE`, or without what the rank says itself.
    fn title(&self) -> String {
        let (name, ladder) = (self.name.to_uppercase(), self.ladder.to_uppercase());
        if name.is_empty() {
            "NO RANK NAMED".to_owned()
        } else if ladder.is_empty() || name.contains(&ladder) {
            name
        } else {
            format!("{ladder} · {name}")
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn height(&self) -> f32 {
        let more = if self.more() { Self::MORE } else { 0.0 };
        Self::HEAD + self.shown as f32 * Self::LINE + more
    }
}

/// The ranks of a giver, the lowest first, one kind of work after the other. All the missions of the `open`
/// one are shown. The missions that name no rank come last.
fn ranks_of<'a>(facts: &'a Facts, marks: &Marks, giver: &Giver<'_>, open: Option<&str>) -> Vec<Rank<'a>> {
    let mut by_rank: BTreeMap<(bool, &str, u32, &str), Vec<usize>> = BTreeMap::new();
    for mission in &giver.missions {
        let of = &facts.missions[*mission];
        let rank = (of.rank.is_empty(), of.ladder.as_str(), of.rep, of.rank.as_str());
        by_rank.entry(rank).or_default().push(*mission);
    }
    let ranks = by_rank.into_iter().map(|((_, ladder, rep, name), mut missions)| {
        most_missing(facts, marks, &mut missions);
        let mut rank = Rank {
            name,
            ladder,
            rep,
            shown: missions.len(),
            missions,
        };
        if rank.more() && open != Some(rank.key(name).as_str()) {
            rank.shown = Rank::FEW;
        }
        rank
    });
    ranks.collect()
}

/// A mission on a card. Returns whether it was touched.
fn line_of(ui: &Ui, area: Rect, mission: usize, facts: &Facts, marks: &Marks) -> bool {
    let of = &facts.missions[mission];
    let touched = row_key(
        ui,
        area.shrink2(vec2(1.0, 0.0)),
        ("mission", mission),
        &of.title,
        None,
    );
    let painter = ui.painter_at(area);
    let inner = area.shrink2(vec2(9.0, 0.0));
    let y = area.center().y;
    let open = put(
        &painter,
        pos2(inner.right(), y - 8.0),
        Align2::RIGHT_CENTER,
        ">",
        sans(14.0),
        CYAN,
        20.0,
    );
    let room = open.left() - inner.left() - 6.0;
    let at = pos2(inner.left(), y + 2.0);
    put(
        &painter,
        at,
        Align2::LEFT_BOTTOM,
        &of.title,
        sans(13.5),
        BRIGHT,
        room,
    );
    let half = inner.width() * 0.5;
    let place = put(
        &painter,
        at,
        Align2::LEFT_TOP,
        &where_and_when(of),
        sans(10.0),
        MUTED,
        half,
    );
    let right = pos2(inner.right(), y + 9.0);
    cells(
        &painter,
        right,
        right.x - place.right() - 8.0,
        marks.tally(&of.prints),
    );
    touched
}

// The page.

#[derive(Clone, Debug, PartialEq, Eq)]
enum At {
    /// The mission the player tracks.
    Tracked,
    Hunt,
    All,
    /// The missions that give this blueprint.
    Of(String),
}

#[derive(Default)]
pub struct Missions {
    /// Nothing until the player touches the page.
    at: Option<At>,
    chosen: Option<usize>,
    /// The pools the player picked of a mission that has several choices of them.
    choice: Option<(usize, usize)>,
    giver: Option<String>,
    /// The rank whose missions are all shown.
    open: Option<String>,
    search: String,
    typing: bool,
    /// What `search` finds.
    results: (String, Vec<usize>),
    /// The contract last looked up, and which mission it is.
    looked_up: Option<([String; 3], Option<Found>)>,
    /// Which one the player says it is, of several with the same title.
    which: usize,
}

/// Some missions under a heading.
struct Section {
    title: String,
    note: String,
    missions: Vec<usize>,
}

impl Missions {
    /// Whether the player is typing, so that no key picks a page.
    pub fn typing(&self) -> bool {
        self.typing
    }

    pub fn leave(&mut self) {
        self.typing = false;
    }

    /// Shows a mission that gives a blueprint, with a way back to that.
    pub fn open(&mut self, mission: usize, blueprint: &str) {
        self.go(At::Of(blueprint.to_owned()));
        self.chosen = Some(mission);
    }

    /// Shows the contract that the player tracks.
    pub fn open_tracked(&mut self) {
        self.go(At::Tracked);
    }

    fn go(&mut self, at: At) {
        self.at = Some(at);
        self.chosen = None;
        self.typing = false;
        self.search.clear();
    }

    /// Looks up the contract the player tracks, once for each.
    fn look_up(&mut self, view: &View<'_>) {
        let Some(details) = view.contract.and_then(|c| c.details.as_deref()) else {
            // Its details may only be on their way.
            if view.contract.is_none() {
                self.looked_up = None;
            }
            return;
        };
        let known = [&details.contract_id, &details.title, &details.giver_name];
        if self
            .looked_up
            .as_ref()
            .is_none_or(|(was, _)| was.each_ref() != known)
        {
            let found = contracts::find(&view.facts.missions, known[0], known[1], known[2]);
            self.looked_up = Some((known.map(Clone::clone), found));
            self.which = 0;
            self.choice = None;
        }
    }

    fn found(&self) -> Option<&Found> {
        self.looked_up.as_ref()?.1.as_ref()
    }

    /// Draws the page. Returns the name of a blueprint that the player wants to see.
    pub fn page(&mut self, ui: &mut Ui, view: &View<'_>, stash: &mut Stash) -> Option<String> {
        self.look_up(view);
        let first = if self.found().is_some() {
            At::Tracked
        } else {
            At::All
        };
        let at = self.at.clone().unwrap_or(first);
        // Until the player touches something, the page still turns to the contract when that comes.
        if ui.ctx().input(|i| i.pointer.any_pressed()) {
            self.at = Some(at.clone());
        }
        let mut wanted = None;
        ScrollArea::vertical()
            .id_salt("missions")
            .auto_shrink(false)
            .show(ui, |ui| {
                let (mut rest, _) = ui.allocate_exact_size(page_size(ui, LEAST), Sense::hover());
                let marks = Marks::of(view.facts, stash);
                let top = take(&mut rest, 42.0, 8.0);
                wanted = self.tabs(ui, top, view, &marks, stash, &at);
                let asked = match &at {
                    At::Tracked => self.tracked(ui, rest, view, &marks, stash),
                    At::Hunt => {
                        let missions = for_the_hunt(view.facts, &marks);
                        if missions.is_empty() {
                            nothing(
                                ui,
                                rest,
                                "Nothing yet. Touch the star of a blueprint to hunt it. The missions that \
                                               give what you hunt are then listed here.",
                            );
                            None
                        } else {
                            let sections = [Section {
                                title: "FOR MY HUNT".to_owned(),
                                note: "MOST HUNTED FIRST".to_owned(),
                                missions,
                            }];
                            self.beside(ui, rest, &sections, view, &marks, stash)
                        }
                    }
                    At::All => self.all(ui, rest, view, &marks, stash),
                    At::Of(blueprint) => {
                        let sections = self.giving(blueprint, view, &marks);
                        self.beside(ui, rest, &sections, view, &marks, stash)
                    }
                };
                wanted = wanted.take().or(asked);
            });
        wanted
    }

    /// The keys along the top. Returns the blueprint to go back to.
    fn tabs(
        &mut self,
        ui: &Ui,
        rect: Rect,
        view: &View<'_>,
        marks: &Marks,
        stash: &Stash,
        at: &At,
    ) -> Option<String> {
        let mut wanted = None;
        let mut i = 0;
        let back = match at {
            At::Of(blueprint) => {
                let short = view
                    .facts
                    .blueprint(blueprint)
                    .map_or(blueprint.as_str(), |b| b.short());
                Some((short.to_uppercase(), "BACK TO THE BLUEPRINT"))
            }
            At::All if self.chosen.is_some() && self.search.is_empty() => {
                let giver = self.giver.as_deref().unwrap_or_default();
                Some((name_of(giver).to_uppercase(), "BACK TO THE LIST"))
            }
            _ => None,
        };
        let keys = if back.is_some() { 5 } else { 4 };
        let mut next = || {
            i += 1;
            cell(rect, 6.0, keys, i - 1)
        };
        if let Some((label, word)) = back
            && key(ui, next(), "back", &format!("< {label}"), word, Look::Opens)
        {
            if let At::Of(blueprint) = at {
                wanted = Some(blueprint.clone());
            } else {
                self.chosen = None;
            }
        }
        let title = view
            .contract
            .map(|c| c.details.as_ref().map_or("…", |d| d.title.as_str()));
        let title = title.unwrap_or("NONE TRACKED").to_uppercase();
        let hunt = count(for_the_hunt(view.facts, marks).len(), "MISSION", "MISSIONS");
        let all =
            thousands(i64::try_from(listed(view.facts, stash.other_missions()).count()).unwrap_or_default());
        let tabs = [
            (At::Tracked, "MY MISSION", title),
            (At::Hunt, "FOR MY HUNT", hunt),
            (At::All, "ALL MISSIONS", all),
        ];
        for (tab, label, word) in tabs {
            let look = if tab == *at { Look::Chosen } else { Look::Plain };
            let area = next();
            // The title may be long, and small letters say less than its beginning.
            let word = fitted(ui.painter(), &word, sans(10.8), MUTED, area.width() - 10.0);
            if key(ui, area, label, label, " ", look) {
                self.go(tab);
            }
            let colour = if look == Look::Chosen { BRIGHT } else { MUTED };
            let at = pos2(area.center().x - word.size().x / 2.0, area.center().y + 3.0);
            ui.painter().galley_with_override_text_color(at, word, colour);
        }
        let look = if self.typing { Look::Chosen } else { Look::Opens };
        if key(ui, next(), "search", "SEARCH", &self.search, look) {
            self.typing = !self.typing;
            self.at = Some(At::All);
            self.chosen = None;
        }
        wanted
    }

    // All of them, by who gives them.

    fn all(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        view: &View<'_>,
        marks: &Marks,
        stash: &mut Stash,
    ) -> Option<String> {
        if self.typing || !self.search.is_empty() {
            return self.searching(ui, rect, view, marks, stash);
        }
        let facts = view.facts;
        let others = stash.other_missions();
        let givers = givers(facts, marks, others);
        let giver = self.giver.as_deref();
        let giver = givers.iter().find(|g| Some(g.name) == giver).or(givers.first())?;
        if self.chosen.is_some() {
            let mut missions = giver.missions.clone();
            most_missing(facts, marks, &mut missions);
            let sections = [Section {
                title: name_of(giver.name).to_uppercase(),
                note: "MOST MISSING FIRST".to_owned(),
                missions,
            }];
            return self.beside(ui, rect, &sections, view, marks, stash);
        }

        let [left, right] = columns(rect, GAP, [1.0, 2.2]);
        let title = if others {
            "WHO GIVES MISSIONS"
        } else {
            "WHO GIVES BLUEPRINTS"
        };
        let number = givers.len().to_string();
        let body = heading(ui, left, title, Some((&number, DIM)));
        let body = toggle(ui, body, facts, stash);
        let mut touched = None;
        crate::panel::rows(ui, body, ("givers", others), 42.0, givers.len(), |ui, area, i| {
            let one = &givers[i];
            let is = one.name == giver.name;
            if row_key(ui, area, one.name, name_of(one.name), is.then_some(TEAL)) {
                touched = Some(one.name.to_owned());
            }
            let painter = ui.painter_at(area);
            let area = area.shrink2(vec2(7.0, 0.0));
            let y = area.top() + 15.0;
            let (text, colour) = if one.tally.all() == 0 {
                let colour = if is { BRIGHT } else { MUTED };
                (count(one.missions.len(), "MISSION", "MISSIONS"), colour)
            } else {
                (one.tally.text(), BRIGHT)
            };
            let numbers = put(
                &painter,
                pos2(area.right(), y),
                Align2::RIGHT_CENTER,
                &text,
                sans(11.5),
                colour,
                90.0,
            );
            let room = numbers.left() - area.left() - 8.0;
            put(
                &painter,
                pos2(area.left(), y),
                Align2::LEFT_CENTER,
                name_of(one.name),
                sans(14.0),
                BRIGHT,
                room,
            );
            if one.tally.all() > 0 {
                let track = Rect::from_min_max(pos2(area.left(), y + 14.0), pos2(area.right(), y + 18.0));
                painter.rect_filled(track, CornerRadius::same(2), if is { PANEL } else { STRIP });
                #[allow(clippy::cast_precision_loss)]
                let share = one.tally.mine as f32 / one.tally.all() as f32;
                let done = track.with_max_x(track.left() + track.width() * share);
                painter.rect_filled(done, CornerRadius::same(2), ON);
            }
        });
        if let Some(touched) = touched {
            self.giver = Some(touched);
            self.open = None;
        }
        self.ranks(ui, right, giver, view, marks, stash);
        None
    }

    /// The missions of a giver, a card for each rank.
    fn ranks(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        giver: &Giver<'_>,
        view: &View<'_>,
        marks: &Marks,
        stash: &mut Stash,
    ) {
        let facts = view.facts;
        let title = name_of(giver.name).to_uppercase();
        let note = "TOUCH YOUR RANK, THE REST GOES GREY";
        let body = heading(ui, rect, &title, Some((note, DIM)));
        let ranks = ranks_of(facts, marks, giver, self.open.as_deref());
        // The player's rank in each kind of work, by what it takes.
        let is_mine = |r: &&Rank<'_>| !r.name.is_empty() && stash.rank(&r.key(giver.name)) == Some(r.name);
        let mine: BTreeMap<_, _> = ranks.iter().filter(is_mine).map(|r| (r.ladder, r.rep)).collect();
        let across = if body.width() > 440.0 { 2 } else { 1 };
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 7.0);
            ScrollArea::vertical()
                .id_salt(("ranks", giver.name))
                .auto_shrink(false)
                .show(ui, |ui| {
                    for pair in ranks.chunks(across) {
                        let tallest = pair.iter().map(Rank::height).fold(0.0, f32::max);
                        let size = vec2(ui.available_width(), tallest);
                        let (strip, _) = ui.allocate_exact_size(size, Sense::hover());
                        for (i, rank) in pair.iter().enumerate() {
                            let area = cell(strip, 7.0, across, i);
                            let area = area.with_max_y(area.top() + rank.height());
                            if !ui.is_rect_visible(area) {
                                continue;
                            }
                            let reached = mine.get(rank.ladder).copied().filter(|_| !rank.name.is_empty());
                            let is = reached == Some(rank.rep);
                            if self.rank(ui, area, rank, is, giver, facts, marks) {
                                stash.set_rank(&rank.key(giver.name), (!is).then_some(rank.name));
                            }
                            if reached.is_some_and(|reached| rank.rep > reached) {
                                ui.painter().rect_filled(area, ROUND, PANEL.gamma_multiply(0.6));
                            }
                        }
                    }
                });
        });
    }

    /// The missions of a rank. Returns whether its head was touched, which says that it is the player's.
    #[allow(clippy::too_many_arguments)]
    fn rank(
        &mut self,
        ui: &Ui,
        area: Rect,
        rank: &Rank<'_>,
        is: bool,
        giver: &Giver<'_>,
        facts: &Facts,
        marks: &Marks,
    ) -> bool {
        let mut rest = area;
        let head = take(&mut rest, Rank::HEAD, 0.0);
        let title = rank.title();
        let response = ui.interact(
            head,
            ui.scope_id().with(("rank", rank.key(giver.name), rank.name)),
            Sense::click(),
        );
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, is, &title));
        let painter = ui.painter_at(area);
        let edge = if is { CYAN } else { LINE };
        card(&painter, area, ROW, edge);
        let top = CornerRadius {
            nw: ROUND.nw,
            ne: ROUND.ne,
            sw: 0,
            se: 0,
        };
        let fill = if is || response.is_pointer_button_down_on() {
            TEAL
        } else {
            STRIP
        };
        painter.rect_filled(head.shrink(1.0), top, fill);
        let tally = together(facts, marks, &rank.missions);
        let (text, colour) = match tally {
            Tally {
                mine: 0, missing: 0, ..
            } => (count(rank.missions.len(), "MISSION", "MISSIONS"), BRIGHT),
            Tally { missing: 0, .. } => (format!("ALL {} YOURS", tally.all()), ON),
            _ => (format!("{} NEW OF {}", tally.missing, tally.all()), BRIGHT),
        };
        let at = head.right_center() - vec2(9.0, 0.0);
        let new = put(
            &painter,
            at,
            Align2::RIGHT_CENTER,
            &text,
            sans(11.0),
            colour,
            110.0,
        );
        let label = title.clone() + if is { " · YOU" } else { "" };
        let at = head.left_center() + vec2(9.0, 0.0);
        let room = new.left() - at.x - 8.0;
        put(
            &painter,
            at,
            Align2::LEFT_CENTER,
            &label,
            sans(12.5),
            BRIGHT,
            room,
        );

        for mission in &rank.missions[..rank.shown] {
            let line = take(&mut rest, Rank::LINE, 0.0);
            if line_of(ui, line, *mission, facts, marks) {
                self.giver = Some(giver.name.to_owned());
                self.chosen = Some(*mission);
            }
        }
        if rank.more() {
            let label = match rank.missions.len() - rank.shown {
                0 => "SHOW FEWER".to_owned(),
                n => format!("+ {n} MORE"),
            };
            let id = ui.scope_id().with(("open", rank.key(giver.name), rank.name));
            let response = ui.interact(rest, id, Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
            let colour = if response.hovered() { BRIGHT } else { CYAN };
            let at = rest.left_center() + vec2(9.0, 0.0);
            put(
                &painter,
                at,
                Align2::LEFT_CENTER,
                &label,
                sans(11.5),
                colour,
                rest.width(),
            );
            if response.clicked() {
                self.open = (rank.shown < rank.missions.len()).then(|| rank.key(rank.name));
            }
        }
        !rank.name.is_empty() && response.clicked()
    }

    // The search.

    fn searching(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        view: &View<'_>,
        marks: &Marks,
        stash: &mut Stash,
    ) -> Option<String> {
        let facts = view.facts;
        if self.results.0 != self.search {
            self.results = (self.search.clone(), search_for(facts, &self.search));
        }
        let others = stash.other_missions();
        let of = |m: &&usize| others || !facts.missions[**m].prints.is_empty();
        let missions: Vec<usize> = self.results.1.iter().filter(of).copied().collect();
        let hidden = self.results.1.len() - missions.len();
        let sections = [Section {
            title: "FOUND".to_owned(),
            note: count(missions.len(), "MISSION", "MISSIONS"),
            missions,
        }];
        if !self.typing {
            return self.beside(ui, rect, &sections, view, marks, stash);
        }
        let [left, right] = columns(rect, GAP, [1.0, 2.2]);
        let left = toggle(ui, left, facts, stash);
        if let Some(mission) = self.list(ui, left, &sections, None, view, marks) {
            self.chosen = Some(mission);
            self.typing = false;
            return None;
        }
        let note = match (sections[0].missions.len(), hidden) {
            (_, 0) if self.search.is_empty() => (String::new(), DIM),
            (0, 0) => ("NOTHING FOUND".to_owned(), AMBER),
            (n, 0) => (count(n, "FOUND", "FOUND"), ON),
            (n, more) => (
                format!("{n} FOUND, {more} WITHOUT BLUEPRINTS"),
                if n == 0 { AMBER } else { ON },
            ),
        };
        let hint = "A MISSION, WHO GIVES IT, OR WHAT YOU GET";
        let right = right.with_max_y(right.top() + right.height().min(LETTERS * 1.3 + 90.0));
        if search(ui, right, &mut self.search, hint, (&note.0, note.1)) == Typed::Done {
            self.typing = false;
        }
        None
    }

    // One mission, with others beside it.

    /// The missions that give a blueprint, and more by the giver of the chosen one.
    fn giving(&self, blueprint: &str, view: &View<'_>, marks: &Marks) -> Vec<Section> {
        let facts = view.facts;
        let Some(blueprint) = facts.blueprint(blueprint) else {
            return Vec::new();
        };
        let system = read::text(view.frame, "location_system");
        let give: Vec<usize> = sources(blueprint, facts, &system)
            .iter()
            .map(|s| s.mission)
            .collect();
        let chosen = self.chosen.or(give.first().copied());
        let mut sections = vec![Section {
            title: format!("THEY GIVE {}", blueprint.short().to_uppercase()),
            note: count(give.len(), "MISSION", "MISSIONS"),
            missions: give,
        }];
        if let Some(chosen) = chosen {
            let giver = &facts.missions[chosen].giver;
            let mut more: Vec<usize> = listed(facts, false)
                .filter(|(i, m)| m.giver == *giver && !sections[0].missions.contains(i))
                .map(|(i, _)| i)
                .collect();
            most_missing(facts, marks, &mut more);
            if !more.is_empty() {
                let short = giver.split(' ').next().unwrap_or_default();
                sections.push(Section {
                    title: format!("MORE FROM {}", short.to_uppercase()),
                    note: "MOST MISSING FIRST".to_owned(),
                    missions: more,
                });
            }
        }
        sections
    }

    fn beside(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        sections: &[Section],
        view: &View<'_>,
        marks: &Marks,
        stash: &mut Stash,
    ) -> Option<String> {
        let first = sections.iter().find_map(|s| s.missions.first().copied());
        let Some(chosen) = self.chosen.or(first) else {
            nothing(
                ui,
                rect,
                "Nothing found. Touch SEARCH to look for something else.",
            );
            return None;
        };
        let [left, right] = columns(rect, GAP, [1.0, 2.2]);
        if let Some(mission) = self.list(ui, left, sections, Some(chosen), view, marks) {
            self.chosen = Some(mission);
        }
        self.mission(ui, right, chosen, None, view, marks, stash)
    }

    /// Missions under their headings. Returns the one touched.
    #[allow(clippy::unused_self)]
    fn list(
        &self,
        ui: &mut Ui,
        rect: Rect,
        sections: &[Section],
        chosen: Option<usize>,
        view: &View<'_>,
        marks: &Marks,
    ) -> Option<usize> {
        let facts = view.facts;
        let mut touched = None;
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let id = ("list", sections.first().map(|s| s.title.clone()));
            ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink(false)
                .show(ui, |ui| {
                    for section in sections {
                        let (head, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
                        let own = &mut ui.new_child(UiBuilder::new().max_rect(head));
                        heading(own, head, &section.title, Some((&section.note, DIM)));
                        for mission in &section.missions {
                            let (area, _) =
                                ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
                            if !ui.is_rect_visible(area) {
                                continue;
                            }
                            let of = &facts.missions[*mission];
                            let is = chosen == Some(*mission);
                            if row_key(ui, area, ("listed", mission), &of.title, is.then_some(TEAL)) {
                                touched = Some(*mission);
                            }
                            let painter = ui.painter_at(area);
                            let inner = area.shrink2(vec2(7.0, 0.0));
                            let y = area.center().y;
                            let tally = marks.tally(&of.prints);
                            let mut right = inner.right();
                            if tally.all() > 0 {
                                let at = pos2(right, y - 7.0);
                                right = put(
                                    &painter,
                                    at,
                                    Align2::RIGHT_CENTER,
                                    &tally.text(),
                                    sans(11.0),
                                    BRIGHT,
                                    70.0,
                                )
                                .left();
                            }
                            let at = pos2(inner.left(), y + 2.0);
                            put(
                                &painter,
                                at,
                                Align2::LEFT_BOTTOM,
                                &of.title,
                                sans(13.5),
                                BRIGHT,
                                right - at.x - 7.0,
                            );
                            let rank = if of.rank.is_empty() {
                                where_and_when(of)
                            } else {
                                of.rank.to_uppercase()
                            };
                            let tone = if is { BRIGHT } else { MUTED };
                            let rank = put(
                                &painter,
                                at,
                                Align2::LEFT_TOP,
                                &rank,
                                sans(10.0),
                                tone,
                                inner.width() * 0.55,
                            );
                            let right = pos2(inner.right(), y + 9.5);
                            cells(&painter, right, right.x - rank.right() - 8.0, tally);
                        }
                        ui.add_space(8.0);
                    }
                });
        });
        touched
    }

    /// The pools to show of a mission: the player's pick, what the contract says, or those of the system
    /// they are in.
    fn choice_of(&self, index: usize, mission: &Mission, found: Option<&Found>, system: &str) -> usize {
        let picked = self
            .choice
            .filter(|(of, _)| *of == index)
            .map(|(_, choice)| choice);
        let here = || {
            mission
                .choices
                .iter()
                .position(|c| !system.is_empty() && c.name.contains(system))
        };
        let known = found.and_then(|f| f.choice);
        picked
            .or(known)
            .or_else(here)
            .unwrap_or(0)
            .min(mission.choices.len().saturating_sub(1))
    }

    /// A mission: what it takes and pays, and its pools. Returns a blueprint the player wants to see.
    #[allow(clippy::too_many_arguments)]
    fn mission(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        index: usize,
        found: Option<&Found>,
        view: &View<'_>,
        marks: &Marks,
        stash: &mut Stash,
    ) -> Option<String> {
        let facts = view.facts;
        let mission = &facts.missions[index];
        let mut words = vec![
            name_of(&mission.giver).to_uppercase(),
            mission.kind.to_uppercase(),
        ];
        words.extend(mission.illegal.then(|| "UNLAWFUL".to_owned()));
        words.extend(mission.once.then(|| "ONLY ONCE".to_owned()));
        words.retain(|w| !w.is_empty());
        let note = words.join(" · ");
        let mut rest = heading(ui, rect, &mission.title.to_uppercase(), Some((&note, DIM)));
        let system = read::text(view.frame, "location_system").to_uppercase();
        let choice = self.choice_of(index, mission, found, &system);
        let several = mission.choices.len() > 1;
        let orders = match found.and_then(|f| f.order) {
            Some(order) => vec![mission.orders[order].as_slice()],
            None => mission.orders_of(several.then_some(choice)),
        };
        let boxes = boxes(mission, &orders);
        if !boxes.is_empty() {
            let area = take(&mut rest, 42.0, 7.0);
            draw_boxes(ui.painter(), area, &boxes);
        }
        if several {
            let area = take(&mut rest, 34.0, 7.0);
            for (i, one) in mission.choices.iter().enumerate() {
                let look = if i == choice { Look::Chosen } else { Look::Plain };
                let area = cell(area, 5.0, mission.choices.len(), i);
                if key(ui, area, ("choice", index, i), &one.name, "", look) {
                    self.choice = Some((index, i));
                }
            }
        }
        let mut wanted = None;
        ui.scope_builder(UiBuilder::new().max_rect(rest), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let id = ("pools", index, choice);
            ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink(false)
                .show(ui, |ui| {
                    let pools = mission.choices.get(choice).map_or(&[][..], |c| &c.pools);
                    for (i, pool) in pools.iter().enumerate() {
                        let title = match pools.len() {
                            1 => "ITS BLUEPRINTS, ONE AT A TIME".to_owned(),
                            n => format!("BLUEPRINT POOL {} OF {n}", i + 1),
                        };
                        wanted = wanted.take().or(pool_of(ui, &title, *pool, facts, marks, stash));
                    }
                    // One thing is in the boxes already.
                    if orders.len() > 1 || orders.first().is_some_and(|o| o.len() > 1) {
                        wants(ui, &orders);
                    }
                    let others: Vec<String> = mission.others().collect();
                    let mut text = String::new();
                    if pools.is_empty() {
                        text = "It gives no blueprint.".to_owned();
                    }
                    if !others.is_empty() {
                        text = format!("{text} It is also called: {}.", others.join(", "));
                    }
                    if !text.is_empty() {
                        let text = paragraph(
                            ui.painter(),
                            text.trim(),
                            sans(12.0),
                            MUTED,
                            ui.available_width() - 4.0,
                            6,
                        );
                        let (area, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), text.size().y + 8.0),
                            Sense::hover(),
                        );
                        ui.painter().galley(area.min + vec2(2.0, 4.0), text, MUTED);
                    }
                });
        });
        wanted
    }

    // The one the player tracks.

    fn tracked(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        view: &View<'_>,
        marks: &Marks,
        stash: &mut Stash,
    ) -> Option<String> {
        let Some(contract) = view.contract else {
            nothing(
                ui,
                rect,
                "You track no contract. Track one in the mobiGlas, and what it can give you is shown here.",
            );
            return None;
        };
        let Some(details) = contract.details.as_deref() else {
            nothing(ui, rect, "Waiting for the contract's details…");
            return None;
        };
        let found = self.found().cloned();
        let [left, mut right] = columns(rect, GAP, [1.0, 2.2]);
        let index = found
            .as_ref()
            .map(|f| f.missions[self.which.min(f.missions.len() - 1)]);
        let system = read::text(view.frame, "location_system").to_uppercase();
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ScrollArea::vertical()
                .id_salt("tracked")
                .auto_shrink(false)
                .show(ui, |ui| {
                    right_now(ui, view.frame, contract, details);
                    if let Some(index) = index {
                        let mission = &view.facts.missions[index];
                        let choice = self.choice_of(index, mission, found.as_ref(), &system);
                        let orders = match found.as_ref().and_then(|f| f.order) {
                            Some(order) => vec![mission.orders[order].as_slice()],
                            None => mission.orders_of((mission.choices.len() > 1).then_some(choice)),
                        };
                        if let [order] = orders[..] {
                            it_wants(ui, order, view.facts, stash);
                        }
                        let pools = mission.choices.get(choice).map_or(&[][..], |c| &c.pools);
                        let prints: BTreeSet<usize> = pools
                            .iter()
                            .flat_map(|p| view.facts.pools[*p].prints.iter().copied())
                            .collect();
                        you_get(ui, mission, marks.tally(&prints));
                    }
                });
        });
        let (Some(found), Some(index)) = (found, index) else {
            let version = view.facts.version.split('-').next().unwrap_or_default();
            let text = format!(
                "The MFD's list of missions, from game version {version}, has none of this title by this giver. So \
                 what it gives isn't known here."
            );
            let title = details.title.to_uppercase();
            let giver = details.giver_name.to_uppercase();
            let body = heading(ui, right, &title, Some((&giver, DIM)));
            nothing(ui, body, &text);
            return None;
        };
        if found.missions.len() > 1 {
            let body = heading(
                ui,
                right,
                "THE SAME TITLE AT SEVERAL RANKS",
                Some(("TOUCH YOURS", DIM)),
            );
            right = body;
            let keys = take(&mut right, 34.0, 8.0);
            let few = found.missions.len().min(5);
            for (i, mission) in found.missions.iter().take(few).enumerate() {
                let rank = view.facts.missions[*mission].rank.to_uppercase();
                let rank = if rank.is_empty() {
                    format!("KIND {}", i + 1)
                } else {
                    rank
                };
                let look = if *mission == index {
                    Look::Chosen
                } else {
                    Look::Plain
                };
                if key(ui, cell(keys, 5.0, few, i), ("which", i), &rank, "", look) {
                    self.which = i;
                }
            }
        }
        self.mission(ui, right, index, Some(&found), view, marks, stash)
    }
}

/// A few words where there is nothing else to show.
fn nothing(ui: &Ui, rect: Rect, text: &str) {
    let text = paragraph(ui.painter(), text, sans(14.0), MUTED, rect.width().min(560.0), 6);
    ui.painter().galley(rect.min + vec2(2.0, 8.0), text, MUTED);
}

/// The key at the foot of a list that brings in the missions without blueprints. Returns the room over it.
fn toggle(ui: &Ui, rect: Rect, facts: &Facts, stash: &mut Stash) -> Rect {
    let area = rect.with_min_y(rect.bottom() - 36.0);
    let on = stash.other_missions();
    let more = facts.missions.iter().filter(|m| m.prints.is_empty()).count();
    let more = thousands(i64::try_from(more).unwrap_or_default());
    let word = format!("{} · {more} MORE", if on { "ON" } else { "OFF" });
    let look = if on { Look::Good } else { Look::Plain };
    if key(ui, area, "others", "THOSE WITHOUT BLUEPRINTS", &word, look) {
        stash.set_other_missions(!on);
    }
    rect.with_max_y(area.top() - 6.0)
}

/// What there is to know of a mission in a row of boxes: a value, and what it is.
fn boxes(mission: &Mission, orders: &[&[Want]]) -> Vec<(String, String)> {
    let mut all = Vec::new();
    if !mission.rank.is_empty() {
        let from = match mission.rep {
            0 => "RANK".to_owned(),
            rep => format!("FROM {} REP", thousands(i64::from(rep))),
        };
        all.push((mission.rank.to_uppercase(), from));
    }
    match mission.systems.len() {
        0 => {}
        1 => all.push((mission.systems[0].clone(), "SYSTEM".to_owned())),
        _ => all.push((mission.systems.join(" · "), "SYSTEMS".to_owned())),
    }
    if let Some(minutes) = mission.minutes {
        all.push((format!("{} MIN", span(minutes)), "ABOUT".to_owned()));
    }
    if let Some(foes) = mission.foes {
        let word = if foes == (1, 1) { "FOE" } else { "FOES" };
        all.push((format!("{} {word}", span(foes)), "TO FIGHT".to_owned()));
    }
    match orders {
        [] => {}
        [order] if order.len() == 1 => {
            let want = &order[0];
            all.push((
                format!("{} {}", want.much(), want.name).trim().to_owned(),
                "IT WANTS".to_owned(),
            ));
        }
        [order] => all.push((format!("{} THINGS", order.len()), "IT WANTS".to_owned())),
        _ => all.push((format!("1 OF {}", orders.len()), "IT WANTS".to_owned())),
    }
    let mut earned = Vec::new();
    earned.extend(mission.gains.map(|g| format!("{} REP", span(g))));
    earned.extend(
        mission
            .scrip
            .as_ref()
            .map(|(name, n)| format!("{} {}", span(*n), name.to_uppercase())),
    );
    let earned = earned.join(" + ");
    match mission.pays {
        Some(pays) if earned.is_empty() => all.push((format!("{} aUEC", span(pays)), "IT PAYS".to_owned())),
        Some(pays) => all.push((format!("{} aUEC", span(pays)), format!("PLUS {earned}"))),
        None if earned.is_empty() => {}
        None => all.push((earned, "PLUS THE PAY".to_owned())),
    }
    all
}

fn draw_boxes(painter: &Painter, rect: Rect, boxes: &[(String, String)]) {
    const BETWEEN: f32 = 6.0;
    // Each as wide as what it says, so that all can be read.
    let needs: Vec<f32> = boxes
        .iter()
        .map(|(value, label)| {
            let value = painter.layout_no_wrap(value.clone(), sans(14.0), BRIGHT).size().x;
            let label = painter.layout_no_wrap(label.clone(), sans(10.0), MUTED).size().x;
            value.max(label) + 18.0
        })
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let gaps = BETWEEN * (boxes.len() as f32 - 1.0);
    let stretch = (rect.width() - gaps) / needs.iter().sum::<f32>();
    let mut left = rect.left();
    for ((value, label), need) in boxes.iter().zip(needs) {
        let area = Rect::from_min_size(pos2(left, rect.top()), vec2(need * stretch, rect.height()));
        left = area.right() + BETWEEN;
        card(painter, area, ROW, LINE);
        let room = area.width() - 10.0;
        for (text, size, colour, y) in [(value, 14.0, BRIGHT, -7.0), (label, 10.0, MUTED, 10.0)] {
            let line = shrunk(painter, text, sans(size), colour, room);
            painter.galley(area.center() + vec2(0.0, y) - line.size() / 2.0, line, colour);
        }
    }
}

/// A pool with a tile for each of its blueprints. Returns the one the player wants to see.
fn pool_of(
    ui: &mut Ui,
    title: &str,
    pool: usize,
    facts: &Facts,
    marks: &Marks,
    stash: &mut Stash,
) -> Option<String> {
    const TILE: f32 = 40.0;
    const BETWEEN: f32 = 5.0;
    let pool = &facts.pools[pool];
    let mut prints = pool.prints.clone();
    prints.sort_by_key(|p| marks.0[*p]);
    let tally = marks.tally(&prints);
    let width = ui.available_width();
    let across = if width > 540.0 { 3 } else { 2 };
    let lines = prints.len().div_ceil(across);
    #[allow(clippy::cast_precision_loss)]
    let height = 25.0 + lines as f32 * (TILE + BETWEEN) + 5.0;
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if !ui.is_rect_visible(area) {
        return None;
    }
    let own = &mut ui.new_child(UiBuilder::new().max_rect(area));
    let mut rest = heading(own, area, title, None);
    // Two colours, which a heading's note can't have.
    let painter = ui.painter_at(area);
    let at = pos2(area.right(), area.top() + 8.5);
    let left = match (tally.missing, pool.chance < 1.0) {
        (0, _) => "ALL OF THEM".to_owned(),
        (n, false) => format!("{n} STILL MISSING"),
        (n, true) => format!("{n} STILL MISSING · {:.0}% OF THE TIME", pool.chance * 100.0),
    };
    let left = put(
        &painter,
        at,
        Align2::RIGHT_CENTER,
        &left,
        sans(11.5),
        MUTED,
        240.0,
    );
    let mine = format!("{} YOURS  · ", tally.mine);
    let at = pos2(left.left() - 3.0, at.y);
    put(
        &painter,
        at,
        Align2::RIGHT_CENTER,
        &mine,
        sans(11.5),
        if tally.mine > 0 { ON } else { DIM },
        90.0,
    );

    let mut wanted = None;
    for line in prints.chunks(across) {
        let strip = take(&mut rest, TILE, BETWEEN);
        for (i, print) in line.iter().enumerate() {
            let blueprint = &facts.blueprints[*print];
            if tile(
                ui,
                cell(strip, BETWEEN, across, i),
                blueprint,
                marks.0[*print],
                stash,
            ) {
                wanted = Some(blueprint.name.clone());
            }
        }
    }
    wanted
}

/// A blueprint in a pool. Its star is a key of its own. Returns whether the rest was touched.
fn tile(ui: &Ui, area: Rect, blueprint: &Blueprint, mark: Mark, stash: &mut Stash) -> bool {
    let (fill, edge) = match mark {
        Mark::Hunted => (AMBER_FILL, AMBER),
        Mark::Missing => (ROW, LINE),
        Mark::Mine => (ON_TRACK, ON.gamma_multiply(0.7)),
    };
    let response = bare(ui, area, ("print", &blueprint.name), &blueprint.name, Look::Plain);
    let painter = ui.painter_at(area);
    let pressed = response.is_pointer_button_down_on();
    card(
        &painter,
        area,
        if pressed { TEAL } else { fill },
        if response.hovered() { BRIGHT } else { edge },
    );
    let sign = area.with_min_x(area.right() - 32.0);
    if mark == Mark::Mine {
        tick(&painter, sign.center(), 11.0, ON);
    } else {
        let hunted = mark == Mark::Hunted;
        if ui
            .interact(
                sign,
                ui.scope_id().with(("star", &blueprint.name)),
                Sense::click(),
            )
            .clicked()
        {
            stash.toggle_hunt(&blueprint.name);
        }
        let colour = if hunted { AMBER } else { MUTED };
        star(&painter, sign.center(), 8.0, colour, hunted);
    }
    let mut right = sign.left();
    if let Some(grade) = blueprint.grade() {
        right = badge(&painter, pos2(right, area.center().y), grade).left() - 5.0;
    }
    let at = pos2(area.left() + 9.0, area.center().y + 2.0);
    let room = right - at.x - 2.0;
    put(
        &painter,
        at,
        Align2::LEFT_BOTTOM,
        &blueprint.name,
        sans(13.5),
        BRIGHT,
        room,
    );
    let what = put(
        &painter,
        at,
        Align2::LEFT_TOP,
        &blueprint.what(),
        sans(10.0),
        MUTED,
        room,
    );
    let (word, colour) = match mark {
        Mark::Hunted => (" · HUNTED", AMBER),
        Mark::Missing => return response.clicked(),
        Mark::Mine => (" · YOURS", ON),
    };
    let left = room - what.width();
    if left > 34.0 {
        put(
            &painter,
            what.right_top(),
            Align2::LEFT_TOP,
            word,
            sans(10.0),
            colour,
            left,
        );
    }
    response.clicked()
}

/// All that a mission asks for: a line for each thing, or for each order if it is one of several.
fn wants(ui: &mut Ui, orders: &[&[Want]]) {
    const LINE_HIGH: f32 = 24.0;
    let note = match orders.len() {
        1 => "ALL OF THESE".to_owned(),
        n => format!("ONE OF THESE {n}"),
    };
    let width = ui.available_width();
    let single = orders.len() == 1;
    let across = if single && width > 420.0 { 2 } else { 1 };
    let lines = if single {
        orders[0].len().div_ceil(across)
    } else {
        orders.len()
    };
    #[allow(clippy::cast_precision_loss)]
    let height = 25.0 + lines as f32 * LINE_HIGH + 6.0;
    let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let own = &mut ui.new_child(UiBuilder::new().max_rect(area));
    let mut rest = heading(own, area, "WHAT IT WANTS", Some((&note, DIM)));
    let painter = ui.painter_at(area);
    let under = |area: Rect| {
        let line = [
            area.left_bottom() - vec2(0.0, 0.5),
            area.right_bottom() - vec2(0.0, 0.5),
        ];
        painter.line_segment(line, eframe::egui::Stroke::new(1.0, FAINT));
    };
    if single {
        for line in orders[0].chunks(across) {
            let strip = take(&mut rest, LINE_HIGH, 0.0);
            for (i, want) in line.iter().enumerate() {
                let area = cell(strip, 14.0, across, i);
                under(area);
                let at = area.right_center();
                let much = put(
                    &painter,
                    at,
                    Align2::RIGHT_CENTER,
                    &want.much(),
                    mono(12.5),
                    BRIGHT,
                    90.0,
                );
                let at = area.left_center() + vec2(2.0, 0.0);
                put(
                    &painter,
                    at,
                    Align2::LEFT_CENTER,
                    &want.name,
                    sans(13.0),
                    BRIGHT,
                    much.left() - at.x - 8.0,
                );
            }
        }
        return;
    }
    for order in orders {
        let area = take(&mut rest, LINE_HIGH, 0.0);
        under(area);
        let things: Vec<String> = order
            .iter()
            .map(|w| format!("{} {}", w.much(), w.name).trim().to_owned())
            .collect();
        let at = area.left_center() + vec2(2.0, 0.0);
        put(
            &painter,
            at,
            Align2::LEFT_CENTER,
            &things.join("  ·  "),
            sans(12.5),
            BRIGHT,
            area.width() - 4.0,
        );
    }
}

/// What the player has to do now for the contract they track.
fn right_now(
    ui: &mut Ui,
    frame: &TelemetryStreamResponse,
    contract: &TrackedContract,
    details: &ContractDetails,
) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0 + 104.0 + 9.0), Sense::hover());
    let own = &mut ui.new_child(UiBuilder::new().max_rect(area));
    let body = heading(own, area, "RIGHT NOW", Some(("THE ONE YOU TRACK", DIM)));
    let body = body.with_max_y(area.bottom() - 9.0);
    let painter = ui.painter_at(area);
    card(&painter, body, ROW, CYAN);
    let inner = body.shrink2(vec2(10.0, 8.0));
    put(
        &painter,
        inner.min,
        Align2::LEFT_TOP,
        "DO THIS",
        sans(10.0),
        MUTED,
        inner.width(),
    );
    let objective = details
        .current_objective
        .as_ref()
        .map_or("—", |o| o.text.as_str());
    let text = paragraph(&painter, objective, sans(14.5), BRIGHT, inner.width(), 2);
    painter.galley(inner.min + vec2(0.0, 13.0), text, BRIGHT);
    let (done, total) = (details.objectives_completed, details.objectives_total);
    let y = inner.bottom() - 16.0;
    let steps = if contract.pending() {
        "UPDATING…".to_owned()
    } else {
        format!("{done} OF {total} DONE")
    };
    let steps = put(
        &painter,
        pos2(inner.left(), y),
        Align2::LEFT_CENTER,
        &steps,
        sans(11.5),
        MUTED,
        inner.width() * 0.5,
    );
    if let Some((left, seconds)) = time_left(frame, details) {
        let colour = if seconds < 300 { AMBER } else { BRIGHT };
        let at = pos2(inner.right(), y);
        let time = put(
            &painter,
            at,
            Align2::RIGHT_CENTER,
            &left,
            mono(13.5),
            colour,
            inner.width() * 0.4,
        );
        if time.left() - steps.right() > 70.0 {
            put(
                &painter,
                pos2(time.left() - 5.0, y),
                Align2::RIGHT_CENTER,
                "TIME LEFT",
                sans(10.0),
                MUTED,
                60.0,
            );
        }
    }
    let track = inner.with_min_y(inner.bottom() - 4.0);
    painter.rect_filled(track, CornerRadius::same(2), STRIP);
    if total > 0 {
        #[allow(clippy::cast_precision_loss)]
        let share = (done as f32 / total as f32).clamp(0.0, 1.0);
        let done = track.with_max_x(track.left() + track.width() * share);
        painter.rect_filled(done, CornerRadius::same(2), CYAN);
    }
}

/// What the tracked contract asks for, with a key that puts the ores of it in the mining targets.
fn it_wants(ui: &mut Ui, order: &[Want], facts: &Facts, stash: &mut Stash) {
    const LINE_HIGH: f32 = 34.0;
    let mut ores: Vec<&str> = order
        .iter()
        .map(Want::ore)
        .filter(|o| facts.rock_of(o).is_some())
        .collect();
    ores.dedup();
    #[allow(clippy::cast_precision_loss)]
    let height = 25.0 + order.len() as f32 * LINE_HIGH + if ores.is_empty() { 0.0 } else { 52.0 } + 8.0;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let own = &mut ui.new_child(UiBuilder::new().max_rect(area));
    let mut rest = heading(own, area, "WHAT IT WANTS", None);
    let painter = ui.painter_at(area);
    for want in order {
        let line = take(&mut rest, LINE_HIGH, 0.0);
        let foot = [
            line.left_bottom() - vec2(0.0, 0.5),
            line.right_bottom() - vec2(0.0, 0.5),
        ];
        painter.line_segment(foot, eframe::egui::Stroke::new(1.0, FAINT));
        let y = line.center().y;
        let at = line.right_center() - vec2(3.0, 0.0);
        let much = put(
            &painter,
            at,
            Align2::RIGHT_CENTER,
            &want.much(),
            mono(14.0),
            BRIGHT,
            90.0,
        );
        let room = much.left() - line.left() - 10.0;
        let ore = facts.rock_of(want.ore()).is_some();
        // The game sells and wants an ore by its plain name once it is refined.
        let state = match want.amount {
            Some(Amount::Scu(_)) if ore && want.ore() == want.name => "REFINED",
            _ if ore => "AS MINED",
            _ => "",
        };
        if state.is_empty() {
            let at = pos2(line.left() + 3.0, y);
            put(
                &painter,
                at,
                Align2::LEFT_CENTER,
                &want.name,
                sans(14.0),
                BRIGHT,
                room,
            );
        } else {
            let at = pos2(line.left() + 3.0, y + 2.0);
            put(
                &painter,
                at,
                Align2::LEFT_BOTTOM,
                want.ore(),
                sans(14.0),
                BRIGHT,
                room,
            );
            put(&painter, at, Align2::LEFT_TOP, state, sans(10.0), MUTED, room);
        }
    }
    if ores.is_empty() {
        return;
    }
    let missing: Vec<&str> = ores.iter().copied().filter(|o| !stash.is_target(o)).collect();
    let area = Rect::from_min_size(rest.min + vec2(0.0, 7.0), vec2(rest.width(), 42.0));
    if missing.is_empty() {
        if key(
            ui,
            area,
            "targets",
            "IN MY MINING TARGETS",
            "TOUCH TO TAKE OUT",
            Look::Good,
        ) {
            ores.iter().for_each(|o| stash.toggle_target(o));
        }
    } else if key(
        ui,
        area,
        "targets",
        "ADD TO MY MINING TARGETS",
        "THE MINING PAGE THEN LOOKS FOR IT",
        Look::Opens,
    ) {
        missing.iter().for_each(|o| stash.toggle_target(o));
    }
}

/// What the tracked contract gives.
fn you_get(ui: &mut Ui, mission: &Mission, tally: Tally) {
    const LINE_HIGH: f32 = 27.0;
    let mut lines = Vec::new();
    if tally.all() > 0 {
        let (text, colour) = match tally.missing {
            0 => (format!("you have all {}", tally.all()), ON),
            n => (format!("{n} of {} are new for you", tally.all()), AMBER),
        };
        lines.push(("Blueprints".to_owned(), text, colour));
    }
    if let Some(gains) = mission.gains {
        lines.push((
            format!("Standing with {}", name_of(&mission.giver)),
            format!("+{}", span(gains)),
            BRIGHT,
        ));
    }
    if let Some((name, n)) = &mission.scrip {
        lines.push((name.clone(), span(*n), BRIGHT));
    }
    if let Some(pays) = mission.pays {
        lines.push(("Pay".to_owned(), format!("{} aUEC", span(pays)), BRIGHT));
    }
    if lines.is_empty() {
        return;
    }
    #[allow(clippy::cast_precision_loss)]
    let height = 25.0 + lines.len() as f32 * LINE_HIGH + 4.0;
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let own = &mut ui.new_child(UiBuilder::new().max_rect(area));
    let mut rest = heading(own, area, "WHAT YOU CAN GET", None);
    let painter = ui.painter_at(area);
    for (name, value, colour) in lines {
        let line = take(&mut rest, LINE_HIGH, 0.0);
        let foot = [
            line.left_bottom() - vec2(0.0, 0.5),
            line.right_bottom() - vec2(0.0, 0.5),
        ];
        painter.line_segment(foot, eframe::egui::Stroke::new(1.0, FAINT));
        let at = line.right_center() - vec2(3.0, 0.0);
        let value = put(
            &painter,
            at,
            Align2::RIGHT_CENTER,
            &value,
            sans(13.0),
            colour,
            line.width() * 0.6,
        );
        let at = line.left_center() + vec2(3.0, 0.0);
        put(
            &painter,
            at,
            Align2::LEFT_CENTER,
            &name,
            sans(12.5),
            MUTED,
            value.left() - at.x - 8.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::demo;
    use crate::facts::tests::facts;
    use crate::panel::tests::Screen;
    use crate::touch::tests::finger;
    use sc_telemetry_proto::v1::ContractObjective;

    fn tracked(title: &str, giver: &str) -> TrackedContract {
        let details = ContractDetails {
            contract_id: "not one of the file's".to_owned(),
            title: title.to_owned(),
            giver_name: giver.to_owned(),
            current_objective: Some(ContractObjective {
                text: "Go somewhere and do something that takes many words to say".to_owned(),
            }),
            objectives_completed: 1,
            objectives_total: 2,
            ends_at_unix_ms: None,
        };
        TrackedContract {
            revision: 1,
            details: Some(Arc::new(details)),
            details_revision: 1,
        }
    }

    fn view<'a>(
        frame: &'a TelemetryStreamResponse,
        facts: &'a Facts,
        contract: Option<&'a TrackedContract>,
    ) -> View<'a> {
        View {
            frame,
            facts,
            contract,
        }
    }

    #[test]
    fn every_part_draws_in_every_size() {
        let facts = facts();
        let frame = demo::frame_at(80.0, 1);
        let several = tracked("Lrg. Purchase Order: Ship Mined Ore", "Shubin Interstellar");
        let unknown = tracked("Something Else", "Nobody");
        let waiting = TrackedContract {
            details: None,
            ..several.clone()
        };
        for size in Screen::SIZES {
            let screen = Screen::new(size);
            let (mut page, mut stash) = (Missions::default(), demo::stash(0));
            let draw = |page: &mut Missions, stash: &mut Stash, contract| {
                screen.draw(Vec::new(), |ui| {
                    page.page(ui, &view(&frame, &facts, contract), stash);
                });
            };
            draw(&mut page, &mut stash, Some(&unknown));
            draw(&mut page, &mut stash, Some(&several));
            assert_eq!(page.found().map(|f| f.missions.len()), Some(2));
            page.which = 1;
            page.go(At::Tracked);
            for contract in [Some(&several), Some(&unknown), Some(&waiting), None] {
                draw(&mut page, &mut stash, contract);
            }
            page.go(At::Hunt);
            draw(&mut page, &mut stash, None);
            draw(&mut page, &mut Stash::default(), None);
            for others in [false, true] {
                stash.set_other_missions(others);
                page.go(At::All);
                for giver in givers(&facts, &Marks::of(&facts, &stash), others) {
                    page.giver = Some(giver.name.to_owned());
                    let first = &facts.missions[giver.missions[0]];
                    for rank in ranks_of(&facts, &Marks::of(&facts, &stash), &giver, None)
                        .iter()
                        .take(2)
                    {
                        stash.set_rank(&rank.key(giver.name), Some(&first.rank));
                        page.open = Some(rank.key(rank.name));
                    }
                    draw(&mut page, &mut stash, None);
                }
            }
            for mission in (0..facts.missions.len()).step_by(23) {
                page.chosen = Some(mission);
                draw(&mut page, &mut stash, None);
            }
            page.open(0, &facts.blueprints[0].name);
            draw(&mut page, &mut stash, None);
            page.typing = true;
            page.at = Some(At::All);
            for search in ["", "VIP", "NO SUCH THING"] {
                page.search = search.to_owned();
                draw(&mut page, &mut stash, None);
            }
            assert!(page.typing());
            page.leave();
            assert!(!page.typing());
            draw(&mut page, &mut stash, None);
        }
    }

    #[test]
    fn it_opens_on_the_tracked_mission_until_the_player_touches_something() {
        let facts = facts();
        let frame = TelemetryStreamResponse::default();
        let screen = Screen::new(Screen::SIZES[0]);
        let contract = tracked("Tricky Ambush", "Eckhart Security");
        let mut stash = Stash::default();
        let mut step = |page: &mut Missions, contract, events| {
            screen.draw(events, |ui| {
                page.page(ui, &view(&frame, &facts, contract), &mut stash);
            });
        };
        // On a heading, away from every key: a finger reaches a little beyond where it lands.
        let nowhere = pos2(310.0, 62.0);
        let mut page = Missions::default();
        step(&mut page, None, Vec::new());
        assert_eq!(page.at, None);
        step(&mut page, None, finger(nowhere, true));
        assert_eq!(page.at, Some(At::All), "what it showed");
        step(&mut page, Some(&contract), finger(nowhere, false));
        assert_eq!(page.at, Some(At::All), "and stays at");
        let mut page = Missions::default();
        step(&mut page, None, Vec::new());
        step(&mut page, Some(&contract), Vec::new());
        step(&mut page, Some(&contract), finger(nowhere, true));
        assert_eq!(page.at, Some(At::Tracked));
    }

    #[test]
    fn a_finger_goes_back_to_the_blueprint() {
        let facts = facts();
        let frame = TelemetryStreamResponse::default();
        let screen = Screen::new(Screen::SIZES[0]);
        let (mut page, mut stash) = (Missions::default(), Stash::default());
        page.open(0, "Mirage");
        let mut asked = None;
        for events in [
            Vec::new(),
            finger(pos2(60.0, 20.0), true),
            finger(pos2(60.0, 20.0), false),
        ] {
            screen.draw(events, |ui| {
                let came = page.page(ui, &view(&frame, &facts, None), &mut stash);
                asked = asked.take().or(came);
            });
        }
        assert_eq!(asked.as_deref(), Some("Mirage"));
    }

    #[test]
    fn what_the_player_has_of_a_mission_is_counted() {
        let facts = facts();
        let mut stash = Stash::default();
        let index = facts
            .missions
            .iter()
            .position(|m| m.title == "VIP Client Needs Protection" && m.giver == "Eckhart Security")
            .expect("in the file");
        let mission = &facts.missions[index];
        let count = |stash: &Stash| Marks::of(&facts, stash).tally(&mission.prints);
        assert_eq!(count(&stash).text(), "0 OF 16");
        let named = |i: usize| &facts.blueprints[mission.prints[i]];
        stash.tell(named(0), true);
        stash.toggle_hunt(&named(1).name);
        // One that they have is no longer hunted for here.
        stash.toggle_hunt(&named(0).name);
        let tally = count(&stash);
        assert_eq!((tally.mine, tally.hunted, tally.missing), (1, 1, 15));
        let hunt = for_the_hunt(&facts, &Marks::of(&facts, &stash));
        assert!(hunt.contains(&index));
        for mission in hunt {
            assert!(
                facts.missions[mission]
                    .prints
                    .contains(&facts.missions[index].prints[1])
            );
        }
    }

    #[test]
    fn the_list_has_the_others_only_if_the_player_wants_them() {
        let facts = facts();
        let marks = Marks::of(&facts, &Stash::default());
        let some = givers(&facts, &marks, false);
        let all = givers(&facts, &marks, true);
        assert!(some.iter().all(|g| g.tally.all() > 0));
        assert!(all.len() > some.len());
        let count = |of: &[Giver<'_>]| of.iter().map(|g| g.missions.len()).sum::<usize>();
        assert_eq!(count(&all), facts.missions.len());
        assert_eq!(count(&some), listed(&facts, false).count());
        assert_eq!(
            some[0].name, all[0].name,
            "those of the most blueprints stay first"
        );
    }

    #[test]
    fn ranks_go_up_within_each_kind_of_work() {
        let facts = facts();
        let marks = Marks::of(&facts, &Stash::default());
        let givers = givers(&facts, &marks, true);
        let of = |name: &str| givers.iter().find(|g| g.name == name).expect("in the file");
        for giver in &givers {
            let ranks = ranks_of(&facts, &marks, giver, None);
            let order: Vec<_> = ranks
                .iter()
                .map(|r| (r.name.is_empty(), r.ladder, r.rep))
                .collect();
            assert!(order.is_sorted(), "{}: {order:?}", giver.name);
            let shown: usize = ranks.iter().map(|r| r.missions.len()).sum();
            assert_eq!(shown, giver.missions.len());
        }
        let eckhart = ranks_of(&facts, &marks, of("Eckhart Security"), Some("Contractor"));
        let titles: Vec<_> = eckhart.iter().map(Rank::title).collect();
        assert_eq!(titles[..3], ["APPLICANT", "JR. CONTRACTOR", "CONTRACTOR"]);
        assert!(titles.contains(&"JR. SECURITY CONTRACTOR".to_owned()));
        assert!(eckhart[0].shown < eckhart[0].missions.len());
        assert_eq!(eckhart[2].shown, eckhart[2].missions.len(), "the open one");
        let covalex = ranks_of(&facts, &marks, of("Covalex Independent Contractors"), None);
        assert!(covalex.iter().any(|r| r.title() == "HAULING · ROOKIE"));
        assert!(covalex.iter().any(|r| r.key("X") == "X/Hauling"));
    }

    #[test]
    fn a_search_finds_missions_by_all_there_is_to_them() {
        let facts = facts();
        let titles = |search: &str| {
            let found = search_for(&facts, search);
            found
                .into_iter()
                .map(|m| facts.missions[m].title.as_str())
                .collect::<Vec<_>>()
        };
        assert!(titles("CLIENT VIP").contains(&"VIP Client Needs Protection"));
        assert!(titles("ECKHART AMBUSH").contains(&"Tricky Ambush"));
        // By what it gives, and by what it asks for.
        assert!(titles("MIRAGE").contains(&"VIP Client Needs Protection"));
        assert!(titles("AGRICIUM").contains(&"Lrg. Purchase Order: Ship Mined Ore"));
        assert!(titles("NO SUCH THING").is_empty());
        assert!(titles(" ").is_empty());
    }
}

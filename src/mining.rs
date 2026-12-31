//! The MINING page: what a rock is by its scan number, whether the player's lasers break it and
//! what would help, which ores they are after, and what is in the hold and at the refinery.
//!
//! The telemetry has none of this. The scan number comes from a program that reads it off the
//! screen ([`crate::scan`]) or from the player's finger, and so do the rock's mass and resistance.
//! Nothing here sends the game anything.

use eframe::egui::{Align2, Color32, CornerRadius, Rect, ScrollArea, Sense, Stroke, Ui, pos2, vec2};
use sc_telemetry_proto::v1::TelemetryStreamResponse;

use crate::breaking::{self, Deposit, Fitted, Takes, Verdict};
use crate::control::ship;
use crate::facts::{By, Facts, Gadget, Match, Miner, PER_KG, Rock, scu};
use crate::gear::{self, Reading};
use crate::panel::{
    AMBER_FILL, Counts, Look, Pad, Sure, Typed, bare, card, cell, columns, key, key_with, page_size, put,
    row_key, rows, star, take,
};
use crate::read;
use crate::scan::{Gear, Hud, Measured, Reader};
use crate::stash::{Head, Job, Stash};
use crate::theme::{AMBER, BRIGHT, CYAN, DIM, FAINT, LINE, MUTED, ON, ON_TRACK, RED, ROW, STRIP, mono, sans};
use crate::tiles::{heading, thousands};
use crate::widgets::{paragraph, pips_of, shrunk};

/// The page's height where the window leaves it less: then it scrolls.
const LEAST: f32 = 372.0;
/// Narrower than this, what the player is after goes under the rest.
const NARROW: f32 = 740.0;
const GAP: f32 = 12.0;
/// The scan number of a wreck.
const WRECK: u32 = 2000;
/// More of them together don't happen.
const MOST_WRECKS: u32 = 15;
const RED_FILL: Color32 = Color32::from_rgb(0x22, 0x0a, 0x10);

/// What the page draws from.
pub struct View<'a> {
    pub frame: &'a TelemetryStreamResponse,
    pub facts: &'a Facts,
    pub reader: &'a Reader,
    /// The time in Unix milliseconds.
    pub now: i64,
}

/// What a number is typed for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Field {
    Scan,
    Mass,
    Resistance,
    Instability,
    /// More of an ore into the hold.
    Add(String),
    /// How much of an ore is in the hold.
    Hold(String),
    /// What the refinery gives of the new job's ore.
    Job(usize),
    JobTime,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Sheet {
    #[default]
    Rock,
    Cargo,
    Lasers,
}

/// A refinery job that isn't started yet.
#[derive(Clone, Debug, Default)]
struct Draft {
    ores: Vec<(String, f64)>,
    minutes: Option<u32>,
}

#[derive(Default)]
pub struct Mining {
    sheet: Sheet,
    /// The scan number shown, read or typed.
    number: Option<u32>,
    /// The number last read. Only another one takes the place of what the player typed.
    read: Option<u32>,
    /// An ore the player touched in the list, shown until there is another number.
    picked: Option<usize>,
    mass: Option<f64>,
    resistance: Option<f64>,
    instability: Option<f64>,
    /// The rock last read off the mining HUD, without the laser. Only another one takes the place of what the player
    /// typed.
    measured: Option<Measured>,
    /// The gadget on the rock.
    gadget: Option<String>,
    pad: Option<(Field, Pad)>,
    /// The pad came from the one before it, and goes on to the next.
    in_turn: bool,
    /// The last kind of rock shown, which the mass and the rest are of.
    kind: Option<usize>,
    /// The scan number before the player typed another.
    before: Option<u32>,
    /// All ores are listed, not only those the player is after.
    all: bool,
    /// On the sheet of lasers: the seat, and 0 for its laser or the number of a module's slot.
    seat: usize,
    slot: usize,
    /// The player is choosing an ore for the hold.
    adding: bool,
    draft: Option<Draft>,
    sure: Sure,
    /// The vehicle last seen, so that each is only taken over once.
    class: String,
    /// The seat last seen, and since when the player sits there, in Unix milliseconds.
    sits: String,
    since: i64,
    /// What the mining HUD named last at this seat, and what that came to.
    gear: Option<(Gear, Reading)>,
    /// The player is on Nyx I, or was when the game last said where they are.
    on_nyx: bool,
}

/// The rock without what the laser does to it: the sum on this page adds that by itself.
fn by_itself(rock: &Measured, facts: &Facts, stash: &Stash) -> Measured {
    let heads = stash.miner(facts).map(|m| stash.heads(m)).unwrap_or_default();
    let lasers: Vec<_> = heads.iter().filter_map(|h| Fitted::of(facts, h)).collect();
    let mut rock = rock.clone();
    if let Some(change) = rock.resistance_change.take() {
        rock.resistance = breaking::own(rock.resistance, change, &lasers, |e| e.resistance).round();
    }
    if let (Some(of), Some(change)) = (rock.instability, rock.instability_change.take()) {
        let own = breaking::own(of, change, &lasers, |e| e.instability);
        rock.instability = Some((own * 100.0).round() / 100.0);
    }
    rock
}

/// The numbers are the same. A letter of a word may be read otherwise the next time.
fn same(a: &Measured, b: &Measured) -> bool {
    (a.mass, a.resistance, a.instability) == (b.mass, b.resistance, b.instability)
}

/// The kinds of a match that share its number and count.
struct Found {
    matches: Vec<Match>,
    /// The number isn't all typed, or was picked from the list.
    note: (&'static str, Color32),
}

impl Mining {
    /// Whether the player is typing, so that no key picks a page.
    pub fn typing(&self) -> bool {
        self.pad.is_some()
    }

    /// Puts away what the player was typing.
    pub fn leave(&mut self) {
        self.pad = None;
        self.in_turn = false;
    }

    /// Takes over where the player is, and the vehicle they sit in, if it mines.
    /// `now` is in Unix milliseconds.
    pub fn board(&mut self, frame: &TelemetryStreamResponse, facts: &Facts, stash: &mut Stash, now: i64) {
        self.on_nyx = read::on_nyx(frame).unwrap_or(self.on_nyx);
        let state = frame.actor.as_ref().and_then(|a| a.state.as_ref());
        let sits = state.map_or("", |s| s.seat_name.as_str());
        if sits != self.sits {
            sits.clone_into(&mut self.sits);
            (self.since, self.gear) = (now, None);
            if let Some(miner) = miner_of(facts, &self.class)
                && !sits.is_empty()
            {
                (self.seat, self.slot) = (seat_of(sits, miner), 0);
            }
        }
        if let Some(ship) = ship(frame)
            && ship.class_name != self.class
        {
            self.class.clone_from(&ship.class_name);
            (self.since, self.gear) = (now, None);
            if let Some(miner) = miner_of(facts, &self.class) {
                stash.set_miner(&miner.name);
                (self.seat, self.slot) = (seat_of(&self.sits, miner), 0);
            }
        }
    }

    /// Takes over the number that was read. What the player typed stays until there is another.
    pub fn hear(&mut self, reader: &Reader, facts: &Facts, stash: &Stash) {
        if !stash.auto_read() {
            self.read = None;
        } else if let Some(number) = reader.number()
            && self.read != Some(number)
            && !matches!(self.pad, Some((Field::Scan, _)))
        {
            self.read = Some(number);
            self.show(Some(number), facts);
        }
    }

    /// Whether the player sits in a vehicle that mines.
    pub fn aboard(&self, facts: &Facts) -> bool {
        miner_of(facts, &self.class).is_some()
    }

    /// Takes over the laser and modules that the mining HUD names at the seat the player is in. What
    /// it named before they sat down there is of another seat.
    pub fn fit(&mut self, gear: &Gear, facts: &Facts, stash: &mut Stash) {
        let news = self.gear.as_ref().is_none_or(|(last, _)| last != gear);
        if !news || gear.at < self.since || !stash.auto_read() {
            return;
        }
        let Some(miner) = miner_of(facts, &self.class) else {
            return;
        };
        let reading = gear::reading(gear, facts, miner);
        if let Reading::Fitted(head) = &reading {
            stash.see(miner, seat_of(&self.sits, miner), head.clone());
        }
        self.gear = Some((gear.clone(), reading));
    }

    /// Takes over the rock that was read off the mining HUD, so that nobody has to type it.
    pub fn see(&mut self, hud: &Hud, facts: &Facts, stash: &Stash) {
        if !stash.auto_read() {
            self.measured = None;
            return;
        }
        let Some(rock) = hud.rock().map(|rock| by_itself(rock, facts, stash)) else {
            return;
        };
        let typing = matches!(
            self.pad,
            Some((Field::Mass | Field::Resistance | Field::Instability, _))
        );
        if typing || self.measured.as_ref().is_some_and(|m| same(m, &rock)) {
            return;
        }
        if self.mass != Some(rock.mass) {
            self.gadget = None;
        }
        (self.mass, self.resistance) = (Some(rock.mass), Some(rock.resistance));
        self.instability = rock.instability;
        self.measured = Some(rock);
    }

    /// What was read, while the page still shows that and nothing the player typed since.
    fn as_read(&self) -> Option<&Measured> {
        self.measured.as_ref().filter(|m| {
            (self.mass, self.resistance, self.instability)
                == (Some(m.mass), Some(m.resistance), m.instability)
        })
    }

    /// Shows a scan number. The mass and the rest that were typed for a rock of another kind go.
    fn show(&mut self, number: Option<u32>, facts: &Facts) {
        let kind = number.and_then(|n| Some(facts.identify(n, self.on_nyx).first()?.rock));
        if kind.is_some() {
            if self.kind.is_some() && self.kind != kind {
                (self.mass, self.resistance, self.instability) = (None, None, None);
                (self.gadget, self.measured) = (None, None);
            }
            self.kind = kind;
        }
        self.number = number;
        self.picked = None;
    }

    /// Fills the page for the demo.
    pub fn example(&mut self) {
        self.mass = Some(7000.0);
        self.resistance = Some(36.0);
        self.instability = Some(214.0);
    }

    pub fn page(&mut self, ui: &mut Ui, view: &View<'_>, stash: &mut Stash) {
        ScrollArea::vertical()
            .id_salt("mining")
            .auto_shrink(false)
            .show(ui, |ui| {
                let narrow = ui.available_width() < NARROW && self.sheet == Sheet::Rock;
                let one = ui.available_height().max(LEAST);
                let needs = if narrow { one + GAP + LEAST * 0.8 } else { LEAST };
                let size = page_size(ui, needs);
                let (room, _) = ui.allocate_exact_size(size, Sense::hover());
                match self.sheet {
                    Sheet::Rock if narrow => {
                        let above = room.with_max_y(room.top() + one);
                        let [left, right] = columns(above, GAP, [1.0, 1.08]);
                        self.left(ui, left, view, stash);
                        self.rock(ui, right, view, stash);
                        let below = room.with_min_y(above.bottom() + GAP);
                        self.after(ui, below, view, stash);
                    }
                    Sheet::Rock => {
                        let [left, middle, right] = columns(room, GAP, [1.0, 1.08, 0.98]);
                        self.left(ui, left, view, stash);
                        self.rock(ui, middle, view, stash);
                        self.after(ui, right, view, stash);
                    }
                    Sheet::Cargo => self.cargo(ui, room, view, stash),
                    Sheet::Lasers => self.lasers(ui, room, view, stash),
                }
            });
    }

    fn open_pad(&mut self, field: Field) {
        let text = |n: Option<f64>| n.map(scu).unwrap_or_default();
        let draft = self.draft.clone().unwrap_or_default();
        let pad = match &field {
            Field::Scan => {
                self.before = self.number;
                let was = self.number.map(|n| n.to_string()).unwrap_or_default();
                Pad::new("SCAN NUMBER", "", Counts::Whole(6), &was)
            }
            Field::Mass => Pad::new("MASS", "kg", Counts::Decimal(8), &text(self.mass)),
            Field::Resistance => Pad::new("RESISTANCE", "%", Counts::Decimal(5), &text(self.resistance)),
            Field::Instability => Pad::new("INSTABILITY", "", Counts::Decimal(7), &text(self.instability)),
            Field::Add(ore) => Pad::new(
                format!("MORE {}", ore.to_uppercase()),
                "SCU",
                Counts::Decimal(6),
                "",
            ),
            Field::Hold(ore) => Pad::new(ore.to_uppercase(), "SCU", Counts::Decimal(6), ""),
            Field::Job(i) => {
                let ore = draft.ores.get(*i).cloned().unwrap_or_default();
                Pad::new(ore.0.to_uppercase(), "SCU", Counts::Decimal(6), &scu(ore.1))
            }
            Field::JobTime => Pad::new("HOURS AND MINUTES", "", Counts::Time, ""),
        };
        self.pad = Some((field, pad));
    }

    /// Draws the pad, and takes what is typed.
    fn type_in(&mut self, ui: &mut Ui, rect: Rect, facts: &Facts, stash: &mut Stash) {
        let Some((field, mut pad)) = self.pad.take() else {
            return;
        };
        let body = heading(ui, rect, "TYPE THE NUMBER", None);
        // The game shows the three together, so one asks for the next.
        let next = match field {
            Field::Mass => Some(Field::Resistance),
            Field::Resistance if self.in_turn => Some(Field::Instability),
            _ => None,
        };
        let typed = pad.draw(ui, body, if next.is_some() { "NEXT" } else { "DONE" });
        let number = pad.number();
        if typed != Typed::Nothing {
            match &field {
                Field::Scan if typed == Typed::Changed => {
                    // Half a number is no other rock yet.
                    self.number = pad.text.parse().ok().filter(|n| *n > 0);
                    self.picked = None;
                }
                Field::Scan => {
                    let number = std::mem::replace(&mut self.number, self.before);
                    self.show(number, facts);
                }
                Field::Mass => self.mass = number.filter(|n| *n > 0.0),
                Field::Resistance => self.resistance = number.map(|n| n.min(100.0)),
                Field::Instability => self.instability = number,
                Field::Add(ore) => {
                    if let (Typed::Done, Some(n)) = (typed, number) {
                        stash.set_hold(ore, stash.in_hold(ore) + n);
                    }
                }
                Field::Hold(ore) => {
                    if let Some(n) = number {
                        stash.set_hold(ore, n);
                    }
                }
                Field::Job(i) => {
                    let ore = self.draft.as_mut().and_then(|d| d.ores.get_mut(*i));
                    if let (Some(ore), Some(n)) = (ore, number) {
                        ore.1 = n;
                    }
                }
                Field::JobTime => {
                    if let Some(draft) = &mut self.draft {
                        draft.minutes = pad.minutes().filter(|m| *m > 0);
                    }
                }
            }
        }
        match typed {
            Typed::Done => {
                self.in_turn = next.is_some();
                if let Some(next) = next {
                    self.open_pad(next);
                }
            }
            _ => self.pad = Some((field, pad)),
        }
    }

    // The rock.

    fn found(&self, facts: &Facts) -> Found {
        if let Some(rock) = self.picked {
            return Found {
                matches: vec![self.one(rock, facts)],
                note: ("FROM THE LIST", CYAN),
            };
        }
        let Some(number) = self.number else {
            return Found {
                matches: Vec::new(),
                note: ("", DIM),
            };
        };
        let exact = facts.identify(number, self.on_nyx);
        if !exact.is_empty() {
            return Found {
                matches: exact,
                note: ("EXACT MATCH", ON),
            };
        }
        if let Some((Field::Scan, pad)) = &self.pad {
            let mut best = facts.beginning(&pad.text, self.on_nyx);
            best.truncate(1);
            return Found {
                matches: best,
                note: ("BEST SO FAR", AMBER),
            };
        }
        Found {
            matches: Vec::new(),
            note: ("NO MATCH", AMBER),
        }
    }

    /// One rock of a kind, as it is where the player is.
    fn one(&self, rock: usize, facts: &Facts) -> Match {
        let nyx = self.on_nyx && facts.rocks[rock].nyx.is_some();
        Match { rock, count: 1, nyx }
    }

    /// What the rock takes for each kilogram, and whether it is one of Nyx I's.
    fn per_kg(&self, facts: &Facts, ship: bool) -> (f64, bool) {
        let number = self.found(facts).matches.first().copied();
        let named = self.as_read().and_then(|m| facts.rock_called(&m.name));
        let known = match (named, number) {
            // The number may still be another rock's.
            (Some(rock), of) if of.is_none_or(|m| m.rock != rock) => Some(self.one(rock, facts)),
            (_, of) => of,
        };
        let Some(of) = known else {
            let nyx = self.on_nyx && ship;
            return (if nyx { facts.nyx_per_kg() } else { PER_KG }, nyx);
        };
        let rock = &facts.rocks[of.rock];
        let nyx = of.nyx || self.on_nyx && rock.nyx.is_some();
        (rock.kind(nyx).per_kg, nyx)
    }

    fn left(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        if self.pad.is_some() {
            self.type_in(ui, rect, view.facts, stash);
        } else {
            self.breaking(ui, rect, view.facts, stash);
        }
    }

    fn breaking(&mut self, ui: &mut Ui, rect: Rect, facts: &Facts, stash: &mut Stash) {
        let note = match self.as_read() {
            Some(_) => ("READ OFF YOUR HUD", ON),
            None => ("TOUCH TO TYPE", DIM),
        };
        let mut rest = heading(ui, rect, "CAN I BREAK IT", Some(note));
        let boxes = take(&mut rest, 48.0, 5.0);
        let miner = stash.miner(facts).cloned();
        let (per_kg, nyx) = self.per_kg(facts, miner.as_ref().is_none_or(|m| m.size > 0));
        let mass = if nyx { "MASS · NYX I ROCK" } else { "MASS" };
        let numbers = [
            (mass, self.mass, "kg", Field::Mass),
            ("RESISTANCE", self.resistance, "%", Field::Resistance),
            ("INSTABILITY", self.instability, "", Field::Instability),
        ];
        for (area, (label, number, unit, field)) in
            columns(boxes, 5.0, [1.25, 1.0, 1.0]).into_iter().zip(numbers)
        {
            let look = if number.is_some() {
                Look::Plain
            } else {
                Look::Opens
            };
            let pressed = bare(ui, area, label, label, look).clicked();
            let painter = ui.painter_at(area);
            let room = area.width() - 14.0;
            let top = area.left_top() + vec2(7.0, 5.0);
            put(&painter, top, Align2::LEFT_TOP, label, sans(10.0), MUTED, room);
            let foot = area.left_bottom() + vec2(7.0, -3.0);
            match number {
                Some(n) => {
                    let unit = painter.layout_no_wrap(unit.to_owned(), sans(11.0), MUTED);
                    let text = shrunk(&painter, &long(n), mono(20.0), BRIGHT, room - unit.size().x - 4.0);
                    let end = foot.x + text.size().x + 4.0;
                    painter.galley(foot - vec2(0.0, text.size().y), text, BRIGHT);
                    painter.galley(pos2(end, foot.y - unit.size().y - 2.0), unit, MUTED);
                }
                None => {
                    put(
                        &painter,
                        foot,
                        Align2::LEFT_BOTTOM,
                        "TYPE",
                        sans(15.0),
                        CYAN,
                        room,
                    );
                }
            }
            if pressed {
                self.in_turn = false;
                self.open_pad(field);
            }
        }

        let heads = miner.as_ref().map(|m| stash.heads(m)).unwrap_or_default();
        let manned = heads.iter().enumerate().filter(|(_, h)| !h.out);
        let (seats, lasers): (Vec<usize>, Vec<Fitted<'_>>) = manned
            .filter_map(|(i, h)| Some((i, Fitted::of(facts, h)?)))
            .unzip();
        let rock = self.mass.zip(self.resistance);
        let rock = rock.map(|(mass, resistance)| Deposit {
            mass,
            resistance,
            per_kg,
        });

        let tall = (rest.height() - 190.0).clamp(76.0, 96.0);
        let verdict = take(&mut rest, tall, 7.0);
        self.verdict(ui, verdict, facts, rock, &lasers, &seats);

        let bar = take(&mut rest, 34.0, 8.0);
        let change = bar.with_min_x(bar.right() - 78.0);
        let name = bar.with_max_x(change.left() - 5.0);
        let painter = ui.painter_at(name);
        card(&painter, name, ROW, LINE);
        let (fitted, of) = summary(miner.as_ref(), &lasers);
        let room = name.width() - 14.0;
        let at = name.left_center() + vec2(7.0, 0.0);
        put(
            &painter,
            at + vec2(0.0, 3.0),
            Align2::LEFT_BOTTOM,
            &fitted,
            sans(13.0),
            BRIGHT,
            room,
        );
        let under = at + vec2(0.0, 2.0);
        put(&painter, under, Align2::LEFT_TOP, &of, sans(10.0), MUTED, room);
        let set = miner
            .as_ref()
            .map_or("", |m| if stash.by_hand(m) { "MANUAL" } else { "AUTO" });
        if key(ui, change, "change", "CHANGE", set, Look::Opens) {
            self.sheet = Sheet::Lasers;
        }

        let body = heading(ui, rest, "A GADGET ON THE ROCK", Some(("LASER IT TAKES", DIM)));
        let height = ((body.height() - 5.0) / 2.0).min(58.0);
        for (i, gadget) in facts.gadgets.iter().take(6).enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let y = body.top() + (i / 3) as f32 * (height + 5.0);
            let line = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), height));
            let area = cell(line, 5.0, 3, i % 3);
            let on = self.gadget.as_ref() == Some(&gadget.name);
            let takes = rock.and_then(|r| breaking::takes(r, &lasers, Some(gadget), false));
            let look = if on { Look::Chosen } else { Look::Plain };
            if bare(ui, area, &gadget.name, &gadget.name, look).clicked() {
                self.gadget = (!on).then(|| gadget.name.clone());
            }
            let painter = ui.painter_at(area);
            let (x, room) = (area.center().x, area.width() - 6.0);
            let name = gadget.name.to_uppercase();
            put(
                &painter,
                pos2(x, area.top() + 4.0),
                Align2::CENTER_TOP,
                &name,
                sans(12.0),
                BRIGHT,
                room,
            );
            if let Some(takes) = takes {
                let colour = verdict_colour(takes.verdict());
                let text = format!("{}%", takes.percent());
                let at = area.center() + vec2(0.0, 1.0);
                put(
                    &painter,
                    at,
                    Align2::CENTER_CENTER,
                    &text,
                    mono(15.0),
                    colour,
                    room,
                );
            }
            let words = breaking::in_words(&gadget.effects);
            let at = pos2(x, area.bottom() - 3.0);
            let colour = if on { BRIGHT } else { DIM };
            put(
                &painter,
                at,
                Align2::CENTER_BOTTOM,
                &words,
                sans(9.0),
                colour,
                room,
            );
        }
    }

    /// Whether the rock breaks, and what would help.
    fn verdict(
        &self,
        ui: &Ui,
        rect: Rect,
        facts: &Facts,
        rock: Option<Deposit>,
        lasers: &[Fitted<'_>],
        seats: &[usize],
    ) {
        let painter = ui.painter_at(rect);
        let inner = rect.shrink2(vec2(10.0, 6.0));
        let gadget = facts
            .gadgets
            .iter()
            .find(|g| Some(&g.name) == self.gadget.as_ref());
        let sum = rock.and_then(|r| Some((r, breaking::takes(r, lasers, gadget, false)?)));
        let Some((rock, takes)) = sum else {
            card(&painter, rect, ROW, LINE);
            let (title, text) = if lasers.is_empty() {
                ("NO LASER", "Set the laser you have, under CHANGE.")
            } else if self.mass.is_some() {
                (
                    "HOW HARD IS IT?",
                    "Type the resistance too. The game shows it by the mass.",
                )
            } else {
                (
                    "HOW HEAVY IS IT?",
                    "Type the mass and the resistance the game shows for the rock. SC Mining Overlay 0.4.0 reads them for you.",
                )
            };
            put(
                &painter,
                inner.min,
                Align2::LEFT_TOP,
                title,
                sans(19.0),
                CYAN,
                inner.width(),
            );
            let text = paragraph(&painter, text, sans(12.0), MUTED, inner.width(), 2);
            painter.galley(inner.min + vec2(0.0, 28.0), text, MUTED);
            return;
        };
        let is = takes.verdict();
        let game = self
            .as_read()
            .map(|m| m.verdict.as_str())
            .filter(|v| !v.is_empty());
        // The sum is only about power. The game may know better. Where it takes more than one laser,
        // it is right about the one at the player's seat.
        let doubt = is == Verdict::Yes && game == Some("IMPOSSIBLE") && one_is_enough(rock, lasers, gadget);
        let colour = if doubt { AMBER } else { verdict_colour(is) };
        let (title, fill) = match is {
            Verdict::Yes if doubt => ("ENOUGH POWER, BUT…", AMBER_FILL),
            Verdict::Yes => ("YOU CAN BREAK IT", ON_TRACK.gamma_multiply(0.6)),
            Verdict::Close => ("IT WILL BE CLOSE", AMBER_FILL),
            Verdict::No => ("CAN'T BREAK IT", RED_FILL),
        };
        card(&painter, rect, fill, colour.gamma_multiply(0.7));
        let edge = rect.with_max_x(rect.left() + 3.0);
        painter.rect_filled(edge, CornerRadius::same(1), colour);
        let percent = format!("{}%", takes.percent());
        let number = put(
            &painter,
            inner.right_top() - vec2(0.0, 1.0),
            Align2::RIGHT_TOP,
            &percent,
            mono(23.0),
            colour,
            inner.width() * 0.4,
        );
        let room = number.left() - inner.left() - 8.0;
        put(
            &painter,
            inner.min,
            Align2::LEFT_TOP,
            title,
            sans(19.0),
            BRIGHT,
            room,
        );

        let (advice, tone) = if doubt {
            ("The game calls it IMPOSSIBLE.".to_owned(), AMBER)
        } else {
            self.advice(facts, rock, &takes, lasers, seats, gadget.is_some())
        };
        let shaky = self.instability.map(|of| {
            let after = breaking::instability(of, lasers, gadget);
            format!(
                "Instability {} with your laser: {}",
                long(of),
                long(after.round())
            )
        });
        let game = game.filter(|_| !doubt).map(|word| {
            if lasers.len() > 1 {
                format!("At your seat the game says {word}.")
            } else {
                format!("The game says {word}.")
            }
        });
        let foot = match (game, shaky) {
            (Some(game), Some(shaky)) => Some(format!("{game} {shaky}")),
            (game, shaky) => game.or(shaky),
        };
        let track = Rect::from_min_max(
            pos2(inner.left(), rect.bottom() - 12.0),
            pos2(inner.right(), rect.bottom() - 6.0),
        );
        let text = paragraph(&painter, &advice, sans(12.0), tone, inner.width(), 2);
        let under = inner.top() + 26.0;
        let mut y = under + text.size().y;
        painter.galley(pos2(inner.left(), under), text, tone);
        if let Some(foot) = foot
            && y + 14.0 < track.top() - 2.0
        {
            put(
                &painter,
                pos2(inner.left(), y),
                Align2::LEFT_TOP,
                &foot,
                sans(11.0),
                MUTED,
                inner.width(),
            );
            y += 14.0;
        }
        if y > track.top() {
            return;
        }
        // The bar ends at one and a half times the laser, with a mark at all of it.
        #[allow(clippy::cast_possible_truncation)]
        let of = |percent: f64| track.left() + track.width() * (percent / 150.0).clamp(0.0, 1.0) as f32;
        painter.rect_filled(track, CornerRadius::same(3), STRIP);
        painter.rect_filled(track.with_max_x(of(takes.worst)), CornerRadius::same(3), colour);
        let mark = Rect::from_center_size(pos2(of(100.0), track.center().y), vec2(2.0, 11.0));
        painter.rect_filled(mark, 0, BRIGHT);
    }

    /// What to do about the rock, in a line or two, and its colour.
    #[allow(clippy::too_many_arguments)]
    fn advice(
        &self,
        facts: &Facts,
        rock: Deposit,
        takes: &Takes,
        lasers: &[Fitted<'_>],
        seats: &[usize],
        with_gadget: bool,
    ) -> (String, Color32) {
        let is = takes.verdict();
        if is != Verdict::Yes {
            if let Some(way) = breaking::way(rock, lasers, facts) {
                let modules = lasers.iter().flat_map(Fitted::active);
                let module = modules.map(|m| m.name.as_str()).next().unwrap_or_default();
                let help = match (way.gadget, way.active) {
                    (Some(g), true) => format!("{module} and a {}", g.name),
                    (Some(g), false) => format!("a {} on it", g.name),
                    (None, _) => format!("{module} on"),
                };
                return (format!("With {help} you can, at {}%.", way.takes.percent()), ON);
            }
            let most = breaking::heaviest(rock, takes);
            let text = if most >= 1.0 {
                let most = long(most);
                format!("No gadget is enough. At this resistance you can take a rock of up to {most} kg.")
            } else {
                "No gadget is enough. It takes a stronger laser, or another miner.".to_owned()
            };
            return (text, if is == Verdict::Close { AMBER } else { MUTED });
        }
        if takes.weak {
            let text = "Your laser's least is more than it takes. Use short bursts.";
            return (text.to_owned(), AMBER);
        }
        if lasers.len() > 1 {
            let gadget = facts
                .gadgets
                .iter()
                .find(|g| Some(&g.name) == self.gadget.as_ref());
            let set = breaking::fewest(rock, lasers, gadget).unwrap_or_default();
            let names: Vec<_> = set.iter().map(|i| SEATS[seats[*i].min(2)]).collect();
            let text = match names.len() {
                1 => format!("The {} laser alone is enough.", names[0]),
                n if n == lasers.len() => format!("It takes all {n} lasers."),
                _ => format!("The {} lasers are enough.", names.join(" and ")),
            };
            return (text, CYAN);
        }
        let text = if with_gadget {
            "With the gadget on it."
        } else {
            "With your laser alone."
        };
        (text.to_owned(), CYAN)
    }

    fn rock(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        let facts = view.facts;
        let found = self.found(facts);
        let mut rest = heading(ui, rect, "WHAT IS IT", Some(found.note));
        let top = take(&mut rest, 46.0, 6.0);
        let auto = top.with_min_x(top.right() - (top.width() * 0.3).clamp(84.0, 100.0));
        let number = top.with_max_x(auto.left() - 6.0);
        self.scan_box(ui, number);
        let on = stash.auto_read();
        let (word, colour, look) = match view.reader {
            _ if !on => ("OFF", MUTED, Look::Plain),
            Reader::Missing => ("NO READER", AMBER, Look::Plain),
            Reader::Looking(_) => ("LOOKING", ON, Look::Good),
            Reader::Reads(..) => ("ON", ON, Look::Good),
        };
        if key_with(ui, auto, "auto-read", "AUTO-READ", (word, Some(colour)), look) {
            stash.set_auto_read(!on);
        }

        let Some(first) = found.matches.first().copied() else {
            self.no_rock(ui, rest, view, stash);
            return;
        };
        let rock = &facts.rocks[first.rock];
        let name = take(&mut rest, 80.0, 8.0);
        if rock.by == By::Ship || self.picked.is_some() {
            self.rock_card(ui, name, rock, first, stash);
            contents(ui, &mut rest, rock);
            places(ui, rest, rock, &read::text(view.frame, "location_system"));
        } else {
            // All that are mined on foot share a number, and so do those for a ROC.
            self.kinds(ui, name, rest, &found.matches, facts);
        }
    }

    fn scan_box(&mut self, ui: &Ui, rect: Rect) {
        let pressed = bare(ui, rect, "scan", "SCAN NUMBER", Look::Opens).clicked();
        let painter = ui.painter_at(rect);
        let left = rect.left_center() + vec2(9.0, 0.0);
        put(
            &painter,
            left,
            Align2::LEFT_BOTTOM,
            "SCAN",
            sans(10.5),
            MUTED,
            60.0,
        );
        put(
            &painter,
            left,
            Align2::LEFT_TOP,
            "NUMBER",
            sans(10.5),
            MUTED,
            60.0,
        );
        let right = rect.right_center() - vec2(10.0, 0.0);
        let room = rect.width() - 74.0;
        match self.number {
            Some(n) => {
                let colour = if self.picked.is_some() { DIM } else { BRIGHT };
                let text = thousands(i64::from(n));
                put(
                    &painter,
                    right,
                    Align2::RIGHT_CENTER,
                    &text,
                    mono(28.0),
                    colour,
                    room,
                );
            }
            None => {
                put(
                    &painter,
                    right,
                    Align2::RIGHT_CENTER,
                    "TYPE IT",
                    sans(17.0),
                    CYAN,
                    room,
                );
            }
        }
        if pressed {
            self.open_pad(Field::Scan);
        }
    }

    fn rock_card(&mut self, ui: &Ui, rect: Rect, rock: &Rock, of: Match, stash: &mut Stash) {
        let painter = ui.painter_at(rect);
        let colour = tier_colour(rock);
        let fill = if colour == AMBER {
            AMBER_FILL.gamma_multiply(0.6)
        } else {
            ROW
        };
        card(&painter, rect, fill, colour.gamma_multiply(0.6));
        painter.rect_filled(rect.with_max_x(rect.left() + 3.0), CornerRadius::same(1), colour);
        let keys = rect.shrink(5.0);
        let keys = keys.with_min_x(keys.right() - 96.0);
        let half = (keys.height() - 5.0) / 2.0;
        let mut strip = keys;
        let after = take(&mut strip, half, 5.0);
        let target = stash.is_target(&rock.name);
        let look = if target { Look::Wanted } else { Look::Plain };
        if bare(ui, after, "target", "TARGET", look).clicked() {
            stash.toggle_target(&rock.name);
        }
        let colour_of = if target { AMBER } else { BRIGHT };
        star(
            ui.painter(),
            after.left_center() + vec2(16.0, 0.0),
            7.0,
            colour_of,
            target,
        );
        let at = pos2(after.left() + 29.0, after.center().y);
        put(
            ui.painter(),
            at,
            Align2::LEFT_CENTER,
            "TARGET",
            sans(12.5),
            colour_of,
            62.0,
        );
        if key(ui, strip, "add to hold", "ADD TO HOLD", "", Look::Opens) {
            self.open_pad(Field::Add(rock.name.clone()));
        }

        let left = rect.left() + 12.0;
        let room = keys.left() - left - 6.0;
        let small = |text: &str, y: f32, colour| {
            put(
                &painter,
                pos2(left, y),
                Align2::LEFT_TOP,
                text,
                sans(11.0),
                colour,
                room,
            );
        };
        let tier = match rock.by {
            By::Ship => rock.tier.as_str(),
            By::Vehicle => "FOR A ROC OR ATLS GEO",
            By::Hand => "MINED ON FOOT",
        };
        small(tier, rect.top() + 6.0, colour);
        let name = rock.name.to_uppercase();
        let at = pos2(left, rect.center().y + 1.0);
        put(&painter, at, Align2::LEFT_CENTER, &name, sans(25.0), BRIGHT, room);
        let one = if of.count == 1 {
            "1 ROCK".to_owned()
        } else {
            format!("{} ROCKS", of.count)
        };
        let usual = match rock.group {
            // How many there are together hasn't been counted there.
            _ if of.nyx => " ON NYX I".to_owned(),
            (_, 1) => String::new(),
            (a, b) if a == b => format!(", USUALLY {a}"),
            (a, b) => format!(", USUALLY {a} TO {b}"),
        };
        let scan = thousands(i64::from(rock.kind(of.nyx).signal));
        let text = if self.picked.is_some() && !of.nyx && !usual.is_empty() {
            format!("SCAN {scan}{usual} TOGETHER")
        } else if self.picked.is_some() {
            format!("SCAN {scan}{usual}")
        } else {
            format!("{one}{usual}")
        };
        small(&text, rect.bottom() - 20.0, BRIGHT);
    }

    /// Several kinds with one number: what they are, to touch for more.
    fn kinds(&mut self, ui: &mut Ui, top: Rect, rest: Rect, matches: &[Match], facts: &Facts) {
        let first = matches[0];
        let same: Vec<_> = matches.iter().filter(|m| m.count == first.count).collect();
        let hand = facts.rocks[first.rock].by == By::Hand;
        let painter = ui.painter_at(top);
        card(&painter, top, ROW, CYAN.gamma_multiply(0.6));
        painter.rect_filled(top.with_max_x(top.left() + 3.0), CornerRadius::same(1), CYAN);
        let left = top.left() + 12.0;
        let room = top.width() - 24.0;
        let (title, small) = if hand {
            ("MINED ON FOOT", "WITH THE MULTI-TOOL")
        } else {
            ("FOR A ROC OR ATLS GEO", "TOO SMALL FOR A SHIP")
        };
        let at = pos2(left, top.top() + 6.0);
        put(&painter, at, Align2::LEFT_TOP, small, sans(11.0), CYAN, room);
        let at = pos2(left, top.center().y + 1.0);
        put(&painter, at, Align2::LEFT_CENTER, title, sans(22.0), BRIGHT, room);
        let count = if first.count == 1 {
            "1 DEPOSIT".to_owned()
        } else {
            format!("{} DEPOSITS", first.count)
        };
        let at = pos2(left, top.bottom() - 6.0);
        put(
            &painter,
            at,
            Align2::LEFT_BOTTOM,
            &count,
            sans(11.0),
            BRIGHT,
            room,
        );
        let body = heading(ui, rest, "IT CAN BE", Some(("ALL HAVE ONE NUMBER", DIM)));
        rows(ui, body, "kinds", 44.0, same.len().div_ceil(2), |ui, area, i| {
            for x in 0..2 {
                let Some(m) = same.get(i * 2 + x) else { break };
                let rock = &facts.rocks[m.rock];
                let area = cell(area.with_max_y(area.bottom() - 6.0), 6.0, 2, x);
                let share = rock
                    .places
                    .first()
                    .filter(|p| p.share > 0.0)
                    .map(|p| format!("UP TO {:.0}% OF THEM", p.share));
                let word = share.unwrap_or_else(|| "PLACE NOT KNOWN".to_owned());
                if key(ui, area, m.rock, &rock.name.to_uppercase(), &word, Look::Opens) {
                    self.picked = Some(m.rock);
                }
            }
        });
    }

    /// What the page says without a rock: how to get a number, or what the number is near.
    fn no_rock(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &Stash) {
        let mut rest = rect;
        let top = take(&mut rest, 80.0, 8.0);
        let painter = ui.painter_at(top);
        card(&painter, top, ROW, LINE);
        let inner = top.shrink2(vec2(12.0, 8.0));
        let wrecks = self.number.filter(|n| n % WRECK == 0).map(|n| n / WRECK);
        let wrecks = wrecks.filter(|n| *n <= MOST_WRECKS);
        let groups = view.facts.rocks.iter().map(|r| r.signal * r.group.1);
        let several = self.number > groups.max() && wrecks.is_none();
        let (title, text) = match (self.number, view.reader) {
            _ if wrecks == Some(1) => ("SALVAGE", "A wreck shows 2,000.".to_owned()),
            _ if wrecks.is_some_and(|n| n > 1) => (
                "SALVAGE",
                format!("Wrecks show 2,000 each: {} together.", wrecks.unwrap_or_default()),
            ),
            _ if several => (
                "SEVERAL THINGS AT ONCE",
                "Too much for one group of rocks. Get closer, or look at one of them.".to_owned(),
            ),
            (Some(_), _) => (
                "NO ROCK HAS THIS NUMBER",
                "It may be misread, or be something else.".to_owned(),
            ),
            (None, _) if !stash.auto_read() => (
                "NO NUMBER YET",
                "Ping, then type the number over the rock, or turn AUTO-READ on.".to_owned(),
            ),
            (None, Reader::Missing) => (
                "NO NUMBER YET",
                "Type it, or start SC Mining Overlay (0.3.1 or later) or SC Watch (0.5.1 or later): \
                 it is then read for you."
                    .to_owned(),
            ),
            (None, Reader::Looking(program) | Reader::Reads(_, program)) => (
                "READY",
                format!("{program} runs. Ping, and look at a rock's number."),
            ),
        };
        put(
            &painter,
            inner.min,
            Align2::LEFT_TOP,
            title,
            sans(17.0),
            CYAN,
            inner.width(),
        );
        let text = paragraph(&painter, &text, sans(12.0), MUTED, inner.width(), 2);
        painter.galley(inner.min + vec2(0.0, 26.0), text, MUTED);
        let near = self.number.filter(|_| wrecks.is_none() && !several);
        let near = near.and_then(|n| view.facts.nearest(n));
        if let Some(near) = near {
            let rock = &view.facts.rocks[near.rock];
            let number = view.facts.number(near);
            let body = heading(ui, rest, "NEAREST", None);
            let area = body.with_max_y(body.top() + 46.0);
            let label = format!("{} {}", rock.name.to_uppercase(), thousands(i64::from(number)));
            let word = if near.count == 1 {
                "1 ROCK".to_owned()
            } else {
                format!("{} ROCKS", near.count)
            };
            if key(ui, area, "nearest", &label, &word, Look::Opens) {
                self.show(Some(number), view.facts);
            }
        }
    }

    // What the player is after.

    fn after(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        let facts = view.facts;
        let hunts = stash.hunts().len();
        let note = match hunts {
            0 => String::new(),
            1 => "1 BLUEPRINT".to_owned(),
            n => format!("{n} BLUEPRINTS"),
        };
        let mut rest = heading(ui, rect, "WHAT I AM AFTER", Some((&note, DIM)));
        let tabs = take(&mut rest, 38.0, 5.0);
        let look = |chosen| if chosen { Look::Chosen } else { Look::Plain };
        if key(
            ui,
            cell(tabs, 5.0, 4, 0),
            "targets",
            "TARGETS",
            "",
            look(!self.all),
        ) {
            self.all = false;
        }
        if key(ui, cell(tabs, 5.0, 4, 1), "all", "ALL ORES", "", look(self.all)) {
            self.all = true;
        }
        let room = stash.miner(facts).map_or(0.0, |m| m.hold);
        let held = if room > 0.0 {
            format!("{} / {}", scu(stash.held()), scu(room))
        } else {
            format!("{} SCU", scu(stash.held()))
        };
        let hold = key(ui, cell(tabs, 5.0, 4, 2), "hold", "HOLD", &held, Look::Opens);
        let ready = stash.jobs().iter().filter(|j| j.left(view.now) == 0).count();
        let (word, colour) = match (stash.jobs().len(), ready) {
            (0, _) => ("NO JOBS".to_owned(), None),
            (n, 0) => (format!("{n} RUNNING"), None),
            (_, n) => (format!("{n} READY"), Some(ON)),
        };
        let area = cell(tabs, 5.0, 4, 3);
        if key_with(ui, area, "refinery", "REFINERY", (&word, colour), Look::Opens) || hold {
            self.sheet = Sheet::Cargo;
            self.pad = None;
        }

        let list = ore_list(facts, stash, self.all);
        let head = take(&mut rest, 15.0, 1.0);
        if list.is_empty() {
            let text = "Nothing yet. Touch TARGET on a rock, or hunt a blueprint on the BLUEPRINTS page: \
                        the ores it needs then come here by themselves.";
            let text = paragraph(ui.painter(), text, sans(13.0), MUTED, rest.width(), 5);
            ui.painter().galley(rest.min + vec2(0.0, 8.0), text, MUTED);
            return;
        }
        // The numbers are for looking up, the names for finding: both have to be read.
        let (wide, small) = if rect.width() < 270.0 {
            (41.0, 10.0)
        } else {
            (47.0, 11.5)
        };
        let numbers = rect.right() - 4.0 * wide;
        let painter = ui.painter();
        put(
            painter,
            head.left_center(),
            Align2::LEFT_CENTER,
            "ORE",
            sans(9.5),
            DIM,
            80.0,
        );
        let one = pos2(numbers + wide, head.center().y);
        put(painter, one, Align2::RIGHT_CENTER, "1 ROCK", sans(9.5), DIM, 60.0);
        let groups = pos2(rect.right(), head.center().y);
        put(
            painter,
            groups,
            Align2::RIGHT_CENTER,
            "WHOLE GROUPS",
            sans(9.5),
            DIM,
            130.0,
        );
        let now = self.number.filter(|_| self.picked.is_none());
        let on_nyx = self.on_nyx;
        rows(ui, rest, ("ores", self.all), 33.0, list.len(), |ui, area, i| {
            let row = &list[i];
            let rock = &facts.rocks[row.rock];
            let is = now.is_some_and(|n| facts.identify(n, on_nyx).iter().any(|m| m.rock == row.rock));
            let fill = is
                .then_some(AMBER_FILL)
                .or((self.picked == Some(row.rock)).then_some(STRIP));
            if row_key(ui, area, ("ore", row.rock), &rock.name, fill) {
                self.picked = Some(row.rock);
            }
            let painter = ui.painter_at(area);
            let y = area.center().y;
            let dot = pos2(area.left() + 6.0, y);
            if row.target {
                star(&painter, dot, 6.0, AMBER, true);
            } else {
                painter.circle_filled(dot, 3.0, tier_colour(rock));
            }
            let left = area.left() + 17.0;
            let room = numbers - left + 4.0;
            if row.reason.is_empty() {
                put(
                    &painter,
                    pos2(left, y),
                    Align2::LEFT_CENTER,
                    &rock.name,
                    sans(14.0),
                    BRIGHT,
                    room,
                );
            } else {
                put(
                    &painter,
                    pos2(left, y + 2.0),
                    Align2::LEFT_BOTTOM,
                    &rock.name,
                    sans(13.5),
                    BRIGHT,
                    room,
                );
                put(
                    &painter,
                    pos2(left, y + 2.0),
                    Align2::LEFT_TOP,
                    &row.reason,
                    sans(9.0),
                    MUTED,
                    room,
                );
            }
            let mut counts = vec![1];
            if rock.by == By::Ship {
                counts.extend((rock.group.0..=rock.group.1).take(3));
            }
            for (x, count) in counts.into_iter().enumerate() {
                let number = rock.kind(on_nyx).signal * count;
                #[allow(clippy::cast_precision_loss)]
                let at = pos2(numbers + wide * (x as f32 + 1.0), y);
                let colour = if now == Some(number) { AMBER } else { BRIGHT };
                let text = thousands(i64::from(number));
                put(
                    &painter,
                    at,
                    Align2::RIGHT_CENTER,
                    &text,
                    mono(small),
                    colour,
                    wide - 2.0,
                );
            }
        });
    }

    // The hold and the refinery.

    fn cargo(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        let [left, right] = columns(rect, GAP, [1.0, 1.0]);
        // The pad takes the side that the number isn't on.
        let typing = self
            .pad
            .as_ref()
            .map(|p| matches!(p.0, Field::Job(_) | Field::JobTime));
        match typing {
            Some(true) => self.type_in(ui, left, view.facts, stash),
            _ => self.hold(ui, left, view, stash),
        }
        match typing {
            Some(false) => self.type_in(ui, right, view.facts, stash),
            _ if self.draft.is_some() => self.new_job(ui, right, view, stash),
            _ => self.refinery(ui, right, view, stash),
        }
    }

    fn hold(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        let facts = view.facts;
        let mut rest = heading(
            ui,
            rect,
            "IN MY HOLD",
            Some(("THE GAME DOESN'T TELL: ADD IT", DIM)),
        );
        let top = take(&mut rest, 40.0, 5.0);
        let back = top.with_max_x(top.left() + 104.0);
        if key(ui, back, "back", "THE ROCK", "BACK", Look::Opens) {
            self.back();
            return;
        }
        let gauge = top.with_min_x(back.right() + 6.0);
        let painter = ui.painter_at(gauge);
        card(&painter, gauge, ROW, LINE);
        let room = stash.miner(facts).map_or(0.0, |m| m.hold);
        let held = stash.held();
        let at = gauge.left_center() + vec2(10.0, 0.0);
        let full = room > 0.0 && held >= room;
        let colour = if full { AMBER } else { BRIGHT };
        let number = put(
            &painter,
            at,
            Align2::LEFT_CENTER,
            &scu(held),
            mono(20.0),
            colour,
            90.0,
        );
        let of = if room > 0.0 {
            format!("of {} SCU", scu(room))
        } else {
            "SCU".to_owned()
        };
        let at = pos2(number.right() + 6.0, gauge.center().y + 2.0);
        let of = put(&painter, at, Align2::LEFT_CENTER, &of, sans(12.0), MUTED, 90.0);
        if room > 0.0 {
            let track = Rect::from_min_max(
                pos2(of.right() + 10.0, gauge.center().y - 5.0),
                pos2(gauge.right() - 10.0, gauge.center().y + 5.0),
            );
            pips_of(
                &painter,
                track,
                7.0,
                Some(held / room),
                if full { AMBER } else { CYAN },
            );
        }

        let mut keys = rest.with_min_y(rest.bottom() - 42.0);
        let list = rest.with_max_y(keys.top() - 6.0);
        keys = keys.with_max_y(keys.top() + 42.0);
        if self.adding {
            let ores = in_order(facts, stash);
            let count = ores.len().div_ceil(3);
            rows(ui, list, "add", 42.0, count, |ui, area, i| {
                for x in 0..3 {
                    let Some(rock) = ores.get(i * 3 + x).map(|r| &facts.rocks[*r]) else {
                        break;
                    };
                    let area = cell(area.with_max_y(area.bottom() - 5.0), 5.0, 3, x);
                    if key(ui, area, &rock.name, &rock.name.to_uppercase(), "", Look::Plain) {
                        self.adding = false;
                        self.open_pad(Field::Add(rock.name.clone()));
                    }
                }
            });
            if key(ui, keys, "stop adding", "BACK TO THE HOLD", "", Look::Opens) {
                self.adding = false;
            }
            return;
        }
        // A ROC's hold takes about one SCU, a ship's tens.
        let step = if room > 0.0 && room < 5.0 { 0.1 } else { 1.0 };
        self.hold_rows(ui, list, step, stash, facts);
        if key(ui, cell(keys, 6.0, 3, 0), "add", "ADD AN ORE", "", Look::Opens) {
            self.adding = true;
        }
        let empty = stash.held() <= 0.0;
        let look = |look| if empty { Look::Dead } else { look };
        if self.sure.key(
            ui,
            cell(keys, 6.0, 3, 1),
            "sold",
            "SOLD IT",
            "EMPTY THE HOLD",
            look(Look::Plain),
        ) {
            stash.empty_hold();
        }
        if key(
            ui,
            cell(keys, 6.0, 3, 2),
            "to refinery",
            "TO THE REFINERY",
            "",
            look(Look::Opens),
        ) {
            let ores = stash.hold().iter().filter(|o| o.1 > 0.0).cloned().collect();
            self.draft = Some(Draft { ores, minutes: None });
        }
    }

    fn hold_rows(&mut self, ui: &mut Ui, rect: Rect, step: f64, stash: &mut Stash, facts: &Facts) {
        let held = stash.hold().to_vec();
        if held.is_empty() {
            let text = "Empty. After a rock, touch ADD TO HOLD on its card, or ADD AN ORE here.";
            let text = paragraph(ui.painter(), text, sans(13.0), MUTED, rect.width(), 3);
            ui.painter().galley(rect.min + vec2(0.0, 6.0), text, MUTED);
        }
        let wanted = stash.wanted(facts);
        rows(ui, rect, "hold", 42.0, held.len(), |ui, area, i| {
            let (ore, amount) = &held[i];
            let line = [
                area.left_bottom() - vec2(0.0, 0.5),
                area.right_bottom() - vec2(0.0, 0.5),
            ];
            ui.painter().line_segment(line, Stroke::new(1.0, FAINT));
            let keys = area.shrink2(vec2(0.0, 3.0));
            let more = keys.with_min_x(keys.right() - 48.0);
            let less = more.translate(vec2(-54.0, 0.0));
            let number = less.translate(vec2(-82.0, 0.0)).with_max_x(less.left() - 6.0);
            let look = if *amount > 0.0 { Look::Opens } else { Look::Dead };
            if key(ui, more, (ore, "more"), "+", "", Look::Opens) {
                stash.set_hold(ore, amount + step);
            }
            if key(ui, less, (ore, "less"), "−", "", look) {
                stash.set_hold(ore, amount - step);
            }
            if bare(ui, number, (ore, "number"), ore, Look::Plain).clicked() {
                self.open_pad(Field::Hold(ore.clone()));
            }
            let painter = ui.painter_at(area);
            let at = number.center();
            put(
                &painter,
                at,
                Align2::CENTER_CENTER,
                &scu(*amount),
                mono(17.0),
                BRIGHT,
                70.0,
            );
            let y = area.center().y;
            let left = area.left() + 4.0;
            let room = number.left() - left - 6.0;
            match wanted.iter().find(|w| w.material == *ore) {
                Some(w) => {
                    let reason = format!("{} TAKES {}", w.of.join(", ").to_uppercase(), w.amount.text());
                    put(
                        &painter,
                        pos2(left, y + 2.0),
                        Align2::LEFT_BOTTOM,
                        ore,
                        sans(14.0),
                        BRIGHT,
                        room,
                    );
                    put(
                        &painter,
                        pos2(left, y + 2.0),
                        Align2::LEFT_TOP,
                        &reason,
                        sans(9.5),
                        MUTED,
                        room,
                    );
                }
                None => {
                    put(
                        &painter,
                        pos2(left, y),
                        Align2::LEFT_CENTER,
                        ore,
                        sans(14.0),
                        BRIGHT,
                        room,
                    );
                }
            }
        });
    }

    fn refinery(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        let body = heading(ui, rect, "AT THE REFINERY", None);
        let jobs = stash.jobs().to_vec();
        if jobs.is_empty() {
            let text = "No jobs. Touch TO THE REFINERY when you have handed your ore in: you type what the \
                        refinery says you get and how long it takes, and the MFD counts down.";
            let text = paragraph(ui.painter(), text, sans(13.0), MUTED, body.width(), 5);
            ui.painter().galley(body.min + vec2(0.0, 6.0), text, MUTED);
            return;
        }
        rows(ui, body, "jobs", 70.0, jobs.len(), |ui, area, i| {
            let area = area.with_max_y(area.bottom() - 7.0);
            let job = &jobs[i];
            let left = job.left(view.now);
            let ready = left == 0;
            let colour = if ready { ON } else { CYAN };
            let painter = ui.painter_at(area);
            card(
                &painter,
                area,
                ROW,
                if ready { ON.gamma_multiply(0.6) } else { LINE },
            );
            let inner = area.shrink2(vec2(10.0, 7.0));
            let take = inner.with_min_x(inner.right() - 92.0);
            let look = if ready { Look::Good } else { Look::Plain };
            // A job may be done sooner than the player typed.
            let (label, word) = ("PICKED UP", if ready { "INTO MY STORE" } else { "ALREADY?" });
            let picked = if ready {
                key(ui, take, ("job", job.from), label, word, look)
            } else {
                self.sure
                    .key(ui, take, &format!("job {}", job.from), label, word, look)
            };
            if picked {
                stash.pick_up(i);
            }
            let room = take.left() - inner.left() - 10.0;
            let time = if ready { "READY".to_owned() } else { clock(left) };
            let time = put(
                &painter,
                pos2(take.left() - 10.0, inner.top() - 2.0),
                Align2::RIGHT_TOP,
                &time,
                mono(17.0),
                colour,
                room * 0.5,
            );
            let room_for = time.left() - inner.left() - 8.0;
            put(
                &painter,
                inner.min,
                Align2::LEFT_TOP,
                &job.text(),
                sans(14.0),
                BRIGHT,
                room_for,
            );
            let foot = inner.bottom();
            let track = Rect::from_min_max(pos2(inner.left(), foot - 8.0), pos2(take.left() - 10.0, foot));
            pips_of(&painter, track, 8.0, Some(job.done(view.now)), colour);
        });
    }

    fn new_job(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        let Some(draft) = self.draft.clone() else {
            return;
        };
        let mut rest = heading(ui, rect, "NEW JOB", Some(("TYPE WHAT THE REFINERY SAYS", DIM)));
        let foot = rest.with_min_y(rest.bottom() - 42.0);
        rest = rest.with_max_y(foot.top() - 6.0);
        let time = take(&mut rest, 46.0, 6.0);
        let look = if draft.minutes.is_some() {
            Look::Plain
        } else {
            Look::Opens
        };
        if bare(ui, time, "time", "TIME", look).clicked() {
            self.open_pad(Field::JobTime);
        }
        let painter = ui.painter_at(time);
        let at = time.left_center() + vec2(10.0, 0.0);
        put(
            &painter,
            at,
            Align2::LEFT_CENTER,
            "HOW LONG IT TAKES",
            sans(12.0),
            MUTED,
            150.0,
        );
        let (text, colour) = match draft.minutes {
            Some(m) => (format!("{} H {:02} MIN", m / 60, m % 60), BRIGHT),
            None => ("TYPE IT".to_owned(), CYAN),
        };
        let at = time.right_center() - vec2(10.0, 0.0);
        put(
            &painter,
            at,
            Align2::RIGHT_CENTER,
            &text,
            sans(18.0),
            colour,
            160.0,
        );
        rows(ui, rest, "draft", 42.0, draft.ores.len(), |ui, area, i| {
            let (ore, amount) = &draft.ores[i];
            let area = area.with_max_y(area.bottom() - 5.0);
            if bare(ui, area, ("draft", i), ore, Look::Plain).clicked() {
                self.open_pad(Field::Job(i));
            }
            let painter = ui.painter_at(area);
            let at = area.left_center() + vec2(10.0, 0.0);
            put(
                &painter,
                at,
                Align2::LEFT_CENTER,
                ore,
                sans(14.0),
                BRIGHT,
                area.width() * 0.5,
            );
            let at = area.right_center() - vec2(10.0, 0.0);
            let unit = put(&painter, at, Align2::RIGHT_CENTER, "SCU", sans(11.0), MUTED, 40.0);
            let at = pos2(unit.left() - 5.0, area.center().y);
            put(
                &painter,
                at,
                Align2::RIGHT_CENTER,
                &scu(*amount),
                mono(17.0),
                BRIGHT,
                90.0,
            );
        });
        if key(ui, cell(foot, 6.0, 2, 0), "no job", "NOT NOW", "", Look::Plain) {
            self.draft = None;
        }
        let look = if draft.minutes.is_some() {
            Look::Chosen
        } else {
            Look::Dead
        };
        let word = if draft.minutes.is_some() {
            "EMPTIES THE HOLD"
        } else {
            "TYPE THE TIME FIRST"
        };
        if key(ui, cell(foot, 6.0, 2, 1), "start job", "START", word, look)
            && let Some(minutes) = draft.minutes
        {
            stash.add_job(Job {
                ores: draft.ores.into_iter().filter(|o| o.1 > 0.0).collect(),
                from: view.now,
                until: view.now + i64::from(minutes) * 60_000,
            });
            stash.empty_hold();
            self.draft = None;
        }
    }

    fn back(&mut self) {
        self.sheet = Sheet::Rock;
        self.pad = None;
        self.adding = false;
        self.draft = None;
    }

    // The lasers.

    fn lasers(&mut self, ui: &mut Ui, rect: Rect, view: &View<'_>, stash: &mut Stash) {
        let facts = view.facts;
        let mut rest = heading(ui, rect, "WHAT I MINE WITH", None);
        let top = take(&mut rest, 42.0, 6.0);
        let done = top.with_min_x(top.right() - 90.0);
        if key(ui, done, "back", "DONE", "", Look::Chosen) {
            self.back();
            return;
        }
        let Some(miner) = stash.miner(facts).cloned() else {
            return;
        };
        let vehicles = top.with_max_x(done.left() - 12.0);
        for (i, other) in facts.miners.iter().enumerate() {
            let area = cell(vehicles, 5.0, facts.miners.len(), i);
            let chosen = other.name == miner.name;
            let look = if chosen { Look::Chosen } else { Look::Plain };
            if key(ui, area, &other.name, &other.name, "", look) && !chosen {
                stash.set_miner(&other.name);
                (self.seat, self.slot) = (0, 0);
            }
        }
        let auto = take(&mut rest, 42.0, 6.0);
        self.auto_or_manual(ui, auto, facts, &miner, stash);
        let mut heads = stash.heads(&miner);
        self.seat = self.seat.min(heads.len().saturating_sub(1));
        if heads.len() > 1 {
            let seats = take(&mut rest, 42.0, 6.0);
            for (i, head) in heads.iter().enumerate() {
                let area = cell(seats, 10.0, miner.seats, i);
                let out = area.with_min_x(area.right() - 78.0);
                let seat = area.with_max_x(out.left() - 5.0);
                let look = if i == self.seat { Look::Chosen } else { Look::Plain };
                let label = format!("{} LASER", SEATS[i.min(2)].to_uppercase());
                // Green: read off the HUD.
                let colour = stash.seen(&miner, i).filter(|_| i != self.seat).map(|_| ON);
                let fitted = fitted_text(facts, head);
                if key_with(ui, seat, ("seat", i), &label, (&fitted, colour), look) {
                    (self.seat, self.slot) = (i, 0);
                }
                let (word, look) = if head.out {
                    ("EMPTY", Look::Plain)
                } else {
                    ("MANNED", Look::Good)
                };
                if key(ui, out, ("out", i), word, "", look) {
                    stash.set_out(&miner, i, !head.out);
                }
            }
        }
        let head = &mut heads[self.seat];
        let slots = facts.laser(&head.laser).map_or(0, |l| l.slots);
        self.slot = self.slot.min(slots);
        let places = take(&mut rest, 46.0, 8.0);
        for i in 0..=slots {
            let area = cell(places, 5.0, 4, i);
            let (label, what) = if i == 0 {
                ("LASER".to_owned(), head.laser.clone())
            } else {
                let module = head.modules.get(i - 1).filter(|m| !m.is_empty());
                (
                    format!("MODULE {i}"),
                    module.cloned().unwrap_or_else(|| "NONE".to_owned()),
                )
            };
            let look = if i == self.slot { Look::Chosen } else { Look::Plain };
            if key(ui, area, ("slot", i), &what, &label, look) {
                self.slot = i;
            }
        }
        if slots == 0 {
            let at = cell(places, 5.0, 4, 1).left_center() + vec2(8.0, 0.0);
            let text = "This laser takes no modules.";
            put(
                ui.painter(),
                at,
                Align2::LEFT_CENTER,
                text,
                sans(13.0),
                DIM,
                places.width() * 0.5,
            );
        }

        // What can go there.
        let options: Vec<(String, String, String)> = if self.slot == 0 {
            facts
                .lasers_for(&miner)
                .map(|l| {
                    let slots = match l.slots {
                        0 => "NO MODULES".to_owned(),
                        1 => "1 MODULE".to_owned(),
                        n => format!("{n} MODULES"),
                    };
                    let word = format!("{} POWER · {slots}", long(l.power));
                    (l.name.clone(), word, breaking::in_words(&l.effects))
                })
                .collect()
        } else {
            let none = (String::new(), String::new(), String::new());
            let modules = facts.modules.iter().map(|m| {
                let power = (m.power - 1.0) * 100.0;
                let mut words = Vec::new();
                if power.abs() > 0.1 {
                    words.push(format!("POWER {power:+.0}%").replace('-', "−"));
                }
                let more = breaking::in_words(&m.effects);
                if !more.is_empty() {
                    words.push(more);
                }
                if words.is_empty() {
                    words.push("NO CHANGE TO BREAKING".to_owned());
                }
                let kind = if m.active { "ON A KEY" } else { "ALWAYS ON" };
                (m.name.clone(), kind.to_owned(), words.join(", "))
            });
            std::iter::once(none).chain(modules).collect()
        };
        let now = if self.slot == 0 {
            head.laser.clone()
        } else {
            head.modules.get(self.slot - 1).cloned().unwrap_or_default()
        };
        let mut chosen = None;
        let across = if rest.width() > 780.0 { 5 } else { 4 };
        let id = ("options", self.slot, miner.size);
        rows(
            ui,
            rest,
            id,
            54.0,
            options.len().div_ceil(across),
            |ui, area, i| {
                for x in 0..across {
                    let Some((name, word, more)) = options.get(i * across + x) else {
                        break;
                    };
                    let area = cell(area.with_max_y(area.bottom() - 5.0), 5.0, across, x);
                    let look = if *name == now { Look::Chosen } else { Look::Plain };
                    if bare(ui, area, ("option", name), name, look).clicked() {
                        chosen = Some(name.clone());
                    }
                    let painter = ui.painter_at(area);
                    let room = area.width() - 8.0;
                    let title = if name.is_empty() { "NONE" } else { name };
                    let line = |y: f32, text: &str, size: f32, colour| {
                        let at = pos2(area.center().x, area.center().y + y);
                        put(
                            &painter,
                            at,
                            Align2::CENTER_CENTER,
                            text,
                            sans(size),
                            colour,
                            room,
                        );
                    };
                    if word.is_empty() {
                        line(0.0, title, 13.5, BRIGHT);
                    } else {
                        let quiet = if *name == now { BRIGHT } else { MUTED };
                        line(-13.0, title, 13.5, BRIGHT);
                        line(3.0, word, 9.5, quiet);
                        line(15.0, more, 9.5, if *name == now { BRIGHT } else { CYAN });
                    }
                }
            },
        );
        if let Some(name) = chosen {
            if self.slot == 0 {
                head.laser = name;
            } else {
                head.modules.resize(3, String::new());
                head.modules[self.slot - 1] = name;
            }
            let Head { laser, modules, .. } = std::mem::take(head);
            stash.pick(&miner, self.seat, laser, modules);
        }
    }

    /// Whether the lasers are those the mining HUD names, or only what the player sets here.
    fn auto_or_manual(&self, ui: &Ui, rect: Rect, facts: &Facts, miner: &Miner, stash: &mut Stash) {
        let by_hand = stash.by_hand(miner);
        for (i, label) in ["AUTO", "MANUAL"].into_iter().enumerate() {
            let area = rect.with_max_x(rect.left() + 225.0);
            let is_on = by_hand == (i == 1);
            let look = if is_on { Look::Chosen } else { Look::Plain };
            if key(ui, cell(area, 5.0, 2, i), ("set", i), label, "", look) && !is_on {
                stash.set_by_hand(miner, i == 1);
            }
        }
        // What was read last counts for the vehicle the player sits in.
        let sits_in = miner_of(facts, &self.class).is_some_and(|m| m.name == miner.name);
        let reading = self.gear.as_ref().filter(|_| sits_in).map(|g| &g.1);
        let (line, more, colour) = if by_hand {
            (
                "Only what you set here counts.".to_owned(),
                "AUTO takes the laser and modules that your mining HUD names.",
                BRIGHT,
            )
        } else if let Some(Reading::Unknown(name)) = reading {
            (
                format!("Can't tell what \u{201c}{name}\u{201d} on your HUD is."),
                "Until it is read again, what you see below counts.",
                AMBER,
            )
        } else if stash.seen(miner, self.seat).is_some() {
            (
                "This laser was read off your mining HUD.".to_owned(),
                "Touch another one and it goes to MANUAL.",
                ON,
            )
        } else if reading == Some(&Reading::Nameless) {
            (
                "Your HUD names no laser at the seat you are in.".to_owned(),
                if miner.seats > 1 {
                    "It does in a turret. Until then, what you set here counts."
                } else {
                    "What you set here counts."
                },
                AMBER,
            )
        } else if stash.auto_read() {
            (
                "Your mining HUD hasn't named this laser yet.".to_owned(),
                "It does once you look at a rock. Until then, what you set here counts.",
                BRIGHT,
            )
        } else {
            (
                "AUTO-READ is off, so your mining HUD isn't read.".to_owned(),
                "What you set here counts.",
                BRIGHT,
            )
        };
        let painter = ui.painter_at(rect);
        let at = pos2(rect.left() + 237.0, rect.center().y);
        let room = rect.right() - at.x;
        put(&painter, at, Align2::LEFT_BOTTOM, &line, sans(13.0), colour, room);
        let under = at + vec2(0.0, 2.0);
        put(&painter, under, Align2::LEFT_TOP, more, sans(11.0), MUTED, room);
    }
}

const SEATS: [&str; 3] = ["left", "front", "right"];

/// The laser that a seat of the vehicle fires, by the name the game gives the seat. One that names
/// no side is the front one's.
fn seat_of(name: &str, miner: &Miner) -> usize {
    let name = name.to_ascii_lowercase();
    match miner.seats {
        3 if name.contains("left") => 0,
        3 if name.contains("right") => 2,
        3 => 1,
        _ => 0,
    }
}

/// The vehicle that a ship's class is one of: `ARGO_MOLE_Carbon` is a MOLE.
fn miner_of<'a>(facts: &'a Facts, class: &str) -> Option<&'a Miner> {
    let class = class.to_ascii_lowercase();
    let fits = |m: &&Miner| {
        let rest = class.strip_prefix(&m.class.to_ascii_lowercase());
        rest.is_some_and(|r| r.is_empty() || r.starts_with('_'))
    };
    // A ROC-DS is no ROC.
    facts.miners.iter().filter(fits).max_by_key(|m| m.class.len())
}

/// Whether the rock takes no more than one of the lasers.
fn one_is_enough(rock: Deposit, lasers: &[Fitted<'_>], gadget: Option<&Gadget>) -> bool {
    breaking::fewest(rock, lasers, gadget).is_some_and(|enough| enough.len() == 1)
}

/// A number without a needless end, and with commas.
fn long(n: f64) -> String {
    let text = scu(n);
    let (whole, rest) = text
        .split_once('.')
        .map_or((text.as_str(), None), |(w, r)| (w, Some(r)));
    let whole = whole.parse().map_or_else(|_| whole.to_owned(), thousands);
    match rest {
        Some(rest) => format!("{whole}.{rest}"),
        None => whole,
    }
}

/// `1:42:10`, from milliseconds.
fn clock(ms: i64) -> String {
    let seconds = (ms + 999) / 1000;
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

fn verdict_colour(is: Verdict) -> Color32 {
    match is {
        Verdict::Yes => ON,
        Verdict::Close => AMBER,
        Verdict::No => RED,
    }
}

/// The dearest rocks stand out.
fn tier_colour(rock: &Rock) -> Color32 {
    match rock.tier.as_str() {
        "LEGENDARY" => AMBER,
        "COMMON" => MUTED,
        _ => CYAN,
    }
}

fn fitted_text(facts: &Facts, head: &Head) -> String {
    let Some(fitted) = Fitted::of(facts, head) else {
        return head.laser.clone();
    };
    let names =
        std::iter::once(fitted.laser.name.as_str()).chain(fitted.modules.iter().map(|m| m.name.as_str()));
    names.collect::<Vec<_>>().join(" + ")
}

/// The lasers in a few words, and the vehicle with its modules under them.
fn summary(miner: Option<&Miner>, lasers: &[Fitted<'_>]) -> (String, String) {
    let mut names: Vec<(&str, usize)> = Vec::new();
    for fitted in lasers {
        match names.iter_mut().find(|n| n.0 == fitted.laser.name) {
            Some(n) => n.1 += 1,
            None => names.push((&fitted.laser.name, 1)),
        }
    }
    let fitted = names
        .iter()
        .map(|(name, count)| {
            if *count > 1 {
                format!("{name} ×{count}")
            } else {
                (*name).to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let modules: Vec<_> = lasers
        .iter()
        .flat_map(|f| &f.modules)
        .map(|m| m.name.as_str())
        .collect();
    let miner = miner.map_or("", |m| m.name.as_str());
    let of = if modules.is_empty() {
        format!("{miner}, NO MODULES")
    } else {
        format!("{miner}, {}", modules.join(", "))
    };
    (
        if fitted.is_empty() {
            "NOBODY AT THE LASERS".to_owned()
        } else {
            fitted
        },
        of,
    )
}

/// A row of the list of ores.
struct Ore {
    rock: usize,
    target: bool,
    /// The blueprints that still need it.
    reason: String,
}

fn ore_list(facts: &Facts, stash: &Stash, all: bool) -> Vec<Ore> {
    let wanted = stash.wanted(facts);
    let ores = in_order(facts, stash).into_iter().filter_map(|rock| {
        let r = &facts.rocks[rock];
        let target = stash.is_target(&r.name);
        let needed = wanted.iter().find(|w| w.material == r.name && !w.enough());
        let reason = needed.map(|w| w.of.join(", ").to_uppercase()).unwrap_or_default();
        (all || target || needed.is_some()).then_some(Ore { rock, target, reason })
    });
    ores.collect()
}

/// All rocks, those for the player's vehicle first.
fn in_order(facts: &Facts, stash: &Stash) -> Vec<usize> {
    let small = stash.miner(facts).is_some_and(|m| m.size == 0);
    let mut rocks: Vec<usize> = (0..facts.rocks.len()).collect();
    rocks.sort_by_key(|r| match facts.rocks[*r].by {
        By::Ship => usize::from(small) * 2,
        By::Vehicle => usize::from(!small),
        By::Hand => 1 + usize::from(!small),
    });
    rocks
}

/// What a rock is made of: how much of each ore, and how good.
fn contents(ui: &mut Ui, rest: &mut Rect, rock: &Rock) {
    const LINE: f32 = 26.0;
    // Most of the rock first.
    let mut parts: Vec<_> = rock.parts.iter().collect();
    parts.sort_by_key(|p| std::cmp::Reverse(p.share.1));
    let good = |p: &crate::facts::Part| p.ore == rock.name && p.quality.is_some_and(|q| q.1 >= 1000);
    #[allow(clippy::cast_precision_loss)]
    let area = take(rest, 25.0 + parts.len() as f32 * LINE, 5.0);
    let mut body = heading(
        ui,
        area,
        "WHAT'S IN IT",
        Some(("OF THE ROCK, AND ITS QUALITY", DIM)),
    );
    let painter = ui.painter_at(area);
    for part in parts {
        let line = take(&mut body, LINE, 0.0);
        let best = good(part);
        let colour = match (part.ore == rock.name, best) {
            (true, true) => AMBER,
            (true, false) => CYAN,
            _ => MUTED,
        };
        let y = line.center().y;
        painter.circle_filled(pos2(line.left() + 4.0, y), 3.0, colour);
        let [name, bar, numbers] = columns(line.with_min_x(line.left() + 13.0), 8.0, [0.8, 0.72, 1.15]);
        put(
            &painter,
            name.left_center(),
            Align2::LEFT_CENTER,
            &part.ore,
            sans(13.0),
            BRIGHT,
            name.width(),
        );
        let track = Rect::from_center_size(bar.center(), vec2(bar.width(), 6.0));
        painter.rect_filled(track, CornerRadius::same(3), STRIP);
        #[allow(clippy::cast_precision_loss)]
        let at = |share: u32| track.left() + track.width() * share as f32 / 100.0;
        let from = at(part.share.0).min(track.right() - 5.0);
        let fill = Rect::from_min_max(
            pos2(from, track.top()),
            pos2(at(part.share.1).max(from + 5.0), track.bottom()),
        );
        painter.rect_filled(fill, CornerRadius::same(3), colour);
        let share = format!("{}-{}%", part.share.0, part.share.1);
        let quality = part
            .quality
            .map_or_else(|| "—".to_owned(), |q| format!("Q {}-{}", q.0, q.1));
        let half = numbers.width() * 0.4;
        let at = pos2(numbers.left() + half, y);
        put(
            &painter,
            at,
            Align2::RIGHT_CENTER,
            &share,
            mono(12.0),
            BRIGHT,
            half,
        );
        let tone = if best { AMBER } else { MUTED };
        put(
            &painter,
            numbers.right_center(),
            Align2::RIGHT_CENTER,
            &quality,
            mono(11.0),
            tone,
            half + 6.0,
        );
    }
}

/// Where a rock is, those in the player's system first.
fn places(ui: &mut Ui, rect: Rect, rock: &Rock, system: &str) {
    let mut all: Vec<_> = rock.places.iter().collect();
    all.sort_by_key(|p| !p.system.eq_ignore_ascii_case(system));
    // How many of them there are on Nyx I isn't known.
    let counted: Vec<_> = all.iter().filter(|p| p.share > 0.0).collect();
    let same = counted
        .first()
        .is_some_and(|f| counted.iter().all(|p| (p.share - f.share).abs() < 0.05));
    let note = match counted.first() {
        None => "NOT IN THE DATA".to_owned(),
        Some(f) if same => format!("{}% OF THE ROCKS AT EACH", f.share),
        Some(_) => "AND HOW MANY OF THE ROCKS THERE".to_owned(),
    };
    let body = heading(ui, rect, "WHERE IT IS", Some((&note, DIM)));
    let painter = ui.painter_at(body);
    let (height, gap) = (22.0, 5.0);
    let mut at = body.min;
    for (i, place) in all.iter().enumerate() {
        let text = if let Some(there) = rock.nyx.filter(|_| place.share <= 0.0) {
            format!("{}: SCAN {}", place.title(), thousands(i64::from(there.signal)))
        } else if same {
            place.title()
        } else {
            format!("{} {:.0}%", place.title(), place.share)
        };
        let here = place.system.eq_ignore_ascii_case(system);
        let colour = if here { CYAN } else { MUTED };
        let line = shrunk(&painter, &text, sans(11.0), colour, body.width() - 14.0);
        let width = line.size().x + 14.0;
        if at.x > body.left() && at.x + width > body.right() {
            at = pos2(body.left(), at.y + height + gap);
        }
        // The last line keeps room for how many more there are.
        let last = at.y + (height + gap) * 2.0 - gap > body.bottom();
        let left = all.len() - i;
        if at.y + height > body.bottom() + 1.0 {
            return;
        }
        if last && left > 1 && at.x + width + 74.0 > body.right() {
            let more = format!("+ {left} MORE");
            put(
                &painter,
                at + vec2(4.0, height / 2.0),
                Align2::LEFT_CENTER,
                &more,
                sans(11.0),
                DIM,
                74.0,
            );
            return;
        }
        let area = Rect::from_min_size(at, vec2(width, height));
        card(&painter, area, ROW, colour.gamma_multiply(0.6));
        painter.galley(area.center() - line.size() / 2.0, line, colour);
        at.x += width + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::tests::facts;
    use crate::panel::tests::Screen;
    use crate::{demo, touch};
    use eframe::egui::{Pos2, pos2};

    fn page(sheet: Sheet) -> (Mining, Stash) {
        let mut mining = Mining {
            sheet,
            ..Mining::default()
        };
        mining.example();
        (mining, demo::stash(0))
    }

    /// Draws the page on a screen of its own.
    fn draw(
        screen: &Screen,
        mining: &mut Mining,
        stash: &mut Stash,
        facts: &Facts,
        at: Option<(Pos2, bool)>,
    ) {
        let frame = TelemetryStreamResponse::default();
        let events = at
            .map(|(at, down)| touch::tests::finger(at, down))
            .unwrap_or_default();
        screen.draw(events, |ui| {
            let view = View {
                frame: &frame,
                facts,
                reader: &Reader::Missing,
                now: 60_000,
            };
            mining.page(ui, &view, stash);
        });
    }

    fn tap(screen: &Screen, mining: &mut Mining, stash: &mut Stash, facts: &Facts, at: Pos2) {
        for down in [true, false] {
            draw(screen, mining, stash, facts, Some((at, down)));
            draw(screen, mining, stash, facts, None);
        }
    }

    #[test]
    fn every_sheet_draws_in_every_size_with_every_rock() {
        let facts = facts();
        for size in Screen::SIZES {
            let screen = Screen::new(size);
            for sheet in [Sheet::Rock, Sheet::Cargo, Sheet::Lasers] {
                let (mut mining, mut stash) = page(sheet);
                draw(&screen, &mut mining, &mut stash, &facts, None);
                mining.adding = true;
                mining.draft = Some(Draft::default());
                draw(&screen, &mut mining, &mut stash, &facts, None);
            }
            let (mut mining, mut stash) = page(Sheet::Rock);
            for rock in 0..facts.rocks.len() {
                for on_nyx in [true, false] {
                    mining.on_nyx = on_nyx;
                    mining.picked = Some(rock);
                    draw(&screen, &mut mining, &mut stash, &facts, None);
                    mining.show(Some(facts.rocks[rock].kind(on_nyx).signal * 3), &facts);
                    draw(&screen, &mut mining, &mut stash, &facts, None);
                }
            }
            for number in [None, Some(1), Some(2000), Some(10_000), Some(59_000)] {
                mining.show(number, &facts);
                draw(&screen, &mut mining, &mut stash, &facts, None);
            }
            for miner in &facts.miners {
                stash.set_miner(&miner.name);
                mining.sheet = Sheet::Lasers;
                for slot in 0..3 {
                    mining.slot = slot;
                    draw(&screen, &mut mining, &mut stash, &facts, None);
                }
            }
        }
    }

    #[test]
    fn a_number_that_was_read_stays_until_there_is_another() {
        let facts = facts();
        let (mut mining, mut stash) = page(Sheet::Rock);
        let reads = |n| Reader::Reads(n, "SC Watch".to_owned());
        mining.hear(&reads(3170), &facts, &stash);
        assert_eq!((mining.number, mining.mass), (Some(3170), Some(7000.0)));
        // Two of the same are the same kind: the mass stays.
        mining.hear(&reads(6340), &facts, &stash);
        assert_eq!((mining.number, mining.mass), (Some(6340), Some(7000.0)));
        // What the player types holds while the reader says nothing new.
        mining.show(Some(2000), &facts);
        assert_eq!(mining.mass, Some(7000.0), "a wreck is no other rock");
        mining.show(Some(4240), &facts);
        assert_eq!(mining.mass, None, "that was of another rock");
        mining.hear(&reads(6340), &facts, &stash);
        mining.hear(&Reader::Looking("SC Watch".to_owned()), &facts, &stash);
        assert_eq!(mining.number, Some(4240));
        mining.hear(&reads(3170), &facts, &stash);
        assert_eq!(mining.number, Some(3170));
        // Not while the player types one, and not when it is off.
        mining.open_pad(Field::Scan);
        mining.hear(&reads(3400), &facts, &stash);
        assert_eq!(mining.number, Some(3170));
        mining.leave();
        stash.set_auto_read(false);
        mining.hear(&reads(3400), &facts, &stash);
        assert_eq!(mining.number, Some(3170));
    }

    #[test]
    fn a_rock_on_the_hud_fills_the_boxes_in() {
        let facts = facts();
        let mut stash = Stash::default();
        stash.set_miner("GOLEM");
        let mut mining = Mining::default();
        let gold = |resistance, changes: (Option<f64>, Option<f64>), instability| {
            Hud::Shows(Measured {
                name: "GOLD (ORE)".to_owned(),
                mass: 3122.0,
                resistance,
                resistance_change: changes.0,
                instability: Some(instability),
                instability_change: changes.1,
                verdict: "IMPOSSIBLE".to_owned(),
            })
        };
        let of = |m: &Mining| (m.mass, m.resistance, m.instability);
        let is = (Some(3122.0), Some(42.0), Some(121.57));
        // The same rock from afar and up close, where the HUD has the laser in its numbers.
        mining.see(&gold(42.0, (None, None), 121.57), &facts, &stash);
        assert_eq!(of(&mining), is);
        assert!(mining.as_read().is_some());
        mining.see(&gold(53.0, (Some(24.0), Some(34.0)), 164.12), &facts, &stash);
        assert_eq!(of(&mining), is);

        // What the player types stays until there is another rock.
        mining.resistance = Some(40.0);
        assert!(mining.as_read().is_none());
        mining.see(&gold(53.0, (Some(24.0), Some(34.0)), 164.12), &facts, &stash);
        assert_eq!(mining.resistance, Some(40.0));
        mining.see(&Hud::Empty, &facts, &stash);
        mining.see(&Hud::Unread, &facts, &stash);
        assert_eq!(mining.resistance, Some(40.0));
        mining.gadget = Some("Sabir".to_owned());
        let Hud::Shows(mut next) = gold(10.0, (None, None), 30.5) else {
            unreachable!()
        };
        next.mass = 900.0;
        let next = Hud::Shows(next);
        mining.open_pad(Field::Mass);
        mining.see(&next, &facts, &stash);
        assert_eq!(mining.mass, Some(3122.0), "not while the player types");
        mining.leave();
        mining.see(&next, &facts, &stash);
        assert_eq!(of(&mining), (Some(900.0), Some(10.0), Some(30.5)));
        assert_eq!(mining.gadget, None, "that was on the other rock");

        // A scan number of another kind clears the page, and the rock comes back.
        mining.show(Some(3170), &facts);
        mining.show(Some(4240), &facts);
        assert_eq!(mining.mass, None);
        mining.see(&next, &facts, &stash);
        assert_eq!(mining.mass, Some(900.0));
        stash.set_auto_read(false);
        mining.see(&gold(42.0, (None, None), 121.57), &facts, &stash);
        assert_eq!(mining.mass, Some(900.0));
    }

    /// The game's frame with the player in a seat of a ship.
    fn sitting(class: &str, seat: &str) -> TelemetryStreamResponse {
        let mut frame = demo::frame_at(80.0, 1);
        let ship = frame.vehicle.as_mut().and_then(|v| v.state.as_mut());
        class.clone_into(&mut ship.expect("a ship").class_name);
        let state = frame.actor.as_mut().and_then(|a| a.state.as_mut());
        seat.clone_into(&mut state.expect("on board").seat_name);
        frame
    }

    fn named(laser: &str, modules: &[&str], at: i64) -> Gear {
        let part = |m: &&str| crate::scan::Part {
            name: (*m).to_owned(),
            ..Default::default()
        };
        Gear {
            laser: laser.to_owned(),
            modules: modules.iter().map(part).collect(),
            at,
        }
    }

    #[test]
    fn the_laser_the_hud_names_is_that_of_the_seat() {
        let facts = facts();
        let (mut mining, mut stash) = page(Sheet::Rock);
        let mole = facts.miner("MOLE").expect("known");
        let lasers = |stash: &Stash| stash.heads(mole).into_iter().map(|h| h.laser).collect::<Vec<_>>();
        mining.board(&sitting("ARGO_MOLE", "Pilot Seat"), &facts, &mut stash, 1000);
        assert_eq!(stash.miner(&facts).map(|m| m.name.as_str()), Some("MOLE"));
        // At the pilot's seat the HUD has none to name.
        mining.fit(&named("", &[], 2000), &facts, &mut stash);
        assert_eq!(mining.gear.as_ref().map(|g| &g.1), Some(&Reading::Nameless));
        assert_eq!(lasers(&stash), ["Arbor MH2"; 3]);

        let helix = named("HELIX II", &["RIEGER-C3", "RIEGER-C3", "FOCUS III"], 4000);
        mining.board(&sitting("ARGO_MOLE", "Left Turret"), &facts, &mut stash, 5000);
        assert_eq!((mining.seat, &mining.gear), (0, &None));
        mining.fit(&helix, &facts, &mut stash);
        assert_eq!(lasers(&stash), ["Arbor MH2"; 3], "that was in another seat");
        mining.fit(
            &Gear {
                at: 6000,
                ..helix.clone()
            },
            &facts,
            &mut stash,
        );
        assert_eq!(lasers(&stash), ["Helix II", "Arbor MH2", "Arbor MH2"]);
        assert_eq!(
            stash.heads(mole)[0].modules,
            ["Rieger-C3", "Rieger-C3", "Focus III"]
        );
        // A name without a side is the front one.
        mining.board(&sitting("ARGO_MOLE", "Mining Turret"), &facts, &mut stash, 7000);
        mining.fit(&named("KLEIN-S2", &[], 8000), &facts, &mut stash);
        assert_eq!(lasers(&stash), ["Helix II", "Klein-S2", "Arbor MH2"]);
        // What it can't tell changes nothing, and neither does anything while it is off.
        mining.fit(&named("WHATNOT", &[], 9000), &facts, &mut stash);
        stash.set_auto_read(false);
        mining.fit(&named("IMPACT II", &[], 10_000), &facts, &mut stash);
        assert_eq!(lasers(&stash), ["Helix II", "Klein-S2", "Arbor MH2"]);
        // On foot there is no seat.
        mining.board(&sitting("ARGO_MOLE", ""), &facts, &mut stash, 11_000);
        assert_eq!(mining.seat, 1);
    }

    #[test]
    fn auto_and_manual_are_a_touch_apart() {
        let facts = facts();
        let screen = Screen::new(Screen::SIZES[0]);
        let (mut mining, mut stash) = page(Sheet::Lasers);
        let mole = facts.miner("MOLE").expect("known");
        mining.board(&sitting("ARGO_MOLE", "Front Turret"), &facts, &mut stash, 1000);
        mining.fit(&named("HELIX II", &["RIEGER-C3"], 2000), &facts, &mut stash);
        assert!(stash.seen(mole, 1).is_some());
        let press = |at: Pos2, stash: &mut Stash| {
            for down in [None, Some(true), None, Some(false), None] {
                let events = down.map(|down| touch::tests::finger(at, down));
                screen.draw(events.unwrap_or_default(), |ui| {
                    let row = Rect::from_min_size(Pos2::ZERO, vec2(940.0, 42.0));
                    mining.auto_or_manual(ui, row, &facts, mole, stash);
                });
            }
        };
        press(pos2(170.0, 20.0), &mut stash);
        assert!(stash.by_hand(mole) && stash.seen(mole, 1).is_none());
        press(pos2(170.0, 20.0), &mut stash);
        assert!(stash.by_hand(mole));
        press(pos2(50.0, 20.0), &mut stash);
        assert_eq!(stash.seen(mole, 1).map(|h| h.laser.as_str()), Some("Helix II"));

        // The second laser of the list, not the one the HUD names.
        let at = pos2(282.0, 247.0);
        draw(&screen, &mut mining, &mut stash, &facts, None);
        tap(&screen, &mut mining, &mut stash, &facts, at);
        assert!(stash.by_hand(mole));
        assert_eq!(stash.heads(mole)[1].laser, "Lancet MH2");
    }

    #[test]
    fn the_game_only_knows_better_about_one_laser() {
        let facts = facts();
        let helix = Head {
            laser: "Helix II".to_owned(),
            ..Head::default()
        };
        let one = Fitted::of(&facts, &helix).expect("known");
        let three = [one.clone(), one.clone(), one];
        let rock = |mass: f64| Deposit {
            mass,
            resistance: 20.0,
            per_kg: PER_KG,
        };
        assert!(one_is_enough(rock(7000.0), &three, None));
        assert!(!one_is_enough(rock(40_000.0), &three, None), "it takes two");
        assert!(!one_is_enough(rock(1e6), &three, None));
    }

    #[test]
    fn a_rock_of_nyx_is_told_by_its_number_or_by_the_place() {
        use sc_telemetry_proto::v1::{ActorFrame, ActorLocation, ActorState, LocationName};
        let at = |names: &[&str]| {
            let hierarchy = names.iter().map(|n| LocationName {
                id: String::new(),
                display_name: (*n).to_owned(),
            });
            TelemetryStreamResponse {
                actor: Some(ActorFrame {
                    state: Some(ActorState {
                        location: Some(ActorLocation {
                            hierarchy: hierarchy.collect(),
                            ..ActorLocation::default()
                        }),
                        ..ActorState::default()
                    }),
                    ..ActorFrame::default()
                }),
                ..TelemetryStreamResponse::default()
            }
        };
        let facts = facts();
        let mut stash = Stash::default();
        let mut mining = Mining::default();
        let is = |m: &Mining, ship| {
            let (per_kg, nyx) = m.per_kg(&facts, ship);
            assert!((per_kg - if nyx { 1.45 } else { 0.2 }).abs() < 1e-9);
            nyx
        };
        let shown = |m: &Mining| {
            let first = m.found(&facts).matches[0];
            (facts.rocks[first.rock].name.clone(), first.count)
        };
        // The number alone says it.
        assert!(!is(&mining, true));
        mining.show(Some(1782), &facts);
        assert_eq!(shown(&mining), ("Gold".to_owned(), 1));
        assert!(is(&mining, true));
        mining.show(Some(3585), &facts);
        assert!(!is(&mining, true));
        // One of them elsewhere, or two on Nyx I.
        mining.show(Some(3540), &facts);
        assert_eq!(
            (shown(&mining), is(&mining, true)),
            (("Beryl".to_owned(), 1), false)
        );
        mining.board(&at(&["Nyx", "Nyx I"]), &facts, &mut stash, 0);
        assert_eq!(
            (shown(&mining), is(&mining, true)),
            (("Beryl".to_owned(), 2), true)
        );
        mining.show(Some(10_710), &facts);
        assert_eq!(shown(&mining), ("Aluminum".to_owned(), 5));
        // Without a number, what a ship can break there, but nothing for a ROC.
        mining.show(None, &facts);
        assert!(is(&mining, true) && !is(&mining, false));
        // The HUD's name counts for more than a number that may be another rock's.
        let read = |name: &str| {
            Hud::Shows(Measured {
                name: name.to_owned(),
                mass: 3122.0,
                resistance: 42.0,
                resistance_change: None,
                instability: None,
                instability_change: None,
                verdict: String::new(),
            })
        };
        mining.see(&read("GOLD (ORE)"), &facts, &stash);
        mining.number = Some(4270);
        assert!(is(&mining, true));
        mining.measured = None;
        mining.see(&read("FEYNMALINE"), &facts, &stash);
        assert!(!is(&mining, true));
        // The place stays while the game doesn't say, and goes with another.
        mining.number = None;
        mining.measured = None;
        mining.board(&at(&[]), &facts, &mut stash, 0);
        assert!(is(&mining, true));
        mining.board(&at(&["Nyx", "Glaciem Ring"]), &facts, &mut stash, 0);
        assert!(!is(&mining, true));
    }

    #[test]
    fn mass_resistance_and_instability_are_typed_in_turn() {
        let facts = facts();
        let screen = Screen::new(Screen::SIZES[0]);
        let mut stash = Stash::default();
        let mut mining = Mining::default();
        // A finger hits what the frame before it showed.
        draw(&screen, &mut mining, &mut stash, &facts, None);
        let mut tap = |mining: &mut Mining, x, y| tap(&screen, mining, &mut stash, &facts, pos2(x, y));
        tap(&mut mining, 50.0, 50.0);
        assert!(mining.typing(), "the box for the mass");
        // The keys are in four columns on the left. The last is NEXT.
        let width = (946.0 - 2.0 * GAP) / 3.06;
        let (seven, next) = ((width * 0.12, 120.0), (width * 0.88, 330.0));
        for field in [Field::Mass, Field::Resistance, Field::Instability] {
            assert_eq!(mining.pad.as_ref().map(|p| p.0.clone()), Some(field));
            tap(&mut mining, seven.0, seven.1);
            tap(&mut mining, next.0, next.1);
        }
        assert!(!mining.typing());
        assert_eq!(
            (mining.mass, mining.resistance, mining.instability),
            (Some(7.0), Some(7.0), Some(7.0))
        );
    }

    #[test]
    fn the_vehicle_the_player_sits_in_is_the_one_they_mine_with() {
        let facts = facts();
        let of = |class| miner_of(&facts, class).map(|m| m.name.as_str());
        assert_eq!(of("ARGO_MOLE_Carbon"), Some("MOLE"));
        assert_eq!(of("MISC_Prospector"), Some("PROSPECTOR"));
        assert_eq!(of("GRIN_ROC_DS"), Some("ROC-DS"));
        assert_eq!(of("GRIN_ROC"), Some("ROC"));
        assert_eq!(of("ARGO_ATLS_GEO"), Some("ATLS GEO"));
        assert_eq!(of("ARGO_ATLS"), None);
        assert_eq!(of("ANVL_Hornet_F7C"), None);
    }

    #[test]
    fn numbers_and_times_read_well() {
        assert_eq!(long(7000.0), "7,000");
        assert_eq!(long(1234.5), "1,234.5");
        assert_eq!(clock(6_114_000), "1:41:54");
        assert_eq!(clock(1), "0:00:01");
    }

    #[test]
    fn hunted_ores_are_targets_until_there_is_enough() {
        let facts = facts();
        let mut stash = demo::stash(0);
        let names = |stash: &Stash| -> Vec<String> {
            let list = ore_list(&facts, stash, false);
            list.iter().map(|o| facts.rocks[o.rock].name.clone()).collect()
        };
        assert_eq!(names(&stash), ["Quantainium", "Lindinium", "Sadaryx"]);
        stash.store("Lindinium", 0.23);
        assert_eq!(names(&stash), ["Quantainium", "Sadaryx"]);
        assert_eq!(ore_list(&facts, &stash, true).len(), facts.rocks.len());
        stash.set_miner("ROC");
        assert!(facts.rocks[in_order(&facts, &stash)[0]].by == By::Vehicle);
    }
}

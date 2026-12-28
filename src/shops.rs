//! The SHOPS page: which shops sell a thing, and for how much. The player types a part of its name
//! and touches the right one, as on the site the answers come from ([`crate::cstone`]).

use eframe::egui::{
    Align2, Color32, Event, Key as Button, Rect, ScrollArea, Sense, Stroke, Ui, UiBuilder, pos2, vec2,
};
use sc_telemetry_proto::v1::TelemetryStreamResponse;

use crate::cstone::{Answer, Finder, Shop};
use crate::facts::{Blueprint, Facts};
use crate::panel::{
    LETTERS, Look, card, cell, columns, key, letters, page_size, put, put_galley, row_key, rows, take,
};
use crate::read;
use crate::theme::{AMBER, BRIGHT, CYAN, DIM, FAINT, GREY, MUTED, ON, ROW, TEAL, mono, sans};
use crate::tiles::{heading, thousands};
use crate::widgets::{paragraph, shrunk};

/// The page's height where the window leaves it less: then it scrolls.
const LEAST: f32 = 400.0;
const NARROW: f32 = 760.0;
const GAP: f32 = 14.0;
/// The line about the site, along the foot.
const FOOT: f32 = 20.0;
/// What nobody sells, as the site shows it: grey.
const UNSOLD: Color32 = Color32::from_rgb(0x6c, 0x75, 0x7a);

pub struct View<'a> {
    pub frame: &'a TelemetryStreamResponse,
    /// For what can be made from a blueprint.
    pub facts: Option<&'a Facts>,
    /// In Unix milliseconds.
    pub now: i64,
}

pub struct Shops {
    finder: Finder,
    search: String,
    /// The letters are up.
    typing: bool,
    /// What the search finds, by its place in the site's list; and of which search and list.
    found: Vec<usize>,
    found_for: (String, i64),
    /// Id and name.
    chosen: Option<(String, String)>,
    /// Only the shops of this system.
    system: Option<String>,
    demo: bool,
}

fn number(n: usize) -> String {
    thousands(i64::try_from(n).unwrap_or_default())
}

fn price(price: u64) -> String {
    thousands(i64::try_from(price).unwrap_or_default())
}

fn count(n: usize) -> String {
    if n == 1 {
        "1 SHOP".to_owned()
    } else {
        format!("{} SHOPS", number(n))
    }
}

/// The systems of these shops, which come in their order, with how many are in each.
fn systems(shops: &[Shop]) -> Vec<(&str, usize)> {
    let mut all: Vec<(&str, usize)> = Vec::new();
    for shop in shops {
        match all.last_mut() {
            Some(last) if last.0 == shop.system => last.1 += 1,
            _ => all.push((&shop.system, 1)),
        }
    }
    all
}

/// How old the site's list is: `TODAY`, `3 DAYS AGO`.
fn age(at: i64, now: i64) -> String {
    match (now - at) / 86_400_000 {
        ..=0 => "TODAY".to_owned(),
        1 => "YESTERDAY".to_owned(),
        n => format!("{n} DAYS AGO"),
    }
}

impl Shops {
    pub fn new(finder: Finder, demo: bool) -> Self {
        Self {
            finder,
            search: String::new(),
            typing: false,
            found: Vec::new(),
            found_for: Default::default(),
            chosen: None,
            system: None,
            demo,
        }
    }

    /// Whether the player is typing, so that no key picks a page.
    pub fn typing(&self) -> bool {
        self.typing
    }

    /// Puts the letters away.
    pub fn leave(&mut self) {
        self.typing = false;
    }

    /// Whether any shop sells it, as far as that is known.
    pub fn is_sold(&self, id: &str) -> Option<bool> {
        self.finder.is_sold(id)
    }

    /// Shows where an item is sold.
    pub fn choose(&mut self, id: &str, name: &str) {
        self.finder.remember(id, name);
        self.chosen = Some((id.to_owned(), name.to_owned()));
        self.system = None;
        self.typing = false;
    }

    /// As [`Self::choose`], for an item picked elsewhere: what was typed here has nothing to do with it.
    pub fn show(&mut self, id: &str, name: &str) {
        self.search.clear();
        self.choose(id, name);
    }

    /// Draws the page. Returns the name of a blueprint that the player wants to see.
    pub fn page(&mut self, ui: &mut Ui, view: &View<'_>) -> Option<String> {
        self.finder.open(view.now);
        self.look_up();
        if self.chosen.is_none() {
            self.typing = true;
        }
        let mut wanted = None;
        ScrollArea::vertical()
            .id_salt("shops")
            .auto_shrink(false)
            .show(ui, |ui| {
                let (rest, _) = ui.allocate_exact_size(page_size(ui, LEAST), Sense::hover());
                let foot = rest.with_min_y(rest.bottom() - FOOT);
                self.credit(ui, foot, view.now);
                let rest = rest.with_max_y(foot.top() - 4.0);
                match self.chosen.clone() {
                    Some(chosen) if !self.typing => wanted = self.shops(ui, rest, view, &chosen),
                    _ => self.type_it(ui, rest, view.now),
                }
            });
        wanted
    }

    /// Finds what was typed, if that or the list changed.
    fn look_up(&mut self) {
        let Some(list) = &self.finder.list else { return };
        if self.found_for.0 != self.search || self.found_for.1 != list.at {
            self.found = list.find(&self.search);
            self.found_for = (self.search.clone(), list.at);
        }
    }

    /// Whose shops these are, and how old the list is.
    fn credit(&self, ui: &Ui, rect: Rect, now: i64) {
        let painter = ui.painter_at(rect);
        let y = rect.center().y + 2.0;
        let (text, colour) = match (&self.finder.list, &self.finder.list_problem) {
            _ if self.demo => ("DEMO: MADE-UP SHOPS AND PRICES".to_owned(), AMBER),
            (Some(list), _) => {
                let items = number(list.items.len());
                (format!("LIST FROM {}, {items} ITEMS", age(list.at, now)), MUTED)
            }
            (None, Some(_)) => ("NO LIST".to_owned(), AMBER),
            (None, None) => ("GETTING THE LIST…".to_owned(), MUTED),
        };
        let at = pos2(rect.right(), y);
        let half = rect.width() * 0.4;
        let right = put(
            &painter,
            at,
            Align2::RIGHT_CENTER,
            &text,
            sans(10.5),
            colour,
            half,
        );
        let room = right.left() - rect.left() - 12.0;
        let by = "SHOPS AND PRICES BY CORNERSTONE UNIVERSAL ITEM FINDER · FINDER.CSTONE.SPACE";
        let at = pos2(rect.left(), y);
        put(&painter, at, Align2::LEFT_CENTER, by, sans(10.5), MUTED, room);
    }

    /// The box with what was typed. Returns whether it was touched.
    fn field(&self, ui: &Ui, rect: Rect) -> bool {
        let pressed = row_key(ui, rect, "field", "SEARCH", Some(ROW));
        let painter = ui.painter_at(rect);
        card(&painter, rect, ROW, CYAN);
        let note = match self.found.len() {
            _ if self.search.is_empty() => String::new(),
            1 => "1 MATCH".to_owned(),
            n => format!("{} MATCHES", number(n)),
        };
        let at = rect.right_center() - vec2(12.0, 0.0);
        let room = rect.width() * 0.35;
        let note = put(&painter, at, Align2::RIGHT_CENTER, &note, sans(11.0), MUTED, room);
        let at = rect.left_center() + vec2(12.0, 0.0);
        let room = note.left() - at.x - 8.0;
        if self.search.is_empty() {
            let text = "TYPE A PART OF ITS NAME";
            put(&painter, at, Align2::LEFT_CENTER, text, sans(15.0), DIM, room);
            return pressed;
        }
        let lit = self.typing && ui.ctx().input(|i| i.time).fract() < 0.5;
        let text = format!("{}{}", self.search, if lit { "_" } else { " " });
        let line = shrunk(&painter, &text, sans(21.0), BRIGHT, room);
        put_galley(&painter, at, Align2::LEFT_CENTER, line, BRIGHT);
        pressed
    }

    fn type_it(&mut self, ui: &mut Ui, rect: Rect, now: i64) {
        let narrow = rect.width() < NARROW;
        let shares = if narrow { [1.35, 1.0] } else { [1.65, 1.0] };
        let [mut left, right] = columns(rect, GAP, shares);
        let top = take(&mut left, 48.0, 9.0);
        let clear = top.with_min_x(top.right() - 84.0);
        // With nothing typed it leads back to what was looked at.
        let back = self.search.is_empty() && self.chosen.is_some();
        let label = if back { "BACK" } else { "CLEAR" };
        if key(ui, clear, "clear", label, "", Look::Plain) {
            self.search.clear();
            self.typing = !back;
        }

        let before = 27.0 + 40.0;
        let room = left.height() - before - 10.0;
        let shown = room >= LETTERS && !self.finder.before.is_empty();
        let height = if shown { room } else { left.height() };
        let height = height.min(LETTERS * 1.5);
        let board = take(&mut left, height, 10.0);
        letters(ui, board, &mut self.search);
        self.look_up();
        // After the letters, so that it shows them at once.
        self.field(ui, top.with_max_x(clear.left() - 6.0));
        if shown {
            let line = heading(ui, left, "LOOKED UP BEFORE", None).with_max_y(left.top() + before);
            let most = if narrow { 3 } else { 4 };
            let mut picked = None;
            for (i, (id, name)) in self.finder.before.iter().take(most).enumerate() {
                if key(
                    ui,
                    cell(line, 6.0, most, i),
                    ("before", id),
                    name,
                    "",
                    Look::Plain,
                ) {
                    picked = Some((id.clone(), name.clone()));
                }
            }
            if let Some((id, name)) = picked {
                self.show(&id, &name);
                return;
            }
        }

        let enter = ui.ctx().input(|i| {
            let enter = |e: &Event| {
                matches!(
                    e,
                    Event::Key {
                        key: Button::Enter,
                        pressed: true,
                        ..
                    }
                )
            };
            i.events.iter().any(enter)
        });
        let first = self.found.first().copied().filter(|_| enter);
        self.suggestions(ui, right, now, first);
    }

    /// The items that what was typed can mean. `first` is one picked with a real keyboard.
    fn suggestions(&mut self, ui: &mut Ui, rect: Rect, now: i64, first: Option<usize>) {
        let title = match self.finder.list {
            Some(_) if self.search.is_empty() || !self.found.is_empty() => "IS IT ONE OF THESE?",
            Some(_) => "NOTHING LIKE IT",
            None => "THE ITEMS",
        };
        let body = heading(ui, rect, title, None);
        let text = match (&self.finder.list, &self.finder.list_problem) {
            (None, None) => "Asking cstone for its list of items. That takes a moment, once a day.",
            (None, Some(problem)) => {
                let problem = problem.clone();
                self.trouble(ui, body, now, &problem);
                return;
            }
            (Some(_), _) if self.search.is_empty() => {
                "What you type finds items here. Touch the right one to see the shops that sell it.\n\nThose \
                 in grey are sold nowhere."
            }
            (Some(_), _) if self.found.is_empty() => {
                "cstone knows of no item with that in its name. Try a shorter part of it."
            }
            _ => "",
        };
        if !text.is_empty() {
            let text = paragraph(ui.painter(), text, sans(13.0), MUTED, body.width(), 8);
            ui.painter().galley(body.min, text, MUTED);
            return;
        }
        if let Some((id, name)) = self.names(ui, body).or_else(|| self.item(first?)) {
            self.choose(&id, &name);
        }
    }

    fn item(&self, i: usize) -> Option<(String, String)> {
        let item = self.finder.list.as_ref()?.items.get(i)?;
        Some((item.id.clone(), item.name.clone()))
    }

    /// The rows of items found. Returns the one touched.
    fn names(&self, ui: &mut Ui, rect: Rect) -> Option<(String, String)> {
        let list = self.finder.list.as_ref()?;
        let chosen = self.chosen.as_ref().filter(|_| !self.typing);
        let mut picked = None;
        rows(
            ui,
            rect,
            ("items", &self.search),
            38.0,
            self.found.len(),
            |ui, area, i| {
                let Some(item) = self.found.get(i).and_then(|i| list.items.get(*i)) else {
                    return;
                };
                let is = chosen.is_some_and(|c| c.0 == item.id);
                name_row(ui, area, &item.id, &item.name, Some(item.sold), is).then(|| {
                    picked = Some((item.id.clone(), item.name.clone()));
                });
            },
        );
        picked
    }

    /// What went wrong, with a key to ask once more.
    fn trouble(&mut self, ui: &Ui, rect: Rect, now: i64, problem: &str) {
        let text = paragraph(ui.painter(), problem, sans(13.0), AMBER, rect.width(), 6);
        let under = rect.top() + text.size().y + 12.0;
        ui.painter().galley(rect.min, text, AMBER);
        let area = Rect::from_min_size(pos2(rect.left(), under), vec2(rect.width().min(190.0), 44.0));
        let look = if self.finder.may_retry(now) {
            Look::Opens
        } else {
            Look::Dead
        };
        if key(ui, area, "again", "TRY AGAIN", "", look) {
            self.finder.retry();
        }
    }

    fn shops(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        view: &View<'_>,
        (id, name): &(String, String),
    ) -> Option<String> {
        self.finder.follow(id, view.now);
        let narrow = rect.width() < NARROW;
        let shares = if narrow { [1.0, 1.7] } else { [1.0, 2.2] };
        let [mut left, right] = columns(rect, GAP, shares);
        if self.field(ui, take(&mut left, 44.0, 8.0)) {
            self.typing = true;
        }
        let picked = if self.search.is_empty() {
            self.looked_up(ui, left, id)
        } else {
            self.names(ui, left)
        };

        let made = |b: &&Blueprint| b.id == *id;
        let blueprint = view.facts.and_then(|f| f.blueprints.iter().find(made));
        let least = match self.finder.answer(id) {
            Answer::Sold(shops) => shops.iter().filter_map(|s| s.price).min(),
            _ => None,
        };
        let from = least.map(|p| format!("FROM {} aUEC", price(p)));
        let words: Vec<_> = blueprint.map(Blueprint::what).into_iter().chain(from).collect();
        let note = words.join(" · ");
        let mut rest = heading(ui, right, &name.to_uppercase(), Some((&note, DIM)));
        let keys = take(&mut rest, 44.0, 8.0);
        let wanted = self.where_sold(ui, keys, rest, view, id, blueprint);
        if let Some((id, name)) = picked {
            self.choose(&id, &name);
        }
        wanted
    }

    /// What the player looked up before, in place of what a search finds.
    fn looked_up(&self, ui: &mut Ui, rect: Rect, chosen: &str) -> Option<(String, String)> {
        let body = heading(ui, rect, "LOOKED UP BEFORE", None);
        let mut picked = None;
        let before = &self.finder.before;
        rows(ui, body, "before", 38.0, before.len(), |ui, area, i| {
            let (id, name) = &before[i];
            if name_row(ui, area, id, name, self.finder.is_sold(id), id == chosen) {
                picked = Some(before[i].clone());
            }
        });
        picked
    }

    /// The shops, by system. Returns the name of the blueprint, if its key was pressed.
    fn where_sold(
        &mut self,
        ui: &mut Ui,
        keys: Rect,
        rect: Rect,
        view: &View<'_>,
        id: &str,
        blueprint: Option<&Blueprint>,
    ) -> Option<String> {
        let shops: &[Shop] = match self.finder.answer(id) {
            Answer::Sold(shops) => shops,
            _ => &[],
        };
        let all = systems(shops);
        let mut picks: Vec<(Option<&str>, String, String)> = all
            .iter()
            .map(|(system, n)| (Some(*system), system.to_uppercase(), count(*n)))
            .collect();
        if all.len() > 1 {
            let of = format!("IN {} SYSTEMS", all.len());
            picks.insert(0, (None, count(shops.len()), of));
        }
        let cells = (picks.len() + usize::from(blueprint.is_some())).max(3);
        let mut system = self.system.clone();
        for (i, (of, label, word)) in picks.iter().enumerate() {
            let is = *of == system.as_deref() || picks.len() == 1;
            let look = if is { Look::Chosen } else { Look::Plain };
            if key(ui, cell(keys, 6.0, cells, i), ("system", i), label, word, look) {
                system = of.map(str::to_owned);
            }
        }
        let mut wanted = None;
        if let Some(blueprint) = blueprint {
            let area = cell(keys, 6.0, cells, cells - 1);
            if key(
                ui,
                area,
                "blueprint",
                "BLUEPRINT",
                "IT CAN BE CRAFTED",
                Look::Opens,
            ) {
                wanted = Some(blueprint.name.clone());
            }
        }

        match self.finder.answer(id) {
            Answer::Sold(shops) => {
                let here = read::text(view.frame, "location_system");
                // Where all ask the same, none is the cheapest.
                let prices = || shops.iter().filter_map(|s| s.price);
                let cheapest = prices().min().filter(|least| prices().any(|p| p > *least));
                by_system(ui, rect, (id, &system), shops, system.as_deref(), &here, cheapest);
            }
            Answer::Problem(problem) => {
                let problem = problem.to_owned();
                self.trouble(ui, rect, view.now, &problem);
            }
            Answer::Asking => say(ui, rect, "Asking cstone where it is sold…", MUTED),
            Answer::Unsold => {
                let more = if blueprint.is_some() {
                    " It can be crafted, though: see its blueprint."
                } else {
                    " It may be a reward, or something to find."
                };
                let text = format!("No shop sells it, as far as cstone knows.{more}");
                say(ui, rect, &text, GREY);
            }
        }
        self.system = system;
        wanted
    }
}

fn say(ui: &Ui, rect: Rect, text: &str, colour: Color32) {
    let text = paragraph(ui.painter(), text, sans(14.0), colour, rect.width(), 5);
    ui.painter().galley(rect.min + vec2(0.0, 4.0), text, colour);
}

/// An item's name, and whether it is sold. Returns whether it was touched.
fn name_row(ui: &Ui, area: Rect, id: &str, name: &str, sold: Option<bool>, chosen: bool) -> bool {
    let pressed = row_key(ui, area, id, name, chosen.then_some(TEAL));
    let painter = ui.painter_at(area);
    let (word, colour, tone) = match sold {
        Some(false) => ("NOT SOLD", UNSOLD, UNSOLD),
        Some(true) => ("SOLD", ON, BRIGHT),
        None => ("", ON, BRIGHT),
    };
    let (colour, tone) = if chosen { (BRIGHT, BRIGHT) } else { (colour, tone) };
    let at = area.right_center() - vec2(8.0, 0.0);
    let word = put(&painter, at, Align2::RIGHT_CENTER, word, sans(10.5), colour, 60.0);
    let at = area.left_center() + vec2(8.0, 0.0);
    let room = word.left() - at.x - 8.0;
    let line = shrunk(&painter, name, sans(14.0), tone, room);
    put_galley(&painter, at, Align2::LEFT_CENTER, line, tone);
    pressed
}

/// A list that scrolls: each system with its shops in the order of their names.
fn by_system(
    ui: &mut Ui,
    rect: Rect,
    id: impl eframe::egui::AsIdSalt,
    shops: &[Shop],
    only: Option<&str>,
    here: &str,
    cheapest: Option<u64>,
) {
    const HEAD: f32 = 30.0;
    const LINE: f32 = 42.0;
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let scroll = ScrollArea::vertical().id_salt(id).auto_shrink(false);
        scroll.show(ui, |ui| {
            // The bar lies over what is at the right edge.
            let width = ui.available_width() - 8.0;
            for (system, n) in systems(shops) {
                if only.is_some_and(|o| o != system) {
                    continue;
                }
                let (area, _) = ui.allocate_exact_size(vec2(width, HEAD), Sense::hover());
                if ui.is_rect_visible(area) {
                    let (note, colour) = if system.eq_ignore_ascii_case(here) {
                        (format!("YOU ARE HERE · {}", count(n)), CYAN)
                    } else {
                        (count(n), DIM)
                    };
                    let part = &mut ui.new_child(UiBuilder::new().max_rect(area));
                    let area = area.with_min_y(area.top() + 4.0);
                    heading(part, area, &system.to_uppercase(), Some((&note, colour)));
                }
                for shop in shops.iter().filter(|s| s.system == system) {
                    let (area, _) = ui.allocate_exact_size(vec2(width, LINE), Sense::hover());
                    if ui.is_rect_visible(area) {
                        shop_row(ui, area, shop, cheapest);
                    }
                }
            }
        });
    });
}

fn shop_row(ui: &Ui, area: Rect, shop: &Shop, cheapest: Option<u64>) {
    let painter = ui.painter_at(area);
    let foot = area.bottom() - 0.5;
    let line = [pos2(area.left(), foot), pos2(area.right(), foot)];
    painter.line_segment(line, Stroke::new(1.0, FAINT));
    let y = area.center().y;
    let (right, left) = (area.right() - 4.0, area.left() + 4.0);
    // When someone last saw it there: a price from long ago may be another now.
    if let Some(seen) = shop.seen() {
        let at = pos2(right, y - 1.0);
        put(&painter, at, Align2::RIGHT_BOTTOM, "SEEN", sans(9.0), DIM, 60.0);
        put(&painter, at, Align2::RIGHT_TOP, &seen, sans(11.0), MUTED, 60.0);
    }
    let is_cheapest = shop.price.is_some() && shop.price == cheapest;
    let colour = if is_cheapest { ON } else { BRIGHT };
    let text = shop.price.map_or_else(|| "—".to_owned(), price);
    let at = pos2(right - 70.0, y);
    let number = put(
        &painter,
        at,
        Align2::RIGHT_CENTER,
        &text,
        mono(17.0),
        colour,
        130.0,
    );
    let room = number.left() - left - 10.0;
    let at = pos2(left, y + 3.0);
    let name = put(
        &painter,
        at,
        Align2::LEFT_BOTTOM,
        &shop.name,
        sans(14.5),
        BRIGHT,
        room * 0.6,
    );
    let beside = pos2(name.right() + 8.0, at.y - 1.0);
    let rest = left + room - beside.x;
    put(
        &painter,
        beside,
        Align2::LEFT_BOTTOM,
        &shop.place,
        sans(13.0),
        CYAN,
        rest,
    );
    let way = shop.way.join(" · ").to_uppercase();
    put(&painter, at, Align2::LEFT_TOP, &way, sans(9.5), MUTED, room);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cstone::tests::settle;
    use crate::demo;
    use crate::facts::tests::facts;
    use crate::panel::tests::Screen;
    use eframe::egui::{Modifiers, PointerButton, Pos2};

    const NOW: i64 = 1_798_500_000_000;

    fn view<'a>(frame: &'a TelemetryStreamResponse, facts: &'a Facts) -> View<'a> {
        View {
            frame,
            facts: Some(facts),
            now: NOW,
        }
    }

    /// The page with the demo's list.
    fn ready() -> Shops {
        let mut page = Shops::new(Finder::new(demo::site(), None), true);
        settle(&mut page.finder, None, NOW);
        page
    }

    #[test]
    fn it_draws_in_every_size_whatever_it_knows() {
        let (frame, facts) = (TelemetryStreamResponse::default(), facts());
        for size in Screen::SIZES {
            let screen = Screen::new(size);
            let draw = |page: &mut Shops| {
                screen.draw(Vec::new(), |ui| {
                    page.page(ui, &view(&frame, &facts));
                });
            };
            let mut page = ready();
            draw(&mut page);
            assert!(page.typing(), "it begins with the letters");
            page.search = "OMNISKY".to_owned();
            draw(&mut page);
            assert_eq!(page.found.len(), 6);
            let items: Vec<_> = (0..page.found.len()).filter_map(|i| page.item(i)).collect();
            for (id, name) in items {
                page.choose(&id, &name);
                draw(&mut page);
                assert!(!page.typing());
                page.finder.may_retry(NOW);
                settle(&mut page.finder, Some(&id), NOW);
                draw(&mut page);
            }
            page.system = Some("Pyro".to_owned());
            draw(&mut page);
            page.search.clear();
            draw(&mut page);

            // No net.
            let gone = || Finder::new(std::sync::Arc::new(|_: &str| Err("No net.".to_owned())), None);
            let mut page = Shops::new(gone(), false);
            settle(&mut page.finder, None, NOW);
            draw(&mut page);
            page.choose("02d4cd2e-fa98-4086-aee1-6b2dfce8ea27", "P4-AR Rifle");
            settle(
                &mut page.finder,
                Some("02d4cd2e-fa98-4086-aee1-6b2dfce8ea27"),
                NOW,
            );
            draw(&mut page);
        }
    }

    #[test]
    fn a_real_keyboard_finds_and_picks_an_item() {
        let (frame, facts) = (TelemetryStreamResponse::default(), facts());
        let screen = Screen::new(Screen::SIZES[0]);
        let mut page = ready();
        let mut send = |events: Vec<Event>| {
            screen.draw(events, |ui| {
                page.page(ui, &view(&frame, &facts));
            });
            (page.search.clone(), page.chosen.clone(), page.typing())
        };
        send(Vec::new());
        let typed = send(vec![Event::Text("p4ar".to_owned())]);
        assert_eq!(typed, ("P4AR".to_owned(), None, true));
        let enter = Event::Key {
            key: Button::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let (_, chosen, typing) = send(vec![enter]);
        assert_eq!(chosen.map(|c| c.1).as_deref(), Some("P4-AR Rifle"));
        assert!(!typing, "the shops take the place of the letters");
    }

    #[test]
    fn a_touch_picks_the_item_under_it() {
        let (frame, facts) = (TelemetryStreamResponse::default(), facts());
        let size = Screen::SIZES[0];
        let screen = Screen::new(size);
        let mut page = ready();
        page.search = "OMNISKY".to_owned();
        let tap = |page: &mut Shops, at: Pos2| {
            for pressed in [None, Some(true), Some(false)] {
                let mut events = vec![Event::PointerMoved(at)];
                events.extend(pressed.map(|pressed| Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }));
                screen.draw(events, |ui| {
                    page.page(ui, &view(&frame, &facts));
                });
            }
        };
        // The second row of what was found: III, IX, VI and so on.
        tap(&mut page, pos2(size.x - 200.0, 24.0 + 38.0 * 1.5));
        assert_eq!(
            page.chosen.as_ref().map(|c| c.1.as_str()),
            Some("Omnisky IX Cannon")
        );
        assert_eq!(page.finder.before.len(), 1);
    }

    #[test]
    fn systems_are_counted_in_their_order() {
        let mut page = ready();
        let id = "7d50411f-088c-4c99-b85a-a6eaf95504c3";
        settle(&mut page.finder, Some(id), NOW);
        let Answer::Sold(shops) = page.finder.answer(id) else {
            panic!("it is sold");
        };
        assert_eq!(systems(shops), [("Nyx", 3), ("Pyro", 3), ("Stanton", 8)]);
        let names: Vec<_> = shops[6..].iter().map(|s| s.name.to_lowercase()).collect();
        assert!(names.is_sorted(), "{names:?}");
    }

    #[test]
    fn the_list_says_how_old_it_is() {
        const DAY: i64 = 86_400_000;
        assert_eq!(age(NOW, NOW + 1000), "TODAY");
        assert_eq!(age(NOW, NOW + DAY), "YESTERDAY");
        assert_eq!(age(NOW, NOW + 3 * DAY), "3 DAYS AGO");
        assert_eq!(age(NOW + DAY, NOW), "TODAY");
    }
}

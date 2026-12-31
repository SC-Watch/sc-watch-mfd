//! What the MINING, BLUEPRINTS and MISSIONS pages are built of: keys for a finger that work on the MFD
//! itself and send the game nothing, a number pad, letters to search with, and a few small signs.

use std::sync::Arc;

use eframe::egui::{
    Align2, AsIdSalt, Color32, CursorIcon, Event, FontId, Galley, Key as Button, Mesh, Painter, Pos2, Rect,
    Response, Role, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2,
    vec2,
};

use crate::theme::{
    AMBER, BRIGHT, CYAN, DIM, FAINT, LINE, MUTED, OFF, ON, ON_TRACK, ROUND, ROW, STRIP, TEAL, mono, sans,
};
use crate::tiles::{heading, thousands};
use crate::widgets::{fitted, shrunk, spaced};

/// The fill of something the player is after.
pub const AMBER_FILL: Color32 = Color32::from_rgb(0x2a, 0x1c, 0x08);

/// How a key looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// The one chosen of several, or the next thing to do.
    Chosen,
    /// It opens something.
    Opens,
    /// On, or good.
    Good,
    /// The player is after it, or it asks for care.
    Wanted,
    /// It takes no press now.
    Dead,
}

/// Draws a key and says whether it was pressed.
pub fn key(ui: &Ui, rect: Rect, id: impl AsIdSalt, label: &str, word: &str, look: Look) -> bool {
    key_with(ui, rect, id, label, (word, None), look)
}

/// A key whose second line has a colour of its own.
pub fn key_with(
    ui: &Ui,
    rect: Rect,
    id: impl AsIdSalt,
    label: &str,
    (word, colour): (&str, Option<Color32>),
    look: Look,
) -> bool {
    let response = bare(ui, rect, id, label, look);
    let text = match look {
        Look::Plain | Look::Chosen => BRIGHT,
        Look::Opens => CYAN,
        Look::Good => ON,
        Look::Wanted => AMBER,
        Look::Dead => DIM,
    };
    let painter = ui.painter_at(rect);
    let room = rect.width() - 8.0;
    // A sign such as + needs more than a word does.
    let size = if label.chars().count() == 1 {
        24.0
    } else {
        (rect.height() * 0.36).clamp(11.5, 15.0)
    };
    let mut line = spaced(&painter, label, sans(size), text, 0.4);
    if line.size().x > room {
        line = shrunk(&painter, label, sans(size), text, room);
    }
    let middle = rect.center();
    if word.is_empty() {
        painter.galley(middle - line.size() / 2.0, line, text);
        return response.clicked();
    }
    let colour = colour.unwrap_or(match look {
        Look::Chosen => BRIGHT,
        Look::Dead => FAINT,
        _ => MUTED,
    });
    let word = shrunk(&painter, word, sans((size * 0.76).max(9.5)), colour, room);
    let both = line.size().y + word.size().y - 2.0;
    let top = middle.y - both / 2.0;
    let under = top + line.size().y - 2.0;
    painter.galley(pos2(middle.x - line.size().x / 2.0, top), line, text);
    painter.galley(pos2(middle.x - word.size().x / 2.0, under), word, colour);
    response.clicked()
}

/// A key with nothing on it yet.
pub fn bare(ui: &Ui, rect: Rect, id: impl AsIdSalt, name: &str, look: Look) -> Response {
    let usable = look != Look::Dead;
    let sense = if usable { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(id), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, usable, name));
    let (fill, edge) = match look {
        Look::Plain => (ROW, OFF),
        Look::Chosen => (TEAL, CYAN),
        Look::Opens => (ROW, CYAN),
        Look::Good => (ON_TRACK, ON.gamma_multiply(0.7)),
        Look::Wanted => (AMBER_FILL, AMBER.gamma_multiply(0.8)),
        Look::Dead => (ROW, LINE),
    };
    let (fill, edge) = if usable && response.is_pointer_button_down_on() {
        (TEAL, BRIGHT)
    } else if usable && response.hovered() && look != Look::Chosen {
        (STRIP, edge)
    } else {
        (fill, edge)
    };
    ui.painter().rect_filled(rect, ROUND, fill);
    ui.painter()
        .rect_stroke(rect, ROUND, Stroke::new(1.2, edge), StrokeKind::Inside);
    if usable {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A box that nothing is pressed on.
pub fn card(painter: &Painter, rect: Rect, fill: Color32, edge: Color32) {
    painter.rect_filled(rect, ROUND, fill);
    painter.rect_stroke(rect, ROUND, Stroke::new(1.0, edge), StrokeKind::Inside);
}

/// One line of text at a place, no wider than `room`. Returns where it is.
pub fn put(
    painter: &Painter,
    at: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    colour: Color32,
    room: f32,
) -> Rect {
    put_galley(
        painter,
        at,
        align,
        fitted(painter, text, font, colour, room),
        colour,
    )
}

pub fn put_galley(painter: &Painter, at: Pos2, align: Align2, line: Arc<Galley>, colour: Color32) -> Rect {
    let rect = align.anchor_size(at, line.size());
    painter.galley(rect.min, line, colour);
    rect
}

/// The size of a page that scrolls when it needs more height than there is. It then leaves room for the
/// bar, which lies over the page.
pub fn page_size(ui: &Ui, needs: f32) -> Vec2 {
    // All of it would be a hair too much after rounding, and bring the bar.
    let (width, height) = (ui.available_width(), ui.available_height() - 1.0);
    if needs > height {
        vec2(width - 9.0, needs)
    } else {
        vec2(width, height)
    }
}

/// Splits a rectangle into columns of these shares of its width.
pub fn columns<const N: usize>(rect: Rect, gap: f32, shares: [f32; N]) -> [Rect; N] {
    #[allow(clippy::cast_precision_loss)]
    let room = rect.width() - gap * (N as f32 - 1.0);
    let whole: f32 = shares.iter().sum();
    let mut left = rect.left();
    shares.map(|share| {
        let width = room * share / whole;
        let column = Rect::from_min_size(pos2(left, rect.top()), vec2(width, rect.height()));
        left += width + gap;
        column
    })
}

/// The place of the `i`th of `count` boxes side by side.
pub fn cell(rect: Rect, gap: f32, count: usize, i: usize) -> Rect {
    #[allow(clippy::cast_precision_loss)]
    let (count, i) = (count.max(1) as f32, i as f32);
    let width = (rect.width() - gap * (count - 1.0)) / count;
    Rect::from_min_size(
        pos2(rect.left() + i * (width + gap), rect.top()),
        vec2(width, rect.height()),
    )
}

/// Takes a strip off the top of `rest`, and the gap under it.
pub fn take(rest: &mut Rect, height: f32, gap: f32) -> Rect {
    let strip = rest.with_max_y(rest.top() + height);
    *rest = rest.with_min_y(strip.bottom() + gap);
    strip
}

/// A list that scrolls under a finger, of rows all of one height. Only those in view are drawn.
pub fn rows(
    ui: &mut Ui,
    rect: Rect,
    id: impl AsIdSalt,
    height: f32,
    count: usize,
    mut row: impl FnMut(&Ui, Rect, usize),
) {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            .show_rows(ui, height, count, |ui, range| {
                for i in range {
                    let size = vec2(ui.available_width(), height);
                    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
                    row(ui, area, i);
                }
            });
    });
}

/// A row of a list that can be pressed, with a line under it. Returns whether it was.
pub fn row_key(ui: &Ui, rect: Rect, id: impl AsIdSalt, name: &str, chosen: Option<Color32>) -> bool {
    let response = ui
        .interact(rect, ui.scope_id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen.is_some(), name));
    let fill = if response.is_pointer_button_down_on() {
        Some(TEAL)
    } else if response.hovered() {
        chosen.or(Some(ROW))
    } else {
        chosen
    };
    let painter = ui.painter();
    if let Some(fill) = fill {
        painter.rect_filled(rect, 0, fill);
    }
    painter.line_segment(
        [
            rect.left_bottom() - vec2(0.0, 0.5),
            rect.right_bottom() - vec2(0.0, 0.5),
        ],
        Stroke::new(1.0, FAINT),
    );
    response.clicked()
}

/// A five-pointed star, filled for what the player is after.
pub fn star(painter: &Painter, centre: Pos2, radius: f32, colour: Color32, filled: bool) {
    let point = |i: u8| {
        let turn = std::f32::consts::PI * (f32::from(i) / 5.0 - 0.5);
        let out = if i.is_multiple_of(2) {
            radius
        } else {
            radius * 0.42
        };
        centre + vec2(turn.cos(), turn.sin()) * out
    };
    let points: Vec<Pos2> = (0..10).map(point).collect();
    if filled {
        // It isn't convex, so it is made of ten triangles around its middle.
        let mut mesh = Mesh::default();
        mesh.colored_vertex(centre, colour);
        for point in &points {
            mesh.colored_vertex(*point, colour);
        }
        for i in 0..10 {
            mesh.add_triangle(0, i + 1, (i + 1) % 10 + 1);
        }
        painter.add(Shape::mesh(mesh));
    }
    let width = if filled { 0.6 } else { 1.2 };
    painter.add(Shape::closed_line(points, Stroke::new(width, colour)));
}

pub fn tick(painter: &Painter, centre: Pos2, size: f32, colour: Color32) {
    let points = [vec2(-0.5, 0.05), vec2(-0.12, 0.4), vec2(0.5, -0.4)].map(|p| centre + p * size);
    painter.add(Shape::line(points.to_vec(), Stroke::new(1.6, colour)));
}

/// The sign on the key that takes the last letter back.
fn backspace(painter: &Painter, centre: Pos2, colour: Color32) {
    let stroke = Stroke::new(1.6, colour);
    let outline = [(-13.0, 0.0), (-6.0, -8.0), (11.0, -8.0), (11.0, 8.0), (-6.0, 8.0)];
    let outline = outline.map(|(x, y)| centre + vec2(x, y));
    painter.add(Shape::closed_line(outline.to_vec(), stroke));
    for (from, to) in [((-2.0, -4.0), (6.0, 4.0)), ((-2.0, 4.0), (6.0, -4.0))] {
        painter.line_segment([centre + from.into(), centre + to.into()], stroke);
    }
}

/// What a number pad is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counts {
    /// Whole numbers of so many digits.
    Whole(usize),
    /// With a point, up to so many characters.
    Decimal(usize),
    /// Hours and minutes: the last two digits are the minutes.
    Time,
}

/// What came of a frame with the number pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    Nothing,
    Changed,
    Done,
}

/// A number being typed.
#[derive(Clone, Debug)]
pub struct Pad {
    pub title: String,
    pub unit: &'static str,
    pub counts: Counts,
    pub text: String,
    /// The first key starts a new number, as it does on a calculator.
    fresh: bool,
}

impl Pad {
    pub fn new(title: impl Into<String>, unit: &'static str, counts: Counts, was: &str) -> Self {
        Self {
            title: title.into(),
            unit,
            counts,
            text: was.to_owned(),
            fresh: true,
        }
    }

    pub fn number(&self) -> Option<f64> {
        self.text.trim_end_matches('.').parse().ok()
    }

    /// A time as minutes.
    pub fn minutes(&self) -> Option<u32> {
        let typed: u32 = self.text.parse().ok()?;
        Some(typed / 100 * 60 + typed % 100)
    }

    fn shown(&self) -> String {
        match self.counts {
            Counts::Whole(_) => self.text.parse().map_or_else(|_| self.text.clone(), thousands),
            Counts::Decimal(_) => match self.text.split_once('.') {
                Some((whole, rest)) => {
                    format!(
                        "{}.{rest}",
                        whole.parse().map_or_else(|_| whole.to_owned(), thousands)
                    )
                }
                None => self.text.parse().map_or_else(|_| self.text.clone(), thousands),
            },
            Counts::Time => {
                let typed: u32 = self.text.parse().unwrap_or(0);
                format!("{}:{:02}", typed / 100, typed % 100)
            }
        }
    }

    /// Takes a digit or a point. Returns whether the number changed.
    fn press(&mut self, c: char) -> bool {
        if !(c.is_ascii_digit() || c == '.' && matches!(self.counts, Counts::Decimal(_))) {
            return false;
        }
        if self.fresh {
            self.text.clear();
        }
        let most = match self.counts {
            Counts::Whole(n) | Counts::Decimal(n) => n,
            Counts::Time => 5,
        };
        let fits = self.text.len() < most && (c != '.' || !self.text.contains('.'));
        if fits {
            // No zeros in front of a number.
            if self.text == "0" && c != '.' {
                self.text.clear();
            }
            if self.text.is_empty() && c == '.' {
                self.text.push('0');
            }
            self.text.push(c);
        }
        // Even a key that did nothing has cleared the old number.
        std::mem::take(&mut self.fresh) || fits
    }

    fn back(&mut self) {
        self.fresh = false;
        self.text.pop();
    }

    /// Draws the pad in all of `rect`, and takes the keys of a real keyboard as well. `done` is
    /// what the last key says.
    pub fn draw(&mut self, ui: &Ui, rect: Rect, done: &str) -> Typed {
        let mut came = Typed::Nothing;
        let events = ui.ctx().input(|i| i.events.clone());
        for event in &events {
            match event {
                Event::Text(text) => {
                    for c in text.chars() {
                        if self.press(if c == ',' { '.' } else { c }) {
                            came = Typed::Changed;
                        }
                    }
                }
                Event::Key {
                    key, pressed: true, ..
                } => match key {
                    Button::Backspace => {
                        self.back();
                        came = Typed::Changed;
                    }
                    Button::Enter | Button::Escape => return Typed::Done,
                    _ => {}
                },
                _ => {}
            }
        }
        let gap = 6.0;
        let mut rest = rect;
        let top = take(&mut rest, (rect.height() * 0.15).clamp(40.0, 58.0), gap);
        let painter = ui.painter_at(top);
        card(&painter, top, ROW, CYAN);
        let unit = put(
            &painter,
            top.right_center() - vec2(12.0, 0.0),
            Align2::RIGHT_CENTER,
            self.unit,
            sans(13.0),
            MUTED,
            60.0,
        );
        let lit = ui.ctx().input(|i| i.time).fract() < 0.5;
        let text = format!("{}{}", self.shown(), if lit { "_" } else { " " });
        let title = put(
            &painter,
            top.left_center() + vec2(12.0, 0.0),
            Align2::LEFT_CENTER,
            &self.title,
            sans(12.0),
            MUTED,
            top.width() * 0.4,
        );
        let end = unit.left() - if self.unit.is_empty() { 0.0 } else { 6.0 };
        let colour = if self.fresh { MUTED } else { BRIGHT };
        let number = shrunk(&painter, &text, mono(28.0), colour, end - title.right() - 8.0);
        put_galley(
            &painter,
            pos2(end, top.center().y),
            Align2::RIGHT_CENTER,
            number,
            colour,
        );

        #[allow(clippy::cast_precision_loss)]
        let height = ((rest.height() - gap * 3.0) / 4.0).min(76.0);
        let lines = ["789<", "456C", "123>", ".0 >"];
        let mut last = Rect::NOTHING;
        for (y, line) in lines.iter().enumerate() {
            let strip = take(&mut rest, height, gap);
            for (x, c) in line.chars().enumerate() {
                let area = cell(strip, gap, 4, x);
                match c {
                    '>' => last = if y == 2 { area } else { last.union(area) },
                    ' ' => {}
                    '<' => {
                        let pressed = bare(ui, area, "back", "BACKSPACE", Look::Plain).clicked();
                        backspace(ui.painter(), area.center(), BRIGHT);
                        if pressed {
                            self.back();
                            came = Typed::Changed;
                        }
                    }
                    'C' => {
                        if key(ui, area, "clear", "CLEAR", "", Look::Plain) {
                            self.fresh = false;
                            self.text.clear();
                            came = Typed::Changed;
                        }
                    }
                    '.' if !matches!(self.counts, Counts::Decimal(_)) => {}
                    c => {
                        // 0 is as wide as two, where there is room.
                        let area = if c == '0' {
                            area.union(cell(strip, gap, 4, 2))
                        } else {
                            area
                        };
                        let pressed = bare(ui, area, c, &c.to_string(), Look::Plain).clicked();
                        let at = area.center();
                        ui.painter()
                            .text(at, Align2::CENTER_CENTER, c, sans(24.0), BRIGHT);
                        if pressed && self.press(c) {
                            came = Typed::Changed;
                        }
                    }
                }
            }
        }
        if key(ui, last, "done", done, "", Look::Chosen) {
            return Typed::Done;
        }
        came
    }
}

/// The height of a row of letters.
pub const LETTER: f32 = 44.0;
pub const LETTERS: f32 = LETTER * 4.0 + 15.0;

/// Letters and digits to search with, for a screen without a keyboard, and a real keyboard's as
/// well. Returns whether the text changed.
pub fn letters(ui: &Ui, rect: Rect, text: &mut String) -> bool {
    const MOST: usize = 30;
    let mut changed = false;
    let mut add = |text: &mut String, c: char| {
        let wanted = c.is_alphanumeric() || matches!(c, ' ' | '-' | '.' | '\'' | '"' | '/');
        if wanted && text.len() < MOST && !(c == ' ' && (text.is_empty() || text.ends_with(' '))) {
            text.extend(c.to_uppercase());
            changed = true;
        }
    };
    let events = ui.ctx().input(|i| i.events.clone());
    let mut back = false;
    for event in &events {
        match event {
            Event::Text(typed) => typed.chars().for_each(|c| add(text, c)),
            Event::Key {
                key: Button::Backspace,
                pressed: true,
                ..
            } => back = true,
            _ => {}
        }
    }
    let gap = 5.0;
    let mut rest = rect;
    for line in ["1234567890", "QWERTYUIOP", "ASDFGHJKL-", "ZXCVBNM <<"] {
        let strip = take(&mut rest, (rect.height() - gap * 3.0) / 4.0, gap);
        for (x, c) in line.chars().enumerate() {
            let area = cell(strip, gap, 10, x);
            match c {
                '<' if x == 9 => {
                    let area = area.union(cell(strip, gap, 10, 8));
                    back |= bare(ui, area, "back", "BACKSPACE", Look::Plain).clicked();
                    backspace(ui.painter(), area.center(), BRIGHT);
                }
                '<' => {}
                c => {
                    let name = if c == ' ' {
                        "SPACE".to_owned()
                    } else {
                        c.to_string()
                    };
                    let pressed = bare(ui, area, c, &name, Look::Plain).clicked();
                    let size = if c == ' ' { 11.0 } else { 19.0 };
                    ui.painter()
                        .text(area.center(), Align2::CENTER_CENTER, name, sans(size), BRIGHT);
                    if pressed {
                        add(text, c);
                    }
                }
            }
        }
    }
    if back && text.pop().is_some() {
        changed = true;
    }
    changed
}

/// A place to type what to search for, with the letters under it. `hint` is there until something is typed,
/// and `note` says what came of it.
pub fn search(ui: &mut Ui, rect: Rect, text: &mut String, hint: &str, note: (&str, Color32)) -> Typed {
    let mut came = Typed::Nothing;
    let mut rest = heading(ui, rect, "SEARCH", Some(note));
    let top = take(&mut rest, 48.0, 8.0);
    let done = top.with_min_x(top.right() - 84.0);
    let clear = done.translate(vec2(-90.0, 0.0));
    let field = top.with_max_x(clear.left() - 6.0);
    let painter = ui.painter_at(field);
    card(&painter, field, ROW, CYAN);
    let at = field.left_center() + vec2(12.0, 0.0);
    let room = field.width() - 24.0;
    if text.is_empty() {
        put(&painter, at, Align2::LEFT_CENTER, hint, sans(15.0), DIM, room);
    } else {
        let lit = ui.ctx().input(|i| i.time).fract() < 0.5;
        let text = format!("{text}{}", if lit { "_" } else { " " });
        put(&painter, at, Align2::LEFT_CENTER, &text, sans(21.0), BRIGHT, room);
    }
    if key(ui, clear, "clear search", "CLEAR", "", Look::Plain) {
        text.clear();
        came = Typed::Changed;
    }
    if letters(ui, rest, text) {
        came = Typed::Changed;
    }
    if key(ui, done, "done search", "DONE", "", Look::Chosen) {
        came = Typed::Done;
    }
    came
}

/// A key that asks once more before it does something that can't be taken back.
#[derive(Clone, Debug, Default)]
pub struct Sure {
    asked: Option<(String, f64)>,
}

impl Sure {
    const LASTS: f64 = 4.0;

    /// Draws the key, and returns whether it was pressed twice.
    pub fn key(&mut self, ui: &Ui, rect: Rect, id: &str, label: &str, word: &str, look: Look) -> bool {
        let now = ui.ctx().input(|i| i.time);
        self.asked.take_if(|a| now - a.1 > Self::LASTS);
        let asks = self.asked.as_ref().is_some_and(|a| a.0 == id);
        let pressed = if asks {
            key(ui, rect, id, "SURE?", "TOUCH AGAIN", Look::Wanted)
        } else {
            key(ui, rect, id, label, word, look)
        };
        if pressed {
            self.asked = (!asks).then(|| (id.to_owned(), now));
        }
        pressed && asks
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use eframe::egui::{Context, RawInput};

    /// A page on a screen of its own.
    pub struct Screen {
        ctx: Context,
        size: Vec2,
    }

    impl Screen {
        /// The room a page has on a 1920 × 1200 touchscreen, and in the default and the smallest
        /// window.
        pub const SIZES: [Vec2; 3] = [vec2(946.0, 385.0), vec2(796.0, 390.0), vec2(636.0, 300.0)];

        pub fn new(size: Vec2) -> Self {
            let ctx = Context::default();
            crate::theme::install(&ctx);
            crate::touch::install(&ctx);
            Self { ctx, size }
        }

        pub fn draw(&self, events: Vec<Event>, page: impl FnMut(&mut Ui)) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                events,
                ..RawInput::default()
            };
            let mut output = self.ctx.run_ui(input, page);
            output.textures_delta.clear();
        }
    }

    fn typed(counts: Counts, was: &str, keys: &str) -> Pad {
        let mut pad = Pad::new("TEST", "", counts, was);
        for c in keys.chars() {
            if c == '<' {
                pad.back();
            } else {
                pad.press(c);
            }
        }
        pad
    }

    #[test]
    fn the_pad_takes_numbers_as_they_are_typed() {
        let scan = |keys| typed(Counts::Whole(6), "3170", keys);
        assert_eq!(scan("").shown(), "3,170");
        assert_eq!(
            scan("4240").shown(),
            "4,240",
            "a new number, not the old one's end"
        );
        assert_eq!(scan("<").shown(), "317");
        assert_eq!(scan("0042").text, "42");
        assert_eq!(scan("12345678").text, "123456");
        assert_eq!(scan("4.2").text, "42");
        let mass = |keys| typed(Counts::Decimal(8), "", keys);
        assert_eq!(mass("7000").number(), Some(7000.0));
        assert_eq!(mass("7000").shown(), "7,000");
        assert_eq!(mass(".5").shown(), "0.5");
        assert_eq!(mass("1.2.5").number(), Some(1.25));
        assert_eq!(mass("12.").number(), Some(12.0));
        assert_eq!(mass("").number(), None);
    }

    #[test]
    fn a_time_is_hours_and_minutes() {
        let time = |keys| typed(Counts::Time, "", keys);
        assert_eq!(
            (time("142").shown().as_str(), time("142").minutes()),
            ("1:42", Some(102))
        );
        assert_eq!(
            (time("45").shown().as_str(), time("45").minutes()),
            ("0:45", Some(45))
        );
        assert_eq!(time("2130").minutes(), Some(21 * 60 + 30));
        assert_eq!(time("90").minutes(), Some(90), "as some refineries say it");
    }

    #[test]
    fn boxes_share_the_width() {
        let rect = Rect::from_min_size(pos2(10.0, 0.0), vec2(100.0, 20.0));
        let [a, b] = columns(rect, 10.0, [1.0, 2.0]);
        assert!((a.width() - 30.0).abs() < 1e-3 && (b.width() - 60.0).abs() < 1e-3);
        assert!((b.right() - 110.0).abs() < 1e-3);
        assert!((cell(rect, 10.0, 2, 1).left() - 65.0).abs() < 1e-3);
        let mut rest = rect;
        assert!((take(&mut rest, 8.0, 2.0).height() - 8.0).abs() < 1e-3);
        assert!((rest.height() - 10.0).abs() < 1e-3);
    }
}

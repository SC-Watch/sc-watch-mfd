//! Where things are sold: the Universal Item Finder of Cornerstone (finder.cstone.space). The MFD
//! is to ask it for no more than a visitor would. So it asks for the list of items once a day at
//! the most, and only while the player is on the SHOPS page, and for the page of an item when the
//! player touches it. What it said is kept for a day. Nothing is asked ahead, over and over, or
//! while the player is elsewhere.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde_json::{Value, json};

const SITE: &str = "https://finder.cstone.space";
/// Holds another address to ask, for trying the page out without the real one.
const OTHER_SITE: &str = "SC_WATCH_MFD_SHOPS";
/// No answer is anywhere near this long.
const LONGEST: u64 = 8 * 1024 * 1024;

const MINUTE: i64 = 60_000;
/// How long an answer is good for.
const DAY: i64 = 24 * 60 * MINUTE;
/// The least time between two pages of items.
const PAUSE: i64 = 1000;
/// The least time before the same is asked again after it failed.
const PATIENCE: i64 = 5000;
/// Only so many answers are kept, and so many names of what was looked up before.
const KEPT: usize = 40;
const BEFORE: usize = 8;
const FORMAT: u64 = 1;

const CHANGED: &str = "cstone's page isn't as the MFD knows it, so it can't be read. A newer MFD may.";

const BROKE: &str = "The MFD couldn't read cstone's answer.";

/// Gives what is at a path of the site, or says why not.
pub type Get = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

/// The shops of an item, or why they aren't known.
type PageAnswer = Result<Vec<Shop>, String>;

/// The site itself.
pub fn web() -> Get {
    let site = std::env::var(OTHER_SITE).unwrap_or_else(|_| SITE.to_owned());
    let agent = OnceLock::new();
    Arc::new(move |path| {
        let agent: &ureq::Agent = agent.get_or_init(agent_of);
        let mut answer = agent.get(format!("{site}{path}")).call().map_err(|e| why(&e))?;
        let body = answer.body_mut().with_config().limit(LONGEST).lossy_utf8(true);
        body.read_to_string().map_err(|e| why(&e))
    })
}

fn agent_of() -> ureq::Agent {
    // ring, as rustls' own default needs more tools to build on Windows. It has no key exchange
    // that stands up to quantum computers, hence the deprecation: a list of shops is no secret.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(provider)
        .build();
    let name = concat!(
        "SC-Watch-MFD/",
        env!("CARGO_PKG_VERSION"),
        " (+https://github.com/SC-Watch/sc-watch-mfd)"
    );
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(name)
        .build()
        .new_agent()
}

fn why(error: &ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(404) => "cstone has no page for it.".to_owned(),
        ureq::Error::StatusCode(429 | 502..=504) => "cstone is busy. Try again in a while.".to_owned(),
        ureq::Error::StatusCode(code) => format!("cstone answered with error {code}."),
        ureq::Error::Timeout(_) => "cstone took too long to answer.".to_owned(),
        _ => format!("finder.cstone.space can't be reached. ({error})"),
    }
}

/// Only the letters and digits, so that `p4ar` finds the P4-AR.
pub fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_uppercase)
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The game's own id.
    pub id: String,
    pub name: String,
    /// Some shop sells it.
    pub sold: bool,
    plain: String,
}

/// Every item that the site knows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    /// When it was asked for, in Unix milliseconds.
    pub at: i64,
    pub items: Vec<Item>,
    ids: HashMap<String, usize>,
}

impl List {
    fn new(at: i64, items: impl Iterator<Item = (String, String, bool)>) -> Self {
        let mut list = Self {
            at,
            ..Self::default()
        };
        for (id, name, sold) in items {
            // An id goes into an address, so it must be one.
            let real = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
            let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
            let plain = plain(&name);
            if real && !plain.is_empty() && !list.ids.contains_key(&id) {
                list.ids.insert(id.clone(), list.items.len());
                list.items.push(Item {
                    id,
                    name,
                    sold,
                    plain,
                });
            }
        }
        list
    }

    /// Reads the site's own list.
    fn read(text: &str, at: i64) -> Result<Self, String> {
        let list: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
        let items = list.as_array().into_iter().flatten().filter_map(|item| {
            let sold = item.get("Sold")?;
            let sold = sold.as_bool().or_else(|| Some(sold.as_i64()? != 0))?;
            let text = |key| Some(item.get(key)?.as_str()?.to_owned());
            Some((text("id")?, text("name")?, sold))
        });
        Some(Self::new(at, items))
            .filter(|l| !l.items.is_empty())
            .ok_or_else(|| CHANGED.to_owned())
    }

    fn to_json(&self) -> Value {
        let items: Vec<_> = self.items.iter().map(|i| json!([i.id, i.name, i.sold])).collect();
        json!({"format": FORMAT, "at": self.at, "items": items})
    }

    fn parse(value: &Value) -> Option<Self> {
        let items = value.get("items")?.as_array()?.iter().filter_map(|i| {
            let text = |n| Some(i.get(n)?.as_str()?.to_owned());
            Some((text(0)?, text(1)?, i.get(2)?.as_bool()?))
        });
        let known = value.get("format")?.as_u64()? == FORMAT;
        Some(Self::new(value.get("at")?.as_i64()?, items)).filter(|l| known && !l.items.is_empty())
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        Some(&self.items[*self.ids.get(id)?])
    }

    /// The items that what the player typed can mean, the likeliest first.
    pub fn find(&self, search: &str) -> Vec<usize> {
        /// How many to show of those that only have the letters.
        const LOOSE: usize = 16;
        let words: Vec<String> = search
            .split_whitespace()
            .map(plain)
            .filter(|w| !w.is_empty())
            .collect();
        let whole = words.concat();
        if whole.is_empty() {
            return Vec::new();
        }
        // Those that nobody sells come last, and what has the shorter name comes first.
        type Place<'a> = (usize, bool, usize, &'a str, usize);
        let place = |fits: usize, i: usize| -> Place<'_> {
            let item = &self.items[i];
            (fits, !item.sold, item.name.split(' ').count(), &item.name, i)
        };
        let all = || 0..self.items.len();
        let mut found: Vec<_> = all()
            .filter_map(|i| Some(place(fit(&self.items[i], &whole, &words)?, i)))
            .collect();
        found.sort_unstable();
        if found.is_empty() && whole.chars().count() >= 3 {
            // It may be mistyped, so what has the letters in their order will do.
            found = all()
                .filter_map(|i| Some(place(loosely(&self.items[i].plain, &whole)?, i)))
                .collect();
            found.sort_unstable();
            found.truncate(LOOSE);
        }
        found.into_iter().map(|f| f.4).collect()
    }
}

/// How well an item's name fits what was typed: the lower, the better.
fn fit(item: &Item, whole: &str, words: &[String]) -> Option<usize> {
    let name = item.plain.as_str();
    if name == whole {
        return Some(0);
    }
    if name.starts_with(whole) {
        return Some(1);
    }
    if name.contains(whole) {
        // At the start of a word, or inside one.
        let mut before = ' ';
        let starts = item.name.char_indices().any(|(i, c)| {
            let start = c.is_alphanumeric() && !before.is_alphanumeric();
            before = c;
            start && plain(&item.name[i..]).starts_with(whole)
        });
        return Some(if starts { 2 } else { 3 });
    }
    words.iter().all(|w| name.contains(w.as_str())).then_some(4)
}

/// How many letters lie between those typed, where a name has them in that order. `None` where it
/// hasn't, or has so many between them that it is a different word altogether.
fn loosely(name: &str, typed: &str) -> Option<usize> {
    let mut typed = typed.chars();
    let (first, others) = (typed.next()?, typed.as_str());
    let from = |start: usize| {
        let mut rest = name[start..].chars();
        rest.next();
        let between = others.chars().map(|c| rest.position(|n| n == c));
        between.sum::<Option<usize>>()
    };
    let starts = name.match_indices(first).filter_map(|(i, _)| from(i));
    starts.min().filter(|between| *between <= others.chars().count())
}

/// Where an item is sold, and for how much.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shop {
    /// All of it as the site has it: `Stanton - ArcCorp - Area18 - Plaza - Centermass`.
    line: String,
    day: String,
    pub price: Option<u64>,
    /// `Stanton`.
    pub system: String,
    /// `Centermass`.
    pub name: String,
    /// The city or station: `Area18`.
    pub place: String,
    /// What else there is to say about the way: `ArcCorp`, `Plaza`.
    pub way: Vec<String>,
}

/// Planets and moons, which a player looks for after the city or station on them.
const BODIES: [&str; 35] = [
    "ArcCorp",
    "Lyria",
    "Wala",
    "Crusader",
    "Cellin",
    "Daymar",
    "Yela",
    "Hurston",
    "Aberdeen",
    "Arial",
    "Ita",
    "Magda",
    "microTech",
    "Calliope",
    "Clio",
    "Euterpe",
    "Pyro I",
    "Monox",
    "Bloom",
    "Pyro IV",
    "Pyro V",
    "Terminus",
    "Ignis",
    "Vatra",
    "Adir",
    "Fairo",
    "Fuego",
    "Vuur",
    "Nyx I",
    "Nyx II",
    "Nyx III",
    "Delamar",
    "Pyro II",
    "Pyro III",
    "Pyro VI",
];

impl Shop {
    fn new(line: &str, price: Option<u64>, day: &str) -> Self {
        let mut parts = line.split(" - ").map(|p| p.trim().to_owned());
        let mut system = parts.next().unwrap_or_default();
        let mut way: Vec<String> = parts.collect();
        // A name from the game's files rather than its shop sign.
        let name = way.pop().unwrap_or_else(|| system.clone()).replace('_', " ");
        let mut letters = name.chars();
        let first = letters.next().map(char::to_uppercase).into_iter().flatten();
        let name = first.chain(letters).collect();
        let is_body = |p: &String| BODIES.iter().any(|b| b.eq_ignore_ascii_case(p));
        let at = way.iter().position(|p| !is_body(p)).or(way.len().checked_sub(1));
        let place = at.map(|at| way.remove(at)).unwrap_or_default();
        // `Stanton > Pyro Jump Point`: in Stanton, by that jump point.
        if let Some((inside, at)) = system.clone().split_once(" > ") {
            way.insert(0, at.to_owned());
            inside.clone_into(&mut system);
        }
        Self {
            line: line.to_owned(),
            day: day.to_owned(),
            price,
            system,
            name,
            place,
            way,
        }
    }

    /// The month in which someone last saw it there, `JAN 2026`. The site gives the game's years.
    pub fn seen(&self) -> Option<String> {
        const MONTHS: [&str; 12] = [
            "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
        ];
        let mut parts = self.day.split('-');
        let year: i32 = parts.next()?.parse().ok()?;
        let month: usize = parts.next()?.parse().ok()?;
        let year = if year > 2900 { year - 930 } else { year };
        Some(format!("{} {year}", MONTHS.get(month.checked_sub(1)?)?))
    }
}

/// The shops by system, and in each by name.
fn in_order(mut shops: Vec<Shop>) -> Vec<Shop> {
    shops.sort_by_cached_key(|s| {
        let [system, name, place] = [&s.system, &s.name, &s.place].map(|t| t.to_lowercase());
        (system, name, place, s.price)
    });
    shops
}

/// The text of a piece of a page that begins within a tag.
fn text_of(html: &str) -> String {
    let mut text = String::new();
    for piece in html.split('<') {
        text.push_str(piece.split_once('>').map_or("", |p| p.1));
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        rest = after;
        let known = after.split_once(';').filter(|(name, _)| name.len() < 8);
        let sign = known.and_then(|(name, _)| match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                let number = name.strip_prefix('#')?;
                let number = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(number)
            }
        });
        match (sign, known) {
            (Some(sign), Some((_, after))) => {
                out.push(sign);
                rest = after;
            }
            _ => out.push('&'),
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads the shops off an item's page. None for something that isn't sold.
fn read_page(html: &str) -> Result<Vec<Shop>, String> {
    let mut shops = Vec::new();
    let mut rows = 0;
    for row in html.split("<tr").skip(1) {
        // The first cell is a link to the shop, those after it are the price and the day.
        let Some((_, row)) = row.split_once("href=\"/Location1/") else {
            continue;
        };
        rows += 1;
        let row = row.split("</tr").next().unwrap_or_default();
        let mut cells = row.split("</td").map(text_of);
        let mut next = || cells.next().unwrap_or_default();
        let (line, price, day) = (next(), next(), next());
        if line.is_empty() || line.starts_with("Not Sold") {
            continue;
        }
        let digits: String = price.chars().filter(char::is_ascii_digit).collect();
        shops.push(Shop::new(&line, digits.parse().ok(), &day));
    }
    if rows == 0 {
        return Err(CHANGED.to_owned());
    }
    Ok(in_order(shops))
}

/// What the site said of an item.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    at: i64,
    shops: Vec<Shop>,
}

/// What there is to show for an item.
#[derive(Debug, PartialEq)]
pub enum Answer<'a> {
    /// The site is being asked.
    Asking,
    Sold(&'a [Shop]),
    Unsold,
    Problem(&'a str),
}

type ListAnswer = (Option<List>, Option<String>);

pub struct Finder {
    get: Get,
    /// The folder where the answers are kept.
    folder: Option<PathBuf>,
    pub list: Option<List>,
    pub list_problem: Option<String>,
    list_job: Option<Receiver<ListAnswer>>,
    list_asked: Option<i64>,
    said: HashMap<String, Said>,
    page_problem: Option<(String, String)>,
    page_job: Option<(String, Receiver<PageAnswer>)>,
    page_asked: Option<i64>,
    /// Id and name of what the player looked up, the last first.
    pub before: Vec<(String, String)>,
}

impl Finder {
    pub fn new(get: Get, folder: Option<PathBuf>) -> Self {
        let mut finder = Self {
            get,
            folder,
            list: None,
            list_problem: None,
            list_job: None,
            list_asked: None,
            said: HashMap::new(),
            page_problem: None,
            page_job: None,
            page_asked: None,
            before: Vec::new(),
        };
        if let Some(kept) = finder.file(PAGES).and_then(|f| read_json(&f)) {
            finder.take_kept(&kept);
        }
        finder
    }

    fn file(&self, name: &str) -> Option<PathBuf> {
        self.folder.as_ref().map(|f| f.join(name))
    }

    /// Call it while the player is on the page. It gets the list, if there is none from today.
    pub fn open(&mut self, now: i64) {
        if let Some(job) = &self.list_job {
            match job.try_recv() {
                Ok((list, problem)) => {
                    self.list = list.or(self.list.take());
                    self.list_problem = problem;
                    self.list_job = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.list_problem = Some(BROKE.to_owned());
                    self.list_job = None;
                }
            }
        }
        let old = self.list.as_ref().is_none_or(|l| !is_fresh(l.at, now));
        // After a problem it waits for the player, or an hour.
        let may = self.list_asked.is_none_or(|t| now - t > 60 * MINUTE);
        if old && may && self.list_job.is_none() {
            self.list_asked = Some(now);
            let (get, file) = (self.get.clone(), self.file(LIST));
            self.list_job = run(move || bring_list(&get, file.as_deref(), now));
        }
    }

    /// Whether the list is on its way.
    pub fn is_listing(&self) -> bool {
        self.list_job.is_some()
    }

    /// Call it while the player looks at an item. It gets the item's page, if there is none from
    /// today.
    pub fn follow(&mut self, id: &str, now: i64) {
        if let Some((of, job)) = &self.page_job {
            match job.try_recv() {
                Ok(Ok(shops)) => {
                    self.said.insert(of.clone(), Said { at: now, shops });
                    self.page_job = None;
                    self.keep();
                }
                Ok(Err(problem)) => {
                    self.page_problem = Some((of.clone(), problem));
                    self.page_job = None;
                }
                Err(TryRecvError::Empty) => {}
                // A problem as well, or it would be asked again each second.
                Err(TryRecvError::Disconnected) => {
                    self.page_problem = Some((of.clone(), BROKE.to_owned()));
                    self.page_job = None;
                }
            }
        }
        let asked = self.page_asked.is_some_and(|t| (0..PAUSE).contains(&(now - t)));
        let failed = self.page_problem.as_ref().is_some_and(|p| p.0 == id);
        let known = self.said.get(id).is_some_and(|s| is_fresh(s.at, now));
        // The list may say that nobody sells it, which saves a page.
        let listing = self.list.is_none() && self.is_listing();
        let unsold = self.is_sold(id) == Some(false);
        if asked || failed || known || listing || unsold || self.page_job.is_some() {
            return;
        }
        self.page_asked = Some(now);
        self.page_problem = None;
        let (get, path) = (self.get.clone(), format!("/Search/{id}"));
        self.page_job = run(move || get(&path).and_then(|html| read_page(&html))).map(|j| (id.to_owned(), j));
    }

    pub fn answer(&self, id: &str) -> Answer<'_> {
        if self.is_sold(id) == Some(false) {
            return Answer::Unsold;
        }
        let problem = self.page_problem.as_ref().filter(|p| p.0 == id);
        match (self.said.get(id), problem) {
            // An old answer is better than none.
            (Some(said), _) if said.shops.is_empty() => Answer::Unsold,
            (Some(said), _) => Answer::Sold(&said.shops),
            (None, Some((_, problem))) => Answer::Problem(problem),
            (None, None) => Answer::Asking,
        }
    }

    /// Whether any shop sells it, as far as the list says.
    pub fn is_sold(&self, id: &str) -> Option<bool> {
        self.list.as_ref()?.item(id).map(|i| i.sold)
    }

    /// Whether the player may ask again after a problem.
    pub fn may_retry(&self, now: i64) -> bool {
        let asked = self.list_asked.max(self.page_asked);
        self.list_job.is_none() && self.page_job.is_none() && asked.is_none_or(|t| now - t > PATIENCE)
    }

    pub fn retry(&mut self) {
        self.page_problem = None;
        if self.list_problem.take().is_some() {
            self.list_asked = None;
        }
    }

    /// Puts an item on top of those looked up before.
    pub fn remember(&mut self, id: &str, name: &str) {
        if self.before.first().is_some_and(|b| b.0 == id) {
            return;
        }
        self.before.retain(|b| b.0 != id);
        self.before.insert(0, (id.to_owned(), name.to_owned()));
        self.before.truncate(BEFORE);
        self.keep();
    }

    /// Keeps the answers for the next start. Without a folder it asks once more, that is all.
    fn keep(&mut self) {
        while self.said.len() > KEPT {
            let oldest = self.said.iter().min_by_key(|s| s.1.at).map(|s| s.0.clone());
            self.said.remove(&oldest.unwrap_or_default());
        }
        let Some(file) = self.file(PAGES) else { return };
        let said: serde_json::Map<_, _> = self
            .said
            .iter()
            .map(|(id, said)| {
                let shops: Vec<_> = said
                    .shops
                    .iter()
                    .map(|s| json!([s.line, s.price, s.day]))
                    .collect();
                (id.clone(), json!({"at": said.at, "shops": shops}))
            })
            .collect();
        write_json(
            &file,
            &json!({"format": FORMAT, "said": said, "before": self.before}),
        );
    }

    fn take_kept(&mut self, kept: &Value) {
        if kept.get("format").and_then(Value::as_u64) != Some(FORMAT) {
            return;
        }
        let shop = |v: &Value| {
            Some(Shop::new(
                v.get(0)?.as_str()?,
                v.get(1)?.as_u64(),
                v.get(2)?.as_str()?,
            ))
        };
        let said = |v: &Value| {
            let shops = v
                .get("shops")?
                .as_array()?
                .iter()
                .map(shop)
                .collect::<Option<_>>()?;
            Some(Said {
                at: v.get("at")?.as_i64()?,
                shops: in_order(shops),
            })
        };
        let all = kept.get("said").and_then(Value::as_object).into_iter().flatten();
        self.said = all.filter_map(|(id, v)| Some((id.clone(), said(v)?))).collect();
        let before = kept.get("before").and_then(Value::as_array).into_iter().flatten();
        self.before = before
            .filter_map(|b| Some((b.get(0)?.as_str()?.to_owned(), b.get(1)?.as_str()?.to_owned())))
            .collect();
    }
}

const LIST: &str = "shops-list.json";
const PAGES: &str = "shops.json";

/// Not a day old yet. A time still to come is wrong, so that doesn't count.
fn is_fresh(at: i64, now: i64) -> bool {
    (0..DAY).contains(&(now - at))
}

/// Does something slow away from the window's own thread.
fn run<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<Receiver<T>> {
    let (tell, hear) = channel();
    std::thread::Builder::new()
        .name("cstone".to_owned())
        .spawn(move || tell.send(work()))
        .ok()?;
    Some(hear)
}

/// The list kept from today, or else the site's. An old one is better than none.
fn bring_list(get: &Get, file: Option<&Path>, now: i64) -> ListAnswer {
    let kept = file.and_then(read_json).and_then(|v| List::parse(&v));
    if kept.as_ref().is_some_and(|l| is_fresh(l.at, now)) {
        return (kept, None);
    }
    match get("/GetSearch").and_then(|text| List::read(&text, now)) {
        Ok(list) => {
            if let Some(file) = file {
                write_json(file, &list.to_json());
            }
            (Some(list), None)
        }
        Err(problem) => (kept, Some(problem)),
    }
}

fn read_json(file: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

fn write_json(file: &Path, value: &Value) {
    let fresh = file.with_extension("new");
    let folder = file.parent().unwrap_or(file);
    let written = std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&fresh, value.to_string()))
        .and_then(|()| std::fs::rename(&fresh, file));
    if let Err(e) = written {
        crate::report::say(&format!("{} can't be written: {e}", file.display()));
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::Mutex;

    const CANNON: &str = "26838ca7-418a-47d2-8429-7339ebbb8993";
    const RIFLE: &str = "02d4cd2e-fa98-4086-aee1-6b2dfce8ea27";
    const NOW: i64 = 1_798_500_000_000;

    /// A list as the site sends it.
    fn listed(names: &[(&str, u8)]) -> String {
        let items = names.iter().enumerate().map(|(i, (name, sold))| {
            let id = match *name {
                "Omnisky III Cannon" => CANNON.to_owned(),
                "P4-AR Rifle" => RIFLE.to_owned(),
                _ => format!("00000000-0000-4000-8000-{i:012}"),
            };
            json!({"id": id, "name": name, "Sold": sold})
        });
        Value::from(items.collect::<Vec<_>>()).to_string()
    }

    /// A page of an item as the site sends it, with these rows.
    fn page(rows: &[(&str, &str, &str)]) -> String {
        let rows: String = rows
            .iter()
            .map(|(place, price, day)| {
                format!(
                    "<tr>\n <td style=\"font-size: 13px;\"><a style=\"color: #dddddd;\" \
                     href=\"/Location1/{place}\">{place}</a></td>\n <td style=\"width: 165px;\">{price}</td> \
                     <td style=\"text-align:center\">{day}</td>\n</tr>\n"
                )
            })
            .collect();
        format!(
            "<html><tr><th>LOCATION</th><th>BASE&nbsp;PRICE</th></tr><tbody>{rows}</tbody>\
             <a href=\"/Contact\">x</a></html>"
        )
    }

    /// A site that keeps count of what it is asked.
    fn site(
        answer: impl Fn(&str) -> Result<String, String> + Send + Sync + 'static,
    ) -> (Get, Arc<Mutex<Vec<String>>>) {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        let get: Get = Arc::new(move |path| {
            log.lock().expect("no panic").push(path.to_owned());
            answer(path)
        });
        (get, asked)
    }

    fn usual() -> (Get, Arc<Mutex<Vec<String>>>) {
        site(|path| {
            Ok(match path {
                "/GetSearch" => listed(&[("Omnisky III Cannon", 1), ("P4-AR Rifle", 1), ("Mirage", 0)]),
                _ => page(&[(
                    "Stanton - CRU-L5 - Galleria - Ship Weapons",
                    "14 845",
                    "2956-01-04",
                )]),
            })
        })
    }

    /// Looks at the page until nothing is on its way.
    pub fn settle(finder: &mut Finder, id: Option<&str>, now: i64) {
        for _ in 0..2000 {
            finder.open(now);
            if let Some(id) = id {
                finder.follow(id, now);
            }
            if finder.list_job.is_none() && finder.page_job.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("no answer");
    }

    #[test]
    fn the_shops_of_a_page_come_by_system_and_name() {
        let html = page(&[
            (
                "Stanton - ArcCorp - Area18 - Plaza - IO-North tower - Centermass",
                "15 461",
                "2956-01-29",
            ),
            (
                "Stanton - CRU-L5 - Galleria - Ship Weapons",
                "14 845",
                "2956-01-04",
            ),
            (
                "Stanton - Crusader - Orison - Cloudview Center - Cousin Crows",
                "1 014 845",
                "2956-05-01",
            ),
            (
                "Nyx &gt; Pyro Jump Point - Pyro Gateway - Hangars&amp;Habs - medical_shop",
                "265",
                "?",
            ),
            (
                "Stanton - Crusader - Yela - Grim HEX - Dumper&#x27;s Depot",
                "",
                "2956-12-29",
            ),
            ("Pyro - Bloom - Windfall - shop_terminal", "7", "2026-11-02"),
        ]);
        let shops = read_page(&html).expect("a page");
        let rows: Vec<_> = shops
            .iter()
            .map(|s| {
                (
                    s.system.as_str(),
                    s.name.as_str(),
                    s.place.as_str(),
                    s.way.join(", "),
                    s.price,
                )
            })
            .collect();
        let row = |system, name, place, way: &str, price| (system, name, place, way.to_owned(), price);
        assert_eq!(
            rows,
            [
                row(
                    "Nyx",
                    "Medical shop",
                    "Pyro Gateway",
                    "Pyro Jump Point, Hangars&Habs",
                    Some(265)
                ),
                row("Pyro", "Shop terminal", "Windfall", "Bloom", Some(7)),
                row(
                    "Stanton",
                    "Centermass",
                    "Area18",
                    "ArcCorp, Plaza, IO-North tower",
                    Some(15_461)
                ),
                row(
                    "Stanton",
                    "Cousin Crows",
                    "Orison",
                    "Crusader, Cloudview Center",
                    Some(1_014_845)
                ),
                row("Stanton", "Dumper's Depot", "Grim HEX", "Crusader, Yela", None),
                row("Stanton", "Ship Weapons", "CRU-L5", "Galleria", Some(14_845)),
            ]
        );
        let seen: Vec<_> = shops.iter().map(Shop::seen).collect();
        let days = [
            None,
            Some("NOV 2026"),
            Some("JAN 2026"),
            Some("MAY 2026"),
            Some("DEC 2026"),
            Some("JAN 2026"),
        ];
        assert_eq!(seen, days.map(|d| d.map(str::to_owned)));
        // Only a planet, and only a system.
        assert_eq!(Shop::new("Pyro - Bloom - Guns", None, "").place, "Bloom");
        assert_eq!(Shop::new("Pyro", None, "").name, "Pyro");
    }

    #[test]
    fn a_page_says_when_nobody_sells_it_and_a_changed_one_is_no_answer() {
        let html = page(&[("Not Sold directly or at all.", "", "")]);
        assert_eq!(read_page(&html), Ok(Vec::new()));
        for changed in ["", "<html><tr><td>Stanton</td></tr></html>", "Bad gateway"] {
            assert_eq!(read_page(changed), Err(CHANGED.to_owned()));
            assert_eq!(List::read(changed, NOW), Err(CHANGED.to_owned()));
        }
        assert!(List::read("[]", NOW).is_err());
    }

    #[test]
    fn signs_in_a_page_are_read() {
        assert_eq!(
            text_of("a>Cordry&#x27;s &amp; &quot;more&quot;&nbsp;&#62;"),
            "Cordry's & \"more\" >"
        );
        assert_eq!(text_of(">R&D & Co; &nothing;"), "R&D & Co; &nothing;");
        assert_eq!(text_of("td>\n <a href=\"x\">Ship  Weapons</a> "), "Ship Weapons");
    }

    #[test]
    fn a_list_leaves_out_what_is_no_item() {
        let text = format!(
            "\u{feff}[{{\"id\":\"{CANNON}\",\"name\":\" Omnisky\u{a0}III Cannon \",\"Sold\":1}},\
             {{\"id\":\"../Contact\",\"name\":\"Odd\",\"Sold\":1}},{{\"name\":\"No id\",\"Sold\":1}}]"
        );
        let list = List::read(&text, NOW).expect("one item");
        assert_eq!(list.items.len(), 1);
        assert_eq!(
            list.item(CANNON).map(|i| (i.name.as_str(), i.sold)),
            Some(("Omnisky III Cannon", true))
        );
        assert_eq!(List::parse(&list.to_json()).as_ref(), Some(&list));
    }

    #[test]
    fn the_likeliest_items_come_first() {
        let names = [
            ("P4-AR \"Blacklist\" Rifle", 0),
            ("P4-AR \"Warhawk\" Rifle", 1),
            ("P4-AR Magazine (40 cap)", 1),
            ("P4-AR Rifle", 1),
            ("Omnisky III Cannon", 1),
            ("Omnisky XII Cannon", 1),
            ("Arrowhead Sniper Rifle", 1),
            ("Artimex Arms", 1),
            ("Solar Helmet", 0),
            ("MedPen (Hemozal)", 1),
        ];
        let list = List::read(&listed(&names), NOW).expect("a list");
        let find = |search: &str| -> Vec<&str> {
            let found = list.find(search);
            found.iter().map(|i| list.items[*i].name.as_str()).collect()
        };
        let rifles = [
            "P4-AR Rifle",
            "P4-AR \"Warhawk\" Rifle",
            "P4-AR Magazine (40 cap)",
            "P4-AR \"Blacklist\" Rifle",
        ];
        assert_eq!(find("P4-AR"), rifles);
        assert_eq!(find("p4ar"), rifles);
        assert_eq!(find("P4-AR RIFLE")[0], "P4-AR Rifle");
        assert_eq!(find("RIFLE P4")[..2], ["P4-AR Rifle", "P4-AR \"Warhawk\" Rifle"]);
        // A name that begins so comes before a word that does, and that before the middle of one.
        assert_eq!(find("AR")[..2], ["Artimex Arms", "Arrowhead Sniper Rifle"]);
        assert_eq!(find("AR").last(), Some(&"Solar Helmet"));
        assert_eq!(find("HEMO"), ["MedPen (Hemozal)"]);
        // A letter left out.
        assert_eq!(find("OMNSKY"), ["Omnisky III Cannon", "Omnisky XII Cannon"]);
        assert!(find("ZZZ").is_empty());
        assert!(find(" - ").is_empty());
        assert!(find("").is_empty());
    }

    #[test]
    fn the_site_is_asked_once_a_day() {
        let (get, asked) = usual();
        let folder = tempfile::tempdir().expect("a folder");
        let count = || asked.lock().expect("no panic").len();
        let mut finder = Finder::new(get.clone(), Some(folder.path().join("mfd")));
        assert_eq!(count(), 0, "nothing before the page is used");
        for minute in 0..60 {
            settle(&mut finder, None, NOW + minute * MINUTE);
        }
        assert_eq!(*asked.lock().expect("no panic"), ["/GetSearch"]);
        settle(&mut finder, Some(CANNON), NOW);
        assert!(matches!(finder.answer(CANNON), Answer::Sold(shops) if shops.len() == 1));
        for minute in 0..60 {
            settle(&mut finder, Some(CANNON), NOW + minute * MINUTE);
        }
        assert_eq!(
            *asked.lock().expect("no panic"),
            ["/GetSearch".to_owned(), format!("/Search/{CANNON}")]
        );
        // The list says that nobody sells this one, so there is nothing to ask.
        let mirage = finder.list.as_ref().expect("a list").items[2].id.clone();
        settle(&mut finder, Some(&mirage), NOW + 61 * MINUTE);
        assert_eq!((finder.answer(&mirage), count()), (Answer::Unsold, 2));
        finder.remember(CANNON, "Omnisky III Cannon");
        finder.remember(RIFLE, "P4-AR Rifle");
        finder.remember(CANNON, "Omnisky III Cannon");

        // A new start the same day knows it all.
        let mut finder = Finder::new(get.clone(), Some(folder.path().join("mfd")));
        settle(&mut finder, Some(CANNON), NOW + 2 * 60 * MINUTE);
        assert!(matches!(finder.answer(CANNON), Answer::Sold(shops) if shops[0].price == Some(14_845)));
        assert_eq!(
            finder.before.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(),
            [CANNON, RIFLE]
        );
        assert_eq!(count(), 2);

        // The next day it asks again.
        settle(&mut finder, Some(CANNON), NOW + DAY + MINUTE);
        assert_eq!(count(), 4);
    }

    #[test]
    fn one_item_is_asked_for_at_a_time() {
        let (get, asked) = usual();
        let mut finder = Finder::new(get, None);
        settle(&mut finder, Some(CANNON), NOW);
        // Too soon after the last one.
        settle(&mut finder, Some(RIFLE), NOW + PAUSE / 2);
        assert_eq!(finder.answer(RIFLE), Answer::Asking);
        assert_eq!(asked.lock().expect("no panic").len(), 2);
        settle(&mut finder, Some(RIFLE), NOW + PAUSE);
        assert!(matches!(finder.answer(RIFLE), Answer::Sold(_)));
    }

    #[test]
    fn a_problem_waits_for_the_player() {
        let down = Arc::new(Mutex::new(true));
        let is_down = down.clone();
        let (good, _) = usual();
        let (get, asked) = site(move |path| {
            if *is_down.lock().expect("no panic") {
                Err("no net".to_owned())
            } else {
                good(path)
            }
        });
        let count = || asked.lock().expect("no panic").len();
        let mut finder = Finder::new(get, None);
        for minute in 0..30 {
            settle(&mut finder, Some(CANNON), NOW + minute * MINUTE);
        }
        assert_eq!(count(), 2, "once each");
        assert_eq!(finder.list_problem.as_deref(), Some("no net"));
        assert_eq!(finder.answer(CANNON), Answer::Problem("no net"));
        assert!(!finder.may_retry(NOW + 1000));
        *down.lock().expect("no panic") = false;
        let later = NOW + 30 * MINUTE;
        assert!(finder.may_retry(later));
        finder.retry();
        settle(&mut finder, Some(CANNON), later);
        assert!(matches!(finder.answer(CANNON), Answer::Sold(_)));
        assert_eq!((finder.list_problem.as_deref(), count()), (None, 4));

        // What it knows from yesterday stays when the site is gone today.
        *down.lock().expect("no panic") = true;
        settle(&mut finder, Some(CANNON), NOW + 2 * DAY);
        assert!(finder.list.is_some());
        assert!(matches!(finder.answer(CANNON), Answer::Sold(_)));
        assert_eq!(count(), 6);
    }

    #[test]
    fn an_answer_that_breaks_the_reader_is_not_asked_for_again() {
        let (get, asked) = site(|_| panic!("on purpose"));
        let mut finder = Finder::new(get, None);
        for minute in 0..30 {
            settle(&mut finder, Some(CANNON), NOW + minute * MINUTE);
        }
        assert_eq!(asked.lock().expect("no panic").len(), 2, "once each");
        assert_eq!(finder.answer(CANNON), Answer::Problem(BROKE));
        assert_eq!(finder.list_problem.as_deref(), Some(BROKE));
    }

    #[test]
    fn only_so_much_is_kept() {
        let (get, _) = usual();
        let folder = tempfile::tempdir().expect("a folder");
        let mut finder = Finder::new(get, Some(folder.path().to_owned()));
        for i in 0..2 * KEPT {
            let at = NOW + i64::try_from(i).expect("small");
            let shops = Vec::new();
            finder.said.insert(format!("{i}"), Said { at, shops });
            finder.remember(&i.to_string(), "Thing");
        }
        assert_eq!((finder.said.len(), finder.before.len()), (KEPT, BEFORE));
        assert!(
            finder.said.contains_key(&(2 * KEPT - 1).to_string()),
            "the newest"
        );
        // A damaged file is no answer, and no trouble.
        std::fs::write(folder.path().join(PAGES), "{\"format\":1,\"said\":[1]}").expect("written");
        assert!(
            Finder::new(finder.get.clone(), Some(folder.path().to_owned()))
                .before
                .is_empty()
        );
    }
}

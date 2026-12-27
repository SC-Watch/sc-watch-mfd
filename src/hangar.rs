//! The picture of the ship the player is in. It is one of the MFD's own shapes ([`crate::hulls`]),
//! or a model from a folder the player set up, if that has one for the ship. The MFD comes with no
//! such model and knows of no place to get one.
//!
//! A picture is drawn once for each ship and size, away from the window's own thread. A model can
//! take a second or two, so the MFD's own shape shows until it is ready.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions, Vec2};
use sc_telemetry_proto::v1::VehicleType;

use crate::holo::{self, Camera};
use crate::{hulls, model};

/// Which picture: the ship, the size in pixels, and how large the ship is in it.
#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    class: String,
    kind: VehicleType,
    size: [usize; 2],
    camera: Camera,
}

/// What a worker sends: a picture, or why there is none.
enum News {
    /// The MFD's own shape, or the model of this file.
    Picture(ColorImage, Option<String>),
    /// The file that can't be used, and why.
    Problem(String),
}

/// A model file.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Model {
    path: PathBuf,
    /// Its file name.
    name: String,
}

/// A folder to look for models in, and how many it had at the start, or `None` if it can't be read.
type Place = (PathBuf, Option<usize>);

pub struct Hangar {
    /// The one folder the player gave, or else those of the usual ones that have models.
    places: Vec<Place>,
    wanted: Option<Wanted>,
    texture: Option<TextureHandle>,
    work: Option<Receiver<News>>,
    /// The file of the model on show, or what is wrong with the one there is.
    model: Option<Result<String, String>>,
}

/// The usual folder for models, where a player makes it.
pub fn usual_folder() -> Option<PathBuf> {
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
    Some(data?.join("sc-watch-mfd").join("ships"))
}

/// The folder the program is in, where a player may put models too.
fn program_folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}

/// The models a player put in a folder: loose, in folders in it, as unpacking archives makes them,
/// or in those of its `ships` folder, in capitals or not.
fn models(folder: &Path) -> Option<Vec<Model>> {
    let mut found = Vec::new();
    gather(folder, true, &mut found).ok()?;
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        if entry.file_name().eq_ignore_ascii_case("ships") {
            // One that can't be read has none for us.
            let _ = gather(&entry.path(), true, &mut found);
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found.dedup();
    Some(found)
}

fn gather(folder: &Path, deeper: bool, found: &mut Vec<Model>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)?.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = entry.path();
        if ending(&name).is_some() {
            found.push(Model { path, name });
        } else if deeper
            && !name.starts_with('.')
            && entry.file_type().is_ok_and(|t| !t.is_file())
            && path.is_dir()
        {
            // One that can't be read has none for us.
            let _ = gather(&path, false, found);
        }
    }
    Ok(())
}

/// The end of a file name if it is that of a model.
fn ending(name: &str) -> Option<&'static str> {
    let (_, end) = name.rsplit_once('.')?;
    end.eq_ignore_ascii_case("glb").then_some("glb")
}

/// The file for a ship: one with its class name, or else the nearest of the same maker and model,
/// such as another of its variants.
fn nearest<'a>(class: &str, files: &'a [Model]) -> Option<&'a Model> {
    let class = class.to_ascii_lowercase();
    let parts: Vec<&str> = class.split('_').filter(|p| !p.is_empty()).collect();
    let stem = |file: &str| file[..file.len() - 4].to_ascii_lowercase();
    // Mk II is another ship than Mk I, which most names don't mention.
    let mark = |name: &str| -> String {
        let mark = name.split('_').find(|p| {
            p.strip_prefix("mk")
                .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
        });
        mark.filter(|m| *m != "mk1").unwrap_or_default().to_owned()
    };
    for same_mark in [true, false] {
        for length in (2.min(parts.len())..=parts.len()).rev() {
            let name = parts[..length].join("_");
            let whole = length == parts.len();
            // A single letter tells ships apart that have little in common, Hull A to Hull E say.
            if !whole && parts[length..].iter().any(|p| p.len() == 1) {
                break;
            }
            let fits = |file: &&Model| {
                let stem = stem(&file.name);
                (stem == name
                    || (parts.len() > 1
                        && stem.strip_prefix(&name).is_some_and(|rest| rest.starts_with('_'))))
                    && (!same_mark || mark(&stem) == mark(&class))
            };
            let found = files
                .iter()
                .filter(fits)
                .min_by_key(|file| (file.name.len(), &file.name, &file.path));
            if found.is_some() {
                return found;
            }
        }
    }
    None
}

/// Draws the ship of the MFD's own shapes, then the player's model of it if there is one.
fn work(wanted: &Wanted, places: &[PathBuf], tell: &Sender<News>) {
    let own = hulls::shape(&wanted.class, wanted.kind);
    // An error means nobody waits for the picture any more.
    if tell
        .send(News::Picture(
            holo::picture(&own, wanted.size, wanted.camera),
            None,
        ))
        .is_err()
    {
        return;
    }
    let files: Vec<Model> = places.iter().filter_map(|p| models(p)).flatten().collect();
    let Some(file) = nearest(&wanted.class, &files) else {
        return;
    };
    // The library that unpacks a model stops the thread on some broken files.
    let drawn = catch_unwind(AssertUnwindSafe(|| load(&file.path, wanted)))
        .unwrap_or_else(|_| Err("it is broken".to_owned()));
    let news = match drawn {
        Ok(picture) => News::Picture(picture, Some(file.name.clone())),
        Err(problem) => News::Problem(format!("{}: {problem}.", file.name)),
    };
    let _ = tell.send(news);
}

fn load(file: &Path, wanted: &Wanted) -> Result<ColorImage, String> {
    let cant = |e: std::io::Error| format!("it can't be read: {e}");
    let size = std::fs::metadata(file).map_err(cant)?.len();
    if size > model::LARGEST as u64 {
        return Err(format!("it is larger than {} MB", model::LARGEST >> 20));
    }
    let mesh = model::read(&std::fs::read(file).map_err(cant)?)?;
    let mesh = mesh.fitted().ok_or("it has no size")?;
    Ok(holo::picture(&mesh, wanted.size, wanted.camera))
}

impl Hangar {
    /// `folder` is the one the player gave, if any.
    pub fn new(folder: Option<PathBuf>) -> Self {
        let count = |folder: PathBuf| {
            let count = models(&folder).map(|m| m.len());
            (folder, count)
        };
        let places = match folder {
            Some(given) => vec![count(given)],
            None => [program_folder(), usual_folder()]
                .into_iter()
                .flatten()
                .map(count)
                .filter(|(_, count)| count.is_some_and(|n| n > 0))
                .collect(),
        };
        Self {
            places,
            wanted: None,
            texture: None,
            work: None,
            model: None,
        }
    }

    /// The picture of a ship, `size` points large with `camera` in points, once it is drawn.
    pub fn picture(
        &mut self,
        ctx: &Context,
        class: &str,
        kind: VehicleType,
        size: Vec2,
        camera: Camera,
    ) -> Option<&TextureHandle> {
        let scale = ctx.pixels_per_point();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let size = [size.x, size.y].map(|x| (x * scale).round().clamp(1.0, 4096.0) as usize);
        let wanted = Wanted {
            class: class.to_owned(),
            kind,
            size,
            camera: Camera {
                centre: camera.centre * scale,
                scale: camera.scale * scale,
            },
        };
        self.follow(ctx);
        // One worker at a time: while a window is being sized, each size is wanted only briefly.
        if self.work.is_none() && self.wanted.as_ref() != Some(&wanted) {
            let other = self
                .wanted
                .as_ref()
                .is_none_or(|w| (&w.class, w.kind) != (&wanted.class, wanted.kind));
            if other {
                self.texture = None;
                self.model = None;
            }
            self.start(&wanted);
            self.wanted = Some(wanted);
        }
        let shown = self.wanted.as_ref().is_some_and(|w| w.class == class);
        self.texture.as_ref().filter(|_| shown)
    }

    fn start(&mut self, wanted: &Wanted) {
        let (tell, told) = channel();
        let places: Vec<PathBuf> = self.places.iter().map(|(folder, _)| folder.clone()).collect();
        let wanted = wanted.clone();
        let started = std::thread::Builder::new()
            .name("ship picture".to_owned())
            .spawn(move || work(&wanted, &places, &tell));
        // Without the thread there is no picture, and nothing else is wrong.
        self.work = started.is_ok().then_some(told);
    }

    /// Takes what the worker has finished.
    fn follow(&mut self, ctx: &Context) {
        while let Some(work) = &self.work {
            match work.try_recv() {
                Ok(News::Picture(picture, file)) => {
                    // The same model in a new size: its old picture is nearer than the MFD's shape.
                    if file.is_none() && matches!(self.model, Some(Ok(_))) && self.texture.is_some() {
                        continue;
                    }
                    self.model = file.map(Ok);
                    self.texture = Some(ctx.load_texture("ship", picture, TextureOptions::LINEAR));
                }
                Ok(News::Problem(problem)) => {
                    crate::report::say(&format!("Ship model {problem}"));
                    self.model = Some(Err(problem));
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.work = None,
            }
        }
    }

    /// A line on the player's models for the SYS page.
    pub fn line(&self) -> String {
        if self.places.is_empty() {
            return usual_folder().map_or_else(
                || "none".to_owned(),
                |f| format!("none (yours would go beside the program, or in {})", f.display()),
            );
        }
        let places: Vec<String> = self
            .places
            .iter()
            .map(|(folder, count)| match count {
                Some(count) => format!("{count} in {}", folder.display()),
                None => format!("can't read {}", folder.display()),
            })
            .collect();
        let places = places.join(" and ");
        match &self.model {
            Some(Err(problem)) => problem.clone(),
            Some(Ok(file)) => format!("{file}, 1 of {places}"),
            // The class name is what a file for this ship would be called.
            None => match &self.wanted {
                Some(ship) if self.work.is_none() && !ship.class.is_empty() => {
                    format!("none for {}, {places}", ship.class.to_ascii_lowercase())
                }
                _ => places,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};
    use std::time::{Duration, Instant};

    fn find<'a>(class: &str, files: &'a [Model]) -> Option<&'a str> {
        nearest(class, files).map(|m| m.name.as_str())
    }

    #[test]
    fn a_ship_finds_its_file_or_that_of_a_sister() {
        let files: Vec<Model> = [
            "aegs_gladius.glb",
            "anvl_hornet_f7a_mk2.glb",
            "ANVL_Hornet_F7C.GLB",
            "anvl_hornet_f7cm_mk2.glb",
            "crus_starlifter_a2.glb",
            "misc_hull_a.glb",
            "rsi_aurora_gs_cl.glb",
            "rsi_aurora_mk2.glb",
        ]
        .map(|name| Model {
            path: name.into(),
            name: name.to_owned(),
        })
        .into();
        for (class, file) in [
            ("AEGS_Gladius", Some("aegs_gladius.glb")),
            ("AEGS_Gladius_Valiant", Some("aegs_gladius.glb")),
            ("ANVL_Hornet_F7C", Some("ANVL_Hornet_F7C.GLB")),
            ("ANVL_Hornet_F7C_Wildfire", Some("ANVL_Hornet_F7C.GLB")),
            ("ANVL_Hornet_F7CR", Some("ANVL_Hornet_F7C.GLB")),
            ("ANVL_Hornet_F7CM_Mk2", Some("anvl_hornet_f7cm_mk2.glb")),
            ("ANVL_Hornet_F7CR_Mk2", Some("anvl_hornet_f7a_mk2.glb")),
            ("CRUS_Starlifter_C2", Some("crus_starlifter_a2.glb")),
            ("RSI_Aurora_MR", Some("rsi_aurora_gs_cl.glb")),
            ("RSI_Aurora_Mk2", Some("rsi_aurora_mk2.glb")),
            ("MISC_Hull_A", Some("misc_hull_a.glb")),
            ("MISC_Hull_C", None),
            ("AEGS_Sabre", None),
            ("AEGS", None),
            ("", None),
        ] {
            assert_eq!(find(class, &files), file, "{class}");
        }
        assert_eq!(find("AEGS_Gladius", &[]), None);
    }

    /// Asks for a picture until the worker is done.
    fn wait(hangar: &mut Hangar, class: &str) -> bool {
        let ctx = Context::default();
        let camera = Camera {
            centre: pos2(30.0, 20.0),
            scale: 8.0,
        };
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            let shown = hangar
                .picture(&ctx, class, VehicleType::Spaceship, vec2(60.0, 40.0), camera)
                .is_some();
            if hangar.work.is_none() || Instant::now() > until {
                return shown;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_players_model_takes_the_place_of_the_own_shape() {
        let folder = tempfile::tempdir().expect("a folder");
        std::fs::write(folder.path().join("new_dart.glb"), model::tests::dart()).expect("written");
        std::fs::write(folder.path().join("new_brick.glb"), b"not a model").expect("written");
        std::fs::write(folder.path().join("readme.txt"), b"").expect("written");
        let mut hangar = Hangar::new(Some(folder.path().to_owned()));
        assert!(hangar.line().starts_with("2 in "));
        assert!(wait(&mut hangar, "NEW_Dart"));
        assert_eq!(hangar.model, Some(Ok("new_dart.glb".to_owned())));
        assert!(hangar.line().starts_with("new_dart.glb, 1 of 2 in "));
        // A ship with no model of its own, or a broken one, has the MFD's shape.
        assert!(wait(&mut hangar, "OLD_Ship"));
        assert_eq!(hangar.model, None);
        assert!(hangar.line().starts_with("none for old_ship, 2 in "));
        assert!(wait(&mut hangar, "NEW_Brick"));
        assert!(matches!(&hangar.model, Some(Err(why)) if why.contains("no .glb")));
        assert!(hangar.line().contains("new_brick.glb"));
    }

    #[test]
    fn models_are_found_loose_and_in_the_folders_archives_make() {
        let folder = tempfile::tempdir().expect("a folder");
        for file in [
            "sc-watch-mfd",
            "loose.glb",
            "licenses/a.html",
            "holo-1/one.glb",
            "holo-1/deeper/not_this.glb",
            ".staging/not_this.glb",
            "Ships/two.GLB",
            "Ships/holo-2/three.glb",
        ] {
            let path = folder.path().join(file);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("made");
            std::fs::write(path, b"").expect("written");
        }
        let mut names: Vec<String> = models(folder.path())
            .expect("readable")
            .into_iter()
            .map(|m| m.name)
            .collect();
        names.sort();
        assert_eq!(names, ["loose.glb", "one.glb", "three.glb", "two.GLB"]);
        assert_eq!(models(&folder.path().join("none")), None);
    }

    #[test]
    fn a_folder_that_is_not_there_is_told() {
        let mut hangar = Hangar::new(Some(PathBuf::from("/no/such/folder")));
        assert!(hangar.line().starts_with("can't read "));
        assert!(wait(&mut hangar, "ANY_Ship"), "the MFD's own shape still shows");
    }
}

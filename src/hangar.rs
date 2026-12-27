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

/// The folder of models.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Folder {
    /// The usual one isn't there: the player wants none.
    None,
    /// The player's folder, and how many models it has, or `None` if it can't be read.
    Some(PathBuf, Option<usize>),
}

pub struct Hangar {
    folder: Folder,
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

/// The models of a folder: the file names less `.glb`.
fn models(folder: &Path) -> Option<Vec<String>> {
    let names = std::fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| ending(name) == Some("glb"))
        .collect();
    Some(names)
}

/// The end of a file name if it is that of a model.
fn ending(name: &str) -> Option<&'static str> {
    let (_, end) = name.rsplit_once('.')?;
    end.eq_ignore_ascii_case("glb").then_some("glb")
}

/// The file for a ship: one with its class name, or else the nearest of the same maker and model,
/// such as another of its variants.
fn nearest<'a>(class: &str, files: &'a [String]) -> Option<&'a String> {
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
            let fits = |file: &&String| {
                let stem = stem(file);
                (stem == name
                    || (parts.len() > 1
                        && stem.strip_prefix(&name).is_some_and(|rest| rest.starts_with('_'))))
                    && (!same_mark || mark(&stem) == mark(&class))
            };
            let found = files.iter().filter(fits).min_by_key(|file| (file.len(), *file));
            if found.is_some() {
                return found;
            }
        }
    }
    None
}

/// Draws the ship of the MFD's own shapes, then the player's model of it if there is one.
fn work(wanted: &Wanted, folder: Option<&Path>, tell: &Sender<News>) {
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
    let Some((folder, files)) = folder.and_then(|f| Some((f, models(f)?))) else {
        return;
    };
    let Some(file) = nearest(&wanted.class, &files) else {
        return;
    };
    // The library that unpacks a model stops the thread on some broken files.
    let drawn = catch_unwind(AssertUnwindSafe(|| load(&folder.join(file), wanted)))
        .unwrap_or_else(|_| Err("it is broken".to_owned()));
    let news = match drawn {
        Ok(picture) => News::Picture(picture, Some(file.clone())),
        Err(problem) => News::Problem(format!("{file}: {problem}.")),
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
        let folder = folder.or_else(|| usual_folder().filter(|f| f.is_dir()));
        Self {
            folder: folder.map_or(Folder::None, |f| {
                let count = models(&f).map(|m| m.len());
                Folder::Some(f, count)
            }),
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
        let folder = match &self.folder {
            Folder::Some(folder, _) => Some(folder.clone()),
            Folder::None => None,
        };
        let wanted = wanted.clone();
        let started = std::thread::Builder::new()
            .name("ship picture".to_owned())
            .spawn(move || work(&wanted, folder.as_deref(), &tell));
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
        let (folder, count) = match &self.folder {
            Folder::None => {
                return usual_folder().map_or_else(
                    || "none".to_owned(),
                    |f| format!("none (yours would go in {})", f.display()),
                );
            }
            Folder::Some(folder, None) => return format!("can't read {}", folder.display()),
            Folder::Some(folder, Some(count)) => (folder.display(), count),
        };
        match &self.model {
            Some(Err(problem)) => problem.clone(),
            Some(Ok(file)) => format!("{file}, 1 of {count} in {folder}"),
            // The class name is what a file for this ship would be called.
            None => match &self.wanted {
                Some(ship) if self.work.is_none() && !ship.class.is_empty() => {
                    format!(
                        "none for {}, {count} in {folder}",
                        ship.class.to_ascii_lowercase()
                    )
                }
                _ => format!("{count} in {folder}"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};
    use std::time::{Duration, Instant};

    fn find<'a>(class: &str, files: &'a [String]) -> Option<&'a str> {
        nearest(class, files).map(String::as_str)
    }

    #[test]
    fn a_ship_finds_its_file_or_that_of_a_sister() {
        let files: Vec<String> = [
            "aegs_gladius.glb",
            "anvl_hornet_f7a_mk2.glb",
            "ANVL_Hornet_F7C.GLB",
            "anvl_hornet_f7cm_mk2.glb",
            "crus_starlifter_a2.glb",
            "misc_hull_a.glb",
            "rsi_aurora_gs_cl.glb",
            "rsi_aurora_mk2.glb",
        ]
        .map(str::to_owned)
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
    fn a_folder_that_is_not_there_is_told() {
        let mut hangar = Hangar::new(Some(PathBuf::from("/no/such/folder")));
        assert!(hangar.line().starts_with("can't read "));
        assert!(wait(&mut hangar, "ANY_Ship"), "the MFD's own shape still shows");
    }
}

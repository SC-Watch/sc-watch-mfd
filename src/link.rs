//! The connection to the game: the SDK's stream task on its own tokio runtime, and where the
//! passphrase came from.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use sc_telemetry_client::stream::{self, ConnectionStatus, Dial, GameTask, Receivers};
use sc_telemetry_client::{Passphrase, TrackedContract};
use sc_telemetry_proto::v1::TelemetryStreamResponse;

use crate::profile;

/// Where the passphrase came from. Never holds the passphrase itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The player profile of this channel, in this file.
    Profile { channel: String, file: PathBuf },
    /// The `SC_TELEMETRY_PASSPHRASE` environment variable.
    Environment,
    /// Typed into the MFD.
    Typed,
    /// The built-in demo.
    Demo,
}

impl Source {
    pub fn describe(&self) -> String {
        match self {
            Source::Profile { channel, .. } => format!("read from the {channel} profile"),
            Source::Environment => "from SC_TELEMETRY_PASSPHRASE".to_owned(),
            Source::Typed => "typed in".to_owned(),
            Source::Demo => "demo".to_owned(),
        }
    }
}

/// How often to look in the profile again while there is no passphrase, or after the game
/// refused the one we had (the player may have made a new one).
const LOOKUP_EVERY: Duration = Duration::from_secs(3);

pub struct Link {
    runtime: tokio::runtime::Runtime,
    pub addr: String,
    /// Extra game folders to look in for the profile.
    game_folders: Vec<PathBuf>,
    task: Option<GameTask>,
    receivers: Option<Receivers>,
    passphrase: Option<Passphrase>,
    pub source: Option<Source>,
    /// Why no passphrase is in use, for the player.
    pub problem: Option<String>,
    last_lookup: Option<Instant>,
    #[cfg(feature = "demo")]
    _demo: Option<sc_telemetry_mock::MockServer>,
}

impl Link {
    pub fn new(addr: String, game_folders: Vec<PathBuf>) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("telemetry")
            .enable_all()
            .build()
            .expect("the telemetry runtime starts");
        Self {
            runtime,
            addr,
            game_folders,
            task: None,
            receivers: None,
            passphrase: None,
            source: None,
            problem: None,
            last_lookup: None,
            #[cfg(feature = "demo")]
            _demo: None,
        }
    }

    /// Serves the demo flight from `from` seconds on, and connects to it.
    #[cfg(feature = "demo")]
    pub fn start_demo(&mut self, from: f64) {
        use sc_telemetry_mock::{AfterFrames, MockServer};
        let server = self.runtime.block_on(
            MockServer::builder()
                .frames(crate::demo::frames(from))
                .interval(Duration::from_secs_f64(1.0 / crate::demo::HZ))
                .passphrase(crate::demo::PASSPHRASE)
                // Ending the stream makes the client connect again and the flight start over.
                .after_frames(AfterFrames::EndStream)
                .actions([
                    ("v_toggle_landing_system", "spaceship_general"),
                    ("v_lights", "spaceship_general"),
                ])
                .start(),
        );
        self.addr = server.addr().to_string();
        self._demo = Some(server);
        let passphrase = Passphrase::parse(crate::demo::PASSPHRASE).ok().flatten();
        self.connect(passphrase, Source::Demo, false);
    }

    /// Uses the environment variable if set, else the player profile.
    pub fn connect_automatically(&mut self) {
        let from_env = std::env::var("SC_TELEMETRY_PASSPHRASE").ok();
        if let Some(text) = from_env.filter(|t| !t.trim().is_empty()) {
            match Passphrase::parse(&text) {
                Ok(passphrase) => self.connect(passphrase, Source::Environment, false),
                Err(e) => self.problem = Some(format!("SC_TELEMETRY_PASSPHRASE: {e}.")),
            }
            return;
        }
        self.look_in_profile(false);
    }

    /// Connects with a passphrase the player typed.
    pub fn connect_typed(&mut self, text: &str) -> Result<(), String> {
        match Passphrase::parse(text) {
            Ok(Some(passphrase)) => {
                let refused = self.status() == ConnectionStatus::Unauthenticated;
                self.connect(Some(passphrase), Source::Typed, refused);
                Ok(())
            }
            Ok(None) => Err("Enter the passphrase.".to_owned()),
            Err(e) => Err(format!("Check the passphrase: {e}.")),
        }
    }

    fn look_in_profile(&mut self, after_rejection: bool) {
        self.last_lookup = Some(Instant::now());
        match profile::lookup(&self.game_folders) {
            Ok(found) => {
                if self.passphrase.as_ref() == Some(&found.passphrase) && self.task.is_some() {
                    // The same passphrase the game refused: wait for a new one.
                    return;
                }
                let source = Source::Profile {
                    channel: found.channel,
                    file: found.file,
                };
                self.connect(Some(found.passphrase), source, after_rejection);
            }
            Err(miss) => self.problem = Some(miss.explain().to_owned()),
        }
    }

    fn connect(&mut self, passphrase: Option<Passphrase>, source: Source, after_rejection: bool) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        let (senders, receivers) = stream::channels();
        let dial = Dial {
            addr: self.addr.clone(),
            passphrase: passphrase.clone(),
            after_rejection,
            fast_until: None,
        };
        // `spawn` needs to run inside the runtime.
        let task = self.runtime.block_on(async move { stream::spawn(dial, senders) });
        self.task = Some(task);
        self.receivers = Some(receivers);
        self.passphrase = passphrase;
        self.source = Some(source);
        self.problem = None;
    }

    /// Call once per repaint: looks in the profile again when there is nothing to connect
    /// with, or when the game refused a passphrase from the profile.
    pub fn tick(&mut self) {
        let due = self.last_lookup.is_none_or(|at| at.elapsed() >= LOOKUP_EVERY);
        if !due {
            return;
        }
        match (&self.source, self.status()) {
            (None, _) if self.problem.is_some() => self.look_in_profile(false),
            (Some(Source::Profile { .. }), ConnectionStatus::Unauthenticated) => self.look_in_profile(true),
            _ => {}
        }
    }

    pub fn status(&self) -> ConnectionStatus {
        self.receivers
            .as_ref()
            .map_or_else(ConnectionStatus::disconnected, |r| r.status.borrow().clone())
    }

    pub fn frame(&self) -> Option<TelemetryStreamResponse> {
        self.receivers.as_ref()?.frames.borrow().clone()
    }

    pub fn contract(&self) -> Option<TrackedContract> {
        self.receivers.as_ref()?.contract.borrow().current().cloned()
    }

    pub fn has_passphrase(&self) -> bool {
        self.passphrase.is_some()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

#[cfg(all(test, feature = "demo"))]
mod tests {
    use super::*;
    use sc_telemetry_mock::MockServer;

    /// Polls for up to five seconds.
    fn eventually(link: &Link, done: impl Fn(&Link) -> bool) -> bool {
        for _ in 0..100 {
            if done(link) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    fn the_demo_streams_frames() {
        let mut link = Link::new(String::new(), Vec::new());
        link.start_demo(0.0);
        assert_eq!(link.source, Some(Source::Demo));
        assert!(eventually(&link, |l| l.status() == ConnectionStatus::Connected && l.frame().is_some()));
        assert!(eventually(&link, |l| l.contract().is_some_and(|c| c.details.is_some())));
    }

    #[test]
    fn a_wrong_passphrase_is_refused_and_a_typed_one_replaces_it() {
        let game = tokio::runtime::Runtime::new().expect("a runtime for the mock game");
        let server = game.block_on(
            MockServer::builder()
                .frames(crate::demo::frames(30.0))
                .passphrase("right one")
                .start(),
        );
        let mut link = Link::new(server.addr().to_string(), Vec::new());
        link.connect_typed("wrong one").expect("printable text parses");
        assert!(eventually(&link, |l| l.status() == ConnectionStatus::Unauthenticated));
        assert!(link.frame().is_none());
        link.connect_typed("  right one ").expect("printable text parses");
        assert_eq!(link.source, Some(Source::Typed));
        assert!(eventually(&link, |l| l.frame().is_some()));
    }

    #[test]
    fn typed_text_is_checked() {
        let mut link = Link::new("127.0.0.1:9".to_owned(), Vec::new());
        assert!(link.connect_typed("   ").is_err());
        assert!(link.connect_typed("caf\u{e9}").is_err());
        assert!(!link.has_passphrase());
    }
}

//! The connection to the game: the SDK's stream task on its own tokio runtime, and where the
//! passphrase came from.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sc_telemetry_client::stream::{self, ConnectionStatus, Dial, GameTask, Receivers};
use sc_telemetry_client::{
    ClientError, Passphrase, TrackedContract, list_triggerable_actions, trigger_game_action,
};
use sc_telemetry_proto::v1::{TelemetryStreamResponse, TriggerGameActionStatus, TriggerableAction};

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

/// The passphrase in `SC_TELEMETRY_PASSPHRASE`, or `None` when the variable is unset or blank.
pub fn from_environment() -> Option<Result<Option<Passphrase>, String>> {
    let text = std::env::var("SC_TELEMETRY_PASSPHRASE")
        .ok()
        .filter(|t| !t.trim().is_empty())?;
    Some(Passphrase::parse(&text).map_err(|e| format!("SC_TELEMETRY_PASSPHRASE: {e}.")))
}

/// The game's list of actions that apps can trigger.
pub type Actions = Arc<[TriggerableAction]>;

/// What became of an action: the game took it, or why not, for the player.
pub type Answer = Result<(), String>;

fn answer(result: Result<TriggerGameActionStatus, ClientError>) -> Answer {
    let why = match result {
        Ok(TriggerGameActionStatus::Ok) => return Ok(()),
        Ok(TriggerGameActionStatus::MapInactive) => "not available where you are now.",
        Ok(TriggerGameActionStatus::Filtered) => "the game is blocking it, as in a menu or a cutscene.",
        Ok(TriggerGameActionStatus::RateLimited) => "too soon after the last one; press again.",
        Ok(TriggerGameActionStatus::UnknownAction) => "the game doesn't offer this action.",
        Ok(
            TriggerGameActionStatus::Failed
            | TriggerGameActionStatus::HoldNotAllowed
            | TriggerGameActionStatus::Unspecified,
        ) => "the game could not do it.",
        Err(ClientError::Unauthenticated) => "the game refused the passphrase.",
        Err(e) => return Err(format!("no answer from the game ({e}).")),
    };
    Err(why.to_owned())
}

/// How often to look in the profile again while there is no passphrase, or after the game
/// refused the one we had (the player may have made a new one).
const LOOKUP_EVERY: Duration = Duration::from_secs(3);
/// How long the demo keeps a press that its own flight would undo.
#[cfg(feature = "demo")]
const DEMO_LASTS: Duration = Duration::from_secs(15);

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
    /// The action list as [`Link::look_for_actions`] last got it, and when that asked.
    late_actions: Arc<Mutex<Option<Actions>>>,
    asked_actions: Option<Instant>,
    #[cfg(feature = "demo")]
    _demo: Option<sc_telemetry_mock::MockServer>,
    /// The actions the demo game took. Its frames are made beforehand, so [`Link::frame`] shows
    /// what the actions did to them.
    #[cfg(feature = "demo")]
    demo_took: Arc<Mutex<Vec<(Instant, &'static str)>>>,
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
            late_actions: Arc::default(),
            asked_actions: None,
            #[cfg(feature = "demo")]
            _demo: None,
            #[cfg(feature = "demo")]
            demo_took: Arc::default(),
        }
    }

    /// Serves the demo flight from `from` seconds on, and connects to it.
    #[cfg(feature = "demo")]
    pub fn start_demo(&mut self, from: f64) {
        let server = self.runtime.block_on(crate::demo::server(from));
        self.addr = server.addr().to_string();
        self._demo = Some(server);
        let passphrase = Passphrase::parse(crate::demo::PASSPHRASE).ok().flatten();
        self.connect(passphrase, Source::Demo, false);
    }

    /// Uses the environment variable if set, else the player profile.
    pub fn connect_automatically(&mut self) {
        match from_environment() {
            Some(Ok(passphrase)) => self.connect(passphrase, Source::Environment, false),
            Some(Err(problem)) => self.problem = Some(problem),
            None => self.look_in_profile(false),
        }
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
        self.late_actions = Arc::default();
        self.asked_actions = None;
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

    /// The actions the game offers, or `None` with no session.
    pub fn actions(&self) -> Option<Actions> {
        let at_connect = self.receivers.as_ref()?.actions.borrow().clone()?;
        if at_connect.is_empty()
            && let Some(late) = self.late_actions.lock().expect("no panic while held").clone()
        {
            return Some(late);
        }
        Some(at_connect)
    }

    /// Asks for the action list again, every few seconds, while it is empty: the game tells it
    /// once, on connecting, and the player may turn Game Telemetry Actions on after that. This
    /// only reads the list.
    pub fn look_for_actions(&mut self) {
        let due = self.asked_actions.is_none_or(|at| at.elapsed() >= LOOKUP_EVERY);
        if !due || !self.actions().is_some_and(|list| list.is_empty()) {
            return;
        }
        let Some(game) = self.receivers.as_ref().and_then(|r| r.channel.borrow().clone()) else {
            return;
        };
        self.asked_actions = Some(Instant::now());
        let late = self.late_actions.clone();
        self.runtime.spawn(async move {
            if let Ok(list) = list_triggerable_actions(&game).await {
                *late.lock().expect("no panic while held") = Some(list.into());
            }
        });
    }

    /// Sends one action to the game, once. Call it only for a press by the player: CIG's terms
    /// allow no other cause. The answer comes later; if it is never sent, the link is gone.
    pub fn trigger(&self, action: &'static str) -> Receiver<Answer> {
        let (tell, told) = channel();
        let game = self.receivers.as_ref().and_then(|r| r.channel.borrow().clone());
        let Some(game) = game else {
            let _ = tell.send(Err("the MFD is not connected to the game.".to_owned()));
            return told;
        };
        #[cfg(feature = "demo")]
        let demo = (self.source == Some(Source::Demo)).then(|| self.demo_took.clone());
        self.runtime.spawn(async move {
            let answer = answer(trigger_game_action(&game, action, None).await);
            #[cfg(feature = "demo")]
            if let (Ok(()), Some(took)) = (&answer, demo) {
                took.lock()
                    .expect("no panic while held")
                    .push((Instant::now(), action));
            }
            let _ = tell.send(answer);
        });
        told
    }

    pub fn frame(&self) -> Option<TelemetryStreamResponse> {
        #[allow(unused_mut)]
        let mut frame = self.receivers.as_ref()?.frames.borrow().clone()?;
        #[cfg(feature = "demo")]
        {
            let mut took = self.demo_took.lock().expect("no panic while held");
            took.retain(|(at, action)| at.elapsed() < DEMO_LASTS || !crate::demo::flight_moves(action));
            for (_, action) in took.iter() {
                crate::demo::press(&mut frame, action);
            }
        }
        Some(frame)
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
        assert!(eventually(&link, |l| l.status() == ConnectionStatus::Connected
            && l.frame().is_some()));
        assert!(eventually(&link, |l| l
            .contract()
            .is_some_and(|c| c.details.is_some())));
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
    fn an_action_reaches_the_game_once_and_its_answer_comes_back() {
        let game = tokio::runtime::Runtime::new().expect("a runtime for the mock game");
        let server = game.block_on(
            MockServer::builder()
                .frames(crate::demo::frames(30.0))
                .actions([("v_lights_on", "lights_controller")])
                .trigger_status_for("v_lights_off", TriggerGameActionStatus::Filtered)
                .passphrase("right one")
                .start(),
        );
        let mut link = Link::new(server.addr().to_string(), Vec::new());
        let wait = Duration::from_secs(5);
        let unsent = link.trigger("v_lights_on").recv_timeout(wait);
        assert!(unsent.expect("an answer").is_err(), "not connected yet");
        link.connect_typed("right one").expect("printable text parses");
        assert!(eventually(&link, |l| l.frame().is_some()));
        assert_eq!(link.trigger("v_lights_on").recv_timeout(wait), Ok(Ok(())));
        let refused = link
            .trigger("v_lights_off")
            .recv_timeout(wait)
            .expect("an answer");
        assert!(refused.is_err_and(|why| why.contains("menu")));
        let calls = game.block_on(server.wait_for_trigger_calls(2, wait));
        assert_eq!(calls, ["v_lights_on", "v_lights_off"]);
    }

    #[test]
    fn an_empty_action_list_is_asked_for_again() {
        let game = tokio::runtime::Runtime::new().expect("a runtime for the mock game");
        let server = game.block_on(
            MockServer::builder()
                .frames(crate::demo::frames(30.0))
                .passphrase("right one")
                .start(),
        );
        let mut link = Link::new(server.addr().to_string(), Vec::new());
        link.connect_typed("right one").expect("printable text parses");
        assert!(eventually(&link, |l| l.actions().is_some_and(|a| a.is_empty())));
        link.look_for_actions();
        link.look_for_actions();
        let wait = Duration::from_secs(5);
        let calls = game.block_on(server.wait_for_list_actions_calls(2, wait));
        assert_eq!(
            calls.len(),
            2,
            "one on connecting, one again, and not yet a third"
        );
        let lights = TriggerableAction {
            action_name: "v_lights".to_owned(),
            ..TriggerableAction::default()
        };
        assert!(eventually(&link, |l| l
            .late_actions
            .lock()
            .expect("held by none")
            .is_some()));
        *link.late_actions.lock().expect("held by none") = Some(vec![lights].into());
        assert_eq!(link.actions().map(|a| a.len()), Some(1));
    }

    #[test]
    fn typed_text_is_checked() {
        let mut link = Link::new("127.0.0.1:9".to_owned(), Vec::new());
        assert!(link.connect_typed("   ").is_err());
        assert!(link.connect_typed("caf\u{e9}").is_err());
        assert!(!link.has_passphrase());
    }
}

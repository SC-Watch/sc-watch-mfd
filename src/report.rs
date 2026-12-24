//! What the MFD prints as it runs: a line when it starts, and one each time the link changes,
//! for a terminal or the Output card of SC All-In-One. Never the passphrase itself.

use sc_telemetry_client::stream::ConnectionStatus;
use sc_telemetry_proto::v1::TriggerableAction;

use crate::link::Source;

/// The link, as far as the player needs to hear about it. The SDK goes back and forth between
/// connecting and disconnected while the game is away; both are waiting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Waiting,
    Connected,
    Refused,
}

impl Kind {
    fn of(status: &ConnectionStatus) -> Self {
        match status {
            ConnectionStatus::Connected | ConnectionStatus::Stale => Kind::Connected,
            ConnectionStatus::Unauthenticated => Kind::Refused,
            ConnectionStatus::Connecting | ConnectionStatus::Disconnected { .. } => Kind::Waiting,
        }
    }
}

/// What the link looks like now: what [`Report::changes`] compares with last time.
pub struct Seen<'a> {
    pub addr: &'a str,
    pub status: &'a ConnectionStatus,
    pub source: Option<&'a Source>,
    pub problem: Option<&'a str>,
    pub actions: Option<&'a [TriggerableAction]>,
}

#[derive(Default)]
pub struct Report {
    kind: Option<Kind>,
    source: Option<Source>,
    problem: Option<String>,
    told_actions: bool,
}

impl Report {
    /// The lines to print for what changed since the last call.
    pub fn changes(&mut self, now: &Seen<'_>) -> Vec<String> {
        let mut lines = Vec::new();
        if now.problem != self.problem.as_deref() {
            self.problem = now.problem.map(str::to_owned);
            if let Some(problem) = now.problem {
                lines.push(format!("No passphrase: {problem}"));
            }
        }
        if now.source != self.source.as_ref() {
            self.source = now.source.cloned();
            // A new passphrase starts a new link.
            self.kind = None;
            self.told_actions = false;
            match now.source {
                Some(Source::Demo) => lines.push("Playing the demo flight.".to_owned()),
                Some(Source::Profile { channel, file }) => lines.push(format!(
                    "Passphrase read from the {channel} profile, {}.",
                    file.display()
                )),
                Some(source) => lines.push(format!("Passphrase {}.", source.describe())),
                None => {}
            }
        }
        // Without a passphrase nothing dials, so there is no link to tell of.
        if now.source.is_none() {
            return lines;
        }
        let kind = Kind::of(now.status);
        if Some(kind) != self.kind {
            let error = match now.status {
                ConnectionStatus::Disconnected { last_error: Some(e) } => format!(" ({e})"),
                _ => String::new(),
            };
            lines.push(match (self.kind, kind) {
                (Some(Kind::Connected), Kind::Waiting) => {
                    format!("Lost the game{error}. Waiting for it at {}.", now.addr)
                }
                (_, Kind::Waiting) => format!("Waiting for the game at {}{error}.", now.addr),
                (_, Kind::Connected) => format!("Connected to the game at {}.", now.addr),
                (_, Kind::Refused) => refused(now.source),
            });
            if kind != Kind::Connected {
                self.told_actions = false;
            }
            self.kind = Some(kind);
        }
        if kind == Kind::Connected
            && !self.told_actions
            && let Some(actions) = now.actions
        {
            self.told_actions = true;
            lines.push(match actions {
                [] => "The game offers no actions to trigger (Game Telemetry Actions off?).".to_owned(),
                list => {
                    let holdable = list.iter().filter(|a| a.holdable).count();
                    format!(
                        "The game offers {} actions to trigger, {holdable} of them holdable. The MFD \
                         sends only what you press on the CFG page.",
                        list.len()
                    )
                }
            });
        }
        lines
    }
}

fn refused(source: Option<&Source>) -> String {
    let next = match source {
        Some(Source::Profile { .. }) => "The MFD reads the profile again every few seconds",
        Some(Source::Environment) => "Check SC_TELEMETRY_PASSPHRASE",
        _ => "Paste the one in the game's options",
    };
    format!(
        "The game refused the passphrase ({}). {next}; after New Game Telemetry Passphrase in the \
         game, the new one is needed.",
        source.map_or_else(|| "none".to_owned(), Source::describe)
    )
}

/// Prints a line with the local time, as the MFD runs.
pub fn say(line: &str) {
    println!("[{}] {line}", chrono::Local::now().format("%H:%M:%S"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn seen<'a>(
        status: &'a ConnectionStatus,
        source: Option<&'a Source>,
        actions: Option<&'a [TriggerableAction]>,
    ) -> Seen<'a> {
        Seen {
            addr: "127.0.0.1:2942",
            status,
            source,
            problem: None,
            actions,
        }
    }

    fn action(name: &str, holdable: bool) -> TriggerableAction {
        TriggerableAction {
            action_name: name.to_owned(),
            category: "spaceship_movement".to_owned(),
            holdable,
        }
    }

    #[test]
    fn a_session_from_waiting_to_lost() {
        let mut report = Report::default();
        let profile = Source::Profile {
            channel: "LIVE".to_owned(),
            file: PathBuf::from("LIVE/attributes.xml"),
        };
        let connecting = ConnectionStatus::Connecting;
        let lines = report.changes(&seen(&connecting, Some(&profile), None));
        assert_eq!(
            lines,
            [
                "Passphrase read from the LIVE profile, LIVE/attributes.xml.",
                "Waiting for the game at 127.0.0.1:2942."
            ]
        );
        // Dialling again and again while the game is away says nothing more.
        let refused = ConnectionStatus::Disconnected {
            last_error: Some("connection refused".to_owned()),
        };
        assert!(report.changes(&seen(&refused, Some(&profile), None)).is_empty());
        assert!(
            report
                .changes(&seen(&connecting, Some(&profile), None))
                .is_empty()
        );

        let connected = ConnectionStatus::Connected;
        assert_eq!(
            report.changes(&seen(&connected, Some(&profile), None)),
            ["Connected to the game at 127.0.0.1:2942."]
        );
        let actions = [action("v_lights", false), action("v_ifcs_speed_limiter_up", true)];
        assert_eq!(
            report.changes(&seen(&connected, Some(&profile), Some(&actions))),
            [
                "The game offers 2 actions to trigger, 1 of them holdable. The MFD sends only what you \
              press on the CFG page."
            ]
        );
        assert!(
            report
                .changes(&seen(&connected, Some(&profile), Some(&actions)))
                .is_empty()
        );

        let gone = ConnectionStatus::Disconnected {
            last_error: Some("stream ended".to_owned()),
        };
        assert_eq!(
            report.changes(&seen(&gone, Some(&profile), Some(&actions))),
            ["Lost the game (stream ended). Waiting for it at 127.0.0.1:2942."]
        );
        // The list is told again on the next session.
        report.changes(&seen(&connected, Some(&profile), None));
        assert_eq!(
            report.changes(&seen(&connected, Some(&profile), Some(&[]))).len(),
            1
        );
    }

    #[test]
    fn no_passphrase_then_a_typed_one_refused() {
        let mut report = Report::default();
        let idle = ConnectionStatus::disconnected();
        let mut now = seen(&idle, None, None);
        now.problem = Some("Star Citizen was not found.");
        assert_eq!(
            report.changes(&now),
            ["No passphrase: Star Citizen was not found."]
        );
        assert!(report.changes(&now).is_empty(), "said once");

        let refused = ConnectionStatus::Unauthenticated;
        let lines = report.changes(&seen(&refused, Some(&Source::Typed), None));
        assert_eq!(lines[0], "Passphrase typed in.");
        assert!(
            lines[1].starts_with("The game refused the passphrase (typed in)."),
            "{}",
            lines[1]
        );
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn the_passphrase_is_never_printed() {
        let mut report = Report::default();
        let connected = ConnectionStatus::Connected;
        let all: Vec<String> = [
            Source::Environment,
            Source::Typed,
            Source::Demo,
            Source::Profile {
                channel: "PTU".to_owned(),
                file: PathBuf::from("attributes.xml"),
            },
        ]
        .iter()
        .flat_map(|s| report.changes(&seen(&connected, Some(s), None)))
        .collect();
        assert!(all.iter().any(|l| l == "Playing the demo flight."));
        assert!(
            all.iter()
                .any(|l| l == "Passphrase from SC_TELEMETRY_PASSPHRASE.")
        );
        // The demo's passphrase stands in for any: it must not be in what is printed.
        assert!(!all.join("\n").contains(crate::demo::PASSPHRASE));
    }
}

//! The emotes of the PLT page's wheel.

use crate::control::{Control, Game};
use crate::wheel::Group;

/// Every emote the game offers apps.
pub static GROUPS: [Group; 6] = [
    Group {
        name: "GREET",
        controls: &[
            Control::key("WAVE", "emote_wave"),
            Control::key("GREET", "emote_greet"),
            Control::key("SALUTE", "emote_salute"),
            Control::key("BOW", "emote_bow"),
            Control::key("ATTENTION", "emote_attention"),
            Control::key("AT EASE", "emote_atease"),
        ],
    },
    Group {
        name: "TALK",
        controls: &[
            Control::key("AGREE", "emote_agree"),
            Control::key("DISAGREE", "emote_disagree"),
            Control::key("POINT", "emote_point"),
            Control::key("COME", "emote_come"),
            Control::key("WAIT", "emote_wait"),
            Control::key("LAUNCH", "emote_launch"),
            Control::key("WHISTLE", "emote_whistle"),
        ],
    },
    Group {
        name: "HAPPY",
        controls: &[
            Control::key("CHEER", "emote_cheer"),
            Control::key("CLAP", "emote_clap"),
            Control::key("LAUGH", "emote_laugh"),
            Control::key("DANCE", "emote_dance"),
            Control::key("FLEX", "emote_flex"),
            Control::key("FLIRT", "emote_flirt"),
            Control::key("GLOAT", "emote_gloat"),
        ],
    },
    Group {
        name: "REST",
        controls: &[
            Control::key("SIT", "emote_sit"),
            Control::key("SLEEP", "emote_sleep"),
            Control::key("BORED", "emote_bored"),
        ],
    },
    Group {
        name: "UPSET",
        controls: &[
            Control::key("ANGRY", "emote_angry"),
            Control::key("CRY", "emote_cry"),
            Control::key("GASP", "emote_gasp"),
            Control::key("FAILURE", "emote_failure"),
            Control::key("BLAH", "emote_blah"),
        ],
    },
    Group {
        name: "TAUNT",
        controls: &[
            Control::key("TAUNT", "emote_taunt"),
            Control::key("THREATEN", "emote_threaten"),
            Control::key("RUDE", "emote_rude"),
            Control::key("CHICKEN", "emote_chicken"),
            Control::key("BURP", "emote_burp"),
            Control::key("SMELL", "emote_smell"),
        ],
    },
];

/// Whether the game lets apps trigger any emote.
pub fn offered(game: &Game<'_>) -> bool {
    GROUPS
        .iter()
        .flat_map(|g| g.controls)
        .any(|e| game.actions.iter().any(|a| a.action_name == e.on))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emote_of_the_live_game_is_on_the_wheel_once() {
        let live = include_str!("../docs/actions/live-2026-12-19.md");
        let mut all: Vec<&str> = live
            .split('`')
            .filter(|word| word.starts_with("emote_"))
            .collect();
        let mut wheel: Vec<&str> = GROUPS.iter().flat_map(|g| g.controls).map(|e| e.on).collect();
        all.sort_unstable();
        wheel.sort_unstable();
        assert_eq!(all.len(), 34);
        assert_eq!(wheel, all);
    }
}

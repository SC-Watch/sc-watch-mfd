//! Every control of the ship, and the groups of the wheel that has them all. The buttons under the
//! pages ([`crate::deck`]) are a choice of these.
//!
//! Some things the game offers apps are left out on purpose: ejecting, self-destruct, and whatever
//! plays the game for the player.

use sc_telemetry_proto::v1::{ActorOperatorMode, VehicleMasterMode};

use crate::control::{Control, Hold, Reads};
use crate::deck::Situation;
use crate::wheel::Group;

// Ship.
pub const LIGHTS: Control = Control::switch("LIGHTS", Reads::Field("lights"), "v_lights_on", "v_lights_off");
pub const GEAR: Control = Control::switch(
    "LANDING GEAR",
    Reads::Gear,
    "v_deploy_landing_system",
    "v_retract_landing_system",
)
.words("DOWN", "UP");
pub const VTOL: Control = Control::switch("VTOL", Reads::Vtol, "v_vtol_on", "v_vtol_off");
pub const TRANSFORM: Control = Control::switch(
    "TRANSFORM",
    Reads::Transform,
    "v_transform_deploy",
    "v_transform_retract",
)
.words("OUT", "IN");
pub const DOORS: Control = Control::switch("DOORS", Reads::Doors, "v_open_all_doors", "v_close_all_doors")
    .words("OPEN", "CLOSED")
    .hold(Hold::FlyingOn);
pub const LOCKS: Control = Control::switch(
    "DOOR LOCKS",
    Reads::Locks,
    "v_lock_all_doors",
    "v_unlock_all_doors",
)
.words("LOCKED", "UNLOCKED");
pub const FLIGHT_READY: Control = Control::key("FLIGHT READY", "v_flightready");
pub const EXIT_SEAT: Control = Control::key("EXIT SEAT", "v_emergency_exit").hold(Hold::Flying);

// Power.
pub const POWER: Control = Control::switch(
    "ALL POWER",
    Reads::Field("pwr_plants"),
    "v_power_set_on",
    "v_power_set_off",
)
.hold(Hold::FlyingOff);
pub const ENGINES: Control = Control::switch(
    "ENGINES",
    Reads::Field("pwr_engines"),
    "v_power_set_thrusters_on",
    "v_power_set_thrusters_off",
)
.hold(Hold::FlyingOff);
pub const WEAPONS: Control = Control::switch(
    "WEAPONS",
    Reads::Field("pwr_weapons"),
    "v_power_set_weapons_on",
    "v_power_set_weapons_off",
)
.hold(Hold::FlyingOff);
pub const SHIELDS: Control = Control::switch(
    "SHIELDS",
    Reads::Field("pwr_shields"),
    "v_power_set_shields_on",
    "v_power_set_shields_off",
)
.hold(Hold::FlyingOff);

// Calls.
pub const CALL_ATC: Control = Control::key("CALL ATC", "v_atc_request");
pub const LOADING_AREA: Control = Control::key("LOADING AREA", "v_atc_loading_area_request");
pub const DOCKING: Control = Control::key("DOCKING", "v_toggle_docking_request");

// Flight. SCM would drop the ship out of a jump.
pub const SCM: Control = Control::key("SCM", "v_master_mode_set_scm")
    .reading(Reads::Master(VehicleMasterMode::Scm))
    .hold(Hold::Travelling);
pub const NAV: Control =
    Control::key("NAV", "v_master_mode_set_nav").reading(Reads::Master(VehicleMasterMode::Navigation));
pub const COUPLED: Control = Control::switch(
    "COUPLED",
    Reads::Field("ifcs_coupled"),
    "v_ifcs_vector_decoupling_off",
    "v_ifcs_vector_decoupling_on",
);
pub const CRUISE: Control = Control::switch(
    "CRUISE",
    Reads::Field("ifcs_cruise"),
    "v_ifcs_throttle_swap_mode",
    "v_ifcs_throttle_swap_mode",
);
pub const LIMITER: Control = Control::switch(
    "SPEED LIMITER",
    Reads::Field("ifcs_speed_limiter"),
    "v_ifcs_speed_limiter_on",
    "v_ifcs_speed_limiter_off",
);
pub const PROXIMITY: Control = Control::switch(
    "PROX ASSIST",
    Reads::Field("ifcs_prox_assist"),
    "v_ifcs_proximity_assist_on",
    "v_ifcs_proximity_assist_off",
);
pub const G_SAFE: Control = Control::switch(
    "G-SAFE",
    Reads::Field("ifcs_g_safe"),
    "v_ifcs_gsafe_on",
    "v_ifcs_gsafe_off",
);
pub const ESP: Control = Control::switch(
    "ESP",
    Reads::Field("ifcs_esp"),
    "v_ifcs_toggle_esp",
    "v_ifcs_toggle_esp",
);
pub const GRAVITY: Control = Control::switch(
    "GRAVITY COMP",
    Reads::Field("ifcs_gravity_comp"),
    "v_ifcs_gravity_compensation_on",
    "v_ifcs_gravity_compensation_off",
);
pub const WIND: Control = Control::switch(
    "WIND COMP",
    Reads::Field("ifcs_wind_comp"),
    "v_ifcs_wind_compensation_on",
    "v_ifcs_wind_compensation_off",
);
pub const STABILITY: Control = Control::switch(
    "STABILITY",
    Reads::Field("ifcs_stability"),
    "v_ifcs_stability_on",
    "v_ifcs_stability_off",
);
// What the catalog calls it: the wings' surfaces keep the ship's attitude by themselves.
pub const SURFACES: Control = Control::switch(
    "SURFACES",
    Reads::Field("ifcs_command_behaviour"),
    "v_ifcs_command_on",
    "v_ifcs_command_off",
);
// Without it nothing holds the ship steady.
pub const CORE: Control = Control::switch(
    "FLIGHT CORE",
    Reads::Field("ifcs_core"),
    "v_ifcs_core_on",
    "v_ifcs_core_off",
)
.hold(Hold::FlyingOff);

// Weapons.
pub const GIMBALS: Control = Control::switch(
    "GIMBAL LOCK",
    Reads::Field("wpn_gimbal"),
    "v_weapon_gimbals_state_set_locked",
    "v_weapon_gimbals_state_set_unlocked",
);
pub const STAGGER: Control = Control::switch(
    "STAGGER",
    Reads::Field("wpn_stagger"),
    "v_weapon_staggered_fire_on",
    "v_weapon_staggered_fire_off",
);
pub const PRECISION: Control = Control::switch(
    "PRECISION",
    Reads::Field("wpn_prec_lines"),
    "v_weapon_pip_prec_line_on",
    "v_weapon_pip_prec_line_off",
);
pub const LIGHT_AMP: Control = Control::switch(
    "LIGHT AMP",
    Reads::Field("light_amp"),
    "v_light_amplification_on",
    "v_light_amplification_off",
);

pub const LAG: Control = Control::switch(
    "LEAD / LAG",
    Reads::Field("wpn_lag_pip"),
    "v_weapon_pip_set_lag",
    "v_weapon_pip_set_lead",
)
.words("LAG", "LEAD");
// Taken as `single`: a pip for each weapon, against the action's `combined_weapon_group`. The SDK's
// comment on the field says the opposite, one pip for all; not yet checked in the game.
pub const SINGLE_PIPS: Control = Control::switch(
    "SINGLE PIPS",
    Reads::Field("wpn_single_pip"),
    "v_weapon_pip_combination_type_set_single",
    "v_weapon_pip_combination_type_set_combined_weapon_group",
);
pub const PIP_FADE: Control = Control::switch(
    "PIP FADE",
    Reads::Field("wpn_pip_fade"),
    "v_weapon_pip_fade_on",
    "v_weapon_pip_fade_off",
);
pub const BIG_UI: Control = Control::switch(
    "BIG UI",
    Reads::Field("wpn_magnified"),
    "v_weapon_ui_scale_on",
    "v_weapon_ui_scale_off",
);
pub const ADVANCED_HUD: Control = Control::switch(
    "ADVANCED HUD",
    Reads::AdvancedHud,
    "v_flight_advanced_hud_on",
    "v_flight_advanced_hud_off",
);

// Modes.
pub const GUNS: Control =
    Control::key("GUNS", "v_set_guns_mode").reading(Reads::Operator(ActorOperatorMode::Combat));
pub const FLIGHT_MODE: Control =
    Control::key("FLIGHT MODE", "v_set_flight_mode").reading(Reads::Operator(ActorOperatorMode::Flight));
pub const SCAN_MODE: Control =
    Control::key("SCAN MODE", "v_set_scan_mode").reading(Reads::Operator(ActorOperatorMode::Scanning));
pub const MINING_MODE: Control =
    Control::key("MINING MODE", "v_set_mining_mode").reading(Reads::Operator(ActorOperatorMode::Mining));
pub const SALVAGE_MODE: Control =
    Control::key("SALVAGE MODE", "v_set_salvage_mode").reading(Reads::Operator(ActorOperatorMode::Salvage));
pub const QUANTUM_MODE: Control = Control::key("QUANTUM MODE", "v_set_quantum_mode")
    .reading(Reads::Operator(ActorOperatorMode::QuantumNavigation));
pub const REFUEL_MODE: Control =
    Control::key("REFUEL MODE", "v_set_refuel_mode").reading(Reads::Operator(ActorOperatorMode::Refuel));
pub const JUMP: Control = Control::key("JUMP", "v_toggle_qdrive_engagement")
    .reading(Reads::Travel)
    .words("ENGAGED", "")
    .hold(Hold::Travelling);
pub const PING: Control = Control::key("PING", "v_invoke_ping");
pub const STARMAP: Control = Control::key("STARMAP", "v_starmap");

// Mining.
pub const LASER_TYPE: Control = Control::key("LASER TYPE", "v_toggle_mining_laser_type");
pub const MODULE_1: Control = Control::key("MODULE 1", "v_mining_use_consumable1");
pub const MODULE_2: Control = Control::key("MODULE 2", "v_mining_use_consumable2");
pub const MODULE_3: Control = Control::key("MODULE 3", "v_mining_use_consumable3");
pub const JETTISON: Control = Control::key("JETTISON", "v_jettison_volatile_cargo").hold(Hold::Always);

// Salvage.
pub const ALL_HEADS: Control = Control::key("ALL HEADS", "v_salvage_focus_all_heads");
pub const LEFT_HEAD: Control = Control::key("LEFT HEAD", "v_salvage_focus_left");
pub const RIGHT_HEAD: Control = Control::key("RIGHT HEAD", "v_salvage_focus_right");
pub const FRACTURE: Control = Control::key("FRACTURE", "v_salvage_focus_fracture");
pub const DISINTEGRATE: Control = Control::key("DISINTEGRATE", "v_salvage_focus_disintegrate");
pub const MODIFIERS: Control = Control::key("MODIFIERS", "v_salvage_cycle_modifiers_focused");

// Scanning.
pub const SCAN: Control = Control::key("SCAN", "v_scanning_trigger_scan");
pub const FOCUS_LESS: Control = Control::key("FOCUS −", "v_dec_scan_focus_level");
pub const FOCUS_MORE: Control = Control::key("FOCUS +", "v_inc_scan_focus_level");

/// The groups the wheel always has.
pub static GROUPS: [Group; 8] = [
    Group {
        name: "FLIGHT",
        controls: &[
            SCM,
            NAV,
            COUPLED,
            CRUISE,
            LIMITER,
            Control::key("LIMIT −", "v_ifcs_speed_limiter_down"),
            Control::key("LIMIT +", "v_ifcs_speed_limiter_up"),
            Control::key("RESET PEAK G", "v_ifcs_reset_gmeter_max"),
        ],
    },
    Group {
        name: "ASSISTS",
        controls: &[GRAVITY, WIND, STABILITY, SURFACES, CORE, G_SAFE, ESP, PROXIMITY],
    },
    Group {
        name: "POWER",
        controls: &[POWER, ENGINES, WEAPONS, SHIELDS],
    },
    Group {
        name: "WEAPONS",
        controls: &[
            GIMBALS,
            STAGGER,
            LAG,
            SINGLE_PIPS,
            PIP_FADE,
            PRECISION,
            BIG_UI,
            ADVANCED_HUD,
        ],
    },
    Group {
        name: "LANDING",
        controls: &[
            GEAR,
            VTOL,
            TRANSFORM,
            CALL_ATC,
            LOADING_AREA,
            DOCKING,
            FLIGHT_READY,
        ],
    },
    Group {
        name: "CABIN",
        controls: &[
            DOORS,
            LOCKS,
            // The game doesn't tell how the ports are.
            Control::key("LOCK PORTS", "v_lock_all_ports"),
            Control::key("UNLOCK PORTS", "v_unlock_all_ports"),
            LIGHTS,
            LIGHT_AMP,
            Control::key("TURRET 1", "v_enter_remote_turret_1"),
            Control::key("TURRET 2", "v_enter_remote_turret_2"),
            Control::key("TURRET 3", "v_enter_remote_turret_3"),
            EXIT_SEAT,
        ],
    },
    Group {
        name: "MODES",
        controls: &[
            FLIGHT_MODE,
            GUNS,
            SCAN_MODE,
            MINING_MODE,
            SALVAGE_MODE,
            QUANTUM_MODE,
            REFUEL_MODE,
            JUMP,
        ],
    },
    Group {
        name: "SCAN",
        controls: &[
            SCAN,
            FOCUS_LESS,
            FOCUS_MORE,
            PING,
            Control::key("HAIL TARGET", "v_target_hail"),
            STARMAP,
        ],
    },
];

/// The groups it has only at that work.
pub static MINING: Group = Group {
    name: "MINING",
    controls: &[
        LASER_TYPE,
        MODULE_1,
        MODULE_2,
        MODULE_3,
        Control::key("MODIFIER", "v_mining_use_permanent_modifier"),
        JETTISON,
    ],
};
pub static SALVAGE: Group = Group {
    name: "SALVAGE",
    controls: &[
        ALL_HEADS,
        LEFT_HEAD,
        RIGHT_HEAD,
        FRACTURE,
        DISINTEGRATE,
        Control::key("SPACING −", "v_salvage_decrease_beam_spacing"),
        Control::key("SPACING +", "v_salvage_increase_beam_spacing"),
        Control::key("SPACING AXIS", "v_salvage_toggle_beam_spacing_axis"),
        MODIFIERS,
        Control::key("GIMBAL", "v_salvage_toggle_gimbal_mode"),
    ],
};

/// The groups of the wheel for what the player is doing.
pub fn groups(situation: Situation) -> Vec<&'static Group> {
    let mut groups: Vec<_> = GROUPS.iter().collect();
    match situation {
        Situation::Mining => groups.push(&MINING),
        Situation::Salvage => groups.push(&SALVAGE),
        _ => {}
    }
    groups
}

/// The group the wheel opens at.
pub fn first(situation: Situation) -> &'static str {
    match situation {
        Situation::Ground | Situation::Landing => "LANDING",
        Situation::Combat | Situation::Turret => "WEAPONS",
        Situation::Crew | Situation::OnFoot => "CABIN",
        Situation::Quantum => "MODES",
        Situation::Scanning => "SCAN",
        Situation::Mining => MINING.name,
        Situation::Salvage => SALVAGE.name,
        Situation::Flight | Situation::Menu => "FLIGHT",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Situation; 12] = [
        Situation::Menu,
        Situation::OnFoot,
        Situation::Crew,
        Situation::Turret,
        Situation::Mining,
        Situation::Salvage,
        Situation::Quantum,
        Situation::Ground,
        Situation::Landing,
        Situation::Combat,
        Situation::Scanning,
        Situation::Flight,
    ];

    #[test]
    fn the_wheel_opens_at_a_group_it_has() {
        for situation in ALL {
            let first = first(situation);
            assert!(groups(situation).iter().any(|g| g.name == first), "{situation:?}");
        }
    }

    /// The buttons under the page are a choice of what the wheel has.
    #[test]
    fn the_wheel_has_every_control_of_the_ship() {
        for situation in ALL {
            let deck = crate::deck::of(crate::pages::Page::Ship, situation).expect("buttons");
            for control in deck.controls {
                assert!(
                    groups(situation).iter().any(|g| g.controls.contains(control)),
                    "{} in {situation:?}",
                    control.name
                );
            }
        }
    }

    #[test]
    fn no_control_is_on_the_wheel_twice() {
        let mut names: Vec<_> = GROUPS
            .iter()
            .chain([&MINING, &SALVAGE])
            .flat_map(|g| g.controls)
            .map(|c| c.name)
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}

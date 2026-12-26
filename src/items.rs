//! Names for the hand-held items in the game's log, which gives only their class, such as
//! `behr_rifle_ballistic_01`. The names are the game's own, checked on 2026-12-26 in the item
//! files of github.com/StarCitizenWiki/scunpacked-data.

/// By class. A variant's class adds to it, as in `behr_rifle_ballistic_01_black01`.
const NAMES: &[(&str, &str)] = &[
    ("behr_rifle_ballistic_01", "P4-AR Rifle"),
    ("behr_rifle_ballistic_03", "CQ7 Rifle"),
    ("behr_smg_ballistic_01", "P8-SC SMG"),
    ("behr_shotgun_ballistic_01", "BR-2 Shotgun"),
    ("behr_pistol_ballistic_01", "S-38 Pistol"),
    ("behr_lmg_ballistic_01", "FS-9 LMG"),
    ("behr_sniper_ballistic_01", "P6-LR Sniper Rifle"),
    ("behr_glauncher_ballistic_01", "GP-33 MOD Grenade Launcher"),
    ("gmni_rifle_ballistic_01", "S71 Rifle"),
    ("gmni_smg_ballistic_01", "C54 SMG"),
    ("gmni_shotgun_ballistic_01", "R97 Shotgun"),
    ("gmni_sniper_ballistic_01", "A03 Sniper Rifle"),
    ("gmni_pistol_ballistic_01", "LH86 Pistol"),
    ("gmni_lmg_ballistic_01", "F55 LMG"),
    ("klwe_rifle_energy_01", "Gallant Rifle"),
    ("klwe_smg_energy_01", "Lumin V SMG"),
    ("klwe_sniper_energy_01", "Arrowhead Sniper Rifle"),
    ("klwe_pistol_energy_01", "Arclight Pistol"),
    ("klwe_lmg_energy_01", "Demeco LMG"),
    ("ksar_rifle_energy_01", "Karna Rifle"),
    ("ksar_smg_energy_01", "Custodian SMG"),
    ("ksar_shotgun_energy_01", "Devastator Shotgun"),
    ("ksar_shotgun_ballistic_01", "Ravager-212 Twin Shotgun"),
    ("ksar_sniper_ballistic_01", "Scalpel Sniper Rifle"),
    ("ksar_pistol_ballistic_01", "Coda Pistol"),
    ("volt_rifle_energy_01", "Parallax Energy Assault Rifle"),
    ("volt_smg_energy_01", "Quartz Energy SMG"),
    ("volt_pistol_energy_01", "Pulse Laser Pistol"),
    ("volt_shotgun_energy_01", "Prism Laser Shotgun"),
    ("volt_sniper_energy_01", "Zenith Laser Sniper Rifle"),
    ("volt_lmg_energy_01", "Fresnel Energy LMG"),
    ("lbco_sniper_energy_01", "Atzkav Sniper Rifle"),
    ("lbco_pistol_energy_01", "Yubarev Pistol"),
    ("hdgw_pistol_ballistic_01", "Salvo Frag Pistol"),
    ("apar_special_ballistic_01", "Scourge Railgun"),
    ("apar_special_ballistic_02", "Animus Missile Launcher"),
    ("grin_multitool_01", "Pyro RYT Multi-Tool"),
    ("grin_tractor_01", "MaxLift Tractor Beam"),
    ("grin_salvage_repair_01", "Cambio SRT"),
    ("crlf_medgun_01", "ParaMed Medical Device"),
    ("crlf_consumable_healing_01", "MedPen (Hemozal)"),
    ("kegr_fire_extinguisher_01", "APX Fire Extinguisher"),
];

/// Words in the class of a weapon or tool, for those without a name above.
const KINDS: &[(&str, &str)] = &[
    ("rifle", "Rifle"),
    ("smg", "SMG"),
    ("shotgun", "Shotgun"),
    ("sniper", "Sniper Rifle"),
    ("pistol", "Pistol"),
    ("lmg", "LMG"),
    ("glauncher", "Grenade Launcher"),
    ("special", "Heavy Weapon"),
    ("melee", "Knife"),
    ("knife", "Knife"),
    ("grenade", "Grenade"),
    ("multitool", "Multi-Tool"),
    ("tractor", "Tractor Beam"),
    ("salvage", "Salvage Tool"),
    ("medgun", "Medical Device"),
    ("extinguisher", "Fire Extinguisher"),
];

fn known(class: &str) -> Option<&'static str> {
    NAMES
        .iter()
        .find(|(known, _)| {
            class
                .strip_prefix(known)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
        })
        .map(|n| n.1)
}

fn kind(class: &str) -> Option<&'static str> {
    KINDS
        .iter()
        .find(|(word, _)| class.split('_').any(|part| part == *word))
        .map(|k| k.1)
}

/// Whether it is a weapon or a tool, which has a place on the player to go back to.
pub fn is_gear(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    known(&class).or_else(|| kind(&class)).is_some()
}

/// What to call it: its name, else what kind of thing it is, else its class in plain letters.
pub fn name(class: &str) -> String {
    let lower = class.to_ascii_lowercase();
    if let Some(name) = known(&lower).or_else(|| kind(&lower)) {
        return name.to_owned();
    }
    class.replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_and_its_variants_have_one_name() {
        assert_eq!(name("behr_rifle_ballistic_01"), "P4-AR Rifle");
        assert_eq!(name("behr_rifle_ballistic_01_black01"), "P4-AR Rifle");
        assert_eq!(name("grin_multitool_01_default"), "Pyro RYT Multi-Tool");
    }

    #[test]
    fn an_unknown_class_is_called_by_its_kind() {
        assert_eq!(name("behr_rifle_ballistic_012"), "Rifle", "not a variant of 01");
        assert_eq!(name("none_melee_01"), "Knife");
        assert_eq!(name("some_new_thing_01"), "some new thing 01");
        assert!(is_gear("behr_rifle_ballistic_02"));
        assert!(!is_gear("carryable_1h_box"));
    }
}

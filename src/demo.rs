//! A made-up three-minute flight, served through the SDK's mock server, to try the MFD without
//! the game: walk to the ship, power up, take off, boost, fight, quantum travel, land, walk off.
//! The places, ship and weapons are invented.

use std::f64::consts::TAU;

use sc_telemetry_proto::v1::{
    ActorContract, ActorCrewRole, ActorEnvironment, ActorFrame, ActorLocation, ActorLocomotionState,
    ActorOperatorMode, ActorState, ActorVitals, Availability, ContractDetails, ContractObjective,
    Countermeasures, EventsFrame, FrameHeader, GameDebugInfo, GameEvent, GameFrame, GameState, Gauge,
    LocationName, NetworkStats, QuantumTravelState, ServerPerformance, TelemetryStreamResponse,
    VehicleAnnunciator, VehicleComponentDeploymentState, VehicleDoorState, VehicleFlight,
    VehicleFlightInstruments, VehicleFlightSettings, VehicleFlightState, VehicleFrame, VehicleMasterMode,
    VehicleMasterModeState, VehiclePowerState, VehicleQuantumTravel, VehicleShields, VehicleState,
    VehicleThrusterBoost, VehicleType, VideoMemory, WeaponState, WeaponsFrame, WeaponsSettings,
    countermeasures::CountermeasureType, game_event::GameEventType, vehicle_annunciator::AnnunciatorState,
    vehicle_door_state::DoorLockState, vehicle_door_state::DoorOpenState,
};

use crate::cstone::Get;
use crate::gamelog::{Body, Part, Status};
use crate::scan::{Reader, Says};
use crate::stash::{Job, Stash};

/// Frames a second, as the game sends by default.
pub const HZ: f64 = 20.0;
/// The length of the flight, in seconds.
pub const LENGTH: f64 = 185.0;
/// The passphrase the demo server asks for.
pub const PASSPHRASE: &str = "demo-passphrase";

const START_UNIX_MS: i64 = 1_798_000_000_000;

// The timeline, in seconds.
const SIT: f64 = 8.0;
const LIFT: f64 = 16.0;
const SPACE: f64 = 62.0;
const FIGHT: (f64, f64) = (64.0, 95.0);
const HURT: f64 = 80.0;
const ALIGN: f64 = 98.0;
const JUMP: f64 = 106.0;
const ARRIVE: f64 = 130.0;
const REENTER: f64 = 142.0;
const TOUCH: f64 = 170.0;
const STAND: f64 = 175.0;

/// Every frame of the flight from `from` seconds on.
pub fn frames(from: f64) -> Vec<TelemetryStreamResponse> {
    let first = (from.clamp(0.0, LENGTH) * HZ) as u64;
    let last = (LENGTH * HZ) as u64;
    (first..=last)
        .map(|i| frame(i as f64 / HZ, i + 1, i == first))
        .collect()
}

/// The frame at `t` seconds into the flight, in the middle of a stream.
#[cfg(test)]
pub fn frame_at(t: f64, sequence: u64) -> TelemetryStreamResponse {
    frame(t, sequence, false)
}

/// The game sends each client the contract details in its first frame, so `opens_stream` adds them.
fn frame(t: f64, sequence: u64, opens_stream: bool) -> TelemetryStreamResponse {
    let seated = (SIT..STAND).contains(&t);
    TelemetryStreamResponse {
        header: Some(FrameHeader {
            sequence,
            game_time_unix_ms: START_UNIX_MS + (t * 1000.0) as i64,
        }),
        game: Some(game(t)),
        actor: Some(actor(t, seated, opens_stream)),
        vehicle: seated.then(|| VehicleFrame {
            state: Some(vehicle(t)),
        }),
        weapons: (seated && t >= 11.0).then(|| weapons(t)),
        events: events(t),
        ..TelemetryStreamResponse::default()
    }
}

fn game(t: f64) -> GameFrame {
    let wobble = (t * 1.7).sin() as f32;
    GameFrame {
        state: GameState::InGame as i32,
        menu_open: false,
        game_mode: "SC_Default".to_owned(),
        debug: Some(GameDebugInfo {
            fps: 61.0 + 3.0 * wobble,
            frame_time_ms: 16.4 - 0.8 * wobble,
            main_thread_ms: 11.2 + wobble,
            render_thread_ms: 9.1 - 0.5 * wobble,
            gpu_ms: Some(12.3 + 0.7 * wobble),
            vram: Some(VideoMemory {
                used_mb: 9_420,
                budget_mb: 15_800,
            }),
            network: Some(NetworkStats {
                ping_ms: 41.0 + 4.0 * (t * 0.6).sin() as f32,
                packet_loss_percent: 0.0,
                bits_per_second_in: 1_850_000,
                bits_per_second_out: 240_000,
            }),
            server: Some(ServerPerformance {
                fps: 28.0 + (t * 0.3).sin() as f32,
                min_frame_time_ms: 31.0,
                max_frame_time_ms: 44.0,
                hitch_count: 2,
            }),
            // The universe clock runs 930 years ahead.
            universe_time_unix_ms: START_UNIX_MS + 29_348_006_400_000 + (t * 1000.0) as i64,
            shard_id: Some("demo-shard-007".to_owned()),
            shard_name: Some("Demo Shard 007".to_owned()),
        }),
    }
}

fn place(id: &str, name: &str) -> LocationName {
    LocationName {
        id: id.to_owned(),
        display_name: name.to_owned(),
    }
}

fn location(t: f64) -> ActorLocation {
    let system = place("kestrel", "Kestrel System");
    let (hierarchy, jurisdiction, armistice) = if t < LIFT + 4.0 {
        let planet = place("kestrel_2", "Kestrel II");
        let city = place("harbor_city", "Harbor City");
        let port = place("harbor_spaceport", "Harbor Spaceport");
        (
            vec![system, planet, city, port],
            Some(place("kestrel_sec", "Kestrel Security")),
            true,
        )
    } else if t < ALIGN {
        (
            vec![system, place("kestrel_2", "Kestrel II")],
            Some(place("kestrel_sec", "Kestrel Security")),
            false,
        )
    } else if t < ARRIVE {
        (vec![system], None, false)
    } else if t < TOUCH - 6.0 {
        (
            vec![system, place("kestrel_3", "Kestrel III")],
            Some(place("frontier", "Frontier Authority")),
            false,
        )
    } else {
        let planet = place("kestrel_3", "Kestrel III");
        let outpost = place("dustfall", "Dustfall Outpost");
        (
            vec![system, planet, outpost],
            Some(place("frontier", "Frontier Authority")),
            t >= TOUCH,
        )
    };
    ActorLocation {
        hierarchy,
        jurisdiction,
        armistice_zone: armistice,
    }
}

fn contract(t: f64, opens_stream: bool) -> ActorContract {
    // The game sends the details once per revision to each client; here, in the first second of
    // each revision and in the first frame of a stream.
    let (revision, since, done, objective) = if t < ARRIVE + 5.0 {
        (1, 0.0, 1, "Fly the Agricium to Kestrel III")
    } else {
        (2, ARRIVE + 5.0, 2, "Land at Dustfall Outpost")
    };
    let details = (opens_stream || t - since < 1.0).then(|| ContractDetails {
        // One of the game's own, so that the MISSIONS page has something to say of it.
        contract_id: "6071e7e0-2413-45d4-bc66-43e871ab7376".to_owned(),
        title: "Lrg. Purchase Order: Ship Mined Ore".to_owned(),
        giver_name: "Shubin Interstellar".to_owned(),
        current_objective: Some(ContractObjective {
            text: objective.to_owned(),
        }),
        objectives_completed: done,
        objectives_total: 3,
        ends_at_unix_ms: Some(START_UNIX_MS + 25 * 60 * 1000),
    });
    ActorContract { revision, details }
}

fn actor(t: f64, seated: bool, opens_stream: bool) -> ActorFrame {
    let fighting = (FIGHT.0..FIGHT.1).contains(&t);
    let operator = if !seated {
        None
    } else if fighting {
        Some(ActorOperatorMode::Combat)
    } else if (ALIGN - 3.0..ARRIVE + 4.0).contains(&t) {
        Some(ActorOperatorMode::QuantumNavigation)
    } else if t < 10.0 {
        Some(ActorOperatorMode::Inactive)
    } else {
        Some(ActorOperatorMode::Flight)
    };
    let in_space = (SPACE..REENTER).contains(&t);
    ActorFrame {
        vitals: Some(ActorVitals {
            // The hit at 80 s leaves injuries, which lower the most health there can be.
            health: Some(Gauge {
                current: if t > HURT { 64.0 } else { 100.0 },
                max: if t > HURT { 90.0 } else { 100.0 },
            }),
            oxygen: Some(Gauge {
                current: 0.98,
                max: 1.0,
            }),
            hunger: Some(Gauge {
                current: 81.0 - (t / 60.0) as f32,
                max: 100.0,
            }),
            thirst: Some(Gauge {
                current: 64.0 - (t / 40.0) as f32,
                max: 100.0,
            }),
            body_temperature: Some(Gauge {
                current: 36.9,
                max: 100.0,
            }),
            heart_rate: if fighting {
                112.0 + 6.0 * (t * 2.0).sin() as f32
            } else {
                74.0
            },
            gravity: if in_space { 0.0 } else { 1.0 },
            pressure: 1.0,
            intoxication_level: 0,
        }),
        state: Some(ActorState {
            locomotion: if seated {
                ActorLocomotionState::Seated
            } else {
                ActorLocomotionState::OnFoot
            } as i32,
            crew_role: if seated { ActorCrewRole::Pilot as i32 } else { 0 },
            seat_name: if seated {
                "Pilot seat".to_owned()
            } else {
                String::new()
            },
            uec_balance: 125_400,
            operator_mode: operator.map(|m| m as i32),
            location: Some(location(t)),
            tracked_contract: Some(contract(t, opens_stream)),
            crime_stat: 0,
            player_name: "DemoPilot".to_owned(),
        }),
        environment: Some(ActorEnvironment {
            external_temperature: if in_space {
                -220.0
            } else if t < SPACE {
                24.0
            } else {
                41.0
            },
            ambient_radiation_rate: 0.02,
            breathable_atmosphere: !in_space,
        }),
    }
}

/// What a program that reads the scan number would say in the demo.
pub fn says() -> Says {
    Says {
        reader: Reader::Reads(3170, "SC Mining Overlay".to_owned()),
        ..Says::default()
    }
}

/// A player's list for the demo, which keeps and changes no real one. `now` is in Unix
/// milliseconds.
pub fn stash(now: i64) -> Stash {
    const MINUTE: i64 = 60_000;
    let mut stash = Stash::default();
    stash.set_miner("PROSPECTOR");
    stash.toggle_target("Quantainium");
    for blueprint in ["Helix I Mining Laser", "NDB-30 Repeater", "OptiMax"] {
        stash.toggle_hunt(blueprint);
    }
    let received = [
        "NDB-30 Repeater",
        "OptiMax",
        "Sabir",
        "Arclight Pistol",
        "Venture Arms",
        "Venture Legs",
        "Hofstede-S1 Mining Laser",
        "Impact I Mining Laser",
        "Arbor MH1 Mining Laser",
        "Umbra",
        "Veil",
        "Havoc Scattergun",
        "M3A Cannon",
        "M4A Cannon",
        "Karna Rifle",
        "Gallant Rifle",
        "Lynx Core",
        "Lynx Arms",
    ];
    stash.hear("DEMO", &received.map(str::to_owned), &[]);
    for (material, amount) in [
        ("Iron", 0.36),
        ("Copper", 0.21),
        ("Titanium", 1.16),
        ("Gold", 0.4),
        ("Recycled Material Composite", 0.1),
    ] {
        stash.store(material, amount);
    }
    for (ore, amount) in [("Quantainium", 6.2), ("Titanium", 3.4), ("Aluminum", 1.8)] {
        stash.set_hold(ore, amount);
    }
    let job = |ores: &[(&str, f64)], began: i64, takes: i64| Job {
        ores: ores
            .iter()
            .map(|(ore, amount)| ((*ore).to_owned(), *amount))
            .collect(),
        from: now - began * MINUTE,
        until: now + (takes - began) * MINUTE,
    };
    stash.add_job(job(&[("Stileron", 11.0), ("Gold", 3.4)], 95, 80));
    stash.add_job(job(&[("Quantainium", 18.5)], 40, 142));
    stash
}

/// What the SHOPS page asks in the demo, in place of the real site, which hears nothing of it. The
/// prices are invented.
pub fn site() -> Get {
    const MEDPEN: &str = "7d50411f-088c-4c99-b85a-a6eaf95504c3";
    const ITEMS: [(&str, &str, bool); 16] = [
        (MEDPEN, "MedPen (Hemozal)", true),
        ("26838ca7-418a-47d2-8429-7339ebbb8993", "Omnisky III Cannon", true),
        ("1893e596-acaf-49bc-b367-e43e99c2925f", "Omnisky VI Cannon", true),
        ("95c85f25-ccd9-402e-b02a-522f5a97a654", "Omnisky IX Cannon", true),
        ("cf57c4df-0fed-40bb-9771-10fc7853d8f9", "Omnisky XII Cannon", true),
        ("c778d7c0-116a-4597-a32e-2bbf7f6b7c17", "Omnisky XV Cannon", true),
        (
            "1901415b-cfbd-49fb-82f8-42eff2c11f01",
            "Omnisky XVIII Cannon",
            true,
        ),
        ("02d4cd2e-fa98-4086-aee1-6b2dfce8ea27", "P4-AR Rifle", true),
        (
            "1f8845fb-22de-4c73-b6e6-ed1d1b066808",
            "P4-AR Magazine (40 cap)",
            true,
        ),
        (
            "992e922f-8c21-41dd-b1b6-c2753c74c97b",
            "P4-AR \"Warhawk\" Rifle",
            true,
        ),
        (
            "9aded579-9c99-4c61-8f70-d0f5c1b177c8",
            "P4-AR \"Blacklist\" Rifle",
            false,
        ),
        (
            "d1ee5dad-55aa-4442-8527-99abd7a73ef6",
            "P4-AR \"Fortuna\" Rifle",
            false,
        ),
        (
            "81e1a10a-c7bd-401f-92e1-284115dcd6e1",
            "Helix I Mining Laser",
            true,
        ),
        ("94807046-b89e-422d-8bbc-f914b1cbc08d", "Mirage", false),
        ("0baaf20a-460e-4668-84f2-d09f9d31b492", "FR-66", true),
        ("2f9fad1d-f591-4e69-ae64-af5ba0a883f7", "NDB-30 Repeater", true),
    ];
    // A place, whether it has all or only what heals, and what it asks more than the cheapest.
    const PLACES: [(&str, bool, u64); 14] = [
        ("Nyx - Levski - Sublevel 01 - Mercy hospital - Pharmacy", false, 5),
        (
            "Nyx - Levski - Sublevel 02 - Grand Barter Market - Conscientious objects",
            true,
            12,
        ),
        (
            "Nyx > Pyro Jump Point - Pyro Gateway - Galleria - Ship Weapons",
            true,
            4,
        ),
        ("Pyro - Bloom - Orbituary - Clinic - medical_shop", false, 9),
        ("Pyro - PYR2-L4 - Checkmate - Shops - Guns", true, 9),
        (
            "Pyro - Terminus - Ruin Station - Marketplace - shop_terminal",
            true,
            7,
        ),
        (
            "Stanton - ArcCorp - Area18 - Plaza - IO-North tower - Centermass",
            true,
            4,
        ),
        (
            "Stanton - ArcCorp - Area18 - Plaza - Medical Unit - Pharmacy",
            false,
            2,
        ),
        ("Stanton - CRU-L5 - Galleria - Ship Weapons", true, 0),
        ("Stanton - CRU-L1 - Galleria - Pharmacy", false, 0),
        (
            "Stanton - Crusader - Orison - Providence Industrial Platform - Cousin Crows",
            true,
            0,
        ),
        ("Stanton - HUR-L3 - Galleria - Ship Weapons", true, 0),
        (
            "Stanton - Hurston - Lorville - Workers District - Tammany And Sons",
            true,
            3,
        ),
        (
            "Stanton - microTech - New Babbage - The Commons - Plaza - Centermass",
            true,
            4,
        ),
    ];
    std::sync::Arc::new(|path| {
        let Some(id) = path.strip_prefix("/Search/") else {
            let items =
                ITEMS.map(|(id, name, sold)| serde_json::json!({"id": id, "name": name, "Sold": sold}));
            return Ok(serde_json::Value::from(items.to_vec()).to_string());
        };
        let i = ITEMS.iter().position(|item| item.0 == id).unwrap_or_default() as u64;
        let base = if id == MEDPEN { 200 } else { 900 * (i * i + 3) };
        let rows = PLACES.iter().filter(|p| p.1 || id == MEDPEN).map(|(place, _, more)| {
            let price = base + base * more / 100;
            let place = place.replace('&', "&amp;").replace('>', "&gt;");
            let month = 1 + (i + more) % 12;
            format!(
                "<tr><td><a href=\"/Location1/{place}\">{place}</a></td><td>{price}</td><td>2956-{month:02}-04</td></tr>"
            )
        });
        Ok(rows.collect())
    })
}

/// What the game's log would say in the demo, which never reads a real one.
pub fn log(frame: &TelemetryStreamResponse) -> Status {
    let ms = frame
        .header
        .as_ref()
        .map_or(START_UNIX_MS, |h| h.game_time_unix_ms);
    let t = (ms - START_UNIX_MS) as f64 / 1000.0;
    let mut body = Body::default();
    let gear = [
        ("behr_rifle_ballistic_01", "wep_stocked_2"),
        ("behr_shotgun_ballistic_01", "wep_stocked_3"),
        ("klwe_pistol_energy_01", "wep_sidearm"),
        ("grin_multitool_01", "utility_attach_1"),
        ("crlf_medgun_01", "gadget_attach_1"),
    ];
    for (id, (class, port)) in gear.into_iter().enumerate() {
        body.receive(class, &id.to_string(), port, 0);
    }
    if !(SIT - 3.0..STAND + 2.0).contains(&t) {
        body.receive(gear[0].0, "0", "weapon_attach_hand_right", 1);
    }
    if t > HURT {
        body.injure(Part::LeftArm, 1);
        body.injure(Part::Torso, 2);
        body.injure(Part::RightLeg, 3);
    }
    Status {
        body,
        channel: Some("DEMO".to_owned()),
        ..Status::default()
    }
}

fn events(t: f64) -> Option<EventsFrame> {
    let step = 1.0 / HZ;
    let happened = |at: f64| t >= at && t - step < at;
    let mut events = Vec::new();
    if t < step {
        events.push(GameEventType::ActorSpawn);
    }
    if happened(SIT) {
        events.push(GameEventType::ActorEnterSeat);
    }
    if happened(STAND) {
        events.push(GameEventType::ActorLeaveSeat);
    }
    (!events.is_empty()).then(|| EventsFrame {
        events: events
            .into_iter()
            .map(|e| GameEvent { r#type: e as i32 })
            .collect(),
    })
}

/// 0 before `a`, 1 after `b`, smooth in between.
fn ramp(t: f64, a: f64, b: f64) -> f64 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn altitude(t: f64) -> f64 {
    if t < REENTER {
        1_800.0 * ramp(t, LIFT, 45.0) + 10_200.0 * ramp(t, 45.0, SPACE)
    } else {
        15_000.0 * (1.0 - ramp(t, REENTER, TOUCH))
    }
}

fn speed(t: f64) -> f64 {
    if t < ALIGN {
        180.0 * ramp(t, LIFT, 30.0) + 220.0 * ramp(t, 30.0, 33.0) - 180.0 * ramp(t, 40.0, 46.0)
            + 60.0 * ramp(t, FIGHT.0, FIGHT.0 + 4.0) * (1.0 + (t * 0.8).sin())
            - 220.0 * ramp(t, FIGHT.1, ALIGN)
    } else if t < ARRIVE {
        0.0
    } else {
        320.0 * ramp(t, ARRIVE + 2.0, REENTER) * (1.0 - ramp(t, 155.0, TOUCH))
    }
}

fn deployment(t: f64, retract: (f64, f64), deploy: (f64, f64)) -> VehicleComponentDeploymentState {
    use VehicleComponentDeploymentState as D;
    if t < retract.0 || t >= deploy.1 {
        D::Deployed
    } else if t < retract.1 {
        D::Retracting
    } else if t < deploy.0 {
        D::Retracted
    } else {
        D::Deploying
    }
}

fn on(enabled: bool, active: bool) -> Option<Availability> {
    Some(Availability { enabled, active })
}

fn vehicle(t: f64) -> VehicleState {
    let powered = (9.0..TOUCH + 2.0).contains(&t);
    let engines = (10.0..TOUCH + 2.0).contains(&t);
    let in_space = (SPACE..REENTER).contains(&t);
    let alt = altitude(t);
    let dt = 0.25;
    let vsi = (altitude(t + dt) - altitude(t - dt)) / (2.0 * dt);
    let boosting = (30.0..40.0).contains(&t) || (86.0..89.0).contains(&t);
    let reserves = 1.0 - 0.85 * ramp(t, 30.0, 40.0) + 0.85 * ramp(t, 41.0, 60.0) - 0.3 * ramp(t, 86.0, 89.0)
        + 0.3 * ramp(t, 90.0, 100.0);
    let g = if boosting {
        3.6 + 0.4 * (t * 3.0).sin()
    } else {
        1.0 + 0.6 * ramp(t, LIFT, 20.0) * (t * 0.7).sin().abs()
    };
    let fighting = (FIGHT.0..FIGHT.1).contains(&t);
    let hit = ramp(t, 70.0, 80.0);
    let shield_drop =
        |face: f64| (1.0 - face * hit + 0.9 * face * ramp(t, 88.0, 120.0)).clamp(0.0, 1.0) as f32;
    let flash = |from: f64, to: f64, state: AnnunciatorState| {
        if (from..to).contains(&t) {
            state
        } else {
            AnnunciatorState::Nominal
        }
    };
    let ann = |state: AnnunciatorState| (if powered { state } else { AnnunciatorState::Off }) as i32;
    let qt_state = if t < 11.0 {
        QuantumTravelState::Off
    } else if t < ALIGN {
        QuantumTravelState::Idle
    } else if t < JUMP {
        QuantumTravelState::Aligning
    } else if t < ARRIVE {
        QuantumTravelState::Traveling
    } else if t < ARRIVE + 8.0 {
        QuantumTravelState::Cooldown
    } else {
        QuantumTravelState::Idle
    };
    let travelling = qt_state == QuantumTravelState::Traveling;
    let left = 1.0 - ramp(t, JUMP, ARRIVE);
    VehicleState {
        name: "Demo Starfarer Mk II".to_owned(),
        class_name: "DEMO_Starfarer_MkII".to_owned(),
        manufacturer: "Demo Shipworks".to_owned(),
        r#type: VehicleType::Spaceship as i32,
        lights_enabled: powered && !in_space,
        doors: Some(VehicleDoorState {
            open_state: if !(11.0..=TOUCH + 1.0).contains(&t) {
                DoorOpenState::Opened
            } else {
                DoorOpenState::Closed
            } as i32,
            lock_state: if (12.0..TOUCH).contains(&t) {
                DoorLockState::Locked
            } else {
                DoorLockState::Unlocked
            } as i32,
        }),
        annunciators: Some(VehicleAnnunciator {
            pwr: ann(AnnunciatorState::Nominal),
            wpn: ann(flash(76.0, 84.0, AnnunciatorState::MinorOn)),
            thr: ann(AnnunciatorState::Nominal),
            shld: ann(flash(72.0, 92.0, AnnunciatorState::MinorFlashing)),
            cool: ann(flash(36.0, 42.0, AnnunciatorState::MinorOn)),
            qdrv: ann(flash(ARRIVE, ARRIVE + 8.0, AnnunciatorState::MinorOn)),
            radr: ann(AnnunciatorState::Nominal),
            prox: ann(flash(TOUCH - 5.0, TOUCH, AnnunciatorState::MinorFlashing)),
            hit: ann(flash(70.0, 80.0, AnnunciatorState::MajorFlashing)),
            misl: ann(flash(76.0, 80.0, AnnunciatorState::MajorFlashing)),
        }),
        flight: Some(VehicleFlight {
            state: Some(VehicleFlightState {
                is_landed: !(LIFT..TOUCH).contains(&t),
                gear: Some(deployment(t, (LIFT - 1.0, LIFT + 1.0), (TOUCH - 7.0, TOUCH - 5.0)) as i32),
                vtol: Some(deployment(t, (LIFT + 4.0, LIFT + 6.0), (TOUCH - 12.0, TOUCH - 10.0)) as i32),
                transformation: None,
            }),
            settings: Some(VehicleFlightSettings {
                ifcs_coupled: on(true, true),
                ifcs_esp: on(true, fighting),
                ifcs_gravity_compensation: on(true, true),
                ifcs_g_safe: on(true, !boosting),
                ifcs_cruise_mode: on(true, (46.0..58.0).contains(&t)),
                ifcs_spacebreak_enables_boost: false,
                ifcs_speed_limiter: on(true, !fighting),
                ifcs_proximity_assist: on(true, !in_space),
                ifcs_proximity_assist_landing: on(true, true),
                ifcs_stability: on(true, true),
                ifcs_core: on(true, engines),
                ifcs_wind_compensation: on(true, !in_space),
                ifcs_command_behaviour: on(true, true),
                advanced_hud_enabled_scm: true,
                advanced_hud_enabled_nav: true,
                advanced_hud_labels: true,
                course_prediction: false,
                ifcs_g_safe_disabled_by_boost: true,
                flight_light_amplification: false,
            }),
            instruments: Some(VehicleFlightInstruments {
                speed: speed(t).max(0.0) as f32,
                hydrogen_fuel: if engines {
                    (0.96 - 0.25 * ramp(t, LIFT, LENGTH)) as f32
                } else {
                    0.0
                },
                quantum_fuel: Some((1.0 - 0.38 * ramp(t, JUMP, ARRIVE)) as f32),
                g_meter: Some(Gauge {
                    current: g as f32,
                    max: if t > 30.0 { 4.0 } else { g.max(1.6) as f32 },
                }),
                boost: Some(VehicleThrusterBoost {
                    engaged: boosting,
                    output: if boosting { 0.9 } else { 0.0 },
                    reserves: reserves.clamp(0.0, 1.0) as f32,
                    critical: reserves < 0.2,
                }),
                altitude: (!in_space).then_some(alt as f32),
                radar_altitude: if in_space { 0.0 } else { (alt * 0.97) as f32 },
                vertical_speed_indicator: if in_space { 0.0 } else { vsi as f32 },
                atmospheric_density: if in_space {
                    0.0
                } else {
                    (1.2 * (-alt / 8_000.0).exp()) as f32
                },
                heading: (80.0 + 50.0 * (TAU * t / 90.0).sin()).rem_euclid(360.0) as f32,
            }),
        }),
        power: Some(VehiclePowerState {
            powerplants: powered,
            engines,
            weapons: powered && t >= 11.0,
            coolers: powered,
            life_support: powered,
            gravity_generators: powered,
            sensors: powered,
            shield_generators: powered && t >= 11.0,
            shield_emitters: powered && t >= 11.0,
        }),
        shields: Some(VehicleShields {
            level: if powered && t >= 11.0 {
                (1.0 - 0.45 * hit + 0.4 * ramp(t, 88.0, 120.0)) as f32
            } else {
                0.0
            },
            faces: if powered && t >= 11.0 {
                vec![
                    shield_drop(0.7),
                    shield_drop(0.2),
                    shield_drop(0.5),
                    shield_drop(0.1),
                ]
            } else {
                vec![0.0; 4]
            },
        }),
        health: Some((1.0 - 0.14 * ramp(t, 74.0, 80.0)) as f32),
        master_mode: Some(VehicleMasterModeState {
            mode: if (SPACE..FIGHT.1).contains(&t) {
                VehicleMasterMode::Scm
            } else {
                VehicleMasterMode::Navigation
            } as i32,
            spooled: !((SPACE..SPACE + 2.0).contains(&t) || (FIGHT.1..FIGHT.1 + 2.0).contains(&t)),
        }),
        quantum_travel: Some(VehicleQuantumTravel {
            state: qt_state as i32,
            spool_ratio: ramp(t, ALIGN, ALIGN + 4.0) as f32,
            calibration_ratio: ramp(t, ALIGN + 2.0, JUMP) as f32,
            destination: (ALIGN..ARRIVE)
                .contains(&t)
                .then(|| place("kestrel_3", "Kestrel III")),
            eta_seconds: travelling.then_some((ARRIVE - t) as f32),
            remaining_distance_m: travelling.then_some(3.4e9 * left),
        }),
    }
}

fn weapons(t: f64) -> WeaponsFrame {
    let scm = (SPACE..FIGHT.1).contains(&t);
    let gun = |name: &str, ready: bool| WeaponState {
        name: name.to_owned(),
        is_powered: true,
        ready_to_fire: ready,
        contained_in_preset: true,
    };
    let overheated = (82.0..86.0).contains(&t);
    let decoys = 24 - (4.0 * ramp(t, 76.0, 80.0)).round() as u32;
    WeaponsFrame {
        settings: Some(WeaponsSettings {
            fallback_convergence_distance: true,
            magnified_ui: false,
            precision_lines: true,
            staggered_fire: false,
            use_lag_pips: true,
            use_single_pips: false,
            use_fading_pips: true,
            gimbals_locked: false,
        }),
        preset_index: 0,
        preset_name: "All Weapons".to_owned(),
        weapons: vec![
            gun("Demo Laser Repeater S3", scm),
            gun("Demo Laser Repeater S3", scm),
            gun("Demo Mass Driver S2", scm && !overheated),
            gun("Demo Mass Driver S2", scm && !overheated),
        ],
        countermeasures: vec![
            Countermeasures {
                r#type: CountermeasureType::Decoy as i32,
                amount: decoys,
            },
            Countermeasures {
                r#type: CountermeasureType::Noise as i32,
                amount: 12,
            },
        ],
    }
}

/// The actions the demo game offers: real names and categories, from the game's own list
/// (docs/actions), and whether each is holdable.
pub const ACTIONS: &[(&str, &str, bool)] = &[
    ("v_lights", "lights_controller", false),
    ("v_lights_off", "lights_controller", false),
    ("v_lights_on", "lights_controller", false),
    ("mobiglas", "player", false),
    ("toggleEquipHelmet", "player", false),
    ("toggle_flashlight", "player", false),
    ("v_starmap", "player", false),
    ("visor_wipe", "player", false),
    ("pc_pit_inventory", "player_choice", false),
    ("emote_agree", "player_emotes", false),
    ("emote_angry", "player_emotes", false),
    ("emote_atease", "player_emotes", false),
    ("emote_attention", "player_emotes", false),
    ("emote_blah", "player_emotes", false),
    ("emote_bored", "player_emotes", false),
    ("emote_bow", "player_emotes", false),
    ("emote_burp", "player_emotes", false),
    ("emote_cheer", "player_emotes", false),
    ("emote_chicken", "player_emotes", false),
    ("emote_clap", "player_emotes", false),
    ("emote_come", "player_emotes", false),
    ("emote_cry", "player_emotes", false),
    ("emote_dance", "player_emotes", false),
    ("emote_disagree", "player_emotes", false),
    ("emote_failure", "player_emotes", false),
    ("emote_flex", "player_emotes", false),
    ("emote_flirt", "player_emotes", false),
    ("emote_gasp", "player_emotes", false),
    ("emote_gloat", "player_emotes", false),
    ("emote_greet", "player_emotes", false),
    ("emote_laugh", "player_emotes", false),
    ("emote_launch", "player_emotes", false),
    ("emote_point", "player_emotes", false),
    ("emote_rude", "player_emotes", false),
    ("emote_salute", "player_emotes", false),
    ("emote_sit", "player_emotes", false),
    ("emote_sleep", "player_emotes", false),
    ("emote_smell", "player_emotes", false),
    ("emote_taunt", "player_emotes", false),
    ("emote_threaten", "player_emotes", false),
    ("emote_wait", "player_emotes", false),
    ("emote_wave", "player_emotes", false),
    ("emote_whistle", "player_emotes", false),
    ("v_close_all_doors", "seat_general", false),
    ("v_emergency_exit", "seat_general", false),
    ("v_enter_remote_turret_1", "seat_general", false),
    ("v_enter_remote_turret_2", "seat_general", false),
    ("v_enter_remote_turret_3", "seat_general", false),
    ("v_light_amplification_off", "seat_general", false),
    ("v_light_amplification_on", "seat_general", false),
    ("v_lock_all_doors", "seat_general", false),
    ("v_lock_all_ports", "seat_general", false),
    ("v_open_all_doors", "seat_general", false),
    ("v_set_flight_mode", "seat_general", false),
    ("v_set_guns_mode", "seat_general", false),
    ("v_set_mining_mode", "seat_general", false),
    ("v_set_quantum_mode", "seat_general", false),
    ("v_set_refuel_mode", "seat_general", false),
    ("v_set_salvage_mode", "seat_general", false),
    ("v_set_scan_mode", "seat_general", false),
    ("v_toggle_all_doors", "seat_general", false),
    ("v_unlock_all_doors", "seat_general", false),
    ("v_unlock_all_ports", "seat_general", false),
    ("v_toggle_docking_request", "spaceship_docking", false),
    ("v_flightready", "spaceship_general", false),
    ("v_jettison_volatile_cargo", "spaceship_mining", false),
    ("v_mining_use_consumable1", "spaceship_mining", false),
    ("v_mining_use_consumable2", "spaceship_mining", false),
    ("v_mining_use_consumable3", "spaceship_mining", false),
    ("v_mining_use_permanent_modifier", "spaceship_mining", false),
    ("v_toggle_mining_laser_type", "spaceship_mining", false),
    ("v_atc_loading_area_request", "spaceship_movement", false),
    ("v_atc_request", "spaceship_movement", false),
    ("v_deploy_landing_system", "spaceship_movement", false),
    ("v_flight_advanced_hud_off", "spaceship_movement", false),
    ("v_flight_advanced_hud_on", "spaceship_movement", false),
    ("v_ifcs_command_off", "spaceship_movement", false),
    ("v_ifcs_command_on", "spaceship_movement", false),
    ("v_ifcs_core_off", "spaceship_movement", false),
    ("v_ifcs_core_on", "spaceship_movement", false),
    ("v_ifcs_gravity_compensation_off", "spaceship_movement", false),
    ("v_ifcs_gravity_compensation_on", "spaceship_movement", false),
    ("v_ifcs_gsafe_off", "spaceship_movement", false),
    ("v_ifcs_gsafe_on", "spaceship_movement", false),
    ("v_ifcs_proximity_assist_off", "spaceship_movement", false),
    ("v_ifcs_proximity_assist_on", "spaceship_movement", false),
    ("v_ifcs_reset_gmeter_max", "spaceship_movement", false),
    ("v_ifcs_speed_limiter_down", "spaceship_movement", true),
    ("v_ifcs_speed_limiter_off", "spaceship_movement", false),
    ("v_ifcs_speed_limiter_on", "spaceship_movement", false),
    ("v_ifcs_speed_limiter_up", "spaceship_movement", true),
    ("v_ifcs_stability_off", "spaceship_movement", false),
    ("v_ifcs_stability_on", "spaceship_movement", false),
    ("v_ifcs_throttle_swap_mode", "spaceship_movement", false),
    ("v_ifcs_toggle_esp", "spaceship_movement", false),
    ("v_ifcs_vector_decoupling_off", "spaceship_movement", false),
    ("v_ifcs_vector_decoupling_on", "spaceship_movement", false),
    ("v_ifcs_wind_compensation_off", "spaceship_movement", false),
    ("v_ifcs_wind_compensation_on", "spaceship_movement", false),
    ("v_master_mode_set_nav", "spaceship_movement", false),
    ("v_master_mode_set_scm", "spaceship_movement", false),
    ("v_retract_landing_system", "spaceship_movement", false),
    ("v_toggle_landing_system", "spaceship_movement", false),
    ("v_transform_deploy", "spaceship_movement", false),
    ("v_transform_retract", "spaceship_movement", false),
    ("v_vtol_off", "spaceship_movement", false),
    ("v_vtol_on", "spaceship_movement", false),
    ("v_power_set_off", "spaceship_power", false),
    ("v_power_set_on", "spaceship_power", false),
    ("v_power_set_shields_off", "spaceship_power", false),
    ("v_power_set_shields_on", "spaceship_power", false),
    ("v_power_set_thrusters_off", "spaceship_power", false),
    ("v_power_set_thrusters_on", "spaceship_power", false),
    ("v_power_set_weapons_off", "spaceship_power", false),
    ("v_power_set_weapons_on", "spaceship_power", false),
    ("v_power_toggle", "spaceship_power", false),
    ("v_toggle_qdrive_engagement", "spaceship_quantum", false),
    ("v_invoke_ping", "spaceship_radar", true),
    ("v_salvage_cycle_modifiers_focused", "spaceship_salvage", false),
    ("v_salvage_decrease_beam_spacing", "spaceship_salvage", false),
    ("v_salvage_focus_all_heads", "spaceship_salvage", false),
    ("v_salvage_focus_disintegrate", "spaceship_salvage", false),
    ("v_salvage_focus_fracture", "spaceship_salvage", false),
    ("v_salvage_focus_left", "spaceship_salvage", false),
    ("v_salvage_focus_right", "spaceship_salvage", false),
    ("v_salvage_increase_beam_spacing", "spaceship_salvage", false),
    ("v_salvage_toggle_beam_spacing_axis", "spaceship_salvage", false),
    ("v_salvage_toggle_gimbal_mode", "spaceship_salvage", false),
    ("v_dec_scan_focus_level", "spaceship_scanning", false),
    ("v_inc_scan_focus_level", "spaceship_scanning", false),
    ("v_scanning_trigger_scan", "spaceship_scanning", true),
    ("v_target_hail", "spaceship_target_hailing", false),
    ("v_weapon_gimbals_state_set_locked", "spaceship_weapons", false),
    ("v_weapon_gimbals_state_set_unlocked", "spaceship_weapons", false),
    (
        "v_weapon_pip_combination_type_set_combined_weapon_group",
        "spaceship_weapons",
        false,
    ),
    (
        "v_weapon_pip_combination_type_set_single",
        "spaceship_weapons",
        false,
    ),
    ("v_weapon_pip_fade_off", "spaceship_weapons", false),
    ("v_weapon_pip_fade_on", "spaceship_weapons", false),
    ("v_weapon_pip_prec_line_off", "spaceship_weapons", false),
    ("v_weapon_pip_prec_line_on", "spaceship_weapons", false),
    ("v_weapon_pip_set_lag", "spaceship_weapons", false),
    ("v_weapon_pip_set_lead", "spaceship_weapons", false),
    ("v_weapon_staggered_fire_off", "spaceship_weapons", false),
    ("v_weapon_staggered_fire_on", "spaceship_weapons", false),
    ("v_weapon_ui_scale_off", "spaceship_weapons", false),
    ("v_weapon_ui_scale_on", "spaceship_weapons", false),
];

/// Whether the flight itself moves what an action does. Such a press lasts only a while in the
/// demo, or its flight would never land, fight or jump again.
pub fn flight_moves(action: &str) -> bool {
    const PARTS: [&str; 7] = [
        "_set_",
        "landing_system",
        "vtol",
        "doors",
        "transform",
        "lights",
        "ifcs_core",
    ];
    !action.contains("weapon_") && PARTS.iter().any(|part| action.contains(part))
}

/// What an action does to a frame. The demo's frames are made beforehand, so the buttons and
/// switches need this to move.
pub fn press(frame: &mut TelemetryStreamResponse, action: &str) {
    let operator = match action {
        "v_set_flight_mode" => Some(ActorOperatorMode::Flight),
        "v_set_guns_mode" => Some(ActorOperatorMode::Combat),
        "v_set_scan_mode" => Some(ActorOperatorMode::Scanning),
        "v_set_mining_mode" => Some(ActorOperatorMode::Mining),
        "v_set_salvage_mode" => Some(ActorOperatorMode::Salvage),
        "v_set_quantum_mode" => Some(ActorOperatorMode::QuantumNavigation),
        "v_set_refuel_mode" => Some(ActorOperatorMode::Refuel),
        _ => None,
    };
    if let Some(mode) = operator
        && let Some(actor) = frame.actor.as_mut().and_then(|a| a.state.as_mut())
        && actor.operator_mode.is_some()
    {
        actor.operator_mode = Some(mode as i32);
    }
    let vehicle = frame.vehicle.as_mut().and_then(|v| v.state.as_mut());
    let scm = |v: &VehicleState| {
        v.master_mode
            .as_ref()
            .is_some_and(|m| m.mode == VehicleMasterMode::Scm as i32)
    };
    if let Some(vehicle) = vehicle {
        let scm = scm(vehicle);
        match action {
            "v_lights_on" => vehicle.lights_enabled = true,
            "v_lights_off" => vehicle.lights_enabled = false,
            _ => {}
        }
        if let Some(doors) = &mut vehicle.doors {
            match action {
                "v_open_all_doors" => doors.open_state = DoorOpenState::Opened as i32,
                "v_close_all_doors" => doors.open_state = DoorOpenState::Closed as i32,
                "v_lock_all_doors" => doors.lock_state = DoorLockState::Locked as i32,
                "v_unlock_all_doors" => doors.lock_state = DoorLockState::Unlocked as i32,
                _ => {}
            }
        }
        if let Some(power) = &mut vehicle.power {
            match action {
                "v_power_set_on" => power.powerplants = true,
                "v_power_set_off" => power.powerplants = false,
                "v_power_set_thrusters_on" => power.engines = true,
                "v_power_set_thrusters_off" => power.engines = false,
                "v_power_set_weapons_on" => power.weapons = true,
                "v_power_set_weapons_off" => power.weapons = false,
                "v_power_set_shields_on" => power.shield_generators = true,
                "v_power_set_shields_off" => power.shield_generators = false,
                _ => {}
            }
        }
        if let Some(mode) = &mut vehicle.master_mode {
            match action {
                "v_master_mode_set_scm" => mode.mode = VehicleMasterMode::Scm as i32,
                "v_master_mode_set_nav" => mode.mode = VehicleMasterMode::Navigation as i32,
                _ => {}
            }
        }
        if let Some(state) = vehicle.flight.as_mut().and_then(|f| f.state.as_mut()) {
            use VehicleComponentDeploymentState::{Deployed, Retracted};
            let set = |part: &mut Option<i32>, to: VehicleComponentDeploymentState| {
                if part.is_some() {
                    *part = Some(to as i32);
                }
            };
            match action {
                "v_deploy_landing_system" => set(&mut state.gear, Deployed),
                "v_retract_landing_system" => set(&mut state.gear, Retracted),
                "v_vtol_on" => set(&mut state.vtol, Deployed),
                "v_vtol_off" => set(&mut state.vtol, Retracted),
                _ => {}
            }
        }
        if let Some(s) = vehicle.flight.as_mut().and_then(|f| f.settings.as_mut()) {
            let set = |setting: &mut Option<Availability>, to: fn(bool) -> bool| {
                if let Some(setting) = setting {
                    setting.active = to(setting.active);
                }
            };
            match action {
                "v_ifcs_vector_decoupling_off" => set(&mut s.ifcs_coupled, |_| true),
                "v_ifcs_vector_decoupling_on" => set(&mut s.ifcs_coupled, |_| false),
                "v_ifcs_throttle_swap_mode" => set(&mut s.ifcs_cruise_mode, |on| !on),
                "v_ifcs_gravity_compensation_on" => set(&mut s.ifcs_gravity_compensation, |_| true),
                "v_ifcs_gravity_compensation_off" => set(&mut s.ifcs_gravity_compensation, |_| false),
                "v_ifcs_wind_compensation_on" => set(&mut s.ifcs_wind_compensation, |_| true),
                "v_ifcs_wind_compensation_off" => set(&mut s.ifcs_wind_compensation, |_| false),
                "v_ifcs_stability_on" => set(&mut s.ifcs_stability, |_| true),
                "v_ifcs_stability_off" => set(&mut s.ifcs_stability, |_| false),
                "v_ifcs_command_on" => set(&mut s.ifcs_command_behaviour, |_| true),
                "v_ifcs_command_off" => set(&mut s.ifcs_command_behaviour, |_| false),
                "v_ifcs_core_on" => set(&mut s.ifcs_core, |_| true),
                "v_ifcs_core_off" => set(&mut s.ifcs_core, |_| false),
                "v_ifcs_gsafe_on" => set(&mut s.ifcs_g_safe, |_| true),
                "v_ifcs_gsafe_off" => set(&mut s.ifcs_g_safe, |_| false),
                "v_ifcs_toggle_esp" => set(&mut s.ifcs_esp, |on| !on),
                "v_ifcs_proximity_assist_on" => set(&mut s.ifcs_proximity_assist, |_| true),
                "v_ifcs_proximity_assist_off" => set(&mut s.ifcs_proximity_assist, |_| false),
                "v_ifcs_speed_limiter_on" => set(&mut s.ifcs_speed_limiter, |_| true),
                "v_ifcs_speed_limiter_off" => set(&mut s.ifcs_speed_limiter, |_| false),
                "v_light_amplification_on" => s.flight_light_amplification = true,
                "v_light_amplification_off" => s.flight_light_amplification = false,
                "v_flight_advanced_hud_on" if scm => s.advanced_hud_enabled_scm = true,
                "v_flight_advanced_hud_off" if scm => s.advanced_hud_enabled_scm = false,
                "v_flight_advanced_hud_on" => s.advanced_hud_enabled_nav = true,
                "v_flight_advanced_hud_off" => s.advanced_hud_enabled_nav = false,
                _ => {}
            }
        }
    }
    if let Some(s) = frame.weapons.as_mut().and_then(|w| w.settings.as_mut()) {
        match action {
            "v_weapon_gimbals_state_set_locked" => s.gimbals_locked = true,
            "v_weapon_gimbals_state_set_unlocked" => s.gimbals_locked = false,
            "v_weapon_pip_prec_line_on" => s.precision_lines = true,
            "v_weapon_pip_prec_line_off" => s.precision_lines = false,
            "v_weapon_pip_set_lag" => s.use_lag_pips = true,
            "v_weapon_pip_set_lead" => s.use_lag_pips = false,
            "v_weapon_pip_fade_on" => s.use_fading_pips = true,
            "v_weapon_pip_fade_off" => s.use_fading_pips = false,
            "v_weapon_pip_combination_type_set_single" => s.use_single_pips = true,
            "v_weapon_pip_combination_type_set_combined_weapon_group" => s.use_single_pips = false,
            "v_weapon_ui_scale_on" => s.magnified_ui = true,
            "v_weapon_ui_scale_off" => s.magnified_ui = false,
            "v_weapon_staggered_fire_on" => s.staggered_fire = true,
            "v_weapon_staggered_fire_off" => s.staggered_fire = false,
            _ => {}
        }
    }
}

/// CIG's mock game server, playing the demo flight from `from` seconds on, again and again, and
/// offering [`ACTIONS`]. Keep it alive for as long as it should serve.
#[cfg(feature = "demo")]
pub async fn server(from: f64) -> sc_telemetry_mock::MockServer {
    use sc_telemetry_mock::{AfterFrames, ListActions, MockServer};
    use sc_telemetry_proto::v1::TriggerableAction;
    let actions = ACTIONS
        .iter()
        .map(|&(name, category, holdable)| TriggerableAction {
            action_name: name.to_owned(),
            category: category.to_owned(),
            holdable,
        })
        .collect();
    MockServer::builder()
        .frames(frames(from))
        .interval(std::time::Duration::from_secs_f64(1.0 / HZ))
        .passphrase(PASSPHRASE)
        // Ending the stream makes the client connect again and the flight start over.
        .after_frames(AfterFrames::EndStream)
        .list_actions(ListActions::Ok(actions))
        .start()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flight_runs_from_foot_to_seat_and_back() {
        let all = frames(0.0);
        assert_eq!(all.len(), (LENGTH * HZ) as usize + 1);
        assert!(all.first().expect("frames").vehicle.is_none());
        assert!(all[(20.0 * HZ) as usize].vehicle.is_some());
        assert!(all.last().expect("frames").vehicle.is_none());
        let seq: Vec<u64> = all.iter().map(|f| f.header.expect("header").sequence).collect();
        assert!(seq.windows(2).all(|w| w[1] == w[0] + 1));
    }

    #[test]
    fn each_event_comes_once() {
        let count = |kind: GameEventType| {
            frames(0.0)
                .iter()
                .filter_map(|f| f.events.as_ref())
                .flat_map(|e| &e.events)
                .filter(|e| e.r#type == kind as i32)
                .count()
        };
        assert_eq!(count(GameEventType::ActorSpawn), 1);
        assert_eq!(count(GameEventType::ActorEnterSeat), 1);
        assert_eq!(count(GameEventType::ActorLeaveSeat), 1);
    }

    #[test]
    fn a_late_start_skips_ahead() {
        let later = frames(100.0);
        assert_eq!(
            later.first().and_then(|f| f.header).map(|h| h.sequence),
            Some(2001)
        );
    }

    #[test]
    fn a_stream_opens_with_the_contract_details() {
        let details = |f: &TelemetryStreamResponse| {
            f.actor
                .as_ref()?
                .state
                .as_ref()?
                .tracked_contract
                .as_ref()?
                .details
                .clone()
        };
        let later = frames(100.0);
        assert!(
            details(&later[0]).is_some(),
            "the first frame carries the details"
        );
        assert!(
            details(&later[1]).is_none(),
            "later frames of the same revision don't"
        );
    }
}

use std::f32::consts::TAU;

use redixel::prelude::{Color, GameContext, TextureId, TextureRegion, Vec2};

use crate::{
    common::{BOSS_EVERY, PIXEL, Rgb, VIEW_SIZE, from_angle, opaque},
    deck::{Ascent, Tuning},
    enemy::{Ailment, EnemyKind},
    font::{self, Style},
    game::Action,
    genesis::{Picture, Scene, Weather},
    quirk::Perk,
    relic::Relic,
    sector::Rule,
    ship::Ship,
    stop::Stop,
    upgrade::Upgrade,
    weapon::WeaponType,
    world::PickupKind,
};

/// How many directions the ship and its missiles are drawn in.
const DIRECTIONS: usize = 16;

/// How many different looks a sector's small and large rocks have.
const SMALL_ROCKS: usize = 4;
const LARGE_ROCKS: usize = 2;

/// A picture of one of the [`SHEETS`], by its name there.
macro_rules! png {
    ($name:literal) => {
        $name
    };
}

/// One of the [`SHEETS`]: its image and where each of its pictures lies.
macro_rules! sheet {
    ($name:literal) => {
        (
            include_bytes!(concat!("../assets/atlas/", $name, ".png")),
            include_str!(concat!("../assets/atlas/", $name, ".txt")),
        )
    };
}

/// Each letter of the larger face, a pixel for each of its dots.
const LARGE_FONT: [char; 49] = [
    '!', '%', '(', ')', '+', ',', '-', '.', '/', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ':', '<', '>', '?',
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W',
    'X', 'Y', 'Z',
];

/// Each letter of the smaller face.
const TINY_FONT: [char; 49] = [
    '!', '%', '(', ')', '+', ',', '-', '.', '/', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', ':', '<', '>', '?',
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W',
    'X', 'Y', 'Z',
];

/// Each [`Ship`], turning clockwise from facing right.
const SHIPS: [[&str; DIRECTIONS]; Ship::ALL.len()] = [
    [
        png!("vanguard_00"),
        png!("vanguard_01"),
        png!("vanguard_02"),
        png!("vanguard_03"),
        png!("vanguard_04"),
        png!("vanguard_05"),
        png!("vanguard_06"),
        png!("vanguard_07"),
        png!("vanguard_08"),
        png!("vanguard_09"),
        png!("vanguard_10"),
        png!("vanguard_11"),
        png!("vanguard_12"),
        png!("vanguard_13"),
        png!("vanguard_14"),
        png!("vanguard_15"),
    ],
    [
        png!("bulwark_00"),
        png!("bulwark_01"),
        png!("bulwark_02"),
        png!("bulwark_03"),
        png!("bulwark_04"),
        png!("bulwark_05"),
        png!("bulwark_06"),
        png!("bulwark_07"),
        png!("bulwark_08"),
        png!("bulwark_09"),
        png!("bulwark_10"),
        png!("bulwark_11"),
        png!("bulwark_12"),
        png!("bulwark_13"),
        png!("bulwark_14"),
        png!("bulwark_15"),
    ],
    [
        png!("phantom_00"),
        png!("phantom_01"),
        png!("phantom_02"),
        png!("phantom_03"),
        png!("phantom_04"),
        png!("phantom_05"),
        png!("phantom_06"),
        png!("phantom_07"),
        png!("phantom_08"),
        png!("phantom_09"),
        png!("phantom_10"),
        png!("phantom_11"),
        png!("phantom_12"),
        png!("phantom_13"),
        png!("phantom_14"),
        png!("phantom_15"),
    ],
    [
        png!("sentinel_00"),
        png!("sentinel_01"),
        png!("sentinel_02"),
        png!("sentinel_03"),
        png!("sentinel_04"),
        png!("sentinel_05"),
        png!("sentinel_06"),
        png!("sentinel_07"),
        png!("sentinel_08"),
        png!("sentinel_09"),
        png!("sentinel_10"),
        png!("sentinel_11"),
        png!("sentinel_12"),
        png!("sentinel_13"),
        png!("sentinel_14"),
        png!("sentinel_15"),
    ],
    [
        png!("engineer_00"),
        png!("engineer_01"),
        png!("engineer_02"),
        png!("engineer_03"),
        png!("engineer_04"),
        png!("engineer_05"),
        png!("engineer_06"),
        png!("engineer_07"),
        png!("engineer_08"),
        png!("engineer_09"),
        png!("engineer_10"),
        png!("engineer_11"),
        png!("engineer_12"),
        png!("engineer_13"),
        png!("engineer_14"),
        png!("engineer_15"),
    ],
    [
        png!("lamprey_00"),
        png!("lamprey_01"),
        png!("lamprey_02"),
        png!("lamprey_03"),
        png!("lamprey_04"),
        png!("lamprey_05"),
        png!("lamprey_06"),
        png!("lamprey_07"),
        png!("lamprey_08"),
        png!("lamprey_09"),
        png!("lamprey_10"),
        png!("lamprey_11"),
        png!("lamprey_12"),
        png!("lamprey_13"),
        png!("lamprey_14"),
        png!("lamprey_15"),
    ],
    [
        png!("chrono_00"),
        png!("chrono_01"),
        png!("chrono_02"),
        png!("chrono_03"),
        png!("chrono_04"),
        png!("chrono_05"),
        png!("chrono_06"),
        png!("chrono_07"),
        png!("chrono_08"),
        png!("chrono_09"),
        png!("chrono_10"),
        png!("chrono_11"),
        png!("chrono_12"),
        png!("chrono_13"),
        png!("chrono_14"),
        png!("chrono_15"),
    ],
];

/// Each [`EnemyKind`], as two frames of crawling and a white silhouette.
const ENEMIES: [[&str; 3]; EnemyKind::ALL.len()] = [
    [png!("skitter_0"), png!("skitter_1"), png!("skitter_hit")],
    [png!("spitter_0"), png!("spitter_1"), png!("spitter_hit")],
    [png!("burster_0"), png!("burster_1"), png!("burster_hit")],
    [png!("behemoth_0"), png!("behemoth_1"), png!("behemoth_hit")],
    [png!("amoeba_0"), png!("amoeba_1"), png!("amoeba_hit")],
    [png!("spore_0"), png!("spore_1"), png!("spore_hit")],
    [png!("gorer_0"), png!("gorer_1"), png!("gorer_hit")],
    [png!("gazer_0"), png!("gazer_1"), png!("gazer_hit")],
    [png!("mender_0"), png!("mender_1"), png!("mender_hit")],
    [png!("pylon_0"), png!("pylon_1"), png!("pylon_hit")],
    [png!("egg_0"), png!("egg_1"), png!("egg_hit")],
    [png!("overlord_0"), png!("overlord_1"), png!("overlord_hit")],
    [png!("hive_0"), png!("hive_1"), png!("hive_hit")],
    [png!("reaper_0"), png!("reaper_1"), png!("reaper_hit")],
    [png!("warden_0"), png!("warden_1"), png!("warden_hit")],
    [png!("nemesis_0"), png!("nemesis_1"), png!("nemesis_hit")],
    [png!("twin_0"), png!("twin_1"), png!("twin_hit")],
    [png!("leviathan_0"), png!("leviathan_1"), png!("leviathan_hit")],
];

/// How many pixels across an icon is, at most.
pub const ICON_PIXELS: usize = 9;

/// An icon for each [`Upgrade`].
const ICONS: [&str; Upgrade::ALL.len()] = [
    png!("icon_fuel_cell"),
    png!("icon_reactor"),
    png!("icon_nova"),
    png!("icon_afterburner"),
    png!("icon_plating"),
    png!("icon_prow"),
    png!("icon_aegis"),
    png!("icon_mirror"),
    png!("icon_phase_coil"),
    png!("icon_ambush"),
    png!("icon_decoy"),
    png!("icon_phase_shift"),
    png!("icon_power_core"),
    png!("icon_overclock"),
    png!("icon_targeting"),
    png!("icon_drone"),
    png!("icon_hypercycle"),
    png!("icon_pinpoint"),
    png!("icon_bulkheads"),
    png!("icon_nanobots"),
    png!("icon_salvage"),
    png!("icon_tractor"),
    png!("icon_failsafe"),
    png!("icon_meltdown"),
    png!("icon_capacitor"),
    png!("icon_overload"),
    png!("icon_siphon"),
    png!("icon_twin_cell"),
    png!("icon_overdrive"),
    png!("icon_tracker"),
    png!("icon_rebound"),
    png!("icon_quake"),
    png!("icon_concussion"),
    png!("icon_venom"),
    png!("icon_skewer"),
    png!("icon_mass_driver"),
    png!("icon_molten"),
    png!("icon_cryo"),
    png!("icon_chain_reaction"),
    png!("icon_cluster"),
    png!("icon_warhead"),
    png!("icon_conductor"),
    png!("icon_recycler"),
    png!("icon_fission"),
    png!("icon_gravity"),
    png!("icon_stasis"),
    png!("icon_relay"),
    png!("icon_refuel"),
    png!("icon_broadside"),
    png!("icon_hot_core"),
    png!("icon_split_comet"),
    png!("icon_comet_rider"),
    png!("icon_absorber"),
    png!("icon_repulsor"),
    png!("icon_wrecking_ball"),
    png!("icon_full_circle"),
    png!("icon_grudge"),
    png!("icon_cold_jump"),
    png!("icon_needle_storm"),
    png!("icon_harvest"),
    png!("icon_blade_dance"),
    png!("icon_blackout"),
    png!("icon_long_watch"),
    png!("icon_wide_dome"),
    png!("icon_sanctuary"),
    png!("icon_emplacement"),
    png!("icon_split_disc"),
    png!("icon_saw_edge"),
    png!("icon_aftershock"),
    png!("icon_tar_field"),
    png!("icon_twin_domes"),
    png!("icon_steady_mirror"),
    png!("icon_sentry_disc"),
    png!("icon_servos"),
    png!("icon_autoloader"),
    png!("icon_heavy_barrel"),
    png!("icon_rocket_pod"),
    png!("icon_hot_rivets"),
    png!("icon_live_wire"),
    png!("icon_twin_turrets"),
    png!("icon_scuttle"),
    png!("icon_spike_strip"),
    png!("icon_deep_rivets"),
    png!("icon_demolition"),
    png!("icon_wide_maw"),
    png!("icon_bloodletting"),
    png!("icon_transfusion"),
    png!("icon_feast"),
    png!("icon_barbed"),
    png!("icon_hooked"),
    png!("icon_second_bite"),
    png!("icon_numbing"),
    png!("icon_gorged"),
    png!("icon_forked_tongue"),
    png!("icon_hydra_hook"),
    png!("icon_long_hour"),
    png!("icon_wide_hour"),
    png!("icon_borrowed_time"),
    png!("icon_paradox"),
    png!("icon_reverb"),
    png!("icon_phased"),
    png!("icon_rewind"),
    png!("icon_full_stop"),
    png!("icon_stopwatch"),
    png!("icon_interest"),
    png!("icon_yesterday"),
];

/// A portal, as it spins, at each of its sizes.
const PORTAL: [[&str; 3]; 8] = [
    [png!("portal_small_0"), png!("portal_medium_0"), png!("portal_0")],
    [png!("portal_small_1"), png!("portal_medium_1"), png!("portal_1")],
    [png!("portal_small_2"), png!("portal_medium_2"), png!("portal_2")],
    [png!("portal_small_3"), png!("portal_medium_3"), png!("portal_3")],
    [png!("portal_small_4"), png!("portal_medium_4"), png!("portal_4")],
    [png!("portal_small_5"), png!("portal_medium_5"), png!("portal_5")],
    [png!("portal_small_6"), png!("portal_medium_6"), png!("portal_6")],
    [png!("portal_small_7"), png!("portal_medium_7"), png!("portal_7")],
];

/// A black hole, spinning.
const HOLE: [&str; 4] = [png!("hole_0"), png!("hole_1"), png!("hole_2"), png!("hole_3")];

/// A mine, with its light off and on.
const MINE: [&str; 2] = [png!("mine_0"), png!("mine_1")];

/// What stands for each [`Rule`].
const RULES: [&str; Rule::ALL.len()] = [
    png!("rule_ice"),
    png!("rule_storm"),
    png!("rule_mines"),
    png!("rule_swarm"),
    png!("rule_darkness"),
    png!("rule_blackhole"),
];

/// The void serpent's head, its jaws shut, open and roaring, heading each of
/// the ways a ship can.
const SERPENT_HEAD: [[&str; DIRECTIONS]; 3] = [
    [
        png!("serpent_head_0_00"),
        png!("serpent_head_0_01"),
        png!("serpent_head_0_02"),
        png!("serpent_head_0_03"),
        png!("serpent_head_0_04"),
        png!("serpent_head_0_05"),
        png!("serpent_head_0_06"),
        png!("serpent_head_0_07"),
        png!("serpent_head_0_08"),
        png!("serpent_head_0_09"),
        png!("serpent_head_0_10"),
        png!("serpent_head_0_11"),
        png!("serpent_head_0_12"),
        png!("serpent_head_0_13"),
        png!("serpent_head_0_14"),
        png!("serpent_head_0_15"),
    ],
    [
        png!("serpent_head_1_00"),
        png!("serpent_head_1_01"),
        png!("serpent_head_1_02"),
        png!("serpent_head_1_03"),
        png!("serpent_head_1_04"),
        png!("serpent_head_1_05"),
        png!("serpent_head_1_06"),
        png!("serpent_head_1_07"),
        png!("serpent_head_1_08"),
        png!("serpent_head_1_09"),
        png!("serpent_head_1_10"),
        png!("serpent_head_1_11"),
        png!("serpent_head_1_12"),
        png!("serpent_head_1_13"),
        png!("serpent_head_1_14"),
        png!("serpent_head_1_15"),
    ],
    [
        png!("serpent_head_2_00"),
        png!("serpent_head_2_01"),
        png!("serpent_head_2_02"),
        png!("serpent_head_2_03"),
        png!("serpent_head_2_04"),
        png!("serpent_head_2_05"),
        png!("serpent_head_2_06"),
        png!("serpent_head_2_07"),
        png!("serpent_head_2_08"),
        png!("serpent_head_2_09"),
        png!("serpent_head_2_10"),
        png!("serpent_head_2_11"),
        png!("serpent_head_2_12"),
        png!("serpent_head_2_13"),
        png!("serpent_head_2_14"),
        png!("serpent_head_2_15"),
    ],
];

/// A stretch of its body, from the thickest to the thinnest, heading each of the
/// ways a ship can.
const SERPENT_BODY: [[&str; DIRECTIONS]; 3] = [
    [
        png!("serpent_body_0_00"),
        png!("serpent_body_0_01"),
        png!("serpent_body_0_02"),
        png!("serpent_body_0_03"),
        png!("serpent_body_0_04"),
        png!("serpent_body_0_05"),
        png!("serpent_body_0_06"),
        png!("serpent_body_0_07"),
        png!("serpent_body_0_08"),
        png!("serpent_body_0_09"),
        png!("serpent_body_0_10"),
        png!("serpent_body_0_11"),
        png!("serpent_body_0_12"),
        png!("serpent_body_0_13"),
        png!("serpent_body_0_14"),
        png!("serpent_body_0_15"),
    ],
    [
        png!("serpent_body_1_00"),
        png!("serpent_body_1_01"),
        png!("serpent_body_1_02"),
        png!("serpent_body_1_03"),
        png!("serpent_body_1_04"),
        png!("serpent_body_1_05"),
        png!("serpent_body_1_06"),
        png!("serpent_body_1_07"),
        png!("serpent_body_1_08"),
        png!("serpent_body_1_09"),
        png!("serpent_body_1_10"),
        png!("serpent_body_1_11"),
        png!("serpent_body_1_12"),
        png!("serpent_body_1_13"),
        png!("serpent_body_1_14"),
        png!("serpent_body_1_15"),
    ],
    [
        png!("serpent_body_2_00"),
        png!("serpent_body_2_01"),
        png!("serpent_body_2_02"),
        png!("serpent_body_2_03"),
        png!("serpent_body_2_04"),
        png!("serpent_body_2_05"),
        png!("serpent_body_2_06"),
        png!("serpent_body_2_07"),
        png!("serpent_body_2_08"),
        png!("serpent_body_2_09"),
        png!("serpent_body_2_10"),
        png!("serpent_body_2_11"),
        png!("serpent_body_2_12"),
        png!("serpent_body_2_13"),
        png!("serpent_body_2_14"),
        png!("serpent_body_2_15"),
    ],
];

/// The sting of its tail, heading each of the ways a ship can.
const SERPENT_TAIL: [&str; DIRECTIONS] = [
    png!("serpent_tail_00"),
    png!("serpent_tail_01"),
    png!("serpent_tail_02"),
    png!("serpent_tail_03"),
    png!("serpent_tail_04"),
    png!("serpent_tail_05"),
    png!("serpent_tail_06"),
    png!("serpent_tail_07"),
    png!("serpent_tail_08"),
    png!("serpent_tail_09"),
    png!("serpent_tail_10"),
    png!("serpent_tail_11"),
    png!("serpent_tail_12"),
    png!("serpent_tail_13"),
    png!("serpent_tail_14"),
    png!("serpent_tail_15"),
];

/// Each [`Relic`], glinting a frame at a time.
const RELICS: [[&str; 4]; Relic::ALL.len()] = [
    [
        png!("relic_comet_trail_0"),
        png!("relic_comet_trail_1"),
        png!("relic_comet_trail_2"),
        png!("relic_comet_trail_3"),
    ],
    [
        png!("relic_slipstream_0"),
        png!("relic_slipstream_1"),
        png!("relic_slipstream_2"),
        png!("relic_slipstream_3"),
    ],
    [
        png!("relic_bastion_0"),
        png!("relic_bastion_1"),
        png!("relic_bastion_2"),
        png!("relic_bastion_3"),
    ],
    [
        png!("relic_shockplate_0"),
        png!("relic_shockplate_1"),
        png!("relic_shockplate_2"),
        png!("relic_shockplate_3"),
    ],
    [
        png!("relic_rift_0"),
        png!("relic_rift_1"),
        png!("relic_rift_2"),
        png!("relic_rift_3"),
    ],
    [
        png!("relic_echo_0"),
        png!("relic_echo_1"),
        png!("relic_echo_2"),
        png!("relic_echo_3"),
    ],
    [
        png!("relic_graviton_0"),
        png!("relic_graviton_1"),
        png!("relic_graviton_2"),
        png!("relic_graviton_3"),
    ],
    [
        png!("relic_scrap_shield_0"),
        png!("relic_scrap_shield_1"),
        png!("relic_scrap_shield_2"),
        png!("relic_scrap_shield_3"),
    ],
    [
        png!("relic_bloodlust_0"),
        png!("relic_bloodlust_1"),
        png!("relic_bloodlust_2"),
        png!("relic_bloodlust_3"),
    ],
    [
        png!("relic_voltaic_0"),
        png!("relic_voltaic_1"),
        png!("relic_voltaic_2"),
        png!("relic_voltaic_3"),
    ],
    [
        png!("relic_tether_link_0"),
        png!("relic_tether_link_1"),
        png!("relic_tether_link_2"),
        png!("relic_tether_link_3"),
    ],
    [
        png!("relic_hourglass_0"),
        png!("relic_hourglass_1"),
        png!("relic_hourglass_2"),
        png!("relic_hourglass_3"),
    ],
    [
        png!("relic_lodestone_0"),
        png!("relic_lodestone_1"),
        png!("relic_lodestone_2"),
        png!("relic_lodestone_3"),
    ],
    [
        png!("relic_hair_trigger_0"),
        png!("relic_hair_trigger_1"),
        png!("relic_hair_trigger_2"),
        png!("relic_hair_trigger_3"),
    ],
    [
        png!("relic_soul_lantern_0"),
        png!("relic_soul_lantern_1"),
        png!("relic_soul_lantern_2"),
        png!("relic_soul_lantern_3"),
    ],
    [
        png!("relic_anchor_0"),
        png!("relic_anchor_1"),
        png!("relic_anchor_2"),
        png!("relic_anchor_3"),
    ],
    [
        png!("relic_satellite_0"),
        png!("relic_satellite_1"),
        png!("relic_satellite_2"),
        png!("relic_satellite_3"),
    ],
    [
        png!("relic_wingman_0"),
        png!("relic_wingman_1"),
        png!("relic_wingman_2"),
        png!("relic_wingman_3"),
    ],
    [
        png!("relic_lightning_rod_0"),
        png!("relic_lightning_rod_1"),
        png!("relic_lightning_rod_2"),
        png!("relic_lightning_rod_3"),
    ],
    [
        png!("relic_undertow_0"),
        png!("relic_undertow_1"),
        png!("relic_undertow_2"),
        png!("relic_undertow_3"),
    ],
    [
        png!("relic_pilgrim_0"),
        png!("relic_pilgrim_1"),
        png!("relic_pilgrim_2"),
        png!("relic_pilgrim_3"),
    ],
    [
        png!("relic_bramble_0"),
        png!("relic_bramble_1"),
        png!("relic_bramble_2"),
        png!("relic_bramble_3"),
    ],
    [
        png!("relic_hearth_0"),
        png!("relic_hearth_1"),
        png!("relic_hearth_2"),
        png!("relic_hearth_3"),
    ],
    [
        png!("relic_treads_0"),
        png!("relic_treads_1"),
        png!("relic_treads_2"),
        png!("relic_treads_3"),
    ],
    [
        png!("relic_repair_arm_0"),
        png!("relic_repair_arm_1"),
        png!("relic_repair_arm_2"),
        png!("relic_repair_arm_3"),
    ],
    [
        png!("relic_spare_parts_0"),
        png!("relic_spare_parts_1"),
        png!("relic_spare_parts_2"),
        png!("relic_spare_parts_3"),
    ],
    [
        png!("relic_hemophage_0"),
        png!("relic_hemophage_1"),
        png!("relic_hemophage_2"),
        png!("relic_hemophage_3"),
    ],
    [
        png!("relic_brine_0"),
        png!("relic_brine_1"),
        png!("relic_brine_2"),
        png!("relic_brine_3"),
    ],
    [
        png!("relic_riptide_0"),
        png!("relic_riptide_1"),
        png!("relic_riptide_2"),
        png!("relic_riptide_3"),
    ],
    [
        png!("relic_hour_hand_0"),
        png!("relic_hour_hand_1"),
        png!("relic_hour_hand_2"),
        png!("relic_hour_hand_3"),
    ],
    [
        png!("relic_deja_vu_0"),
        png!("relic_deja_vu_1"),
        png!("relic_deja_vu_2"),
        png!("relic_deja_vu_3"),
    ],
    [
        png!("relic_pendulum_0"),
        png!("relic_pendulum_1"),
        png!("relic_pendulum_2"),
        png!("relic_pendulum_3"),
    ],
];

/// The icon of each [`Ascent`].
const ASCENTS: [&str; Ascent::ALL.len()] = [png!("icon_ascended_guns"), png!("icon_ascended_hull")];

/// The icon of each [`Stop`], glinting a frame at a time.
const STOPS: [[&str; 4]; Stop::ALL.len()] = [
    [
        png!("stop_merchant_0"),
        png!("stop_merchant_1"),
        png!("stop_merchant_2"),
        png!("stop_merchant_3"),
    ],
    [
        png!("stop_workshop_0"),
        png!("stop_workshop_1"),
        png!("stop_workshop_2"),
        png!("stop_workshop_3"),
    ],
    [
        png!("stop_altar_0"),
        png!("stop_altar_1"),
        png!("stop_altar_2"),
        png!("stop_altar_3"),
    ],
    [
        png!("stop_risk_0"),
        png!("stop_risk_1"),
        png!("stop_risk_2"),
        png!("stop_risk_3"),
    ],
];

/// A crest of a shockwave's front, in each of its looks, facing each way.
const CREST: [[&str; DIRECTIONS]; CREST_LOOKS] = [
    [
        png!("fx_crest_0_00"),
        png!("fx_crest_0_01"),
        png!("fx_crest_0_02"),
        png!("fx_crest_0_03"),
        png!("fx_crest_0_04"),
        png!("fx_crest_0_05"),
        png!("fx_crest_0_06"),
        png!("fx_crest_0_07"),
        png!("fx_crest_0_08"),
        png!("fx_crest_0_09"),
        png!("fx_crest_0_10"),
        png!("fx_crest_0_11"),
        png!("fx_crest_0_12"),
        png!("fx_crest_0_13"),
        png!("fx_crest_0_14"),
        png!("fx_crest_0_15"),
    ],
    [
        png!("fx_crest_1_00"),
        png!("fx_crest_1_01"),
        png!("fx_crest_1_02"),
        png!("fx_crest_1_03"),
        png!("fx_crest_1_04"),
        png!("fx_crest_1_05"),
        png!("fx_crest_1_06"),
        png!("fx_crest_1_07"),
        png!("fx_crest_1_08"),
        png!("fx_crest_1_09"),
        png!("fx_crest_1_10"),
        png!("fx_crest_1_11"),
        png!("fx_crest_1_12"),
        png!("fx_crest_1_13"),
        png!("fx_crest_1_14"),
        png!("fx_crest_1_15"),
    ],
    [
        png!("fx_crest_2_00"),
        png!("fx_crest_2_01"),
        png!("fx_crest_2_02"),
        png!("fx_crest_2_03"),
        png!("fx_crest_2_04"),
        png!("fx_crest_2_05"),
        png!("fx_crest_2_06"),
        png!("fx_crest_2_07"),
        png!("fx_crest_2_08"),
        png!("fx_crest_2_09"),
        png!("fx_crest_2_10"),
        png!("fx_crest_2_11"),
        png!("fx_crest_2_12"),
        png!("fx_crest_2_13"),
        png!("fx_crest_2_14"),
        png!("fx_crest_2_15"),
    ],
    [
        png!("fx_crest_3_00"),
        png!("fx_crest_3_01"),
        png!("fx_crest_3_02"),
        png!("fx_crest_3_03"),
        png!("fx_crest_3_04"),
        png!("fx_crest_3_05"),
        png!("fx_crest_3_06"),
        png!("fx_crest_3_07"),
        png!("fx_crest_3_08"),
        png!("fx_crest_3_09"),
        png!("fx_crest_3_10"),
        png!("fx_crest_3_11"),
        png!("fx_crest_3_12"),
        png!("fx_crest_3_13"),
        png!("fx_crest_3_14"),
        png!("fx_crest_3_15"),
    ],
];
const CREST_LOOKS: usize = 4;

/// A glow, at each of its sizes, up to as big as any glow is drawn, so that
/// none has to be blown up into coarser pixels.
const GLOW: [&str; 22] = [
    png!("glow_7"),
    png!("glow_11"),
    png!("glow_15"),
    png!("glow_19"),
    png!("glow_23"),
    png!("glow_27"),
    png!("glow"),
    png!("glow_39"),
    png!("glow_47"),
    png!("glow_55"),
    png!("glow_63"),
    png!("glow_71"),
    png!("glow_79"),
    png!("glow_87"),
    png!("glow_95"),
    png!("glow_103"),
    png!("glow_111"),
    png!("glow_119"),
    png!("glow_127"),
    png!("glow_135"),
    png!("glow_143"),
    png!("glow_151"),
];

/// A ball of energy, at each of its sizes.
const ORB: [&str; 7] = [
    png!("orb_3"),
    png!("orb_5"),
    png!("orb_7"),
    png!("orb"),
    png!("orb_11"),
    png!("orb_13"),
    png!("orb_17"),
];

/// The hourglass a debt of time is thrown in, tumbling.
const HOURGLASS: [&str; 8] = [
    png!("fx_hourglass_0"),
    png!("fx_hourglass_1"),
    png!("fx_hourglass_2"),
    png!("fx_hourglass_3"),
    png!("fx_hourglass_4"),
    png!("fx_hourglass_5"),
    png!("fx_hourglass_6"),
    png!("fx_hourglass_7"),
];

/// An asteroid, tumbling.
const ASTEROID: [&str; 4] = [
    png!("asteroid_0"),
    png!("asteroid_1"),
    png!("asteroid_2"),
    png!("asteroid_3"),
];

/// A missile, turning clockwise from facing right.
const MISSILE: [&str; DIRECTIONS] = [
    png!("missile_00"),
    png!("missile_01"),
    png!("missile_02"),
    png!("missile_03"),
    png!("missile_04"),
    png!("missile_05"),
    png!("missile_06"),
    png!("missile_07"),
    png!("missile_08"),
    png!("missile_09"),
    png!("missile_10"),
    png!("missile_11"),
    png!("missile_12"),
    png!("missile_13"),
    png!("missile_14"),
    png!("missile_15"),
];

/// The pieces a missile splits into, and a scatter cannon's slug.
const MINI_MISSILE: [&str; DIRECTIONS] = [
    png!("mini_missile_00"),
    png!("mini_missile_01"),
    png!("mini_missile_02"),
    png!("mini_missile_03"),
    png!("mini_missile_04"),
    png!("mini_missile_05"),
    png!("mini_missile_06"),
    png!("mini_missile_07"),
    png!("mini_missile_08"),
    png!("mini_missile_09"),
    png!("mini_missile_10"),
    png!("mini_missile_11"),
    png!("mini_missile_12"),
    png!("mini_missile_13"),
    png!("mini_missile_14"),
    png!("mini_missile_15"),
];
const SLUG: [&str; DIRECTIONS] = [
    png!("slug_00"),
    png!("slug_01"),
    png!("slug_02"),
    png!("slug_03"),
    png!("slug_04"),
    png!("slug_05"),
    png!("slug_06"),
    png!("slug_07"),
    png!("slug_08"),
    png!("slug_09"),
    png!("slug_10"),
    png!("slug_11"),
    png!("slug_12"),
    png!("slug_13"),
    png!("slug_14"),
    png!("slug_15"),
];

/// Flames that freeze, going out.
const CRYO: [[&str; 3]; 4] = [
    [png!("cryo_0"), png!("cryo_medium_0"), png!("cryo_large_0")],
    [png!("cryo_1"), png!("cryo_medium_1"), png!("cryo_large_1")],
    [png!("cryo_2"), png!("cryo_medium_2"), png!("cryo_large_2")],
    [png!("cryo_3"), png!("cryo_medium_3"), png!("cryo_large_3")],
];

/// A lick of fire, burning out, at each of its sizes.
const FIRE: [[&str; 3]; 4] = [
    [png!("fire_0"), png!("fire_medium_0"), png!("fire_large_0")],
    [png!("fire_1"), png!("fire_medium_1"), png!("fire_large_1")],
    [png!("fire_2"), png!("fire_medium_2"), png!("fire_large_2")],
    [png!("fire_3"), png!("fire_medium_3"), png!("fire_large_3")],
];

/// What stands for each [`Ailment`].
const AILMENTS: [&str; Ailment::ALL.len()] = [
    png!("ailment_burn"),
    png!("ailment_chill"),
    png!("ailment_stun"),
    png!("ailment_venom"),
    png!("ailment_lag"),
];

/// What stands for each [`Perk`].
const PERKS: [&str; Perk::ALL.len()] = [
    png!("perk_seeking"),
    png!("perk_ricochet"),
    png!("perk_piercing"),
    png!("perk_burning"),
    png!("perk_freezing"),
    png!("perk_venomous"),
    png!("perk_explosive"),
    png!("perk_arcing"),
];

/// What stands for each ship's own weapon.
const OWN_WEAPONS: [&str; Ship::ALL.len()] = [
    png!("weapon_pulse"),
    png!("weapon_hammer"),
    png!("weapon_needle"),
    png!("weapon_disc"),
    png!("weapon_rivet"),
    png!("weapon_tongue"),
    png!("weapon_echo"),
];

/// An engineer's turret, turning clockwise from facing right.
const TURRET: [&str; DIRECTIONS] = [
    png!("turret_00"),
    png!("turret_01"),
    png!("turret_02"),
    png!("turret_03"),
    png!("turret_04"),
    png!("turret_05"),
    png!("turret_06"),
    png!("turret_07"),
    png!("turret_08"),
    png!("turret_09"),
    png!("turret_10"),
    png!("turret_11"),
    png!("turret_12"),
    png!("turret_13"),
    png!("turret_14"),
    png!("turret_15"),
];

/// The capsule each of [`WeaponType::PICKUPS`] comes in.
const WEAPONS: [&str; WeaponType::PICKUPS.len()] = [
    png!("pickup_scatter"),
    png!("pickup_flare"),
    png!("pickup_missiles"),
    png!("pickup_railgun"),
    png!("pickup_plasma"),
    png!("pickup_ion"),
];

/// How a sector of known space looks.
pub struct Theme {
    pub name: &'static str,
    edge:     Color,
    loose:    bool,
    planet:   (f32, f32),
    nebula:   &'static str,
    scenery:  &'static str,
    small:    [&'static str; SMALL_ROCKS],
    large:    [&'static str; LARGE_ROCKS],
}

/// The sectors of the galaxy, in the order they are fought through.
pub const THEMES: [Theme; 5] = [
    Theme {
        name:    "ORION DRIFT",
        edge:    Color::rgb(0.12, 0.14, 0.6),
        loose:   true,
        planet:  (-330.0, -90.0),
        nebula:  png!("nebula_0"),
        scenery: png!("planet_0"),
        small:   [png!("rock_0_0"), png!("rock_0_1"), png!("rock_0_2"), png!("rock_0_3")],
        large:   [png!("rock_0_big0"), png!("rock_0_big1")],
    },
    Theme {
        name:    "AMBER RIFT",
        edge:    Color::rgb(0.5, 0.28, 0.04),
        loose:   true,
        planet:  (300.0, -120.0),
        nebula:  png!("nebula_1"),
        scenery: png!("planet_1"),
        small:   [png!("rock_1_0"), png!("rock_1_1"), png!("rock_1_2"), png!("rock_1_3")],
        large:   [png!("rock_1_big0"), png!("rock_1_big1")],
    },
    Theme {
        name:    "EMERALD VEIL",
        edge:    Color::rgb(0.04, 0.5, 0.3),
        loose:   true,
        planet:  (-280.0, 80.0),
        nebula:  png!("nebula_2"),
        scenery: png!("planet_2"),
        small:   [png!("rock_2_0"), png!("rock_2_1"), png!("rock_2_2"), png!("rock_2_3")],
        large:   [png!("rock_2_big0"), png!("rock_2_big1")],
    },
    Theme {
        name:    "FROZEN HALO",
        edge:    Color::rgb(0.2, 0.45, 0.65),
        loose:   true,
        planet:  (320.0, 60.0),
        nebula:  png!("nebula_3"),
        scenery: png!("planet_3"),
        small:   [png!("rock_3_0"), png!("rock_3_1"), png!("rock_3_2"), png!("rock_3_3")],
        large:   [png!("rock_3_big0"), png!("rock_3_big1")],
    },
    Theme {
        name:    "THE VOID",
        edge:    Color::rgb(0.55, 0.05, 0.4),
        loose:   false,
        planet:  (0.0, -60.0),
        nebula:  png!("nebula_4"),
        scenery: png!("planet_4"),
        small:   [png!("rock_4_0"), png!("rock_4_1"), png!("rock_4_2"), png!("rock_4_3")],
        large:   [png!("rock_4_big0"), png!("rock_4_big1")],
    },
];

/// Which sector of known space a wave is fought in.
pub fn theme_of(wave: u32) -> usize {
    (wave.saturating_sub(1) / BOSS_EVERY) as usize % THEMES.len()
}

/// Every picture the game is drawn with, each sheet an image and where each
/// of its pictures lies in it, a line `name x y width height` for each. The
/// letters of the font lie in a sheet of their own, as [`font::letter_cell`]
/// says.
const SHEETS: [(&[u8], &str); 21] = [
    sheet!("ships"),
    sheet!("enemies"),
    sheet!("serpent"),
    sheet!("hud"),
    sheet!("relics"),
    sheet!("stops"),
    sheet!("effects"),
    sheet!("sector_0"),
    sheet!("sector_1"),
    sheet!("sector_2"),
    sheet!("sector_3"),
    sheet!("sector_4"),
    sheet!("nebula_0"),
    sheet!("nebula_1"),
    sheet!("nebula_2"),
    sheet!("nebula_3"),
    sheet!("nebula_4"),
    sheet!("stars_far"),
    sheet!("stars_near"),
    sheet!("darkness"),
    sheet!("debris"),
];
const FONT_SHEET: &[u8] = include_bytes!("../assets/atlas/font.png");

/// Which of the [`SHEETS`] the picture `name` is in, and where in it.
fn find(name: &str) -> (usize, TextureRegion) {
    SHEETS
        .iter()
        .enumerate()
        .find_map(|(sheet, (_, places)): (usize, &(&[u8], &str))| {
            places.lines().find_map(|line: &str| {
                let mut fields = line.split(' ');
                (fields.next() == Some(name)).then(|| {
                    let mut number = || -> u32 { fields.next().and_then(|f: &str| f.parse().ok()).unwrap_or(0) };
                    (sheet, TextureRegion::new(number(), number(), number(), number()))
                })
            })
        })
        .unwrap_or_else(|| panic!("no picture called {name} in any sheet"))
}

/// A loaded image, the part of it to draw, and the size it is drawn at.
pub struct Sprite {
    pub texture: TextureId,
    pub region:  TextureRegion,
    pub size:    Vec2,
}

impl Sprite {
    /// The part `region` of `texture`, a pixel of it for each of the game's.
    fn cut(texture: TextureId, region: TextureRegion) -> Self {
        Self {
            texture,
            region,
            size: Vec2::new(region.width as f32, region.height as f32) * PIXEL,
        }
    }

    /// All of an image made up as the game goes.
    fn load(ctx: &mut dyn GameContext<Action>, png: &[u8]) -> Self {
        let size: Vec2 = png_size(png);
        Self::cut(ctx.load_texture(png), TextureRegion::new(0, 0, size.x as u32, size.y as u32))
    }
}

/// The letters of the game's two faces, each a pixel for each of its dots, and
/// each row a letter of the larger face can have, by the bits lit in it.
pub struct Font {
    large: Vec<Option<Sprite>>,
    tiny:  Vec<Option<Sprite>>,
    rows:  Vec<Sprite>,
}

impl Font {
    fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        let texture: TextureId = ctx.load_texture(FONT_SHEET);
        let face = |style: Style, letters: &[char]| -> Vec<Option<Sprite>> {
            (0..128_u8)
                .map(|code: u8| {
                    let c: char = char::from(code);
                    letters
                        .contains(&c)
                        .then(|| Sprite::cut(texture, font::letter_cell(style, c)))
                })
                .collect()
        };
        Self {
            large: face(Style::Small, &LARGE_FONT),
            tiny:  face(Style::Tiny, &TINY_FONT),
            rows:  (1..32)
                .map(|bits: u8| Sprite::cut(texture, font::row_cell(bits)))
                .collect(),
        }
    }

    /// The picture of `c` in the face of `style`, if it has one with any dots.
    pub fn letter(&self, style: Style, c: char) -> Option<&Sprite> {
        let face: &[Option<Sprite>] = if style == Style::Tiny { &self.tiny } else { &self.large };
        face.get(c.to_ascii_uppercase() as usize)?.as_ref()
    }

    /// The picture of a row of a letter of the larger face, lit as `bits` say,
    /// the leftmost dot in the highest of five. None if none are.
    pub fn row(&self, bits: u8) -> Option<&Sprite> {
        self.rows.get(usize::from(bits).checked_sub(1)?)
    }
}

/// The width and height a PNG's header gives.
fn png_size(png: &[u8]) -> Vec2 {
    let field = |at: usize| -> f32 { u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as f32 };
    Vec2::new(field(16), field(20))
}

/// The width and height of the picture `name`, in its own pixels.
fn picture_size(name: &str) -> Vec2 {
    let (_, region): (usize, TextureRegion) = find(name);
    Vec2::new(region.width as f32, region.height as f32)
}

/// Somewhere to fight, all loaded. `loose` is whether its rocks drift rather than
/// sit in rows, and `weather` what drifts through it, and in which color.
pub struct Place {
    pub edge:    Color,
    pub loose:   bool,
    pub weather: (Weather, Rgb),
    pub nebula:  Sprite,
    pub scenery: (Sprite, Vec2),
    rocks:       [Vec<Sprite>; 2],
    enemies:     Vec<Vec<Sprite>>,
}

impl Place {
    /// A sector of known space.
    fn known(theme: &Theme, mut one: impl FnMut(&str) -> Sprite) -> Self {
        let (x, y): (f32, f32) = theme.planet;
        Self {
            edge:    theme.edge,
            loose:   theme.loose,
            weather: (Weather::Clear, (0, 0, 0)),
            nebula:  one(theme.nebula),
            scenery: (one(theme.scenery), Vec2::new(x, y) + VIEW_SIZE / 2.0),
            rocks:   [theme.small.map(&mut one).into(), theme.large.map(&mut one).into()],
            enemies: Vec::new(),
        }
    }

    /// Wherever `seed` leads to.
    fn beyond(seed: u64, ctx: &mut dyn GameContext<Action>) -> Self {
        let sizes: [(usize, usize); EnemyKind::ALL.len()] = ENEMIES.map(|names: [&str; 3]| {
            let size: Vec2 = picture_size(names[0]);
            (size.x as usize, size.y as usize)
        });
        let scene: Scene = Scene::new(seed, &sizes);
        let aside: Vec2 = from_angle(seed as u32 as f32) * 240.0;
        let mut one = |picture: &Picture| -> Sprite { Sprite::load(ctx, &picture.png()) };
        Self {
            edge:    opaque(scene.palette.edge),
            loose:   true,
            weather: (scene.weather, scene.palette.accent),
            nebula:  one(&scene.nebula),
            scenery: (one(&scene.planet), VIEW_SIZE / 2.0 + aside),
            rocks:   scene
                .rocks
                .map(|looks: Vec<Picture>| looks.iter().map(&mut one).collect()),
            enemies: scene
                .enemies
                .iter()
                .map(|frames: &[Picture; 3]| frames.iter().map(&mut one).collect())
                .collect(),
        }
    }

    /// Its rocks of one size, each look of them.
    pub fn rocks(&self, large: bool) -> &[Sprite] {
        &self.rocks[usize::from(large)]
    }
}

/// Every sprite of the game.
pub struct Art {
    pub stars_far:  Sprite,
    pub stars_near: Sprite,
    pub glow:       Vec<Sprite>,
    pub drone:      Sprite,
    pub debris:     Sprite,
    pub orb:        Vec<Sprite>,
    pub shield:     Sprite,
    pub repair:     Sprite,
    ascents:        [Sprite; Ascent::ALL.len()],
    ammo:           Sprite,
    heal:           Sprite,
    missile:        Vec<Sprite>,
    fire:           Vec<Vec<Sprite>>,
    weapons:        Vec<Sprite>,
    own_weapons:    Vec<Sprite>,
    ailments:       Vec<Sprite>,
    perks:          Vec<Sprite>,
    asteroid:       Vec<Sprite>,
    hourglass:      Vec<Sprite>,
    ships:          Vec<Vec<Sprite>>,
    turret:         Vec<Sprite>,
    mini_missile:   Vec<Sprite>,
    slug:           Vec<Sprite>,
    cryo:           Vec<Vec<Sprite>>,
    enemies:        Vec<Vec<Sprite>>,
    icons:          Vec<Sprite>,
    portal:         Vec<Vec<Sprite>>,
    hole:           Vec<Sprite>,
    mine:           Vec<Sprite>,
    rules:          Vec<Sprite>,
    pub darkness:   Sprite,
    pub font:       Font,
    serpent:        Vec<Vec<Sprite>>,
    relics:         Vec<Vec<Sprite>>,
    stops:          Vec<Vec<Sprite>>,
    crest:          Vec<Vec<Sprite>>,
    pub pedestal:   Sprite,
    pub shaft:      Sprite,
    places:         Vec<Place>,
    beyond:         Option<(u64, Place)>,
}

impl Art {
    pub fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        let sheets: Vec<TextureId> = SHEETS
            .iter()
            .map(|(png, _): &(&[u8], &str)| ctx.load_texture(png))
            .collect();
        let mut one = |name: &str| -> Sprite {
            let (sheet, region): (usize, TextureRegion) = find(name);
            Sprite::cut(sheets[sheet], region)
        };
        let places: Vec<Place> = THEMES
            .iter()
            .map(|theme: &Theme| Place::known(theme, &mut one))
            .collect();

        Self {
            ships: SHIPS.map(|names: [&str; DIRECTIONS]| names.map(&mut one).into()).into(),
            turret: TURRET.map(&mut one).into(),
            mini_missile: MINI_MISSILE.map(&mut one).into(),
            slug: SLUG.map(&mut one).into(),
            cryo: CRYO.map(|names: [&str; 3]| names.map(&mut one).into()).into(),
            shield: one(png!("shield")),
            repair: one(png!("icon_repair")),
            ascents: ASCENTS.map(&mut one),
            ammo: one(png!("icon_ammo")),
            enemies: ENEMIES.map(|names: [&str; 3]| names.map(&mut one).into()).into(),
            icons: ICONS.map(&mut one).into(),
            portal: PORTAL.map(|names: [&str; 3]| names.map(&mut one).into()).into(),
            hole: HOLE.map(&mut one).into(),
            mine: MINE.map(&mut one).into(),
            rules: RULES.map(&mut one).into(),
            darkness: one(png!("darkness")),
            font: Font::load(ctx),
            serpent: SERPENT_HEAD
                .into_iter()
                .chain(SERPENT_BODY)
                .chain([SERPENT_TAIL])
                .map(|names: [&str; DIRECTIONS]| names.map(&mut one).into())
                .collect(),
            relics: RELICS.map(|names: [&str; 4]| names.map(&mut one).into()).into(),
            stops: STOPS.map(|names: [&str; 4]| names.map(&mut one).into()).into(),
            crest: CREST.map(|names: [&str; DIRECTIONS]| names.map(&mut one).into()).into(),
            pedestal: one(png!("relic_pedestal")),
            shaft: one(png!("relic_shaft")),
            places,
            beyond: None,
            stars_far: one(png!("stars_far")),
            stars_near: one(png!("stars_near")),
            glow: GLOW.map(&mut one).into(),
            drone: one(png!("drone")),
            debris: one(png!("debris")),
            orb: ORB.map(&mut one).into(),
            missile: MISSILE.map(&mut one).into(),
            fire: FIRE.map(|names: [&str; 3]| names.map(&mut one).into()).into(),
            heal: one(png!("pickup_heal")),
            weapons: WEAPONS.map(&mut one).into(),
            own_weapons: OWN_WEAPONS.map(&mut one).into(),
            ailments: AILMENTS.map(&mut one).into(),
            perks: PERKS.map(&mut one).into(),
            asteroid: ASTEROID.map(&mut one).into(),
            hourglass: HOURGLASS.map(&mut one).into(),
        }
    }

    /// Goes wherever beyond known space `seed` leads to, or back home.
    pub fn explore(&mut self, ctx: &mut dyn GameContext<Action>, seed: Option<u64>) {
        let here: Option<u64> = self.beyond.as_ref().map(|(seed, _): &(u64, Place)| *seed);
        if here != seed {
            self.beyond = seed.map(|seed: u64| (seed, Place::beyond(seed, ctx)));
        }
    }

    /// Where `wave` is fought.
    pub fn place(&self, wave: u32) -> &Place {
        match &self.beyond {
            Some((_, place)) => place,
            None => &self.places[theme_of(wave)],
        }
    }

    /// The pictures of an enemy, as they are around here.
    fn frames(&self, kind: EnemyKind) -> &[Sprite] {
        let odd: Option<&Vec<Sprite>> = self
            .beyond
            .as_ref()
            .and_then(|(_, place): &(u64, Place)| place.enemies.get(kind as usize));
        odd.unwrap_or(&self.enemies[kind as usize])
    }

    /// The void serpent's head heading along `angle`, its jaws `gaping` from
    /// shut at 0 to roaring at 2.
    pub fn serpent_head(&self, gaping: usize, angle: f32) -> &Sprite {
        &self.serpent[gaping.min(2)][direction(angle)]
    }

    /// A stretch of the void serpent's body heading along `angle`, from the
    /// thickest at 0 to the thinnest at 2, or the sting of its tail at 3.
    pub fn serpent_body(&self, thinness: usize, angle: f32) -> &Sprite {
        &self.serpent[3 + thinness.min(3)][direction(angle)]
    }

    /// The icon of `relic`, glinting as `time` goes by if it `glints`.
    pub fn relic(&self, relic: Relic, time: f32, glints: bool) -> &Sprite {
        let frames: &[Sprite] = &self.relics[relic as usize];
        let frame: usize = if glints {
            (time * 7.0) as usize % frames.len()
        } else {
            0
        };
        &frames[frame]
    }

    /// A crest of a shockwave's front facing `angle`, in the `look`th of its
    /// looks, going round them.
    pub fn crest(&self, look: usize, angle: f32) -> &Sprite {
        &self.crest[look % CREST_LOOKS][direction(angle)]
    }

    /// The icon of `stop`, glinting as `time` goes by if it `glints`.
    pub fn stop(&self, stop: Stop, time: f32, glints: bool) -> &Sprite {
        let frames: &[Sprite] = &self.stops[stop as usize];
        let frame: usize = if glints {
            (time * 7.0) as usize % frames.len()
        } else {
            0
        };
        &frames[frame]
    }

    /// A black hole, as it spins with `time`.
    pub fn hole(&self, time: f32) -> &Sprite {
        &self.hole[(time.max(0.0) * 9.0) as usize % HOLE.len()]
    }

    pub fn rule(&self, rule: Rule) -> &Sprite {
        &self.rules[rule as usize]
    }

    /// A mine, with its light on or off.
    pub fn mine(&self, lit: bool) -> &Sprite {
        &self.mine[usize::from(lit)]
    }

    /// A ship turned towards `facing`.
    pub fn ship(&self, ship: Ship, facing: f32) -> &Sprite {
        &self.ships[ship as usize][direction(facing)]
    }

    /// A missile heading along `angle`.
    pub fn missile(&self, angle: f32) -> &Sprite {
        &self.missile[direction(angle)]
    }

    /// A piece of one.
    pub fn mini_missile(&self, angle: f32) -> &Sprite {
        &self.mini_missile[direction(angle)]
    }

    /// An engineer's turret, aiming at `angle`.
    pub fn turret(&self, angle: f32) -> &Sprite {
        &self.turret[direction(angle)]
    }

    pub fn slug(&self, angle: f32) -> &Sprite {
        &self.slug[direction(angle)]
    }

    /// Fire, from just lit at 0 to burnt out at 1, at each of its sizes.
    pub fn fire(&self, spent: f32, frozen: bool) -> &[Sprite] {
        let frames: &[Vec<Sprite>] = if frozen { &self.cryo } else { &self.fire };
        &frames[(spent.clamp(0.0, 0.99) * frames.len() as f32) as usize]
    }

    /// An enemy, mid-step or not.
    pub fn enemy(&self, kind: EnemyKind, stepping: bool) -> &Sprite {
        &self.frames(kind)[usize::from(stepping)]
    }

    /// An enemy in white.
    pub fn enemy_hit(&self, kind: EnemyKind) -> &Sprite {
        &self.frames(kind)[2]
    }

    pub fn icon(&self, upgrade: Upgrade) -> &Sprite {
        &self.icons[upgrade as usize]
    }

    pub fn ascent(&self, ascent: Ascent) -> &Sprite {
        &self.ascents[ascent as usize]
    }

    pub fn ailment(&self, ailment: Ailment) -> &Sprite {
        &self.ailments[ailment as usize]
    }

    pub fn perk(&self, perk: Perk) -> &Sprite {
        &self.perks[perk as usize]
    }

    /// What stands for a weapon.
    pub fn weapon(&self, weapon: WeaponType) -> &Sprite {
        match Ship::ALL.into_iter().position(|ship: Ship| ship.weapon() == weapon) {
            Some(ship) => &self.own_weapons[ship],
            None => self.pickup(PickupKind::Weapon(weapon)),
        }
    }

    /// What stands for tuning `weapon` a certain way.
    pub fn tuning(&self, weapon: WeaponType, tuning: Tuning) -> &Sprite {
        match tuning {
            Tuning::Damage => self.icon(Upgrade::PowerCore),
            Tuning::Supply if weapon.stats().ammo.is_infinite() => self.icon(Upgrade::Overclock),
            Tuning::Supply => &self.ammo,
        }
    }

    /// A portal, as it spins with `time`, at each of its sizes.
    pub fn portal(&self, time: f32) -> &[Sprite] {
        &self.portal[(time.max(0.0) * 16.0) as usize % PORTAL.len()]
    }

    /// An hourglass tumbling with `time`.
    pub fn hourglass(&self, time: f32) -> &Sprite {
        &self.hourglass[(time.max(0.0) * 18.0) as usize % HOURGLASS.len()]
    }

    /// An asteroid tumbling with `time`.
    pub fn asteroid(&self, time: f32) -> &Sprite {
        &self.asteroid[(time.max(0.0) * 12.0) as usize % ASTEROID.len()]
    }

    pub fn pickup(&self, kind: PickupKind) -> &Sprite {
        match kind {
            PickupKind::Heal => &self.heal,
            PickupKind::Weapon(weapon) => {
                let index: Option<usize> = WeaponType::PICKUPS.iter().position(|w: &WeaponType| *w == weapon);
                &self.weapons[index.unwrap_or_default()]
            }
        }
    }
}

/// Which of the pictures comes closest to facing `angle`.
fn direction(angle: f32) -> usize {
    (angle.rem_euclid(TAU) / TAU * DIRECTIONS as f32).round() as usize % DIRECTIONS
}

#[cfg(test)]
mod tests {
    use std::f32::consts::PI;

    use super::*;

    #[test]
    fn every_letter_drawn_for_a_face_is_loaded_with_it() {
        for (style, letters) in [(Style::Small, &LARGE_FONT), (Style::Tiny, &TINY_FONT)] {
            for c in (' '..='~').filter(|c: &char| !c.is_ascii_lowercase()) {
                assert_eq!(style.picture(c).is_some(), letters.contains(&c), "{style:?} {c:?}");
            }
        }
    }

    #[test]
    fn the_ship_turns_through_every_direction() {
        assert_eq!(direction(0.0), 0);
        assert_eq!(direction(PI / 2.0), DIRECTIONS / 4);
        assert_eq!(direction(-PI / 2.0), DIRECTIONS * 3 / 4);
        assert_eq!(direction(TAU - 0.01), 0);
    }

    #[test]
    fn enemies_look_about_as_big_as_they_are() {
        for kind in EnemyKind::ALL {
            let drawn: f32 = picture_size(ENEMIES[kind as usize][0]).x * PIXEL;
            assert!(
                (drawn - kind.stats().size).abs() <= 3.0 * PIXEL,
                "{kind:?} is drawn {drawn} wide"
            );
        }
    }

    #[test]
    fn no_icon_is_too_big_for_its_place() {
        for icon in ICONS
            .into_iter()
            .chain([png!("icon_repair"), png!("icon_ammo")].into_iter().chain(ASCENTS))
        {
            let size: Vec2 = picture_size(icon);
            assert!(size.x.max(size.y) <= ICON_PIXELS as f32, "{size:?}");
        }
    }

    #[test]
    fn every_picture_named_is_in_a_sheet_and_inside_it() {
        let flat =
            |rows: &[&[&'static str]]| -> Vec<&'static str> { rows.iter().flat_map(|r| r.iter().copied()).collect() };
        let mut names: Vec<&str> = Vec::new();
        names.extend(TURRET.into_iter().chain(HOURGLASS));
        names.extend(SHIPS.iter().flatten().copied().chain(ENEMIES.iter().flatten().copied()));
        names.extend(
            SERPENT_HEAD
                .iter()
                .chain(SERPENT_BODY.iter())
                .flatten()
                .copied()
                .chain(SERPENT_TAIL),
        );
        names.extend(RELICS.iter().flatten().copied().chain(PORTAL.iter().flatten().copied()));
        names.extend(CRYO.iter().chain(FIRE.iter()).flatten().copied());
        names.extend(flat(&[
            &ICONS,
            &HOLE,
            &MINE,
            &RULES,
            &GLOW,
            &ORB,
            &ASTEROID,
            &MISSILE,
            &MINI_MISSILE,
            &SLUG,
        ]));
        names.extend(flat(&[&AILMENTS, &PERKS, &OWN_WEAPONS, &WEAPONS]));
        names.extend(STOPS.iter().flatten().copied());
        names.extend(CREST.iter().flatten().copied());
        for theme in &THEMES {
            names.extend(
                [theme.nebula, theme.scenery]
                    .into_iter()
                    .chain(theme.small)
                    .chain(theme.large),
            );
        }
        names.extend([
            "shield",
            "icon_repair",
            "icon_ammo",
            ASCENTS[0],
            ASCENTS[1],
            "darkness",
            "relic_pedestal",
            "relic_shaft",
            "stars_far",
            "stars_near",
            "drone",
            "debris",
            "pickup_heal",
        ]);
        for name in names {
            let (sheet, region): (usize, TextureRegion) = find(name);
            let bounds: Vec2 = png_size(SHEETS[sheet].0);
            assert!(region.width > 0 && region.height > 0, "{name}");
            assert!(
                (region.x + region.width) as f32 <= bounds.x && (region.y + region.height) as f32 <= bounds.y,
                "{name} lies outside its sheet"
            );
        }
    }

    #[test]
    fn every_kind_owns_its_own_pictures() {
        for (index, kind) in EnemyKind::ALL.into_iter().enumerate() {
            assert_eq!(kind as usize, index);
        }
    }
}

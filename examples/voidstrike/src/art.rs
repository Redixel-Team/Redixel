use std::f32::consts::TAU;

use redixel::prelude::{Color, GameContext, TextureId, Vec2};

use crate::{
    common::{BOSS_EVERY, PIXEL, Rgb, VIEW_SIZE, from_angle, opaque},
    deck::Tuning,
    effects::Anim,
    enemy::{Ailment, EnemyKind},
    font::Style,
    game::Action,
    genesis::{Picture, Scene, Weather},
    quirk::Perk,
    relic::Relic,
    sector::Rule,
    ship::Ship,
    upgrade::Upgrade,
    weapon::WeaponType,
    world::PickupKind,
};

/// How many directions the ship and its missiles are drawn in.
const DIRECTIONS: usize = 16;

/// How many frames a shockwave's front has.
const CREST_FRAMES: usize = 4;

/// How many different looks a sector's small and large rocks have.
const SMALL_ROCKS: usize = 4;
const LARGE_ROCKS: usize = 2;

macro_rules! png {
    ($name:literal) => {
        include_bytes!(concat!("../assets/sprites/", $name, ".png"))
    };
}

macro_rules! font {
    ($name:literal) => {
        include_bytes!(concat!("../assets/font/", $name, ".png"))
    };
}

/// Each letter of the larger face, a pixel for each of its dots.
const LARGE_FONT: [(char, &[u8]); 48] = [
    ('!', font!("large_21")),
    ('%', font!("large_25")),
    ('(', font!("large_28")),
    (')', font!("large_29")),
    ('+', font!("large_2b")),
    (',', font!("large_2c")),
    ('-', font!("large_2d")),
    ('.', font!("large_2e")),
    ('/', font!("large_2f")),
    ('0', font!("large_30")),
    ('1', font!("large_31")),
    ('2', font!("large_32")),
    ('3', font!("large_33")),
    ('4', font!("large_34")),
    ('5', font!("large_35")),
    ('6', font!("large_36")),
    ('7', font!("large_37")),
    ('8', font!("large_38")),
    ('9', font!("large_39")),
    (':', font!("large_3a")),
    ('<', font!("large_3c")),
    ('>', font!("large_3e")),
    ('A', font!("large_41")),
    ('B', font!("large_42")),
    ('C', font!("large_43")),
    ('D', font!("large_44")),
    ('E', font!("large_45")),
    ('F', font!("large_46")),
    ('G', font!("large_47")),
    ('H', font!("large_48")),
    ('I', font!("large_49")),
    ('J', font!("large_4a")),
    ('K', font!("large_4b")),
    ('L', font!("large_4c")),
    ('M', font!("large_4d")),
    ('N', font!("large_4e")),
    ('O', font!("large_4f")),
    ('P', font!("large_50")),
    ('Q', font!("large_51")),
    ('R', font!("large_52")),
    ('S', font!("large_53")),
    ('T', font!("large_54")),
    ('U', font!("large_55")),
    ('V', font!("large_56")),
    ('W', font!("large_57")),
    ('X', font!("large_58")),
    ('Y', font!("large_59")),
    ('Z', font!("large_5a")),
];

/// Each letter of the smaller face.
const TINY_FONT: [(char, &[u8]); 48] = [
    ('!', font!("tiny_21")),
    ('%', font!("tiny_25")),
    ('(', font!("tiny_28")),
    (')', font!("tiny_29")),
    ('+', font!("tiny_2b")),
    (',', font!("tiny_2c")),
    ('-', font!("tiny_2d")),
    ('.', font!("tiny_2e")),
    ('/', font!("tiny_2f")),
    ('0', font!("tiny_30")),
    ('1', font!("tiny_31")),
    ('2', font!("tiny_32")),
    ('3', font!("tiny_33")),
    ('4', font!("tiny_34")),
    ('5', font!("tiny_35")),
    ('6', font!("tiny_36")),
    ('7', font!("tiny_37")),
    ('8', font!("tiny_38")),
    ('9', font!("tiny_39")),
    (':', font!("tiny_3a")),
    ('<', font!("tiny_3c")),
    ('>', font!("tiny_3e")),
    ('A', font!("tiny_41")),
    ('B', font!("tiny_42")),
    ('C', font!("tiny_43")),
    ('D', font!("tiny_44")),
    ('E', font!("tiny_45")),
    ('F', font!("tiny_46")),
    ('G', font!("tiny_47")),
    ('H', font!("tiny_48")),
    ('I', font!("tiny_49")),
    ('J', font!("tiny_4a")),
    ('K', font!("tiny_4b")),
    ('L', font!("tiny_4c")),
    ('M', font!("tiny_4d")),
    ('N', font!("tiny_4e")),
    ('O', font!("tiny_4f")),
    ('P', font!("tiny_50")),
    ('Q', font!("tiny_51")),
    ('R', font!("tiny_52")),
    ('S', font!("tiny_53")),
    ('T', font!("tiny_54")),
    ('U', font!("tiny_55")),
    ('V', font!("tiny_56")),
    ('W', font!("tiny_57")),
    ('X', font!("tiny_58")),
    ('Y', font!("tiny_59")),
    ('Z', font!("tiny_5a")),
];

/// Each row a letter of the larger face can have, but an empty one: lit as the
/// bits of its place in the list, plus one, say.
const FONT_ROWS: [&[u8]; 31] = [
    font!("row_01"),
    font!("row_02"),
    font!("row_03"),
    font!("row_04"),
    font!("row_05"),
    font!("row_06"),
    font!("row_07"),
    font!("row_08"),
    font!("row_09"),
    font!("row_10"),
    font!("row_11"),
    font!("row_12"),
    font!("row_13"),
    font!("row_14"),
    font!("row_15"),
    font!("row_16"),
    font!("row_17"),
    font!("row_18"),
    font!("row_19"),
    font!("row_20"),
    font!("row_21"),
    font!("row_22"),
    font!("row_23"),
    font!("row_24"),
    font!("row_25"),
    font!("row_26"),
    font!("row_27"),
    font!("row_28"),
    font!("row_29"),
    font!("row_30"),
    font!("row_31"),
];

/// Each [`Ship`], turning clockwise from facing right.
const SHIPS: [[&[u8]; DIRECTIONS]; Ship::ALL.len()] = [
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
];

/// Each [`EnemyKind`], as two frames of crawling and a white silhouette.
const ENEMIES: [[&[u8]; 3]; EnemyKind::ALL.len()] = [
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
const ICONS: [&[u8]; Upgrade::ALL.len()] = [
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
];

/// A portal, as it spins, at each of its sizes.
const PORTAL: [[&[u8]; 3]; 8] = [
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
const HOLE: [&[u8]; 4] = [png!("hole_0"), png!("hole_1"), png!("hole_2"), png!("hole_3")];

/// A mine, with its light off and on.
const MINE: [&[u8]; 2] = [png!("mine_0"), png!("mine_1")];

/// What stands for each [`Rule`].
const RULES: [&[u8]; Rule::ALL.len()] = [
    png!("rule_ice"),
    png!("rule_storm"),
    png!("rule_mines"),
    png!("rule_swarm"),
    png!("rule_darkness"),
    png!("rule_blackhole"),
];

/// Pieces of a shockwave's front, a frame at a time, heading each of the ways a
/// ship can.
const CREST: [[&[u8]; DIRECTIONS]; CREST_FRAMES] = [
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

/// A streak of light, heading each of the ways a ship can.
const STREAK: [&[u8]; DIRECTIONS] = [
    png!("fx_streak_00"),
    png!("fx_streak_01"),
    png!("fx_streak_02"),
    png!("fx_streak_03"),
    png!("fx_streak_04"),
    png!("fx_streak_05"),
    png!("fx_streak_06"),
    png!("fx_streak_07"),
    png!("fx_streak_08"),
    png!("fx_streak_09"),
    png!("fx_streak_10"),
    png!("fx_streak_11"),
    png!("fx_streak_12"),
    png!("fx_streak_13"),
    png!("fx_streak_14"),
    png!("fx_streak_15"),
];

/// The heart of a huge blast, from the flash to the last of its fire.
const NOVA: [&[u8]; 7] = [
    png!("fx_nova_0"),
    png!("fx_nova_1"),
    png!("fx_nova_2"),
    png!("fx_nova_3"),
    png!("fx_nova_4"),
    png!("fx_nova_5"),
    png!("fx_nova_6"),
];

/// A billow of smoke, swelling and coming apart.
const PUFF: [&[u8]; 6] = [
    png!("fx_puff_0"),
    png!("fx_puff_1"),
    png!("fx_puff_2"),
    png!("fx_puff_3"),
    png!("fx_puff_4"),
    png!("fx_puff_5"),
];

/// A column of fire bursting up and dying down.
const PILLAR: [&[u8]; 6] = [
    png!("fx_pillar_0"),
    png!("fx_pillar_1"),
    png!("fx_pillar_2"),
    png!("fx_pillar_3"),
    png!("fx_pillar_4"),
    png!("fx_pillar_5"),
];

/// Cracks running out from where something hit the ground.
const CRACK: [&[u8]; 6] = [
    png!("fx_crack_0"),
    png!("fx_crack_1"),
    png!("fx_crack_2"),
    png!("fx_crack_3"),
    png!("fx_crack_4"),
    png!("fx_crack_5"),
];

/// A column of void energy erupting and falling apart.
const VOID: [&[u8]; 6] = [
    png!("fx_void_0"),
    png!("fx_void_1"),
    png!("fx_void_2"),
    png!("fx_void_3"),
    png!("fx_void_4"),
    png!("fx_void_5"),
];

/// What keeps moving while it lasts, a frame at a time: the mark a leaping boss
/// locks onto, a tongue of fire, a safe dome, the end of a jet, a disk of matter
/// whirling into a black hole, and a canister of poison tumbling.
const RETICLE: [&[u8]; 4] = [
    png!("fx_reticle_0"),
    png!("fx_reticle_1"),
    png!("fx_reticle_2"),
    png!("fx_reticle_3"),
];
const FLAME: [&[u8]; 6] = [
    png!("fx_flame_0"),
    png!("fx_flame_1"),
    png!("fx_flame_2"),
    png!("fx_flame_3"),
    png!("fx_flame_4"),
    png!("fx_flame_5"),
];
const DOME: [&[u8]; 4] = [
    png!("fx_dome_0"),
    png!("fx_dome_1"),
    png!("fx_dome_2"),
    png!("fx_dome_3"),
];
const SPLASH: [&[u8]; 4] = [
    png!("fx_splash_0"),
    png!("fx_splash_1"),
    png!("fx_splash_2"),
    png!("fx_splash_3"),
];
const ACCRETION: [&[u8]; 8] = [
    png!("fx_accretion_0"),
    png!("fx_accretion_1"),
    png!("fx_accretion_2"),
    png!("fx_accretion_3"),
    png!("fx_accretion_4"),
    png!("fx_accretion_5"),
    png!("fx_accretion_6"),
    png!("fx_accretion_7"),
];
const CANISTER: [&[u8]; 4] = [
    png!("fx_canister_0"),
    png!("fx_canister_1"),
    png!("fx_canister_2"),
    png!("fx_canister_3"),
];

/// Cracks in the ground opening, a few of them, each a frame at a time.
const FISSURE: [[&[u8]; 4]; 3] = [
    [
        png!("fx_fissure_0_0"),
        png!("fx_fissure_0_1"),
        png!("fx_fissure_0_2"),
        png!("fx_fissure_0_3"),
    ],
    [
        png!("fx_fissure_1_0"),
        png!("fx_fissure_1_1"),
        png!("fx_fissure_1_2"),
        png!("fx_fissure_1_3"),
    ],
    [
        png!("fx_fissure_2_0"),
        png!("fx_fissure_2_1"),
        png!("fx_fissure_2_2"),
        png!("fx_fissure_2_3"),
    ],
];

/// The same, torn open by a boss, void light pouring out.
const RIFT: [[&[u8]; 4]; 3] = [
    [
        png!("fx_rift_0_0"),
        png!("fx_rift_0_1"),
        png!("fx_rift_0_2"),
        png!("fx_rift_0_3"),
    ],
    [
        png!("fx_rift_1_0"),
        png!("fx_rift_1_1"),
        png!("fx_rift_1_2"),
        png!("fx_rift_1_3"),
    ],
    [
        png!("fx_rift_2_0"),
        png!("fx_rift_2_1"),
        png!("fx_rift_2_2"),
        png!("fx_rift_2_3"),
    ],
];

/// A stretch of a plasma jet, a frame at a time, heading each of the ways a ship
/// can.
const JET: [[&[u8]; DIRECTIONS]; 4] = [
    [
        png!("fx_jet_0_00"),
        png!("fx_jet_0_01"),
        png!("fx_jet_0_02"),
        png!("fx_jet_0_03"),
        png!("fx_jet_0_04"),
        png!("fx_jet_0_05"),
        png!("fx_jet_0_06"),
        png!("fx_jet_0_07"),
        png!("fx_jet_0_08"),
        png!("fx_jet_0_09"),
        png!("fx_jet_0_10"),
        png!("fx_jet_0_11"),
        png!("fx_jet_0_12"),
        png!("fx_jet_0_13"),
        png!("fx_jet_0_14"),
        png!("fx_jet_0_15"),
    ],
    [
        png!("fx_jet_1_00"),
        png!("fx_jet_1_01"),
        png!("fx_jet_1_02"),
        png!("fx_jet_1_03"),
        png!("fx_jet_1_04"),
        png!("fx_jet_1_05"),
        png!("fx_jet_1_06"),
        png!("fx_jet_1_07"),
        png!("fx_jet_1_08"),
        png!("fx_jet_1_09"),
        png!("fx_jet_1_10"),
        png!("fx_jet_1_11"),
        png!("fx_jet_1_12"),
        png!("fx_jet_1_13"),
        png!("fx_jet_1_14"),
        png!("fx_jet_1_15"),
    ],
    [
        png!("fx_jet_2_00"),
        png!("fx_jet_2_01"),
        png!("fx_jet_2_02"),
        png!("fx_jet_2_03"),
        png!("fx_jet_2_04"),
        png!("fx_jet_2_05"),
        png!("fx_jet_2_06"),
        png!("fx_jet_2_07"),
        png!("fx_jet_2_08"),
        png!("fx_jet_2_09"),
        png!("fx_jet_2_10"),
        png!("fx_jet_2_11"),
        png!("fx_jet_2_12"),
        png!("fx_jet_2_13"),
        png!("fx_jet_2_14"),
        png!("fx_jet_2_15"),
    ],
    [
        png!("fx_jet_3_00"),
        png!("fx_jet_3_01"),
        png!("fx_jet_3_02"),
        png!("fx_jet_3_03"),
        png!("fx_jet_3_04"),
        png!("fx_jet_3_05"),
        png!("fx_jet_3_06"),
        png!("fx_jet_3_07"),
        png!("fx_jet_3_08"),
        png!("fx_jet_3_09"),
        png!("fx_jet_3_10"),
        png!("fx_jet_3_11"),
        png!("fx_jet_3_12"),
        png!("fx_jet_3_13"),
        png!("fx_jet_3_14"),
        png!("fx_jet_3_15"),
    ],
];

/// A wraith chasing the ships, a frame at a time, heading each of the ways a
/// ship can.
const SEEKER: [[&[u8]; DIRECTIONS]; 2] = [
    [
        png!("fx_seeker_0_00"),
        png!("fx_seeker_0_01"),
        png!("fx_seeker_0_02"),
        png!("fx_seeker_0_03"),
        png!("fx_seeker_0_04"),
        png!("fx_seeker_0_05"),
        png!("fx_seeker_0_06"),
        png!("fx_seeker_0_07"),
        png!("fx_seeker_0_08"),
        png!("fx_seeker_0_09"),
        png!("fx_seeker_0_10"),
        png!("fx_seeker_0_11"),
        png!("fx_seeker_0_12"),
        png!("fx_seeker_0_13"),
        png!("fx_seeker_0_14"),
        png!("fx_seeker_0_15"),
    ],
    [
        png!("fx_seeker_1_00"),
        png!("fx_seeker_1_01"),
        png!("fx_seeker_1_02"),
        png!("fx_seeker_1_03"),
        png!("fx_seeker_1_04"),
        png!("fx_seeker_1_05"),
        png!("fx_seeker_1_06"),
        png!("fx_seeker_1_07"),
        png!("fx_seeker_1_08"),
        png!("fx_seeker_1_09"),
        png!("fx_seeker_1_10"),
        png!("fx_seeker_1_11"),
        png!("fx_seeker_1_12"),
        png!("fx_seeker_1_13"),
        png!("fx_seeker_1_14"),
        png!("fx_seeker_1_15"),
    ],
];

/// The void serpent's head, its jaws shut, open and roaring, heading each of
/// the ways a ship can.
const SERPENT_HEAD: [[&[u8]; DIRECTIONS]; 3] = [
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
const SERPENT_BODY: [[&[u8]; DIRECTIONS]; 3] = [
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
const SERPENT_TAIL: [&[u8]; DIRECTIONS] = [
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
const RELICS: [[&[u8]; 4]; Relic::ALL.len()] = [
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
];

/// Scrap that orbits a shielded ship, tumbling.
const SCRAP: [&[u8]; 4] = [
    png!("fx_scrap_0"),
    png!("fx_scrap_1"),
    png!("fx_scrap_2"),
    png!("fx_scrap_3"),
];

/// A glow, at each of its sizes.
const GLOW: [&[u8]; 9] = [
    png!("glow_7"),
    png!("glow_11"),
    png!("glow_15"),
    png!("glow_19"),
    png!("glow_23"),
    png!("glow_27"),
    png!("glow"),
    png!("glow_39"),
    png!("glow_47"),
];

/// A ball of energy, at each of its sizes.
const ORB: [&[u8]; 7] = [
    png!("orb_3"),
    png!("orb_5"),
    png!("orb_7"),
    png!("orb"),
    png!("orb_11"),
    png!("orb_13"),
    png!("orb_17"),
];

/// An asteroid, tumbling.
const ASTEROID: [&[u8]; 4] = [
    png!("asteroid_0"),
    png!("asteroid_1"),
    png!("asteroid_2"),
    png!("asteroid_3"),
];

/// A missile, turning clockwise from facing right.
const MISSILE: [&[u8]; DIRECTIONS] = [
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
const MINI_MISSILE: [&[u8]; DIRECTIONS] = [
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
const SLUG: [&[u8]; DIRECTIONS] = [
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
const CRYO: [[&[u8]; 3]; 4] = [
    [png!("cryo_0"), png!("cryo_medium_0"), png!("cryo_large_0")],
    [png!("cryo_1"), png!("cryo_medium_1"), png!("cryo_large_1")],
    [png!("cryo_2"), png!("cryo_medium_2"), png!("cryo_large_2")],
    [png!("cryo_3"), png!("cryo_medium_3"), png!("cryo_large_3")],
];

/// A lick of fire, burning out, at each of its sizes.
const FIRE: [[&[u8]; 3]; 4] = [
    [png!("fire_0"), png!("fire_medium_0"), png!("fire_large_0")],
    [png!("fire_1"), png!("fire_medium_1"), png!("fire_large_1")],
    [png!("fire_2"), png!("fire_medium_2"), png!("fire_large_2")],
    [png!("fire_3"), png!("fire_medium_3"), png!("fire_large_3")],
];

/// What stands for each [`Ailment`].
const AILMENTS: [&[u8]; Ailment::ALL.len()] = [
    png!("ailment_burn"),
    png!("ailment_chill"),
    png!("ailment_stun"),
    png!("ailment_venom"),
];

/// What stands for each [`Perk`].
const PERKS: [&[u8]; Perk::ALL.len()] = [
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
const OWN_WEAPONS: [&[u8]; Ship::ALL.len()] = [png!("weapon_pulse"), png!("weapon_hammer"), png!("weapon_needle")];

/// The capsule each of [`WeaponType::PICKUPS`] comes in.
const WEAPONS: [&[u8]; WeaponType::PICKUPS.len()] = [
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
    nebula:   &'static [u8],
    scenery:  &'static [u8],
    small:    [&'static [u8]; SMALL_ROCKS],
    large:    [&'static [u8]; LARGE_ROCKS],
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

/// A loaded image, and the size it is drawn at.
pub struct Sprite {
    pub texture: TextureId,
    pub size:    Vec2,
}

impl Sprite {
    fn load(ctx: &mut dyn GameContext<Action>, png: &[u8]) -> Self {
        Self {
            texture: ctx.load_texture(png),
            size:    png_size(png) * PIXEL,
        }
    }
}

/// What keeps moving while it lasts, drawn a frame at a time round and round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loop {
    Reticle,
    Flame,
    Dome,
    Splash,
    Accretion,
    Canister,
}

/// The letters of the game's two faces, each a pixel for each of its dots, and
/// each row a letter of the larger face can have, by the bits lit in it.
pub struct Font {
    large: Vec<Option<Sprite>>,
    tiny:  Vec<Option<Sprite>>,
    rows:  Vec<Sprite>,
}

impl Font {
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

/// The pictures of a face's letters, by their codes.
fn letters(files: &[(char, &[u8])], one: &mut impl FnMut(&[u8]) -> Sprite) -> Vec<Option<Sprite>> {
    let mut face: Vec<Option<Sprite>> = (0..128).map(|_: usize| None).collect();
    for &(c, png) in files {
        face[c as usize] = Some(one(png));
    }
    face
}

/// The width and height a PNG's header gives.
fn png_size(png: &[u8]) -> Vec2 {
    let field = |at: usize| -> f32 { u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as f32 };
    Vec2::new(field(16), field(20))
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
    fn known(theme: &Theme, ctx: &mut dyn GameContext<Action>) -> Self {
        let (x, y): (f32, f32) = theme.planet;
        let mut one = |png: &[u8]| -> Sprite { Sprite::load(ctx, png) };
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
        let sizes: [(usize, usize); EnemyKind::ALL.len()] = ENEMIES.map(|pngs: [&[u8]; 3]| {
            let size: Vec2 = png_size(pngs[0]);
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
    ammo:           Sprite,
    heal:           Sprite,
    missile:        Vec<Sprite>,
    fire:           Vec<Vec<Sprite>>,
    weapons:        Vec<Sprite>,
    own_weapons:    Vec<Sprite>,
    ailments:       Vec<Sprite>,
    perks:          Vec<Sprite>,
    asteroid:       Vec<Sprite>,
    ships:          Vec<Vec<Sprite>>,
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
    crest:          Vec<Vec<Sprite>>,
    loops:          Vec<Vec<Sprite>>,
    fissure:        Vec<Vec<Sprite>>,
    rift:           Vec<Vec<Sprite>>,
    jet:            Vec<Vec<Sprite>>,
    seeker:         Vec<Vec<Sprite>>,
    serpent:        Vec<Vec<Sprite>>,
    relics:         Vec<Vec<Sprite>>,
    scrap:          Vec<Sprite>,
    pub pedestal:   Sprite,
    pub shaft:      Sprite,
    pub shadow:     Sprite,
    pub eye:        Sprite,
    anims:          Vec<Vec<Sprite>>,
    places:         Vec<Place>,
    beyond:         Option<(u64, Place)>,
}

impl Art {
    pub fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        let places: Vec<Place> = THEMES.iter().map(|theme: &Theme| Place::known(theme, ctx)).collect();
        let mut one = |png: &[u8]| -> Sprite { Sprite::load(ctx, png) };

        Self {
            ships: SHIPS.map(|pngs: [&[u8]; DIRECTIONS]| pngs.map(&mut one).into()).into(),
            mini_missile: MINI_MISSILE.map(&mut one).into(),
            slug: SLUG.map(&mut one).into(),
            cryo: CRYO.map(|pngs: [&[u8]; 3]| pngs.map(&mut one).into()).into(),
            shield: one(png!("shield")),
            repair: one(png!("icon_repair")),
            ammo: one(png!("icon_ammo")),
            enemies: ENEMIES.map(|pngs: [&[u8]; 3]| pngs.map(&mut one).into()).into(),
            icons: ICONS.map(&mut one).into(),
            portal: PORTAL.map(|pngs: [&[u8]; 3]| pngs.map(&mut one).into()).into(),
            hole: HOLE.map(&mut one).into(),
            mine: MINE.map(&mut one).into(),
            rules: RULES.map(&mut one).into(),
            darkness: one(png!("darkness")),
            font: Font {
                large: letters(&LARGE_FONT, &mut one),
                tiny:  letters(&TINY_FONT, &mut one),
                rows:  FONT_ROWS.map(&mut one).into(),
            },
            crest: CREST.map(|pngs: [&[u8]; DIRECTIONS]| pngs.map(&mut one).into()).into(),
            anims: vec![
                NOVA.map(&mut one).into(),
                PUFF.map(&mut one).into(),
                PILLAR.map(&mut one).into(),
                STREAK.map(&mut one).into(),
                CRACK.map(&mut one).into(),
                VOID.map(&mut one).into(),
                SPLASH.map(&mut one).into(),
            ],
            loops: vec![
                RETICLE.map(&mut one).into(),
                FLAME.map(&mut one).into(),
                DOME.map(&mut one).into(),
                SPLASH.map(&mut one).into(),
                ACCRETION.map(&mut one).into(),
                CANISTER.map(&mut one).into(),
            ],
            fissure: FISSURE.map(|pngs: [&[u8]; 4]| pngs.map(&mut one).into()).into(),
            rift: RIFT.map(|pngs: [&[u8]; 4]| pngs.map(&mut one).into()).into(),
            jet: JET.map(|pngs: [&[u8]; DIRECTIONS]| pngs.map(&mut one).into()).into(),
            seeker: SEEKER.map(|pngs: [&[u8]; DIRECTIONS]| pngs.map(&mut one).into()).into(),
            serpent: SERPENT_HEAD
                .into_iter()
                .chain(SERPENT_BODY)
                .chain([SERPENT_TAIL])
                .map(|pngs: [&[u8]; DIRECTIONS]| pngs.map(&mut one).into())
                .collect(),
            relics: RELICS.map(|pngs: [&[u8]; 4]| pngs.map(&mut one).into()).into(),
            scrap: SCRAP.map(&mut one).into(),
            pedestal: one(png!("relic_pedestal")),
            shaft: one(png!("relic_shaft")),
            shadow: one(png!("fx_shadow")),
            eye: one(png!("fx_eye")),
            places,
            beyond: None,
            stars_far: one(png!("stars_far")),
            stars_near: one(png!("stars_near")),
            glow: GLOW.map(&mut one).into(),
            drone: one(png!("drone")),
            debris: one(png!("debris")),
            orb: ORB.map(&mut one).into(),
            missile: MISSILE.map(&mut one).into(),
            fire: FIRE.map(|pngs: [&[u8]; 3]| pngs.map(&mut one).into()).into(),
            heal: one(png!("pickup_heal")),
            weapons: WEAPONS.map(&mut one).into(),
            own_weapons: OWN_WEAPONS.map(&mut one).into(),
            ailments: AILMENTS.map(&mut one).into(),
            perks: PERKS.map(&mut one).into(),
            asteroid: ASTEROID.map(&mut one).into(),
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

    /// A piece of a shockwave's front heading along `angle`, as it looks `frame`.
    pub fn crest(&self, frame: usize, angle: f32) -> &Sprite {
        &self.crest[frame % CREST_FRAMES][direction(angle)]
    }

    /// How `anim` looks with `spent` of it gone, from 0 to 1, heading along
    /// `angle` if it heads anywhere.
    pub fn anim(&self, anim: Anim, spent: f32, angle: f32) -> &Sprite {
        let frames: &[Sprite] = &self.anims[anim as usize];
        match anim {
            Anim::Streak => &frames[direction(angle)],
            _ => &frames[(spent.clamp(0.0, 0.99) * frames.len() as f32) as usize],
        }
    }

    /// How `which` looks at `time`, going round `fps` frames a second, `seed`
    /// putting it at a different point of the round from others like it.
    pub fn looped(&self, which: Loop, time: f32, fps: f32, seed: usize) -> &Sprite {
        let frames: &[Sprite] = &self.loops[which as usize];
        &frames[((time.max(0.0) * fps) as usize + seed) % frames.len()]
    }

    /// The `variant` of a crack in the ground, `open` of the way open, from 0 to 1:
    /// glowing with fire, or with void light if `void`.
    pub fn fissure(&self, void: bool, variant: usize, open: f32) -> &Sprite {
        let shapes: &[Vec<Sprite>] = if void { &self.rift } else { &self.fissure };
        let frames: &[Sprite] = &shapes[variant % shapes.len()];
        &frames[(open.clamp(0.0, 0.99) * frames.len() as f32) as usize]
    }

    /// A stretch of a plasma jet heading along `angle`, as it looks `frame`.
    pub fn jet(&self, frame: usize, angle: f32) -> &Sprite {
        &self.jet[frame % self.jet.len()][direction(angle)]
    }

    /// A wraith heading along `angle`, as it looks `frame`.
    pub fn seeker(&self, frame: usize, angle: f32) -> &Sprite {
        &self.seeker[frame % self.seeker.len()][direction(angle)]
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

    /// A piece of scrap tumbling, as it looks at `time`.
    pub fn scrap(&self, time: f32, seed: usize) -> &Sprite {
        &self.scrap[((time * 10.0) as usize + seed) % self.scrap.len()]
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
    fn the_ship_turns_through_every_direction() {
        assert_eq!(direction(0.0), 0);
        assert_eq!(direction(PI / 2.0), DIRECTIONS / 4);
        assert_eq!(direction(-PI / 2.0), DIRECTIONS * 3 / 4);
        assert_eq!(direction(TAU - 0.01), 0);
    }

    #[test]
    fn enemies_look_about_as_big_as_they_are() {
        for kind in EnemyKind::ALL {
            let drawn: f32 = png_size(ENEMIES[kind as usize][0]).x * PIXEL;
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
            .chain([png!("icon_repair") as &[u8], png!("icon_ammo")])
        {
            let size: Vec2 = png_size(icon);
            assert!(size.x.max(size.y) <= ICON_PIXELS as f32, "{size:?}");
        }
    }

    #[test]
    fn every_kind_owns_its_own_pictures() {
        for (index, kind) in EnemyKind::ALL.into_iter().enumerate() {
            assert_eq!(kind as usize, index);
        }
    }
}

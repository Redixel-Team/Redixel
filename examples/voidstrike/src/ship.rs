use crate::{common::Rgb, weapon::WeaponType};

/// What the player flies, chosen before each run.
///
/// - `Vanguard`: balanced, with a burst of speed.
/// - `Bulwark`: slow and tough, behind a shield it can ram with.
/// - `Phantom`: fast and fragile, and able to warp.
/// - `Sentinel`: holds its ground in a dome no enemy shot gets into.
/// - `Engineer`: leaves a turret behind to fight for it.
/// - `Lamprey`: pulls enemies in and feeds on them.
/// - `Chrono`: slows time down around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Ship {
    #[default]
    Vanguard,
    Bulwark,
    Phantom,
    Sentinel,
    Engineer,
    Lamprey,
    Chrono,
}

pub struct ShipStats {
    pub health: f32,
    pub speed:  f32,
    pub color:  Rgb,
}

impl Ship {
    pub const ALL: [Ship; 7] = [
        Ship::Vanguard,
        Ship::Bulwark,
        Ship::Phantom,
        Ship::Sentinel,
        Ship::Engineer,
        Ship::Lamprey,
        Ship::Chrono,
    ];

    /// The balance table.
    pub fn stats(self) -> ShipStats {
        match self {
            Ship::Vanguard => ShipStats {
                health: 100.0,
                speed:  340.0,
                color:  (122, 202, 255),
            },
            Ship::Bulwark => ShipStats {
                health: 160.0,
                speed:  280.0,
                color:  (255, 190, 90),
            },
            Ship::Phantom => ShipStats {
                health: 50.0,
                speed:  365.0,
                color:  (210, 130, 255),
            },
            Ship::Sentinel => ShipStats {
                health: 120.0,
                speed:  300.0,
                color:  (90, 235, 195),
            },
            Ship::Engineer => ShipStats {
                health: 100.0,
                speed:  315.0,
                color:  (250, 225, 90),
            },
            Ship::Lamprey => ShipStats {
                health: 90.0,
                speed:  345.0,
                color:  (255, 100, 160),
            },
            Ship::Chrono => ShipStats {
                health: 75.0,
                speed:  335.0,
                color:  (215, 225, 245),
            },
        }
    }

    /// The weapon it comes with, which never runs out.
    pub fn weapon(self) -> WeaponType {
        match self {
            Ship::Vanguard => WeaponType::Pulse,
            Ship::Bulwark => WeaponType::Hammer,
            Ship::Phantom => WeaponType::Needle,
            Ship::Sentinel => WeaponType::Cutter,
            Ship::Engineer => WeaponType::Welder,
            Ship::Lamprey => WeaponType::Barb,
            Ship::Chrono => WeaponType::Echo,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ship::Vanguard => "VANGUARD",
            Ship::Bulwark => "BULWARK",
            Ship::Phantom => "PHANTOM",
            Ship::Sentinel => "SENTINEL",
            Ship::Engineer => "ENGINEER",
            Ship::Lamprey => "LAMPREY",
            Ship::Chrono => "CHRONO",
        }
    }

    /// What kind of ship it is, in a few words.
    pub fn summary(self) -> &'static str {
        match self {
            Ship::Vanguard => "BALANCED FIGHTER",
            Ship::Bulwark => "SLOW AND TOUGH",
            Ship::Phantom => "FAST AND FRAGILE",
            Ship::Sentinel => "HOLDS ITS GROUND",
            Ship::Engineer => "NEVER ALONE",
            Ship::Lamprey => "FEEDS ON ENEMIES",
            Ship::Chrono => "BENDS TIME",
        }
    }

    /// What the space bar does.
    pub fn ability(self) -> &'static str {
        match self {
            Ship::Vanguard => "BOOST",
            Ship::Bulwark => "RAMMING SHIELD",
            Ship::Phantom => "WARP JUMP",
            Ship::Sentinel => "DOME",
            Ship::Engineer => "TURRET",
            Ship::Lamprey => "LEECH PULSE",
            Ship::Chrono => "TIME FIELD",
        }
    }
}

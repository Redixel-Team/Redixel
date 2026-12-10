use crate::{common::Rgb, weapon::WeaponType};

/// What the player flies, chosen before each run.
///
/// - `Vanguard`: balanced, with a burst of speed.
/// - `Bulwark`: slow and tough, behind a shield it can ram with.
/// - `Phantom`: fast and fragile, and able to warp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Ship {
    #[default]
    Vanguard,
    Bulwark,
    Phantom,
}

pub struct ShipStats {
    pub health: f32,
    pub speed:  f32,
    pub color:  Rgb,
}

impl Ship {
    pub const ALL: [Ship; 3] = [Ship::Vanguard, Ship::Bulwark, Ship::Phantom];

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
        }
    }

    /// The weapon it comes with, which never runs out.
    pub fn weapon(self) -> WeaponType {
        match self {
            Ship::Vanguard => WeaponType::Pulse,
            Ship::Bulwark => WeaponType::Hammer,
            Ship::Phantom => WeaponType::Needle,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ship::Vanguard => "VANGUARD",
            Ship::Bulwark => "BULWARK",
            Ship::Phantom => "PHANTOM",
        }
    }

    /// What kind of ship it is, in a few words.
    pub fn summary(self) -> &'static str {
        match self {
            Ship::Vanguard => "BALANCED FIGHTER",
            Ship::Bulwark => "SLOW AND TOUGH",
            Ship::Phantom => "FAST AND FRAGILE",
        }
    }

    /// What the space bar does.
    pub fn ability(self) -> &'static str {
        match self {
            Ship::Vanguard => "BOOST",
            Ship::Bulwark => "RAMMING SHIELD",
            Ship::Phantom => "WARP JUMP",
        }
    }
}

use crate::{
    common::{Rgb, Rng},
    weapon::{Bullet, WeaponType},
};

/// How hard shots that seek turn, how often those that bounce do, and how many
/// enemies those that pierce go through.
const TURN: f32 = 3.5;
const BOUNCES: u32 = 2;
const PIERCE: u32 = 2;

/// How far shots explode, and the share of their damage that does.
const BLAST: f32 = 60.0;
const BLAST_SHARE: f32 = 0.5;

/// What a weapon found far away does that it usually does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Perk {
    Seeking,
    Ricochet,
    Piercing,
    Burning,
    Freezing,
    Venomous,
    Explosive,
    Arcing,
}

impl Perk {
    pub const ALL: [Perk; 8] = [
        Perk::Seeking,
        Perk::Ricochet,
        Perk::Piercing,
        Perk::Burning,
        Perk::Freezing,
        Perk::Venomous,
        Perk::Explosive,
        Perk::Arcing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Perk::Seeking => "SEEKING",
            Perk::Ricochet => "RICOCHET",
            Perk::Piercing => "PIERCING",
            Perk::Burning => "BURNING",
            Perk::Freezing => "FREEZING",
            Perk::Venomous => "VENOMOUS",
            Perk::Explosive => "EXPLOSIVE",
            Perk::Arcing => "ARCING",
        }
    }

    /// The color of the shots it goes for, and of anything else about it.
    pub fn color(self) -> Rgb {
        match self {
            Perk::Seeking => (90, 255, 235),
            Perk::Ricochet => (255, 240, 110),
            Perk::Piercing => (235, 235, 255),
            Perk::Burning => (255, 150, 40),
            Perk::Freezing => (140, 205, 255),
            Perk::Venomous => (150, 255, 90),
            Perk::Explosive => (255, 130, 225),
            Perk::Arcing => (165, 140, 255),
        }
    }

    /// Whether it makes a difference to `bullet`, and a good one.
    fn suits(self, bullet: &Bullet) -> bool {
        match (bullet.weapon, self) {
            (WeaponType::Ion, Perk::Burning | Perk::Freezing | Perk::Venomous) => true,
            (WeaponType::Ion, _) => false,
            (WeaponType::Flare, Perk::Explosive | Perk::Arcing) => false,
            (WeaponType::Railgun, Perk::Explosive | Perk::Seeking) => false,
            (WeaponType::Plasma, Perk::Piercing) => false,
            (_, Perk::Seeking) => bullet.homing == 0.0,
            (_, Perk::Ricochet) => bullet.bounces == 0,
            (_, Perk::Piercing) => bullet.pierce == 0,
            (_, Perk::Burning) => !bullet.ignites,
            (_, Perk::Freezing) => !bullet.chills,
            (_, Perk::Venomous) => !bullet.venom,
            (_, Perk::Explosive) => bullet.blast == 0.0,
            (_, Perk::Arcing) => !bullet.arcs,
        }
    }

    /// Has `bullet` do it too.
    pub fn lend(self, bullet: &mut Bullet) {
        match self {
            Perk::Seeking => bullet.homing = bullet.homing.max(TURN),
            Perk::Ricochet => bullet.bounces = bullet.bounces.max(BOUNCES),
            Perk::Piercing => bullet.pierce = bullet.pierce.max(PIERCE),
            Perk::Burning => bullet.ignites = true,
            Perk::Freezing => bullet.chills = true,
            Perk::Venomous => bullet.venom = true,
            Perk::Explosive => {
                bullet.blast = bullet.blast.max(BLAST);
                bullet.blast_damage = bullet.blast_damage.max(bullet.damage * BLAST_SHARE);
            }
            Perk::Arcing => bullet.arcs = true,
        }
        bullet.tint = Some(self.color());
    }
}

/// What a weapon found far away is worse at.
///
/// - `Rate`: it takes longer between shots.
/// - `Ammo`: it holds less.
/// - `Power`: it does less damage.
/// - `Speed`: it slows the ship down while in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Flaw {
    Rate,
    Ammo,
    Power,
    Speed,
}

impl Flaw {
    pub const ALL: [Flaw; 4] = [Flaw::Rate, Flaw::Ammo, Flaw::Power, Flaw::Speed];

    pub fn name(self) -> &'static str {
        match self {
            Flaw::Rate => "RATE",
            Flaw::Ammo => "AMMO",
            Flaw::Power => "POWER",
            Flaw::Speed => "SPEED",
        }
    }

    /// The share of what it bears on that is left.
    fn share(self) -> f32 {
        match self {
            Flaw::Rate => 0.75,
            Flaw::Ammo => 0.6,
            Flaw::Power => 0.75,
            Flaw::Speed => 0.82,
        }
    }
}

/// What sets a weapon found far away apart from others like it, for better and
/// for worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Quirk {
    pub perk: Perk,
    pub flaw: Flaw,
}

impl Quirk {
    /// Makes one up for the weapon that fires `bullet`, if anything suits it.
    pub fn random(bullet: &Bullet, rng: &mut Rng) -> Option<Self> {
        let perks: Vec<Perk> = Perk::ALL.into_iter().filter(|p: &Perk| p.suits(bullet)).collect();
        if perks.is_empty() {
            return None;
        }
        Some(Self {
            perk: perks[rng.index(perks.len())],
            flaw: Flaw::ALL[rng.index(Flaw::ALL.len())],
        })
    }

    /// The share of something that is left, if it is what this is worse at.
    pub fn share(self, flaw: Flaw) -> f32 {
        if self.flaw == flaw { flaw.share() } else { 1.0 }
    }

    /// What it is good and bad at, in as few words as it takes.
    pub fn labels(self) -> [String; 2] {
        [format!("+{}", self.perk.name()), format!("-{}", self.flaw.name())]
    }
}

#[cfg(test)]
mod tests {
    use redixel::prelude::Vec2;

    use super::*;

    #[test]
    fn every_weapon_found_can_be_had_in_several_ways_and_none_is_useless() {
        let counts: Vec<usize> = WeaponType::PICKUPS
            .into_iter()
            .map(|weapon: WeaponType| {
                let plain: Bullet = Bullet::new(weapon, Vec2::ZERO, Vec2::X);
                let perks: Vec<Perk> = Perk::ALL.into_iter().filter(|p: &Perk| p.suits(&plain)).collect();
                for perk in &perks {
                    let mut bullet: Bullet = plain.clone();
                    perk.lend(&mut bullet);
                    bullet.tint = None;
                    assert_ne!(format!("{bullet:?}"), format!("{plain:?}"), "{weapon:?} {perk:?}");
                    assert!(!perk.suits(&bullet) || weapon == WeaponType::Ion);
                }
                perks.len()
            })
            .collect();
        assert_eq!(counts, vec![8, 5, 7, 5, 6, 3]);
    }

    #[test]
    fn every_quirk_shows_up_and_its_flaw_costs_something() {
        let mut rng: Rng = Rng::new(2);
        let bullet: Bullet = Bullet::new(WeaponType::Scatter, Vec2::ZERO, Vec2::X);
        let drawn: Vec<Quirk> = (0..600).filter_map(|_: i32| Quirk::random(&bullet, &mut rng)).collect();
        for perk in Perk::ALL {
            for flaw in Flaw::ALL {
                assert!(drawn.contains(&Quirk { perk, flaw }));
                assert!(Quirk { perk, flaw }.share(flaw) < 1.0);
            }
        }
        let quirk: Quirk = Quirk {
            perk: Perk::Freezing,
            flaw: Flaw::Rate,
        };
        assert_eq!(quirk.labels(), ["+FREEZING", "-RATE"]);
        assert_eq!(quirk.share(Flaw::Ammo), 1.0);
    }
}

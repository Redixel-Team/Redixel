//! What bosses leave behind: one of two rare things to keep, each changing how
//! a ship plays rather than how hard it hits.

use crate::{common::Rng, ship::Ship};

/// Something a boss leaves behind, kept for the rest of the run.
///
/// - `CometTrail`: a vanguard's boost leaves fire behind it.
/// - `Slipstream`: a vanguard's boost wipes out the shots it flies through.
/// - `Bastion`: a bulwark's shield covers the allies around it too.
/// - `Shockplate`: a bulwark's ram stuns what it hits.
/// - `Rift`: a phantom's warp hurts whatever lies on its way.
/// - `Echo`: a phantom warps once more for free right after warping.
/// - `Graviton`: a charged shot leaves a small singularity where it was fired.
/// - `ScrapShield`: picking anything up blocks the next hit.
/// - `Bloodlust`: kills make the ship faster for a moment.
/// - `Voltaic`: being hit sends lightning into the nearest enemy.
/// - `TetherLink`: allies close to each other are bound by a beam that hurts
///   whatever crosses it.
/// - `Hourglass`: once a wave, falling low on hull stops every enemy for a
///   moment.
/// - `Lodestone`: enemy shots bend a little away from the ship.
/// - `HairTrigger`: picking up a weapon fires its charged shot at once.
/// - `SoulLantern`: every so many kills send lightning into the enemies around.
/// - `Anchor`: shots fired standing still go through more enemies.
/// - `Satellite`: a rock goes around the ship and hurts what it touches.
/// - `Wingman`: a vanguard's boost brings a copy that fires along with it.
/// - `LightningRod`: a bulwark's shield draws enemy shots into it.
/// - `Undertow`: a phantom's warp drags the enemies around it along.
/// - `Pilgrim`: a sentinel's dome goes after it.
/// - `Bramble`: a sentinel's dome sends shots back.
/// - `Hearth`: a sentinel's dome burns the enemies in it.
/// - `Treads`: an engineer's turret goes after it.
/// - `RepairArm`: an engineer's turret repairs it up close.
/// - `SpareParts`: an engineer's kills keep its turret running.
/// - `Hemophage`: a lamprey's hits mend its hull, a little.
/// - `Brine`: a lamprey's pulse poisons what it catches.
/// - `Riptide`: a lamprey's pulse swallows enemy shots.
/// - `HourHand`: a chrono's kills keep its field going.
/// - `DejaVu`: a chrono's charged shots fire again a moment later.
/// - `Pendulum`: a chrono's field ends in a blast.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Relic {
    CometTrail,
    Slipstream,
    Bastion,
    Shockplate,
    Rift,
    Echo,
    Graviton,
    ScrapShield,
    Bloodlust,
    Voltaic,
    TetherLink,
    Hourglass,
    Lodestone,
    HairTrigger,
    SoulLantern,
    Anchor,
    Satellite,
    Wingman,
    LightningRod,
    Undertow,
    Pilgrim,
    Bramble,
    Hearth,
    Treads,
    RepairArm,
    SpareParts,
    Hemophage,
    Brine,
    Riptide,
    HourHand,
    DejaVu,
    Pendulum,
}

impl Relic {
    pub const ALL: [Relic; 32] = [
        Relic::CometTrail,
        Relic::Slipstream,
        Relic::Bastion,
        Relic::Shockplate,
        Relic::Rift,
        Relic::Echo,
        Relic::Graviton,
        Relic::ScrapShield,
        Relic::Bloodlust,
        Relic::Voltaic,
        Relic::TetherLink,
        Relic::Hourglass,
        Relic::Lodestone,
        Relic::HairTrigger,
        Relic::SoulLantern,
        Relic::Anchor,
        Relic::Satellite,
        Relic::Wingman,
        Relic::LightningRod,
        Relic::Undertow,
        Relic::Pilgrim,
        Relic::Bramble,
        Relic::Hearth,
        Relic::Treads,
        Relic::RepairArm,
        Relic::SpareParts,
        Relic::Hemophage,
        Relic::Brine,
        Relic::Riptide,
        Relic::HourHand,
        Relic::DejaVu,
        Relic::Pendulum,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Relic::CometTrail => "COMET TRAIL",
            Relic::Slipstream => "SLIPSTREAM",
            Relic::Bastion => "BASTION",
            Relic::Shockplate => "SHOCKPLATE",
            Relic::Rift => "RIFT",
            Relic::Echo => "ECHO",
            Relic::Graviton => "GRAVITON",
            Relic::ScrapShield => "SCRAP SHIELD",
            Relic::Bloodlust => "BLOODLUST",
            Relic::Voltaic => "VOLTAIC",
            Relic::TetherLink => "TETHER LINK",
            Relic::Hourglass => "HOURGLASS",
            Relic::Lodestone => "LODESTONE",
            Relic::HairTrigger => "HAIR TRIGGER",
            Relic::SoulLantern => "SOUL LANTERN",
            Relic::Anchor => "ANCHOR",
            Relic::Satellite => "SATELLITE",
            Relic::Wingman => "WINGMAN",
            Relic::LightningRod => "LIGHTNING ROD",
            Relic::Undertow => "UNDERTOW",
            Relic::Pilgrim => "PILGRIM",
            Relic::Bramble => "BRAMBLE",
            Relic::Hearth => "HEARTH",
            Relic::Treads => "TREADS",
            Relic::RepairArm => "REPAIR ARM",
            Relic::SpareParts => "SPARE PARTS",
            Relic::Hemophage => "HEMOPHAGE",
            Relic::Brine => "BRINE",
            Relic::Riptide => "RIPTIDE",
            Relic::HourHand => "HOUR HAND",
            Relic::DejaVu => "DEJA VU",
            Relic::Pendulum => "PENDULUM",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Relic::CometTrail => "BOOSTING LEAVES FIRE BEHIND",
            Relic::Slipstream => "BOOSTING WIPES OUT ENEMY SHOTS",
            Relic::Bastion => "YOUR SHIELD COVERS ALLIES TOO",
            Relic::Shockplate => "RAMMING STUNS WHAT IT HITS",
            Relic::Rift => "WARPING HURTS ALL IN THE WAY",
            Relic::Echo => "WARP AGAIN FOR FREE RIGHT AFTER",
            Relic::Graviton => "CHARGED SHOTS LEAVE A SINGULARITY",
            Relic::ScrapShield => "PICKUPS BLOCK THE NEXT HIT",
            Relic::Bloodlust => "KILLS MAKE YOU FASTER",
            Relic::Voltaic => "GETTING HIT ZAPS AN ENEMY",
            Relic::TetherLink => "A BEAM BINDS ALLIES CLOSE BY",
            Relic::Hourglass => "RUNNING LOW ON HULL STOPS THEM ONCE A WAVE",
            Relic::Lodestone => "ENEMY SHOTS BEND AWAY FROM YOU",
            Relic::HairTrigger => "A WEAPON PICKED UP FIRES CHARGED AT ONCE",
            Relic::SoulLantern => "LIGHTNING FALLS AROUND EVERY 20 KILLS",
            Relic::Anchor => "STANDING STILL YOUR SHOTS PIERCE",
            Relic::Satellite => "A ROCK CIRCLES YOU AND HITS ENEMIES",
            Relic::Wingman => "BOOSTING CALLS A COPY THAT FIRES TOO",
            Relic::LightningRod => "YOUR SHIELD DRAWS ENEMY SHOTS IN",
            Relic::Undertow => "WARPING DRAGS ENEMIES ALONG",
            Relic::Pilgrim => "YOUR DOME FOLLOWS YOU",
            Relic::Bramble => "YOUR DOME SENDS SHOTS BACK",
            Relic::Hearth => "YOUR DOME BURNS WHAT ENTERS IT",
            Relic::Treads => "YOUR TURRET FOLLOWS YOU",
            Relic::RepairArm => "YOUR TURRET REPAIRS YOU UP CLOSE",
            Relic::SpareParts => "KILLS KEEP YOUR TURRET RUNNING",
            Relic::Hemophage => "WHAT YOU HIT MENDS YOUR HULL",
            Relic::Brine => "YOUR PULSE POISONS WHAT IT CATCHES",
            Relic::Riptide => "YOUR PULSE SWALLOWS ENEMY SHOTS",
            Relic::HourHand => "KILLS KEEP YOUR FIELD GOING",
            Relic::DejaVu => "CHARGED SHOTS FIRE AGAIN BY THEMSELVES",
            Relic::Pendulum => "YOUR FIELD ENDS IN A BLAST",
        }
    }

    /// The ship whose ability it changes, for those that change one.
    pub fn ship(self) -> Option<Ship> {
        match self {
            Relic::CometTrail | Relic::Slipstream | Relic::Wingman => Some(Ship::Vanguard),
            Relic::Bastion | Relic::Shockplate | Relic::LightningRod => Some(Ship::Bulwark),
            Relic::Rift | Relic::Echo | Relic::Undertow => Some(Ship::Phantom),
            Relic::Pilgrim | Relic::Bramble | Relic::Hearth => Some(Ship::Sentinel),
            Relic::Treads | Relic::RepairArm | Relic::SpareParts => Some(Ship::Engineer),
            Relic::Hemophage | Relic::Brine | Relic::Riptide => Some(Ship::Lamprey),
            Relic::HourHand | Relic::DejaVu | Relic::Pendulum => Some(Ship::Chrono),
            _ => None,
        }
    }

    /// Whether it only means anything with allies around.
    fn needs_crew(self) -> bool {
        matches!(self, Relic::Bastion | Relic::TetherLink)
    }
}

/// The relics there still are for `ship`, its own and those for any: none it has
/// already, and none that needs a `crew` without one.
pub fn left(ship: Ship, held: &[Relic], crew: bool) -> Vec<Relic> {
    Relic::ALL
        .into_iter()
        .filter(|r: &Relic| r.ship().is_none_or(|s: Ship| s == ship))
        .filter(|r: &Relic| !held.contains(r) && (crew || !r.needs_crew()))
        .collect()
}

/// The two relics a boss leaves `ship` to choose from, of those there still are,
/// and none of those `passed` on last time as long as there are two others.
pub fn offer(ship: Ship, held: &[Relic], passed: &[Relic], crew: bool, rng: &mut Rng) -> Vec<Relic> {
    let mut left: Vec<Relic> = left(ship, held, crew);
    if left.iter().filter(|r: &&Relic| !passed.contains(r)).count() >= OFFER_SIZE {
        left.retain(|r: &Relic| !passed.contains(r));
    }
    (0..OFFER_SIZE.min(left.len()))
        .map(|_: usize| left.swap_remove(rng.index(left.len())))
        .collect()
}

/// How many relics there are to choose from at a time.
const OFFER_SIZE: usize = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_relic_a_ship_can_use_turns_up_and_none_passed_on_right_after() {
        let mut rng: Rng = Rng::new(2);
        for ship in Ship::ALL {
            let mut met: Vec<Relic> = Vec::new();
            let mut passed: Vec<Relic> = Vec::new();
            for _ in 0..200 {
                let relics: Vec<Relic> = offer(ship, &[], &passed, false, &mut rng);
                assert_eq!(relics.len(), 2);
                assert_ne!(relics[0], relics[1]);
                for relic in &relics {
                    assert!(relic.ship().is_none_or(|s: Ship| s == ship) && !relic.needs_crew());
                    assert!(!passed.contains(relic), "{relic:?} again");
                }
                met.extend(
                    relics
                        .iter()
                        .filter(|r: &&Relic| !met.contains(r))
                        .copied()
                        .collect::<Vec<Relic>>(),
                );
                passed = relics;
            }
            let usable: usize = Relic::ALL
                .into_iter()
                .filter(|r: &Relic| r.ship().is_none_or(|s: Ship| s == ship) && !r.needs_crew())
                .count();
            assert_eq!(met.len(), usable, "{ship:?} {met:?}");
        }
    }

    #[test]
    fn a_relic_is_never_offered_twice_and_the_offer_dries_up() {
        let mut rng: Rng = Rng::new(3);
        let mut held: Vec<Relic> = Vec::new();
        for _ in 0..20 {
            let relics: Vec<Relic> = offer(Ship::Phantom, &held, &[], true, &mut rng);
            assert!(relics.iter().all(|r: &Relic| !held.contains(r)));
            match relics.first() {
                Some(relic) => held.push(*relic),
                None => break,
            }
        }
        assert!(offer(Ship::Phantom, &held, &[], true, &mut rng).is_empty());
        assert!(
            held.iter()
                .all(|r: &Relic| r.ship().is_none_or(|s: Ship| s == Ship::Phantom))
        );
    }
}

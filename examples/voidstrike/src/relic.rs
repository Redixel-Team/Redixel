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
}

impl Relic {
    pub const ALL: [Relic; 11] = [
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
        }
    }

    /// The ship whose ability it changes, for those that change one.
    pub fn ship(self) -> Option<Ship> {
        match self {
            Relic::CometTrail | Relic::Slipstream => Some(Ship::Vanguard),
            Relic::Bastion | Relic::Shockplate => Some(Ship::Bulwark),
            Relic::Rift | Relic::Echo => Some(Ship::Phantom),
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

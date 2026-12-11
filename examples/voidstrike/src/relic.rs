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

/// The two relics a boss leaves `ship` to choose from: one for its ability and
/// one for any ship, as long as there are any left it does not have, and none
/// that needs a `crew` without one.
pub fn offer(ship: Ship, held: &[Relic], crew: bool, rng: &mut Rng) -> Vec<Relic> {
    let fresh = |r: &Relic| -> bool { !held.contains(r) && (crew || !r.needs_crew()) };
    let own: Vec<Relic> = Relic::ALL
        .into_iter()
        .filter(|r: &Relic| r.ship() == Some(ship) && fresh(r))
        .collect();
    let any: Vec<Relic> = Relic::ALL
        .into_iter()
        .filter(|r: &Relic| r.ship().is_none() && fresh(r))
        .collect();

    let mut picked: Vec<Relic> = Vec::new();
    for pool in [own, any] {
        if !pool.is_empty() {
            picked.push(pool[rng.index(pool.len())]);
        }
    }
    let rest: Vec<Relic> = Relic::ALL
        .into_iter()
        .filter(|r: &Relic| fresh(r) && r.ship().is_none_or(|s: Ship| s == ship) && !picked.contains(r))
        .collect();
    if picked.len() < 2 && !rest.is_empty() {
        picked.push(rest[rng.index(rest.len())]);
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boss_leaves_one_relic_for_the_ship_and_one_for_any() {
        let mut rng: Rng = Rng::new(2);
        for ship in Ship::ALL {
            for _ in 0..50 {
                let relics: Vec<Relic> = offer(ship, &[], false, &mut rng);
                assert_eq!(relics.len(), 2);
                assert_eq!(relics[0].ship(), Some(ship));
                assert_eq!(relics[1].ship(), None);
                assert!(relics.iter().all(|r: &Relic| !r.needs_crew()), "{relics:?}");
            }
        }
    }

    #[test]
    fn a_relic_is_never_offered_twice_and_the_offer_dries_up() {
        let mut rng: Rng = Rng::new(3);
        let mut held: Vec<Relic> = Vec::new();
        for _ in 0..20 {
            let relics: Vec<Relic> = offer(Ship::Phantom, &held, true, &mut rng);
            assert!(relics.iter().all(|r: &Relic| !held.contains(r)));
            match relics.first() {
                Some(relic) => held.push(*relic),
                None => break,
            }
        }
        assert!(offer(Ship::Phantom, &held, true, &mut rng).is_empty());
        assert!(
            held.iter()
                .all(|r: &Relic| r.ship().is_none_or(|s: Ship| s == Ship::Phantom))
        );
    }
}

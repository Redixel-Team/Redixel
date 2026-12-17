//! What two of a shot's traits do together, beyond what each does alone.

use crate::{common::Rgb, weapon::Bullet};

/// Something that happens when a shot with both of two traits hits.
///
/// - `Inferno`: burning and exploding leave the ground on fire.
/// - `Shatter`: freezing and bouncing shatter what they hit into shards.
/// - `Plague`: venom and piercing spread the poison to those around.
/// - `Superconductor`: lightning and freezing stop everything around in its
///   tracks.
/// - `Shrapnel`: seeking and exploding burst into seeking fragments.
/// - `Wildfire`: burning and venom set those around on fire too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combo {
    Inferno,
    Shatter,
    Plague,
    Superconductor,
    Shrapnel,
    Wildfire,
}

impl Combo {
    pub const ALL: [Combo; 6] = [
        Combo::Inferno,
        Combo::Shatter,
        Combo::Plague,
        Combo::Superconductor,
        Combo::Shrapnel,
        Combo::Wildfire,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Combo::Inferno => "INFERNO!",
            Combo::Shatter => "SHATTER!",
            Combo::Plague => "PLAGUE!",
            Combo::Superconductor => "SUPERCONDUCTOR!",
            Combo::Shrapnel => "SHRAPNEL!",
            Combo::Wildfire => "WILDFIRE!",
        }
    }

    pub fn color(self) -> Rgb {
        match self {
            Combo::Inferno | Combo::Wildfire => (255, 130, 50),
            Combo::Shatter => (170, 230, 255),
            Combo::Plague => (150, 255, 90),
            Combo::Superconductor => (190, 220, 255),
            Combo::Shrapnel => (255, 210, 120),
        }
    }

    /// Whether a shot has both traits it takes.
    fn met(self, shot: &Traits) -> bool {
        match self {
            Combo::Inferno => shot.ignites && shot.blasts,
            Combo::Shatter => shot.chills && shot.bounces,
            Combo::Plague => shot.venom && shot.pierces,
            Combo::Superconductor => shot.arcs && shot.chills,
            Combo::Shrapnel => shot.homing && shot.blasts,
            Combo::Wildfire => shot.ignites && shot.venom,
        }
    }
}

/// What a shot does when it hits, as far as combos go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Traits {
    pub ignites: bool,
    pub chills:  bool,
    pub venom:   bool,
    pub arcs:    bool,
    pub blasts:  bool,
    pub pierces: bool,
    pub bounces: bool,
    pub homing:  bool,
}

impl Traits {
    pub fn of(bullet: &Bullet) -> Self {
        Self {
            ignites: bullet.ignites,
            chills:  bullet.chills,
            venom:   bullet.venom,
            arcs:    bullet.arcs,
            blasts:  bullet.blast > 0.0,
            pierces: bullet.pierce > 0,
            bounces: bullet.bounces > 0,
            homing:  bullet.homing > 0.0,
        }
    }

    /// The combos a shot like this sets off.
    pub fn combos(&self) -> Vec<Combo> {
        Combo::ALL.into_iter().filter(|c: &Combo| c.met(self)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_combo_takes_both_its_traits() {
        assert!(Traits::default().combos().is_empty());
        let burning: Traits = Traits {
            ignites: true,
            ..Traits::default()
        };
        assert!(burning.combos().is_empty());
        let inferno: Traits = Traits {
            blasts: true,
            ..burning
        };
        assert_eq!(inferno.combos(), vec![Combo::Inferno]);
        let everything: Traits = Traits {
            ignites: true,
            chills:  true,
            venom:   true,
            arcs:    true,
            blasts:  true,
            pierces: true,
            bounces: true,
            homing:  true,
        };
        assert_eq!(everything.combos(), Combo::ALL.to_vec());
    }
}

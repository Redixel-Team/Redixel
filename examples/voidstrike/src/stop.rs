//! Somewhere to stop on the way from one sector to the next, with no fighting.

use crate::common::{Rgb, Rng};

/// A stop on the way on.
///
/// - `Merchant`: trades a point of the tree for a pick of cards.
/// - `Workshop`: makes over what is wrong with the weapon carried.
/// - `Altar`: takes some of the hull for good, for a relic.
/// - `Risk`: brings another boss into the next wave, for another relic and the
///   best of cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stop {
    Merchant,
    Workshop,
    Altar,
    Risk,
}

impl Stop {
    pub const ALL: [Stop; 4] = [Stop::Merchant, Stop::Workshop, Stop::Altar, Stop::Risk];

    pub fn name(self) -> &'static str {
        match self {
            Stop::Merchant => "MERCHANT",
            Stop::Workshop => "WORKSHOP",
            Stop::Altar => "ALTAR",
            Stop::Risk => "RISKY ROUTE",
        }
    }

    /// The color it is shown in.
    pub fn color(self) -> Rgb {
        match self {
            Stop::Merchant => (255, 210, 80),
            Stop::Workshop => (110, 200, 230),
            Stop::Altar => (255, 96, 80),
            Stop::Risk => (190, 120, 255),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Stop::Merchant => "A POINT BUYS A PICK OF CARDS",
            Stop::Workshop => "REMAKES YOUR WEAPON'S FLAW",
            Stop::Altar => "A FIFTH OF YOUR HULL FOR A RELIC",
            Stop::Risk => "ONE MORE BOSS, ONE MORE RELIC",
        }
    }

    /// Whether it means anything in the campaign: weapons there have no flaws.
    fn in_campaign(self) -> bool {
        self != Stop::Workshop
    }
}

/// Two different stops for the two ways on, any of them beyond known space and
/// only those that mean something in the campaign, never the one `without`.
pub fn pair(beyond: bool, without: Option<Stop>, rng: &mut Rng) -> [Stop; 2] {
    let pool: Vec<Stop> = Stop::ALL
        .into_iter()
        .filter(|s: &Stop| (beyond || s.in_campaign()) && Some(*s) != without)
        .collect();
    let first: usize = rng.index(pool.len());
    let second: usize = (first + 1 + rng.index(pool.len() - 1)) % pool.len();
    [pool[first], pool[second]]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_ways_never_stop_at_the_same_place_and_the_campaign_has_no_workshop() {
        let mut rng: Rng = Rng::new(4);
        let mut seen: Vec<Stop> = Vec::new();
        for _ in 0..200 {
            let [a, b]: [Stop; 2] = pair(false, None, &mut rng);
            assert_ne!(a, b);
            assert!(a != Stop::Workshop && b != Stop::Workshop);
            let [c, d]: [Stop; 2] = pair(true, None, &mut rng);
            assert_ne!(c, d);
            seen.extend([c, d]);
        }
        assert!(Stop::ALL.iter().all(|s: &Stop| seen.contains(s)));
        for beyond in [false, true] {
            for _ in 0..50 {
                assert!(!pair(beyond, Some(Stop::Altar), &mut rng).contains(&Stop::Altar));
            }
        }
    }
}

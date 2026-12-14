use crate::{
    common::Rng,
    upgrade::{Loadout, TUNED_AMMO, TUNED_DAMAGE, TUNED_RATE, Upgrade},
    weapon::WeaponType,
};

/// How many cards are dealt at a time.
pub const HAND_SIZE: usize = 3;

/// How many times over a weapon can be tuned each way.
pub const TUNING_CAP: u32 = 3;

/// How much likelier than any other weapon the ship's own and the one carried
/// besides it are to turn up.
const FAVOR: usize = 3;

/// The chances of a void card and of a solar one, as a rule and when a void one is
/// the prize.
const ODDS: (f32, f32) = (0.08, 0.37);
const BOSS_ODDS: (f32, f32) = (0.3, 0.5);

/// How rare a card is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Tier {
    Steel,
    Solar,
    Void,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Steel, Tier::Solar, Tier::Void];

    pub fn name(self) -> &'static str {
        match self {
            Tier::Steel => "STEEL",
            Tier::Solar => "SOLAR",
            Tier::Void => "VOID",
        }
    }
}

/// What about a weapon gets better: how hard it hits, or how long it lasts. For
/// the ships' own, which last forever, that is how fast they fire instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tuning {
    Damage,
    Supply,
}

impl Tuning {
    /// What tuning `weapon` this way is called and does, what that raises, and by
    /// how much each time, in percent.
    pub fn about(self, weapon: WeaponType) -> (&'static str, &'static str, &'static str, u32) {
        let endless: bool = weapon.stats().ammo.is_infinite();
        match self {
            Tuning::Damage => ("HIGH CALIBER", "HITS HARDER, CHARGED OR NOT", "DAMAGE", TUNED_DAMAGE),
            Tuning::Supply if endless => ("RAPID CYCLE", "FIRES FASTER", "FIRE RATE", TUNED_RATE),
            Tuning::Supply => ("DEEP MAGAZINE", "PICKUPS HOLD MORE AMMO", "AMMO", TUNED_AMMO),
        }
    }

    pub const ALL: [Tuning; 2] = [Tuning::Damage, Tuning::Supply];
}

/// What gets better with every ascension, without limit: all the damage a ship
/// does, or how much its hull takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ascent {
    Guns,
    Hull,
}

impl Ascent {
    pub const ALL: [Ascent; 2] = [Ascent::Guns, Ascent::Hull];

    /// What it is called and does, and what that raises.
    pub fn about(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Ascent::Guns => ("ASCENDED GUNS", "YOUR SHOTS AND ABILITY HIT HARDER", "DAMAGE"),
            Ascent::Hull => ("ASCENDED HULL", "YOUR HULL TAKES MORE", "HULL"),
        }
    }
}

/// Something to be picked for a weapon, or for the whole ship.
///
/// - `Tune`: makes it a little better.
/// - `Fusion`: changes how it works.
/// - `Mastery`: fuses it both ways at once, which otherwise rule each other out.
/// - `Ability`: teaches the ship's ability a trick.
/// - `Ascension`: makes the whole ship better, as many times over as it is picked.
/// - `Repair`: for when there is nothing left to pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Card {
    Tune(WeaponType, Tuning),
    Fusion(Upgrade),
    Mastery(WeaponType),
    Ability(Upgrade),
    Ascension(Ascent),
    Repair,
}

impl Card {
    pub fn tier(self) -> Tier {
        match self {
            Card::Tune(..) | Card::Repair => Tier::Steel,
            Card::Fusion(_) | Card::Ability(_) => Tier::Solar,
            Card::Mastery(_) | Card::Ascension(_) => Tier::Void,
        }
    }

    /// The weapon it is for, if it is for one.
    fn weapon(self) -> Option<WeaponType> {
        match self {
            Card::Tune(weapon, _) | Card::Mastery(weapon) => Some(weapon),
            Card::Fusion(upgrade) => upgrade.weapon(),
            Card::Ability(_) | Card::Ascension(_) | Card::Repair => None,
        }
    }

    /// A number that tells it apart from any other.
    pub fn id(self) -> usize {
        match self {
            Card::Repair => 0,
            Card::Tune(weapon, tuning) => 1 + weapon as usize * 2 + tuning as usize,
            Card::Fusion(upgrade) | Card::Ability(upgrade) => 40 + upgrade as usize,
            Card::Mastery(weapon) => 120 + weapon as usize,
            Card::Ascension(ascent) => 140 + ascent as usize,
        }
    }
}

/// The cards of `tier` there are for `weapon`, but for those `passed` on.
fn cards_for(loadout: &Loadout, weapon: WeaponType, tier: Tier, passed: &[Card]) -> Vec<Card> {
    let all: Vec<Card> = match tier {
        Tier::Steel => Tuning::ALL.map(|t: Tuning| Card::Tune(weapon, t)).into(),
        Tier::Solar => weapon.fusions().map(Card::Fusion).into(),
        Tier::Void => vec![Card::Mastery(weapon)],
    };
    all.into_iter()
        .filter(|card: &Card| loadout.can_play(*card) && !passed.contains(card))
        .collect()
}

/// How often the card kept for the ship is for its ability rather than for its
/// weapon, while there are any of both.
const TRICK_ODDS: f32 = 0.5;

/// Deals a hand of cards, each for a different weapon, one of them at least for
/// the ship's ability, its own weapon or the one `carried`. If there is a
/// `prize`, one at least is of that tier or better, for as long as there are any.
/// Cards `passed` on are left out, unless the hand would come up short without
/// them, or with nothing for the ship. One card of it is an ascension if it
/// `ascends`, on top of all that.
pub fn deal(
    loadout: &Loadout,
    carried: Option<WeaponType>,
    prize: Option<Tier>,
    passed: &[Card],
    ascends: bool,
    rng: &mut Rng,
) -> Vec<Card> {
    let size: usize = HAND_SIZE - usize::from(ascends);
    let own: WeaponType = loadout.ship.weapon();
    let favored = |weapon: &WeaponType| -> bool { *weapon == own || Some(*weapon) == carried };
    let mut weapons: Vec<WeaponType> = std::iter::once(own)
        .chain(WeaponType::PICKUPS)
        .filter(|w: &WeaponType| {
            Tier::ALL
                .into_iter()
                .any(|t: Tier| !cards_for(loadout, *w, t, passed).is_empty())
        })
        .collect();

    let tricks: Vec<Card> = Upgrade::tricks(loadout.ship)
        .map(Card::Ability)
        .filter(|card: &Card| loadout.can_play(*card) && !passed.contains(card))
        .collect();
    let mut hand: Vec<Card> = Vec::new();
    if !tricks.is_empty() && (rng.unit() < TRICK_ODDS || !weapons.iter().any(favored)) {
        hand.push(tricks[rng.index(tricks.len())]);
    }
    let favor: usize = if hand.is_empty() { FAVOR } else { 1 };
    while hand.len() < size && !weapons.is_empty() {
        let first: bool = hand.is_empty() && weapons.iter().any(favored);
        let lots: Vec<usize> = (0..weapons.len())
            .filter(|&i: &usize| !first || favored(&weapons[i]))
            .flat_map(|i: usize| std::iter::repeat_n(i, if favored(&weapons[i]) { favor } else { 1 }))
            .collect();
        let weapon: WeaponType = weapons.swap_remove(lots[rng.index(lots.len())]);
        hand.extend(draw(loadout, weapon, roll(prize, rng), passed, rng));
    }

    if let Some(prize) = prize.filter(|p: &Tier| hand.iter().all(|card: &Card| card.tier() < *p)) {
        promote(loadout, &mut hand, prize, passed, rng);
    }
    let unprized: bool = prize.is_some_and(|p: Tier| hand.iter().all(|card: &Card| card.tier() < p));
    let estranged: bool = !hand.iter().any(|card: &Card| match card {
        Card::Ability(_) => true,
        _ => card.weapon().is_some_and(|w: WeaponType| favored(&w)),
    });
    let (ascended, others): (Vec<Card>, Vec<Card>) =
        passed.iter().partition(|c: &&Card| matches!(c, Card::Ascension(_)));
    if !others.is_empty() && (hand.len() < size || unprized || estranged) {
        return deal(loadout, carried, prize, &ascended, ascends, rng);
    }
    if hand.len() < size {
        hand.push(Card::Repair);
    }
    if ascends {
        let fresh = |card: &Card| -> bool { !passed.contains(card) };
        let ascents: Vec<Card> = Ascent::ALL.map(Card::Ascension).into_iter().filter(fresh).collect();
        hand.push(ascents[rng.index(ascents.len())]);
    }
    let cut: usize = rng.index(hand.len());
    hand.rotate_left(cut);
    hand
}

fn roll(prize: Option<Tier>, rng: &mut Rng) -> Tier {
    let (void, solar): (f32, f32) = if prize == Some(Tier::Void) { BOSS_ODDS } else { ODDS };
    match rng.unit() {
        luck if luck < void => Tier::Void,
        luck if luck < void + solar => Tier::Solar,
        _ => Tier::Steel,
    }
}

/// A card of `tier` for `weapon`, or else a lesser one, or else a better one.
fn draw(loadout: &Loadout, weapon: WeaponType, tier: Tier, passed: &[Card], rng: &mut Rng) -> Option<Card> {
    let lesser = Tier::ALL.into_iter().rev().filter(|t: &Tier| *t <= tier);
    let better = Tier::ALL.into_iter().filter(|t: &Tier| *t > tier);
    let cards: Vec<Card> = lesser
        .chain(better)
        .map(|t: Tier| cards_for(loadout, weapon, t, passed))
        .find(|cards: &Vec<Card>| !cards.is_empty())?;
    Some(cards[rng.index(cards.len())])
}

/// Turns one of the cards in a hand into one of `tier`, or if none of their
/// weapons has any left, gives up the last of them for another weapon's.
fn promote(loadout: &Loadout, hand: &mut [Card], tier: Tier, passed: &[Card], rng: &mut Rng) {
    let start: usize = rng.index(hand.len().max(1));
    for i in 0..hand.len() {
        let index: usize = (start + i) % hand.len();
        let better: Vec<Card> = hand[index]
            .weapon()
            .map_or(Vec::new(), |w: WeaponType| cards_for(loadout, w, tier, passed));
        if !better.is_empty() {
            hand[index] = better[rng.index(better.len())];
            return;
        }
    }
    let better: Vec<Card> = std::iter::once(loadout.ship.weapon())
        .chain(WeaponType::PICKUPS)
        .flat_map(|w: WeaponType| cards_for(loadout, w, tier, passed))
        .collect();
    if !better.is_empty() && hand.len() > 1 {
        hand[hand.len() - 1] = better[rng.index(better.len())];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ship::Ship;

    #[test]
    fn hands_are_playable_varied_and_useful_until_there_is_nothing_left() {
        for ship in Ship::ALL {
            for seed in 0..60 {
                let mut rng: Rng = Rng::new(seed);
                let mut loadout: Loadout = Loadout::new(ship);
                let mut turns: usize = 0;
                let mut passed: Vec<Card> = Vec::new();
                loop {
                    let carried: WeaponType = WeaponType::PICKUPS[rng.index(6)];
                    let prize: Option<Tier> = [None, Some(Tier::Solar), Some(Tier::Void)][rng.index(3)];
                    let hand: Vec<Card> = deal(&loadout, Some(carried), prize, &passed, false, &mut rng);
                    assert!((1..=HAND_SIZE).contains(&hand.len()));
                    for (i, card) in hand.iter().enumerate() {
                        assert!(loadout.can_play(*card), "{card:?}");
                        for other in &hand[..i] {
                            assert!(other.weapon().is_none() || other.weapon() != card.weapon(), "{hand:?}");
                        }
                    }

                    let favored = |card: &Card| -> bool {
                        matches!(card, Card::Ability(_))
                            || card
                                .weapon()
                                .is_some_and(|w: WeaponType| w == ship.weapon() || w == carried)
                    };
                    let any_left: bool = [ship.weapon(), carried].into_iter().any(|w: WeaponType| {
                        Tier::ALL
                            .into_iter()
                            .any(|t: Tier| !cards_for(&loadout, w, t, &[]).is_empty())
                    });
                    assert!(hand.iter().any(favored) || !any_left, "{hand:?}");

                    let card: Card = hand[rng.index(hand.len())];
                    if card == Card::Repair {
                        break;
                    }
                    loadout.play(card);
                    passed = hand.into_iter().filter(|c: &Card| *c != card).collect();
                    turns += 1;
                }
                assert!(turns > 20, "{ship:?} ran out after {turns}");
            }
        }
    }

    #[test]
    fn a_solar_prize_is_worth_less_than_a_void_one() {
        let loadout: Loadout = Loadout::new(Ship::Vanguard);
        let voids = |prize: Tier| -> usize {
            (0..300)
                .flat_map(|seed: u64| {
                    let hand: Vec<Card> = deal(&loadout, None, Some(prize), &[], false, &mut Rng::new(seed));
                    assert!(hand.iter().any(|card: &Card| card.tier() >= prize));
                    hand
                })
                .filter(|card: &Card| card.tier() == Tier::Void)
                .count()
        };
        assert!(voids(Tier::Void) > 2 * voids(Tier::Solar));
    }

    #[test]
    fn bosses_always_give_a_void_card_and_tiers_mix() {
        let mut mixed: usize = 0;
        let mut voids: usize = 0;
        for seed in 0..300 {
            let loadout: Loadout = Loadout::new(Ship::Vanguard);
            let mut rng: Rng = Rng::new(seed);
            let hand: Vec<Card> = deal(&loadout, None, Some(Tier::Void), &[], false, &mut rng);
            assert!(hand.iter().any(|c: &Card| c.tier() == Tier::Void), "{hand:?}");

            let hand: Vec<Card> = deal(&loadout, None, None, &[], false, &mut rng);
            mixed += usize::from(hand.iter().any(|c: &Card| c.tier() != hand[0].tier()));
            voids += usize::from(hand.iter().any(|c: &Card| c.tier() == Tier::Void));
        }
        assert!(mixed > 100, "{mixed} mixed hands");
        assert!((20..150).contains(&voids), "{voids} hands with a void card");
    }

    #[test]
    fn cards_passed_on_stay_out_of_the_next_hand() {
        let loadout: Loadout = Loadout::new(Ship::Phantom);
        let mut rng: Rng = Rng::new(4);
        let mut passed: Vec<Card> = Vec::new();
        for turn in 0..300 {
            let prize: Option<Tier> = (turn % 2 == 0).then_some(Tier::Void);
            let hand: Vec<Card> = deal(&loadout, None, prize, &passed, false, &mut rng);
            assert_eq!(hand.len(), HAND_SIZE);
            assert!(hand.iter().all(|c: &Card| !passed.contains(c)), "{hand:?} after {passed:?}");
            assert!(prize.is_none() || hand.iter().any(|c: &Card| c.tier() == Tier::Void));
            passed = hand;
        }
    }

    #[test]
    fn a_ship_learns_every_trick_of_its_own_and_no_other() {
        for ship in Ship::ALL {
            let mut loadout: Loadout = Loadout::new(ship);
            let mut rng: Rng = Rng::new(8);
            let mut learnt: usize = 0;
            for _ in 0..200 {
                let hand: Vec<Card> = deal(&loadout, None, None, &[], false, &mut rng);
                let tricks: Vec<&Card> = hand.iter().filter(|c: &&Card| matches!(c, Card::Ability(_))).collect();
                assert!(tricks.len() <= 1, "{hand:?}");
                if let Some(trick) = tricks.first() {
                    assert!(loadout.can_play(**trick));
                    loadout.play(**trick);
                    learnt += 1;
                }
            }
            assert_eq!(learnt, Upgrade::tricks(ship).count(), "{ship:?}");
            assert!(learnt > 0 && Upgrade::tricks(ship).all(|t: Upgrade| loadout.has(t)));
        }
    }

    #[test]
    fn an_ascending_hand_has_one_ascension_on_top_of_its_prize_for_ever() {
        let mut loadout: Loadout = Loadout::new(Ship::Bulwark);
        let mut rng: Rng = Rng::new(6);
        let mut passed: Vec<Card> = Vec::new();
        for _ in 0..200 {
            let hand: Vec<Card> = deal(&loadout, None, Some(Tier::Void), &passed, true, &mut rng);
            assert!(hand.len() <= HAND_SIZE);
            let (ascensions, others): (Vec<Card>, Vec<Card>) =
                hand.iter().partition(|c: &&Card| matches!(c, Card::Ascension(_)));
            assert_eq!(ascensions.len(), 1, "{hand:?}");
            assert!(!passed.contains(&ascensions[0]), "{hand:?} after {passed:?}");
            let voids: bool = WeaponType::ALL
                .into_iter()
                .any(|w: WeaponType| loadout.can_play(Card::Mastery(w)));
            assert!(!voids || others.iter().any(|c: &Card| c.tier() == Tier::Void), "{hand:?}");
            let card: Card = hand[rng.index(hand.len())];
            loadout.play(card);
            passed = hand.into_iter().filter(|c: &Card| *c != card).collect();
        }
        assert!(Ascent::ALL.into_iter().all(|a: Ascent| loadout.ascended(a) > 10));
    }

    #[test]
    fn every_place_in_a_hand_gets_every_tier() {
        let loadout: Loadout = Loadout::new(Ship::Phantom);
        let mut seen: Vec<(usize, Tier)> = Vec::new();
        for seed in 0..200 {
            let hand: Vec<Card> = deal(&loadout, None, Some(Tier::Void), &[], false, &mut Rng::new(seed));
            seen.extend(hand.iter().enumerate().map(|(i, c): (usize, &Card)| (i, c.tier())));
        }
        for place in 0..HAND_SIZE {
            for tier in Tier::ALL {
                assert!(seen.contains(&(place, tier)), "{tier:?} never in place {place}");
            }
        }
    }

    #[test]
    fn every_card_has_its_own_number() {
        let mut ids: Vec<usize> = vec![Card::Repair.id()];
        for weapon in WeaponType::ALL {
            ids.push(Card::Mastery(weapon).id());
            ids.extend(Tuning::ALL.map(|t: Tuning| Card::Tune(weapon, t).id()));
            ids.extend(weapon.fusions().map(|u: Upgrade| Card::Fusion(u).id()));
        }
        ids.extend(Ascent::ALL.map(|a: Ascent| Card::Ascension(a).id()));
        for ship in Ship::ALL {
            ids.extend(Upgrade::tricks(ship).map(|u: Upgrade| Card::Ability(u).id()));
        }
        let count: usize = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn mastering_a_weapon_takes_both_its_fusions() {
        for weapon in WeaponType::ALL {
            let ship: Ship = Ship::ALL
                .into_iter()
                .find(|s: &Ship| s.weapon() == weapon)
                .unwrap_or_default();
            let mut loadout: Loadout = Loadout::new(ship);
            let [first, second]: [Upgrade; 2] = weapon.fusions();
            loadout.play(Card::Fusion(first));
            assert!(!loadout.can_play(Card::Fusion(second)));
            assert!(loadout.can_play(Card::Mastery(weapon)));
            loadout.play(Card::Mastery(weapon));
            assert!(loadout.has(first) && loadout.has(second));
            assert!(!loadout.can_play(Card::Mastery(weapon)));
        }
    }
}

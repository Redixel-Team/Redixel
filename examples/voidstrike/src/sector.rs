use crate::{
    arena::Shape,
    common::{BOSS_EVERY, Rng},
    deck::Tier,
    stop::{self, Stop},
};

/// The first sector with two rules at once.
const TWICE_FROM: u32 = 4;

/// What is different about a sector, from the gentlest to the deadliest.
///
/// - `Ice`: the ship slides around.
/// - `Storm`: lightning strikes where the ground gives warning.
/// - `Mines`: rocks that blow up at a touch or a shot.
/// - `Swarm`: many more enemies, each half as tough.
/// - `Darkness`: only what is around the ship can be seen.
/// - `BlackHole`: everything is pulled in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Rule {
    Ice,
    Storm,
    Mines,
    Swarm,
    Darkness,
    BlackHole,
}

impl Rule {
    pub const ALL: [Rule; 6] = [
        Rule::Ice,
        Rule::Storm,
        Rule::Mines,
        Rule::Swarm,
        Rule::Darkness,
        Rule::BlackHole,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Rule::Ice => "FROZEN DRIFT",
            Rule::Storm => "THUNDERSTORM",
            Rule::Mines => "MINEFIELD",
            Rule::Swarm => "HORDE",
            Rule::Darkness => "DARKNESS",
            Rule::BlackHole => "BLACK HOLE",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Rule::Ice => "YOUR SHIP SLIDES AND TAKES LONG TO STOP",
            Rule::Storm => "LIGHTNING STRIKES WHERE THE GROUND GLOWS",
            Rule::Mines => "LOOSE ROCKS BLOW UP AND HURT EVERYONE",
            Rule::Swarm => "MANY MORE ENEMIES, EACH HALF AS TOUGH",
            Rule::Darkness => "YOU ONLY SEE WHAT IS AROUND YOU",
            Rule::BlackHole => "EVERYTHING IS PULLED INTO IT",
        }
    }

    /// Whether it can go along with another and still be fair: nobody should fall
    /// into what they cannot see, or slide into what does not let go.
    pub fn mixes_with(self, other: Rule) -> bool {
        match (self.min(other), self.max(other)) {
            (Rule::Ice, Rule::BlackHole) => false,
            (Rule::Mines, Rule::Darkness) | (Rule::Darkness, Rule::BlackHole) => false,
            (a, b) => a != b,
        }
    }

    /// How to make the best of it.
    pub fn advice(self) -> &'static str {
        match self {
            Rule::Ice => "LET GO EARLY, AND TURN AHEAD OF TIME",
            Rule::Storm => "KEEP MOVING, AND LEAVE THE RINGS",
            Rule::Mines => "SHOOT THEM WHEN ENEMIES ARE CLOSE",
            Rule::Swarm => "AIM WHERE THEY CROWD TOGETHER",
            Rule::Darkness => "WATCH FOR EYES, AND FOR SHOTS",
            Rule::BlackHole => "LURE ENEMIES INTO IT, AND STAY AWAY",
        }
    }
}

/// What enemies turn into, for good.
///
/// - `Frenzy`: they are faster.
/// - `Volatile`: they blow up a moment after they die.
/// - `Regrowth`: they heal once left alone for a while.
/// - `Forking`: their shots split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mutation {
    Frenzy,
    Volatile,
    Regrowth,
    Forking,
}

impl Mutation {
    pub const ALL: [Mutation; 4] = [
        Mutation::Frenzy,
        Mutation::Volatile,
        Mutation::Regrowth,
        Mutation::Forking,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mutation::Frenzy => "FRENZY",
            Mutation::Volatile => "VOLATILE",
            Mutation::Regrowth => "REGROWTH",
            Mutation::Forking => "FORKING",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Mutation::Frenzy => "ENEMIES ARE FASTER FROM NOW ON",
            Mutation::Volatile => "ENEMIES BLOW UP WHEN THEY DIE",
            Mutation::Regrowth => "ENEMIES HEAL WHEN LEFT ALONE",
            Mutation::Forking => "ENEMY SHOTS SPLIT IN FLIGHT",
        }
    }
}

/// Five waves somewhere nobody has been before.
///
/// - `seed`: what its looks and its name are made up from.
/// - `number`: how many sectors into the run it is, from 1.
/// - `rules`: what is different about it, two things at once far enough in.
/// - `mutation`: what coming here does to enemies.
/// - `prize`: the least rare the best card its boss gives is.
/// - `stop`: where the way there stops on the way, if anywhere.
/// - `stopover`: it is only a stop between two sectors of the campaign, not a
///   sector of its own.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sector {
    pub seed:     u64,
    pub number:   u32,
    pub rules:    Vec<Rule>,
    pub mutation: Option<Mutation>,
    pub shape:    Shape,
    pub prize:    Tier,
    pub stop:     Option<Stop>,
    pub stopover: bool,
}

impl Sector {
    /// The sector `wave` is fought in, counting from 1.
    pub fn number_of(wave: u32) -> u32 {
        wave.saturating_sub(1) / BOSS_EVERY + 1
    }

    /// Where a run starts.
    pub fn first(rng: &mut Rng) -> Self {
        Self {
            seed:     rng.seed(),
            number:   1,
            rules:    vec![Rule::ALL[rng.index(Rule::ALL.len())]],
            mutation: None,
            shape:    Shape::ALL[rng.index(Shape::ALL.len())],
            prize:    Tier::Solar,
            stop:     None,
            stopover: false,
        }
    }

    /// Two stops to choose from between two sectors of the campaign.
    pub fn stopovers(number: u32, without: Option<Stop>, rng: &mut Rng) -> [Self; 2] {
        let stops: [Stop; 2] = stop::pair(false, without, rng);
        stops.map(|stop: Stop| Self {
            seed: 0,
            number,
            rules: Vec::new(),
            mutation: None,
            shape: Shape::Open,
            prize: Tier::Void,
            stop: Some(stop),
            stopover: true,
        })
    }

    /// Two ways on to the sector of that `number`, nothing alike, neither
    /// stopping at the one `without`. The deadlier pays better.
    pub fn routes(number: u32, without: Option<Stop>, rng: &mut Rng) -> [Self; 2] {
        let pair = |rng: &mut Rng, count: usize| -> [usize; 2] {
            let first: usize = rng.index(count);
            [first, (first + 1 + rng.index(count - 1)) % count]
        };
        let rules: [Vec<Rule>; 2] = Self::draw_rules(number, rng);
        let danger = |i: usize| -> (usize, Option<&Rule>) {
            let total: usize = rules[i].iter().map(|rule: &Rule| *rule as usize).sum();
            (total, rules[i].iter().max())
        };
        let mutations: [Mutation; 2] = pair(rng, Mutation::ALL.len()).map(|i: usize| Mutation::ALL[i]);
        let shapes: [Shape; 2] = pair(rng, Shape::ALL.len()).map(|i: usize| Shape::ALL[i]);
        let stops: [Stop; 2] = stop::pair(true, without, rng);

        std::array::from_fn(|i: usize| Self {
            seed: rng.seed(),
            number,
            rules: rules[i].clone(),
            mutation: Some(mutations[i]),
            shape: shapes[i],
            prize: if danger(i) > danger(1 - i) {
                Tier::Void
            } else {
                Tier::Solar
            },
            stop: Some(stops[i]),
            stopover: false,
        })
    }

    /// The rules of two ways on to the sector of that `number`, none in common.
    fn draw_rules(number: u32, rng: &mut Rng) -> [Vec<Rule>; 2] {
        let count: usize = if number < TWICE_FROM { 1 } else { 2 };
        loop {
            let mut left: Vec<Rule> = Rule::ALL.into();
            let drawn: [Vec<Rule>; 2] = std::array::from_fn(|_: usize| {
                let mut rules: Vec<Rule> = (0..count)
                    .map(|_: usize| left.swap_remove(rng.index(left.len())))
                    .collect();
                rules.sort();
                rules
            });
            let fair = |rules: &Vec<Rule>| -> bool { rules.windows(2).all(|two: &[Rule]| two[0].mixes_with(two[1])) };
            if drawn.iter().all(fair) {
                return drawn;
            }
        }
    }

    /// What it is called before anyone knows its name.
    pub fn title(&self) -> String {
        format!("SECTOR {}", roman(self.number))
    }
}

/// A run through sectors without end.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Voyage {
    pub sector:    Sector,
    pub mutations: Vec<Mutation>,
}

impl Voyage {
    pub fn new(sector: Sector) -> Self {
        Self {
            mutations: sector.mutation.into_iter().collect(),
            sector,
        }
    }

    /// Goes on to another sector. What it did to enemies on the way stays.
    pub fn enter(&mut self, sector: Sector) {
        self.mutations.extend(sector.mutation);
        self.sector = sector;
    }

    /// How many times over enemies have mutated a certain way.
    pub fn level(&self, mutation: Mutation) -> u32 {
        self.mutations.iter().filter(|m: &&Mutation| **m == mutation).count() as u32
    }
}

/// A number as the ancients wrote it.
pub fn roman(number: u32) -> String {
    const DIGITS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];

    let mut left: u32 = number;
    let mut text: String = String::new();
    for (value, digits) in DIGITS {
        while left >= value {
            left -= value;
            text.push_str(digits);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_routes_are_never_alike_and_the_deadlier_pays_better() {
        let mut rng: Rng = Rng::new(4);
        for number in 2..400 {
            let [a, b]: [Sector; 2] = Sector::routes(number, None, &mut rng);
            assert!(a.rules.iter().all(|rule: &Rule| !b.rules.contains(rule)));
            assert_ne!(a.mutation, b.mutation);
            assert_ne!(a.shape, b.shape);
            assert_ne!(a.seed, b.seed);
            assert_ne!(a.prize, b.prize);
            if number < TWICE_FROM {
                assert_eq!(a.rules > b.rules, a.prize > b.prize);
            }
            assert!(a.mutation.is_some() && a.number == number);
        }
    }

    #[test]
    fn rules_come_in_pairs_from_the_fourth_sector_on_and_only_fair_ones() {
        let mut rng: Rng = Rng::new(6);
        let mut seen: Vec<Vec<Rule>> = Vec::new();
        for number in (1..9).cycle().take(4000) {
            for sector in Sector::routes(number, None, &mut rng) {
                assert_eq!(sector.rules.len(), if number < 4 { 1 } else { 2 });
                if sector.rules.len() == 2 && !seen.contains(&sector.rules) {
                    seen.push(sector.rules);
                }
            }
        }
        assert_eq!(seen.len(), 12);
        assert!(seen.iter().all(|two: &Vec<Rule>| two[0].mixes_with(two[1])));
        for (a, b) in [
            (Rule::Ice, Rule::BlackHole),
            (Rule::Darkness, Rule::Mines),
            (Rule::BlackHole, Rule::Darkness),
        ] {
            assert!(!a.mixes_with(b) && !b.mixes_with(a) && !a.mixes_with(a));
        }
    }

    #[test]
    fn mutations_add_up_from_the_second_sector_on() {
        let mut rng: Rng = Rng::new(9);
        let mut voyage: Voyage = Voyage::new(Sector::first(&mut rng));
        assert!(voyage.mutations.is_empty());

        for number in 2..12 {
            let [next, _]: [Sector; 2] = Sector::routes(number, None, &mut rng);
            let mutation: Mutation = next.mutation.unwrap();
            let before: u32 = voyage.level(mutation);
            voyage.enter(next);
            assert_eq!(voyage.level(mutation), before + 1);
            assert_eq!(voyage.mutations.len() as u32, number - 1);
        }
    }

    #[test]
    fn sectors_are_five_waves_long_and_counted_like_the_ancients_did() {
        let numbers: Vec<u32> = [1, 5, 6, 10, 26, 31].map(Sector::number_of).into();
        assert_eq!(numbers, vec![1, 1, 2, 2, 6, 7]);
        let written: Vec<String> = [1, 4, 7, 9, 14, 40, 99].map(roman).into();
        assert_eq!(written, vec!["I", "IV", "VII", "IX", "XIV", "XL", "XCIX"]);
    }
}

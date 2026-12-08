use crate::{
    arena::Shape,
    common::{BOSS_EVERY, Rng},
    deck::Tier,
};

/// What is different about a sector, from the gentlest to the deadliest.
///
/// - `Ice`: the ship slides around.
/// - `Storm`: lightning strikes where the ground gives warning.
/// - `Mines`: rocks that blow up at a touch or a shot.
/// - `Swarm`: many more enemies, each half as tough.
/// - `Darkness`: only what is around the ship can be seen.
/// - `BlackHole`: everything is pulled in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
/// - `mutation`: what coming here does to enemies.
/// - `prize`: the least rare the best card its boss gives is.
#[derive(Debug, Clone, PartialEq)]
pub struct Sector {
    pub seed:     u64,
    pub number:   u32,
    pub rule:     Rule,
    pub mutation: Option<Mutation>,
    pub shape:    Shape,
    pub prize:    Tier,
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
            rule:     Rule::ALL[rng.index(Rule::ALL.len())],
            mutation: None,
            shape:    Shape::ALL[rng.index(Shape::ALL.len())],
            prize:    Tier::Solar,
        }
    }

    /// Two ways on to the sector of that `number`, nothing alike. The deadlier
    /// pays better.
    pub fn routes(number: u32, rng: &mut Rng) -> [Self; 2] {
        let pair = |rng: &mut Rng, count: usize| -> [usize; 2] {
            let first: usize = rng.index(count);
            [first, (first + 1 + rng.index(count - 1)) % count]
        };
        let rules: [Rule; 2] = pair(rng, Rule::ALL.len()).map(|i: usize| Rule::ALL[i]);
        let mutations: [Mutation; 2] = pair(rng, Mutation::ALL.len()).map(|i: usize| Mutation::ALL[i]);
        let shapes: [Shape; 2] = pair(rng, Shape::ALL.len()).map(|i: usize| Shape::ALL[i]);

        std::array::from_fn(|i: usize| Self {
            seed: rng.seed(),
            number,
            rule: rules[i],
            mutation: Some(mutations[i]),
            shape: shapes[i],
            prize: if rules[i] > rules[1 - i] {
                Tier::Void
            } else {
                Tier::Solar
            },
        })
    }

    /// What it is called before anyone knows its name.
    pub fn title(&self) -> String {
        format!("SECTOR {}", roman(self.number))
    }
}

/// A run through sectors without end.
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
            let [a, b]: [Sector; 2] = Sector::routes(number, &mut rng);
            assert_ne!(a.rule, b.rule);
            assert_ne!(a.mutation, b.mutation);
            assert_ne!(a.shape, b.shape);
            assert_ne!(a.seed, b.seed);
            assert_eq!(a.rule > b.rule, a.prize > b.prize);
            assert!(a.mutation.is_some() && a.number == number);
        }
    }

    #[test]
    fn mutations_add_up_from_the_second_sector_on() {
        let mut rng: Rng = Rng::new(9);
        let mut voyage: Voyage = Voyage::new(Sector::first(&mut rng));
        assert!(voyage.mutations.is_empty());

        for number in 2..12 {
            let [next, _]: [Sector; 2] = Sector::routes(number, &mut rng);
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

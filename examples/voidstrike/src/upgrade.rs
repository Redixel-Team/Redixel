use crate::{
    common::{BOOST_DRAIN, BOOST_REGEN, CHARGE_TIME},
    ship::Ship,
    weapon::WeaponType,
};

/// Which part of the tree an upgrade is on. Those of other ships than the one
/// being flown are out of reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Ship(Ship),
    Attack,
    Hull,
    Charge,
    Arsenal(WeaponType),
}

/// What an upgrade is: what it says, how many ranks it has and what each costs,
/// the upgrade that has to be taken before it, and the one it rules out.
pub struct Info {
    pub name:        &'static str,
    pub description: &'static str,
    pub cap:         u32,
    pub cost:        u32,
    pub group:       Group,
    pub parent:      Option<Upgrade>,
    pub rival:       Option<Upgrade>,
}

impl Info {
    fn new(name: &'static str, description: &'static str, cap: u32, group: Group) -> Self {
        Self {
            name,
            description,
            cap,
            cost: 1,
            group,
            parent: None,
            rival: None,
        }
    }

    fn after(self, parent: Upgrade) -> Self {
        Self {
            parent: Some(parent),
            ..self
        }
    }

    fn or(self, rival: Upgrade) -> Self {
        Self {
            rival: Some(rival),
            ..self
        }
    }

    fn costing(self, cost: u32) -> Self {
        Self { cost, ..self }
    }
}

/// A permanent bonus bought with points between waves, in ranks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Upgrade {
    FuelCell,
    Reactor,
    Nova,
    Afterburner,
    Plating,
    Prow,
    Aegis,
    Mirror,
    PhaseCoil,
    Ambush,
    Decoy,
    PhaseShift,
    PowerCore,
    Overclock,
    Targeting,
    Drone,
    Hypercycle,
    Pinpoint,
    Bulkheads,
    Nanobots,
    Salvage,
    Tractor,
    Failsafe,
    Meltdown,
    Capacitor,
    Overload,
    Siphon,
    TwinCell,
    Overdrive,
    Tracker,
    Rebound,
    MassDriver,
    Molten,
    Cryo,
    ChainReaction,
    Cluster,
    Warhead,
    Conductor,
    Recycler,
    Fission,
    Gravity,
    Stasis,
    Relay,
}

/// Why an upgrade cannot be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    WrongShip,
    Parent(Upgrade),
    Rival(Upgrade),
    Maxed,
    Points,
}

impl Upgrade {
    /// Every upgrade, each group together and from its root down.
    pub const ALL: [Upgrade; 43] = [
        Upgrade::FuelCell,
        Upgrade::Reactor,
        Upgrade::Nova,
        Upgrade::Afterburner,
        Upgrade::Plating,
        Upgrade::Prow,
        Upgrade::Aegis,
        Upgrade::Mirror,
        Upgrade::PhaseCoil,
        Upgrade::Ambush,
        Upgrade::Decoy,
        Upgrade::PhaseShift,
        Upgrade::PowerCore,
        Upgrade::Overclock,
        Upgrade::Targeting,
        Upgrade::Drone,
        Upgrade::Hypercycle,
        Upgrade::Pinpoint,
        Upgrade::Bulkheads,
        Upgrade::Nanobots,
        Upgrade::Salvage,
        Upgrade::Tractor,
        Upgrade::Failsafe,
        Upgrade::Meltdown,
        Upgrade::Capacitor,
        Upgrade::Overload,
        Upgrade::Siphon,
        Upgrade::TwinCell,
        Upgrade::Overdrive,
        Upgrade::Tracker,
        Upgrade::Rebound,
        Upgrade::MassDriver,
        Upgrade::Molten,
        Upgrade::Cryo,
        Upgrade::ChainReaction,
        Upgrade::Cluster,
        Upgrade::Warhead,
        Upgrade::Conductor,
        Upgrade::Recycler,
        Upgrade::Fission,
        Upgrade::Gravity,
        Upgrade::Stasis,
        Upgrade::Relay,
    ];

    /// The whole tree.
    pub fn info(self) -> Info {
        match self {
            Upgrade::FuelCell => Info::new("FUEL CELL", "BOOST LASTS 25% LONGER", 3, Group::Ship(Ship::Vanguard)),
            Upgrade::Reactor => Info::new("REACTOR", "ENERGY RETURNS 30% FASTER", 3, Group::Ship(Ship::Vanguard))
                .after(Upgrade::FuelCell),
            Upgrade::Nova => Info::new("NOVA", "BOOSTING BLASTS NEARBY ENEMIES", 2, Group::Ship(Ship::Vanguard))
                .after(Upgrade::Reactor),
            Upgrade::Afterburner => {
                Info::new("AFTERBURNER", "FIRE 40% FASTER WHILE BOOSTING", 1, Group::Ship(Ship::Vanguard))
                    .after(Upgrade::Nova)
            }
            Upgrade::Plating => Info::new("PLATING", "+25 HULL, AND REPAIRS 25", 3, Group::Ship(Ship::Bulwark)),
            Upgrade::Prow => Info::new("RAMMING PROW", "RAMMING DEALS 50% MORE DAMAGE", 3, Group::Ship(Ship::Bulwark))
                .after(Upgrade::Plating),
            Upgrade::Aegis => {
                Info::new("AEGIS", "BLOCKS A HIT NOW AND THEN", 2, Group::Ship(Ship::Bulwark)).after(Upgrade::Prow)
            }
            Upgrade::Mirror => Info::new("MIRROR FIELD", "YOUR SHIELD SENDS SHOTS BACK", 1, Group::Ship(Ship::Bulwark))
                .after(Upgrade::Aegis),
            Upgrade::PhaseCoil => Info::new("PHASE COIL", "WARPING COSTS 15% LESS", 3, Group::Ship(Ship::Phantom)),
            Upgrade::Ambush => Info::new("AMBUSH", "+25% DAMAGE RIGHT AFTER WARPING", 3, Group::Ship(Ship::Phantom))
                .after(Upgrade::PhaseCoil),
            Upgrade::Decoy => Info::new("DECOY", "LEAVES BEHIND A DECOY THAT EXPLODES", 2, Group::Ship(Ship::Phantom))
                .after(Upgrade::Ambush),
            Upgrade::PhaseShift => Info::new(
                "PHASE SHIFT",
                "UNTOUCHABLE FOR A SECOND AFTER WARPING",
                1,
                Group::Ship(Ship::Phantom),
            )
            .after(Upgrade::Decoy),
            Upgrade::PowerCore => Info::new("POWER CORE", "+15% DAMAGE", 5, Group::Attack),
            Upgrade::Overclock => Info::new("OVERCLOCK", "+12% FIRE RATE", 5, Group::Attack).after(Upgrade::PowerCore),
            Upgrade::Targeting => {
                Info::new("TARGETING", "+8% CHANCE OF DOUBLE DAMAGE", 3, Group::Attack).after(Upgrade::Overclock)
            }
            Upgrade::Drone => {
                Info::new("DRONE", "+1 DRONE FIGHTING BY YOUR SIDE", 2, Group::Attack).after(Upgrade::Targeting)
            }
            Upgrade::Hypercycle => Info::new("HYPERCYCLE", "+60% FIRE RATE, -25% DAMAGE", 1, Group::Attack)
                .after(Upgrade::Drone)
                .or(Upgrade::Pinpoint),
            Upgrade::Pinpoint => {
                Info::new("PINPOINT", "CRITICALS HIT 4X, +10% CHANCE, -20% FIRE RATE", 1, Group::Attack)
                    .after(Upgrade::Drone)
                    .or(Upgrade::Hypercycle)
            }
            Upgrade::Bulkheads => Info::new("BULKHEADS", "+20 HULL, AND REPAIRS 20", 5, Group::Hull),
            Upgrade::Nanobots => {
                Info::new("NANOBOTS", "REPAIR 8 HULL AFTER EVERY WAVE", 3, Group::Hull).after(Upgrade::Bulkheads)
            }
            Upgrade::Salvage => {
                Info::new("SALVAGE", "REPAIRS 1 HULL PER KILL", 3, Group::Hull).after(Upgrade::Nanobots)
            }
            Upgrade::Tractor => {
                Info::new("TRACTOR BEAM", "PULLS IN SUPPLIES FROM FARTHER AWAY", 2, Group::Hull).after(Upgrade::Salvage)
            }
            Upgrade::Failsafe => Info::new("FAILSAFE", "ONCE PER WAVE, SURVIVE A FATAL HIT", 1, Group::Hull)
                .after(Upgrade::Tractor)
                .or(Upgrade::Meltdown),
            Upgrade::Meltdown => Info::new("MELTDOWN", "+60% DAMAGE BELOW 40% HULL", 1, Group::Hull)
                .after(Upgrade::Tractor)
                .or(Upgrade::Failsafe),
            Upgrade::Capacitor => Info::new("CAPACITOR", "CHARGES SHOTS 25% FASTER", 3, Group::Charge),
            Upgrade::Overload => {
                Info::new("OVERLOAD", "+30% CHARGED SHOT DAMAGE", 3, Group::Charge).after(Upgrade::Capacitor)
            }
            Upgrade::Siphon => {
                Info::new("SIPHON", "EVERY KILL CHARGES YOUR SHOT BY 5%", 3, Group::Charge).after(Upgrade::Overload)
            }
            Upgrade::TwinCell => Info::new("TWIN CELL", "A FULL CHARGE FIRES TWICE", 1, Group::Charge)
                .after(Upgrade::Siphon)
                .or(Upgrade::Overdrive),
            Upgrade::Overdrive => Info::new("OVERDRIVE", "+40% DAMAGE WHILE A FULL CHARGE IS STORED", 1, Group::Charge)
                .after(Upgrade::Siphon)
                .or(Upgrade::TwinCell),
            Upgrade::Tracker => {
                Info::new("TRACKER", "BOLTS CURVE TOWARDS ENEMIES", 1, Group::Arsenal(WeaponType::Pulse))
                    .or(Upgrade::Rebound)
                    .costing(2)
            }
            Upgrade::Rebound => Info::new("REBOUND", "BOLTS BOUNCE TWICE", 1, Group::Arsenal(WeaponType::Pulse))
                .or(Upgrade::Tracker)
                .costing(2),
            Upgrade::MassDriver => Info::new(
                "MASS DRIVER",
                "FIRES ONE HEAVY, LONG-RANGE SLUG",
                1,
                Group::Arsenal(WeaponType::Scatter),
            )
            .or(Upgrade::Molten)
            .costing(2),
            Upgrade::Molten => Info::new(
                "MOLTEN SHARDS",
                "SHARDS SET ENEMIES ON FIRE",
                1,
                Group::Arsenal(WeaponType::Scatter),
            )
            .or(Upgrade::MassDriver)
            .costing(2),
            Upgrade::Cryo => Info::new("CRYO JET", "FREEZING JETS SLOW ENEMIES", 1, Group::Arsenal(WeaponType::Flare))
                .or(Upgrade::ChainReaction)
                .costing(2),
            Upgrade::ChainReaction => Info::new(
                "CHAIN REACTION",
                "BURNING ENEMIES EXPLODE AS THEY DIE",
                1,
                Group::Arsenal(WeaponType::Flare),
            )
            .or(Upgrade::Cryo)
            .costing(2),
            Upgrade::Cluster => {
                Info::new("CLUSTER", "MISSILES SPLIT INTO THREE", 1, Group::Arsenal(WeaponType::Missiles))
                    .or(Upgrade::Warhead)
                    .costing(2)
            }
            Upgrade::Warhead => Info::new("WARHEAD", "MISSILES EXPLODE", 1, Group::Arsenal(WeaponType::Missiles))
                .or(Upgrade::Cluster)
                .costing(2),
            Upgrade::Conductor => Info::new(
                "CONDUCTOR",
                "HITS ARC TO NEARBY ENEMIES",
                1,
                Group::Arsenal(WeaponType::Railgun),
            )
            .or(Upgrade::Recycler)
            .costing(2),
            Upgrade::Recycler => Info::new("RECYCLER", "KILLS GIVE AMMO BACK", 1, Group::Arsenal(WeaponType::Railgun))
                .or(Upgrade::Conductor)
                .costing(2),
            Upgrade::Fission => Info::new("FISSION", "BOLTS SPLIT INTO THREE", 1, Group::Arsenal(WeaponType::Plasma))
                .or(Upgrade::Gravity)
                .costing(2),
            Upgrade::Gravity => Info::new("GRAVITY", "BOLTS DRAG ENEMIES ALONG", 1, Group::Arsenal(WeaponType::Plasma))
                .or(Upgrade::Fission)
                .costing(2),
            Upgrade::Stasis => {
                Info::new("STASIS", "LIGHTNING FREEZES FOR A MOMENT", 1, Group::Arsenal(WeaponType::Ion))
                    .or(Upgrade::Relay)
                    .costing(2)
            }
            Upgrade::Relay => Info::new("RELAY", "LIGHTNING JUMPS 3 MORE TIMES", 1, Group::Arsenal(WeaponType::Ion))
                .or(Upgrade::Stasis)
                .costing(2),
        }
    }

    /// The upgrades `ship` can ever take.
    pub fn available(ship: Ship) -> impl Iterator<Item = Upgrade> {
        Self::ALL
            .into_iter()
            .filter(move |t: &Upgrade| !matches!(t.info().group, Group::Ship(other) if other != ship))
    }
}

/// The ship being flown, the upgrades taken so far, the points left to spend on
/// more, and the player stats it all adds up to.
pub struct Loadout {
    pub points: u32,
    pub ship:   Ship,
    ranks:      [u32; Upgrade::ALL.len()],
}

impl Loadout {
    pub fn new(ship: Ship) -> Self {
        Self {
            points: 0,
            ship,
            ranks: [0; Upgrade::ALL.len()],
        }
    }

    /// How many ranks of `upgrade` have been taken.
    pub fn rank(&self, upgrade: Upgrade) -> u32 {
        self.ranks[upgrade as usize]
    }

    pub fn has(&self, upgrade: Upgrade) -> bool {
        self.rank(upgrade) > 0
    }

    pub fn maxed(&self, upgrade: Upgrade) -> bool {
        self.rank(upgrade) >= upgrade.info().cap
    }

    /// What stands in the way of taking `upgrade`, if anything.
    pub fn obstacle(&self, upgrade: Upgrade) -> Option<Obstacle> {
        let info: Info = upgrade.info();

        if matches!(info.group, Group::Ship(ship) if ship != self.ship) {
            return Some(Obstacle::WrongShip);
        }
        if self.maxed(upgrade) {
            return Some(Obstacle::Maxed);
        }
        if let Some(rival) = info.rival.filter(|r: &Upgrade| self.has(*r)) {
            return Some(Obstacle::Rival(rival));
        }
        if let Some(parent) = info.parent.filter(|p: &Upgrade| !self.has(*p)) {
            return Some(Obstacle::Parent(parent));
        }

        (self.points < info.cost).then_some(Obstacle::Points)
    }

    /// Spends points on `upgrade`, and reports whether that was possible.
    pub fn take(&mut self, upgrade: Upgrade) -> bool {
        if self.obstacle(upgrade).is_some() {
            return false;
        }

        self.points -= upgrade.info().cost;
        self.ranks[upgrade as usize] += 1;
        true
    }

    /// Whether any of `weapon`'s fusions has been taken.
    pub fn invested_in(&self, weapon: WeaponType) -> bool {
        Upgrade::ALL
            .into_iter()
            .any(|t: Upgrade| t.info().group == Group::Arsenal(weapon) && self.has(t))
    }

    fn scaled(&self, upgrade: Upgrade, per_rank: f32) -> f32 {
        1.0 + self.rank(upgrade) as f32 * per_rank
    }

    fn if_has(&self, upgrade: Upgrade, factor: f32) -> f32 {
        if self.has(upgrade) { factor } else { 1.0 }
    }

    pub fn damage_multiplier(&self) -> f32 {
        self.scaled(Upgrade::PowerCore, 0.15) * self.if_has(Upgrade::Hypercycle, 0.75)
    }

    pub fn fire_rate_multiplier(&self) -> f32 {
        self.scaled(Upgrade::Overclock, 0.12)
            * self.if_has(Upgrade::Hypercycle, HYPERCYCLE_RATE)
            * self.if_has(Upgrade::Pinpoint, 0.8)
    }

    /// How much ammo each shot takes. The extra ones a hypercycled gun fires are free.
    pub fn ammo_per_shot(&self) -> f32 {
        1.0 / self.if_has(Upgrade::Hypercycle, HYPERCYCLE_RATE)
    }

    pub fn crit_chance(&self) -> f32 {
        self.rank(Upgrade::Targeting) as f32 * 0.08 + if self.has(Upgrade::Pinpoint) { 0.1 } else { 0.0 }
    }

    pub fn crit_multiplier(&self) -> f32 {
        if self.has(Upgrade::Pinpoint) { 4.0 } else { 2.0 }
    }

    pub fn charge_time(&self) -> f32 {
        CHARGE_TIME / self.scaled(Upgrade::Capacitor, 0.25)
    }

    pub fn charged_multiplier(&self) -> f32 {
        self.damage_multiplier() * self.scaled(Upgrade::Overload, 0.3)
    }

    pub fn charge_per_kill(&self) -> f32 {
        self.rank(Upgrade::Siphon) as f32 * 0.05
    }

    pub fn max_health(&self) -> f32 {
        let plating: f32 = self.rank(Upgrade::Plating) as f32 * 25.0;
        self.ship.stats().health + self.rank(Upgrade::Bulkheads) as f32 * 20.0 + plating
    }

    pub fn repair(&self) -> f32 {
        self.rank(Upgrade::Nanobots) as f32 * 8.0
    }

    pub fn health_per_kill(&self) -> f32 {
        self.rank(Upgrade::Salvage) as f32
    }

    /// Seconds between blocked hits, if the aegis has been taken.
    pub fn aegis_time(&self) -> Option<f32> {
        let rank: u32 = self.rank(Upgrade::Aegis);
        (rank > 0).then_some(30.0 - rank as f32 * 8.0)
    }

    pub fn energy_drain(&self) -> f32 {
        BOOST_DRAIN / self.scaled(Upgrade::FuelCell, 0.25)
    }

    pub fn energy_regen(&self) -> f32 {
        BOOST_REGEN * self.scaled(Upgrade::Reactor, 0.3)
    }

    pub fn ram_multiplier(&self) -> f32 {
        self.scaled(Upgrade::Prow, 0.5)
    }

    pub fn ambush_multiplier(&self) -> f32 {
        self.scaled(Upgrade::Ambush, 0.25)
    }

    /// The fraction of the energy bar a warp takes.
    pub fn warp_cost(&self) -> f32 {
        WARP_COST * self.scaled(Upgrade::PhaseCoil, -0.15)
    }

    pub fn tractor_range(&self) -> f32 {
        self.rank(Upgrade::Tractor) as f32 * 170.0
    }
}

/// How much faster a hypercycled gun fires.
const HYPERCYCLE_RATE: f32 = 1.6;

const WARP_COST: f32 = 0.4;

#[cfg(test)]
impl Loadout {
    pub fn grant(&mut self, upgrade: Upgrade) {
        self.ranks[upgrade as usize] += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_is_well_formed() {
        for (index, upgrade) in Upgrade::ALL.into_iter().enumerate() {
            let info: Info = upgrade.info();
            assert_eq!(upgrade as usize, index);
            assert!(info.cap > 0 && info.cost > 0);

            if let Some(parent) = info.parent {
                assert_eq!(parent.info().group, info.group, "{upgrade:?}");
                assert!((parent as usize) < index, "{upgrade:?}");
            }
            if let Some(rival) = info.rival {
                assert_eq!(rival.info().rival, Some(upgrade));
                assert_eq!(rival.info().group, info.group, "{upgrade:?}");
            }
        }
        for ship in Ship::ALL {
            assert_eq!(Upgrade::available(ship).count(), 35);
        }
    }

    #[test]
    fn points_parents_caps_and_ships_all_gate_a_upgrade() {
        let mut loadout: Loadout = Loadout::new(Ship::Vanguard);
        assert_eq!(loadout.obstacle(Upgrade::PowerCore), Some(Obstacle::Points));

        loadout.points = 1;
        assert_eq!(loadout.obstacle(Upgrade::MassDriver), Some(Obstacle::Points));
        assert_eq!(loadout.obstacle(Upgrade::Overclock), Some(Obstacle::Parent(Upgrade::PowerCore)));
        assert_eq!(loadout.obstacle(Upgrade::Plating), Some(Obstacle::WrongShip));

        loadout.points = 100;
        while loadout.take(Upgrade::PowerCore) {}
        assert_eq!(loadout.obstacle(Upgrade::PowerCore), Some(Obstacle::Maxed));
        assert_eq!(loadout.points, 100 - Upgrade::PowerCore.info().cap);
    }

    #[test]
    fn rivals_shut_each_other_out() {
        for upgrade in Upgrade::ALL {
            let Some(rival) = upgrade.info().rival else { continue };
            let mut loadout: Loadout = Loadout::new(Ship::Vanguard);
            loadout.points = 100;
            if let Some(parent) = upgrade.info().parent {
                loadout.grant(parent);
            }
            assert!(loadout.take(upgrade), "{upgrade:?}");
            assert_eq!(loadout.obstacle(rival), Some(Obstacle::Rival(upgrade)));
        }
    }

    #[test]
    fn a_whole_run_cannot_afford_the_whole_tree() {
        for ship in Ship::ALL {
            let mut loadout: Loadout = Loadout::new(ship);
            loadout.points = 1000;
            for _ in 0..5 {
                for upgrade in Upgrade::available(ship) {
                    while loadout.take(upgrade) {}
                }
            }
            assert!(1000 - loadout.points > 55, "{ship:?} costs {}", 1000 - loadout.points);
            assert!(loadout.warp_cost() > 0.0 && loadout.energy_drain() > 0.0);
        }
    }
}

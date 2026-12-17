use crate::{
    common::{BOOST_DRAIN, BOOST_REGEN, CHARGE_REST, CHARGE_TIME, Rgb},
    deck::{Ascent, Card, TUNING_CAP, Tuning},
    relic::Relic,
    ship::Ship,
    weapon::WeaponType,
};

/// What an upgrade is about. Those of other ships than the one being flown are
/// out of reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Ship(Ship),
    Attack,
    Hull,
    Charge,
    Arsenal(WeaponType),
    Ability(Ship),
}

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Ship(ship) => ship.name(),
            Group::Attack => "ATTACK",
            Group::Hull => "HULL",
            Group::Charge => "CHARGE",
            Group::Arsenal(weapon) => weapon.name(),
            Group::Ability(ship) => ship.ability(),
        }
    }

    pub fn color(self) -> Rgb {
        match self {
            Group::Ship(ship) => ship.stats().color,
            Group::Attack => (255, 120, 100),
            Group::Hull => (110, 240, 140),
            Group::Charge => (255, 205, 90),
            Group::Arsenal(weapon) => weapon.color(),
            Group::Ability(ship) => ship.stats().color,
        }
    }
}

/// What an upgrade is: what it says, how many ranks it has, the upgrade that has
/// to be taken before it, and the one it rules out. `gain` is the figure each
/// rank adds to, what it is a figure of, and its unit.
pub struct Info {
    pub name:        &'static str,
    pub description: &'static str,
    pub cap:         u32,
    pub group:       Group,
    pub parent:      Option<Upgrade>,
    pub rival:       Option<Upgrade>,
    pub gain:        Option<(&'static str, u32, &'static str)>,
}

impl Info {
    fn new(name: &'static str, description: &'static str, cap: u32, group: Group) -> Self {
        Self {
            name,
            description,
            cap,
            group,
            parent: None,
            rival: None,
            gain: None,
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

    fn gaining(self, what: &'static str, each: u32, unit: &'static str) -> Self {
        Self {
            gain: Some((what, each, unit)),
            ..self
        }
    }
}

/// A permanent bonus, in ranks: bought from the tree with points, or for a
/// weapon's fusions and what a ship's ability can learn played as a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    Quake,
    Concussion,
    Venom,
    Skewer,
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
    Refuel,
    Broadside,
    HotCore,
    SplitComet,
    CometRider,
    Absorber,
    Repulsor,
    WreckingBall,
    FullCircle,
    Grudge,
    ColdJump,
    NeedleStorm,
    Harvest,
    BladeDance,
    Blackout,
    LongWatch,
    WideDome,
    Sanctuary,
    Emplacement,
    SplitDisc,
    SawEdge,
    Aftershock,
    TarField,
    TwinDomes,
    SteadyMirror,
    SentryDisc,
    Servos,
    Autoloader,
    HeavyBarrel,
    RocketPod,
    HotRivets,
    LiveWire,
    TwinTurrets,
    Scuttle,
    SpikeStrip,
    DeepRivets,
    Demolition,
    WideMaw,
    Bloodletting,
    Transfusion,
    Feast,
    Barbed,
    Hooked,
    SecondBite,
    Numbing,
    Gorged,
    ForkedTongue,
    HydraHook,
    LongHour,
    WideHour,
    BorrowedTime,
    Paradox,
    Reverb,
    Phased,
    Rewind,
    FullStop,
    Stopwatch,
    Interest,
    Yesterday,
}

impl Upgrade {
    /// Every upgrade, each group together.
    pub const ALL: [Upgrade; 106] = [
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
        Upgrade::Quake,
        Upgrade::Concussion,
        Upgrade::Venom,
        Upgrade::Skewer,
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
        Upgrade::Refuel,
        Upgrade::Broadside,
        Upgrade::HotCore,
        Upgrade::SplitComet,
        Upgrade::CometRider,
        Upgrade::Absorber,
        Upgrade::Repulsor,
        Upgrade::WreckingBall,
        Upgrade::FullCircle,
        Upgrade::Grudge,
        Upgrade::ColdJump,
        Upgrade::NeedleStorm,
        Upgrade::Harvest,
        Upgrade::BladeDance,
        Upgrade::Blackout,
        Upgrade::LongWatch,
        Upgrade::WideDome,
        Upgrade::Sanctuary,
        Upgrade::Emplacement,
        Upgrade::SplitDisc,
        Upgrade::SawEdge,
        Upgrade::Aftershock,
        Upgrade::TarField,
        Upgrade::TwinDomes,
        Upgrade::SteadyMirror,
        Upgrade::SentryDisc,
        Upgrade::Servos,
        Upgrade::Autoloader,
        Upgrade::HeavyBarrel,
        Upgrade::RocketPod,
        Upgrade::HotRivets,
        Upgrade::LiveWire,
        Upgrade::TwinTurrets,
        Upgrade::Scuttle,
        Upgrade::SpikeStrip,
        Upgrade::DeepRivets,
        Upgrade::Demolition,
        Upgrade::WideMaw,
        Upgrade::Bloodletting,
        Upgrade::Transfusion,
        Upgrade::Feast,
        Upgrade::Barbed,
        Upgrade::Hooked,
        Upgrade::SecondBite,
        Upgrade::Numbing,
        Upgrade::Gorged,
        Upgrade::ForkedTongue,
        Upgrade::HydraHook,
        Upgrade::LongHour,
        Upgrade::WideHour,
        Upgrade::BorrowedTime,
        Upgrade::Paradox,
        Upgrade::Reverb,
        Upgrade::Phased,
        Upgrade::Rewind,
        Upgrade::FullStop,
        Upgrade::Stopwatch,
        Upgrade::Interest,
        Upgrade::Yesterday,
    ];

    /// What each upgrade is.
    pub fn info(self) -> Info {
        match self {
            Upgrade::FuelCell => {
                Info::new("FUEL CELL", "BOOST LASTS LONGER", 3, Group::Ship(Ship::Vanguard)).gaining("FUEL", 25, "%")
            }
            Upgrade::Reactor => Info::new("REACTOR", "ENERGY RETURNS FASTER", 3, Group::Ship(Ship::Vanguard))
                .after(Upgrade::FuelCell)
                .gaining("RECOVERY", 30, "%"),
            Upgrade::Nova => Info::new("NOVA", "BOOSTING BLASTS NEARBY ENEMIES", 2, Group::Ship(Ship::Vanguard))
                .after(Upgrade::Reactor)
                .gaining("BLAST", 30, ""),
            Upgrade::Afterburner => {
                Info::new("AFTERBURNER", "FIRE 40% FASTER WHILE BOOSTING", 1, Group::Ship(Ship::Vanguard))
                    .after(Upgrade::Nova)
            }
            Upgrade::Plating => Info::new("PLATING", "MORE HULL, AND REPAIRS AS MUCH", 3, Group::Ship(Ship::Bulwark))
                .gaining("HULL", 25, ""),
            Upgrade::Prow => Info::new("RAMMING PROW", "RAMMING HITS HARDER", 3, Group::Ship(Ship::Bulwark))
                .after(Upgrade::Plating)
                .gaining("RAMMING", 50, "%"),
            Upgrade::Aegis => {
                Info::new("AEGIS", "BLOCKS A HIT NOW AND THEN", 2, Group::Ship(Ship::Bulwark)).after(Upgrade::Prow)
            }
            Upgrade::Mirror => Info::new("MIRROR FIELD", "YOUR SHIELD SENDS SHOTS BACK", 1, Group::Ship(Ship::Bulwark))
                .after(Upgrade::Aegis),
            Upgrade::PhaseCoil => Info::new("PHASE COIL", "WARPING COSTS LESS ENERGY", 3, Group::Ship(Ship::Phantom))
                .gaining("SAVING", 15, "%"),
            Upgrade::Ambush => Info::new("AMBUSH", "HIT HARDER RIGHT AFTER WARPING", 3, Group::Ship(Ship::Phantom))
                .after(Upgrade::PhaseCoil)
                .gaining("DAMAGE", 15, "%"),
            Upgrade::Decoy => Info::new("DECOY", "LEAVES BEHIND A DECOY THAT EXPLODES", 2, Group::Ship(Ship::Phantom))
                .after(Upgrade::Ambush)
                .gaining("BLAST", 50, ""),
            Upgrade::PhaseShift => Info::new(
                "PHASE SHIFT",
                "UNTOUCHABLE FOR LONGER AFTER WARPING",
                1,
                Group::Ship(Ship::Phantom),
            )
            .after(Upgrade::Decoy),
            Upgrade::PowerCore => {
                Info::new("POWER CORE", "BIGGER, BRIGHTER, STRONGER SHOTS", 5, Group::Attack).gaining("DAMAGE", 20, "%")
            }
            Upgrade::Overclock => Info::new("OVERCLOCK", "FIRE FASTER, AND DOUBLE UP ON SOME SHOTS", 5, Group::Attack)
                .after(Upgrade::PowerCore)
                .gaining("FIRE RATE", 10, "%"),
            Upgrade::Targeting => {
                Info::new("TARGETING", "CRITICALS DOUBLE THE DAMAGE AND HURT NEIGHBORS", 3, Group::Attack)
                    .after(Upgrade::Overclock)
                    .gaining("CRITICAL", 8, "%")
            }
            Upgrade::Drone => Info::new("DRONE", "ANOTHER DRONE FIGHTS BY YOUR SIDE", 2, Group::Attack)
                .after(Upgrade::Targeting)
                .gaining("DRONES", 1, ""),
            Upgrade::Hypercycle => Info::new("HYPERCYCLE", "+60% FIRE RATE, -25% DAMAGE", 1, Group::Attack)
                .after(Upgrade::Drone)
                .or(Upgrade::Pinpoint),
            Upgrade::Pinpoint => {
                Info::new("PINPOINT", "CRITICALS HIT 3X, +10% CHANCE, -20% FIRE RATE", 1, Group::Attack)
                    .after(Upgrade::Drone)
                    .or(Upgrade::Hypercycle)
            }
            Upgrade::Bulkheads => {
                Info::new("BULKHEADS", "MORE HULL, AND REPAIRS AS MUCH", 5, Group::Hull).gaining("HULL", 25, "")
            }
            Upgrade::Nanobots => Info::new("NANOBOTS", "REPAIRS HULL AFTER EVERY WAVE", 3, Group::Hull)
                .after(Upgrade::Bulkheads)
                .gaining("REPAIR", 10, ""),
            Upgrade::Salvage => Info::new("SALVAGE", "KILLS SEND YOU THEIR SCRAP, REPAIRING HULL", 3, Group::Hull)
                .after(Upgrade::Nanobots)
                .gaining("PER KILL", 1, ""),
            Upgrade::Tractor => {
                Info::new("TRACTOR BEAM", "PULLS IN SUPPLIES FROM FARTHER AWAY", 2, Group::Hull).after(Upgrade::Salvage)
            }
            Upgrade::Failsafe => Info::new("FAILSAFE", "ONCE PER WAVE, SURVIVE A FATAL HIT", 1, Group::Hull)
                .after(Upgrade::Tractor)
                .or(Upgrade::Meltdown),
            Upgrade::Meltdown => Info::new("MELTDOWN", "+60% DAMAGE BELOW 40% HULL", 1, Group::Hull)
                .after(Upgrade::Tractor)
                .or(Upgrade::Failsafe),
            Upgrade::Capacitor => Info::new("CAPACITOR", "CHARGES SHOTS FASTER, AND COOLS FASTER", 3, Group::Charge)
                .gaining("SPEED", 25, "%"),
            Upgrade::Overload => Info::new("OVERLOAD", "STRONGER CHARGED SHOTS", 3, Group::Charge)
                .after(Upgrade::Capacitor)
                .gaining("CHARGED", 30, "%"),
            Upgrade::Siphon => Info::new("SIPHON", "EVERY KILL CHARGES YOUR SHOT", 3, Group::Charge)
                .after(Upgrade::Overload)
                .gaining("PER KILL", 5, "%"),
            Upgrade::TwinCell => Info::new("TWIN CELL", "A FULL CHARGE FIRES TWICE", 1, Group::Charge)
                .after(Upgrade::Siphon)
                .or(Upgrade::Overdrive),
            Upgrade::Overdrive => Info::new("OVERDRIVE", "+40% DAMAGE WHILE A FULL CHARGE IS STORED", 1, Group::Charge)
                .after(Upgrade::Siphon)
                .or(Upgrade::TwinCell),
            Upgrade::Tracker => Info::new(
                "TRACKER",
                "BOLTS AND COMETS CURVE TOWARDS ENEMIES",
                1,
                Group::Arsenal(WeaponType::Pulse),
            )
            .or(Upgrade::Rebound),
            Upgrade::Rebound => {
                Info::new("REBOUND", "BOLTS AND COMETS BOUNCE TWICE", 1, Group::Arsenal(WeaponType::Pulse))
                    .or(Upgrade::Tracker)
            }
            Upgrade::Quake => {
                Info::new("QUAKE", "SHELLS AND SHOCKWAVES EXPLODE", 1, Group::Arsenal(WeaponType::Hammer))
                    .or(Upgrade::Concussion)
            }
            Upgrade::Concussion => Info::new(
                "CONCUSSION",
                "SHELLS AND SHOCKWAVES STUN",
                1,
                Group::Arsenal(WeaponType::Hammer),
            )
            .or(Upgrade::Quake),
            Upgrade::Venom => Info::new(
                "VENOM",
                "NEEDLES AND BLADES POISON, MORE AND MORE",
                1,
                Group::Arsenal(WeaponType::Needle),
            )
            .or(Upgrade::Skewer),
            Upgrade::Skewer => Info::new(
                "SKEWER",
                "NEEDLES PIERCE, AND TWO MORE BLADES",
                1,
                Group::Arsenal(WeaponType::Needle),
            )
            .or(Upgrade::Venom),
            Upgrade::MassDriver => Info::new(
                "MASS DRIVER",
                "FIRES ONE HEAVY SLUG, OR A BURST OF THEM",
                1,
                Group::Arsenal(WeaponType::Scatter),
            )
            .or(Upgrade::Molten),
            Upgrade::Molten => Info::new(
                "MOLTEN SHARDS",
                "SHARDS SET ENEMIES ON FIRE",
                1,
                Group::Arsenal(WeaponType::Scatter),
            )
            .or(Upgrade::MassDriver),
            Upgrade::Cryo => Info::new("CRYO JET", "FREEZING JETS SLOW ENEMIES", 1, Group::Arsenal(WeaponType::Flare))
                .or(Upgrade::ChainReaction),
            Upgrade::ChainReaction => Info::new(
                "CHAIN REACTION",
                "BURNING ENEMIES EXPLODE AS THEY DIE",
                1,
                Group::Arsenal(WeaponType::Flare),
            )
            .or(Upgrade::Cryo),
            Upgrade::Cluster => {
                Info::new("CLUSTER", "MISSILES SPLIT INTO THREE", 1, Group::Arsenal(WeaponType::Missiles))
                    .or(Upgrade::Warhead)
            }
            Upgrade::Warhead => {
                Info::new("WARHEAD", "MISSILES EXPLODE", 1, Group::Arsenal(WeaponType::Missiles)).or(Upgrade::Cluster)
            }
            Upgrade::Conductor => Info::new(
                "CONDUCTOR",
                "HITS ARC TO NEARBY ENEMIES",
                1,
                Group::Arsenal(WeaponType::Railgun),
            )
            .or(Upgrade::Recycler),
            Upgrade::Recycler => Info::new("RECYCLER", "KILLS GIVE AMMO BACK", 1, Group::Arsenal(WeaponType::Railgun))
                .or(Upgrade::Conductor),
            Upgrade::Fission => Info::new(
                "FISSION",
                "BOLTS AND SINGULARITIES SPLIT INTO THREE",
                1,
                Group::Arsenal(WeaponType::Plasma),
            )
            .or(Upgrade::Gravity),
            Upgrade::Gravity => Info::new(
                "GRAVITY",
                "BOLTS DRAG ENEMIES, SINGULARITIES REACH FARTHER",
                1,
                Group::Arsenal(WeaponType::Plasma),
            )
            .or(Upgrade::Fission),
            Upgrade::Stasis => {
                Info::new("STASIS", "LIGHTNING FREEZES FOR A MOMENT", 1, Group::Arsenal(WeaponType::Ion))
                    .or(Upgrade::Relay)
            }
            Upgrade::Relay => Info::new("RELAY", "LIGHTNING JUMPS 3 MORE TIMES", 1, Group::Arsenal(WeaponType::Ion))
                .or(Upgrade::Stasis),
            Upgrade::Refuel => Info::new(
                "REFUEL",
                "KILLS WHILE BOOSTING GIVE FUEL BACK",
                1,
                Group::Ability(Ship::Vanguard),
            ),
            Upgrade::Broadside => Info::new(
                "BROADSIDE",
                "A BOOST ENDS IN A RING OF SHOTS",
                1,
                Group::Ability(Ship::Vanguard),
            ),
            Upgrade::HotCore => Info::new("HOT CORE", "BOOSTING CHARGES YOUR SHOT", 1, Group::Ability(Ship::Vanguard)),
            Upgrade::SplitComet => Info::new(
                "SPLIT COMET",
                "THE COMET LETS GO OF TWO SMALLER ONES AS IT HITS",
                1,
                Group::Ability(Ship::Vanguard),
            ),
            Upgrade::CometRider => Info::new(
                "COMET RIDER",
                "BOOST RIGHT AFTER A COMET TO RIDE IT, UNTOUCHABLE",
                1,
                Group::Ability(Ship::Vanguard),
            ),
            Upgrade::Absorber => Info::new(
                "ABSORBER",
                "SHOTS YOUR SHIELD STOPS GIVE ENERGY",
                1,
                Group::Ability(Ship::Bulwark),
            ),
            Upgrade::Repulsor => Info::new(
                "REPULSOR",
                "DROPPING THE SHIELD THROWS ENEMIES BACK",
                1,
                Group::Ability(Ship::Bulwark),
            ),
            Upgrade::WreckingBall => Info::new(
                "WRECKING BALL",
                "WHAT YOU RAM FLIES INTO THE OTHERS",
                1,
                Group::Ability(Ship::Bulwark),
            ),
            Upgrade::FullCircle => Info::new(
                "FULL CIRCLE",
                "THE SHOCKWAVE GOES OUT ALL AROUND YOU",
                1,
                Group::Ability(Ship::Bulwark),
            ),
            Upgrade::Grudge => Info::new(
                "GRUDGE",
                "SHOTS YOUR SHIELD STOPS STRENGTHEN THE NEXT SHOCKWAVE",
                1,
                Group::Ability(Ship::Bulwark),
            ),
            Upgrade::ColdJump => Info::new(
                "COLD JUMP",
                "WARPING LETS YOU CHARGE AGAIN AT ONCE",
                1,
                Group::Ability(Ship::Phantom),
            ),
            Upgrade::NeedleStorm => Info::new(
                "NEEDLE STORM",
                "YOU ARRIVE IN A BURST OF NEEDLES",
                1,
                Group::Ability(Ship::Phantom),
            ),
            Upgrade::Harvest => Info::new(
                "HARVEST",
                "KILLS RIGHT AFTER A WARP GIVE ENERGY",
                1,
                Group::Ability(Ship::Phantom),
            ),
            Upgrade::BladeDance => Info::new(
                "BLADE DANCE",
                "PHASE BLADES CIRCLE YOU, CUTTING, BEFORE THEY FLY OFF",
                1,
                Group::Ability(Ship::Phantom),
            ),
            Upgrade::Blackout => Info::new(
                "BLACKOUT",
                "ENEMIES GO ON AIMING AT WHERE YOU WARPED FROM",
                1,
                Group::Ability(Ship::Phantom),
            ),
            Upgrade::LongWatch => Info::new("LONG WATCH", "THE DOME STANDS FOR LONGER", 3, Group::Ship(Ship::Sentinel))
                .gaining("SECONDS", 1, ""),
            Upgrade::WideDome => Info::new("WIDE DOME", "THE DOME COVERS MORE", 3, Group::Ship(Ship::Sentinel))
                .after(Upgrade::LongWatch)
                .gaining("REACH", 15, "%"),
            Upgrade::Sanctuary => {
                Info::new("SANCTUARY", "THE DOME REPAIRS WHOEVER IS IN IT", 2, Group::Ship(Ship::Sentinel))
                    .after(Upgrade::WideDome)
                    .gaining("REPAIR", 4, "/S")
            }
            Upgrade::Emplacement => {
                Info::new("EMPLACEMENT", "FIRE 35% FASTER INSIDE THE DOME", 1, Group::Ship(Ship::Sentinel))
                    .after(Upgrade::Sanctuary)
            }
            Upgrade::SplitDisc => Info::new(
                "SPLIT DISC",
                "THROW TWO SMALLER DISCS AT ONCE, AND MIRROR BACK IN TWO",
                1,
                Group::Arsenal(WeaponType::Disc),
            )
            .or(Upgrade::SawEdge),
            Upgrade::SawEdge => Info::new(
                "SAW EDGE",
                "THE DISC GRINDS EACH FOE BEFORE IT MOVES ON, AND THE MIRROR WHAT TOUCHES IT",
                1,
                Group::Arsenal(WeaponType::Disc),
            )
            .or(Upgrade::SplitDisc),
            Upgrade::Aftershock => {
                Info::new("AFTERSHOCK", "THE DOME BLOWS UP AS IT FADES", 1, Group::Ability(Ship::Sentinel))
            }
            Upgrade::TarField => Info::new(
                "TAR FIELD",
                "ENEMIES SLOW DOWN INSIDE THE DOME",
                1,
                Group::Ability(Ship::Sentinel),
            ),
            Upgrade::TwinDomes => {
                Info::new("TWIN DOMES", "TWO DOMES CAN STAND AT ONCE", 1, Group::Ability(Ship::Sentinel))
            }
            Upgrade::SteadyMirror => Info::new(
                "STEADY MIRROR",
                "THE MIRROR STAYS UP 60% LONGER",
                1,
                Group::Ability(Ship::Sentinel),
            ),
            Upgrade::SentryDisc => Info::new(
                "SENTRY DISC",
                "A DISC CIRCLES THE EDGE OF THE DOME, CUTTING ENEMIES",
                1,
                Group::Ability(Ship::Sentinel),
            ),
            Upgrade::Servos => {
                Info::new("SERVOS", "THE TURRET LASTS LONGER", 3, Group::Ship(Ship::Engineer)).gaining("SECONDS", 2, "")
            }
            Upgrade::Autoloader => Info::new("AUTOLOADER", "THE TURRET FIRES FASTER", 3, Group::Ship(Ship::Engineer))
                .after(Upgrade::Servos)
                .gaining("FIRE RATE", 20, "%"),
            Upgrade::HeavyBarrel => Info::new("HEAVY BARREL", "THE TURRET HITS HARDER", 2, Group::Ship(Ship::Engineer))
                .after(Upgrade::Autoloader)
                .gaining("DAMAGE", 30, "%"),
            Upgrade::RocketPod => Info::new(
                "ROCKET POD",
                "EVERY FOURTH SHOT OF THE TURRET IS A MISSILE",
                1,
                Group::Ship(Ship::Engineer),
            )
            .after(Upgrade::HeavyBarrel),
            Upgrade::HotRivets => Info::new(
                "HOT RIVETS",
                "RIVETS SET WHAT THEY ARE IN ON FIRE",
                1,
                Group::Arsenal(WeaponType::Rivet),
            )
            .or(Upgrade::LiveWire),
            Upgrade::LiveWire => Info::new(
                "LIVE WIRE",
                "RIVETS CLOSE TO YOUR SHIP WIRE UP AND SHOCK ANY FOE IN BETWEEN",
                1,
                Group::Arsenal(WeaponType::Rivet),
            )
            .or(Upgrade::HotRivets),
            Upgrade::TwinTurrets => Info::new(
                "TWIN TURRETS",
                "TWO TURRETS CAN STAND AT ONCE",
                1,
                Group::Ability(Ship::Engineer),
            ),
            Upgrade::Scuttle => Info::new(
                "SCUTTLE",
                "THE TURRET BLOWS UP WHEN IT IS DONE",
                1,
                Group::Ability(Ship::Engineer),
            ),
            Upgrade::SpikeStrip => Info::new(
                "SPIKE STRIP",
                "THE TURRET SCATTERS RIVETS ALL AROUND NOW AND THEN",
                1,
                Group::Ability(Ship::Engineer),
            ),
            Upgrade::DeepRivets => Info::new(
                "DEEP RIVETS",
                "RIVETS HOLD FOR LONGER, AND MORE OF THEM AT ONCE",
                1,
                Group::Ability(Ship::Engineer),
            ),
            Upgrade::Demolition => Info::new(
                "DEMOLITION",
                "RECALLED RIVETS BLOW UP WHERE THEY WERE STUCK",
                1,
                Group::Ability(Ship::Engineer),
            ),
            Upgrade::WideMaw => Info::new("WIDE MAW", "THE MAW SUCKS FROM FARTHER", 3, Group::Ship(Ship::Lamprey))
                .gaining("REACH", 15, "%"),
            Upgrade::Bloodletting => Info::new("BLOODLETTING", "THE MAW DRAINS HARDER", 3, Group::Ship(Ship::Lamprey))
                .after(Upgrade::WideMaw)
                .gaining("DAMAGE", 40, "%"),
            Upgrade::Transfusion => Info::new(
                "TRANSFUSION",
                "EACH ENEMY CAUGHT MENDS MORE HULL",
                2,
                Group::Ship(Ship::Lamprey),
            )
            .after(Upgrade::Bloodletting)
            .gaining("PER ENEMY", 1, ""),
            Upgrade::Feast => Info::new("FEAST", "EACH FOE SWALLOWED CHARGES YOUR SHOT", 1, Group::Ship(Ship::Lamprey))
                .after(Upgrade::Transfusion),
            Upgrade::Barbed => Info::new(
                "BARBED",
                "THE TONGUE POISONS WHAT IT HITS",
                1,
                Group::Arsenal(WeaponType::Tongue),
            )
            .or(Upgrade::Hooked),
            Upgrade::Hooked => Info::new(
                "HOOKED",
                "THE HOOK DRAGS IN FOES TOO STRONG TO SWALLOW",
                1,
                Group::Arsenal(WeaponType::Tongue),
            )
            .or(Upgrade::Barbed),
            Upgrade::SecondBite => {
                Info::new("SECOND BITE", "THE MAW STAYS OPEN LONGER", 1, Group::Ability(Ship::Lamprey))
            }
            Upgrade::Numbing => {
                Info::new("NUMBING", "THE MAW STUNS WHAT IT SUCKS IN", 1, Group::Ability(Ship::Lamprey))
            }
            Upgrade::Gorged => Info::new("GORGED", "HIT 25% HARDER AFTER A GULP", 1, Group::Ability(Ship::Lamprey)),
            Upgrade::ForkedTongue => {
                Info::new("FORKED TONGUE", "THE LASH SPLITS INTO THREE", 1, Group::Ability(Ship::Lamprey))
            }
            Upgrade::HydraHook => Info::new(
                "HYDRA HOOK",
                "THE HOOK SEIZES EVERY FOE AROUND, SWALLOWING THE WEAK",
                1,
                Group::Ability(Ship::Lamprey),
            ),
            Upgrade::LongHour => {
                Info::new("LONG HOUR", "THE FIELD LASTS LONGER", 3, Group::Ship(Ship::Chrono)).gaining("TIME", 25, "%")
            }
            Upgrade::WideHour => Info::new("WIDE HOUR", "THE FIELD REACHES FARTHER", 3, Group::Ship(Ship::Chrono))
                .after(Upgrade::LongHour)
                .gaining("REACH", 15, "%"),
            Upgrade::BorrowedTime => {
                Info::new("BORROWED TIME", "FIRE FASTER INSIDE THE FIELD", 2, Group::Ship(Ship::Chrono))
                    .after(Upgrade::WideHour)
                    .gaining("FIRE RATE", 15, "%")
            }
            Upgrade::Paradox => {
                Info::new("PARADOX", "SLOWED ENEMIES TAKE 30% MORE DAMAGE", 1, Group::Ship(Ship::Chrono))
                    .after(Upgrade::BorrowedTime)
            }
            Upgrade::Reverb => Info::new(
                "REVERB",
                "SHOTS ECHO TWICE, DEBTS COME DUE TWICE",
                1,
                Group::Arsenal(WeaponType::Echo),
            )
            .or(Upgrade::Phased),
            Upgrade::Phased => Info::new(
                "PHASED",
                "SHOTS FLY THROUGH WALLS AND ONE MORE ENEMY",
                1,
                Group::Arsenal(WeaponType::Echo),
            )
            .or(Upgrade::Reverb),
            Upgrade::Rewind => Info::new(
                "REWIND",
                "THE FIELD GIVES BACK HULL LOST IN THE LAST 2S, EVERY 12S",
                1,
                Group::Ability(Ship::Chrono),
            ),
            Upgrade::FullStop => Info::new(
                "FULL STOP",
                "TIME ALL BUT STOPS INSIDE THE FIELD",
                1,
                Group::Ability(Ship::Chrono),
            ),
            Upgrade::Stopwatch => Info::new(
                "STOPWATCH",
                "HOLDING THE FIELD CHARGES YOUR SHOT",
                1,
                Group::Ability(Ship::Chrono),
            ),
            Upgrade::Interest => Info::new(
                "INTEREST",
                "A TIME DEBT RUNS LONGER AND CHARGES MORE",
                1,
                Group::Ability(Ship::Chrono),
            ),
            Upgrade::Yesterday => Info::new(
                "YESTERDAY",
                "THE FIELD LEAVES A COPY OF YOU THAT FIRES TOO",
                1,
                Group::Ability(Ship::Chrono),
            ),
        }
    }

    /// The weapon it is about, for a fusion.
    pub fn weapon(self) -> Option<WeaponType> {
        match self.info().group {
            Group::Arsenal(weapon) => Some(weapon),
            _ => None,
        }
    }

    /// The upgrades on `ship`'s tree.
    pub fn tree(ship: Ship) -> impl Iterator<Item = Upgrade> {
        Self::ALL.into_iter().filter(move |u: &Upgrade| match u.info().group {
            Group::Ship(other) => other == ship,
            Group::Arsenal(_) | Group::Ability(_) => false,
            _ => true,
        })
    }

    /// What it is about: its group, or the ship's weapon or charged shot for what a
    /// ship learns about those rather than about its ability.
    pub fn subject(self) -> &'static str {
        match (self, self.info().group) {
            (Upgrade::ForkedTongue | Upgrade::DeepRivets, Group::Ability(ship)) => ship.weapon().name(),
            (
                Upgrade::SplitComet
                | Upgrade::FullCircle
                | Upgrade::BladeDance
                | Upgrade::SteadyMirror
                | Upgrade::HydraHook
                | Upgrade::Interest
                | Upgrade::Grudge
                | Upgrade::Demolition,
                Group::Ability(ship),
            ) => ship.weapon().charged_name(),
            (_, group) => group.name(),
        }
    }

    /// What `ship`'s ability can learn from cards.
    pub fn tricks(ship: Ship) -> impl Iterator<Item = Upgrade> {
        Self::ALL
            .into_iter()
            .filter(move |u: &Upgrade| u.info().group == Group::Ability(ship))
    }
}

/// Why an upgrade cannot be taken from the tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    ElsewhereOnly,
    Parent(Upgrade),
    Rival(Upgrade),
    Maxed,
    Points,
}

/// The ship being flown, the upgrades taken and cards played so far, the points
/// left to spend on the tree, and the player stats it all adds up to.
pub struct Loadout {
    pub points:     u32,
    pub ship:       Ship,
    pub relics:     Vec<Relic>,
    pub sacrificed: f32,
    ranks:          [u32; Upgrade::ALL.len()],
    tunings:        [[u32; Tuning::ALL.len()]; WeaponType::ALL.len()],
    ascents:        [u32; Ascent::ALL.len()],
}

/// A [`Loadout`] as it crosses the network: its ranks, tunings and ascensions
/// laid out flat.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LoadoutState {
    pub points:     u32,
    pub ship:       Ship,
    pub ranks:      Vec<u32>,
    pub tunings:    Vec<u32>,
    pub ascents:    Vec<u32>,
    pub relics:     Vec<Relic>,
    pub sacrificed: f32,
}

impl From<&Loadout> for LoadoutState {
    fn from(loadout: &Loadout) -> Self {
        Self {
            points:     loadout.points,
            ship:       loadout.ship,
            ranks:      loadout.ranks.to_vec(),
            tunings:    loadout.tunings.iter().flatten().copied().collect(),
            ascents:    loadout.ascents.to_vec(),
            relics:     loadout.relics.clone(),
            sacrificed: loadout.sacrificed,
        }
    }
}

impl From<&LoadoutState> for Loadout {
    fn from(state: &LoadoutState) -> Self {
        let mut loadout: Loadout = Loadout::new(state.ship);
        loadout.points = state.points;
        loadout.relics = state.relics.clone();
        loadout.sacrificed = state.sacrificed;
        for (rank, sent) in loadout.ranks.iter_mut().zip(&state.ranks) {
            *rank = *sent;
        }
        for (tuned, sent) in loadout.tunings.iter_mut().flatten().zip(&state.tunings) {
            *tuned = *sent;
        }
        for (ascent, sent) in loadout.ascents.iter_mut().zip(&state.ascents) {
            *ascent = *sent;
        }
        loadout
    }
}

impl Loadout {
    pub fn new(ship: Ship) -> Self {
        Self {
            points: 0,
            ship,
            relics: Vec::new(),
            sacrificed: 0.0,
            ranks: [0; Upgrade::ALL.len()],
            tunings: [[0; Tuning::ALL.len()]; WeaponType::ALL.len()],
            ascents: [0; Ascent::ALL.len()],
        }
    }

    /// How many ranks of `upgrade` have been taken.
    pub fn rank(&self, upgrade: Upgrade) -> u32 {
        self.ranks[upgrade as usize]
    }

    pub fn has(&self, upgrade: Upgrade) -> bool {
        self.rank(upgrade) > 0
    }

    /// Whether a boss left it `relic`.
    pub fn holds(&self, relic: Relic) -> bool {
        self.relics.contains(&relic)
    }

    /// What stands in the way of taking `upgrade` from the tree, if anything.
    pub fn obstacle(&self, upgrade: Upgrade) -> Option<Obstacle> {
        let info: Info = upgrade.info();

        if !Upgrade::tree(self.ship).any(|u: Upgrade| u == upgrade) {
            return Some(Obstacle::ElsewhereOnly);
        }
        if self.rank(upgrade) >= info.cap {
            return Some(Obstacle::Maxed);
        }
        if let Some(rival) = info.rival.filter(|r: &Upgrade| self.has(*r)) {
            return Some(Obstacle::Rival(rival));
        }
        if let Some(parent) = info.parent.filter(|p: &Upgrade| !self.has(*p)) {
            return Some(Obstacle::Parent(parent));
        }

        (self.points == 0).then_some(Obstacle::Points)
    }

    /// Spends a point on `upgrade`, and reports whether that was possible.
    pub fn take(&mut self, upgrade: Upgrade) -> bool {
        if self.obstacle(upgrade).is_some() {
            return false;
        }

        self.points -= 1;
        self.ranks[upgrade as usize] += 1;
        true
    }

    /// What taking one more of `upgrade` does to the figure it is about.
    pub fn gain(&self, upgrade: Upgrade) -> Option<String> {
        let (what, each, unit): (&str, u32, &str) = upgrade.info().gain?;
        Some(growth(what, self.rank(upgrade), each, unit))
    }

    /// How many times over `weapon` has been tuned a certain way.
    pub fn tuned(&self, weapon: WeaponType, tuning: Tuning) -> u32 {
        self.tunings[weapon as usize][tuning as usize]
    }

    /// How many times over the ship has ascended a certain way.
    pub fn ascended(&self, ascent: Ascent) -> u32 {
        self.ascents[ascent as usize]
    }

    /// What ascending a certain way multiplies by so far.
    pub fn ascension(&self, ascent: Ascent) -> f32 {
        (1.0 + ASCENSION).powi(self.ascended(ascent) as i32)
    }

    /// What ascending once more does to the figure it is about.
    pub fn ascent_gain(&self, ascent: Ascent) -> String {
        let (_, _, what): (&str, &str, &str) = ascent.about();
        let now: f32 = self.ascension(ascent);
        let next: f32 = now * (1.0 + ASCENSION);
        if self.ascended(ascent) == 0 {
            format!("{what} X{next:.2}")
        } else {
            format!("{what} X{now:.2} > X{next:.2}")
        }
    }

    fn can_use(&self, weapon: WeaponType) -> bool {
        weapon == self.ship.weapon() || WeaponType::PICKUPS.contains(&weapon)
    }

    /// Whether there is any point in playing `card`.
    pub fn can_play(&self, card: Card) -> bool {
        let fused =
            |weapon: WeaponType| -> usize { weapon.fusions().into_iter().filter(|u: &Upgrade| self.has(*u)).count() };
        match card {
            Card::Repair | Card::Ascension(_) => true,
            Card::Tune(weapon, tuning) => self.can_use(weapon) && self.tuned(weapon, tuning) < TUNING_CAP,
            Card::Fusion(upgrade) => upgrade
                .weapon()
                .is_some_and(|weapon: WeaponType| self.can_use(weapon) && fused(weapon) == 0),
            Card::Mastery(weapon) => self.can_use(weapon) && fused(weapon) < 2,
            Card::Ability(trick) => trick.info().group == Group::Ability(self.ship) && !self.has(trick),
        }
    }

    /// Plays `card`, for what it does to the ship's weapons or its ability.
    pub fn play(&mut self, card: Card) {
        match card {
            Card::Repair => {}
            Card::Ascension(ascent) => self.ascents[ascent as usize] += 1,
            Card::Tune(weapon, tuning) => self.tunings[weapon as usize][tuning as usize] += 1,
            Card::Fusion(upgrade) | Card::Ability(upgrade) => self.ranks[upgrade as usize] = 1,
            Card::Mastery(weapon) => {
                for upgrade in weapon.fusions() {
                    self.ranks[upgrade as usize] = 1;
                }
            }
        }
    }

    /// Whether any card has been played for `weapon`.
    pub fn invested_in(&self, weapon: WeaponType) -> bool {
        self.tunings[weapon as usize].iter().any(|t: &u32| *t > 0)
            || weapon.fusions().into_iter().any(|u: Upgrade| self.has(u))
    }

    /// What is added to the damage of `weapon`, as a fraction of it.
    pub fn weapon_bonus(&self, weapon: WeaponType) -> f32 {
        self.tuned(weapon, Tuning::Damage) as f32 * TUNED_DAMAGE as f32 / 100.0
    }

    /// How many shots of `weapon` a pickup holds.
    pub fn ammo(&self, weapon: WeaponType) -> f32 {
        weapon.stats().ammo * (1.0 + self.tuned(weapon, Tuning::Supply) as f32 * TUNED_AMMO as f32 / 100.0)
    }

    /// Seconds between two shots of `weapon`.
    pub fn cooldown(&self, weapon: WeaponType) -> f32 {
        let tuned: u32 = if weapon.stats().ammo.is_infinite() {
            self.tuned(weapon, Tuning::Supply)
        } else {
            0
        };
        weapon.stats().cooldown / (self.fire_rate_multiplier() * (1.0 + tuned as f32 * TUNED_RATE as f32 / 100.0))
    }

    fn scaled(&self, upgrade: Upgrade, per_rank: f32) -> f32 {
        1.0 + self.rank(upgrade) as f32 * per_rank
    }

    fn if_has(&self, upgrade: Upgrade, factor: f32) -> f32 {
        if self.has(upgrade) { factor } else { 1.0 }
    }

    /// What is added to the damage of everything, as a fraction of it.
    pub fn damage_bonus(&self) -> f32 {
        let hypercycle: f32 = if self.has(Upgrade::Hypercycle) { 0.25 } else { 0.0 };
        self.rank(Upgrade::PowerCore) as f32 * 0.2 - hypercycle
    }

    pub fn fire_rate_multiplier(&self) -> f32 {
        self.scaled(Upgrade::Overclock, 0.1)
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
        if self.has(Upgrade::Pinpoint) { 3.0 } else { 2.0 }
    }

    pub fn charge_time(&self) -> f32 {
        CHARGE_TIME / self.scaled(Upgrade::Capacitor, 0.25)
    }

    /// Seconds before another shot can be charged, after a full one.
    pub fn charge_rest(&self) -> f32 {
        CHARGE_REST / (self.scaled(Upgrade::Capacitor, 0.25) * self.scaled(Upgrade::Overclock, 0.1))
    }

    /// What is added to the damage of charged shots besides.
    pub fn charged_bonus(&self) -> f32 {
        self.rank(Upgrade::Overload) as f32 * 0.3
    }

    pub fn charge_per_kill(&self) -> f32 {
        self.rank(Upgrade::Siphon) as f32 * 0.05
    }

    pub fn max_health(&self) -> f32 {
        let plating: f32 = self.rank(Upgrade::Plating) as f32 * 25.0;
        let whole: f32 = self.ship.stats().health + self.rank(Upgrade::Bulkheads) as f32 * 25.0 + plating;
        (whole * (1.0 - self.sacrificed) * self.ascension(Ascent::Hull)).round()
    }

    pub fn repair(&self) -> f32 {
        self.rank(Upgrade::Nanobots) as f32 * 10.0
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
        let drain: f32 = match self.ship {
            Ship::Chrono => FIELD_DRAIN,
            Ship::Lamprey if self.has(Upgrade::SecondBite) => MAW_DRAIN * SECOND_BITE,
            Ship::Lamprey => MAW_DRAIN,
            _ => BOOST_DRAIN,
        };
        drain / (self.scaled(Upgrade::FuelCell, 0.25) * self.scaled(Upgrade::LongHour, 0.25))
    }

    pub fn energy_regen(&self) -> f32 {
        BOOST_REGEN * self.scaled(Upgrade::Reactor, 0.3)
    }

    /// What is added to the damage of ramming.
    pub fn ram_bonus(&self) -> f32 {
        self.rank(Upgrade::Prow) as f32 * 0.5
    }

    /// What is added to the damage of everything right after a warp.
    pub fn ambush_bonus(&self) -> f32 {
        self.rank(Upgrade::Ambush) as f32 * 0.15
    }

    /// How many shots it takes for one to come out double, once overclocked.
    pub fn double_every(&self) -> Option<u32> {
        let rank: u32 = self.rank(Upgrade::Overclock);
        (rank > 0).then(|| 9 - rank)
    }

    /// The fraction of the energy bar a warp takes.
    pub fn warp_cost(&self) -> f32 {
        WARP_COST * self.scaled(Upgrade::PhaseCoil, -0.15)
    }

    /// How much longer what the ship's ability sets up lasts, and how much farther
    /// it reaches, as a share of what it would.
    pub fn device_scale(&self) -> (f32, f32) {
        let lasting: f32 = self.scaled(Upgrade::LongWatch, 0.25) * self.scaled(Upgrade::Servos, 0.25);
        let reaching: f32 = self.scaled(Upgrade::WideDome, 0.15) * self.scaled(Upgrade::WideHour, 0.15);
        (lasting, reaching)
    }

    pub fn tractor_range(&self) -> f32 {
        self.rank(Upgrade::Tractor) as f32 * 170.0
    }
}

/// How a figure grows as something worth `each` is taken again.
pub fn growth(what: &str, rank: u32, each: u32, unit: &str) -> String {
    let next: u32 = (rank + 1) * each;
    if rank == 0 {
        format!("{what} +{next}{unit}")
    } else {
        format!("{what} +{}{unit} > +{next}{unit}", rank * each)
    }
}

/// What every ascension adds to all there was before it, as a fraction of it.
const ASCENSION: f32 = 0.2;

/// How much faster a hypercycled gun fires.
const HYPERCYCLE_RATE: f32 = 1.6;

const WARP_COST: f32 = 0.5;

/// How much of the energy bar holding a chrono's field up takes in a second, and
/// holding a lamprey's maw open, and how much of that a lamprey that bites twice
/// spends.
const FIELD_DRAIN: f32 = 0.33;
const MAW_DRAIN: f32 = 0.4;
const SECOND_BITE: f32 = 0.65;

/// What each tuning adds to a weapon's damage, ammo, or rate of fire, in percent.
pub const TUNED_DAMAGE: u32 = 25;
pub const TUNED_AMMO: u32 = 40;
pub const TUNED_RATE: u32 = 15;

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
            assert!(info.cap > 0);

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
            assert_eq!(Upgrade::tree(ship).count(), 21);
        }
        for weapon in WeaponType::ALL {
            for fusion in weapon.fusions() {
                assert_eq!(fusion.weapon(), Some(weapon));
            }
        }
    }

    #[test]
    fn points_parents_caps_rivals_and_ships_all_gate_an_upgrade() {
        let mut loadout: Loadout = Loadout::new(Ship::Vanguard);
        assert_eq!(loadout.obstacle(Upgrade::PowerCore), Some(Obstacle::Points));

        loadout.points = 100;
        assert_eq!(loadout.obstacle(Upgrade::Overclock), Some(Obstacle::Parent(Upgrade::PowerCore)));
        for elsewhere in [Upgrade::Plating, Upgrade::Tracker] {
            assert_eq!(loadout.obstacle(elsewhere), Some(Obstacle::ElsewhereOnly));
        }
        while loadout.take(Upgrade::PowerCore) {}
        assert_eq!(loadout.obstacle(Upgrade::PowerCore), Some(Obstacle::Maxed));
        assert_eq!(loadout.points, 100 - Upgrade::PowerCore.info().cap);

        for upgrade in Upgrade::tree(Ship::Vanguard) {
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
    fn a_whole_campaign_cannot_afford_the_whole_tree() {
        for ship in Ship::ALL {
            let mut loadout: Loadout = Loadout::new(ship);
            loadout.points = 1000;
            for _ in 0..5 {
                for upgrade in Upgrade::tree(ship) {
                    while loadout.take(upgrade) {}
                }
            }
            assert!(1000 - loadout.points > 40, "{ship:?} costs {}", 1000 - loadout.points);
            assert!(loadout.warp_cost() > 0.0 && loadout.energy_drain() > 0.0);
        }
    }

    #[test]
    fn tuning_a_weapon_makes_only_that_weapon_better() {
        let mut loadout: Loadout = Loadout::new(Ship::Vanguard);
        for tuning in Tuning::ALL {
            loadout.play(Card::Tune(WeaponType::Railgun, tuning));
            loadout.play(Card::Tune(WeaponType::Pulse, tuning));
        }
        assert!(loadout.weapon_bonus(WeaponType::Railgun) > 0.0 && loadout.weapon_bonus(WeaponType::Plasma) == 0.0);
        assert!(loadout.ammo(WeaponType::Railgun) > WeaponType::Railgun.stats().ammo);
        assert_eq!(loadout.ammo(WeaponType::Plasma), WeaponType::Plasma.stats().ammo);
        assert!(loadout.cooldown(WeaponType::Pulse) < WeaponType::Pulse.stats().cooldown);
        assert_eq!(loadout.cooldown(WeaponType::Railgun), WeaponType::Railgun.stats().cooldown);
        assert!(loadout.invested_in(WeaponType::Railgun) && !loadout.invested_in(WeaponType::Plasma));
    }
}

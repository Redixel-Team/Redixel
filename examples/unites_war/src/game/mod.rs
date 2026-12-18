use std::collections::VecDeque;

use redixel::prelude::*;

mod arrows;
mod battle_menu;
mod cannons;
mod deaths;
mod tower_kinds;
mod tower_levels;
mod tower_sprites;
mod tower_upgrades;
use cannons::{Cannonball, WeaponSprites};
use deaths::{Corpse, DeathSprites};
use tower_kinds::TowerKind;
use skills::{BRANCHES, LearnBlock, SKILL_TIERS, SkillBonuses, SkillRanks};
use tower_levels::TowerLevel;
use tower_sprites::TowerSprites;
use tower_upgrades::TowerUpgrade;
#[cfg(test)]
mod character_combat_tests;
mod character_sprites;
use arrows::{Arrow, ArrowLook, ArrowSprites};
mod clan;
mod enemy_ai;
mod forest;
mod forest_sprites;
mod goblin_sprites;
mod sidebar;
mod spider;
use sidebar::UiIcons;
use spider::{Spider, SpiderSprites};
mod volume;
mod war_hud;
use clan::*;
mod hero_bar;
mod hero_growth;
mod heroes;
mod impact;
mod light;
mod options;
mod orders;
mod profile;
mod render;
mod settings;
mod skill_tree;
mod skills;
mod stage_select;
mod stages;
use character_sprites::ArmySprites;
use forest_sprites::ForestSprites;
use goblin_sprites::RunnerSprites;
use hero_growth::HeroGrowth;
use heroes::HeroKind;
use impact::{Impact, Jukebox, Sfx, SoundBank};
use options::{CameraSpeed, Options};
use orders::Order;
use profile::{BattleReport, Profile};
use settings::SettingsTab;
use stage_select::StageStep;
use stages::Stage;

const STARTING_COINS: f32 = 120.0;
const PASSIVE_COIN_RATE: f32 = 6.0;
const MAX_COINS: f32 = 9_999.0;
const CASTLE_MAX_HEALTH: f32 = 2_000.0;
const CASTLE_WIDTH: f32 = 92.0;
const CASTLE_ATTACK_RANGE: f32 = 235.0;
const SPELL_COOLDOWN: f32 = 15.0;
/// Clicks are ignored this long after a battle ends, so the end screen is seen.
const END_SCREEN_INPUT_DELAY: f32 = 0.8;
const SPELL_RADIUS: f32 = 135.0;
const SPELL_DAMAGE: f32 = 85.0;
const TOOLBAR_HEIGHT: f32 = 104.0;
const HUD_BASE_WIDTH: f32 = 960.0;
const HUD_BASE_HEIGHT: f32 = 540.0;
const HUD_MAX_SCALE: f32 = 2.0;
/// The iron strip down the left edge of the battle screen, in base pixels.
/// The camera can back off this far past the world's edge, so the strip never
/// hides the player's tower.
const LEFT_STRIP_WIDTH: f32 = 48.0;
const CAMERA_MIN: f32 = -LEFT_STRIP_WIDTH;
const RECRUIT_INTERVAL: f32 = 0.85;
const MENU_BUTTON_WIDTH: f32 = 250.0;
const MENU_BUTTON_HEIGHT: f32 = 52.0;
const MENU_BUTTON_GAP: f32 = 12.0;
const HERO_MAX_HEALTH: f32 = 250.0;
/// The chiefs' sounds play this much lower than the troops'.
const HERO_VOICE_PITCH: f32 = 0.72;
/// Gold for bringing down a chief, plus more for each of its levels; the XP
/// is four times the gold, as for troops.
const CHIEF_BOUNTY: f32 = 60.0;
const CHIEF_BOUNTY_PER_LEVEL: f32 = 10.0;
const CHIEF_REPUTATION: u32 = 3;
const HERO_DAMAGE: f32 = 48.0;
// Kept low enough that the chief cannot raze an undefended tower before its
// cannon wins the duel; Fury does not apply to towers.
const HERO_TOWER_DAMAGE_MULTIPLIER: f32 = 1.25;
const HERO_RANGE: f32 = 155.0;
const HERO_MOVE_SPEED: f32 = 112.0;
const HERO_ATTACK_COOLDOWN: f32 = 0.92;
const HERO_SHOT_PAUSE: f32 = 0.2;
/// Tip of the nocked arrow on the raised bow at release, from the hero's
/// centre (printed by tools/raise_archer_aim.py).
const HERO_ARROW_RELEASE: Vec2 = Vec2::new(22.0, -20.0);
const HERO_RETURN_COOLDOWN: f32 = 30.0;
const HERO_SIZE: Vec2 = Vec2::new(31.0, 49.0);
const RUNNER_ATTACK_ANIMATION: f32 = goblin_sprites::ATTACK_SECONDS;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Resolution {
    width:  u32,
    height: u32,
}

const RESOLUTIONS: [Resolution; 5] = [
    Resolution {
        width:  960,
        height: 540,
    },
    Resolution {
        width:  1280,
        height: 720,
    },
    Resolution {
        width:  1366,
        height: 768,
    },
    Resolution {
        width:  1600,
        height: 900,
    },
    Resolution {
        width:  1920,
        height: 1080,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Action {
    RecruitRunner,
    RecruitGuard,
    RecruitArcher,
    RecruitBrute,
    RecruitKnight,
    RecruitDragon,
    SummonHero,
    Lightning,
    Confirm,
    Click,
    Restart,
    Exit,
    CameraLeft,
    CameraRight,
    Home,
    Pause,
    Meteor,
    Spider,
    Fury,
    TestRunner,
    TestMap,
    TestArmy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Faction {
    Player,
    Enemy,
}

impl Faction {
    fn direction(self) -> f32 {
        match self {
            Self::Player => 1.0,
            Self::Enemy => -1.0,
        }
    }

    fn opposite(self) -> Self {
        match self {
            Self::Player => Self::Enemy,
            Self::Enemy => Self::Player,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UnitKind {
    Runner,
    Guard,
    Archer,
    Brute,
    /// The goblin on a boar: quick and hard-hitting, it charges into the
    /// first enemy it reaches.
    Knight,
    /// The late-game giant: slow and costly, it needs the most XP and bites
    /// hardest of all. It shoulders through its own line to the front.
    /// Research::Dragon grows it.
    Dragon,
}

/// A troop that walked up to a foe's reach may stop a rounding error short of
/// it: a grown dragon's reach is no exact float. It strikes from there.
const REACH_SLACK: f32 = 0.01;
/// A boar knight that ran at least this far strikes its next blow as a charge.
const CHARGE_RUN: f32 = 70.0;
/// A charge deals this many times the knight's damage...
const CHARGE_DAMAGE: f32 = 3.0;
/// ...and pushes a troop or chief this far back.
const CHARGE_PUSH: f32 = 22.0;

impl UnitKind {
    const ALL: [Self; 6] = [Self::Runner, Self::Guard, Self::Archer, Self::Brute, Self::Knight, Self::Dragon];

    fn stats(self) -> UnitStats {
        match self {
            Self::Runner => UnitStats {
                cost:     30.0,
                bounty:   12.0,
                health:   108.0,
                damage:   10.0,
                speed:    72.0,
                range:    27.0,
                cooldown: 0.62,
                size:     Vec2::new(25.0, 38.0),
            },
            Self::Guard => UnitStats {
                cost:     50.0,
                bounty:   20.0,
                health:   230.0,
                damage:   21.0,
                speed:    43.0,
                range:    31.0,
                cooldown: 0.92,
                size:     Vec2::new(31.0, 48.0),
            },
            Self::Archer => UnitStats {
                cost:     65.0,
                bounty:   26.0,
                health:   92.0,
                damage:   17.0,
                speed:    38.0,
                range:    155.0,
                cooldown: 1.15,
                size:     Vec2::new(27.0, 43.0),
            },
            Self::Brute => UnitStats {
                cost:     100.0,
                bounty:   42.0,
                // Population is the binding limit late in a battle, so the
                // three-slot ogre needs more value per slot than an archer.
                health:   600.0,
                damage:   50.0,
                speed:    27.0,
                range:    39.0,
                cooldown: 1.42,
                size:     Vec2::new(45.0, 61.0),
            },
            // The fastest troop: it pays for its speed with less health than
            // a guard per slot, and hits hardest on the charge.
            Self::Knight => UnitStats {
                cost:     90.0,
                bounty:   36.0,
                health:   330.0,
                damage:   30.0,
                speed:    80.0,
                range:    50.0,
                cooldown: 1.2,
                size:     Vec2::new(52.0, 58.0),
            },
            // Five slots of population: it must be worth more per slot than
            // the ogre. These are the stats before Research::Dragon.
            Self::Dragon => UnitStats {
                cost:     260.0,
                bounty:   95.0,
                health:   1500.0,
                damage:   140.0,
                speed:    30.0,
                // The bite lands where the snout reaches at the authored
                // impact frame: the jaws close 36 ahead of the feet.
                range:    32.0,
                cooldown: 1.6,
                // A little taller than the ogre before it grows; as wide as
                // the hunched body, tail aside.
                size:     Vec2::new(40.0, 64.0),
            },
        }
    }

    /// Archers and dragons are never held up by their own line.
    fn passes_allies(self) -> bool {
        matches!(self, Self::Archer | Self::Dragon)
    }

    fn color(self, faction: Faction) -> Color {
        match (self, faction) {
            (Self::Runner, Faction::Player) => Color::from_rgba8(117, 214, 88, 255),
            (Self::Guard, Faction::Player) => Color::from_rgba8(66, 160, 91, 255),
            (Self::Archer, Faction::Player) => Color::from_rgba8(106, 194, 164, 255),
            (Self::Brute, Faction::Player) => Color::from_rgba8(64, 118, 61, 255),
            (Self::Knight, Faction::Player) => Color::from_rgba8(141, 170, 84, 255),
            (Self::Dragon, Faction::Player) => Color::from_rgba8(176, 58, 44, 255),
            (Self::Runner, Faction::Enemy) => Color::from_rgba8(235, 119, 77, 255),
            (Self::Guard, Faction::Enemy) => Color::from_rgba8(194, 72, 58, 255),
            (Self::Archer, Faction::Enemy) => Color::from_rgba8(220, 135, 75, 255),
            (Self::Brute, Faction::Enemy) => Color::from_rgba8(137, 55, 52, 255),
            (Self::Knight, Faction::Enemy) => Color::from_rgba8(196, 104, 64, 255),
            (Self::Dragon, Faction::Enemy) => Color::from_rgba8(226, 92, 48, 255),
        }
    }

    fn attack_animation_duration(self) -> f32 {
        character_sprites::attack_seconds(self).min(self.stats().cooldown * 0.9)
    }
}

#[derive(Debug, Clone, Copy)]
struct UnitStats {
    cost:     f32,
    bounty:   f32,
    health:   f32,
    damage:   f32,
    speed:    f32,
    range:    f32,
    cooldown: f32,
    size:     Vec2,
}

struct Unit {
    id:               u64,
    kind:             UnitKind,
    faction:          Faction,
    pos:              Vec2,
    health:           f32,
    max_health:       f32,
    attack_cooldown:  f32,
    attack_animation: f32,
    attack_duration:  f32,
    pending_attack:   Option<f32>,
    animation_time:   f32,
    moving:           bool,
    hit_flash:        f32,
    /// How far a boar knight has run since its last blow; see CHARGE_RUN.
    run_up:           f32,
    /// The blow in progress is a charge.
    charging:         bool,
    /// How much bigger than its kind's size it stands: a dragon grows with
    /// Research::Dragon; every other troop stays at 1.
    growth:           f32,
}

impl Unit {
    fn new(kind: UnitKind, faction: Faction, pos: Vec2) -> Self {
        let max_health: f32 = kind.stats().health;
        Self {
            id: 0,
            kind,
            faction,
            pos,
            health: max_health,
            max_health,
            attack_cooldown: 0.15,
            attack_animation: 0.0,
            attack_duration: kind.attack_animation_duration(),
            pending_attack: None,
            animation_time: 0.0,
            moving: false,
            hit_flash: 0.0,
            run_up: 0.0,
            charging: false,
            growth: 1.0,
        }
    }

    /// Its kind's stats, grown: a bigger dragon stands wider and reaches
    /// farther. Health and damage grow in spawn_unit and the attack.
    fn stats(&self) -> UnitStats {
        let mut stats = self.kind.stats();
        stats.size *= self.growth;
        stats.range *= self.growth;
        stats
    }

    fn size(&self) -> Vec2 {
        self.stats().size
    }

    fn alive(&self) -> bool {
        self.health > 0.0
    }

    fn animation_pose(&self) -> Vec2 {
        Vec2::new(
            if self.moving {
                (self.animation_time * 13.0).sin()
            } else {
                0.0
            },
            if self.attack_animation > 0.0 {
                (self.attack_animation / self.attack_duration * std::f32::consts::PI).sin()
            } else {
                0.0
            },
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct Castle {
    /// What was built: its health and cannon; see tower_kinds.rs.
    kind:            TowerKind,
    health:          f32,
    max_health:      f32,
    upgrades:        [u8; 5],
    cannon_angle:    f32,
    attack_cooldown: f32,
    /// The learned skills of the kind's tree; none for the rival. See
    /// skills.rs.
    skills:          SkillBonuses,
    /// Volleys fired, for Carga dupla.
    volleys:         u32,
    /// Whether Última muralha already lifted the tower this battle.
    last_stand_used: bool,
}

#[derive(Debug, Clone, Copy)]
struct Hero {
    pos:              Vec2,
    health:           f32,
    max_health:       f32,
    attack_cooldown:  f32,
    shot_pause:       f32,
    hit_flash:        f32,
    aim_style:        u8,
    summoned:         bool,
    in_castle:        bool,
    move_direction:   f32,
    attack_animation: f32,
    attack_pending:   bool,
    animation_time:   f32,
    moving:           bool,
    /// Its fall has been paid to the army that brought it down.
    bounty_paid:      bool,
}

impl Hero {
    fn new() -> Self {
        Self {
            pos:              Vec2::new(158.0, 400.0),
            health:           HERO_MAX_HEALTH,
            max_health:       HERO_MAX_HEALTH,
            attack_cooldown:  0.0,
            shot_pause:       0.0,
            hit_flash:        0.0,
            aim_style:        0,
            summoned:         false,
            in_castle:        false,
            move_direction:   1.0,
            attack_animation: 0.0,
            attack_pending:   false,
            animation_time:   0.0,
            moving:           false,
            bounty_paid:      false,
        }
    }

    fn alive(&self) -> bool {
        self.summoned && !self.in_castle && self.health > 0.0
    }
}

impl Castle {
    fn new() -> Self {
        Self::of(TowerKind::default())
    }

    fn of(kind: TowerKind) -> Self {
        let health = kind.stats().health;
        Self {
            kind,
            health,
            max_health: health,
            upgrades:        [0; 5],
            cannon_angle:    -10.0_f32.to_radians(),
            attack_cooldown: 0.0,
            skills:          SkillBonuses::default(),
            volleys:         0,
            last_stand_used: false,
        }
    }
}

/// Everything one army owns. Both factions follow the same rules, so the
/// state is stored once per side and addressed with `sides[faction]`.
struct Side {
    coins:              f32,
    castle:             Castle,
    research:           [u8; Research::ALL.len()],
    recruit_queue:      VecDeque<UnitKind>,
    recruit_timer:      f32,
    /// Seconds until each spell can be cast again.
    lightning_cooldown: f32,
    meteor_cooldown:    f32,
    spider_cooldown:    f32,
    /// The army's chief, and what it has grown into this battle.
    hero:               Hero,
    growth:             HeroGrowth,
    /// Time left of the chief's war cry, and until it can be shouted again.
    fury_time:          f32,
    fury_cooldown:      f32,
    /// Time since the chief fell or went home; it returns after a while.
    hero_respawn:       f32,
}

impl Side {
    fn new() -> Self {
        Self {
            coins:              STARTING_COINS,
            castle:             Castle::new(),
            research:           [0; Research::ALL.len()],
            recruit_queue:      VecDeque::new(),
            recruit_timer:      0.0,
            lightning_cooldown: 0.0,
            meteor_cooldown:    0.0,
            spider_cooldown:    0.0,
            hero:               Hero::new(),
            growth:             HeroGrowth::default(),
            fury_time:          0.0,
            fury_cooldown:      0.0,
            hero_respawn:       0.0,
        }
    }
}

struct Sides([Side; 2]);

impl Sides {
    fn iter_mut(&mut self) -> std::slice::IterMut<'_, Side> {
        self.0.iter_mut()
    }
}

impl std::ops::Index<Faction> for Sides {
    type Output = Side;

    fn index(&self, faction: Faction) -> &Side {
        &self.0[UnitesWar::faction_index(faction)]
    }
}

impl std::ops::IndexMut<Faction> for Sides {
    fn index_mut(&mut self, faction: Faction) -> &mut Side {
        &mut self.0[UnitesWar::faction_index(faction)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BattleState {
    Playing,
    Victory,
    Defeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScreenState {
    Menu,
    Settings,
    StageSelect,
    Battle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum AttackEffectKind {
    ArrowImpact,
    MeleeImpact,
    HeavyImpact,
    CannonImpact { radius: f32 },
    /// A tower's shot landing; its weapon picks the colours.
    TowerImpact { radius: f32, weapon: TowerKind },
    Lightning,
    Meteor,
}

struct AttackEffect {
    start:    Vec2,
    end:      Vec2,
    life:     f32,
    max_life: f32,
    color:    Color,
    kind:     AttackEffectKind,
}

#[derive(Clone, Copy)]
enum AttackTarget {
    Unit(usize),
    /// This army's chief.
    Hero(Faction),
    Castle(Faction),
    /// This army's spider; see spider.rs.
    Spider(Faction),
}

struct AttackIntent {
    attacker: usize,
    target:   AttackTarget,
}

pub(crate) struct UnitesWar {
    forest_sprites: Option<ForestSprites>,
    runner_sprites: Option<RunnerSprites>,
    army_sprites:   Option<ArmySprites>,
    death_sprites:  Option<DeathSprites>,
    weapon_sprites: Option<WeaponSprites>,
    tower_sprites:  Option<TowerSprites>,
    arrow_sprites:  Option<ArrowSprites>,
    ui_icons:       Option<UiIcons>,
    sound_bank:     Option<SoundBank>,
    jukebox:        Option<Jukebox>,
    spider_sprites: Option<SpiderSprites>,
    /// Spiders called by either army, alive, leaving or dead.
    spiders:        Vec<Spider>,
    /// Shake, hit pauses, numbers, coins and sounds; see impact.rs.
    impact:         Impact,
    clan:           ClanWar,
    units:          Vec<Unit>,
    /// Fallen troops playing their death clip; see deaths.rs.
    corpses:        Vec<Corpse>,

    sides:                  Sides,
    enemy_think_timer:      f32,
    enemy_investment_timer: f32,
    effects:                Vec<AttackEffect>,
    arrows:                 Vec<Arrow>,
    cannonballs:            Vec<Cannonball>,
    next_unit_id:           u64,
    screen:                 ScreenState,
    state:                  BattleState,
    rng:                    u32,
    selected_resolution:    usize,
    /// Each tower kind's level, kept between battles, and what the last
    /// battle earned its tower.
    profile:                Profile,
    report:                 Option<BattleReport>,
    /// The player's options, kept in opcoes.txt.
    options:                Options,
    settings_tab:           SettingsTab,
    /// The battle's Esc menu, when open: whether the battle was paused
    /// before it opened.
    battle_menu:            Option<bool>,
    /// The screen closing the settings goes back to.
    settings_return:        ScreenState,
    /// Which choice the stage select is showing; see stage_select.rs.
    stage_step:             StageStep,
    /// The chosen tower's skill tree is shown over the stage select.
    skill_tree_open:        bool,
}

impl UnitesWar {
    pub(crate) fn new() -> Self {
        Self {
            forest_sprites: None,
            runner_sprites: None,
            army_sprites:   None,
            death_sprites:  None,
            weapon_sprites: None,
            tower_sprites:  None,
            arrow_sprites:  None,
            ui_icons:       None,
            sound_bank:     None,
            jukebox:        None,
            spider_sprites: None,
            spiders:        Vec::new(),
            impact:         Impact::default(),
            clan:           ClanWar::default(),
            units:          Vec::new(),
            corpses:        Vec::new(),

            sides:                  Sides([Side::new(), Side::new()]),
            enemy_think_timer:      1.2,
            enemy_investment_timer: 0.0,
            effects:                Vec::new(),
            arrows:                 Vec::new(),
            cannonballs:            Vec::new(),
            next_unit_id:           0,
            screen:                 ScreenState::Menu,
            state:                  BattleState::Playing,
            rng:                    0xC1A4_5EED,
            selected_resolution:    1,
            profile:                Profile::default(),
            report:                 None,
            options:                Options::default(),
            settings_tab:           SettingsTab::default(),
            battle_menu:            None,
            settings_return:        ScreenState::Menu,
            stage_step:             StageStep::Hero,
            skill_tree_open:        false,
        }
    }

    fn reset(&mut self) {
        let difficulty = self.clan.difficulty;
        let stage = self.clan.stage;
        let hero_kind = self.clan.hero_kind;
        let tower_kinds = (self.clan.tower_kind, self.clan.rival_tower_kind);
        let selected_resolution: usize = self.selected_resolution;
        let runner_sprites = self.runner_sprites;
        let army_sprites = self.army_sprites.take();
        let death_sprites = self.death_sprites.take();
        let forest_sprites = self.forest_sprites;
        let weapon_sprites = self.weapon_sprites.take();
        let tower_sprites = self.tower_sprites;
        let arrow_sprites = self.arrow_sprites;
        let ui_icons = self.ui_icons;
        let sound_bank = self.sound_bank;
        // A restart keeps the track playing instead of starting it again.
        let jukebox = self.jukebox;
        let spider_sprites = self.spider_sprites.take();
        let profile = std::mem::take(&mut self.profile);
        let options = std::mem::take(&mut self.options);
        let settings_tab = self.settings_tab;
        // The click that started the battle is still to be heard.
        let sounds = std::mem::take(&mut self.impact.sounds);
        // The dice carry on, so a restart is a different battle.
        let rng = self.rng;
        *self = Self::new();
        self.rng = rng;
        self.profile = profile;
        self.options = options;
        self.settings_tab = settings_tab;
        self.impact.sounds = sounds;
        (self.clan.tower_kind, self.clan.rival_tower_kind) = tower_kinds;
        self.sides[Faction::Player].castle = Castle::of(tower_kinds.0);
        self.sides[Faction::Enemy].castle = Castle::of(tower_kinds.1);
        // Only the player's tower brings the skills it learned.
        self.sides[Faction::Player].castle.skills = self.profile.skill_bonuses(tower_kinds.0);
        self.apply_tower_skills(Faction::Player);
        self.forest_sprites = forest_sprites;
        self.weapon_sprites = weapon_sprites;
        self.tower_sprites = tower_sprites;
        self.arrow_sprites = arrow_sprites;
        self.ui_icons = ui_icons;
        self.sound_bank = sound_bank;
        self.jukebox = jukebox;
        self.spider_sprites = spider_sprites;
        self.runner_sprites = runner_sprites;
        self.army_sprites = army_sprites;
        self.death_sprites = death_sprites;
        self.clan.difficulty = difficulty;
        self.clan.stage = stage;
        self.clan.hero_kind = hero_kind;
        // The enemy leads a chief drawn at random each battle.
        let pick = (self.next_random() >> 16) as usize % HeroKind::ALL.len();
        self.clan.rival_hero_kind = HeroKind::ALL[pick];
        self.selected_resolution = selected_resolution;
        self.screen = ScreenState::Battle;
    }

    fn new_hero(&self, faction: Faction) -> Hero {
        let mut hero = Hero::new();
        hero.max_health = self.hero_max_health(faction);
        hero.health = hero.max_health;
        hero
    }

    /// Banks the finished battle's XP for the kind of tower that fought it,
    /// and shows it on the end screen.
    fn finish_battle(&mut self) {
        let castle = &self.sides[Faction::Player].castle;
        let tower_health = castle.health / castle.max_health;
        self.report = Some(self.profile.record_battle(
            self.clan.tower_kind,
            self.state == BattleState::Victory,
            self.clan.difficulty,
            self.clan.reputation,
            tower_health,
        ));
    }

    /// A won battle that raises the tower a level, to preview the end screen.
    /// It uses an unsaved profile: the player's towers are left untouched.
    fn start_end_test(&mut self) {
        self.profile = Profile::default();
        self.profile.towers[self.clan.tower_kind.index()].xp = 60;
        self.start_battle();
        self.clan.reputation = 23;
        self.clan.elapsed = 312.0;
        self.clan.experience[0] = 1600.0;
        self.sides[Faction::Enemy].castle.health = 0.0;
        self.state = BattleState::Victory;
        self.finish_battle();
    }

    fn start_battle(&mut self) {
        self.reset();
    }

    /// A battle chosen on the stage select: the rival raises a tower drawn
    /// at random. A restart keeps it, so the rematch is against the same walls.
    fn launch_battle(&mut self) {
        let pick = (self.next_random() >> 16) as usize % TowerKind::ALL.len();
        self.clan.rival_tower_kind = TowerKind::ALL[pick];
        self.start_battle();
    }

    fn open_stage_select(&mut self) {
        self.screen = ScreenState::StageSelect;
        self.stage_step = StageStep::Stage;
        self.skill_tree_open = false;
    }

    fn open_settings(&mut self) {
        self.open_settings_from(ScreenState::Menu);
    }

    fn open_settings_from(&mut self, screen: ScreenState) {
        self.settings_return = screen;
        self.screen = ScreenState::Settings;
    }

    fn closest_resolution(width: u32, height: u32) -> usize {
        RESOLUTIONS
            .iter()
            .enumerate()
            .min_by_key(|(_, resolution)| {
                resolution.width.abs_diff(width) as u64 + resolution.height.abs_diff(height) as u64
            })
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    fn apply_resolution(&mut self, index: usize, ctx: &mut dyn GameContext<Action>) {
        let Some(resolution) = RESOLUTIONS.get(index).copied() else {
            return;
        };
        self.selected_resolution = index;
        if ctx.is_fullscreen() {
            ctx.request_fullscreen(false);
        }
        ctx.request_surface_size(resolution.width, resolution.height);
    }

    fn apply_window_mode(&self, fullscreen: bool, ctx: &mut dyn GameContext<Action>) {
        ctx.request_fullscreen(fullscreen);
        if !fullscreen && let Some(resolution) = RESOLUTIONS.get(self.selected_resolution) {
            ctx.request_surface_size(resolution.width, resolution.height);
        }
    }

    fn ground_y(height: f32) -> f32 {
        let vertical_scale: f32 = (height / HUD_BASE_HEIGHT).clamp(1.0, HUD_MAX_SCALE);
        (height - (TOOLBAR_HEIGHT + 42.0) * vertical_scale).max(260.0)
    }

    fn castle_x(faction: Faction, width: f32) -> f32 {
        match faction {
            Faction::Player => 70.0,
            Faction::Enemy => width - 70.0,
        }
    }

    fn spawn_x(faction: Faction, width: f32) -> f32 {
        match faction {
            Faction::Player => 132.0,
            Faction::Enemy => width - 132.0,
        }
    }

    fn unit_y(kind: UnitKind, height: f32) -> f32 {
        Self::ground_y(height) - kind.stats().size.y * 0.5
    }

    fn next_random(&mut self) -> u32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.rng
    }

    fn spawn_unit(&mut self, faction: Faction, kind: UnitKind, width: f32, height: f32) -> bool {
        if self.state != BattleState::Playing {
            return false;
        }

        let mut unit = Unit::new(
            kind,
            faction,
            Vec2::new(Self::spawn_x(faction, width), Self::unit_y(kind, height)),
        );
        unit.max_health *= 1.0 + self.research_level(faction, Research::Armor) as f32 * 0.2;
        if kind == UnitKind::Dragon {
            let level = self.research_level(faction, Research::Dragon);
            unit.max_health *= clan::dragon_power(level);
            unit.growth = clan::dragon_growth(level);
        }
        unit.health = unit.max_health;
        self.units.push(unit);
        true
    }

    /// Pays for a unit and reserves its population; it joins the battle after
    /// the same training time for both armies.
    fn enqueue_recruit(&mut self, faction: Faction, kind: UnitKind) -> bool {
        if self.state != BattleState::Playing
            || !self.unit_unlocked(kind, faction)
            || self.population(faction) + kind.population() > POPULATION_CAP
        {
            return false;
        }
        let cost: f32 = kind.stats().cost;
        let interval = self.recruit_interval(faction);
        let side: &mut Side = &mut self.sides[faction];
        if side.coins < cost {
            return false;
        }

        side.coins -= cost;
        if side.recruit_queue.is_empty() {
            side.recruit_timer = interval;
        }
        side.recruit_queue.push_back(kind);
        true
    }

    fn enqueue_player_recruit(&mut self, kind: UnitKind) -> bool {
        if !self.unit_unlocked(kind, Faction::Player) {
            self.announce(format!("{} REQUER {} XP", kind.name(), kind.unlock_xp() as u32));
            return false;
        }
        if self.population(Faction::Player) + kind.population() > POPULATION_CAP {
            self.announce(format!("POPULACAO CHEIA. LIMITE DE {POPULATION_CAP}."));
            return false;
        }
        self.enqueue_recruit(Faction::Player, kind)
    }

    fn update_recruit_queue(&mut self, faction: Faction, dt: f32, width: f32, height: f32) {
        let side: &mut Side = &mut self.sides[faction];
        if side.recruit_queue.is_empty() {
            side.recruit_timer = 0.0;
            return;
        }
        side.recruit_timer = (side.recruit_timer - dt).max(0.0);
        if side.recruit_timer > 0.0 {
            return;
        }
        let Some(kind) = side.recruit_queue.pop_front() else {
            return;
        };

        let spawned: bool = self.spawn_unit(faction, kind, width, height);
        let interval = self.recruit_interval(faction);
        let side: &mut Side = &mut self.sides[faction];
        if spawned {
            side.recruit_timer = if side.recruit_queue.is_empty() { 0.0 } else { interval };
        } else {
            side.recruit_queue.push_front(kind);
        }
    }

    /// `faction` strikes the other army around `target` with lightning.
    fn cast_lightning(&mut self, faction: Faction, target: Vec2) -> bool {
        if self.state != BattleState::Playing || self.sides[faction].lightning_cooldown > 0.0 {
            return false;
        }

        if target.y < 0.0 || target.y >= WORLD_HEIGHT || target.x < 0.0 || target.x > WORLD_WIDTH {
            return false;
        }

        self.sides[faction].lightning_cooldown = SPELL_COOLDOWN;
        let rival = faction.opposite();
        let targets: Vec<usize> = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.faction == rival && unit.alive() && (unit.pos - target).length() <= SPELL_RADIUS)
            .map(|(index, _)| index)
            .collect();
        let damage: f32 = SPELL_DAMAGE;
        if let Some(pos) = self.spider_at(rival)
            && (pos - target).length() <= SPELL_RADIUS
        {
            let dealt = self.damage_spider(rival, damage, 0.18);
            self.float_number(pos - Vec2::new(0.0, 40.0), dealt, Color::from_rgba8(206, 236, 255, 255), 0.0);
        }
        let pos = self.hero(rival).pos;
        if self.hero(rival).alive() && (pos - target).length() <= SPELL_RADIUS {
            let dealt = self.apply_hero_damage(rival, damage, 0.18);
            self.float_number(pos - Vec2::new(0.0, 30.0), dealt, Color::from_rgba8(206, 236, 255, 255), 0.0);
        }
        for index in targets {
            let (pos, health) = (self.units[index].pos, self.units[index].health);
            self.apply_damage(index, damage, 0.18);
            self.float_number(
                pos - Vec2::new(0.0, 26.0),
                damage.min(health),
                Color::from_rgba8(206, 236, 255, 255),
                0.0,
            );
        }
        self.kick(target.x, 0.32, 0.05, Some(Sfx::Zap));

        for offset in [-24.0_f32, 0.0, 22.0] {
            self.effects.push(AttackEffect {
                start:    Vec2::new(target.x + offset * 0.3, 0.0),
                end:      Vec2::new(target.x + offset, target.y),
                life:     0.38,
                max_life: 0.38,
                color:    Color::from_rgba8(235, 238, 109, 255),
                kind:     AttackEffectKind::Lightning,
            });
        }
        true
    }

    fn menu_button_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let scale = Self::view_scale(width, height);
        let x = (width - MENU_BUTTON_WIDTH * scale) * 0.5;
        let y = height * 0.47 + index as f32 * (MENU_BUTTON_HEIGHT + MENU_BUTTON_GAP) * scale;
        (Vec2::new(x, y), Vec2::new(MENU_BUTTON_WIDTH, MENU_BUTTON_HEIGHT) * scale)
    }

    fn point_in_rect(point: Vec2, pos: Vec2, size: Vec2) -> bool {
        point.x >= pos.x && point.x <= pos.x + size.x && point.y >= pos.y && point.y <= pos.y + size.y
    }

    /// The chief of `faction`'s army.
    fn hero(&self, faction: Faction) -> &Hero {
        &self.sides[faction].hero
    }

    fn hero_mut(&mut self, faction: Faction) -> &mut Hero {
        &mut self.sides[faction].hero
    }

    /// The kind of chief `faction` fields: the player's pick in the menu, or
    /// the rival's.
    fn hero_kind(&self, faction: Faction) -> HeroKind {
        match faction {
            Faction::Player => self.clan.hero_kind,
            Faction::Enemy => self.clan.rival_hero_kind,
        }
    }

    /// How far `x` lies ahead of `faction`'s chief, towards the rival tower.
    fn ahead_of_hero(&self, faction: Faction, x: f32) -> f32 {
        (x - self.hero(faction).pos.x) * faction.direction()
    }

    fn summon_hero(&mut self, faction: Faction, width: f32, height: f32) -> bool {
        if self.screen != ScreenState::Battle || self.state != BattleState::Playing || self.hero(faction).summoned {
            return false;
        }
        if self.clan.experience[Self::faction_index(faction)] < HERO_UNLOCK_XP {
            if faction == Faction::Player {
                self.announce(format!("O CHEFE REQUER {} XP", HERO_UNLOCK_XP as u32));
            }
            return false;
        }

        let pos = Vec2::new(Self::spawn_x(faction, width), Self::ground_y(height) - HERO_SIZE.y * 0.5);
        if faction == Faction::Enemy {
            let name = self.hero_kind(faction).name();
            self.announce(format!("O INIMIGO CONVOCOU O {name}!"));
        }
        let hero = self.hero_mut(faction);
        hero.summoned = true;
        hero.move_direction = 1.0;
        hero.shot_pause = 0.0;
        hero.pos = pos;
        true
    }

    /// `direction` is 1 to march on the rival tower and -1 to walk home.
    fn set_hero_direction(&mut self, faction: Faction, direction: f32) -> bool {
        if !self.hero(faction).alive() || direction.abs() <= f32::EPSILON {
            return false;
        }

        self.hero_mut(faction).move_direction = direction.signum();
        true
    }

    fn update_hero_movement(&mut self, faction: Faction, dt: f32, width: f32, _height: f32) {
        let in_combat = self.hero_in_combat(faction, width);
        let forward = faction.direction();
        let home: f32 = Self::castle_x(faction, width);
        let far: f32 = Self::castle_x(faction.opposite(), width) - forward * CASTLE_WIDTH * 0.72;
        let (min_x, max_x) = if forward > 0.0 {
            (home, far.max(home))
        } else {
            (far.min(home), home)
        };
        let hero = self.hero_mut(faction);
        hero.moving = false;
        hero.pos.y = Self::ground_at(hero.pos.x) - HERO_SIZE.y * 0.5;
        if !hero.alive()
            || (hero.move_direction > 0.0 && (hero.shot_pause > 0.0 || hero.attack_animation > 0.0 || in_combat))
        {
            return;
        }

        let previous_x = hero.pos.x;
        hero.pos.x = (hero.pos.x + hero.move_direction * forward * HERO_MOVE_SPEED * dt).clamp(min_x, max_x);
        hero.pos.y = Self::ground_at(hero.pos.x) - HERO_SIZE.y * 0.5;
        hero.moving = (hero.pos.x - previous_x).abs() > f32::EPSILON;
        if hero.move_direction < 0.0 && (hero.pos.x - home) * forward <= 0.0 {
            hero.in_castle = true;
            hero.moving = false;
            hero.attack_pending = false;
            hero.attack_animation = 0.0;
            hero.shot_pause = 0.0;
            let side = &mut self.sides[faction];
            side.hero_respawn = 0.0;
            side.fury_time = 0.0;
            if faction == Faction::Player {
                self.announce("CHEFE NO CASTELO. NOVA CONVOCACAO EM 30 S.");
            }
        }
    }

    fn update_hero_attack(&mut self, faction: Faction, dt: f32, width: f32) {
        let hero = self.hero_mut(faction);
        hero.attack_cooldown = (hero.attack_cooldown - dt).max(0.0);
        hero.shot_pause = (hero.shot_pause - dt).max(0.0);
        hero.attack_animation = (hero.attack_animation - dt).max(0.0);
        if hero.alive() {
            hero.animation_time += dt;
        }
        if !hero.alive() || hero.move_direction < 0.0 {
            hero.attack_pending = false;
            hero.attack_animation = 0.0;
            hero.shot_pause = 0.0;
            return;
        }
        let animation = self.hero_attack_animation(faction);
        let in_combat = self.hero_in_combat(faction, width);
        let hit_fraction = self.hero_kind(faction).hit_fraction();
        let hero = self.hero(faction);
        if hero.attack_pending {
            if !in_combat {
                let hero = self.hero_mut(faction);
                hero.attack_pending = false;
                hero.attack_animation = 0.0;
                hero.shot_pause = 0.0;
            } else if hero.attack_animation <= animation * (1.0 - hit_fraction) + 0.00001 {
                self.hero_mut(faction).attack_pending = false;
                if self.fire_hero(faction, width) {
                    // Preserve the original interval from the start of one
                    // draw to the next, including the time spent winding up.
                    let cooldown = self.hero_attack_cooldown(faction);
                    let hero = self.hero_mut(faction);
                    hero.attack_cooldown = (cooldown - (animation - hero.attack_animation)).max(0.0);
                }
            }
        } else if hero.attack_cooldown <= 0.0 && hero.attack_animation <= 0.0 && in_combat {
            let hero = self.hero_mut(faction);
            hero.attack_pending = true;
            hero.attack_animation = animation;
            hero.shot_pause = animation;
        }
    }

    /// The nearest rival troop in front of `faction`'s chief, within range.
    fn hero_target(&self, faction: Faction) -> Option<usize> {
        let rival = faction.opposite();
        let forward = faction.direction();
        self.units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.faction == rival && unit.alive())
            .filter(|(_, unit)| (0.0..=HERO_RANGE).contains(&self.ahead_of_hero(faction, unit.pos.x)))
            .min_by(|(_, a), (_, b)| (a.pos.x * forward).total_cmp(&(b.pos.x * forward)))
            .map(|(index, _)| index)
    }

    fn rival_castle_in_hero_range(&self, faction: Faction, width: f32) -> bool {
        let rival = faction.opposite();
        self.sides[rival].castle.health > 0.0
            && (0.0..=HERO_RANGE).contains(&self.ahead_of_hero(faction, Self::castle_x(rival, width)))
    }

    /// The rival chief, when it stands ahead of `faction`'s chief and in range.
    fn rival_hero_in_range(&self, faction: Faction) -> bool {
        let rival = self.hero(faction.opposite());
        rival.alive() && (0.0..=HERO_RANGE).contains(&self.ahead_of_hero(faction, rival.pos.x))
    }

    fn hero_in_combat(&self, faction: Faction, width: f32) -> bool {
        self.hero_target(faction).is_some()
            || self.rival_hero_in_range(faction)
            || self.hero_spider_in_range(faction)
            || self.rival_castle_in_hero_range(faction, width)
    }

    fn fire_hero(&mut self, faction: Faction, width: f32) -> bool {
        let hero = self.hero(faction);
        if self.state != BattleState::Playing || !hero.alive() || hero.attack_cooldown > 0.0 {
            return false;
        }

        let rival = faction.opposite();
        let forward = faction.direction();
        let side = &self.sides[faction];
        let fury = if side.fury_time > 0.0 { 2.0 } else { 1.0 };
        let sharp = side.growth.damage();
        // The nearest of the enemies ahead: troops, then the rival chief, then
        // their spider when they stand at the same spot.
        let ahead = [
            self.hero_target(faction)
                .map(|i| (AttackTarget::Unit(i), self.units[i].pos.x)),
            self.rival_hero_in_range(faction)
                .then(|| (AttackTarget::Hero(rival), self.hero(rival).pos.x)),
            self.hero_spider_in_range(faction)
                .then(|| (AttackTarget::Spider(rival), self.spider_at(rival).map_or(0.0, |pos| pos.x))),
        ];
        let nearest = ahead
            .into_iter()
            .flatten()
            .min_by(|a, b| (a.1 * forward).total_cmp(&(b.1 * forward)));
        let (target, damage) = if let Some((target, _)) = nearest {
            (target, HERO_DAMAGE * fury * sharp)
        } else if self.rival_castle_in_hero_range(faction, width) {
            (AttackTarget::Castle(rival), HERO_DAMAGE * HERO_TOWER_DAMAGE_MULTIPLIER * sharp)
        } else {
            return false;
        };

        let arrow_color: Color = match hero.aim_style {
            0 => Color::from_rgba8(205, 133, 255, 255),
            1 => Color::from_rgba8(108, 224, 210, 255),
            _ => Color::from_rgba8(248, 194, 78, 255),
        };
        let kind = self.hero_kind(faction);
        // The release point is drawn for a chief facing right.
        let offset = kind.release();
        let release = hero.pos + Vec2::new(offset.x * forward, offset.y);
        // One sound per attack, also when Tiro duplo adds a second shot.
        match kind {
            // Deeper than a troop's: a chief's bow and fire are heavier.
            HeroKind::Archer => self.play_pitched(Sfx::Arrow, 1.3, HERO_VOICE_PITCH),
            HeroKind::Mage => self.play_pitched(Sfx::Fireball, 1.0, HERO_VOICE_PITCH),
        }
        // Tiro duplo: each extra shot leaves a little above the last.
        let shots = std::iter::once((target, damage)).chain(
            self.hero_extra_targets(faction, target)
                .into_iter()
                .map(|extra| (extra, Self::twin_damage(damage))),
        );
        for (i, (target, damage)) in shots.collect::<Vec<_>>().into_iter().enumerate() {
            let start = release - Vec2::new(0.0, 4.0 * i as f32);
            match kind {
                // The archer leads moving targets and shoots in an arc; see arrows.rs.
                HeroKind::Archer => {
                    self.launch_aimed_arrow(start, faction, target, damage, arrow_color, ArrowLook::Hero, width);
                }
                HeroKind::Mage => self.launch_fireball(start, faction, target, damage, width),
            }
        }
        let cooldown = self.hero_attack_cooldown(faction);
        let hero = self.hero_mut(faction);
        hero.attack_cooldown = cooldown;
        hero.shot_pause = HERO_SHOT_PAUSE;
        hero.aim_style = (hero.aim_style + 1) % 3;
        true
    }

    fn apply_hero_damage(&mut self, faction: Faction, damage: f32, flash_time: f32) -> f32 {
        let hero = self.hero_mut(faction);
        if !hero.alive() {
            return 0.0;
        }
        let applied: f32 = damage.min(hero.health);
        hero.health = (hero.health - damage).max(0.0);
        hero.hit_flash = hero.hit_flash.max(flash_time);
        if !hero.alive() {
            // The chief's cry, deeper than a troop's.
            let x = hero.pos.x;
            self.play_at(x, Sfx::Death, HERO_VOICE_PITCH * 0.9);
        }
        applied
    }

    fn apply_damage(&mut self, target_index: usize, amount: f32, hit_flash: f32) -> f32 {
        let Some(target) = self.units.get_mut(target_index).filter(|unit| unit.alive()) else {
            return 0.0;
        };
        target.health -= amount;
        target.hit_flash = hit_flash;
        amount
    }

    /// A battlefield x kept between the two towers.
    fn within_towers(x: f32, width: f32) -> f32 {
        x.clamp(Self::castle_x(Faction::Player, width), Self::castle_x(Faction::Enemy, width))
    }

    fn update_units(&mut self, dt: f32, width: f32) {
        for unit in &mut self.units {
            unit.attack_cooldown = (unit.attack_cooldown - dt).max(0.0);
            unit.attack_animation = (unit.attack_animation - dt).max(0.0);
            // Runs while standing too, so a troop at rest keeps breathing.
            unit.animation_time += dt;
            unit.moving = false;
            unit.hit_flash = (unit.hit_flash - dt).max(0.0);
        }

        let snapshot: Vec<(Faction, Vec2, Vec2, bool)> = self
            .units
            .iter()
            .map(|unit: &Unit| (unit.faction, unit.pos, unit.size(), unit.alive()))
            .collect();
        let mut attacks: Vec<AttackIntent> = Vec::new();
        let mut holding_line: Vec<bool> = self
            .units
            .iter()
            .map(|unit| {
                let stats = unit.stats();
                unit.alive()
                    && (unit.attack_animation > 0.0
                        || snapshot.iter().any(|(faction, pos, size, alive)| {
                            *alive
                                && *faction != unit.faction
                                && (pos.x - unit.pos.x).abs() <= stats.range + size.x * 0.5 + REACH_SLACK
                        })
                        || {
                            let rival = self.hero(unit.faction.opposite());
                            rival.alive() && (rival.pos.x - unit.pos.x).abs() <= stats.range + HERO_SIZE.x * 0.5
                        }
                        || self
                            .spider_candidate(unit.pos.x, unit.faction, stats.range)
                            .is_some_and(|(_, distance, width)| distance <= stats.range + width * 0.5)
                        || (Self::castle_x(unit.faction.opposite(), width) - unit.pos.x).abs()
                            <= stats.range + CASTLE_WIDTH * 0.5)
            })
            .collect();

        // Resolve the front of each faction first so followers use the updated
        // position of their neighbour and cannot step through a fighting line.
        let mut order: Vec<usize> = (0..self.units.len()).collect();
        order.sort_by(|&a, &b| {
            let a = &self.units[a];
            let b = &self.units[b];
            (b.pos.x * b.faction.direction()).total_cmp(&(a.pos.x * a.faction.direction()))
        });
        for index in order {
            if !self.units[index].alive() {
                continue;
            }

            let faction: Faction = self.units[index].faction;
            // Allies that already overlap are never shoved back: a troop in
            // battle keeps its spot, and one behind simply stops advancing.
            let pos: Vec2 = self.units[index].pos;
            let stats: UnitStats = self.units[index].stats();
            let mut nearest: Option<(AttackTarget, f32, f32)> = snapshot
                .iter()
                .enumerate()
                .filter(|(_, (other_faction, _, _, alive))| *alive && *other_faction == faction.opposite())
                .map(|(other_index, (_, other_pos, other_size, _))| {
                    (AttackTarget::Unit(other_index), (other_pos.x - pos.x).abs(), other_size.x)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));

            let rival_hero = self.hero(faction.opposite());
            if rival_hero.alive() {
                let hero_distance: f32 = (rival_hero.pos.x - pos.x).abs();
                if nearest.is_none_or(|(_, distance, _)| hero_distance < distance) {
                    nearest = Some((AttackTarget::Hero(faction.opposite()), hero_distance, HERO_SIZE.x));
                }
            }

            // An enemy spider in the way is fought like a troop.
            if let Some(spider) = self.spider_candidate(pos.x, faction, stats.range)
                && nearest.is_none_or(|(_, distance, _)| spider.1 < distance)
            {
                nearest = Some(spider);
            }

            if faction == Faction::Enemy
                && self.units[index].kind == UnitKind::Archer
                && self.clan.difficulty == Difficulty::Warlord
                && let Some(target) = self.enemy_archer_focus(index)
            {
                nearest = Some(target);
            }

            if let Some((target, distance, target_width)) = nearest
                && distance <= stats.range + target_width * 0.5 + REACH_SLACK
            {
                if self.units[index].attack_cooldown <= 0.0 || self.units[index].pending_attack.is_some() {
                    attacks.push(AttackIntent {
                        attacker: index,
                        target,
                    });
                }
                continue;
            }

            let enemy_castle_x: f32 = Self::castle_x(faction.opposite(), width);
            if (enemy_castle_x - pos.x).abs() <= stats.range + CASTLE_WIDTH * 0.5 {
                if self.units[index].attack_cooldown <= 0.0 || self.units[index].pending_attack.is_some() {
                    attacks.push(AttackIntent {
                        attacker: index,
                        target:   AttackTarget::Castle(faction.opposite()),
                    });
                }
                continue;
            }

            // Reacquire targets each update: no stored vector index can point
            // at a different unit after defeated units are removed.
            if self.units[index].pending_attack.take().is_some() {
                self.units[index].attack_animation = 0.0;
            }
            if self.units[index].attack_animation > 0.0 {
                continue;
            }
            let direction: f32 = faction.direction();
            let mut travel = stats.speed * dt.max(0.0);
            // Archers ignore their own line: they walk through allies. A
            // dragon shoulders through it too, so a comrade that overtook it
            // never leaves the giant idle behind out of reach.
            let passes_allies = self.units[index].kind.passes_allies();
            for (other_index, (other_faction, other_pos, other_size, alive)) in snapshot.iter().enumerate() {
                if passes_allies || other_index == index || !*alive || *other_faction != faction {
                    continue;
                }
                // Archers take no room in the line: they may stand inside each
                // other and never hold up the troops behind them.
                if !holding_line[other_index] || self.units[other_index].kind == UnitKind::Archer {
                    continue;
                }
                let ahead = (other_pos.x - pos.x) * direction;
                if ahead > 0.0 || (ahead == 0.0 && other_index < index) {
                    let spacing = (stats.size.x + other_size.x) * 0.58;
                    let available = (self.units[other_index].pos.x - pos.x) * direction - spacing;
                    if available <= travel {
                        holding_line[index] = true;
                    }
                    travel = travel.min(available.max(0.0));
                }
            }
            // Stop at enemy attack range even when a frame has a large dt.
            if let Some((_, distance, target_width)) = nearest {
                let available = (distance - stats.range - target_width * 0.5).max(0.0);
                if available <= travel {
                    holding_line[index] = true;
                }
                travel = travel.min(available);
            }
            let castle_gap = ((enemy_castle_x - pos.x).abs() - stats.range - CASTLE_WIDTH * 0.5).max(0.0);
            if castle_gap <= travel {
                holding_line[index] = true;
            }
            travel = travel.min(castle_gap);
            if travel > 0.001 && !self.enemy_archer_waits_for_cover(index) {
                let unit = &mut self.units[index];
                unit.pos.x += direction * travel;
                unit.moving = true;
                unit.run_up += travel;
            } else {
                // Held up behind its own line, a knight loses its run-up.
                self.units[index].run_up = 0.0;
            }
        }

        for intent in attacks {
            if intent.attacker >= self.units.len() || !self.units[intent.attacker].alive() {
                continue;
            }

            let attacker_pos: Vec2 = self.units[intent.attacker].pos;
            let kind: UnitKind = self.units[intent.attacker].kind;
            let faction: Faction = self.units[intent.attacker].faction;
            let stats: UnitStats = kind.stats();
            if self.units[intent.attacker].pending_attack.is_none() {
                let mut damage = stats.damage * (1.0 + self.research_level(faction, Research::Weapons) as f32 * 0.2);
                if kind == UnitKind::Dragon {
                    damage *= clan::dragon_power(self.research_level(faction, Research::Dragon));
                }
                let unit = &mut self.units[intent.attacker];
                // A knight that ran in charges a living foe; the tower only
                // takes its usual blow.
                unit.charging = kind == UnitKind::Knight
                    && unit.run_up >= CHARGE_RUN
                    && !matches!(intent.target, AttackTarget::Castle(_));
                unit.run_up = 0.0;
                if unit.charging {
                    damage *= CHARGE_DAMAGE;
                }
                unit.attack_cooldown = stats.cooldown;
                unit.attack_duration = character_sprites::attack_seconds(kind).min(stats.cooldown * 0.9);
                unit.attack_animation = unit.attack_duration;
                unit.pending_attack = Some(damage);
            }
            let unit = &mut self.units[intent.attacker];
            if unit.attack_animation > unit.attack_duration * (1.0 - character_sprites::hit_fraction(kind)) + 0.00001 {
                continue;
            }
            let damage = unit.pending_attack.take().expect("An attack was started above");
            let charging = std::mem::take(&mut unit.charging);

            if kind == UnitKind::Archer {
                // Heard as loud as the archer is close to the view.
                self.kick(attacker_pos.x, 0.0, 0.0, Some(Sfx::Arrow));
                // The same arc as the chief's: it leads a moving target and
                // can miss one that stops; see arrows.rs.
                self.launch_aimed_arrow(
                    attacker_pos + Vec2::new(faction.direction() * 10.0, -7.0),
                    faction,
                    intent.target,
                    damage,
                    Color::from_rgba8(247, 218, 122, 255),
                    ArrowLook::Troop,
                    width,
                );
                continue;
            }

            let end: Vec2 = match intent.target {
                AttackTarget::Unit(target_index) => {
                    if target_index >= self.units.len()
                        || !self.units[target_index].alive()
                        || self.units[target_index].faction == faction
                    {
                        continue;
                    }
                    let end: Vec2 = self.units[target_index].pos;
                    self.apply_damage(target_index, damage, 0.11);
                    if charging {
                        let x = self.units[target_index].pos.x + faction.direction() * CHARGE_PUSH;
                        self.units[target_index].pos.x = Self::within_towers(x, width);
                    }
                    end
                }
                AttackTarget::Hero(owner) => {
                    if owner == faction || !self.hero(owner).alive() {
                        continue;
                    }
                    let end: Vec2 = self.hero(owner).pos;
                    self.apply_hero_damage(owner, damage, 0.11);
                    if charging && !self.hero(owner).in_castle {
                        let x = Self::within_towers(end.x + faction.direction() * CHARGE_PUSH, width);
                        let hero = self.hero_mut(owner);
                        hero.pos.x = x;
                        hero.pos.y = Self::ground_at(x) - HERO_SIZE.y * 0.5;
                    }
                    end
                }
                AttackTarget::Castle(target_faction) => {
                    self.damage_castle(target_faction, damage);
                    // Estacas afiadas: the striker takes part of its blow back.
                    if self.skills(target_faction).spikes {
                        self.apply_damage(intent.attacker, damage * skills::SPIKES, 0.12);
                    }
                    Vec2::new(Self::castle_x(target_faction, width), attacker_pos.y)
                }
                AttackTarget::Spider(owner) => {
                    let Some(end) = self.spider_at(owner) else { continue };
                    self.damage_spider(owner, damage, 0.11);
                    end
                }
            };

            let effect_kind: AttackEffectKind = match kind {
                UnitKind::Archer => unreachable!("Arrows are launched separately"),
                UnitKind::Brute | UnitKind::Dragon => AttackEffectKind::HeavyImpact,
                UnitKind::Knight if charging => AttackEffectKind::HeavyImpact,
                UnitKind::Runner | UnitKind::Guard | UnitKind::Knight => AttackEffectKind::MeleeImpact,
            };
            let effect_life: f32 = match effect_kind {
                AttackEffectKind::HeavyImpact => 0.22,
                AttackEffectKind::MeleeImpact => 0.16,
                AttackEffectKind::ArrowImpact
                | AttackEffectKind::CannonImpact { .. }
                | AttackEffectKind::TowerImpact { .. }
                | AttackEffectKind::Lightning
                | AttackEffectKind::Meteor => unreachable!(),
            };
            // Each melee troop sounds its own blow, as loud as it is near the view.
            match kind {
                UnitKind::Brute => self.kick(end.x, 0.12, 0.035, Some(Sfx::Thud)),
                UnitKind::Dragon => self.kick(end.x, 0.16, 0.045, Some(Sfx::DragonBite)),
                UnitKind::Guard => self.kick(end.x, 0.0, 0.0, Some(Sfx::ShieldBash)),
                UnitKind::Runner => self.kick(end.x, 0.0, 0.0, Some(Sfx::Slash)),
                UnitKind::Knight if charging => self.kick(end.x, 0.14, 0.04, Some(Sfx::Lance)),
                UnitKind::Knight => self.kick(end.x, 0.0, 0.0, Some(Sfx::Lance)),
                UnitKind::Archer => unreachable!("Arrows are launched separately"),
            }
            let effect_color = kind.color(faction).lerp(Color::WHITE, 0.48);
            self.effects.push(AttackEffect {
                start: attacker_pos,
                end,
                life: effect_life,
                max_life: effect_life,
                color: effect_color,
                kind: effect_kind,
            });
        }
    }

    /// A chief that fell this step pays gold and XP to the army that brought
    /// it down; a stronger chief is worth more.
    fn collect_chiefs(&mut self) {
        for faction in [Faction::Player, Faction::Enemy] {
            let hero = self.hero(faction);
            if !hero.summoned || hero.in_castle || hero.health > 0.0 || hero.bounty_paid {
                continue;
            }
            let pos = hero.pos;
            let bounty = CHIEF_BOUNTY + CHIEF_BOUNTY_PER_LEVEL * self.sides[faction].growth.level as f32;
            self.hero_mut(faction).bounty_paid = true;
            let winner = faction.opposite();
            self.clan.experience[Self::faction_index(winner)] += bounty * 4.0;
            self.add_coins(winner, bounty);
            match winner {
                Faction::Player => {
                    self.clan.reputation += CHIEF_REPUTATION;
                    self.reward_kill(pos - Vec2::new(0.0, 24.0), bounty);
                    self.announce(format!("CHEFE INIMIGO DERROTADO! +{} OURO", bounty as u32));
                }
                Faction::Enemy => self.announce("SEU CHEFE CAIU. O INIMIGO GANHOU OURO E XP."),
            }
        }
    }

    fn collect_defeated_units(&mut self) -> (f32, f32) {
        let mut player_reward: f32 = 0.0;
        let mut enemy_reward: f32 = 0.0;

        let old_xp = self.clan.experience[0];
        self.collect_spiders();
        self.collect_chiefs();
        let mut kills = Vec::new();
        for unit in self.units.iter().filter(|unit: &&Unit| !unit.alive()) {
            let progress = ((unit.pos.x - 70.0) / (WORLD_WIDTH - 140.0)).clamp(0.0, 1.0);
            let advance = if unit.faction == Faction::Enemy {
                progress
            } else {
                1.0 - progress
            };
            let reward = unit.kind.stats().bounty * (1.0 + advance);
            let winner = Self::faction_index(unit.faction.opposite());
            self.clan.experience[winner] += reward * 4.0;
            match unit.faction {
                Faction::Enemy => {
                    player_reward += reward;
                    self.clan.reputation += 1;
                    kills.push((unit.pos, reward));
                }
                Faction::Player => enemy_reward += reward,
            }
        }
        for (threshold, label) in [
            (UnitKind::Archer.unlock_xp(), "ARQUEIROS LIBERADOS"),
            (HERO_UNLOCK_XP, "CHEFE DO CLA LIBERADO - TECLA 5"),
            (UnitKind::Knight.unlock_xp(), "CAVALEIROS JAVALI LIBERADOS - TECLA 6"),
            (UnitKind::Brute.unlock_xp(), "OGROS LIBERADOS"),
            (METEOR_UNLOCK_XP, "METEORO LIBERADO - TECLA E"),
            (UnitKind::Dragon.unlock_xp(), "DRAGOES LIBERADOS - TECLA 7"),
        ] {
            if old_xp < threshold && self.clan.experience[0] >= threshold {
                self.announce(label);
                self.play(Sfx::Unlock, 1.0);
            }
        }

        for (pos, reward) in kills {
            self.reward_kill(pos, reward);
        }
        self.add_coins(Faction::Player, player_reward);
        self.add_coins(Faction::Enemy, enemy_reward);
        self.bury_fallen();
        self.units.retain(Unit::alive);
        (player_reward, enemy_reward)
    }

    fn add_coins(&mut self, faction: Faction, amount: f32) {
        let coins: &mut f32 = &mut self.sides[faction].coins;
        *coins = (*coins + amount).min(MAX_COINS);
    }

    fn update_economy(&mut self, dt: f32) {
        self.add_coins(Faction::Player, (PASSIVE_COIN_RATE + self.skills(Faction::Player).income) * dt);
        self.add_coins(Faction::Enemy, PASSIVE_COIN_RATE * self.clan.difficulty.income() * dt);
    }

    fn update_effects(&mut self, dt: f32) {
        for effect in &mut self.effects {
            effect.life -= dt;
        }
        self.effects.retain(|effect: &AttackEffect| effect.life > 0.0);
    }

    /// One fixed step of a running battle.
    fn step_battle(&mut self, dt: f32) {
        if self.screen != ScreenState::Battle || self.state != BattleState::Playing || self.clan.paused {
            return;
        }
        if self.impact.hitstop > 0.0 {
            // A heavy hit holds the battle for a moment.
            self.impact.hitstop = (self.impact.hitstop - dt).max(0.0);
        } else {
            self.update_battle(dt, WORLD_WIDTH, WORLD_HEIGHT);
        }
        self.align_forest_units();
    }

    fn update_battle(&mut self, dt: f32, width: f32, height: f32) {
        if self.state != BattleState::Playing || self.clan.paused {
            return;
        }
        let active_arrows = self.arrows.len();
        let active_cannonballs = self.cannonballs.len();
        self.update_effects(dt);
        self.update_corpses(dt);
        self.update_clan(dt);
        for faction in [Faction::Player, Faction::Enemy] {
            self.update_hero_attack(faction, dt, width);
            self.update_hero_movement(faction, dt, width, height);
        }
        self.update_hero_regeneration(dt);
        self.update_economy(dt);
        self.update_tower_repairs(dt);
        self.update_tower_skills(dt, width);
        for side in self.sides.iter_mut() {
            side.lightning_cooldown = (side.lightning_cooldown - dt).max(0.0);
            side.meteor_cooldown = (side.meteor_cooldown - dt).max(0.0);
        }
        for side in self.sides.iter_mut() {
            side.hero.hit_flash = (side.hero.hit_flash - dt).max(0.0);
        }

        self.update_recruit_queue(Faction::Player, dt, width, height);
        self.update_recruit_queue(Faction::Enemy, dt, width, height);
        self.update_enemy_ai(dt, width);
        self.update_units(dt, width);
        self.update_spiders(dt);
        self.update_castle_attack(Faction::Player, dt, width);
        self.update_castle_attack(Faction::Enemy, dt, width);
        self.update_arrows(dt, width, active_arrows);
        self.update_cannonballs(dt, active_cannonballs);
        self.collect_defeated_units();

        if self.sides[Faction::Enemy].castle.health <= 0.0 {
            self.sides[Faction::Enemy].castle.health = 0.0;
            self.state = BattleState::Victory;
            self.finish_battle();
            self.start_finale(Faction::Enemy);
        } else if self.sides[Faction::Player].castle.health <= 0.0 {
            self.sides[Faction::Player].castle.health = 0.0;
            self.state = BattleState::Defeat;
            self.finish_battle();
            self.start_finale(Faction::Player);
        }
    }
}

impl Game for UnitesWar {
    type Action = Action;

    fn on_start(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        self.forest_sprites = Some(ForestSprites::load(ctx));
        self.runner_sprites = Some(RunnerSprites::load(ctx));
        self.army_sprites = Some(ArmySprites::load(ctx));
        self.death_sprites = Some(DeathSprites::load(ctx));
        self.weapon_sprites = Some(WeaponSprites::load(ctx));
        self.tower_sprites = Some(TowerSprites::load(ctx));
        self.arrow_sprites = Some(ArrowSprites::load(ctx));
        self.sound_bank = Some(SoundBank::load(ctx));
        self.jukebox = Some(Jukebox::load(ctx));
        self.spider_sprites = Some(SpiderSprites::load(ctx));
        self.ui_icons = Some(UiIcons::load(ctx));
        self.profile = Profile::load();
        self.clan.tower_kind = self.profile.last_tower;
        self.options = Options::load();
        self.selected_resolution = Self::closest_resolution(ctx.surface_width(), ctx.surface_height());
        ctx.input_mut().bind(Action::RecruitRunner, KeyCode::Digit1.into());
        ctx.input_mut().bind(Action::RecruitGuard, KeyCode::Digit2.into());
        ctx.input_mut().bind(Action::RecruitArcher, KeyCode::Digit3.into());
        ctx.input_mut().bind(Action::RecruitBrute, KeyCode::Digit4.into());
        ctx.input_mut().bind(Action::SummonHero, KeyCode::Digit5.into());
        ctx.input_mut().bind(Action::RecruitKnight, KeyCode::Digit6.into());
        ctx.input_mut().bind(Action::RecruitDragon, KeyCode::Digit7.into());
        ctx.input_mut().bind(Action::Lightning, KeyCode::KeyQ.into());
        ctx.input_mut().bind(Action::Confirm, KeyCode::Enter.into());
        ctx.input_mut().bind(Action::Confirm, KeyCode::NumpadEnter.into());
        ctx.input_mut().bind(Action::Restart, KeyCode::KeyR.into());
        ctx.input_mut().bind(Action::Exit, KeyCode::Escape.into());
        ctx.input_mut().bind(Action::Click, MouseButton::Left.into());
        ctx.input_mut().bind(Action::CameraRight, KeyCode::ArrowRight.into());
        ctx.input_mut().bind(Action::CameraRight, KeyCode::KeyD.into());
        ctx.input_mut().bind(Action::CameraLeft, KeyCode::ArrowLeft.into());
        ctx.input_mut().bind(Action::CameraLeft, KeyCode::KeyA.into());
        ctx.input_mut().bind(Action::Home, KeyCode::Home.into());
        ctx.input_mut().bind(Action::Pause, KeyCode::Space.into());
        ctx.input_mut().bind(Action::Meteor, KeyCode::KeyE.into());
        ctx.input_mut().bind(Action::Spider, KeyCode::KeyS.into());
        ctx.input_mut().bind(Action::Fury, KeyCode::KeyW.into());
        ctx.input_mut().bind(Action::TestRunner, KeyCode::F6.into());
        ctx.input_mut().bind(Action::TestMap, KeyCode::F7.into());
        ctx.input_mut().bind(Action::TestArmy, KeyCode::F8.into());
        // Any of the tests below can be fought on the night stage.
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        if std::env::args().any(|arg| arg == "--night") {
            self.clan.stage = Stage::ForestNight;
        }
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        if std::env::args().any(|arg| arg == "--test-cannons") {
            self.start_cannon_test();
        } else if std::env::args().any(|arg| arg == "--test-army") {
            self.start_army_test();
        } else if std::env::args().any(|arg| arg == "--test-mage") {
            self.clan.hero_kind = HeroKind::Mage;
            self.start_army_test();
        } else if std::env::args().any(|arg| arg == "--test-map") {
            self.start_map_test();
        } else if std::env::args().any(|arg| arg == "--test-runner") {
            self.start_runner_test();
        } else if std::env::args().any(|arg| arg == "--test-end") {
            self.start_end_test();
        } else if std::env::args().any(|arg| arg == "--test-finale") {
            self.start_finale_test();
        } else if std::env::args().any(|arg| arg == "--test-heroes") {
            self.open_stage_select();
        } else if std::env::args().any(|arg| arg == "--test-settings") {
            self.open_settings();
        } else if std::env::args().any(|arg| arg == "--test-spider") {
            self.start_spider_test();
        } else if std::env::args().any(|arg| arg == "--test-chiefs") {
            self.start_chiefs_test();
        }
        log::info!("Unites War: 1-4 recruit | 5 chief | arrows camera | Q/E spells | W fury | Space pause");
    }

    fn on_update(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        let width: f32 = ctx.surface_width() as f32;
        let height: f32 = ctx.surface_height() as f32;
        let dt: f32 = (ctx.delta_time() as f32).min(0.05);
        let track = self.track();
        if let Some(jukebox) = &mut self.jukebox {
            jukebox.play(ctx, track);
        }
        // Sounds the last update asked for.
        for (i, (sfx, volume, pitch)) in std::mem::take(&mut self.impact.sounds).into_iter().enumerate() {
            if let Some(bank) = self.sound_bank {
                // A slight pitch change keeps repeats from sounding identical,
                // without drawing from the battle's random numbers.
                let jitter = 0.94 + (self.impact.clock * 977.0 + i as f32 * 0.37).fract() * 0.12;
                ctx.play_sound_with(bank.id(sfx), volume, pitch * jitter);
            }
        }

        // A running battle ticks them in update_impact.
        if self.screen != ScreenState::Battle || self.clan.paused {
            self.tick_sound_gaps(dt);
        }

        if ctx.input().just_pressed(Action::TestArmy) {
            self.start_army_test();
            return;
        }
        if ctx.input().just_pressed(Action::TestMap) {
            self.start_map_test();
            return;
        }
        if ctx.input().just_pressed(Action::TestRunner) {
            self.start_runner_test();
            return;
        }

        if self.screen == ScreenState::Menu {
            if ctx.input().just_pressed(Action::Exit) {
                ctx.exit();
                return;
            }
            if ctx.input().just_pressed(Action::Confirm) {
                self.open_stage_select();
                return;
            }
            if ctx.input().just_pressed(Action::Click)
                && let Some(mouse) = ctx.input().mouse_position()
            {
                let (play_pos, play_size): (Vec2, Vec2) = Self::menu_button_rect(0, width, height);
                let (settings_pos, settings_size): (Vec2, Vec2) = Self::menu_button_rect(1, width, height);
                let (exit_pos, exit_size): (Vec2, Vec2) = Self::menu_button_rect(2, width, height);
                if Self::point_in_rect(mouse, play_pos, play_size) {
                    self.click();
                    self.open_stage_select();
                } else if Self::point_in_rect(mouse, settings_pos, settings_size) {
                    self.click();
                    self.open_settings();
                } else if Self::point_in_rect(mouse, exit_pos, exit_size) {
                    ctx.exit();
                }
            }
            return;
        }

        if self.screen == ScreenState::Settings {
            self.handle_settings_keys(ctx);
            if ctx.input().just_pressed(Action::Click)
                && let Some(mouse) = ctx.input().mouse_position()
            {
                self.handle_settings_click(mouse, width, height, ctx);
            }
            return;
        }

        if self.screen == ScreenState::StageSelect {
            self.update_stage_select(ctx, width, height);
            return;
        }

        if self.battle_menu_open() {
            self.handle_battle_menu(ctx, width, height);
            return;
        }
        if ctx.input().just_pressed(Action::Exit) {
            if self.clan.selected_spell.take().is_none() {
                if self.clan.panel_open {
                    self.clan.panel_open = false;
                } else if self.state == BattleState::Playing {
                    self.open_battle_menu();
                } else {
                    // The battle is over: Esc leaves its end screen.
                    self.screen = ScreenState::Menu;
                }
            }
            return;
        }
        if ctx.input().just_pressed(Action::Restart) {
            self.reset();
            return;
        }
        if ctx.input().just_pressed(Action::Pause) && self.state == BattleState::Playing {
            self.clan.paused = !self.clan.paused;
        }
        let mouse = ctx.input().mouse_position();
        let edge = mouse
            .filter(|_| self.options.edge_scroll)
            .map_or(0.0, |p| self.edge_pan(p, width, height));
        let pan = if ctx.input().is_down(Action::CameraRight) {
            1.0
        } else if ctx.input().is_down(Action::CameraLeft) {
            -1.0
        } else {
            edge
        };
        self.move_camera(pan * self.options.camera_speed.pixels_per_second() * dt, width, height);
        if ctx.input().just_pressed(Action::Home) {
            self.clan.camera = CAMERA_MIN;
        }
        if let Some(report) = &mut self.report
            && self.impact.finale <= 0.0
        {
            report.shown += dt;
        }
        if !self.clan.paused {
            self.update_impact(dt);
        }
        self.update_finale(dt, width, height);
        if ctx.input().just_pressed(Action::Click)
            && let Some(mouse) = mouse
        {
            self.handle_war_click(mouse, width, height);
        }
        if self.state != BattleState::Playing || self.clan.paused {
            return;
        }
        if ctx.input().just_pressed(Action::SummonHero) {
            self.command(Order::SummonHero);
        }
        for (action, kind) in [
            (Action::RecruitRunner, UnitKind::Runner),
            (Action::RecruitGuard, UnitKind::Guard),
            (Action::RecruitArcher, UnitKind::Archer),
            (Action::RecruitBrute, UnitKind::Brute),
            (Action::RecruitKnight, UnitKind::Knight),
            (Action::RecruitDragon, UnitKind::Dragon),
        ] {
            if ctx.input().just_pressed(action) {
                self.command(Order::Recruit(kind));
            }
        }
        if ctx.input().just_pressed(Action::Lightning) {
            self.select_spell(Spell::Lightning);
        }
        if ctx.input().just_pressed(Action::Meteor) {
            self.select_spell(Spell::Meteor);
        }
        if ctx.input().just_pressed(Action::Spider) {
            self.select_spell(Spell::Spider);
        }
        if ctx.input().just_pressed(Action::Fury) {
            self.command(Order::Fury);
        }
    }

    /// The battle advances in fixed steps, apart from the frame rate, so a
    /// host can run it the same way for both players.
    fn on_fixed_update(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        self.step_battle(ctx.fixed_delta() as f32);
    }

    fn on_render(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        let width: f32 = ctx.surface_width() as f32;
        let height: f32 = ctx.surface_height() as f32;
        // The camera persists between frames: only a battle shakes the world.
        let battle = self.screen == ScreenState::Battle;
        ctx.set_camera_2d(Layer::WORLD, battle.then(|| self.world_camera(width, height)));
        match self.screen {
            ScreenState::Menu => self.draw_war_menu(ctx, width, height),
            ScreenState::Settings => self.draw_settings(ctx, width, height),
            ScreenState::StageSelect => self.draw_war_stage_select(ctx, width, height),
            ScreenState::Battle => {
                self.draw_forest_world(ctx, width, height);
                self.draw_floaters(ctx, width, height);
                ctx.set_layer(Layer::UI);
                self.draw_war_hud(ctx, width, height);
                self.draw_coins(ctx, width, height);
                self.draw_end_overlay(ctx, width, height);
                if self.battle_menu_open() {
                    self.draw_battle_menu(ctx, width, height);
                }
            }
        }
        if self.options.show_fps {
            ctx.set_layer(Layer::UI);
            let s = Self::view_scale(width, height);
            let fps = format!("FPS {}", ctx.fps().round() as u32);
            let at = Vec2::new(8.0, 44.0) * s;
            Self::draw_text(ctx, &fps, at + Vec2::splat(s), 1.2 * s, Color::from_rgba8(0, 0, 0, 160));
            Self::draw_text(ctx, &fps, at, 1.2 * s, Color::from_rgba8(150, 240, 160, 255));
        }
    }
}

#[cfg(test)]
mod tests;

use redixel::prelude::{GameContext, MusicOptions, SoundId};

use crate::{
    common::BOSS_EVERY,
    enemy::{Enemy, WaveEvent},
    game::Action,
    weapon::WeaponType,
    world::{Cue, World},
};

macro_rules! clip {
    ($name:literal) => {
        include_bytes!(concat!("../assets/audio/", $name, ".ogg"))
    };
}

/// How long one track takes to give way to the next, in seconds.
const CROSSFADE: f32 = 0.8;

/// How long a layer takes to rise or fall to where the fight puts it, in
/// seconds, and how far off it may be before it is moved.
const LAYER_FADE: f32 = 1.5;
const LAYER_SLACK: f32 = 0.05;

/// How loud the music stays while the game holds its breath, such as before a
/// void card turns over, and how quickly it gets there and back, in seconds.
const HUSH: f32 = 0.15;
const HUSH_FADE: f32 = 0.3;

/// How close enemies must be to the ship to make the music tense, and how many
/// of them make it as tense as it gets.
const THREAT_REACH: f32 = 380.0;
const THREAT_FULL: f32 = 8.0;

/// How intense the music stays while a boss is about, and while it is in its
/// last phase.
const BOSS_FLOOR: f32 = 0.5;
const FURY_FLOOR: f32 = 0.85;

/// How long the intensity takes to come most of the way to where the fight
/// puts it, rising and falling, in seconds.
const RISE: f32 = 0.5;
const FALL: f32 = 3.0;

/// Background music. Beyond known space the fights have tracks of their own, and
/// so do the stars between one sector and the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Title,
    BattleA,
    BattleB,
    Boss,
    BeyondA,
    BeyondB,
    BeyondBoss,
    Map,
}

impl Track {
    /// The music for what `world` is up to.
    pub fn of(world: &World) -> Self {
        let beyond: bool = world.voyage.is_some();
        let first: bool = (world.wave.saturating_sub(1) / BOSS_EVERY).is_multiple_of(2);
        match (world.event, first) {
            (WaveEvent::Boss, _) if beyond => Track::BeyondBoss,
            (WaveEvent::Boss, _) => Track::Boss,
            (_, true) if beyond => Track::BeyondA,
            (_, false) if beyond => Track::BeyondB,
            (_, true) => Track::BattleA,
            (_, false) => Track::BattleB,
        }
    }

    /// How loud each of its layers is when the fight is as intense as
    /// `intensity`, from 0 to 1: the base always, a battle's drums and then its
    /// tension coming in as it heats up, and a boss's fury near the end.
    fn gains(self, intensity: f32) -> Vec<f32> {
        let ramp = |from: f32, to: f32| -> f32 { ((intensity - from) / (to - from)).clamp(0.0, 1.0) };
        match self {
            Track::Title | Track::Map => vec![1.0],
            Track::BattleA | Track::BattleB | Track::BeyondA | Track::BeyondB => {
                vec![1.0, ramp(0.2, 0.5), ramp(0.55, 0.85)]
            }
            Track::Boss | Track::BeyondBoss => vec![1.0, if intensity > 0.8 { 1.0 } else { 0.0 }],
        }
    }
}

/// The layers of each [`Track`], all of a track as long as each other, its
/// base first.
const TRACKS: [&[&[u8]]; 8] = [
    &[clip!("music_title")],
    &[
        clip!("music_battle_a_base"),
        clip!("music_battle_a_drums"),
        clip!("music_battle_a_tension"),
    ],
    &[
        clip!("music_battle_b_base"),
        clip!("music_battle_b_drums"),
        clip!("music_battle_b_tension"),
    ],
    &[clip!("music_boss_base"), clip!("music_boss_fury")],
    &[
        clip!("music_beyond_a_base"),
        clip!("music_beyond_a_drums"),
        clip!("music_beyond_a_tension"),
    ],
    &[
        clip!("music_beyond_b_base"),
        clip!("music_beyond_b_drums"),
        clip!("music_beyond_b_tension"),
    ],
    &[clip!("music_beyond_boss_base"), clip!("music_beyond_boss_fury")],
    &[clip!("music_map")],
];

/// How intense the fight is for the ship of `me`, from 0 to 1: how many enemies
/// are close, a boss or an elite counting for more, and how battered the ship is.
/// A boss keeps it up, higher still in its last phase, and nothing is intense
/// while a wave is being cleared.
pub fn intensity(world: &World, me: usize) -> f32 {
    let Some(ship) = world.players.get(me) else { return 0.0 };
    if world.clear_time() > 0.0 {
        return 0.0;
    }
    let near = |e: &&Enemy| -> bool { !e.illusion && (e.pos - ship.pos).length() < THREAT_REACH };
    let weight = |e: &Enemy| -> f32 {
        match e.kind {
            kind if kind.is_boss() => 3.0,
            kind if kind.is_rooted() => 0.5,
            _ if e.elite => 2.0,
            _ => 1.0,
        }
    };
    let threat: f32 = (world.enemies.iter().filter(near).map(weight).sum::<f32>() / THREAT_FULL).min(1.0);
    let danger: f32 = if ship.alive() {
        1.0 - (ship.health / ship.loadout.max_health()).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let floor: f32 = world
        .enemies
        .iter()
        .filter(|e: &&Enemy| e.kind.is_boss() && !e.illusion)
        .map(|e: &Enemy| {
            if e.phase >= e.kind.phases() {
                FURY_FLOOR
            } else {
                BOSS_FLOOR
            }
        })
        .fold(0.0, f32::max);
    (threat * 0.75 + danger * 0.5).min(1.0).max(floor)
}

/// Which layers to move from how loud they were set, `set`, to how loud they are
/// `wanted`, each with its new volume and how long it takes to get there: every
/// one, quickly, when the music was just hushed or let out again; otherwise
/// those that are off by more than a little, or due to be fully in or out.
fn moves(set: &[f32], wanted: &[f32], turned: bool) -> Vec<(usize, f32, f32)> {
    let fade: f32 = if turned { HUSH_FADE } else { LAYER_FADE };
    set.iter()
        .zip(wanted)
        .enumerate()
        .filter(|&(_, (was, now)): &(usize, (&f32, &f32))| {
            turned || (was - now).abs() > LAYER_SLACK || (was != now && (*now == 0.0 || *now == 1.0))
        })
        .map(|(layer, (_, now)): (usize, (&f32, &f32))| (layer, *now, fade))
        .collect()
}

/// `current` moved `dt` seconds of the way towards `target`, quickly up and
/// slowly down, so the music swells with a fight and lingers after it.
fn ease(current: f32, target: f32, dt: f32) -> f32 {
    let pace: f32 = if target > current { RISE } else { FALL };
    current + (target - current) * (1.0 - (-dt / pace).exp())
}

/// A sound effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Pulse,
    Hammer,
    Needle,
    Scatter,
    Flare,
    Missile,
    Rail,
    Plasma,
    Ion,
    Charged,
    Ready,
    Swap,
    EnemyShot,
    Snipe,
    Boost,
    Guard,
    Warp,
    Hit,
    Kill,
    Hurt,
    Block,
    Explosion,
    BossDeath,
    Portal,
    Pickup,
    Heal,
    Upgrade,
    Move,
    Select,
    Warning,
    Clear,
    Victory,
    GameOver,
    Deal,
    Flip,
    Reveal,
    Crash,
    DiscThrow,
    DiscHop,
    DiscCatch,
    Phalanx,
    DomeUp,
    ParrySmall,
    ParryBig,
    DomeDown,
    Rivet,
    RivetStick,
    Magnet,
    Lash,
    Hook,
    Suck,
    Gulp,
    EchoShot,
    FieldOn,
    FieldOff,
    Tick,
    DebtDue,
}

const EFFECTS: [&[u8]; 57] = [
    clip!("pulse"),
    clip!("hammer"),
    clip!("needle"),
    clip!("scatter"),
    clip!("flare"),
    clip!("missile"),
    clip!("rail"),
    clip!("plasma"),
    clip!("ion"),
    clip!("charged"),
    clip!("ready"),
    clip!("swap"),
    clip!("enemy_shot"),
    clip!("snipe"),
    clip!("boost"),
    clip!("guard"),
    clip!("warp"),
    clip!("hit"),
    clip!("kill"),
    clip!("hurt"),
    clip!("block"),
    clip!("explosion"),
    clip!("boss_death"),
    clip!("portal"),
    clip!("pickup"),
    clip!("heal"),
    clip!("upgrade"),
    clip!("move"),
    clip!("select"),
    clip!("warning"),
    clip!("clear"),
    clip!("victory"),
    clip!("game_over"),
    clip!("deal"),
    clip!("flip"),
    clip!("reveal"),
    clip!("crash"),
    clip!("sentinel_disc_throw"),
    clip!("sentinel_disc_hop"),
    clip!("sentinel_disc_catch"),
    clip!("sentinel_phalanx"),
    clip!("sentinel_dome_up"),
    clip!("sentinel_parry_small"),
    clip!("sentinel_parry_big"),
    clip!("sentinel_dome_down"),
    clip!("engineer_rivet"),
    clip!("engineer_rivet_stick"),
    clip!("engineer_magnet"),
    clip!("lamprey_lash"),
    clip!("lamprey_hook"),
    clip!("lamprey_suck"),
    clip!("lamprey_gulp"),
    clip!("chrono_shot"),
    clip!("chrono_field_on"),
    clip!("chrono_field_off"),
    clip!("chrono_tick"),
    clip!("chrono_debt_due"),
];

/// Everything the game sounds like: the effects, the layers of each track, the
/// track playing, how intense the music is, and how loud its layers were set.
pub struct Audio {
    effects:   Vec<SoundId>,
    tracks:    Vec<Vec<SoundId>>,
    playing:   Option<Track>,
    intensity: f32,
    layers:    Vec<f32>,
    hushed:    bool,
}

impl Audio {
    pub fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        Self {
            effects:   EFFECTS.map(|ogg: &[u8]| ctx.load_sound(ogg)).into(),
            tracks:    TRACKS
                .map(|layers: &[&[u8]]| layers.iter().map(|ogg: &&[u8]| ctx.load_sound(ogg)).collect())
                .into(),
            playing:   None,
            intensity: 0.0,
            layers:    Vec::new(),
            hushed:    false,
        }
    }

    /// Switches to `track`, or to silence, unless that is already so, and
    /// brings its layers `dt` seconds closer to how loud a fight as intense as
    /// `target` wants them, all of them low while `hushed`, without stopping.
    pub fn play_track(
        &mut self,
        ctx: &mut dyn GameContext<Action>,
        track: Option<Track>,
        (target, hushed): (f32, bool),
        dt: f32,
    ) {
        self.intensity = ease(self.intensity, target, dt);
        let quiet: f32 = if hushed { HUSH } else { 1.0 };
        let gains: Vec<f32> = track.map_or_else(Vec::new, |t: Track| {
            t.gains(self.intensity).into_iter().map(|g: f32| g * quiet).collect()
        });
        let turned: bool = std::mem::replace(&mut self.hushed, hushed) != hushed;
        if self.playing != track {
            self.playing = track;
            match track {
                Some(track) => {
                    let layers: Vec<(SoundId, f32)> = self.tracks[track as usize]
                        .iter()
                        .copied()
                        .zip(gains.iter().copied())
                        .collect();
                    ctx.play_music_layers(
                        &layers,
                        MusicOptions {
                            volume:            0.7,
                            fade_in:           CROSSFADE,
                            fade_out_previous: CROSSFADE,
                            looped:            true,
                        },
                    );
                }
                None => ctx.stop_music_fade(CROSSFADE),
            }
            self.layers = gains;
            return;
        }
        for (layer, volume, fade) in moves(&self.layers, &gains, turned) {
            ctx.set_music_layer_volume(layer, volume, fade);
            self.layers[layer] = volume;
        }
    }

    pub fn play(&self, ctx: &mut dyn GameContext<Action>, effect: Sfx, volume: f32, pitch: f32) {
        ctx.play_sound_with(self.effects[effect as usize], volume, pitch);
    }

    /// Plays what happened in the world, each time pitched a little differently
    /// by `variety`, from 0 to 1.
    pub fn play_cue(&self, ctx: &mut dyn GameContext<Action>, cue: Cue, variety: f32) {
        let (effect, volume): (Sfx, f32) = match cue {
            Cue::Shoot(WeaponType::Pulse) => (Sfx::Pulse, 0.35),
            Cue::Shoot(WeaponType::Hammer) => (Sfx::Hammer, 0.55),
            Cue::Shoot(WeaponType::Needle) => (Sfx::Needle, 0.25),
            Cue::Shoot(WeaponType::Scatter) => (Sfx::Scatter, 0.55),
            Cue::Shoot(WeaponType::Flare) => (Sfx::Flare, 0.18),
            Cue::Shoot(WeaponType::Missiles) => (Sfx::Missile, 0.45),
            Cue::Shoot(WeaponType::Railgun) => (Sfx::Rail, 0.55),
            Cue::Shoot(WeaponType::Plasma) => (Sfx::Plasma, 0.45),
            Cue::Shoot(WeaponType::Ion) => (Sfx::Ion, 0.35),
            Cue::Shoot(WeaponType::Disc) => (Sfx::DiscThrow, 0.4),
            Cue::Shoot(WeaponType::Rivet) => (Sfx::Rivet, 0.3),
            Cue::Shoot(WeaponType::Tongue) => (Sfx::Lash, 0.4),
            Cue::Shoot(WeaponType::Echo) => (Sfx::EchoShot, 0.3),
            Cue::ChargedShot => (Sfx::Charged, 0.8),
            Cue::ChargeReady => (Sfx::Ready, 0.6),
            Cue::Swap => (Sfx::Swap, 0.5),
            Cue::EnemyShoot => (Sfx::EnemyShot, 0.2),
            Cue::Snipe => (Sfx::Snipe, 0.5),
            Cue::Boost => (Sfx::Boost, 0.4),
            Cue::Guard => (Sfx::Guard, 0.5),
            Cue::Warp => (Sfx::Warp, 0.5),
            Cue::Hit => (Sfx::Hit, 0.3),
            Cue::Kill => (Sfx::Kill, 0.45),
            Cue::Hurt => (Sfx::Hurt, 0.8),
            Cue::Blocked => (Sfx::Block, 0.5),
            Cue::Explosion => (Sfx::Explosion, 0.65),
            Cue::BossDeath => (Sfx::BossDeath, 1.0),
            Cue::BossBreak => (Sfx::BossDeath, 0.5),
            Cue::Crash => (Sfx::Crash, 0.9),
            Cue::Portal => (Sfx::Portal, 0.2),
            Cue::Pickup => (Sfx::Pickup, 0.6),
            Cue::Heal => (Sfx::Heal, 0.6),
            Cue::Warning => (Sfx::Warning, 0.5),
            Cue::DiscHop => (Sfx::DiscHop, 0.3),
            Cue::DiscCatch => (Sfx::DiscCatch, 0.45),
            Cue::Phalanx => (Sfx::Phalanx, 0.8),
            Cue::DomeUp => (Sfx::DomeUp, 0.6),
            Cue::ParrySmall => (Sfx::ParrySmall, 0.3),
            Cue::ParryBig => (Sfx::ParryBig, 0.7),
            Cue::DomeDown => (Sfx::DomeDown, 0.6),
            Cue::RivetStick => (Sfx::RivetStick, 0.2),
            Cue::Magnet => (Sfx::Magnet, 0.8),
            Cue::Hook => (Sfx::Hook, 0.7),
            Cue::Suck => (Sfx::Suck, 0.7),
            Cue::Gulp => (Sfx::Gulp, 0.7),
            Cue::FieldOn => (Sfx::FieldOn, 0.6),
            Cue::FieldOff => (Sfx::FieldOff, 0.6),
            Cue::Tick => (Sfx::Tick, 0.5),
            Cue::DebtDue => (Sfx::DebtDue, 0.8),
        };
        self.play(ctx, effect, volume, 0.94 + 0.12 * variety);
    }
}

#[cfg(test)]
mod tests {
    use redixel::prelude::Vec2;

    use super::*;
    use crate::{
        enemy::EnemyKind,
        world::{
            Player,
            tests::{add_enemy, empty_world},
        },
    };

    fn with(kinds: &[EnemyKind], away: f32) -> World {
        let mut world: World = empty_world();
        let at: Vec2 = world.players[0].pos + Vec2::X * away;
        for (i, kind) in kinds.iter().enumerate() {
            add_enemy(&mut world, *kind, at + Vec2::Y * (i as f32 * 4.0));
        }
        world.enemies.retain(|e: &Enemy| kinds.contains(&e.kind));
        world
    }

    #[test]
    fn an_empty_arena_is_calm_and_a_crowd_at_the_ship_is_as_tense_as_it_gets() {
        assert_eq!(intensity(&empty_world(), 0), 0.0);
        let crowd: World = with(&[EnemyKind::Skitter; 12], 60.0);
        assert!(intensity(&crowd, 0) >= 0.75);
        let far: World = with(&[EnemyKind::Skitter; 12], THREAT_REACH + 200.0);
        assert_eq!(intensity(&far, 0), 0.0);
    }

    #[test]
    fn beyond_known_space_nothing_sounds_as_it_did_and_every_track_has_its_layers() {
        let tracks = |mut world: World| -> Vec<Track> {
            let mut heard: Vec<Track> = Vec::new();
            for (wave, event) in [(2, WaveEvent::None), (7, WaveEvent::None), (5, WaveEvent::Boss)] {
                (world.wave, world.event) = (wave, event);
                heard.push(Track::of(&world));
            }
            heard
        };
        let known: Vec<Track> = tracks(empty_world());
        let beyond: Vec<Track> = tracks(World::beyond(1, crate::ship::Ship::Vanguard));
        assert_eq!(known, vec![Track::BattleA, Track::BattleB, Track::Boss]);
        assert_eq!(beyond, vec![Track::BeyondA, Track::BeyondB, Track::BeyondBoss]);
        for track in known.into_iter().chain(beyond).chain([Track::Title, Track::Map]) {
            assert_eq!(track.gains(1.0).len(), TRACKS[track as usize].len(), "{track:?}");
        }
    }

    #[test]
    fn a_battered_ship_raises_it() {
        let mut world: World = empty_world();
        let player: &mut Player = &mut world.players[0];
        player.health = player.loadout.max_health() * 0.2;
        assert!(intensity(&world, 0) > 0.35);
    }

    #[test]
    fn a_boss_keeps_it_up_and_its_last_phase_brings_the_fury() {
        let mut world: World = with(&[EnemyKind::Overlord], THREAT_REACH * 3.0);
        assert_eq!(intensity(&world, 0), BOSS_FLOOR);
        assert_eq!(Track::Boss.gains(intensity(&world, 0))[1], 0.0);
        let boss: &mut Enemy = world
            .enemies
            .iter_mut()
            .find(|e: &&mut Enemy| e.kind.is_boss())
            .unwrap();
        boss.phase = boss.kind.phases();
        assert_eq!(intensity(&world, 0), FURY_FLOOR);
        assert_eq!(Track::Boss.gains(intensity(&world, 0))[1], 1.0);
    }

    #[test]
    fn nothing_is_intense_while_a_wave_is_cleared() {
        let mut world: World = with(&[EnemyKind::Skitter; 12], 60.0);
        world.clear_timer = 1.0;
        assert_eq!(intensity(&world, 0), 0.0);
    }

    #[test]
    fn each_ship_of_a_crew_hears_its_own_fight() {
        let mut world: World = World::crew(1, &[crate::ship::Ship::Vanguard, crate::ship::Ship::Phantom], 1);
        world.enemies.clear();
        world.players[1].pos = world.players[0].pos + Vec2::X * 2000.0;
        let near: Vec2 = world.players[0].pos;
        for i in 0..12 {
            add_enemy(&mut world, EnemyKind::Skitter, near + Vec2::Y * i as f32);
        }
        world.clear_timer = 0.0;
        assert!(intensity(&world, 0) > 0.7);
        assert_eq!(intensity(&world, 1), 0.0);
    }

    #[test]
    fn it_swells_quickly_and_dies_down_slowly() {
        let up: f32 = ease(0.0, 1.0, 0.5);
        let down: f32 = 1.0 - ease(1.0, 0.0, 0.5);
        assert!(up > 0.6 && down < 0.2, "{up} {down}");
        assert!((ease(0.3, 0.3, 1.0) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn hushing_moves_every_layer_quickly_and_small_changes_wait() {
        let all: Vec<(usize, f32, f32)> = moves(&[1.0, 0.5, 0.0], &[HUSH, 0.5 * HUSH, 0.0], true);
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|&(_, _, fade): &(usize, f32, f32)| fade == HUSH_FADE));

        assert!(moves(&[1.0, 0.5, 0.0], &[1.0, 0.53, 0.0], false).is_empty());
        assert_eq!(moves(&[1.0, 0.5, 0.0], &[1.0, 0.6, 0.0], false), vec![(1, 0.6, LAYER_FADE)]);
        assert_eq!(moves(&[1.0, 0.98, 0.0], &[1.0, 1.0, 0.02], false), vec![(1, 1.0, LAYER_FADE)]);
    }

    #[test]
    fn no_layer_ever_quietens_as_the_fight_heats_up() {
        for track in [Track::Title, Track::BattleA, Track::BattleB, Track::Boss] {
            let mut last: Vec<f32> = track.gains(0.0);
            assert_eq!(last.len(), TRACKS[track as usize].len());
            assert_eq!(last[0], 1.0);
            for step in 1..=100 {
                let now: Vec<f32> = track.gains(step as f32 / 100.0);
                assert!(now.iter().zip(&last).all(|(a, b): (&f32, &f32)| a >= b), "{track:?}");
                last = now;
            }
        }
        assert_eq!(Track::BattleA.gains(0.1), vec![1.0, 0.0, 0.0]);
        assert_eq!(Track::BattleA.gains(1.0), vec![1.0, 1.0, 1.0]);
    }
}

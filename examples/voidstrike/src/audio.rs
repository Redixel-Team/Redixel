use redixel::prelude::{GameContext, MusicOptions, SoundId};

use crate::{game::Action, weapon::WeaponType, world::Cue};

macro_rules! clip {
    ($name:literal) => {
        include_bytes!(concat!("../assets/audio/", $name, ".ogg"))
    };
}

/// How long one track takes to give way to the next, in seconds.
const CROSSFADE: f32 = 0.8;

/// Background music.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Title,
    BattleA,
    BattleB,
    Boss,
}

const TRACKS: [&[u8]; 4] = [
    clip!("music_title"),
    clip!("music_battle_a"),
    clip!("music_battle_b"),
    clip!("music_boss"),
];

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
}

const EFFECTS: [&[u8]; 37] = [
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
];

/// Everything the game sounds like.
pub struct Audio {
    effects: Vec<SoundId>,
    tracks:  Vec<SoundId>,
    playing: Option<Track>,
}

impl Audio {
    pub fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        Self {
            effects: EFFECTS.map(|ogg: &[u8]| ctx.load_sound(ogg)).into(),
            tracks:  TRACKS.map(|ogg: &[u8]| ctx.load_sound(ogg)).into(),
            playing: None,
        }
    }

    /// Switches to `track`, or to silence, unless that is already so.
    pub fn play_track(&mut self, ctx: &mut dyn GameContext<Action>, track: Option<Track>) {
        if self.playing == track {
            return;
        }

        self.playing = track;
        match track {
            Some(track) => ctx.play_music_with(
                self.tracks[track as usize],
                MusicOptions {
                    volume:            0.7,
                    fade_in:           CROSSFADE,
                    fade_out_previous: CROSSFADE,
                    looped:            true,
                },
            ),
            None => ctx.stop_music_fade(CROSSFADE),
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
        };
        self.play(ctx, effect, volume, 0.94 + 0.12 * variety);
    }
}

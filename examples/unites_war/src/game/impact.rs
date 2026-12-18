//! Game feel: screen shake, short hit pauses, damage numbers, coins flying to
//! the gold counter, the slow-motion fall of a tower, and sound effects.
//!
//! The simulation only reports what happened (`kick`, `float_number`,
//! `play`); this module turns it into feedback. Nothing here changes the
//! outcome of a battle.

use super::*;

/// Screen shake at full trauma, in world pixels. Trauma squared drives it, so
/// small kicks barely move the view.
const SHAKE_PIXELS: f32 = 9.0;
/// Trauma lost per second.
const SHAKE_DECAY: f32 = 1.9;
/// Kicks farther than this beyond the edge of the view are not felt.
const SHAKE_FALLOFF: f32 = 360.0;
/// The world width a battle shows at the base resolution.
const VIEW_WIDTH: f32 = HUD_BASE_WIDTH;
/// Two hit pauses closer than this would read as stutter.
const HITSTOP_GAP: f32 = 0.3;
/// Real seconds of slow motion after a tower falls, before the end screen.
pub(super) const FINALE_SECONDS: f32 = 2.2;
const FINALE_TIME_SCALE: f32 = 0.3;
const FLOATER_SECONDS: f32 = 0.9;
const COIN_SECONDS: f32 = 0.7;
/// Coins per kill flying to the counter.
const COINS_PER_KILL: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sfx {
    Explosion,
    Thud,
    Zap,
    LevelUp,
    Unlock,
    Coin,
    TowerFall,
    Arrow,
    Fireball,
    SpiderHiss,
    Bite,
    /// The raider's blade.
    Slash,
    /// The guard's shield bash.
    ShieldBash,
    /// A light tick for buttons, tabs and cards.
    Click,
    /// A goblin's last cry: raiders, guards, archers and the chiefs, each
    /// at its own pitch.
    Death,
    /// The ogre's dying groan.
    OgreDeath,
    /// The boar knight's lance, with the boar grunting under it.
    Lance,
    /// The boar knight's fall: the goblin's yelp and the boar's squeal.
    KnightDeath,
    /// The dragon's claws tearing through, with a snarl.
    DragonBite,
    /// The dragon's dying roar.
    DragonDeath,
}

impl Sfx {
    const ALL: [Self; 20] = [
        Self::Explosion,
        Self::Thud,
        Self::Zap,
        Self::LevelUp,
        Self::Unlock,
        Self::Coin,
        Self::TowerFall,
        Self::Arrow,
        Self::Fireball,
        Self::SpiderHiss,
        Self::Bite,
        Self::Slash,
        Self::ShieldBash,
        Self::Click,
        Self::Death,
        Self::OgreDeath,
        Self::Lance,
        Self::KnightDeath,
        Self::DragonBite,
        Self::DragonDeath,
    ];

    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Explosion => include_bytes!("../../assets/audio/explosao.wav"),
            Self::Thud => include_bytes!("../../assets/audio/golpe.wav"),
            Self::Zap => include_bytes!("../../assets/audio/raio.wav"),
            Self::LevelUp => include_bytes!("../../assets/audio/nivel.wav"),
            Self::Unlock => include_bytes!("../../assets/audio/desbloqueio.wav"),
            Self::Coin => include_bytes!("../../assets/audio/moeda.wav"),
            Self::TowerFall => include_bytes!("../../assets/audio/torre.wav"),
            Self::Arrow => include_bytes!("../../assets/audio/flecha.wav"),
            Self::Fireball => include_bytes!("../../assets/audio/bola_de_fogo.wav"),
            Self::SpiderHiss => include_bytes!("../../assets/audio/aranha.wav"),
            Self::Bite => include_bytes!("../../assets/audio/mordida.wav"),
            Self::Slash => include_bytes!("../../assets/audio/corte.wav"),
            Self::ShieldBash => include_bytes!("../../assets/audio/escudo.wav"),
            Self::Click => include_bytes!("../../assets/audio/clique.wav"),
            Self::Death => include_bytes!("../../assets/audio/morte_goblin.wav"),
            Self::OgreDeath => include_bytes!("../../assets/audio/morte_ogro.wav"),
            Self::Lance => include_bytes!("../../assets/audio/lanca.wav"),
            Self::KnightDeath => include_bytes!("../../assets/audio/morte_cavaleiro.wav"),
            Self::DragonBite => include_bytes!("../../assets/audio/mordida_dragao.wav"),
            Self::DragonDeath => include_bytes!("../../assets/audio/morte_dragao.wav"),
        }
    }

    fn volume(self) -> f32 {
        match self {
            Self::Explosion => 0.42,
            Self::Thud => 0.4,
            Self::Zap => 0.45,
            Self::LevelUp | Self::Unlock => 0.55,
            Self::Coin => 0.32,
            Self::TowerFall => 0.75,
            Self::Arrow => 0.3,
            Self::Fireball => 0.45,
            Self::SpiderHiss => 0.6,
            Self::Bite => 0.42,
            // Troops strike often: they sit under the heavier sounds.
            Self::Slash => 0.28,
            Self::ShieldBash => 0.34,
            Self::Click => 0.5,
            Self::Death => 0.34,
            Self::OgreDeath => 0.5,
            Self::Lance => 0.4,
            Self::KnightDeath => 0.42,
            Self::DragonBite => 0.5,
            Self::DragonDeath => 0.62,
        }
    }

    /// The same sound does not start again sooner than this.
    fn gap(self) -> f32 {
        match self {
            Self::Explosion => 0.12,
            Self::Thud => 0.09,
            Self::Coin => 0.07,
            // Volleys of archers would otherwise stack into noise.
            Self::Arrow => 0.06,
            Self::Bite => 0.1,
            // A melee line would otherwise clatter into noise.
            Self::Slash => 0.06,
            Self::ShieldBash => 0.08,
            // Fast clicking still ticks once per press.
            Self::Click => 0.03,
            // A line falling at once cries a few times, not as one shriek.
            Self::Death => 0.07,
            Self::OgreDeath => 0.2,
            Self::Lance => 0.08,
            Self::KnightDeath => 0.15,
            Self::DragonBite => 0.12,
            _ => 0.25,
        }
    }
}

/// Songs made with Suno, by `Track`: "Sunlit Path" for the menus, "March of
/// the Sun" for the battles by day and "Contained Tension" for the night.
const MUSIC: [&[u8]; 3] = [
    include_bytes!("../../assets/audio/sunlit_path.ogg"),
    include_bytes!("../../assets/audio/march_of_the_sun.ogg"),
    include_bytes!("../../assets/audio/contained_tension.ogg"),
];
/// Kept under the battle's sounds, which carry what is happening.
const MUSIC_VOLUME: f32 = 0.45;
/// How long the music fades in when the game starts.
const FIRST_FADE_IN: f32 = 3.0;
/// How long one track takes to give way to the other.
const CROSSFADE: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Track {
    /// On the title menu and the stage select, before any battle.
    Menu,
    /// While a battle by day lasts.
    Day,
    /// Only while a battle on the night stage lasts.
    Night,
}

impl Track {
    /// What plays on `screen` when `stage` is chosen. Choosing the night
    /// stage does not change the music until its battle starts. Settings
    /// are not a screen of their own here: pass the one they came from.
    pub(super) fn for_screen(screen: ScreenState, stage: Stage) -> Self {
        match (screen, stage) {
            (ScreenState::Battle, Stage::ForestNight) => Self::Night,
            (ScreenState::Battle, _) => Self::Day,
            _ => Self::Menu,
        }
    }
}

/// The background music: every track, and the one playing. A track loops
/// for as long as it is wanted, and switching crossfades without a gap.
#[derive(Clone, Copy)]
pub(super) struct Jukebox {
    tracks:  [SoundId; 3],
    playing: Option<Track>,
}

impl Jukebox {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        Self {
            tracks:  MUSIC.map(|bytes| ctx.load_sound(bytes)),
            playing: None,
        }
    }

    /// Starts `track` unless it is already playing.
    pub(super) fn play(&mut self, ctx: &mut dyn GameContext<Action>, track: Track) {
        if self.playing == Some(track) {
            return;
        }
        let first = self.playing.is_none();
        ctx.play_music_with(
            self.tracks[track as usize],
            MusicOptions {
                volume:            MUSIC_VOLUME,
                fade_in:           if first { FIRST_FADE_IN } else { CROSSFADE },
                fade_out_previous: if first { 0.0 } else { CROSSFADE },
                looped:            true,
            },
        );
        self.playing = Some(track);
    }
}

#[derive(Clone, Copy)]
pub(super) struct SoundBank([SoundId; Sfx::ALL.len()]);

impl SoundBank {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        Self(Sfx::ALL.map(|sfx| ctx.load_sound(sfx.bytes())))
    }

    pub(super) fn id(&self, sfx: Sfx) -> SoundId {
        self.0[sfx as usize]
    }
}

/// Rising text over the battlefield: damage dealt, gold earned.
struct Floater {
    pos:   Vec2,
    text:  String,
    color: Color,
    delay: f32,
    age:   f32,
}

/// A coin from a kill on its way to the gold counter.
struct Coin {
    from:  Vec2,
    delay: f32,
    age:   f32,
}

/// Feedback that must wait for its effect to land, like a falling meteor.
struct Kick {
    delay: f32,
    x:     f32,
    shake: f32,
    pause: f32,
    sound: Option<Sfx>,
}

#[derive(Default)]
pub(super) struct Impact {
    pub(super) trauma:  f32,
    /// Seconds the battle stays frozen on a heavy hit.
    pub(super) hitstop: f32,
    since_hitstop:      f32,
    /// Real seconds of the tower's fall left; the end screen waits for it.
    pub(super) finale:  f32,
    finale_x:           f32,
    collapse_timer:     f32,
    pub(super) clock:   f32,
    floaters:           Vec<Floater>,
    coins:              Vec<Coin>,
    gold_pulse:         f32,
    kicks:              Vec<Kick>,
    /// Sounds to start this frame, with their volume and pitch.
    pub(super) sounds:  Vec<(Sfx, f32, f32)>,
    sound_gaps:         [f32; Sfx::ALL.len()],
}

impl UnitesWar {
    /// The music for what is on screen: the menus have their calm track and
    /// each stage's battle its own. The settings keep the music of the
    /// screen they were opened from.
    pub(super) fn track(&self) -> Track {
        let screen = if self.screen == ScreenState::Settings {
            self.settings_return
        } else {
            self.screen
        };
        Track::for_screen(screen, self.clan.stage)
    }

    /// How strongly something at `x` is felt from the current view: 1 on
    /// screen, fading to 0 past its edge.
    fn felt(&self, x: f32) -> f32 {
        let center = self.clan.camera + VIEW_WIDTH * 0.5;
        let outside = (x - center).abs() - VIEW_WIDTH * 0.5;
        (1.0 - outside.max(0.0) / SHAKE_FALLOFF).clamp(0.0, 1.0)
    }

    /// Something heavy happened at world `x`: shake the view, pause the
    /// battle for `pause` seconds and play `sound`, all by how close it is.
    pub(super) fn kick(&mut self, x: f32, shake: f32, pause: f32, sound: Option<Sfx>) {
        let felt = self.felt(x);
        if felt <= 0.0 {
            return;
        }
        let impact = &mut self.impact;
        impact.trauma = (impact.trauma + shake * felt).min(1.0);
        if self.options.hit_pause && pause > 0.0 && felt >= 0.5 && impact.since_hitstop >= HITSTOP_GAP {
            impact.hitstop = impact.hitstop.max(pause);
            impact.since_hitstop = 0.0;
        }
        if let Some(sound) = sound {
            self.play(sound, felt);
        }
    }

    pub(super) fn kick_later(&mut self, delay: f32, x: f32, shake: f32, pause: f32, sound: Option<Sfx>) {
        self.impact.kicks.push(Kick {
            delay,
            x,
            shake,
            pause,
            sound,
        });
    }

    pub(super) fn play(&mut self, sound: Sfx, volume: f32) {
        self.play_pitched(sound, volume, 1.0);
    }

    /// `pitch` below 1 plays the sound deeper and slower, above 1 higher.
    pub(super) fn play_pitched(&mut self, sound: Sfx, volume: f32, pitch: f32) {
        let gap = &mut self.impact.sound_gaps[sound as usize];
        if *gap > 0.0 || volume <= 0.05 {
            return;
        }
        *gap = sound.gap();
        self.impact.sounds.push((sound, sound.volume() * volume, pitch));
    }

    /// A sound from world `x`, as loud as it is close to the view.
    pub(super) fn play_at(&mut self, x: f32, sound: Sfx, pitch: f32) {
        let felt = self.felt(x);
        self.play_pitched(sound, felt, pitch);
    }

    /// The tick of a button, tab or card being pressed.
    pub(super) fn click(&mut self) {
        self.play(Sfx::Click, 1.0);
    }

    /// Lets each sound play again once its gap has passed. The battle does it
    /// in `update_impact`; menus and a paused battle do it each frame, so
    /// their clicks are heard too.
    pub(super) fn tick_sound_gaps(&mut self, dt: f32) {
        for gap in &mut self.impact.sound_gaps {
            *gap = (*gap - dt).max(0.0);
        }
    }

    /// A damage number rising from world `pos`, after `delay` seconds.
    pub(super) fn float_number(&mut self, pos: Vec2, amount: f32, color: Color, delay: f32) {
        if amount < 0.5 {
            return;
        }
        self.impact.floaters.push(Floater {
            pos,
            text: format!("{}", amount.round() as u32),
            color,
            delay,
            age: 0.0,
        });
    }

    /// Gold from a kill at `pos`: the clink of coins, a "+N" over the body and
    /// coins flying to the counter. The gold is the player's wherever the kill
    /// happened, so the clink is heard off screen too.
    pub(super) fn reward_kill(&mut self, pos: Vec2, gold: f32) {
        self.play(Sfx::Coin, 1.0);
        // Below the damage number and a beat after it, so both read.
        self.impact.floaters.push(Floater {
            pos:   pos + Vec2::new(0.0, 4.0),
            text:  format!("+{}", gold.round() as u32),
            color: Color::from_rgba8(255, 214, 92, 255),
            delay: 0.12,
            age:   0.0,
        });
        for i in 0..COINS_PER_KILL {
            self.impact.coins.push(Coin {
                from:  pos + Vec2::new((i as f32 - 1.0) * 7.0, -6.0 * i as f32),
                delay: i as f32 * 0.07,
                age:   0.0,
            });
        }
    }

    /// Advances the feedback in real seconds, also while the battle is in a
    /// hit pause or its tower is falling.
    pub(super) fn update_impact(&mut self, dt: f32) {
        self.tick_sound_gaps(dt);
        let impact = &mut self.impact;
        impact.clock += dt;
        impact.trauma = (impact.trauma - SHAKE_DECAY * dt).max(0.0);
        impact.since_hitstop += dt;
        impact.gold_pulse = (impact.gold_pulse - dt * 4.0).max(0.0);
        for floater in &mut impact.floaters {
            if floater.delay > 0.0 {
                floater.delay -= dt;
            } else {
                floater.age += dt;
            }
        }
        impact.floaters.retain(|f| f.age < FLOATER_SECONDS);
        let mut arrived = false;
        for coin in &mut impact.coins {
            if coin.delay > 0.0 {
                coin.delay -= dt;
            } else {
                coin.age += dt;
                arrived |= coin.age >= COIN_SECONDS;
            }
        }
        impact.coins.retain(|c| c.age < COIN_SECONDS);
        if arrived {
            impact.gold_pulse = 1.0;
        }
        let mut due = Vec::new();
        self.impact.kicks.retain_mut(|kick| {
            kick.delay -= dt;
            if kick.delay <= 0.0 {
                due.push((kick.x, kick.shake, kick.pause, kick.sound));
                return false;
            }
            true
        });
        for (x, shake, pause, sound) in due {
            self.kick(x, shake, pause, sound);
        }
    }

    /// A tower has fallen: slow motion, the camera on the ruin and a chain of
    /// blasts before the end screen.
    pub(super) fn start_finale(&mut self, fallen: Faction) {
        let x = Self::castle_x(fallen, WORLD_WIDTH);
        self.impact.finale = FINALE_SECONDS;
        self.impact.finale_x = x;
        self.impact.collapse_timer = 0.0;
        self.impact.hitstop = 0.0;
        self.impact.trauma = 1.0;
        self.arrows.clear();
        self.cannonballs.clear();
        self.play(Sfx::TowerFall, 1.0);
    }

    pub(super) fn update_finale(&mut self, dt: f32, width: f32, height: f32) {
        if self.impact.finale <= 0.0 {
            return;
        }
        self.impact.finale = (self.impact.finale - dt).max(0.0);
        let slow = dt * FINALE_TIME_SCALE;
        self.update_effects(slow);
        self.update_corpses(slow);
        for unit in self.units.iter_mut().filter(|u| u.alive()) {
            unit.animation_time += slow;
            unit.attack_animation = (unit.attack_animation - slow).max(0.0);
            unit.hit_flash = (unit.hit_flash - slow).max(0.0);
            if unit.moving {
                unit.pos.x += unit.faction.direction() * unit.kind.stats().speed * slow;
            }
        }
        for hero in self
            .sides
            .iter_mut()
            .map(|side| &mut side.hero)
            .filter(|hero| hero.alive())
        {
            hero.animation_time += slow;
            hero.attack_animation = (hero.attack_animation - slow).max(0.0);
        }
        self.align_forest_units();
        // Glide the view onto the falling tower.
        let visible = width / Self::view_scale(width, height);
        let target = self.impact.finale_x - visible * 0.5;
        self.move_camera((target - self.clan.camera) * (dt * 5.0).min(1.0), width, height);
        self.impact.collapse_timer -= dt;
        if self.impact.collapse_timer <= 0.0 && self.impact.finale > 0.4 {
            self.impact.collapse_timer = 0.24;
            let x = self.impact.finale_x + (self.next_random() % 61) as f32 - 30.0;
            let rise = (self.next_random() % 120) as f32;
            let point = Vec2::new(x, Self::ground_at(x) - 10.0 - rise);
            self.effects.push(AttackEffect {
                start:    point,
                end:      point,
                life:     0.5,
                max_life: 0.5,
                color:    Color::from_rgba8(244, 162, 66, 255),
                kind:     AttackEffectKind::CannonImpact {
                    radius: 30.0 + rise * 0.3,
                },
            });
            self.impact.trauma = (self.impact.trauma + 0.3).min(1.0);
        }
    }

    /// Ogres at the rival tower, nearly down, to watch it fall.
    pub(super) fn start_finale_test(&mut self) {
        self.start_battle();
        let castle = Self::castle_x(Faction::Enemy, WORLD_WIDTH);
        self.sides[Faction::Enemy].castle.health = 60.0;
        for i in 0..3 {
            self.units.push(Unit::new(
                UnitKind::Brute,
                Faction::Player,
                Vec2::new(castle - 70.0 - 40.0 * i as f32, 0.0),
            ));
        }
        self.enemy_think_timer = 30.0;
        self.clan.camera = castle - VIEW_WIDTH * 0.6;
        self.align_forest_units();
    }

    /// Where the world is drawn from this frame: the screen centre, shaken.
    pub(super) fn world_camera(&self, width: f32, height: f32) -> Camera2d {
        let t = self.impact.clock;
        let trauma = if self.options.screen_shake {
            self.impact.trauma
        } else {
            0.0
        };
        let strength = trauma * trauma * SHAKE_PIXELS * Self::view_scale(width, height);
        let offset = Vec2::new(
            (t * 47.0).sin() + 0.5 * (t * 83.0).sin(),
            (t * 59.0).cos() + 0.5 * (t * 71.0).sin(),
        ) * (strength / 1.5);
        Camera2d::new(Vec2::new(width, height) * 0.5 + offset)
    }

    fn world_to_screen(&self, pos: Vec2, width: f32, height: f32) -> Vec2 {
        (pos - Vec2::new(self.clan.camera, 0.0)) * Self::view_scale(width, height)
    }

    /// Damage numbers and gold, drawn with the world so they shake with it.
    pub(super) fn draw_floaters(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        if !self.options.numbers {
            return;
        }
        let s = Self::view_scale(width, height);
        for floater in self.impact.floaters.iter().filter(|f| f.delay <= 0.0) {
            let t = floater.age / FLOATER_SECONDS;
            // A quick pop, a slowing rise, then a fade.
            let pop = 1.0 + 0.45 * (1.0 - (t * 6.0).min(1.0));
            let rise = 30.0 * (1.0 - (1.0 - t) * (1.0 - t));
            let alpha = ((1.0 - t) * 3.0).min(1.0);
            let at = self.world_to_screen(floater.pos - Vec2::new(0.0, rise), width, height);
            let scale = 1.15 * s * pop;
            let shadow = Color::from_rgba8(30, 22, 14, (alpha * 200.0) as u8);
            Self::draw_text_centered(ctx, &floater.text, at.x + scale, at.y + scale, scale, shadow);
            Self::draw_text_centered(
                ctx,
                &floater.text,
                at.x,
                at.y,
                scale,
                floater.color.with_alpha(floater.color.a * alpha),
            );
        }
    }

    /// The gold counter, where coins land.
    pub(super) fn gold_counter_point(width: f32, height: f32) -> Vec2 {
        Vec2::new(30.0, 18.0) * Self::view_scale(width, height)
    }

    /// How much the gold counter swells as coins land, 0 to 1.
    pub(super) fn gold_pulse(&self) -> f32 {
        self.impact.gold_pulse
    }

    /// Coins on their way to the counter, drawn over the interface.
    pub(super) fn draw_coins(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        if !self.options.flying_coins {
            return;
        }
        let s = Self::view_scale(width, height);
        let target = Self::gold_counter_point(width, height);
        for coin in self.impact.coins.iter().filter(|c| c.delay <= 0.0) {
            let t = (coin.age / COIN_SECONDS).clamp(0.0, 1.0);
            let start = self.world_to_screen(coin.from, width, height);
            // A hop up from the body, then a pull towards the counter.
            let control = start + Vec2::new(0.0, -70.0 * s);
            let eased = t * t;
            let a = start + (control - start) * eased;
            let b = control + (target - control) * eased;
            let at = a + (b - a) * eased;
            let size = (4.2 - 1.2 * t) * s;
            Self::ellipse(ctx, at, Vec2::splat(size + s), Color::from_rgba8(122, 82, 24, 255));
            Self::ellipse(ctx, at, Vec2::splat(size), Color::from_rgba8(247, 199, 72, 255));
            Self::ellipse(
                ctx,
                at - Vec2::splat(size * 0.35),
                Vec2::splat(size * 0.35),
                Color::from_rgba8(255, 244, 190, 255),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle() -> UnitesWar {
        let mut game = UnitesWar::new();
        game.start_battle();
        game
    }

    #[test]
    fn kicks_shake_less_the_farther_they_are_from_the_view() {
        let mut game = battle();
        game.kick(300.0, 0.4, 0.0, None);
        let near = game.impact.trauma;
        game.impact.trauma = 0.0;
        game.kick(VIEW_WIDTH + 200.0, 0.4, 0.0, None);
        let far = game.impact.trauma;
        game.impact.trauma = 0.0;
        game.kick(VIEW_WIDTH + SHAKE_FALLOFF + 10.0, 0.4, 0.0, Some(Sfx::Explosion));
        assert!(near > far && far > 0.0);
        assert_eq!(game.impact.trauma, 0.0);
        assert!(game.impact.sounds.is_empty(), "unseen blasts stay silent");
        game.kick(300.0, 0.4, 0.0, None);
        game.update_impact(1.0);
        assert_eq!(game.impact.trauma, 0.0, "the shake settles");
    }

    #[test]
    fn a_hit_pause_freezes_the_battle_and_is_not_repeated_at_once() {
        let mut game = battle();
        game.impact.since_hitstop = HITSTOP_GAP;
        game.kick(300.0, 0.2, 0.05, None);
        assert_eq!(game.impact.hitstop, 0.05);
        game.impact.hitstop = 0.0;
        game.kick(300.0, 0.2, 0.05, None);
        assert_eq!(game.impact.hitstop, 0.0);
    }

    #[test]
    fn the_same_sound_is_not_stacked_within_its_gap() {
        let mut game = battle();
        game.play(Sfx::Explosion, 1.0);
        game.play(Sfx::Explosion, 1.0);
        game.play(Sfx::Thud, 1.0);
        assert_eq!(game.impact.sounds.len(), 2);
        game.update_impact(Sfx::Explosion.gap());
        game.play(Sfx::Explosion, 1.0);
        assert_eq!(game.impact.sounds.len(), 3);
    }

    #[test]
    fn enemy_kills_send_coins_that_land_on_the_counter() {
        let mut game = battle();
        let mut enemy = Unit::new(UnitKind::Runner, Faction::Enemy, Vec2::new(400.0, 300.0));
        enemy.health = 0.0;
        game.units.push(enemy);
        let coins = game.sides[Faction::Player].coins;
        game.collect_defeated_units();
        assert!(game.sides[Faction::Player].coins > coins, "gold is paid at once");
        assert_eq!(game.impact.coins.len(), COINS_PER_KILL);
        assert!(
            game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::Coin),
            "the kill clinks at once"
        );
        assert_eq!(game.impact.floaters.len(), 1);
        for _ in 0..60 {
            game.update_impact(1.0 / 60.0);
        }
        assert!(game.impact.coins.is_empty());
        assert!(game.gold_pulse() > 0.0);
    }

    #[test]
    fn delayed_numbers_and_kicks_wait_for_their_impact() {
        let mut game = battle();
        game.float_number(Vec2::new(300.0, 300.0), 85.0, Color::WHITE, 0.3);
        game.kick_later(0.3, 300.0, 0.5, 0.0, None);
        game.update_impact(0.2);
        assert_eq!(game.impact.trauma, 0.0);
        assert_eq!(game.impact.floaters[0].age, 0.0);
        game.update_impact(0.15);
        assert!(game.impact.trauma > 0.0);
    }

    #[test]
    fn a_falling_tower_plays_in_slow_motion_before_the_end_screen() {
        let mut game = battle();
        game.sides[Faction::Enemy].castle.health = 1.0;
        game.sides[Faction::Enemy].castle.health -= 5.0;
        game.update_battle(1.0 / 60.0, WORLD_WIDTH, WORLD_HEIGHT);
        assert_eq!(game.state, BattleState::Victory, "the result is decided at once");
        assert_eq!(game.impact.finale, FINALE_SECONDS);
        assert!(game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::TowerFall));
        let width = 1280.0;
        let height = 720.0;
        let mut elapsed = 0.0;
        while game.impact.finale > 0.0 {
            game.update_finale(0.1, width, height);
            elapsed += 0.1;
        }
        assert!((elapsed - FINALE_SECONDS).abs() < 0.11);
        let visible = width / UnitesWar::view_scale(width, height);
        let castle = UnitesWar::castle_x(Faction::Enemy, WORLD_WIDTH);
        assert!(
            castle > game.clan.camera && castle < game.clan.camera + visible,
            "the ruin is in view"
        );
    }

    #[test]
    fn every_melee_troop_sounds_its_own_blow() {
        for (kind, sound) in [
            (UnitKind::Runner, Sfx::Slash),
            (UnitKind::Guard, Sfx::ShieldBash),
            (UnitKind::Brute, Sfx::Thud),
            (UnitKind::Knight, Sfx::Lance),
            (UnitKind::Dragon, Sfx::DragonBite),
        ] {
            let mut game = UnitesWar::new();
            game.start_battle();
            let x = 1200.0;
            game.clan.camera = x - VIEW_WIDTH * 0.5;
            game.units.push(Unit::new(kind, Faction::Player, Vec2::new(x, 0.0)));
            game.units
                .push(Unit::new(UnitKind::Brute, Faction::Enemy, Vec2::new(x + 30.0, 0.0)));
            game.align_forest_units();
            let mut heard = false;
            for _ in 0..240 {
                game.impact.sounds.clear();
                game.update_units(1.0 / 60.0, WORLD_WIDTH);
                heard |= game.impact.sounds.iter().any(|(sfx, ..)| *sfx == sound);
                game.update_impact(1.0 / 60.0);
            }
            assert!(heard, "{kind:?} should sound {sound:?}");
        }
    }
}

//! Fallen troops play their death clip where they fell, rest on the ground a
//! moment and fade. Corpses are only drawn: nothing targets or blocks them.
//! The clips come from tools/animate_troop_deaths.py.

use super::*;

pub(super) struct DeathData {
    frames:              &'static [&'static [u8]],
    /// The 30 fps clip frame each image shows, from 1.
    source_frames:       &'static [u32],
    seconds:             f32,
    /// The clip frame where the body lands.
    impact_frame:        u32,
    anchor:              [f32; 2],
    /// Canvas size over the troop's height, as for the living sprites.
    canvas_height_ratio: f32,
    pixels:              u32,
}

const RUNNER: DeathData = include!("../../assets/unidades/goblin_saqueador/queda/death.rs");
const GUARD: DeathData = include!("../../assets/unidades/goblin_guardiao/queda/death.rs");
const ARCHER: DeathData = include!("../../assets/unidades/goblin_arqueiro/queda/death.rs");
const OGRE: DeathData = include!("../../assets/unidades/ogro/queda/death.rs");
const KNIGHT: DeathData = include!("../../assets/unidades/cavaleiro_javali/queda/death.rs");
const DRAGON: DeathData = include!("../../assets/unidades/dragao/queda/death.rs");

/// The body stays on the ground this long after its clip ends...
const REST_SECONDS: f32 = 1.4;
/// ...then fades out over this.
const FADE_SECONDS: f32 = 0.6;

fn death_data(kind: UnitKind) -> &'static DeathData {
    match kind {
        UnitKind::Runner => &RUNNER,
        UnitKind::Guard => &GUARD,
        UnitKind::Archer => &ARCHER,
        UnitKind::Brute => &OGRE,
        UnitKind::Knight => &KNIGHT,
        UnitKind::Dragon => &DRAGON,
    }
}

impl DeathData {
    fn frame(&self, age: f32) -> usize {
        let clip_frame = 1.0 + age * 30.0;
        self.source_frames
            .partition_point(|&f| f as f32 <= clip_frame + 0.0001)
            .saturating_sub(1)
    }

    fn impact_seconds(&self) -> f32 {
        (self.impact_frame - 1) as f32 / 30.0
    }

    fn lifetime(&self) -> f32 {
        self.seconds + REST_SECONDS + FADE_SECONDS
    }
}

#[derive(Clone)]
pub(super) struct DeathSprites([Vec<TextureId>; UnitKind::ALL.len()]);

impl DeathSprites {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        Self(UnitKind::ALL.map(|kind| {
            let data = death_data(kind);
            debug_assert!(data.pixels <= 2048 && data.seconds > 0.0);
            data.frames
                .iter()
                .map(|png| ctx.load_texture_filtered(png, TextureFilter::Linear))
                .collect()
        }))
    }
}

/// The sound a troop makes as it dies: the small goblins share one cry at
/// their own pitch, the quick raider highest and the stout guard lowest.
fn death_cry(kind: UnitKind) -> (Sfx, f32) {
    match kind {
        UnitKind::Runner => (Sfx::Death, 1.12),
        UnitKind::Archer => (Sfx::Death, 1.0),
        UnitKind::Guard => (Sfx::Death, 0.86),
        UnitKind::Brute => (Sfx::OgreDeath, 1.0),
        UnitKind::Knight => (Sfx::KnightDeath, 1.0),
        UnitKind::Dragon => (Sfx::DragonDeath, 1.0),
    }
}

pub(super) struct Corpse {
    kind:    UnitKind,
    faction: Faction,
    x:       f32,
    /// The troop's Unit::growth: a grown dragon falls as big as it stood.
    growth:  f32,
    age:     f32,
    landed:  bool,
}

impl UnitesWar {
    /// Every troop that fell this step starts its death clip where it stood.
    /// Each one cries out as it falls.
    pub(super) fn bury_fallen(&mut self) {
        let fallen: Vec<_> = self
            .units
            .iter()
            .filter(|unit| !unit.alive())
            .map(|unit| (unit.kind, unit.faction, unit.pos.x, unit.growth))
            .collect();
        for (kind, faction, x, growth) in fallen {
            self.corpses.push(Corpse {
                kind,
                faction,
                x,
                growth,
                age: 0.0,
                landed: false,
            });
            let (sound, pitch) = death_cry(kind);
            self.play_at(x, sound, pitch);
        }
    }

    pub(super) fn update_corpses(&mut self, dt: f32) {
        let mut thuds = Vec::new();
        for corpse in &mut self.corpses {
            corpse.age += dt;
            let data = death_data(corpse.kind);
            if !corpse.landed && corpse.age >= data.impact_seconds() {
                corpse.landed = true;
                if matches!(corpse.kind, UnitKind::Brute | UnitKind::Knight | UnitKind::Dragon) {
                    thuds.push(corpse.x);
                }
            }
        }
        self.corpses.retain(|c| c.age < death_data(c.kind).lifetime());
        // A falling ogre, boar or dragon shakes the ground.
        for x in thuds {
            self.kick(x, 0.1, 0.0, Some(Sfx::Thud));
        }
    }

    /// Drawn before the living, so the fighting stays in front.
    pub(super) fn draw_corpses(&self, ctx: &mut dyn GameContext<Action>, scale: f32, camera: f32, visible: f32) {
        let Some(sprites) = &self.death_sprites else { return };
        for corpse in &self.corpses {
            if corpse.x < camera - 90.0 || corpse.x > camera + visible + 90.0 {
                continue;
            }
            let data = death_data(corpse.kind);
            let fade = ((data.lifetime() - corpse.age) / FADE_SECONDS).clamp(0.0, 1.0);
            let base = if corpse.faction == Faction::Enemy {
                Color::rgb(1.0, 0.68, 0.52)
            } else {
                Color::WHITE
            };
            let foot = Vec2::new(corpse.x - camera, Self::ground_at(corpse.x)) * scale;
            let canvas = corpse.kind.stats().size.y * corpse.growth * data.canvas_height_ratio * scale;
            let size = Vec2::new(canvas * corpse.faction.direction(), canvas);
            let pos = foot - Vec2::new(size.x * data.anchor[0], size.y * data.anchor[1]);
            let texture = sprites.0[corpse.kind as usize][data.frame(corpse.age)];
            ctx.draw_sprite_tinted(pos, size, texture, light::lit(base.with_alpha(fade)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn death_clips_are_transparent_frames_ending_on_the_ground() {
        for kind in UnitKind::ALL {
            let data = death_data(kind);
            assert_eq!(data.frames.len(), data.source_frames.len());
            for png in data.frames {
                assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
                assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), data.pixels);
                assert_eq!(png[25], 6, "Death frames must remain transparent");
            }
            assert!(data.source_frames.windows(2).all(|p| p[0] < p[1]));
            assert!(data.source_frames.contains(&data.impact_frame));
            assert_eq!(data.frame(0.0), 0);
            assert_eq!(data.frame(data.seconds + 5.0), data.frames.len() - 1);
        }
    }

    #[test]
    fn every_troop_cries_out_as_it_falls_and_a_chief_cries_deepest() {
        for (kind, sound) in [
            (UnitKind::Runner, Sfx::Death),
            (UnitKind::Guard, Sfx::Death),
            (UnitKind::Archer, Sfx::Death),
            (UnitKind::Brute, Sfx::OgreDeath),
            (UnitKind::Knight, Sfx::KnightDeath),
            (UnitKind::Dragon, Sfx::DragonDeath),
        ] {
            let mut game = UnitesWar::new();
            game.start_battle();
            let mut unit = Unit::new(kind, Faction::Enemy, Vec2::new(400.0, 300.0));
            unit.health = 0.0;
            game.units.push(unit);
            game.impact.sounds.clear();
            game.bury_fallen();
            assert!(
                game.impact
                    .sounds
                    .iter()
                    .any(|(sfx, _, pitch)| *sfx == sound && *pitch == death_cry(kind).1),
                "{kind:?} cries"
            );
        }
        let lowest_troop = UnitKind::ALL
            .map(|kind| death_cry(kind).1)
            .into_iter()
            .fold(f32::MAX, f32::min);
        let mut game = UnitesWar::new();
        game.start_battle();
        game.clan.experience[0] = HERO_UNLOCK_XP;
        assert!(game.summon_hero(Faction::Player, WORLD_WIDTH, WORLD_HEIGHT));
        game.impact.sounds.clear();
        game.apply_hero_damage(Faction::Player, HERO_MAX_HEALTH * 2.0, 0.1);
        let cry = game
            .impact
            .sounds
            .iter()
            .find(|(sfx, ..)| *sfx == Sfx::Death)
            .expect("the chief cries");
        assert!(cry.2 < lowest_troop);
        // Only once, however often a fallen chief is struck.
        game.impact.sounds.clear();
        game.apply_hero_damage(Faction::Player, 10.0, 0.1);
        assert!(game.impact.sounds.is_empty());
    }

    #[test]
    fn fallen_troops_leave_a_corpse_that_fades_away() {
        let mut game = UnitesWar::new();
        game.start_battle();
        for faction in [Faction::Player, Faction::Enemy] {
            let mut unit = Unit::new(UnitKind::Brute, faction, Vec2::new(500.0, 300.0));
            unit.health = 0.0;
            game.units.push(unit);
        }
        game.collect_defeated_units();
        assert!(
            game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::OgreDeath),
            "a falling ogre groans"
        );
        // The kills may unlock troops, with their own sound.
        game.impact.sounds.clear();
        assert!(game.units.is_empty());
        assert_eq!(game.corpses.len(), 2);
        let impact = OGRE.impact_seconds();
        game.update_corpses(impact - 0.01);
        assert!(game.impact.sounds.is_empty());
        game.update_corpses(0.02);
        assert!(game.corpses.iter().all(|c| c.landed));
        assert!(
            game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::Thud),
            "a landing ogre thuds"
        );
        game.update_corpses(OGRE.lifetime());
        assert!(game.corpses.is_empty());
    }
}

//! The spider spell. Either army can summon a giant spider, which drops on
//! its thread where it was called, walks with its army, bites the nearest
//! enemy (troops, hero, the other spider or the rival tower) and climbs back
//! up when its time runs out. Killing it pays a bounty, like a troop.
//!
//! Frames come from tools/animate_spider.py and tools/export_spider.py.

use super::*;

struct SpiderData {
    idle:                  &'static [&'static [u8]],
    run:                   &'static [&'static [u8]],
    attack:                &'static [&'static [u8]],
    death:                 &'static [&'static [u8]],
    /// Clip progress, 0 to 1, where each attack and death image starts.
    attack_times:          &'static [f32],
    death_times:           &'static [f32],
    idle_seconds:          f32,
    run_seconds:           f32,
    /// Ground covered by one walk cycle over the spider's height.
    stride_height_ratio:   f32,
    attack_seconds:        f32,
    death_seconds:         f32,
    /// When the fangs close, over the attack clip.
    hit_fraction:          f32,
    /// When the body hits the ground, over the death clip.
    death_impact_fraction: f32,
    /// Canvas size over the spider's height, as for the troops.
    canvas_height_ratio:   f32,
    anchor:                [f32; 2],
    pixels:                u32,
}

const DATA: SpiderData = include!("../../assets/criaturas/aranha/frames.rs");

/// Its footprint: the width blocks the lane, the height sizes the sprite.
pub(super) const SPIDER_SIZE: Vec2 = Vec2::new(96.0, 64.0);
pub(super) const SPIDER_UNLOCK_XP: f32 = 650.0;
pub(super) const SPIDER_SPELL_COOLDOWN: f32 = 60.0;
/// Seconds in the battle before it climbs back up its thread.
pub(super) const SPIDER_LIFETIME: f32 = 40.0;
pub(super) const SPIDER_HEALTH: f32 = 900.0;
const SPIDER_DAMAGE: f32 = 55.0;
/// Towers take this share of a bite.
const SPIDER_TOWER_SHARE: f32 = 0.5;
/// Enemies this close to the bitten one take this share of the bite.
const SPIDER_SPLASH: (f32, f32) = (28.0, 0.5);
/// Bite reach beyond its own body.
const SPIDER_REACH: f32 = 30.0;
const SPIDER_COOLDOWN: f32 = 1.6;
/// Between a guardian and a raider.
const SPIDER_SPEED: f32 = 58.0;
/// Gold for killing a spider; XP and reputation follow the troops' rules.
const SPIDER_BOUNTY: f32 = 60.0;
const SPIDER_REPUTATION: u32 = 2;
const DROP_SECONDS: f32 = 1.3;
const DROP_HEIGHT: f32 = 300.0;
/// After its death clip the body stays this long, then fades.
const REST_SECONDS: f32 = 2.0;
const FADE_SECONDS: f32 = 1.0;

pub(super) struct Spider {
    pub(super) faction: Faction,
    pub(super) pos:     Vec2,
    pub(super) health:  f32,
    max_health:         f32,
    /// Seconds left on the way down; it cannot be hit until it lands.
    drop:               f32,
    /// Seconds left before it leaves.
    life:               f32,
    /// Seconds spent climbing back up, once its time is over.
    leaving:            Option<f32>,
    attack_cooldown:    f32,
    attack_animation:   f32,
    pending_bite:       bool,
    pub(super) moving:  bool,
    facing:             f32,
    hit_flash:          f32,
    time:               f32,
    walked:             f32,
    /// Seconds since it died, while its death plays.
    death:              Option<f32>,
    fell:               bool,
}

impl Spider {
    fn new(faction: Faction, x: f32) -> Self {
        Self {
            faction,
            pos: Vec2::new(x, UnitesWar::ground_at(x) - SPIDER_SIZE.y * 0.5),
            health: SPIDER_HEALTH,
            max_health: SPIDER_HEALTH,
            drop: DROP_SECONDS,
            life: SPIDER_LIFETIME,
            leaving: None,
            attack_cooldown: 0.4,
            attack_animation: 0.0,
            pending_bite: false,
            moving: false,
            facing: faction.direction(),
            hit_flash: 0.0,
            time: 0.0,
            walked: 0.0,
            death: None,
            fell: false,
        }
    }

    pub(super) fn targetable(&self) -> bool {
        self.drop <= 0.0 && self.leaving.is_none() && self.death.is_none() && self.health > 0.0
    }

    /// Still in the battle, falling or fighting: its side may not call another.
    fn present(&self) -> bool {
        self.leaving.is_none() && self.death.is_none()
    }

    fn finished(&self) -> bool {
        self.death.is_some_and(|age| age >= corpse_seconds()) || self.leaving.is_some_and(|t| t >= DROP_SECONDS)
    }
}

#[derive(Clone)]
pub(super) struct SpiderSprites {
    idle:   Vec<TextureId>,
    run:    Vec<TextureId>,
    attack: Vec<TextureId>,
    death:  Vec<TextureId>,
}

impl SpiderSprites {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        let mut load = |frames: &[&[u8]]| {
            frames
                .iter()
                .map(|png| ctx.load_texture_filtered(png, TextureFilter::Linear))
                .collect()
        };
        const { assert!(DATA.pixels <= 2048 && DATA.run_seconds > 0.0) };
        Self {
            idle:   load(DATA.idle),
            run:    load(DATA.run),
            attack: load(DATA.attack),
            death:  load(DATA.death),
        }
    }
}

/// The image showing at `progress` through a clip sampled at `times`.
fn clip_frame(times: &[f32], progress: f32) -> usize {
    times.partition_point(|&t| t <= progress + 0.00001).saturating_sub(1)
}

fn loop_frame(time: f32, duration: f32, count: usize) -> usize {
    ((time.rem_euclid(duration) / duration * count as f32) as usize).min(count - 1)
}

fn corpse_seconds() -> f32 {
    DATA.death_seconds + REST_SECONDS + FADE_SECONDS
}

impl UnitesWar {
    /// Where `owner`'s spider stands, while it can be hit.
    pub(super) fn spider_at(&self, owner: Faction) -> Option<Vec2> {
        self.spiders
            .iter()
            .find(|s| s.faction == owner && s.targetable())
            .map(|s| s.pos)
    }

    /// Where `owner`'s spider stands and its pace along the ground, while it
    /// can be hit, for archers leading their shot.
    pub(super) fn spider_motion(&self, owner: Faction) -> Option<(Vec2, f32)> {
        self.spiders
            .iter()
            .find(|s| s.faction == owner && s.targetable())
            .map(|s| {
                (
                    s.pos,
                    if s.moving {
                        owner.direction() * SPIDER_SPEED
                    } else {
                        0.0
                    },
                )
            })
    }

    /// Damage to `owner`'s spider, up to its health left.
    pub(super) fn damage_spider(&mut self, owner: Faction, amount: f32, flash: f32) -> f32 {
        let Some(spider) = self.spiders.iter_mut().find(|s| s.faction == owner && s.targetable()) else {
            return 0.0;
        };
        let dealt = amount.min(spider.health);
        spider.health -= amount;
        spider.hit_flash = flash;
        dealt
    }

    /// The enemy spider as a troop's target: when it is ahead of the troop,
    /// or close enough behind to strike. Distance and width as for units.
    pub(super) fn spider_candidate(&self, x: f32, faction: Faction, range: f32) -> Option<(AttackTarget, f32, f32)> {
        let owner = faction.opposite();
        let pos = self.spider_at(owner)?;
        let reach = range + SPIDER_SIZE.x * 0.5;
        ((pos.x - x) * faction.direction() >= -reach).then_some((
            AttackTarget::Spider(owner),
            (pos.x - x).abs(),
            SPIDER_SIZE.x,
        ))
    }

    /// A chief shoots the rival spider when it is ahead and in range.
    pub(super) fn hero_spider_in_range(&self, faction: Faction) -> bool {
        self.spider_at(faction.opposite())
            .is_some_and(|pos| (0.0..=HERO_RANGE).contains(&self.ahead_of_hero(faction, pos.x)))
    }

    pub(super) fn spider_cooldown(&self, faction: Faction) -> f32 {
        self.sides[faction].spider_cooldown
    }

    pub(super) fn spider_unlocked(&self, faction: Faction) -> bool {
        self.clan.experience[Self::faction_index(faction)] >= SPIDER_UNLOCK_XP
    }

    fn spider_present(&self, faction: Faction) -> bool {
        self.spiders.iter().any(|s| s.faction == faction && s.present())
    }

    /// `faction` calls its spider down at its own base, where its troops
    /// come out. One at a time per side.
    pub(super) fn summon_spider(&mut self, faction: Faction) -> bool {
        if self.state != BattleState::Playing
            || !self.spider_unlocked(faction)
            || self.spider_cooldown(faction) > 0.0
            || self.spider_present(faction)
        {
            return false;
        }
        let cooldown = match faction {
            Faction::Player => SPIDER_SPELL_COOLDOWN,
            Faction::Enemy => SPIDER_SPELL_COOLDOWN * self.clan.difficulty.spider_cooldown_scale(),
        };
        self.sides[faction].spider_cooldown = cooldown;
        self.drop_spider(faction, Self::spawn_x(faction, WORLD_WIDTH));
        true
    }

    /// A spider of `faction` starts down its thread at `x`.
    fn drop_spider(&mut self, faction: Faction, x: f32) {
        self.spiders.push(Spider::new(faction, x));
        // Heard anywhere: a spider is coming.
        self.play(Sfx::SpiderHiss, 1.0);
        if faction == Faction::Enemy {
            self.announce("O INIMIGO INVOCOU UMA ARANHA GIGANTE!");
        }
    }

    /// The spider spell, from the Magias panel, its key or the enemy AI: it
    /// needs no target and comes down at the base at once.
    pub(super) fn cast_spider(&mut self, faction: Faction) -> bool {
        if faction == Faction::Player && self.spider_present(faction) {
            self.announce("SUA ARANHA AINDA ESTA EM CAMPO");
            return false;
        }
        self.summon_spider(faction)
    }

    /// The enemy calls its spider at its base when it has the XP, the spell
    /// is ready and the player has someone on the field.
    pub(super) fn enemy_spider_choice(&mut self) -> bool {
        if !self.spider_unlocked(Faction::Enemy)
            || self.spider_cooldown(Faction::Enemy) > 0.0
            || self.spider_present(Faction::Enemy)
        {
            return false;
        }
        let player_on_field = self.sides[Faction::Player].hero.alive()
            || self.units.iter().any(|u| u.alive() && u.faction == Faction::Player);
        player_on_field && self.issue(Faction::Enemy, Order::Spider)
    }

    /// The nearest enemy within bite reach: troops, the hero, the other
    /// spider, and the rival tower only when nobody else is there.
    fn spider_prey(&self, index: usize) -> Option<(AttackTarget, Vec2)> {
        let spider = &self.spiders[index];
        let (faction, at) = (spider.faction, spider.pos);
        let reach = SPIDER_REACH + SPIDER_SIZE.x * 0.5;
        let units = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.alive() && u.faction != faction)
            .map(|(i, u)| (AttackTarget::Unit(i), u.pos, u.kind.stats().size.x));
        let chief = self.hero(faction.opposite());
        let hero = chief
            .alive()
            .then_some((AttackTarget::Hero(faction.opposite()), chief.pos, HERO_SIZE.x));
        let rival = self
            .spider_at(faction.opposite())
            .map(|pos| (AttackTarget::Spider(faction.opposite()), pos, SPIDER_SIZE.x));
        let prey = units
            .chain(hero)
            .chain(rival)
            .filter(|(_, pos, width)| (pos.x - at.x).abs() <= reach + width * 0.5)
            .min_by(|a, b| (a.1.x - at.x).abs().total_cmp(&(b.1.x - at.x).abs()))
            .map(|(target, pos, _)| (target, pos));
        let tower = faction.opposite();
        let tower_x = Self::castle_x(tower, WORLD_WIDTH);
        prey.or_else(|| {
            (self.sides[tower].castle.health > 0.0 && (tower_x - at.x).abs() <= reach + CASTLE_WIDTH * 0.5)
                .then_some((AttackTarget::Castle(tower), Vec2::new(tower_x, at.y)))
        })
    }

    /// The fangs close on `target`; enemies next to it take a share.
    fn spider_bite(&mut self, faction: Faction, target: AttackTarget, at: Vec2) {
        let struck = match target {
            AttackTarget::Unit(index) => {
                self.apply_damage(index, SPIDER_DAMAGE, 0.14);
                Some(index)
            }
            AttackTarget::Hero(owner) => {
                self.apply_hero_damage(owner, SPIDER_DAMAGE, 0.14);
                None
            }
            AttackTarget::Spider(owner) => {
                self.damage_spider(owner, SPIDER_DAMAGE, 0.14);
                None
            }
            AttackTarget::Castle(tower) => {
                self.sides[tower].castle.health -= SPIDER_DAMAGE * SPIDER_TOWER_SHARE;
                None
            }
        };
        if !matches!(target, AttackTarget::Castle(_)) {
            let (radius, share) = SPIDER_SPLASH;
            for index in 0..self.units.len() {
                let unit = &self.units[index];
                if Some(index) != struck
                    && unit.alive()
                    && unit.faction != faction
                    && (unit.pos.x - at.x).abs() <= radius
                {
                    self.apply_damage(index, SPIDER_DAMAGE * share, 0.14);
                }
            }
            let rival = faction.opposite();
            if !matches!(target, AttackTarget::Hero(_))
                && self.hero(rival).alive()
                && (self.hero(rival).pos.x - at.x).abs() <= radius
            {
                self.apply_hero_damage(rival, SPIDER_DAMAGE * share, 0.14);
            }
        }
        self.effects.push(AttackEffect {
            start:    at,
            end:      at,
            life:     0.22,
            max_life: 0.22,
            color:    Color::from_rgba8(206, 150, 240, 255),
            kind:     AttackEffectKind::HeavyImpact,
        });
        self.kick(at.x, 0.08, 0.0, Some(Sfx::Bite));
    }

    /// How far the spider may walk before an enemy is within its reach.
    fn spider_path(&self, index: usize) -> f32 {
        let spider = &self.spiders[index];
        let (faction, x) = (spider.faction, spider.pos.x);
        let direction = faction.direction();
        let reach = SPIDER_REACH + SPIDER_SIZE.x * 0.5;
        self.units
            .iter()
            .filter(|u| u.alive() && u.faction != faction)
            .map(|u| (u.pos.x, u.kind.stats().size.x))
            .chain({
                let chief = self.hero(faction.opposite());
                chief.alive().then_some((chief.pos.x, HERO_SIZE.x))
            })
            .chain(self.spider_at(faction.opposite()).map(|pos| (pos.x, SPIDER_SIZE.x)))
            .chain(std::iter::once((Self::castle_x(faction.opposite(), WORLD_WIDTH), CASTLE_WIDTH)))
            .map(|(other, width)| (other - x) * direction - reach - width * 0.5)
            .filter(|gap| *gap >= -reach)
            .fold(f32::INFINITY, f32::min)
            .max(0.0)
    }

    pub(super) fn update_spiders(&mut self, dt: f32) {
        for side in self.sides.iter_mut() {
            side.spider_cooldown = (side.spider_cooldown - dt).max(0.0);
        }
        for index in 0..self.spiders.len() {
            self.update_spider(index, dt);
        }
        self.spiders.retain(|s| !s.finished());
    }

    fn update_spider(&mut self, index: usize, dt: f32) {
        let spider = &mut self.spiders[index];
        spider.time += dt;
        spider.hit_flash = (spider.hit_flash - dt).max(0.0);
        spider.moving = false;
        let x = spider.pos.x;
        if let Some(age) = &mut spider.death {
            *age += dt;
            if !spider.fell && *age >= DATA.death_seconds * DATA.death_impact_fraction {
                spider.fell = true;
                self.kick(x, 0.2, 0.0, Some(Sfx::Thud));
            }
            return;
        }
        if let Some(climb) = &mut spider.leaving {
            *climb += dt;
            return;
        }
        if spider.drop > 0.0 {
            spider.drop -= dt;
            if spider.drop <= 0.0 {
                spider.drop = 0.0;
                self.kick(x, 0.45, 0.06, Some(Sfx::Thud));
            }
            return;
        }
        spider.life -= dt;
        if spider.life <= 0.0 {
            // Its time is over: it climbs back up its thread.
            spider.leaving = Some(0.0);
            spider.pending_bite = false;
            spider.attack_animation = 0.0;
            return;
        }
        spider.attack_cooldown = (spider.attack_cooldown - dt).max(0.0);
        spider.attack_animation = (spider.attack_animation - dt).max(0.0);
        let prey = self.spider_prey(index);
        let path = self.spider_path(index);
        let spider = &mut self.spiders[index];
        if let Some((_, at)) = prey
            && (at.x - spider.pos.x).abs() > 1.0
        {
            spider.facing = (at.x - spider.pos.x).signum();
        }
        if prey.is_none() && spider.attack_animation <= 0.0 {
            spider.pending_bite = false;
            spider.facing = spider.faction.direction();
            let travel = (SPIDER_SPEED * dt).min(path);
            if travel > 0.001 {
                spider.pos.x += spider.faction.direction() * travel;
                spider.pos.y = Self::ground_at(spider.pos.x) - SPIDER_SIZE.y * 0.5;
                spider.walked += travel;
                spider.moving = true;
            }
            return;
        }
        if !spider.pending_bite {
            if spider.attack_cooldown <= 0.0 && prey.is_some() {
                spider.pending_bite = true;
                spider.attack_animation = DATA.attack_seconds;
                spider.attack_cooldown = SPIDER_COOLDOWN;
            }
            return;
        }
        if spider.attack_animation > DATA.attack_seconds * (1.0 - DATA.hit_fraction) + 0.00001 {
            return;
        }
        spider.pending_bite = false;
        let faction = spider.faction;
        // Whoever stands in reach as the fangs close; the bite may miss.
        if let Some((target, at)) = prey {
            self.spider_bite(faction, target, at);
        }
    }

    /// Spiders killed this step pay their bounty to the other side.
    pub(super) fn collect_spiders(&mut self) {
        for index in 0..self.spiders.len() {
            let spider = &mut self.spiders[index];
            if spider.death.is_some() || spider.health > 0.0 {
                continue;
            }
            spider.health = 0.0;
            spider.death = Some(0.0);
            spider.pending_bite = false;
            spider.attack_animation = 0.0;
            let (pos, winner) = (spider.pos, spider.faction.opposite());
            self.clan.experience[Self::faction_index(winner)] += SPIDER_BOUNTY * 4.0;
            self.add_coins(winner, SPIDER_BOUNTY);
            self.play(Sfx::SpiderHiss, 0.6);
            if winner == Faction::Player {
                self.clan.reputation += SPIDER_REPUTATION;
                self.reward_kill(pos - Vec2::new(0.0, 20.0), SPIDER_BOUNTY);
                self.announce("ARANHA INIMIGA DERROTADA!");
            }
        }
    }

    /// Drawn behind the troops: on its thread, walking, fighting or dead.
    pub(super) fn draw_spiders(&self, ctx: &mut dyn GameContext<Action>, scale: f32, camera: f32, visible: f32) {
        for spider in &self.spiders {
            if spider.pos.x > camera - 160.0 && spider.pos.x < camera + visible + 160.0 {
                self.draw_spider(ctx, spider, scale, camera);
            }
        }
    }

    fn draw_spider(&self, ctx: &mut dyn GameContext<Action>, spider: &Spider, scale: f32, camera: f32) {
        let x = spider.pos.x;
        let ground = Self::ground_at(x);
        // It speeds up as it falls and lands hard; it climbs away the same way.
        let fall = if let Some(climb) = spider.leaving {
            (climb / DROP_SECONDS).clamp(0.0, 1.0).powi(2)
        } else {
            let t = (spider.drop / DROP_SECONDS).clamp(0.0, 1.0);
            1.0 - (1.0 - t) * (1.0 - t)
        };
        let foot = Vec2::new(x - camera, ground - fall * DROP_HEIGHT) * scale;
        let fade = spider
            .death
            .map_or(1.0, |age| ((corpse_seconds() - age) / FADE_SECONDS).clamp(0.0, 1.0));
        let color = if spider.faction == Faction::Player {
            Color::from_rgba8(143, 216, 72, 255)
        } else {
            Color::from_rgba8(225, 97, 68, 255)
        };
        Self::ellipse(
            ctx,
            Vec2::new(x - camera, ground - 1.0) * scale,
            Vec2::new(SPIDER_SIZE.x * 0.5 * (1.0 - fall * 0.6), 5.0) * scale,
            Color::from_rgba8(18, 25, 16, (120.0 * (1.0 - fall * 0.7) * fade) as u8),
        );
        if spider.drop > 0.0 || spider.leaving.is_some() {
            Self::draw_line(
                ctx,
                Vec2::new(foot.x, -20.0),
                foot - Vec2::new(0.0, SPIDER_SIZE.y * 0.75 * scale),
                1.4 * scale,
                Color::from_rgba8(236, 236, 224, 170),
            );
        }
        let Some(sprites) = &self.spider_sprites else {
            Self::ellipse(
                ctx,
                foot - Vec2::new(0.0, SPIDER_SIZE.y * 0.4 * scale),
                SPIDER_SIZE * 0.4 * scale,
                Color::from_rgba8(30, 26, 34, (255.0 * fade) as u8),
            );
            return;
        };
        let texture = if let Some(age) = spider.death {
            sprites.death[clip_frame(DATA.death_times, age / DATA.death_seconds)]
        } else if spider.attack_animation > 0.0 {
            let progress = 1.0 - spider.attack_animation / DATA.attack_seconds;
            sprites.attack[clip_frame(DATA.attack_times, progress)]
        } else if spider.moving {
            // The legs keep pace with the ground it covers.
            let stride = DATA.stride_height_ratio * SPIDER_SIZE.y;
            sprites.run[loop_frame(spider.walked / stride, 1.0, sprites.run.len())]
        } else {
            sprites.idle[loop_frame(spider.time, DATA.idle_seconds, sprites.idle.len())]
        };
        let canvas = SPIDER_SIZE.y * DATA.canvas_height_ratio * scale;
        let size = Vec2::new(canvas * spider.facing, canvas);
        let pos = foot - Vec2::new(size.x * DATA.anchor[0], size.y * DATA.anchor[1]);
        let tint = if spider.hit_flash > 0.0 {
            Color::rgb(1.0, 0.55, 0.45)
        } else if spider.faction == Faction::Enemy {
            Color::rgb(1.0, 0.82, 0.72)
        } else {
            Color::WHITE
        };
        ctx.draw_sprite_tinted(pos, size, texture, tint.with_alpha(fade));
        if spider.targetable() {
            let bar = foot + Vec2::new(-36.0, -SPIDER_SIZE.y - 16.0) * scale;
            Self::draw_bar(ctx, bar, Vec2::new(72.0, 5.0) * scale, spider.health / spider.max_health, color);
            // The time it has left in the battle.
            ctx.draw_rect(
                bar + Vec2::new(0.0, 7.0) * scale,
                Vec2::new(72.0 * spider.life / SPIDER_LIFETIME, 2.0) * scale,
                Color::from_rgba8(226, 222, 196, 190),
            );
        }
    }

    /// The spider's first idle frame standing on `foot`, for the spell card.
    pub(super) fn draw_spider_portrait(&self, ctx: &mut dyn GameContext<Action>, foot: Vec2, height: f32) -> bool {
        let Some(sprites) = &self.spider_sprites else {
            return false;
        };
        let size = Vec2::splat(height * DATA.canvas_height_ratio);
        let pos = foot - Vec2::new(size.x * DATA.anchor[0], size.y * DATA.anchor[1]);
        ctx.draw_sprite(pos, size, sprites.idle[0]);
        true
    }

    /// Spiders on the minimap, with their side.
    pub(super) fn spider_map_marks(&self) -> Vec<(f32, Faction)> {
        self.spiders
            .iter()
            .filter(|s| s.present() && s.drop <= 0.0)
            .map(|s| (s.pos.x, s.faction))
            .collect()
    }

    /// Both armies call their spider down on a small skirmish, near the view.
    pub(super) fn start_spider_test(&mut self) {
        self.start_battle();
        self.sides[Faction::Player].coins = 1000.0;
        self.clan.experience = [SPIDER_UNLOCK_XP; 2];
        self.enemy_think_timer = 1.0e9;
        let middle = 1000.0;
        self.clan.camera = middle - HUD_BASE_WIDTH * 0.5;
        for (faction, front) in [(Faction::Player, middle - 140.0), (Faction::Enemy, middle + 140.0)] {
            for (i, kind) in [UnitKind::Guard, UnitKind::Runner, UnitKind::Archer]
                .into_iter()
                .enumerate()
            {
                self.units.push(Unit::new(
                    kind,
                    faction,
                    Vec2::new(front - faction.direction() * i as f32 * 60.0, 0.0),
                ));
            }
        }
        self.summon_hero(Faction::Player, WORLD_WIDTH, WORLD_HEIGHT);
        self.sides[Faction::Player].hero.pos.x = middle - 330.0;
        self.align_forest_units();
        // Called at the skirmish instead of the bases, to see them fight at once.
        for (faction, x) in [(Faction::Player, middle - 230.0), (Faction::Enemy, middle + 230.0)] {
            self.drop_spider(faction, x);
            self.sides[faction].spider_cooldown = SPIDER_SPELL_COOLDOWN;
        }
        // The Magias panel shows the spell recharging.
        self.clan.tab = CommandTab::Magic;
        self.clan.panel_open = true;
        self.clan.notice = "TESTE DA ARANHA: AS DUAS ARANHAS ENTRAM NA LUTA".into();
        self.clan.notice_time = 8.0;
    }
}

impl Difficulty {
    /// The enemy's spider recharges slower on easy and faster on hard.
    pub(super) fn spider_cooldown_scale(self) -> f32 {
        match self {
            Self::Scout => 1.6,
            Self::Warrior => 1.0,
            Self::Warlord => 0.75,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle() -> UnitesWar {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.enemy_think_timer = 1.0e9;
        game.clan.experience = [SPIDER_UNLOCK_XP; 2];
        game.clan.camera = 600.0;
        game
    }

    /// Drops a spider of `faction` at `x` and lets it land.
    fn landed(game: &mut UnitesWar, faction: Faction, x: f32) {
        game.drop_spider(faction, x);
        let index = game.spiders.len() - 1;
        game.spiders[index].drop = 0.0;
        game.update_impact(1.0);
        game.impact.sounds.clear();
    }

    fn spider(game: &UnitesWar, faction: Faction) -> &Spider {
        game.spiders.iter().find(|s| s.faction == faction).unwrap()
    }

    #[test]
    fn frames_are_transparent_and_the_bite_lands_on_a_sampled_image() {
        for png in DATA.idle.iter().chain(DATA.run).chain(DATA.attack).chain(DATA.death) {
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), DATA.pixels);
            assert_eq!(png[25], 6, "Spider frames must remain transparent");
        }
        for (times, frames) in [(DATA.attack_times, DATA.attack), (DATA.death_times, DATA.death)] {
            assert_eq!(times.len(), frames.len());
            assert!(times.windows(2).all(|p| p[0] < p[1]));
            assert_eq!((times[0], times.last()), (0.0, Some(&1.0)));
        }
        assert!(
            DATA.attack_times
                .iter()
                .any(|t| (t - DATA.hit_fraction).abs() < 0.00001)
        );
        assert_ne!(DATA.run[0], DATA.run[DATA.run.len() / 2]);
        const { assert!(DATA.attack_seconds < SPIDER_COOLDOWN && DATA.stride_height_ratio > 0.1) };
        assert_eq!(clip_frame(DATA.death_times, 9.0), DATA.death.len() - 1);
    }

    #[test]
    fn the_spell_needs_xp_recharges_and_allows_one_spider_per_side() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.select_spell(Spell::Spider);
        assert!(game.spiders.is_empty(), "locked without XP");
        game.clan.experience = [SPIDER_UNLOCK_XP; 2];
        game.select_spell(Spell::Spider);
        assert_eq!(game.clan.selected_spell, None, "it needs no target");
        let first = spider(&game, Faction::Player);
        assert_eq!(first.pos.x, UnitesWar::spawn_x(Faction::Player, WORLD_WIDTH), "at the base");
        assert!(!first.targetable(), "it cannot be hit on its thread");
        assert_eq!(game.spider_cooldown(Faction::Player), SPIDER_SPELL_COOLDOWN);
        assert!(game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::SpiderHiss));
        for side in game.sides.iter_mut() {
            side.spider_cooldown = 0.0;
        }
        assert!(!game.command(Order::Spider), "one spider at a time");
        assert!(game.summon_spider(Faction::Enemy), "the enemy has its own");
        assert_eq!(
            spider(&game, Faction::Enemy).pos.x,
            UnitesWar::spawn_x(Faction::Enemy, WORLD_WIDTH)
        );
        assert_eq!(game.clan.notice, "O INIMIGO INVOCOU UMA ARANHA GIGANTE!");
        game.update_spiders(DROP_SECONDS + 0.01);
        assert!(game.spider_at(Faction::Player).is_some() && game.spider_at(Faction::Enemy).is_some());
    }

    #[test]
    fn it_walks_to_the_enemy_and_bites_only_enemies() {
        let mut game = battle();
        landed(&mut game, Faction::Player, 700.0);
        game.units
            .push(Unit::new(UnitKind::Guard, Faction::Player, Vec2::new(690.0, 0.0)));
        game.units
            .push(Unit::new(UnitKind::Guard, Faction::Enemy, Vec2::new(950.0, 0.0)));
        game.align_forest_units();
        for _ in 0..200 {
            game.update_spiders(0.05);
        }
        let spider = spider(&game, Faction::Player);
        let reach = SPIDER_REACH + SPIDER_SIZE.x * 0.5 + UnitKind::Guard.stats().size.x * 0.5;
        assert!(
            spider.pos.x > 800.0 && (950.0 - spider.pos.x) <= reach + 0.01,
            "it walked up to the enemy"
        );
        assert!(game.units[1].health < game.units[1].max_health, "and bit it");
        assert_eq!(game.units[0].health, game.units[0].max_health, "but not its ally");
    }

    #[test]
    fn enemies_fight_it_and_the_killer_takes_the_bounty() {
        for owner in [Faction::Player, Faction::Enemy] {
            let mut game = battle();
            landed(&mut game, owner, 1000.0);
            let x = 1000.0 + owner.direction() * 90.0;
            game.units
                .push(Unit::new(UnitKind::Guard, owner.opposite(), Vec2::new(x, 0.0)));
            game.align_forest_units();
            for _ in 0..60 {
                game.update_units(0.05, WORLD_WIDTH);
            }
            assert!(spider(&game, owner).health < SPIDER_HEALTH, "the enemy troop strikes it");
            let guard = &game.units[0];
            assert!((guard.pos.x - 1000.0).abs() > SPIDER_SIZE.x * 0.5, "and stops at its body");
            let winner = owner.opposite();
            let coins = game.sides[winner].coins;
            let reputation = game.clan.reputation;
            game.damage_spider(owner, SPIDER_HEALTH, 0.1);
            game.collect_defeated_units();
            assert_eq!(game.sides[winner].coins, coins + SPIDER_BOUNTY);
            assert_eq!(game.clan.reputation > reputation, winner == Faction::Player);
            assert!(game.spider_at(owner).is_none(), "a dead spider is no target");
            game.update_impact(1.0);
            game.update_spiders(DATA.death_seconds);
            assert!(game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::Thud));
            game.update_spiders(corpse_seconds());
            assert!(game.spiders.is_empty());
        }
    }

    #[test]
    fn it_climbs_away_when_its_time_is_over() {
        let mut game = battle();
        landed(&mut game, Faction::Player, 1000.0);
        let coins = game.sides[Faction::Enemy].coins;
        game.update_spiders(SPIDER_LIFETIME + 0.01);
        assert!(game.spider_at(Faction::Player).is_none(), "untouchable on the way up");
        assert!(!game.spider_present(Faction::Player));
        game.update_spiders(DROP_SECONDS);
        assert!(game.spiders.is_empty());
        assert_eq!(game.sides[Faction::Enemy].coins, coins, "leaving pays nobody");
    }

    #[test]
    fn the_two_spiders_fight_each_other() {
        let mut game = battle();
        landed(&mut game, Faction::Player, 900.0);
        landed(&mut game, Faction::Enemy, 1150.0);
        for _ in 0..200 {
            game.update_spiders(0.05);
        }
        for faction in [Faction::Player, Faction::Enemy] {
            assert!(spider(&game, faction).health < SPIDER_HEALTH, "{faction:?} was bitten");
        }
    }

    #[test]
    fn the_hero_spells_and_cannons_hit_only_enemy_spiders() {
        for kind in HeroKind::ALL {
            let mut game = battle();
            game.clan.hero_kind = kind;
            game.summon_hero(Faction::Player, WORLD_WIDTH, WORLD_HEIGHT);
            game.sides[Faction::Player].hero.pos.x = 900.0;
            game.align_forest_units();
            landed(&mut game, Faction::Enemy, 1000.0);
            assert!(game.hero_in_combat(Faction::Player, WORLD_WIDTH), "the hero stops to shoot it");
            assert!(game.fire_hero(Faction::Player, WORLD_WIDTH));
            for _ in 0..60 {
                let active = game.arrows.len();
                game.update_arrows(0.05, WORLD_WIDTH, active);
            }
            let health = spider(&game, Faction::Enemy).health;
            assert!(health <= SPIDER_HEALTH - HERO_DAMAGE + 0.01, "{kind:?} shot it");
        }
        let mut game = battle();
        landed(&mut game, Faction::Player, 900.0);
        landed(&mut game, Faction::Enemy, 1000.0);
        assert!(game.cast_lightning(Faction::Player, Vec2::new(950.0, 300.0)));
        assert_eq!(spider(&game, Faction::Enemy).health, SPIDER_HEALTH - SPELL_DAMAGE);
        assert_eq!(
            spider(&game, Faction::Player).health,
            SPIDER_HEALTH,
            "the lightning spares our spider"
        );

        let mut game = battle();
        landed(&mut game, Faction::Enemy, 250.0);
        game.sides[Faction::Player].castle.attack_cooldown = 0.0;
        game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
        for _ in 0..100 {
            let active = game.cannonballs.len();
            game.update_cannonballs(0.05, active);
        }
        assert!(spider(&game, Faction::Enemy).health < SPIDER_HEALTH, "the tower shells it");
    }

    #[test]
    fn the_enemy_calls_its_spider_at_its_base_once_it_has_the_xp() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.units
            .push(Unit::new(UnitKind::Guard, Faction::Player, Vec2::new(900.0, 0.0)));
        game.align_forest_units();
        game.enemy_think_timer = 0.0;
        game.update_enemy_ai(0.01, WORLD_WIDTH);
        assert!(game.spiders.is_empty(), "not before it has the XP");
        game.clan.experience[1] = SPIDER_UNLOCK_XP;
        game.enemy_think_timer = 0.0;
        game.update_enemy_ai(0.01, WORLD_WIDTH);
        let spider = spider(&game, Faction::Enemy);
        assert_eq!(spider.pos.x, UnitesWar::spawn_x(Faction::Enemy, WORLD_WIDTH));
        assert!(game.spider_cooldown(Faction::Enemy) > 0.0);
    }

    #[test]
    fn a_new_battle_clears_spiders_and_cooldowns() {
        let mut game = UnitesWar::new();
        game.start_spider_test();
        assert_eq!(game.spiders.len(), 2);
        game.start_battle();
        assert!(game.spiders.is_empty());
        assert!(game.sides.0.iter().all(|side| side.spider_cooldown == 0.0));
    }
}

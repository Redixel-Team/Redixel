use super::*;

/// Damage of one cannonball to everyone in its blast, for the Fortaleza at
/// level 1; see tower_kinds.rs and tower_levels.rs.
pub(super) const CANNON_DAMAGE: f32 = 20.0;
/// Seconds between the Fortaleza's volleys, before upgrades.
pub(super) const CANNON_RELOAD: f32 = 1.25;

// Each kind's weapon and shot: see tools/build_tower_weapons.py.
include!("../../assets/torres/armas/armas.rs");
const BALL_SPEED: f32 = 330.0;
pub(super) const BLAST_RADIUS: f32 = 55.0;
const MULTISHOT_SPACING: f32 = 32.0;
/// Each weapon is drawn on a square canvas this wide, its pivot at the centre.
const WEAPON_CANVAS: f32 = 128.0;

/// How a projectile's frame is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProjectileFrames {
    /// One picture.
    Still,
    /// Frames turning in a loop as it flies: the mortar's stone.
    Spin,
    /// One frame per aim, like the weapon's: the ballista's bolt.
    Aim,
}

/// The weapon of every kind of tower at each aim, and its shot.
pub(super) struct WeaponSprites {
    weapons: [[TextureId; WEAPON_PNG[0].len()]; WEAPON_PNG.len()],
    shots:   [Vec<TextureId>; PROJECTILE_PNG.len()],
}

impl WeaponSprites {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        let mut load = |png: &[u8]| ctx.load_texture_filtered(png, TextureFilter::Linear);
        Self {
            weapons: WEAPON_PNG.map(|frames| frames.map(&mut load)),
            shots:   PROJECTILE_PNG.map(|frames| frames.iter().map(|png| load(png)).collect()),
        }
    }
}

/// The frame of a weapon aimed `angle` radians below the horizontal.
fn aim_frame(angle: f32) -> usize {
    ((angle.to_degrees() + 10.0) / 5.0).round().clamp(0.0, (WEAPON_PNG[0].len() - 1) as f32) as usize
}

impl TowerKind {
    /// Game pixels from the weapon's pivot to where its shots leave.
    pub(super) fn muzzle(self) -> f32 {
        WEAPON_MUZZLE[self.index()]
    }

    /// How high a shot climbs, as a share of the distance it travels: the
    /// mortar lobs its stones, the bombard its bombs.
    pub(super) fn shot_arc(self) -> f32 {
        match self {
            Self::Bastion => 0.32,
            Self::Bombard => 0.14,
            Self::Fortress | Self::Watchtower | Self::Sanctuary => 0.0,
        }
    }

    /// The blast's colours: its cloud, its bright core and its debris.
    pub(super) fn impact_colors(self) -> [(u8, u8, u8); 3] {
        match self {
            Self::Fortress | Self::Bombard => [(212, 128, 51), (255, 207, 109), (224, 171, 94)],
            Self::Bastion => [(150, 124, 86), (214, 192, 146), (112, 96, 70)],
            Self::Watchtower => [(176, 150, 104), (236, 222, 176), (138, 98, 56)],
            Self::Sanctuary => [(70, 190, 112), (196, 255, 208), (112, 226, 150)],
        }
    }
}

pub(super) struct Cannonball {
    pub(super) pos: Vec2,
    /// Where it left the weapon, for its arc and its angle.
    start:          Vec2,
    destination:    Vec2,
    faction:        Faction,
    /// The tower that fired it, which decides how it looks.
    kind:           TowerKind,
    /// Seconds in flight.
    age:            f32,
    pub(super) damage: f32,
    radius:         f32,
}

impl UnitesWar {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    pub(super) fn start_cannon_test(&mut self) {
        self.start_battle();
        self.sides[Faction::Player].coins = 1000.0;
        self.enemy_think_timer = 60.0;
        for faction in [Faction::Player, Faction::Enemy] {
            let x = Self::castle_x(faction, WORLD_WIDTH);
            for distance in [180.0, 210.0, 240.0] {
                self.units.push(Unit::new(
                    UnitKind::Guard,
                    faction.opposite(),
                    Vec2::new(x + faction.direction() * distance, 0.0),
                ));
            }
        }
        self.align_forest_units();
        self.clan.notice = "TESTE DOS CANHOES: ESPACO PAUSA | SETAS MOVEM A CAMERA".into();
        self.clan.notice_time = 10.0;
    }

    /// Where the barrel turns: at the opening of this army's kind of tower.
    pub(super) fn cannon_pivot(&self, faction: Faction, width: f32) -> Vec2 {
        let x = Self::castle_x(faction, width);
        let height = self.tower_kind(faction).cannon_height();
        Vec2::new(x + faction.direction() * 8.0, Self::ground_at(x) - height)
    }

    pub(super) fn update_castle_attack(&mut self, faction: Faction, dt: f32, width: f32) {
        let x = Self::castle_x(faction, width);
        let range = self.cannon_range(faction);
        let mut targets: Vec<_> = self
            .units
            .iter()
            .filter(|u| u.faction != faction && u.alive() && (u.pos.x - x).abs() <= range)
            .map(|u| u.pos)
            .collect();
        let chief = self.hero(faction.opposite());
        if chief.alive() && (chief.pos.x - x).abs() <= range {
            targets.push(chief.pos);
        }
        if let Some(pos) = self.spider_at(faction.opposite())
            && (pos.x - x).abs() <= range
        {
            targets.push(pos);
        }
        targets.sort_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()));
        let pivot = self.cannon_pivot(faction, width);
        let (damage, radius, reload) = (
            self.cannon_damage(faction),
            self.blast_radius(faction),
            self.cannon_reload(faction),
        );
        let castle = &mut self.sides[faction].castle;
        castle.attack_cooldown = (castle.attack_cooldown - dt).max(0.0);
        if castle.health <= 0.0 {
            return;
        }
        let Some(&destination) = targets.first() else {
            return;
        };
        let delta = destination - pivot;
        // Local angle is shared by the mirrored enemy barrel and its shot.
        castle.cannon_angle = delta.y.atan2(delta.x * faction.direction());
        if castle.attack_cooldown > 0.0 {
            return;
        }
        let direction = delta.normalise();
        let kind = castle.kind;
        let muzzle = pivot + direction * kind.muzzle().min(delta.length());
        let shot_count = 1 + castle.upgrades[TowerUpgrade::Multishot.index()] as usize + castle.skills.extra_shots;
        // Carga dupla: every third volley hits twice as hard.
        castle.volleys += 1;
        let damage = if castle.skills.heavy_volley && castle.volleys.is_multiple_of(skills::HEAVY_VOLLEY) {
            damage * 2.0
        } else {
            damage
        };
        for shot in 0..shot_count {
            // Fan out around the aimed position, even with only one enemy in range.
            // Follow the terrain so the spread lands along the battlefield.
            let offset = (shot as f32 - (shot_count - 1) as f32 * 0.5) * MULTISHOT_SPACING;
            let impact_x = (destination.x + offset * faction.direction()).clamp(0.0, width);
            let impact = Vec2::new(
                impact_x,
                destination.y + (Self::ground_at(impact_x) - Self::ground_at(destination.x)),
            );
            self.cannonballs.push(Cannonball {
                pos: muzzle,
                start: muzzle,
                destination: impact,
                faction,
                kind,
                age: 0.0,
                damage,
                radius,
            });
        }
        castle.attack_cooldown = reload;
    }

    pub(super) fn update_cannonballs(&mut self, dt: f32, active_count: usize) {
        // New shots do not consume time that elapsed before they were fired.
        let active: Vec<_> = self.cannonballs.drain(..active_count).collect();
        for mut ball in active {
            let delta = ball.destination - ball.pos;
            let travel = BALL_SPEED * dt.max(0.0);
            ball.age += dt.max(0.0);
            if delta.length() > travel {
                ball.pos += delta.normalise() * travel;
                self.cannonballs.push(ball);
                continue;
            }
            // Fixed impact point: targets can leave or enter the blast during flight.
            let skills = *self.skills(ball.faction);
            let mut dealt = 0.0;
            let mut hits = 0;
            for index in 0..self.units.len() {
                let unit = &self.units[index];
                if unit.faction != ball.faction && unit.alive() && (unit.pos - ball.destination).length() <= ball.radius
                {
                    dealt += ball.damage.min(unit.health);
                    hits += 1;
                    self.apply_damage(index, ball.damage, 0.18);
                    if skills.knockback {
                        // Abalo: the shot shoves the troop back toward its side.
                        let unit = &mut self.units[index];
                        unit.pos.x = Self::within_towers(unit.pos.x + ball.faction.direction() * skills::KNOCKBACK, WORLD_WIDTH);
                        unit.pos.y = Self::ground_at(unit.pos.x) - unit.size().y * 0.5;
                    }
                }
            }
            // Caçador de chefes: chiefs and spiders take more.
            let big = ball.damage * if skills.chief_bane { 1.0 + skills::CHIEF_BANE } else { 1.0 };
            let rival = ball.faction.opposite();
            if self.hero(rival).alive() && (self.hero(rival).pos - ball.destination).length() <= ball.radius {
                dealt += self.apply_hero_damage(rival, big, 0.18);
                hits += 1;
            }
            // The spider is wide: a shell anywhere near its body hits it.
            if self
                .spider_at(rival)
                .is_some_and(|pos| (pos - ball.destination).length() <= ball.radius + spider::SPIDER_SIZE.x * 0.4)
            {
                dealt += self.damage_spider(rival, big, 0.18);
                hits += 1;
            }
            if skills.bounty {
                self.add_coins(ball.faction, skills::BOUNTY * hits as f32);
            }
            let castle = &mut self.sides[ball.faction].castle;
            if skills.sap && castle.health > 0.0 {
                // Raiz sedenta: the tower drinks part of what it dealt.
                castle.health = (castle.health + dealt * skills::SAP).min(castle.max_health);
            }
            self.kick(ball.destination.x, 0.16, 0.0, Some(Sfx::Explosion));
            self.effects.push(AttackEffect {
                start:    ball.destination,
                end:      ball.destination,
                life:     0.38,
                max_life: 0.38,
                color:    Color::from_rgba8(244, 162, 66, 255),
                kind:     AttackEffectKind::TowerImpact {
                    radius: ball.radius,
                    weapon: ball.kind,
                },
            });
        }
    }

    pub(super) fn draw_cannon(
        &self,
        ctx: &mut dyn GameContext<Action>,
        foot: Vec2,
        scale: f32,
        castle: &Castle,
        faction: Faction,
    ) {
        let pivot = foot + Vec2::new(faction.direction() * 8.0, -castle.kind.cannon_height()) * scale;
        Self::ellipse(ctx, pivot, Vec2::new(12.0, 14.0) * scale, Color::from_rgba8(38, 39, 33, 255));
        if let Some(sprites) = &self.weapon_sprites {
            let frame = sprites.weapons[castle.kind.index()][aim_frame(castle.cannon_angle)];
            let size = Vec2::new(WEAPON_CANVAS * faction.direction(), WEAPON_CANVAS) * scale;
            ctx.draw_sprite_tinted(pivot - size * 0.5, size, frame, light::tint());
        }
    }

    pub(super) fn draw_cannonballs(&self, ctx: &mut dyn GameContext<Action>, scale: f32) {
        for ball in &self.cannonballs {
            let kind = ball.kind.index();
            let path = ball.destination - ball.start;
            let total = path.length().max(1.0);
            let done = (1.0 - (ball.destination - ball.pos).length() / total).clamp(0.0, 1.0);
            // A lobbed shot rises and falls over its straight path, which
            // alone decides where it lands.
            let lift = ball.kind.shot_arc() * total * 4.0 * done * (1.0 - done);
            let world = ball.pos - Vec2::new(0.0, lift);
            let center = Vec2::new(world.x - self.clan.camera, world.y) * scale;
            let direction = ball.faction.direction();
            if ball.kind == TowerKind::Sanctuary {
                // The orb leaves a fading green trail.
                let back = path.normalise() * -7.0;
                for i in 1..4 {
                    Self::ellipse(
                        ctx,
                        center + back * i as f32 * scale,
                        Vec2::splat((6.0 - i as f32) * scale),
                        Color::from_rgba8(96, 232, 150, (110 - i * 30) as u8),
                    );
                }
            }
            let Some(sprites) = &self.weapon_sprites else {
                Self::ellipse(ctx, center, Vec2::splat(5.0 * scale), Color::from_rgba8(37, 40, 41, 255));
                continue;
            };
            let frames = &sprites.shots[kind];
            let frame = match PROJECTILE_FRAMES[kind] {
                ProjectileFrames::Still => 0,
                ProjectileFrames::Spin => (ball.age * 14.0) as usize % frames.len(),
                ProjectileFrames::Aim => aim_frame(path.y.atan2(path.x * direction)).min(frames.len() - 1),
            };
            let size = Vec2::new(PROJECTILE_SIZE[kind] * direction, PROJECTILE_SIZE[kind]) * scale;
            ctx.draw_sprite_tinted(center - size * 0.5, size, frames[frame], light::tint());
            if ball.kind == TowerKind::Bombard && (ball.age * 18.0).sin() > -0.3 {
                // The fuse sputters.
                let spark = center + Vec2::new(4.6 * direction, -8.0) * scale;
                Self::ellipse(ctx, spark, Vec2::splat(2.2 * scale), Color::from_rgba8(255, 214, 92, 220));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(game: &mut UnitesWar, faction: Faction, x: f32) {
        game.units.push(Unit::new(
            UnitKind::Guard,
            faction,
            Vec2::new(x, UnitesWar::ground_at(x) - 20.0),
        ));
    }

    #[test]
    fn cannon_delays_damage_until_impact_and_splashes_only_nearby_enemies_once() {
        let mut game = UnitesWar::new();
        add(&mut game, Faction::Enemy, 220.0);
        add(&mut game, Faction::Enemy, 250.0);
        add(&mut game, Faction::Enemy, 290.0);
        add(&mut game, Faction::Player, 230.0);
        let health: Vec<_> = game.units.iter().map(|u| u.health).collect();
        game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
        assert_eq!(game.cannonballs.len(), 1);
        for (unit, before) in game.units.iter().zip(&health) {
            assert_eq!(unit.health, *before);
        }
        let ball = &game.cannonballs[0];
        let flight = (ball.destination - ball.pos).length() / BALL_SPEED;
        game.update_cannonballs(flight * 0.5, 1);
        assert_eq!(game.units[0].health, health[0]);
        game.update_cannonballs(flight * 0.5 + 0.001, 1);
        assert!(game.cannonballs.is_empty());
        assert_eq!(game.units[0].health, health[0] - CANNON_DAMAGE);
        assert_eq!(game.units[1].health, health[1] - CANNON_DAMAGE);
        assert_eq!(game.units[2].health, health[2]);
        assert_eq!(game.units[3].health, health[3]);
        game.update_cannonballs(1.0, 0);
        assert_eq!(game.units[0].health, health[0] - CANNON_DAMAGE);
    }

    #[test]
    fn cannon_aim_tracks_during_reload_and_muzzle_points_at_target() {
        for faction in [Faction::Player, Faction::Enemy] {
            let mut game = UnitesWar::new();
            let x = UnitesWar::castle_x(faction, WORLD_WIDTH) + faction.direction() * 170.0;
            add(&mut game, faction.opposite(), x);
            game.update_castle_attack(faction, 0.0, WORLD_WIDTH);
            let pivot = game.cannon_pivot(faction, WORLD_WIDTH);
            let ball = &game.cannonballs[0];
            assert!(((ball.pos - pivot).normalise() - (ball.destination - pivot).normalise()).length() < 0.0001);
            let old_angle = game.sides[faction].castle.cannon_angle;
            game.units[0].pos.x += faction.direction() * 40.0;
            game.update_castle_attack(faction, 0.01, WORLD_WIDTH);
            let angle = game.sides[faction].castle.cannon_angle;
            assert!((old_angle - angle).abs() > 0.01);
            assert_eq!(game.cannonballs.len(), 1);
        }
    }

    #[test]
    fn removed_target_does_not_redirect_shot_and_units_can_dodge_or_enter_blast() {
        let mut game = UnitesWar::new();
        add(&mut game, Faction::Enemy, 220.0);
        add(&mut game, Faction::Enemy, 500.0);
        game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
        let destination = game.cannonballs[0].destination;
        game.units.remove(0);
        let before = game.units[0].health;
        game.update_cannonballs(2.0, 1);
        assert_eq!(game.units[0].health, before);
        game.sides[Faction::Player].castle.attack_cooldown = 0.0;
        game.units[0].pos = destination;
        game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
        game.units[0].pos.x = 500.0;
        add(&mut game, Faction::Enemy, destination.x + 10.0);
        let newcomer = game.units[1].health;
        game.update_cannonballs(2.0, 1);
        assert_eq!(game.units[0].health, before);
        assert_eq!(game.units[1].health, newcomer - CANNON_DAMAGE);
    }

    #[test]
    fn upgraded_enemy_cannon_hits_hero_and_troops_but_not_allies() {
        let mut game = UnitesWar::new();
        game.sides[Faction::Enemy].castle.upgrades[TowerUpgrade::BlastArea.index()] = 2;
        let x = UnitesWar::castle_x(Faction::Enemy, WORLD_WIDTH) - 170.0;
        game.sides[Faction::Player].hero.summoned = true;
        game.sides[Faction::Player].hero.pos = Vec2::new(x, UnitesWar::ground_at(x) - 20.0);
        add(&mut game, Faction::Player, x - 20.0);
        add(&mut game, Faction::Enemy, x);
        let troop = game.units[0].health;
        let ally = game.units[1].health;
        game.update_castle_attack(Faction::Enemy, 0.0, WORLD_WIDTH);
        assert_eq!(game.cannonballs[0].destination, game.sides[Faction::Player].hero.pos);
        assert_eq!(game.sides[Faction::Player].hero.health, HERO_MAX_HEALTH);
        game.update_cannonballs(2.0, 1);
        assert_eq!(game.sides[Faction::Player].hero.health, HERO_MAX_HEALTH - CANNON_DAMAGE);
        assert_eq!(game.units[0].health, troop - CANNON_DAMAGE);
        assert_eq!(game.units[1].health, ally);
    }

    #[test]
    fn new_shots_wait_until_next_step_and_castles_respect_range_and_health() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.enemy_think_timer = 60.0;
        add(&mut game, Faction::Enemy, 220.0);
        let health = game.units[0].health;
        game.update_battle(0.5, WORLD_WIDTH, WORLD_HEIGHT);
        assert_eq!(game.cannonballs.len(), 1);
        assert_eq!(game.units[0].health, health);
        game.update_battle(0.5, WORLD_WIDTH, WORLD_HEIGHT);
        assert_eq!(game.units[0].health, health - CANNON_DAMAGE);
        game.reset();
        add(&mut game, Faction::Enemy, 500.0);
        game.update_castle_attack(Faction::Player, 1.0, WORLD_WIDTH);
        assert!(game.cannonballs.is_empty());
        game.units[0].pos.x = 220.0;
        game.sides[Faction::Player].castle.health = 0.0;
        game.update_castle_attack(Faction::Player, 1.0, WORLD_WIDTH);
        assert!(game.cannonballs.is_empty());
    }

    #[test]
    fn multishot_fires_full_spread_at_one_enemy_at_every_level() {
        for faction in [Faction::Player, Faction::Enemy] {
            for level in 0..=3 {
                let mut game = UnitesWar::new();
                game.sides[Faction::Player].coins = 5000.0;
                game.sides[Faction::Enemy].coins = 5000.0;
                for _ in 0..level {
                    assert!(game.buy_tower_upgrade(faction, TowerUpgrade::Multishot));
                }
                let x = UnitesWar::castle_x(faction, WORLD_WIDTH) + faction.direction() * 180.0;
                add(&mut game, faction.opposite(), x);
                let health = game.units[0].health;
                game.update_castle_attack(faction, 0.0, WORLD_WIDTH);
                let count = level + 1;
                assert_eq!(game.cannonballs.len(), count);
                assert_eq!(game.units[0].health, health);
                let muzzle = game.cannonballs[0].pos;
                for ball in &game.cannonballs {
                    assert_eq!(ball.pos, muzzle);
                    assert!((ball.destination.y - (UnitesWar::ground_at(ball.destination.x) - 20.0)).abs() < 0.001);
                }
                for pair in game.cannonballs.windows(2) {
                    let a = (pair[0].destination - muzzle).normalise();
                    let b = (pair[1].destination - muzzle).normalise();
                    assert!((a - b).length() > 0.01, "shots must travel in different directions");
                }
                let center = game.cannonballs.iter().map(|ball| ball.destination.x).sum::<f32>() / count as f32;
                assert!((center - x).abs() < 0.001);
                game.update_castle_attack(faction, 0.01, WORLD_WIDTH);
                assert_eq!(game.cannonballs.len(), count, "the whole volley shares one cooldown");
                game.update_cannonballs(0.01, count);
                assert_eq!(game.units[0].health, health);
                game.update_cannonballs(2.0, count);
                assert!(game.cannonballs.is_empty());
                assert_eq!(game.effects.len(), count);
                assert!(game.units[0].health < health);
            }
        }
    }

    #[test]
    fn multishot_spread_does_not_depend_on_extra_enemies_and_speed_changes_reload() {
        for faction in [Faction::Player, Faction::Enemy] {
            let mut game = UnitesWar::new();
            game.sides[Faction::Player].coins = 5000.0;
            game.sides[Faction::Enemy].coins = 5000.0;
            assert!(game.buy_tower_upgrade(faction, TowerUpgrade::Multishot));
            assert!(game.buy_tower_upgrade(faction, TowerUpgrade::AttackSpeed));
            let x = UnitesWar::castle_x(faction, WORLD_WIDTH);
            add(&mut game, faction.opposite(), x + faction.direction() * 150.0);
            game.update_castle_attack(faction, 0.0, WORLD_WIDTH);
            assert_eq!(game.cannonballs.len(), 2);
            assert_ne!(game.cannonballs[0].destination, game.cannonballs[1].destination);
            let destinations: Vec<_> = game.cannonballs.iter().map(|ball| ball.destination).collect();
            let reload = game.sides[faction].castle.attack_cooldown;
            assert!((reload - 1.25 / 1.2).abs() < 0.001);
            for distance in [180.0, 210.0] {
                add(&mut game, faction.opposite(), x + faction.direction() * distance);
            }
            game.cannonballs.clear();
            game.update_castle_attack(faction, reload, WORLD_WIDTH);
            assert_eq!(
                game.cannonballs.iter().map(|ball| ball.destination).collect::<Vec<_>>(),
                destinations
            );
            assert!(game.units.iter().all(|u| u.health == u.max_health));
        }
    }
    #[test]
    fn area_upgrade_affects_new_shots_and_matches_the_impact_effect() {
        let mut game = UnitesWar::new();
        add(&mut game, Faction::Enemy, 220.0);
        add(&mut game, Faction::Enemy, 280.0);
        let health = game.units[1].health;
        game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
        assert!(game.buy_tower_upgrade(Faction::Player, TowerUpgrade::BlastArea));
        game.update_cannonballs(2.0, 1);
        assert_eq!(game.units[1].health, health);
        game.update_castle_attack(Faction::Player, 2.0, WORLD_WIDTH);
        assert_eq!(game.cannonballs[0].radius, 70.0);
        game.update_cannonballs(2.0, 1);
        assert_eq!(game.units[1].health, health - CANNON_DAMAGE);
        assert_eq!(
            game.effects.last().unwrap().kind,
            AttackEffectKind::TowerImpact {
                radius: 70.0,
                weapon: TowerKind::Fortress,
            }
        );
    }

    #[test]
    fn every_kind_fires_its_own_shot_from_its_own_muzzle() {
        assert_eq!(WEAPON_PNG.len(), TowerKind::ALL.len());
        assert_eq!(PROJECTILE_PNG.len(), TowerKind::ALL.len());
        assert_eq!(TowerKind::Fortress.muzzle(), 46.4, "the cannon keeps its numbers");
        for kind in TowerKind::ALL {
            assert!(!PROJECTILE_PNG[kind.index()].is_empty());
            assert!((10.0..=WEAPON_CANVAS * 0.5).contains(&kind.muzzle()), "{}", kind.name());
            if PROJECTILE_FRAMES[kind.index()] == ProjectileFrames::Aim {
                assert_eq!(PROJECTILE_PNG[kind.index()].len(), WEAPON_PNG[0].len());
            }
            let mut game = UnitesWar::new();
            game.clan.tower_kind = kind;
            game.start_battle();
            let x = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH) + 180.0;
            add(&mut game, Faction::Enemy, x);
            game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
            let ball = &game.cannonballs[0];
            assert_eq!(ball.kind, kind);
            let pivot = game.cannon_pivot(Faction::Player, WORLD_WIDTH);
            assert!(((ball.pos - pivot).length() - kind.muzzle()).abs() < 0.01);
            game.update_cannonballs(5.0, 1);
            assert_eq!(
                game.effects.last().unwrap().kind,
                AttackEffectKind::TowerImpact {
                    radius: kind.stats().blast_radius,
                    weapon: kind,
                }
            );
        }
        assert!(TowerKind::Bastion.shot_arc() > TowerKind::Bombard.shot_arc());
        assert_eq!(TowerKind::Watchtower.shot_arc(), 0.0, "the bolt flies straight");
    }

    #[test]
    fn weapons_turn_through_every_frame_of_their_aim() {
        assert_eq!(aim_frame((-10.0_f32).to_radians()), 0);
        assert_eq!(aim_frame(0.0), 2);
        assert_eq!(aim_frame(90.0_f32.to_radians()), 20);
        assert_eq!(aim_frame(-1.0), 0);
        assert_eq!(aim_frame(3.0), 20);
    }

    #[test]
    fn pause_freezes_flight_and_reset_clears_projectiles() {
        let mut game = UnitesWar::new();
        game.start_battle();
        add(&mut game, Faction::Enemy, 220.0);
        game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
        let pos = game.cannonballs[0].pos;
        game.clan.paused = true;
        game.update_battle(1.0, WORLD_WIDTH, WORLD_HEIGHT);
        assert_eq!(game.cannonballs[0].pos, pos);
        game.reset();
        assert!(game.cannonballs.is_empty());
    }
}

use super::*;

pub(super) const WORLD_WIDTH: f32 = 2400.0;
pub(super) const WORLD_HEIGHT: f32 = 540.0;
pub(super) const HERO_UNLOCK_XP: f32 = 650.0;
pub(super) const METEOR_UNLOCK_XP: f32 = 1250.0;
pub(super) const METEOR_RADIUS: f32 = 160.0;
pub(super) const METEOR_DAMAGE: f32 = 170.0;
pub(super) const METEOR_TOWER_DAMAGE: f32 = 100.0;
pub(super) const METEOR_COOLDOWN: f32 = 32.0;
pub(super) const FURY_DURATION: f32 = 8.0;
pub(super) const FURY_COOLDOWN: f32 = 28.0;
pub(super) const POPULATION_CAP: usize = 20;
/// Each level of Research::Dragon makes the dragon this much taller and
/// wider (and longer in reach)...
pub(super) const DRAGON_GROWTH_PER_LEVEL: f32 = 0.15;
/// ...and adds this share of its health and damage.
pub(super) const DRAGON_POWER_PER_LEVEL: f32 = 0.25;

/// A dragon's size and reach at a Research::Dragon level, over its kind's.
pub(super) fn dragon_growth(level: u8) -> f32 {
    1.0 + level as f32 * DRAGON_GROWTH_PER_LEVEL
}

/// A dragon's health and damage at a Research::Dragon level, over its kind's.
pub(super) fn dragon_power(level: u8) -> f32 {
    1.0 + level as f32 * DRAGON_POWER_PER_LEVEL
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Difficulty {
    Scout,
    #[default]
    Warrior,
    Warlord,
}

impl Difficulty {
    pub(super) const ALL: [Self; 3] = [Self::Scout, Self::Warrior, Self::Warlord];
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Scout => "BATEDOR",
            Self::Warrior => "GUERREIRO",
            Self::Warlord => "SENHOR DA GUERRA",
        }
    }
    pub(super) fn income(self) -> f32 {
        match self {
            Self::Scout => 0.72,
            Self::Warrior => 1.0,
            Self::Warlord => 1.3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CommandTab {
    #[default]
    Army,
    Research,
    Magic,
    Tower,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Research {
    Weapons,
    Armor,
    /// The dragon's own: it grows, and gains health and damage. Locked
    /// until the dragon is.
    Dragon,
}

impl Research {
    pub(super) const ALL: [Self; 3] = [Self::Weapons, Self::Armor, Self::Dragon];
    pub(super) fn index(self) -> usize {
        self as usize
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Weapons => "ARMAS",
            Self::Armor => "ARMADURA",
            Self::Dragon => "DRAGAO",
        }
    }
    pub(super) fn description(self) -> &'static str {
        match self {
            Self::Weapons => "+20% DE DANO POR NIVEL",
            Self::Armor => "+20% DE VIDA POR NIVEL",
            Self::Dragon => "SO PARA O DRAGAO: +15% DE TAMANHO E +25% DE VIDA E DANO POR NIVEL",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spell {
    Lightning,
    Meteor,
    /// Calls a giant spider down to fight for the army; see spider.rs.
    Spider,
}

impl Spell {
    pub(super) fn unlock_xp(self) -> f32 {
        match self {
            Self::Lightning => 0.0,
            Self::Meteor => METEOR_UNLOCK_XP,
            Self::Spider => spider::SPIDER_UNLOCK_XP,
        }
    }
}

pub(super) struct ClanWar {
    pub(super) experience:      [f32; 2],
    pub(super) reputation:      u32,
    pub(super) difficulty:      Difficulty,
    /// The battlefield, chosen before the battle.
    pub(super) stage:           Stage,
    /// The player's chief, chosen before the battle.
    pub(super) hero_kind:       HeroKind,
    /// The rival army's chief.
    pub(super) rival_hero_kind: HeroKind,
    /// The player's tower, chosen before the battle, and the rival's. The
    /// battle's XP goes to the level of the player's kind.
    pub(super) tower_kind:       TowerKind,
    pub(super) rival_tower_kind: TowerKind,
    pub(super) camera:          f32,
    pub(super) elapsed:         f32,
    pub(super) tab:             CommandTab,
    pub(super) panel_open:      bool,
    pub(super) selected_spell:  Option<Spell>,

    pub(super) paused:      bool,
    pub(super) notice:      String,
    pub(super) notice_time: f32,
}

impl Default for ClanWar {
    fn default() -> Self {
        Self {
            experience:      [0.0; 2],
            reputation:      0,
            difficulty:      Difficulty::default(),
            stage:           Stage::default(),
            hero_kind:       HeroKind::default(),
            rival_hero_kind: HeroKind::default(),
            tower_kind:       TowerKind::default(),
            rival_tower_kind: TowerKind::default(),
            camera:          CAMERA_MIN,
            elapsed:         0.0,
            tab:             CommandTab::Army,
            panel_open:      false,
            selected_spell:  None,

            paused:      false,
            notice:      "RECRUTE GOBLINS. DESTRUA A TORRE RIVAL.".into(),
            notice_time: 8.0,
        }
    }
}

impl UnitKind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Runner => "SAQUEADOR",
            Self::Guard => "GUARDIAO",
            Self::Archer => "ARQUEIRO",
            Self::Brute => "OGRO",
            Self::Knight => "CAVALEIRO",
            Self::Dragon => "DRAGAO",
        }
    }
    pub(super) fn unlock_xp(self) -> f32 {
        match self {
            Self::Runner | Self::Guard => 0.0,
            Self::Archer => 300.0,
            Self::Brute => 900.0,
            Self::Knight => 600.0,
            // The most of any troop or spell: a battle has to be well along.
            Self::Dragon => 2800.0,
        }
    }
    pub(super) fn population(self) -> usize {
        match self {
            Self::Dragon => 5,
            Self::Brute => 3,
            Self::Guard | Self::Knight => 2,
            _ => 1,
        }
    }
}

impl UnitesWar {
    pub(super) fn faction_index(faction: Faction) -> usize {
        if faction == Faction::Player { 0 } else { 1 }
    }

    pub(super) fn population(&self, faction: Faction) -> usize {
        self.units
            .iter()
            .filter(|unit| unit.faction == faction && unit.alive())
            .map(|unit| unit.kind.population())
            .sum::<usize>()
            + self.sides[faction]
                .recruit_queue
                .iter()
                .map(|kind| kind.population())
                .sum::<usize>()
    }

    pub(super) fn unit_unlocked(&self, kind: UnitKind, faction: Faction) -> bool {
        self.clan.experience[Self::faction_index(faction)] >= kind.unlock_xp()
    }

    pub(super) fn announce(&mut self, text: impl Into<String>) {
        self.clan.notice = text.into();
        self.clan.notice_time = 3.5;
    }

    pub(super) fn research_level(&self, faction: Faction, research: Research) -> u8 {
        self.sides[faction].research[research.index()]
    }

    pub(super) fn faction_research_cost(&self, faction: Faction, research: Research) -> f32 {
        let level = self.research_level(faction, research) as f32;
        let base = match research {
            Research::Dragon => 350.0 + level * 250.0,
            Research::Weapons | Research::Armor => 100.0 + level * 110.0,
        };
        // Raízes do saber, from the tower's tree.
        base * (1.0 - self.skills(faction).research_discount)
    }

    pub(super) fn research_cost(&self, research: Research) -> f32 {
        self.faction_research_cost(Faction::Player, research)
    }

    pub(super) fn buy_faction_research(&mut self, faction: Faction, research: Research) -> bool {
        let level = self.research_level(faction, research);
        let cost = self.faction_research_cost(faction, research);
        if self.state != BattleState::Playing
            || self.clan.paused
            || level >= 3
            || self.sides[faction].coins < cost
            || (research == Research::Dragon && !self.unit_unlocked(UnitKind::Dragon, faction))
        {
            return false;
        }
        let side = &mut self.sides[faction];
        side.coins -= cost;
        side.research[research.index()] += 1;
        if research == Research::Armor {
            let ratio = (1.0 + (level + 1) as f32 * 0.2) / (1.0 + level as f32 * 0.2);
            for unit in self
                .units
                .iter_mut()
                .filter(|unit| unit.faction == faction && unit.alive())
            {
                unit.max_health *= ratio;
                unit.health *= ratio;
            }
        }
        if research == Research::Dragon {
            // The dragons already in the field grow at once.
            let ratio = dragon_power(level + 1) / dragon_power(level);
            for unit in self
                .units
                .iter_mut()
                .filter(|unit| unit.faction == faction && unit.alive() && unit.kind == UnitKind::Dragon)
            {
                unit.max_health *= ratio;
                unit.health *= ratio;
                unit.growth = dragon_growth(level + 1);
            }
        }
        if faction == Faction::Player {
            self.announce(match research {
                Research::Dragon => format!("DRAGOES CRESCERAM - NIVEL {}", level + 1),
                _ => format!("{} MELHORADA", research.name()),
            });
        }
        true
    }

    pub(super) fn ground_at(x: f32) -> f32 {
        // A valley between the two strongholds; independent of window resolution.
        337.0 - 45.0 * (x / WORLD_WIDTH * std::f32::consts::TAU).cos()
    }

    pub(super) fn align_forest_units(&mut self) {
        for unit in &mut self.units {
            unit.pos.y = Self::ground_at(unit.pos.x) - unit.size().y * 0.5;
        }
        for hero in self.sides.iter_mut().map(|side| &mut side.hero) {
            hero.pos.y = Self::ground_at(hero.pos.x) - HERO_SIZE.y * 0.5;
        }
    }

    pub(super) fn view_scale(width: f32, height: f32) -> f32 {
        (width / HUD_BASE_WIDTH).min(height / HUD_BASE_HEIGHT).max(0.1)
    }

    pub(super) fn screen_to_world(&self, point: Vec2, width: f32, height: f32) -> Vec2 {
        point / Self::view_scale(width, height) + Vec2::new(self.clan.camera, 0.0)
    }

    pub(super) fn move_camera(&mut self, delta: f32, width: f32, height: f32) {
        let visible = width / Self::view_scale(width, height);
        self.clan.camera = (self.clan.camera + delta).clamp(CAMERA_MIN, (WORLD_WIDTH - visible).max(CAMERA_MIN));
    }

    pub(super) fn select_spell(&mut self, spell: Spell) {
        let xp = spell.unlock_xp();
        let cooldown = match spell {
            Spell::Lightning => self.sides[Faction::Player].lightning_cooldown,
            Spell::Meteor => self.sides[Faction::Player].meteor_cooldown,
            Spell::Spider => self.spider_cooldown(Faction::Player),
        };
        if self.clan.experience[0] < xp {
            self.announce(format!("REQUER {} XP", xp as u32));
            return;
        }
        if cooldown > 0.0 {
            self.announce("MAGIA RECARREGANDO");
            return;
        }
        if spell == Spell::Spider {
            // No target: the spider comes down at the base at once.
            self.clan.selected_spell = None;
            self.command(Order::Spider);
            return;
        }
        self.clan.selected_spell = if self.clan.selected_spell == Some(spell) {
            None
        } else {
            Some(spell)
        };
    }

    /// Casts the spell chosen in the Magias panel at the clicked point.
    pub(super) fn cast_selected_spell(&mut self, target: Vec2) -> bool {
        let order = match self.clan.selected_spell {
            Some(Spell::Lightning) => Order::Lightning(target.x),
            Some(Spell::Meteor) => Order::Meteor(target.x),
            _ => return false,
        };
        let success = self.command(order);
        if success {
            self.clan.selected_spell = None;
        }
        success
    }

    /// `faction` drops a meteor at `x`: it hurts the other army and its tower.
    pub(super) fn cast_meteor(&mut self, faction: Faction, x: f32) -> bool {
        if self.sides[faction].meteor_cooldown > 0.0
            || self.clan.experience[Self::faction_index(faction)] < METEOR_UNLOCK_XP
        {
            return false;
        }
        let rival = faction.opposite();
        let target = Vec2::new(x, Self::ground_at(x) - 24.0);
        let targets: Vec<usize> = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.alive() && u.faction == rival && (u.pos.x - target.x).abs() < METEOR_RADIUS)
            .map(|(i, _)| i)
            .collect();
        // The damage numbers and the shake wait for the rock to land.
        let landing = 0.65 * 0.55;
        for index in targets {
            let (pos, health) = (self.units[index].pos, self.units[index].health);
            self.apply_damage(index, METEOR_DAMAGE, 0.3);
            let dealt = METEOR_DAMAGE.min(health);
            self.float_number(pos - Vec2::new(0.0, 26.0), dealt, Color::from_rgba8(255, 176, 86, 255), landing);
        }
        if let Some(pos) = self.spider_at(rival)
            && (pos.x - target.x).abs() < METEOR_RADIUS
        {
            let dealt = self.damage_spider(rival, METEOR_DAMAGE, 0.3);
            self.float_number(pos - Vec2::new(0.0, 40.0), dealt, Color::from_rgba8(255, 176, 86, 255), landing);
        }
        let pos = self.hero(rival).pos;
        if self.hero(rival).alive() && (pos.x - target.x).abs() < METEOR_RADIUS {
            let dealt = self.apply_hero_damage(rival, METEOR_DAMAGE, 0.3);
            self.float_number(pos - Vec2::new(0.0, 30.0), dealt, Color::from_rgba8(255, 176, 86, 255), landing);
        }
        self.kick_later(landing, target.x, 0.7, 0.09, Some(Sfx::Explosion));
        if (Self::castle_x(rival, WORLD_WIDTH) - target.x).abs() < METEOR_RADIUS {
            self.damage_castle(rival, METEOR_TOWER_DAMAGE);
        }
        // The rock falls from the caster's side of the sky.
        let fall = Vec2::new(-180.0 * faction.direction(), -370.0);
        self.effects.push(AttackEffect {
            start:    target + fall,
            end:      target,
            life:     0.65,
            max_life: 0.65,
            color:    Color::from_rgba8(255, 158, 53, 255),
            kind:     AttackEffectKind::Meteor,
        });
        self.sides[faction].meteor_cooldown = METEOR_COOLDOWN;
        true
    }

    pub(super) fn cast_fury(&mut self, faction: Faction) -> bool {
        let side = &mut self.sides[faction];
        if !side.hero.alive() || side.fury_cooldown > 0.0 {
            return false;
        }
        let rage = side.growth.fury_bonus();
        side.fury_time = FURY_DURATION + 3.0 * rage;
        side.fury_cooldown = FURY_COOLDOWN - 5.0 * rage;
        self.announce(match faction {
            Faction::Player => "GRITO DE GUERRA! DANO DO CHEFE DOBRADO",
            Faction::Enemy => "GRITO DE GUERRA DO CHEFE INIMIGO!",
        });
        true
    }

    pub(super) fn update_clan(&mut self, dt: f32) {
        self.clan.elapsed += dt;
        self.clan.notice_time = (self.clan.notice_time - dt).max(0.0);
        for faction in [Faction::Player, Faction::Enemy] {
            let side = &mut self.sides[faction];
            side.fury_time = (side.fury_time - dt).max(0.0);
            side.fury_cooldown = (side.fury_cooldown - dt).max(0.0);
            if !side.hero.summoned || side.hero.alive() {
                continue;
            }
            side.hero_respawn += dt;
            if side.hero_respawn >= HERO_RETURN_COOLDOWN {
                self.sides[faction].hero = self.new_hero(faction);
                self.sides[faction].hero_respawn = 0.0;
                if faction == Faction::Player {
                    self.announce("O CHEFE SE RECUPEROU. CONVOQUE COM 5.");
                }
            }
        }
    }
}

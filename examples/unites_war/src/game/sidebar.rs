use super::*;

#[derive(Clone, Copy)]
pub(super) struct UiIcons {
    sword:  TextureId,
    shield: TextureId,
    lock:   TextureId,
}

impl UiIcons {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        Self {
            sword:  ctx.load_texture_filtered(include_bytes!("../../assets/interface/icones/sword.png"), TextureFilter::Linear),
            shield: ctx
                .load_texture_filtered(include_bytes!("../../assets/interface/icones/shield.png"), TextureFilter::Linear),
            lock:   ctx.load_texture_filtered(include_bytes!("../../assets/interface/icones/lock.png"), TextureFilter::Linear),
        }
    }
}

/// Square cards in the column at the left edge.
const CARD: f32 = 38.0;
const CARD_GAP: f32 = 4.0;
const COLUMN_WIDTH: f32 = LEFT_STRIP_WIDTH;
/// How close to either side of the screen the mouse pans the battle.
const EDGE_PAN: f32 = 40.0;

/// The bar of gold, XP and population across the top.
const TOP_BAR_HEIGHT: f32 = 38.0;
const CATEGORY_STEP: f32 = 46.0;

const CATEGORIES: [(CommandTab, &str, &str); 4] = [
    (CommandTab::Army, "TROPAS", "RECRUTE UNIDADES PARA O CAMPO DE BATALHA."),
    (CommandTab::Research, "MELHORIAS", "MELHORE AS ARMAS E A ARMADURA DAS TROPAS, E FACA O DRAGAO CRESCER."),
    (CommandTab::Magic, "MAGIAS", "SELECIONE UMA MAGIA E CLIQUE NO CAMPO."),
    (CommandTab::Tower, "TORRE", "MELHORE A ARMA, O REPARO E A VIDA DA TORRE."),
];

enum Command {
    Recruit(UnitKind),
    Research(Research),
    Tower(TowerUpgrade),
    Spell(Spell),
}

/// The window that describes whatever the mouse is over.
struct Tooltip {
    title:  String,
    /// A price, level or cooldown; may be empty.
    status: String,
    detail: String,
}

struct Card {
    title:    String,
    status:   String,
    detail:   String,
    key:      &'static str,
    /// The small number in the corner: a price, a level or a cooldown.
    badge:    String,
    enabled:  bool,
    portrait: Option<(UnitKind, bool)>,
    command:  Command,
}

fn gold() -> Color {
    Color::from_rgba8(230, 199, 123, 255)
}
fn text_color() -> Color {
    Color::from_rgba8(213, 210, 175, 255)
}

impl UnitesWar {
    pub(super) fn toggle_sidebar(&mut self, tab: CommandTab) {
        self.clan.panel_open = !self.clan.panel_open || self.clan.tab != tab;
        self.clan.tab = tab;
        self.clan.selected_spell = None;
    }
    /// The framed strip of round category buttons at the bottom left, beside
    /// the column of cards.
    fn category_bar_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let count = CATEGORIES.len() as f32;
        (
            Vec2::new(COLUMN_WIDTH * s, height - 52.0 * s),
            Vec2::new(8.0 + count * CATEGORY_STEP, 48.0) * s,
        )
    }

    /// The square around one round category button.
    pub(super) fn sidebar_tab_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (bar, _) = Self::category_bar_rect(width, height);
        (
            bar + Vec2::new(4.0 + index as f32 * CATEGORY_STEP + 3.0, 4.0) * s,
            Vec2::splat(40.0 * s),
        )
    }

    /// The iron strip down the left edge, under the top bar, that holds the
    /// open category's cards. It stays on screen with every category closed.
    pub(super) fn command_panel_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let top = TOP_BAR_HEIGHT * s;
        (Vec2::new(0.0, top), Vec2::new(COLUMN_WIDTH * s, height - top))
    }

    /// Card `index` of the open category: the first at the bottom, like the
    /// keys 1 to 4 counting up.
    pub(super) fn button_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let y = 8.0 + index as f32 * (CARD + CARD_GAP) + CARD;
        (
            Vec2::new((COLUMN_WIDTH - CARD) * 0.5 * s, height - y * s),
            Vec2::splat(CARD * s),
        )
    }

    /// The training queue sits above the minimap, clear of the hero bar.
    fn recruit_queue_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        (Vec2::new(width - 248.0 * s, height - 66.0 * s), Vec2::new(240.0, 27.0) * s)
    }

    pub(super) fn minimap_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        (Vec2::new(width - 248.0 * s, height - 36.0 * s), Vec2::new(240.0, 28.0) * s)
    }

    /// Where the mouse pans the battle: -1 to the left, 1 to the right, 0 to
    /// hold. Near either side of the field it pans, and so does the iron
    /// strip on the left, except over its cards.
    pub(super) fn edge_pan(&self, mouse: Vec2, width: f32, height: f32) -> f32 {
        let s = Self::view_scale(width, height);
        if mouse.x < 0.0 || mouse.x > width || mouse.y <= TOP_BAR_HEIGHT * s || mouse.y >= height {
            return 0.0;
        }
        let over_card = self.clan.panel_open
            && (0..self.sidebar_cards().len()).any(|i| {
                let (p, z) = Self::button_rect(i, width, height);
                Self::point_in_rect(mouse, p, z)
            });
        let field = self.is_battlefield_point(mouse, width, height);
        let strip = COLUMN_WIDTH * s;
        if (mouse.x < strip && !over_card) || (mouse.x < strip + EDGE_PAN * s && field) {
            -1.0
        } else if mouse.x > width - EDGE_PAN * s && field {
            1.0
        } else {
            0.0
        }
    }

    pub(super) fn is_battlefield_point(&self, point: Vec2, width: f32, height: f32) -> bool {
        let s = Self::view_scale(width, height);
        if point.x < 0.0 || point.x > width || point.y <= 38.0 * s || point.y >= height {
            return false;
        }
        let mut rects = vec![
            Self::minimap_rect(width, height),
            Self::category_bar_rect(width, height),
            Self::command_panel_rect(width, height),
        ];
        rects.extend(self.hero_bar_rects(width, height));
        if !self.sides[Faction::Player].recruit_queue.is_empty() {
            rects.push(Self::recruit_queue_rect(width, height));
        }
        !rects.into_iter().any(|(p, z)| Self::point_in_rect(point, p, z))
    }

    fn command_locked(&self, command: &Command) -> bool {
        match command {
            Command::Recruit(kind) => !self.unit_unlocked(*kind, Faction::Player),
            Command::Research(Research::Dragon) => !self.unit_unlocked(UnitKind::Dragon, Faction::Player),
            Command::Spell(spell) => self.clan.experience[0] < spell.unlock_xp(),
            _ => false,
        }
    }

    pub(super) fn draw_lock_icon(&self, ctx: &mut dyn GameContext<Action>, center: Vec2, size: f32) {
        if let Some(icons) = self.ui_icons {
            ctx.draw_sprite(center - Vec2::splat(size * 0.5), Vec2::splat(size), icons.lock);
        }
    }

    fn sidebar_cards(&self) -> Vec<Card> {
        match self.clan.tab {
            CommandTab::Army => UnitKind::ALL
                .into_iter()
                .enumerate()
                .map(|(i, kind)| {
                    let unlocked = self.unit_unlocked(kind, Faction::Player);
                    Card {
                        title:    kind.name().into(),
                        status:   if unlocked {
                            format!("{} OURO", kind.stats().cost as u32)
                        } else {
                            format!("{} XP", kind.unlock_xp() as u32)
                        },
                        detail:   format!(
                            "{} VIDA   {} DANO   {} POPULACAO",
                            kind.stats().health as u32,
                            kind.stats().damage as u32,
                            kind.population()
                        ),
                        key:      ["1", "2", "3", "4", "6", "7"][i],
                        badge:    if unlocked {
                            format!("{}", kind.stats().cost as u32)
                        } else {
                            String::new()
                        },
                        enabled:  unlocked
                            && self.sides[Faction::Player].coins >= kind.stats().cost
                            && self.population(Faction::Player) + kind.population() <= POPULATION_CAP,
                        portrait: Some((kind, false)),
                        command:  Command::Recruit(kind),
                    }
                })
                .collect(),
            CommandTab::Research => {
                let cards: Vec<_> = Research::ALL
                    .into_iter()
                    .map(|research| Card {
                        title:    research.name().into(),
                        status:   if self.command_locked(&Command::Research(research)) {
                            format!("{} XP", UnitKind::Dragon.unlock_xp() as u32)
                        } else if self.sides[Faction::Player].research[research.index()] >= 3 {
                            "MAXIMO".into()
                        } else {
                            format!(
                                "{} OURO - NV {}",
                                self.research_cost(research) as u32,
                                self.sides[Faction::Player].research[research.index()] + 1
                            )
                        },
                        detail:   research.description().into(),
                        key:      "",
                        badge:    format!("{}", self.sides[Faction::Player].research[research.index()]),
                        enabled:  !self.command_locked(&Command::Research(research))
                            && self.sides[Faction::Player].research[research.index()] < 3
                            && self.sides[Faction::Player].coins >= self.research_cost(research),
                        // The dragon's own research shows the dragon.
                        portrait: (research == Research::Dragon).then_some((UnitKind::Dragon, false)),
                        command:  Command::Research(research),
                    })
                    .collect();
                cards
            }
            CommandTab::Tower => TowerUpgrade::ALL
                .into_iter()
                .map(|upgrade| {
                    let level = self.tower_level(Faction::Player, upgrade);
                    let cost = self.tower_upgrade_cost(Faction::Player, upgrade);
                    Card {
                        title:    upgrade.name().into(),
                        status:   if level >= 3 {
                            "MAXIMO".into()
                        } else {
                            format!("{} OURO - NV {}", cost as u32, level + 1)
                        },
                        detail:   upgrade.description().into(),
                        key:      "",
                        badge:    format!("{level}"),
                        enabled:  level < 3 && self.sides[Faction::Player].coins >= cost,
                        portrait: None,
                        command:  Command::Tower(upgrade),
                    }
                })
                .collect(),
            CommandTab::Magic => [
                (
                    "RAIO",
                    "Q",
                    self.sides[Faction::Player].lightning_cooldown,
                    Spell::Lightning,
                    "DANO EM AREA. SELECIONE E CLIQUE NO CAMPO.",
                ),
                (
                    "METEORO",
                    "E",
                    self.sides[Faction::Player].meteor_cooldown,
                    Spell::Meteor,
                    "EXPLOSAO EM AREA. TAMBEM ATINGE A TORRE.",
                ),
                (
                    "ARANHA",
                    "S",
                    self.spider_cooldown(Faction::Player),
                    Spell::Spider,
                    "INVOCA UMA ARANHA GIGANTE NA BASE. ELA LUTA POR 40 S.",
                ),
            ]
            .into_iter()
            .map(|(title, key, cooldown, spell, detail)| Card {
                title: title.into(),
                status: if self.clan.experience[0] < spell.unlock_xp() {
                    format!("{} XP", spell.unlock_xp() as u32)
                } else if cooldown > 0.0 {
                    format!("{} S", cooldown.ceil() as u32)
                } else {
                    "PRONTO".into()
                },
                detail: detail.into(),
                key,
                badge: if cooldown > 0.0 && self.clan.experience[0] >= spell.unlock_xp() {
                    format!("{}", cooldown.ceil() as u32)
                } else {
                    String::new()
                },
                enabled: self.clan.experience[0] >= spell.unlock_xp() && cooldown <= 0.0,
                portrait: None,
                command: Command::Spell(spell),
            })
            .collect(),
        }
    }

    pub(super) fn handle_war_click(&mut self, mouse: Vec2, width: f32, height: f32) {
        if self.state != BattleState::Playing {
            // A click meant for the battle must not skip the end screen.
            if self
                .report
                .as_ref()
                .is_none_or(|report| report.shown >= END_SCREEN_INPUT_DELAY)
            {
                self.click();
                self.reset();
            }
            return;
        }
        let (p, z) = Self::minimap_rect(width, height);
        if Self::point_in_rect(mouse, p, z) {
            let s = Self::view_scale(width, height);
            self.clan.camera = (mouse.x - p.x - 4.0 * s) / (z.x - 8.0 * s) * WORLD_WIDTH - width / s * 0.5;
            self.move_camera(0.0, width, height);
            return;
        }
        for (i, (tab, _, _)) in CATEGORIES.into_iter().enumerate() {
            let (p, z) = Self::sidebar_tab_rect(i, width, height);
            if Self::point_in_rect(mouse, p, z) {
                self.click();
                self.toggle_sidebar(tab);
                return;
            }
        }
        if self.handle_hero_bar_click(mouse, width, height) || self.clan.paused {
            return;
        }
        if self.clan.panel_open {
            for (i, card) in self.sidebar_cards().into_iter().enumerate() {
                let (p, z) = Self::button_rect(i, width, height);
                if !Self::point_in_rect(mouse, p, z) {
                    continue;
                }
                self.click();
                if self.command_locked(&card.command) {
                    self.announce(format!("{} - {}", card.title, card.status));
                    return;
                }
                match card.command {
                    Command::Recruit(kind) => {
                        self.command(Order::Recruit(kind));
                    }
                    Command::Research(research) => {
                        if !self.command(Order::Research(research)) {
                            self.announce("OURO INSUFICIENTE OU NIVEL MAXIMO");
                        }
                    }
                    Command::Tower(upgrade) => {
                        if !self.command(Order::Tower(upgrade)) {
                            self.announce("OURO INSUFICIENTE OU NIVEL MAXIMO");
                        }
                    }
                    Command::Spell(spell) => {
                        self.select_spell(spell);
                        if self.clan.selected_spell.is_some() {
                            self.clan.panel_open = false;
                        }
                    }
                }
                return;
            }
        }
        if self.is_battlefield_point(mouse, width, height) {
            self.clan.panel_open = false;
            self.cast_selected_spell(self.screen_to_world(mouse, width, height));
        }
    }

    pub(super) fn draw_war_hud(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        let s = Self::view_scale(width, height);
        ctx.draw_rect(Vec2::ZERO, Vec2::new(width, 38.0 * s), Color::from_rgba8(25, 31, 25, 225));
        for (i, value) in [
            format!("OURO  {}", self.sides[Faction::Player].coins as u32),
            format!("XP  {}", self.clan.experience[0] as u32),
            format!("POP  {}/{}", self.population(Faction::Player), POPULATION_CAP),
            format!("REP  {}", self.clan.reputation),
        ]
        .into_iter()
        .enumerate()
        {
            // The gold swells and brightens as coins from kills land on it.
            let pulse = if i == 0 { self.gold_pulse() } else { 0.0 };
            let size = 1.25 * (1.0 + 0.14 * pulse);
            Self::draw_text(
                ctx,
                &value,
                Vec2::new(16.0 + i as f32 * 145.0, 14.0 - 3.5 * (size - 1.25)) * s,
                size * s,
                if i == 0 {
                    gold().lerp(Color::from_rgba8(255, 246, 200, 255), pulse)
                } else {
                    text_color()
                },
            );
        }
        Self::draw_text(
            ctx,
            &format!("{}:{:02}", self.clan.elapsed as u32 / 60, self.clan.elapsed as u32 % 60),
            Vec2::new(width - 100.0 * s, 14.0 * s),
            1.15 * s,
            text_color(),
        );
        let (strip, strip_size) = Self::command_panel_rect(width, height);
        Self::iron_panel(ctx, strip, strip_size, s);
        let mut tooltip = self.draw_category_bar(ctx, width, height);
        if let Some((title, detail)) = self.draw_hero_bar(ctx, width, height) {
            tooltip = tooltip.or(Some(Tooltip {
                title,
                status: String::new(),
                detail,
            }));
        }
        if self.clan.panel_open
            && let Some(card) = self.draw_card_column(ctx, width, height)
        {
            tooltip = Some(card);
        }
        let (p, z) = Self::minimap_rect(width, height);
        Self::wood_panel(ctx, p, z, s, false);
        let map_x = |x: f32| p.x + 4.0 * s + x / WORLD_WIDTH * (z.x - 8.0 * s);
        Self::draw_line(
            ctx,
            Vec2::new(map_x(0.0), p.y + 20.0 * s),
            Vec2::new(map_x(WORLD_WIDTH), p.y + 20.0 * s),
            s,
            Color::from_rgba8(105, 122, 77, 255),
        );
        for unit in self.units.iter().filter(|unit| unit.alive()) {
            ctx.draw_rect(
                Vec2::new(map_x(unit.pos.x), p.y + 13.0 * s),
                Vec2::new(2.0, 7.0) * s,
                if unit.faction == Faction::Player {
                    Color::from_rgba8(164, 204, 95, 255)
                } else {
                    Color::from_rgba8(225, 116, 81, 255)
                },
            );
        }
        for x in [
            Self::castle_x(Faction::Player, WORLD_WIDTH),
            Self::castle_x(Faction::Enemy, WORLD_WIDTH),
        ] {
            ctx.draw_rect(Vec2::new(map_x(x), p.y + 10.0 * s), Vec2::new(3.0, 11.0) * s, gold());
        }
        for (x, faction) in self.spider_map_marks() {
            Self::ellipse(
                ctx,
                Vec2::new(map_x(x), p.y + 15.0 * s),
                Vec2::new(3.6, 2.8) * s,
                if faction == Faction::Player {
                    Color::from_rgba8(164, 204, 95, 255)
                } else {
                    Color::from_rgba8(225, 116, 81, 255)
                },
            );
        }
        let viewport = (width / s / WORLD_WIDTH * (z.x - 8.0 * s)).min(z.x - 8.0 * s);
        let view = Vec2::new(map_x(self.clan.camera), p.y + 4.0 * s);
        ctx.draw_rect(view, Vec2::new(viewport, 20.0 * s), Color::from_rgba8(231, 218, 158, 30));
        Self::draw_line(ctx, view, view + Vec2::new(viewport, 0.0), s, gold());
        for faction in [Faction::Player, Faction::Enemy] {
            let hero = self.hero(faction);
            if hero.alive() {
                let color = if faction == Faction::Player {
                    gold()
                } else {
                    Color::from_rgba8(225, 97, 68, 255)
                };
                Self::ellipse(ctx, Vec2::new(map_x(hero.pos.x), p.y + 15.0 * s), Vec2::splat(2.3 * s), color);
            }
        }
        if let Some(kind) = self.sides[Faction::Player].recruit_queue.front() {
            let (p, z) = Self::recruit_queue_rect(width, height);
            Self::wood_panel(ctx, p, z, s, false);
            Self::draw_text(
                ctx,
                &format!(
                    "TREINANDO {}  -  FILA {}",
                    kind.name(),
                    self.sides[Faction::Player].recruit_queue.len()
                ),
                p + Vec2::new(8.0, 7.0) * s,
                0.95 * s,
                text_color(),
            );
            Self::draw_bar(
                ctx,
                p + Vec2::new(8.0, 20.0) * s,
                Vec2::new(224.0, 3.0) * s,
                1.0 - self.sides[Faction::Player].recruit_timer / self.recruit_interval(Faction::Player),
                gold(),
            );
        }
        if let Some(tooltip) = tooltip {
            Self::draw_tooltip(ctx, &tooltip, width, height);
        } else if self.clan.notice_time > 0.0 || self.clan.selected_spell.is_some() {
            let text = if self.clan.selected_spell.is_some() {
                "CLIQUE NO CAMPO PARA CONJURAR - ESC CANCELA"
            } else {
                &self.clan.notice
            };
            let w = Self::text_width(text, s) + 24.0 * s;
            let p = Vec2::new(((width - w) * 0.5).max(248.0 * s), 46.0 * s);
            Self::wood_panel(ctx, p, Vec2::new(w, 25.0 * s), s, false);
            Self::draw_text(ctx, text, p + Vec2::new(12.0, 8.0) * s, s, gold());
        }
        // The Esc menu says it is paused itself.
        if self.clan.paused && !self.battle_menu_open() {
            Self::wood_panel(
                ctx,
                Vec2::new(width * 0.5 - 160.0 * s, height * 0.38),
                Vec2::new(320.0, 60.0) * s,
                s,
                false,
            );
            Self::draw_text_centered(ctx, "BATALHA PAUSADA", width * 0.5, height * 0.38 + 12.0 * s, 2.0 * s, gold());
            Self::draw_text_centered(
                ctx,
                "ESPAÇO PARA CONTINUAR",
                width * 0.5,
                height * 0.38 + 40.0 * s,
                s,
                text_color(),
            );
        }
    }

    /// The round category buttons; returns the hovered one's description.
    fn draw_category_bar(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) -> Option<Tooltip> {
        let s = Self::view_scale(width, height);
        let mouse = ctx.input().mouse_position();
        let (bar, bar_size) = Self::category_bar_rect(width, height);
        Self::iron_panel(ctx, bar, bar_size, s);
        let mut tooltip = None;
        for (i, (tab, label, detail)) in CATEGORIES.into_iter().enumerate() {
            let (p, z) = Self::sidebar_tab_rect(i, width, height);
            let hovered = mouse.is_some_and(|m| Self::point_in_rect(m, p, z));
            let open = self.clan.panel_open && self.clan.tab == tab;
            let center = p + z * 0.5;
            let radius = z.x * 0.5;
            // A metal ring around a coloured face, lit when open or pointed at.
            Self::ellipse(
                ctx,
                center + Vec2::new(0.0, 1.5 * s),
                Vec2::splat(radius),
                Color::from_rgba8(12, 10, 8, 200),
            );
            Self::ellipse(
                ctx,
                center,
                Vec2::splat(radius),
                if open {
                    gold()
                } else if hovered {
                    Color::from_rgba8(206, 198, 170, 255)
                } else {
                    Color::from_rgba8(128, 122, 104, 255)
                },
            );
            let face = match tab {
                CommandTab::Army => Color::from_rgba8(138, 44, 36, 255),
                CommandTab::Research => Color::from_rgba8(58, 112, 58, 255),
                CommandTab::Magic => Color::from_rgba8(38, 64, 132, 255),
                CommandTab::Tower => Color::from_rgba8(92, 96, 84, 255),
            };
            let face = if open || hovered {
                face.lerp(Color::WHITE, 0.18)
            } else {
                face
            };
            Self::ellipse(ctx, center, Vec2::splat(radius - 3.0 * s), Color::from_rgba8(20, 18, 14, 255));
            Self::ellipse(ctx, center, Vec2::splat(radius - 4.5 * s), face);
            Self::ellipse(
                ctx,
                center - Vec2::new(0.0, radius * 0.35),
                Vec2::new(radius * 0.55, radius * 0.3),
                Color::from_rgba8(255, 255, 255, 30),
            );
            match tab {
                CommandTab::Army => {
                    let foot = center + Vec2::new(0.0, 13.0 * s);
                    if !self.draw_unit_portrait(ctx, foot, 26.0 * s, UnitKind::Runner, false) {
                        Self::draw_goblin(
                            ctx,
                            foot,
                            0.5 * s,
                            UnitKind::Runner,
                            Faction::Player,
                            Vec2::ZERO,
                            false,
                            false,
                        );
                    }
                }
                CommandTab::Magic => Self::draw_spell_icon(ctx, center, 0.8 * s, true),
                CommandTab::Tower => Self::draw_tower_icon(ctx, center - Vec2::new(0.0, 2.0 * s), 0.8 * s),
                CommandTab::Research => match self.ui_icons {
                    Some(icons) => ctx.draw_sprite(center - Vec2::splat(13.0 * s), Vec2::splat(26.0 * s), icons.sword),
                    None => Self::draw_text_centered(ctx, "+", center.x, center.y - 9.0 * s, 3.0 * s, gold()),
                },
            }
            if hovered {
                tooltip = Some(Tooltip {
                    title:  label.to_owned(),
                    status: String::new(),
                    detail: detail.to_owned(),
                });
            }
        }
        tooltip
    }

    /// A riveted iron frame around a dark plate.
    pub(super) fn iron_panel(ctx: &mut dyn GameContext<Action>, pos: Vec2, size: Vec2, s: f32) {
        let band = 5.0 * s;
        ctx.draw_rect(pos, size, Color::from_rgba8(14, 14, 16, 255));
        let frame = (pos + Vec2::splat(s), size - Vec2::splat(2.0 * s));
        ctx.draw_rect(frame.0, frame.1, Color::from_rgba8(86, 88, 94, 255));
        // Light from the top left: a bright upper and left edge, a dark lower
        // and right one.
        ctx.draw_rect(frame.0, Vec2::new(frame.1.x, s), Color::from_rgba8(156, 160, 168, 255));
        ctx.draw_rect(frame.0, Vec2::new(s, frame.1.y), Color::from_rgba8(156, 160, 168, 255));
        ctx.draw_rect(
            frame.0 + Vec2::new(0.0, frame.1.y - s),
            Vec2::new(frame.1.x, s),
            Color::from_rgba8(38, 38, 42, 255),
        );
        ctx.draw_rect(
            frame.0 + Vec2::new(frame.1.x - s, 0.0),
            Vec2::new(s, frame.1.y),
            Color::from_rgba8(38, 38, 42, 255),
        );
        let plate = (pos + Vec2::splat(band), size - Vec2::splat(band * 2.0));
        ctx.draw_rect(plate.0, plate.1, Color::from_rgba8(18, 18, 20, 255));
        ctx.draw_rect(
            plate.0 + Vec2::splat(s),
            plate.1 - Vec2::splat(s),
            Color::from_rgba8(36, 38, 42, 240),
        );
        // Rivets in the corners, and down long sides every so often.
        let rivet = |ctx: &mut dyn GameContext<Action>, at: Vec2| {
            Self::ellipse(
                ctx,
                at + Vec2::splat(0.6 * s),
                Vec2::splat(1.7 * s),
                Color::from_rgba8(20, 20, 22, 255),
            );
            Self::ellipse(ctx, at, Vec2::splat(1.6 * s), Color::from_rgba8(176, 178, 184, 255));
        };
        let half = band * 0.5;
        let spots = |length: f32| {
            let count = ((length - band) / (70.0 * s)).floor().max(1.0) as usize;
            (0..=count).map(move |i| half + (length - band) * i as f32 / count as f32)
        };
        for x in spots(size.x) {
            rivet(ctx, pos + Vec2::new(x, half));
            rivet(ctx, pos + Vec2::new(x, size.y - half));
        }
        for y in spots(size.y) {
            rivet(ctx, pos + Vec2::new(half, y));
            rivet(ctx, pos + Vec2::new(size.x - half, y));
        }
    }

    /// A hotkey letter with a dark shadow, readable over any icon.
    fn draw_key(ctx: &mut dyn GameContext<Action>, key: &str, at: Vec2, s: f32) {
        Self::draw_text(ctx, key, at + Vec2::splat(s), 0.85 * s, Color::from_rgba8(0, 0, 0, 220));
        Self::draw_text(ctx, key, at, 0.85 * s, Color::WHITE);
    }

    /// The open category's cards, stacked up the left edge; returns the
    /// hovered card's description.
    fn draw_card_column(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) -> Option<Tooltip> {
        let s = Self::view_scale(width, height);
        let mouse = ctx.input().mouse_position();
        let cards = self.sidebar_cards();
        let mut tooltip = None;
        for (i, card) in cards.into_iter().enumerate() {
            let (p, z) = Self::button_rect(i, width, height);
            let hovered = mouse.is_some_and(|m| Self::point_in_rect(m, p, z));
            ctx.draw_rect(
                p,
                z,
                if hovered {
                    gold()
                } else {
                    Color::from_rgba8(150, 144, 122, 255)
                },
            );
            ctx.draw_rect(
                p + Vec2::splat(1.5 * s),
                z - Vec2::splat(3.0 * s),
                Color::from_rgba8(16, 15, 12, 255),
            );
            ctx.draw_rect(
                p + Vec2::splat(2.5 * s),
                z - Vec2::splat(5.0 * s),
                if hovered {
                    Color::from_rgba8(84, 80, 64, 255)
                } else {
                    Color::from_rgba8(58, 56, 46, 255)
                },
            );
            self.draw_card_icon(ctx, &card, p + z * 0.5, s);
            if !card.enabled {
                ctx.draw_rect(
                    p + Vec2::splat(2.5 * s),
                    z - Vec2::splat(5.0 * s),
                    Color::from_rgba8(10, 10, 8, 110),
                );
            }
            if self.command_locked(&card.command) {
                self.draw_lock_icon(ctx, p + z * 0.5, 24.0 * s);
            }
            if !card.key.is_empty() {
                Self::draw_key(ctx, card.key, p + Vec2::splat(4.0 * s), s);
            }
            if !card.badge.is_empty() {
                let at = p + Vec2::new(4.0, CARD - 10.0) * s;
                Self::draw_text(ctx, &card.badge, at + Vec2::splat(s), 0.85 * s, Color::from_rgba8(0, 0, 0, 220));
                Self::draw_text(
                    ctx,
                    &card.badge,
                    at,
                    0.85 * s,
                    if card.enabled {
                        Color::from_rgba8(255, 214, 92, 255)
                    } else {
                        text_color()
                    },
                );
            }
            if hovered {
                tooltip = Some(Tooltip {
                    title:  card.title,
                    status: card.status,
                    detail: card.detail,
                });
            }
        }
        tooltip
    }

    /// The picture on a square card.
    fn draw_card_icon(&self, ctx: &mut dyn GameContext<Action>, card: &Card, center: Vec2, s: f32) {
        if let Some((kind, hero)) = card.portrait {
            let foot = center + Vec2::new(0.0, 15.0 * s);
            if !self.draw_unit_portrait(ctx, foot, 30.0 * s, kind, hero) {
                Self::draw_goblin(ctx, foot, 0.55 * s, kind, Faction::Player, Vec2::ZERO, false, hero);
            }
            return;
        }
        let tint = if card.enabled {
            Color::WHITE
        } else {
            Color::from_rgba8(155, 155, 155, 255)
        };
        match card.command {
            Command::Research(research) => {
                if let Some(icons) = self.ui_icons {
                    let texture = if matches!(research, Research::Weapons) {
                        icons.sword
                    } else {
                        icons.shield
                    };
                    ctx.draw_sprite_tinted(center - Vec2::splat(13.0 * s), Vec2::splat(26.0 * s), texture, tint);
                }
            }
            Command::Spell(Spell::Lightning) => Self::draw_spell_icon(ctx, center, 0.8 * s, card.enabled),
            Command::Spell(Spell::Meteor) => {
                let fire = Color::from_rgba8(240, 128, 48, 255);
                ctx.draw_triangle(
                    center + Vec2::new(-12.0, -12.0) * s,
                    center + Vec2::new(-2.0, -6.0) * s,
                    center + Vec2::new(-6.0, 2.0) * s,
                    fire.with_alpha(0.7),
                );
                Self::ellipse(ctx, center + Vec2::new(3.0, 3.0) * s, Vec2::splat(8.0 * s), fire);
                Self::ellipse(
                    ctx,
                    center + Vec2::new(4.0, 4.0) * s,
                    Vec2::splat(5.0 * s),
                    Color::from_rgba8(96, 58, 40, 255),
                );
            }
            Command::Spell(Spell::Spider) => {
                if !self.draw_spider_portrait(ctx, center + Vec2::new(0.0, 10.0 * s), 18.0 * s) {
                    Self::ellipse(ctx, center, Vec2::new(10.0, 7.0) * s, Color::from_rgba8(40, 34, 40, 255));
                }
            }
            Command::Tower(upgrade) => Self::draw_tower_upgrade_icon(ctx, upgrade, center, s),
            Command::Recruit(_) => {}
        }
    }

    /// A small picture for each tower upgrade, over the tower itself.
    fn draw_tower_upgrade_icon(ctx: &mut dyn GameContext<Action>, upgrade: TowerUpgrade, center: Vec2, s: f32) {
        let iron = Color::from_rgba8(46, 46, 44, 255);
        let shine = Color::from_rgba8(150, 150, 140, 255);
        match upgrade {
            TowerUpgrade::Multishot => {
                for (x, y) in [(-7.0, 4.0), (0.0, -5.0), (7.0, 4.0)] {
                    Self::ellipse(ctx, center + Vec2::new(x, y) * s, Vec2::splat(5.0 * s), iron);
                    Self::ellipse(ctx, center + Vec2::new(x - 1.5, y - 1.5) * s, Vec2::splat(1.5 * s), shine);
                }
            }
            TowerUpgrade::AttackSpeed => {
                for x in [-8.0, 1.0] {
                    ctx.draw_triangle(
                        center + Vec2::new(x, -9.0) * s,
                        center + Vec2::new(x + 9.0, 0.0) * s,
                        center + Vec2::new(x, 9.0) * s,
                        gold(),
                    );
                }
            }
            TowerUpgrade::BlastArea => {
                Self::ellipse(ctx, center, Vec2::splat(12.0 * s), Color::from_rgba8(240, 128, 48, 255));
                Self::ellipse(ctx, center, Vec2::splat(9.0 * s), Color::from_rgba8(58, 56, 46, 255));
                Self::ellipse(ctx, center, Vec2::splat(4.0 * s), Color::from_rgba8(255, 214, 92, 255));
            }
            TowerUpgrade::Repair => {
                // A hammer.
                Self::draw_line(
                    ctx,
                    center + Vec2::new(-8.0, 9.0) * s,
                    center + Vec2::new(4.0, -3.0) * s,
                    3.0 * s,
                    Color::from_rgba8(150, 104, 60, 255),
                );
                Self::draw_line(
                    ctx,
                    center + Vec2::new(-1.0, -10.0) * s,
                    center + Vec2::new(10.0, 1.0) * s,
                    6.0 * s,
                    shine,
                );
            }
            TowerUpgrade::Health => {
                let red = Color::from_rgba8(200, 52, 48, 255);
                Self::ellipse(ctx, center + Vec2::new(-5.0, -3.0) * s, Vec2::splat(6.0 * s), red);
                Self::ellipse(ctx, center + Vec2::new(5.0, -3.0) * s, Vec2::splat(6.0 * s), red);
                ctx.draw_triangle(
                    center + Vec2::new(-10.5, -1.0) * s,
                    center + Vec2::new(10.5, -1.0) * s,
                    center + Vec2::new(0.0, 11.0) * s,
                    red,
                );
            }
        }
    }

    /// The description window at the bottom left, above the category bar.
    fn draw_tooltip(ctx: &mut dyn GameContext<Action>, tooltip: &Tooltip, width: f32, height: f32) {
        let s = Self::view_scale(width, height);
        let box_width = 310.0 * s;
        let mut lines = vec![String::new()];
        for word in tooltip.detail.split_whitespace() {
            let line = lines.last_mut().unwrap();
            let candidate = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if Self::text_width(&candidate, 0.95 * s) > box_width - 24.0 * s && !line.is_empty() {
                lines.push(word.to_owned());
            } else {
                *line = candidate;
            }
        }
        let status = !tooltip.status.is_empty();
        let body = if status { 16.0 } else { 0.0 } + lines.len() as f32 * 13.0;
        let size = Vec2::new(box_width, (40.0 + body) * s);
        let (bar, _) = Self::category_bar_rect(width, height);
        let p = Vec2::new(bar.x, bar.y - 8.0 * s - size.y);
        ctx.draw_rect(p, size, Color::from_rgba8(200, 190, 156, 210));
        ctx.draw_rect(
            p + Vec2::splat(1.5 * s),
            size - Vec2::splat(3.0 * s),
            Color::from_rgba8(18, 16, 13, 225),
        );
        Self::draw_text(
            ctx,
            &tooltip.title,
            p + Vec2::new(12.0, 12.0) * s,
            1.3 * s,
            Color::from_rgba8(236, 168, 82, 255),
        );
        let mut y = 34.0;
        if status {
            Self::draw_text(ctx, &tooltip.status, p + Vec2::new(12.0, y) * s, 0.95 * s, gold());
            y += 16.0;
        }
        for line in &lines {
            Self::draw_text(
                ctx,
                line,
                p + Vec2::new(12.0, y) * s,
                0.95 * s,
                Color::from_rgba8(232, 228, 214, 255),
            );
            y += 13.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click_tab(game: &mut UnitesWar, index: usize) {
        let (p, z) = UnitesWar::sidebar_tab_rect(index, 960.0, 540.0);
        game.handle_war_click(p + z * 0.5, 960.0, 540.0);
    }

    fn click_card(game: &mut UnitesWar, index: usize) {
        let (p, z) = UnitesWar::button_rect(index, 960.0, 540.0);
        game.handle_war_click(p + z * 0.5, 960.0, 540.0);
    }

    #[test]
    fn the_mouse_pans_near_either_side_but_not_over_cards_or_the_minimap() {
        for (width, height) in [(960.0, 540.0), (1920.0, 1080.0)] {
            let s = UnitesWar::view_scale(width, height);
            let mut game = UnitesWar::new();
            game.start_battle();
            let middle = height * 0.5;
            assert_eq!(game.edge_pan(Vec2::new(10.0 * s, middle), width, height), -1.0, "the strip");
            assert_eq!(game.edge_pan(Vec2::new(80.0 * s, middle), width, height), -1.0, "beside it");
            assert_eq!(game.edge_pan(Vec2::new(width - 30.0 * s, middle), width, height), 1.0);
            assert_eq!(game.edge_pan(Vec2::new(width * 0.5, middle), width, height), 0.0);
            assert_eq!(
                game.edge_pan(Vec2::new(width - 30.0 * s, 10.0 * s), width, height),
                0.0,
                "top bar"
            );
            let (map, size) = UnitesWar::minimap_rect(width, height);
            assert_eq!(
                game.edge_pan(map + Vec2::new(size.x - 4.0 * s, size.y * 0.5), width, height),
                0.0
            );
            game.toggle_sidebar(CommandTab::Army);
            let (card, card_size) = UnitesWar::button_rect(0, width, height);
            assert_eq!(game.edge_pan(card + card_size * 0.5, width, height), 0.0, "over a card");
        }
    }

    #[test]
    fn category_buttons_switch_and_collapse_without_spending_gold() {
        let mut game = UnitesWar::new();
        game.start_battle();
        assert!(!game.clan.panel_open);
        for (i, (tab, _, _)) in CATEGORIES.into_iter().enumerate() {
            click_tab(&mut game, i);
            assert!(game.clan.panel_open);
            assert_eq!(game.clan.tab, tab);
            assert_eq!(game.sides[Faction::Player].coins, STARTING_COINS);
        }
        click_tab(&mut game, 3);
        assert!(!game.clan.panel_open);
        assert!(game.sides[Faction::Player].recruit_queue.is_empty());
    }

    #[test]
    fn hidden_cards_cannot_recruit_and_visible_cards_can() {
        let mut game = UnitesWar::new();
        game.start_battle();
        click_card(&mut game, 0);
        assert!(game.sides[Faction::Player].recruit_queue.is_empty());
        click_tab(&mut game, 0);
        click_card(&mut game, 0);
        assert_eq!(game.sides[Faction::Player].recruit_queue.len(), 1);
        assert_eq!(
            game.sides[Faction::Player].coins,
            STARTING_COINS - UnitKind::Runner.stats().cost
        );
        click_tab(&mut game, 0);
        click_card(&mut game, 0);
        assert_eq!(game.sides[Faction::Player].recruit_queue.len(), 1);
    }

    #[test]
    fn selecting_magic_closes_the_panel_and_waits_for_a_field_click() {
        let mut game = UnitesWar::new();
        game.start_battle();
        click_tab(&mut game, 2);
        click_card(&mut game, 0);
        assert!(!game.clan.panel_open);
        assert_eq!(game.clan.selected_spell, Some(Spell::Lightning));
        assert_eq!(game.sides[Faction::Player].lightning_cooldown, 0.0);
        game.handle_war_click(Vec2::new(200.0, 20.0), 960.0, 540.0);
        assert_eq!(game.sides[Faction::Player].lightning_cooldown, 0.0);
        game.handle_war_click(Vec2::new(400.0, 320.0), 960.0, 540.0);
        assert_eq!(game.sides[Faction::Player].lightning_cooldown, SPELL_COOLDOWN);
        assert!(game.clan.selected_spell.is_none());
    }

    #[test]
    fn paused_panels_allow_browsing_but_do_not_spend_gold() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.clan.paused = true;
        click_tab(&mut game, 0);
        assert!(game.clan.panel_open);
        click_card(&mut game, 0);
        assert!(game.sides[Faction::Player].recruit_queue.is_empty());
        assert_eq!(game.sides[Faction::Player].coins, STARTING_COINS);
        game.clan.paused = false;
        click_card(&mut game, 0);
        assert_eq!(game.sides[Faction::Player].recruit_queue.len(), 1);
    }

    #[test]
    fn tower_upgrade_works_in_its_own_panel() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.sides[Faction::Player].coins = 1000.0;
        click_tab(&mut game, 3);
        click_card(&mut game, 4);
        assert_eq!(game.sides[Faction::Player].castle.upgrades[TowerUpgrade::Health.index()], 1);
        assert_eq!(game.sides[Faction::Player].coins, 880.0);
    }

    #[test]
    fn locks_follow_unlock_requirements_not_gold_or_cooldowns() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.sides[Faction::Player].coins = 0.0;
        assert!(!game.command_locked(&Command::Recruit(UnitKind::Guard)));
        assert!(!game.command_locked(&Command::Research(Research::Weapons)));
        for (command, xp) in [
            (Command::Recruit(UnitKind::Archer), UnitKind::Archer.unlock_xp()),
            (Command::Recruit(UnitKind::Brute), UnitKind::Brute.unlock_xp()),
            (Command::Recruit(UnitKind::Knight), UnitKind::Knight.unlock_xp()),
            (Command::Recruit(UnitKind::Dragon), UnitKind::Dragon.unlock_xp()),
            (Command::Research(Research::Dragon), UnitKind::Dragon.unlock_xp()),
            (Command::Spell(Spell::Meteor), METEOR_UNLOCK_XP),
        ] {
            game.clan.experience[0] = xp - 1.0;
            assert!(game.command_locked(&command));
            game.clan.experience[0] = xp;
            assert!(!game.command_locked(&command));
        }
        game.sides[Faction::Player].meteor_cooldown = 20.0;
        assert!(!game.command_locked(&Command::Spell(Spell::Meteor)));
    }

    #[test]
    fn locked_troop_card_stays_unpurchased_until_xp_unlock() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.sides[Faction::Player].coins = 1000.0;
        click_tab(&mut game, 0);
        click_card(&mut game, 2);
        assert!(game.sides[Faction::Player].recruit_queue.is_empty());
        assert_eq!(game.sides[Faction::Player].coins, 1000.0);
        game.clan.experience[0] = UnitKind::Archer.unlock_xp();
        click_card(&mut game, 2);
        assert_eq!(game.sides[Faction::Player].recruit_queue.front(), Some(&UnitKind::Archer));
        assert_eq!(game.sides[Faction::Player].coins, 935.0);
    }

    #[test]
    fn tower_panel_has_five_independent_upgrades_and_research_panel_three() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.sides[Faction::Player].coins = 2000.0;
        click_tab(&mut game, 1);
        // Weapons, armour and the dragon's own growth.
        assert_eq!(game.sidebar_cards().len(), 3);
        click_tab(&mut game, 3);
        assert_eq!(game.sidebar_cards().len(), 5);
        for i in 0..5 {
            click_card(&mut game, i);
        }
        assert_eq!(game.sides[Faction::Player].castle.upgrades, [1; 5]);
        assert_eq!(game.sides[Faction::Player].research, [0; Research::ALL.len()]);
        assert_eq!(game.sides[Faction::Player].coins, 1400.0);
        for (width, height) in [(960.0, 540.0), (1280.0, 720.0), (1024.0, 768.0)] {
            for i in 0..5 {
                let (p, z) = UnitesWar::button_rect(i, width, height);
                assert!(!game.is_battlefield_point(p + z * 0.5, width, height));
                // The column stands beside the category bar, not under it.
                let (nav, _) = UnitesWar::sidebar_tab_rect(0, width, height);
                assert!(p.x + z.x < nav.x);
            }
            let s = UnitesWar::view_scale(width, height);
            let (nav, z) = UnitesWar::sidebar_tab_rect(3, width, height);
            assert!(nav.x + z.x < 296.0 * s);
        }
    }

    #[test]
    fn sidebar_blocks_world_input_only_where_the_hud_is_visible() {
        for (width, height) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0), (1024.0, 768.0)] {
            let mut game = UnitesWar::new();
            game.start_battle();
            // The strip at the left edge is always there, cards or not.
            let (p, z) = UnitesWar::button_rect(0, width, height);
            assert!(!game.is_battlefield_point(p + z * 0.5, width, height));
            let (strip, strip_size) = UnitesWar::command_panel_rect(width, height);
            assert!(!game.is_battlefield_point(strip + Vec2::new(strip_size.x * 0.5, 10.0), width, height));
            game.toggle_sidebar(CommandTab::Army);
            assert!(!game.is_battlefield_point(p + z * 0.5, width, height));
            let (last, size) = UnitesWar::button_rect(3, width, height);
            assert!(last.x + size.x < width && last.y + size.y < height);
            let s = UnitesWar::view_scale(width, height);
            assert!(game.is_battlefield_point(Vec2::new(500.0 * s, height - 80.0 * s), width, height));
            assert!(!game.is_battlefield_point(Vec2::new(10.0, 10.0), width, height));
            let (map, size) = UnitesWar::minimap_rect(width, height);
            assert!(!game.is_battlefield_point(map + size * 0.5, width, height));
            game.handle_war_click(map + size * 0.5, width, height);
            assert!((game.clan.camera - (WORLD_WIDTH - width / s) * 0.5).abs() < 0.001);
        }
    }
}

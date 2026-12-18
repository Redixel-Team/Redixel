//! The choices before a battle, one screen at a time: the stage, then the
//! hero, then the tower, then the difficulty. Each tower card shows the kind's level and
//! opens its skill tree (see skill_tree.rs). The tabs at the top show where the player is
//! and jump between steps; Avançar and Voltar (or Enter and Esc) walk them in
//! order, and the arrow keys change the choice on the current step.

use super::*;

fn gold() -> Color {
    Color::from_rgba8(230, 199, 123, 255)
}
fn parchment() -> Color {
    Color::from_rgba8(213, 210, 175, 255)
}
fn dim() -> Color {
    Color::from_rgba8(128, 132, 104, 255)
}

/// Where the cards of every step start, as a share of the screen's height.
const CONTENT_TOP: f32 = 0.34;
const STAGE_CARD: Vec2 = Vec2::new(300.0, 226.0);
/// The view of the battlefield at the top of a stage card.
const STAGE_PREVIEW: Vec2 = Vec2::new(280.0, 150.0);
const HERO_CARD: Vec2 = Vec2::new(280.0, 170.0);
const TOWER_CARD: Vec2 = Vec2::new(172.0, 284.0);
/// The strip at the foot of a tower card that opens its skill tree.
const TREE_STRIP: Vec2 = Vec2::new(148.0, 18.0);
const DIFFICULTY_CARD: Vec2 = Vec2::new(220.0, 148.0);
const STEP_TAB: Vec2 = Vec2::new(150.0, 26.0);
const NAV_BUTTON: Vec2 = Vec2::new(180.0, 40.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum StageStep {
    #[default]
    Stage,
    Hero,
    Tower,
    Difficulty,
}

impl StageStep {
    pub(super) const ALL: [Self; 4] = [Self::Stage, Self::Hero, Self::Tower, Self::Difficulty];

    fn index(self) -> usize {
        self as usize
    }

    fn label(self) -> &'static str {
        match self {
            Self::Stage => "1  FASE",
            Self::Hero => "2  HEROI",
            Self::Tower => "3  TORRE",
            Self::Difficulty => "4  DESAFIO",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Stage => "ESCOLHA A FASE",
            Self::Hero => "ESCOLHA SEU HEROI",
            Self::Tower => "ESCOLHA SUA TORRE",
            Self::Difficulty => "ESCOLHA O DESAFIO DO SEU CLA",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Stage => "O CAMPO DA BATALHA. AS REGRAS SAO AS MESMAS EM TODAS AS FASES.",
            Self::Hero => "O CHEFE DO SEU EXERCITO, CONVOCADO DURANTE A BATALHA.",
            Self::Tower => "CADA TORRE TEM SEU NIVEL. VENCENDO OU PERDENDO, A BATALHA RENDE XP A TORRE.",
            Self::Difficulty => "OURO TREINA TROPAS. ABATES RENDEM XP. DESTRUA A TORRE RIVAL.",
        }
    }

    fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }

    fn previous(self) -> Option<Self> {
        self.index().checked_sub(1).map(|i| Self::ALL[i])
    }
}

/// Where card `index` of a step sits, for a screen of this size.
type CardRect = fn(usize, f32, f32) -> (Vec2, Vec2);

/// `count` cards of `size` in a centred row at the top of the content.
fn row_rect(index: usize, count: usize, size: Vec2, gap: f32, width: f32, height: f32) -> (Vec2, Vec2) {
    let s = UnitesWar::view_scale(width, height);
    let row = count as f32 * size.x + (count as f32 - 1.0) * gap;
    let left = width * 0.5 - row * 0.5 * s;
    (
        Vec2::new(left + index as f32 * (size.x + gap) * s, height * CONTENT_TOP),
        size * s,
    )
}

/// The next index in a list of `count`, wrapping around.
fn cycle(index: usize, count: usize, step: isize) -> usize {
    (index as isize + step).rem_euclid(count as isize) as usize
}

impl UnitesWar {
    pub(super) fn stage_choice_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        row_rect(index, Stage::ALL.len(), STAGE_CARD, 30.0, width, height)
    }

    pub(super) fn hero_choice_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        row_rect(index, HeroKind::ALL.len(), HERO_CARD, 30.0, width, height)
    }

    pub(super) fn tower_choice_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        row_rect(index, TowerKind::ALL.len(), TOWER_CARD, 10.0, width, height)
    }

    /// At the foot of tower card `index`: opens that tower's skill tree.
    pub(super) fn skill_tree_button_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (p, z) = Self::tower_choice_rect(index, width, height);
        let size = TREE_STRIP * s;
        (Vec2::new(p.x + z.x * 0.5 - size.x * 0.5, p.y + z.y - size.y - 8.0 * s), size)
    }

    pub(super) fn difficulty_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        row_rect(index, Difficulty::ALL.len(), DIFFICULTY_CARD, 15.0, width, height)
    }

    /// The tabs naming the steps, under the title.
    pub(super) fn stage_step_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let (p, z) = row_rect(index, StageStep::ALL.len(), STEP_TAB, 14.0, width, height);
        (Vec2::new(p.x, height * 0.15), z)
    }

    /// Voltar (0) and Avançar or Jogar (1), at the bottom.
    pub(super) fn stage_nav_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let x = width * 0.5 + if index == 0 { -NAV_BUTTON.x - 10.0 } else { 10.0 } * s;
        (Vec2::new(x, height - 62.0 * s), NAV_BUTTON * s)
    }

    /// The cards of the current step, with the index of the chosen one.
    fn stage_cards(&self, width: f32, height: f32) -> (Vec<(Vec2, Vec2)>, usize) {
        let (count, chosen, rect): (usize, usize, CardRect) = match self.stage_step {
            StageStep::Stage => (Stage::ALL.len(), self.clan.stage.index(), Self::stage_choice_rect),
            StageStep::Hero => (
                HeroKind::ALL.len(),
                HeroKind::ALL.iter().position(|k| *k == self.clan.hero_kind).unwrap_or(0),
                Self::hero_choice_rect,
            ),
            StageStep::Tower => (
                TowerKind::ALL.len(),
                TowerKind::ALL.iter().position(|k| *k == self.clan.tower_kind).unwrap_or(0),
                Self::tower_choice_rect,
            ),
            StageStep::Difficulty => (
                Difficulty::ALL.len(),
                Difficulty::ALL.iter().position(|d| *d == self.clan.difficulty).unwrap_or(0),
                Self::difficulty_rect,
            ),
        };
        ((0..count).map(|i| rect(i, width, height)).collect(), chosen)
    }

    /// Picks card `index` on the current step.
    fn choose_stage_card(&mut self, index: usize) {
        match self.stage_step {
            StageStep::Stage => self.clan.stage = Stage::ALL[index],
            StageStep::Hero => self.clan.hero_kind = HeroKind::ALL[index],
            StageStep::Tower => self.clan.tower_kind = TowerKind::ALL[index],
            StageStep::Difficulty => self.clan.difficulty = Difficulty::ALL[index],
        }
    }

    pub(super) fn stage_next(&mut self) {
        match self.stage_step.next() {
            Some(step) => self.stage_step = step,
            None => self.launch_battle(),
        }
    }

    pub(super) fn stage_back(&mut self) {
        match self.stage_step.previous() {
            Some(step) => self.stage_step = step,
            None => self.screen = ScreenState::Menu,
        }
    }

    pub(super) fn stage_click(&mut self, mouse: Vec2, width: f32, height: f32) {
        for (i, step) in StageStep::ALL.into_iter().enumerate() {
            let (p, z) = Self::stage_step_rect(i, width, height);
            if Self::point_in_rect(mouse, p, z) {
                self.click();
                self.stage_step = step;
                return;
            }
        }
        if self.stage_step == StageStep::Tower {
            // The tree's strip sits on the card: it goes first.
            for (index, kind) in TowerKind::ALL.into_iter().enumerate() {
                let (p, z) = Self::skill_tree_button_rect(index, width, height);
                if Self::point_in_rect(mouse, p, z) {
                    self.click();
                    self.clan.tower_kind = kind;
                    self.skill_tree_open = true;
                    return;
                }
            }
        }
        let (cards, _) = self.stage_cards(width, height);
        if let Some(index) = cards.iter().position(|(p, z)| Self::point_in_rect(mouse, *p, *z)) {
            self.click();
            self.choose_stage_card(index);
            return;
        }
        for index in 0..2 {
            let (p, z) = Self::stage_nav_rect(index, width, height);
            if Self::point_in_rect(mouse, p, z) {
                self.click();
                if index == 0 {
                    self.stage_back();
                } else {
                    self.stage_next();
                }
                return;
            }
        }
    }

    pub(super) fn update_stage_select(&mut self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        // How long the player lingers here makes each battle's dice differ.
        self.rng ^= (ctx.elapsed_time() * 1000.0) as u32;
        if self.skill_tree_open {
            self.update_skill_tree(ctx, width, height);
            return;
        }
        if ctx.input().just_pressed(Action::Exit) {
            self.stage_back();
            return;
        }
        if ctx.input().just_pressed(Action::Confirm) {
            self.stage_next();
            return;
        }
        for (action, step) in [(Action::CameraLeft, -1), (Action::CameraRight, 1)] {
            if ctx.input().just_pressed(action) {
                let (cards, chosen) = self.stage_cards(width, height);
                self.choose_stage_card(cycle(chosen, cards.len(), step));
            }
        }
        if ctx.input().just_pressed(Action::Click)
            && let Some(mouse) = ctx.input().mouse_position()
        {
            self.stage_click(mouse, width, height);
        }
    }

    /// Splits `text` into lines no wider than `room` at `size`.
    fn wrap_text(text: &str, room: f32, size: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last_mut().unwrap();
            let wider = format!("{line} {word}");
            if line.is_empty() {
                line.push_str(word);
            } else if Self::text_width(&wider, size) <= room {
                *line = wider;
            } else {
                lines.push(word.to_string());
            }
        }
        lines
    }

    fn draw_wrapped_centered(
        ctx: &mut dyn GameContext<Action>,
        text: &str,
        center_x: f32,
        y: f32,
        room: f32,
        size: f32,
        color: Color,
    ) {
        for (row, line) in Self::wrap_text(text, room, size).iter().enumerate() {
            Self::draw_text_centered(ctx, line, center_x, y + row as f32 * 9.0 * size / 0.75, size, color);
        }
    }

    pub(super) fn draw_war_stage_select(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        self.draw_forest_world(ctx, width, height);
        let s = Self::view_scale(width, height);
        let mouse = ctx.input().mouse_position();
        let hovered = |(p, z): (Vec2, Vec2)| mouse.is_some_and(|m| Self::point_in_rect(m, p, z));
        ctx.draw_rect(Vec2::ZERO, Vec2::new(width, height), Color::from_rgba8(19, 28, 18, 195));
        Self::draw_text_centered(ctx, self.clan.stage.name(), width * 0.5, height * 0.06, 2.8 * s, gold());

        for (i, step) in StageStep::ALL.into_iter().enumerate() {
            let rect = Self::stage_step_rect(i, width, height);
            let current = step == self.stage_step;
            Self::wood_panel(ctx, rect.0, rect.1, s, current || hovered(rect));
            let color = if current {
                gold()
            } else if step.index() < self.stage_step.index() {
                parchment()
            } else {
                dim()
            };
            Self::draw_text_centered(ctx, step.label(), rect.0.x + rect.1.x * 0.5, rect.0.y + 9.5 * s, 1.1 * s, color);
        }

        let step = self.stage_step;
        Self::draw_text_centered(ctx, step.title(), width * 0.5, height * 0.245, 1.6 * s, gold());
        Self::draw_text_centered(ctx, step.hint(), width * 0.5, height * 0.3, 0.9 * s, parchment());

        let (cards, chosen) = self.stage_cards(width, height);
        for (i, &rect) in cards.iter().enumerate() {
            Self::wood_panel(ctx, rect.0, rect.1, s, i == chosen || hovered(rect));
            match step {
                StageStep::Stage => self.draw_stage_card(ctx, Stage::ALL[i], rect, i == chosen, s),
                StageStep::Hero => self.draw_hero_card(ctx, HeroKind::ALL[i], rect, i == chosen, s),
                StageStep::Tower => self.draw_tower_card(ctx, TowerKind::ALL[i], rect, i == chosen, s),
                StageStep::Difficulty => self.draw_difficulty_card(ctx, i, rect, s),
            }
        }
        if step == StageStep::Difficulty {
            self.draw_stage_summary(ctx, cards[0].0.y + cards[0].1.y, width, s);
        }
        if step == StageStep::Tower {
            for (i, kind) in TowerKind::ALL.into_iter().enumerate() {
                let rect = Self::skill_tree_button_rect(i, width, height);
                Self::wood_panel(ctx, rect.0, rect.1, s * 0.6, hovered(rect));
                // Points waiting to be spent show on the button.
                let free = self.profile.free_skill_points(kind);
                let label = match free {
                    0 => "ARVORE DE HABILIDADES".to_string(),
                    1 => "ARVORE: 1 PONTO LIVRE".to_string(),
                    _ => format!("ARVORE: {free} PONTOS LIVRES"),
                };
                Self::draw_text_centered(
                    ctx,
                    &label,
                    rect.0.x + rect.1.x * 0.5,
                    rect.0.y + rect.1.y * 0.5 - 2.6 * s,
                    0.75 * s,
                    if free > 0 { Color::from_rgba8(255, 236, 160, 255) } else { gold() },
                );
            }
        }

        for index in 0..2 {
            let rect = Self::stage_nav_rect(index, width, height);
            Self::wood_panel(ctx, rect.0, rect.1, s, hovered(rect));
            let label = match (index, step.next()) {
                (0, _) => "VOLTAR",
                (_, Some(_)) => "AVANCAR",
                (_, None) => "JOGAR",
            };
            Self::draw_text_centered(ctx, label, rect.0.x + rect.1.x * 0.5, rect.0.y + 14.5 * s, 1.5 * s, gold());
        }
        if self.skill_tree_open {
            self.draw_skill_tree(ctx, width, height);
        }
    }

    fn draw_stage_card(&self, ctx: &mut dyn GameContext<Action>, stage: Stage, (p, z): (Vec2, Vec2), chosen: bool, s: f32) {
        let center = p.x + z.x * 0.5;
        let frame = p + Vec2::new((z.x / s - STAGE_PREVIEW.x) * 0.5, 10.0) * s;
        let size = STAGE_PREVIEW * s;
        ctx.draw_rect(frame - Vec2::splat(2.0 * s), size + Vec2::splat(4.0 * s), Color::from_rgba8(36, 31, 22, 255));
        match &self.forest_sprites {
            Some(sprites) => sprites.draw_preview(ctx, stage, frame, size),
            None => ctx.draw_rect(frame, size, stage.soil()),
        }
        let name_color = if chosen { gold() } else { parchment() };
        Self::draw_text_centered(ctx, stage.name(), center, p.y + 170.0 * s, 1.5 * s, name_color);
        Self::draw_wrapped_centered(ctx, stage.description(), center, p.y + 190.0 * s, z.x - 24.0 * s, 0.9 * s, parchment());
        if chosen {
            Self::draw_text_centered(ctx, "ESCOLHIDA", center, p.y + 208.0 * s, 0.8 * s, gold());
        }
    }

    fn draw_hero_card(&self, ctx: &mut dyn GameContext<Action>, kind: HeroKind, (p, z): (Vec2, Vec2), chosen: bool, s: f32) {
        let center = p.x + z.x * 0.5;
        let foot = Vec2::new(center, p.y + 98.0 * s);
        if !self.draw_hero_portrait(ctx, foot, 80.0 * s, kind) {
            Self::draw_goblin(ctx, foot, 1.5 * s, UnitKind::Archer, Faction::Player, Vec2::ZERO, false, true);
        }
        Self::draw_text_centered(ctx, kind.name(), center, p.y + 110.0 * s, 1.5 * s, gold());
        Self::draw_wrapped_centered(ctx, kind.description(), center, p.y + 130.0 * s, z.x - 24.0 * s, 0.9 * s, parchment());
        if chosen {
            Self::draw_text_centered(ctx, "ESCOLHIDO", center, p.y + 154.0 * s, 0.8 * s, gold());
        }
    }

    fn draw_tower_card(
        &self,
        ctx: &mut dyn GameContext<Action>,
        kind: TowerKind,
        (p, z): (Vec2, Vec2),
        chosen: bool,
        s: f32,
    ) {
        let center = p.x + z.x * 0.5;
        // The tower itself, as it stands in battle.
        match &self.tower_sprites {
            Some(towers) => towers.draw_portrait(ctx, kind, Vec2::new(center, p.y + 104.0 * s), 128.0 * s),
            None => Self::draw_tower_icon(ctx, Vec2::new(center, p.y + 60.0 * s), 2.4 * s),
        }
        Self::draw_text_centered(ctx, kind.name(), center, p.y + 126.0 * s, s, if chosen { gold() } else { parchment() });
        Self::draw_wrapped_centered(ctx, kind.description(), center, p.y + 142.0 * s, z.x - 16.0 * s, 0.75 * s, parchment());
        Self::draw_line(
            ctx,
            p + Vec2::new(12.0, 175.0) * s,
            p + Vec2::new(z.x / s - 12.0, 175.0) * s,
            s,
            Color::from_rgba8(109, 108, 73, 255),
        );
        for (row, (label, value, compare)) in Self::tower_stat_rows(kind).into_iter().enumerate() {
            let y = p.y + (183.0 + row as f32 * 11.0) * s;
            Self::draw_text(ctx, label, Vec2::new(p.x + 12.0 * s, y), 0.8 * s, parchment());
            let color = match compare {
                std::cmp::Ordering::Greater => Color::from_rgba8(164, 204, 95, 255),
                std::cmp::Ordering::Less => Color::from_rgba8(225, 116, 81, 255),
                std::cmp::Ordering::Equal => gold(),
            };
            let x = p.x + z.x - 12.0 * s - Self::text_width(&value, 0.8 * s);
            Self::draw_text(ctx, &value, Vec2::new(x, y), 0.8 * s, color);
        }
        // The kind's level, kept between battles, and its XP to the next.
        let level = self.profile.tower_level(kind);
        let y = p.y + 248.0 * s;
        Self::draw_text(ctx, &format!("NV {}", level.level), Vec2::new(p.x + 12.0 * s, y), 0.8 * s, gold());
        let bar = Vec2::new(p.x + 46.0 * s, y + 1.0 * s);
        Self::draw_bar(ctx, bar, Vec2::new(p.x + z.x - 12.0 * s - bar.x, 6.0 * s), level.progress(), skill_tree::tower_stone());
    }

    /// A tower's numbers for its card, each marked better (Greater) or worse
    /// (Less) than the Fortaleza's.
    fn tower_stat_rows(kind: TowerKind) -> [(&'static str, String, std::cmp::Ordering); 6] {
        let stats = kind.stats();
        let base = TowerKind::Fortress.stats();
        let better = |a: f32, b: f32| a.total_cmp(&b);
        [
            ("ARMA", kind.weapon_name().into(), std::cmp::Ordering::Equal),
            ("VIDA", format!("{}", stats.health as u32), better(stats.health, base.health)),
            ("DANO", format!("{}", stats.damage as u32), better(stats.damage, base.damage)),
            (
                "RECARGA",
                format!("{:.2} S", stats.reload).replace('.', ","),
                better(base.reload, stats.reload),
            ),
            ("ALCANCE", format!("{}", stats.range as u32), better(stats.range, base.range)),
            (
                "REPARO",
                if stats.repair > 0.0 {
                    format!("{}/S", stats.repair as u32)
                } else {
                    "-".into()
                },
                better(stats.repair, base.repair),
            ),
        ]
    }

    fn draw_difficulty_card(&self, ctx: &mut dyn GameContext<Action>, i: usize, (p, z): (Vec2, Vec2), s: f32) {
        let kind = [UnitKind::Runner, UnitKind::Guard, UnitKind::Brute][i];
        let foot = p + Vec2::new(z.x / s * 0.5, 80.0) * s;
        if !self.draw_unit_portrait(ctx, foot, 42.0 * s, kind, false) {
            Self::draw_goblin(ctx, foot, 0.9 * s, kind, Faction::Player, Vec2::ZERO, false, i == 2);
        }
        let center = p.x + z.x * 0.5;
        Self::draw_text_centered(ctx, Difficulty::ALL[i].name(), center, p.y + 95.0 * s, 1.25 * s, gold());
        Self::draw_text_centered(
            ctx,
            [
                "AVANCO LENTO E EXERCITO SIMPLES",
                "ADAPTA TROPAS E MELHORIAS",
                "REAGE RAPIDO E FOCA ALVOS",
            ][i],
            center,
            p.y + 124.0 * s,
            0.9 * s,
            parchment(),
        );
    }

    fn stage_summary_line(&self) -> String {
        format!(
            "FASE: {}   -   HEROI: {}   -   TORRE: {}",
            self.clan.stage.name(),
            self.clan.hero_kind.name(),
            self.clan.tower_kind.name()
        )
    }

    /// Under the difficulty cards: what was chosen, and the tower's level.
    fn draw_stage_summary(&self, ctx: &mut dyn GameContext<Action>, top: f32, width: f32, s: f32) {
        Self::draw_text_centered(
            ctx,
            &self.stage_summary_line(),
            width * 0.5,
            top + 18.0 * s,
            0.95 * s,
            parchment(),
        );
        let level = self.profile.tower_level(self.clan.tower_kind);
        let progress = if level.needed == 0 {
            "NIVEL MAXIMO".to_string()
        } else {
            format!("{} / {} XP PARA O NIVEL {}", level.into, level.needed, level.level + 1)
        };
        Self::draw_text_centered(ctx, &format!("NIVEL DA TORRE: {}", level.level), width * 0.5, top + 40.0 * s, 1.2 * s, gold());
        Self::draw_text_centered(ctx, &progress, width * 0.5, top + 54.0 * s, 0.9 * s, parchment());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [(f32, f32); 6] = [
        (960.0, 540.0),
        (1280.0, 720.0),
        (1366.0, 768.0),
        (1920.0, 1080.0),
        (1024.0, 768.0),
        (1280.0, 1024.0),
    ];

    fn overlap((a, az): (Vec2, Vec2), (b, bz): (Vec2, Vec2)) -> bool {
        a.x < b.x + bz.x && b.x < a.x + az.x && a.y < b.y + bz.y && b.y < a.y + az.y
    }

    fn center((p, z): (Vec2, Vec2)) -> Vec2 {
        p + z * 0.5
    }

    fn select_screen() -> UnitesWar {
        let mut game = UnitesWar::new();
        game.open_stage_select();
        game
    }

    #[test]
    fn the_choices_come_one_step_at_a_time() {
        let mut game = select_screen();
        assert_eq!(game.stage_step, StageStep::Stage);
        game.stage_click(center(UnitesWar::stage_choice_rect(1, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.clan.stage, Stage::ForestNight);
        assert_eq!(game.stage_step, StageStep::Stage, "choosing does not move on");
        game.stage_next();
        assert_eq!(game.stage_step, StageStep::Hero);
        game.stage_click(center(UnitesWar::hero_choice_rect(1, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.clan.hero_kind, HeroKind::Mage);
        assert_eq!(game.stage_step, StageStep::Hero, "choosing does not move on");
        game.stage_click(center(UnitesWar::stage_nav_rect(1, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.stage_step, StageStep::Tower);
        game.stage_click(center(UnitesWar::tower_choice_rect(3, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.clan.tower_kind, TowerKind::Bombard);
        game.stage_next();
        assert_eq!(game.stage_step, StageStep::Difficulty);
        game.stage_click(center(UnitesWar::difficulty_rect(2, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.clan.difficulty, Difficulty::Warlord);
        assert_eq!(game.screen, ScreenState::StageSelect, "the difficulty card only chooses");
        game.stage_click(center(UnitesWar::stage_nav_rect(1, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.screen, ScreenState::Battle);
        assert_eq!(game.sides[Faction::Player].castle.kind, TowerKind::Bombard);
        assert_eq!(game.clan.hero_kind, HeroKind::Mage);
        assert_eq!(game.clan.difficulty, Difficulty::Warlord);
        assert_eq!(game.clan.stage, Stage::ForestNight);
        // The battle's XP goes to the kind of tower that fought it.
        game.sides[Faction::Enemy].castle.health = 0.0;
        game.update_battle(0.016, WORLD_WIDTH, WORLD_HEIGHT);
        assert!(game.profile.tower(TowerKind::Bombard).xp > 0);
        assert_eq!(game.profile.tower(TowerKind::Fortress).xp, 0);
        // The next visit starts again from the stage, keeping the choices.
        game.open_stage_select();
        assert_eq!(game.stage_step, StageStep::Stage);
        assert_eq!(game.clan.tower_kind, TowerKind::Bombard);
        assert_eq!(game.clan.stage, Stage::ForestNight);
    }

    #[test]
    fn back_walks_the_steps_then_leaves_and_tabs_jump() {
        let mut game = select_screen();
        game.stage_click(center(UnitesWar::stage_step_rect(3, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.stage_step, StageStep::Difficulty);
        game.stage_click(center(UnitesWar::stage_nav_rect(0, 960.0, 540.0)), 960.0, 540.0);
        assert_eq!(game.stage_step, StageStep::Tower);
        game.stage_back();
        assert_eq!(game.stage_step, StageStep::Hero);
        game.stage_back();
        assert_eq!(game.stage_step, StageStep::Stage);
        assert_eq!(game.screen, ScreenState::StageSelect);
        game.stage_back();
        assert_eq!(game.screen, ScreenState::Menu);
    }

    #[test]
    fn the_arrows_cycle_the_current_choice() {
        assert_eq!(cycle(0, 5, -1), 4);
        assert_eq!(cycle(4, 5, 1), 0);
        assert_eq!(cycle(1, 3, 1), 2);
        let mut game = select_screen();
        game.stage_step = StageStep::Tower;
        let (cards, chosen) = game.stage_cards(960.0, 540.0);
        assert_eq!((cards.len(), chosen), (TowerKind::ALL.len(), 0));
        game.choose_stage_card(cycle(chosen, cards.len(), -1));
        assert_eq!(game.clan.tower_kind, TowerKind::Sanctuary);
    }

    #[test]
    fn every_step_fits_on_screen_without_overlaps() {
        for (width, height) in SCREENS {
            let s = UnitesWar::view_scale(width, height);
            let navs: Vec<_> = (0..2).map(|i| UnitesWar::stage_nav_rect(i, width, height)).collect();
            let tabs: Vec<_> = (0..StageStep::ALL.len()).map(|i| UnitesWar::stage_step_rect(i, width, height)).collect();
            assert!(!overlap(navs[0], navs[1]));
            for step in StageStep::ALL {
                let mut game = select_screen();
                game.stage_step = step;
                let (cards, _) = game.stage_cards(width, height);
                // The summary and the tower's level sit under the difficulty
                // cards.
                let extra = if step == StageStep::Difficulty { 64.0 * s } else { 0.0 };
                if step == StageStep::Tower {
                    for (i, &card) in cards.iter().enumerate() {
                        // The tree's strip lies inside its card, under the
                        // stats and the level.
                        let (p, z) = UnitesWar::skill_tree_button_rect(i, width, height);
                        assert!(p.x >= card.0.x && p.x + z.x <= card.0.x + card.1.x);
                        assert!(p.y >= card.0.y + 256.0 * s && p.y + z.y <= card.0.y + card.1.y);
                    }
                }
                for (i, &(p, z)) in cards.iter().enumerate() {
                    assert!(p.x >= 0.0 && p.x + z.x <= width, "{step:?} at {width}x{height}");
                    assert!(cards[..i].iter().all(|other| !overlap(*other, (p, z))));
                    assert!(tabs.iter().all(|tab| tab.0.y + tab.1.y + 40.0 * s < p.y), "room for the title");
                    assert!(p.y + z.y + extra < navs[0].0.y, "{step:?} at {width}x{height}");
                }
            }
            for &(p, z) in navs.iter().chain(&tabs) {
                assert!(p.x >= 0.0 && p.x + z.x <= width && p.y >= 0.0 && p.y + z.y <= height);
            }
        }
    }

    #[test]
    fn card_texts_fit_and_use_known_glyphs() {
        for kind in TowerKind::ALL {
            assert!(UnitesWar::text_width(kind.name(), 1.0) <= TOWER_CARD.x - 12.0);
            let lines = UnitesWar::wrap_text(kind.description(), TOWER_CARD.x - 16.0, 0.75);
            assert!(lines.len() <= 3, "{} wraps into too many lines", kind.name());
            for (label, value, _) in UnitesWar::tower_stat_rows(kind) {
                let row = UnitesWar::text_width(label, 0.8) + UnitesWar::text_width(&value, 0.8);
                assert!(row + 30.0 <= TOWER_CARD.x);
                assert!(label.chars().chain(value.chars()).all(UnitesWar::has_glyph));
            }
        }
        for kind in HeroKind::ALL {
            assert!(UnitesWar::text_width(kind.name(), 1.5) <= HERO_CARD.x - 12.0);
        }
        for stage in Stage::ALL {
            assert!(UnitesWar::text_width(stage.name(), 1.5) <= STAGE_CARD.x - 12.0);
            assert!(UnitesWar::text_width(stage.name(), 2.8) <= 900.0, "the screen's heading");
            let lines = UnitesWar::wrap_text(stage.description(), STAGE_CARD.x - 24.0, 0.9);
            assert_eq!(lines.len(), 1, "{} wraps", stage.name());
            assert!(stage.name().chars().chain(stage.description().chars()).all(UnitesWar::has_glyph));
            for hero in HeroKind::ALL {
                for tower in TowerKind::ALL {
                    let mut game = UnitesWar::new();
                    (game.clan.stage, game.clan.hero_kind, game.clan.tower_kind) = (stage, hero, tower);
                    let line = game.stage_summary_line();
                    assert!(UnitesWar::text_width(&line, 0.95) <= 900.0, "{line}");
                    assert!(line.chars().all(UnitesWar::has_glyph));
                }
            }
        }
        // The preview, the name, the description and the mark fit the card.
        const { assert!(10.0 + STAGE_PREVIEW.y + 2.0 < 170.0 - 4.0 && 208.0 + 10.0 <= STAGE_CARD.y) };
        const { assert!(STAGE_PREVIEW.x + 2.0 * 2.0 < STAGE_CARD.x) };
        assert!(UnitesWar::text_width("ARVORE DE HABILIDADES", 0.75) <= TREE_STRIP.x - 10.0);
        assert!(UnitesWar::text_width("ARVORE: 19 PONTOS LIVRES", 0.75) <= TREE_STRIP.x - 10.0);
        for step in StageStep::ALL {
            assert!(UnitesWar::text_width(step.label(), 1.1) <= STEP_TAB.x - 8.0);
            assert!(UnitesWar::text_width(step.hint(), 0.9) <= 900.0);
            assert!(step.hint().chars().chain(step.title().chars()).all(UnitesWar::has_glyph));
        }
    }
}

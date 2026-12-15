//! The screen of a tower kind's skill tree, opened from its card on the tower
//! step of the stage select. A click on a skill spends a point in it;
//! Redefinir gives every point back. The skills themselves are in skills.rs.

use super::*;
use skills::{BRANCHES, BRANCH_NAMES, SKILL_TIERS};

const TREE_PANEL: Vec2 = Vec2::new(820.0, 430.0);
const TREE_SLOT: Vec2 = Vec2::new(176.0, 48.0);
const TREE_BUTTON: Vec2 = Vec2::new(170.0, 30.0);

fn gold() -> Color {
    Color::from_rgba8(230, 199, 123, 255)
}
fn parchment() -> Color {
    Color::from_rgba8(213, 210, 175, 255)
}
fn dim() -> Color {
    Color::from_rgba8(128, 132, 104, 255)
}
/// The tower's colour for its level: the gold of the stage select's stones.
pub(super) fn tower_stone() -> Color {
    Color::from_rgba8(196, 168, 104, 255)
}

impl UnitesWar {
    pub(super) fn skill_tree_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let size = TREE_PANEL * s;
        (Vec2::new(width, height) * 0.5 - size * 0.5, size)
    }

    /// Skill `tier` of branch `branch`, inside the panel. Branches stand side
    /// by side and grow up from the trunk.
    pub(super) fn skill_slot_rect(branch: usize, tier: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (p, z) = Self::skill_tree_rect(width, height);
        let center = Vec2::new(
            p.x + z.x * (branch as f32 + 0.5) / BRANCHES as f32,
            p.y + (262.0 - tier as f32 * 68.0) * s,
        );
        (center - TREE_SLOT * s * 0.5, TREE_SLOT * s)
    }

    /// The tower's level at the foot of the tree.
    fn skill_root_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (p, z) = Self::skill_tree_rect(width, height);
        let size = Vec2::new(150.0, 34.0) * s;
        (Vec2::new(p.x + z.x * 0.5 - size.x * 0.5, p.y + 318.0 * s), size)
    }

    /// Redefinir (0) and Fechar (1), side by side at the bottom.
    pub(super) fn skill_tree_button_bar_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (p, z) = Self::skill_tree_rect(width, height);
        let size = TREE_BUTTON * s;
        let x = p.x + z.x * 0.5 + if index == 0 { -size.x - 8.0 * s } else { 8.0 * s };
        (Vec2::new(x, p.y + z.y - size.y - 12.0 * s), size)
    }

    fn hovered_skill(mouse: Vec2, width: f32, height: f32) -> Option<(usize, usize)> {
        (0..BRANCHES)
            .flat_map(|branch| (0..SKILL_TIERS).map(move |tier| (branch, tier)))
            .find(|&(branch, tier)| {
                let (p, z) = Self::skill_slot_rect(branch, tier, width, height);
                Self::point_in_rect(mouse, p, z)
            })
    }

    /// A click in the open tree: learn a skill, give the points back or close.
    pub(super) fn skill_tree_click(&mut self, mouse: Vec2, width: f32, height: f32) {
        let kind = self.clan.tower_kind;
        if let Some((branch, tier)) = Self::hovered_skill(mouse, width, height) {
            if self.profile.learn_skill(kind, branch, tier).is_ok() {
                self.click();
            }
            return;
        }
        let (p, z) = Self::skill_tree_button_bar_rect(0, width, height);
        if Self::point_in_rect(mouse, p, z) {
            self.click();
            self.profile.reset_skills(kind);
            return;
        }
        let (p, z) = Self::skill_tree_button_bar_rect(1, width, height);
        if Self::point_in_rect(mouse, p, z) {
            self.click();
            self.skill_tree_open = false;
        }
    }

    /// Esc or Enter close the tree; clicks go to `skill_tree_click`.
    pub(super) fn update_skill_tree(&mut self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        let input = ctx.input();
        if input.just_pressed(Action::Exit) || input.just_pressed(Action::Confirm) {
            self.click();
            self.skill_tree_open = false;
            return;
        }
        if input.just_pressed(Action::Click)
            && let Some(mouse) = input.mouse_position()
        {
            self.skill_tree_click(mouse, width, height);
        }
    }

    pub(super) fn draw_skill_tree(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        let s = Self::view_scale(width, height);
        let kind = self.clan.tower_kind;
        let level = self.profile.tower_level(kind);
        let ranks = &self.profile.tower(kind).skills;
        let points = level.skill_points();
        let free = self.profile.free_skill_points(kind);
        let tree = kind.skill_tree();
        let mouse = ctx.input().mouse_position();
        let hovered = mouse.and_then(|m| Self::hovered_skill(m, width, height));

        ctx.draw_rect(Vec2::ZERO, Vec2::new(width, height), Color::from_rgba8(12, 18, 12, 170));
        let (p, z) = Self::skill_tree_rect(width, height);
        Self::wood_panel(ctx, p, z, s, true);
        let center = p.x + z.x * 0.5;
        Self::draw_text_centered(ctx, "ARVORE DE HABILIDADES", center, p.y + 16.0 * s, 2.0 * s, gold());
        Self::draw_text_centered(
            ctx,
            &format!("{} - NIVEL {} - {} - PONTOS LIVRES: {free}", kind.name(), level.level, level.xp_text()),
            center,
            p.y + 44.0 * s,
            1.1 * s,
            parchment(),
        );

        let branch_color = Color::from_rgba8(96, 84, 58, 255);
        let grown = Color::from_rgba8(178, 150, 84, 255);
        let (root, root_size) = Self::skill_root_rect(width, height);
        let trunk = Vec2::new(root.x + root_size.x * 0.5, root.y);
        for (b, skills) in tree.iter().enumerate() {
            // From the trunk to the branch's first skill, then skill to skill;
            // a stretch turns gold once the skill under it is learned.
            let (first, first_size) = Self::skill_slot_rect(b, 0, width, height);
            Self::draw_line(ctx, trunk, first + Vec2::new(first_size.x * 0.5, first_size.y), 3.0 * s, grown);
            for tier in 1..SKILL_TIERS {
                let (below, size) = Self::skill_slot_rect(b, tier - 1, width, height);
                let (above, _) = Self::skill_slot_rect(b, tier, width, height);
                let open = ranks[b][tier - 1] >= skills[tier - 1].max_rank;
                Self::draw_line(
                    ctx,
                    below + Vec2::new(size.x * 0.5, 0.0),
                    above + Vec2::new(size.x * 0.5, size.y),
                    3.0 * s,
                    if open { grown } else { branch_color },
                );
            }
            let (top, top_size) = Self::skill_slot_rect(b, SKILL_TIERS - 1, width, height);
            Self::draw_text_centered(ctx, BRANCH_NAMES[b], top.x + top_size.x * 0.5, top.y - 18.0 * s, 1.1 * s, gold());
            for (tier, skill) in skills.iter().enumerate() {
                let (sp, sz) = Self::skill_slot_rect(b, tier, width, height);
                let rank = ranks[b][tier];
                let learnable = skills::can_learn(kind, ranks, points, b, tier).is_ok();
                let (fill, border) = if rank >= skill.max_rank {
                    (Color::from_rgba8(74, 64, 34, 255), gold())
                } else if rank > 0 || learnable {
                    (Color::from_rgba8(44, 48, 34, 255), Color::from_rgba8(150, 150, 104, 255))
                } else {
                    (Color::from_rgba8(30, 34, 27, 255), Color::from_rgba8(70, 70, 54, 255))
                };
                let border = if hovered == Some((b, tier)) { border.lerp(Color::WHITE, 0.35) } else { border };
                Self::draw_hud_panel(ctx, sp, sz, s * 0.6, fill, border);
                let locked = rank == 0 && !learnable;
                let mid = sp.x + sz.x * 0.5;
                Self::draw_text_centered(ctx, skill.name, mid, sp.y + 11.0 * s, 0.85 * s, if locked { dim() } else { gold() });
                Self::draw_text_centered(
                    ctx,
                    &format!("{}/{}", rank, skill.max_rank),
                    mid,
                    sp.y + 28.0 * s,
                    s,
                    if locked { dim() } else { parchment() },
                );
            }
        }
        Self::draw_hud_panel(ctx, root, root_size, s * 0.6, tower_stone(), Color::from_rgba8(60, 48, 30, 255));
        Self::draw_text_centered(
            ctx,
            &format!("NIVEL {}", level.level),
            trunk.x,
            root.y + root_size.y * 0.5 - 5.0 * s,
            1.4 * s,
            Color::from_rgba8(24, 28, 20, 255),
        );

        // The skill under the mouse, and whether it can take a point.
        let (line, status) = match hovered {
            Some((b, tier)) => {
                let skill = &tree[b][tier];
                let status = match skills::can_learn(kind, ranks, points, b, tier) {
                    Ok(()) => "CLIQUE PARA GASTAR UM PONTO".to_string(),
                    Err(block) => block.text().to_string(),
                };
                (format!("{}: {}", skill.name, skill.description), status)
            }
            None => (
                "PASSE O MOUSE SOBRE UMA HABILIDADE PARA VER O QUE ELA FAZ.".to_string(),
                "CADA NIVEL DA TORRE RENDE UM PONTO. COMPLETE UMA HABILIDADE PARA ABRIR A SEGUINTE.".to_string(),
            ),
        };
        Self::draw_text_centered(ctx, &line, center, p.y + 361.0 * s, 0.9 * s, parchment());
        Self::draw_text_centered(ctx, &status, center, p.y + 374.0 * s, 0.85 * s, gold());

        for (index, label) in ["REDEFINIR PONTOS", "FECHAR"].into_iter().enumerate() {
            let rect = Self::skill_tree_button_bar_rect(index, width, height);
            let over = mouse.is_some_and(|m| Self::point_in_rect(m, rect.0, rect.1));
            Self::wood_panel(ctx, rect.0, rect.1, s, over);
            Self::draw_text_centered(ctx, label, rect.0.x + rect.1.x * 0.5, rect.0.y + 10.5 * s, 1.1 * s, gold());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_fits_its_panel_on_every_screen() {
        for (width, height) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0), (1024.0, 768.0), (1280.0, 1024.0)] {
            let (p, z) = UnitesWar::skill_tree_rect(width, height);
            assert!(p.x >= 0.0 && p.y >= 0.0 && p.x + z.x <= width && p.y + z.y <= height);
            let inside = |(q, y): (Vec2, Vec2)| q.x >= p.x && q.y >= p.y && q.x + y.x <= p.x + z.x && q.y + y.y <= p.y + z.y;
            let mut boxes = vec![
                UnitesWar::skill_root_rect(width, height),
                UnitesWar::skill_tree_button_bar_rect(0, width, height),
                UnitesWar::skill_tree_button_bar_rect(1, width, height),
            ];
            for branch in 0..BRANCHES {
                for tier in 0..SKILL_TIERS {
                    boxes.push(UnitesWar::skill_slot_rect(branch, tier, width, height));
                }
            }
            for (i, &rect) in boxes.iter().enumerate() {
                assert!(inside(rect), "box {i} at {width}x{height}");
                for &other in &boxes[..i] {
                    let apart = rect.0.x + rect.1.x <= other.0.x
                        || other.0.x + other.1.x <= rect.0.x
                        || rect.0.y + rect.1.y <= other.0.y
                        || other.0.y + other.1.y <= rect.0.y;
                    assert!(apart, "box {i} overlaps at {width}x{height}");
                }
            }
        }
        // The texts at the foot fit the panel.
        let longest = TowerKind::ALL
            .iter()
            .flat_map(|kind| kind.skill_tree().iter().flatten())
            .map(|skill| UnitesWar::text_width(&format!("{}: {}", skill.name, skill.description), 0.9))
            .fold(0.0, f32::max);
        assert!(longest <= TREE_PANEL.x - 24.0, "{longest}");
        assert!(
            UnitesWar::text_width(
                "CADA NIVEL DA TORRE RENDE UM PONTO. COMPLETE UMA HABILIDADE PARA ABRIR A SEGUINTE.",
                0.85
            ) <= TREE_PANEL.x - 24.0
        );
    }

    #[test]
    fn each_tower_card_opens_its_own_tree() {
        let mut game = UnitesWar::new();
        game.open_stage_select();
        game.stage_step = StageStep::Tower;
        let (p, z) = UnitesWar::skill_tree_button_rect(2, 960.0, 540.0);
        game.stage_click(p + z * 0.5, 960.0, 540.0);
        assert!(game.skill_tree_open);
        assert_eq!(game.clan.tower_kind, TowerKind::Watchtower, "the tree is the card's tower's");
        game.skill_tree_open = false;
        game.stage_step = StageStep::Hero;
        game.stage_click(p + z * 0.5, 960.0, 540.0);
        assert!(!game.skill_tree_open, "the buttons belong to the tower step");
    }

    #[test]
    fn clicks_learn_skills_in_order_and_redefinir_gives_the_points_back() {
        let mut game = UnitesWar::new();
        game.clan.tower_kind = TowerKind::Bastion;
        game.profile.towers[TowerKind::Bastion.index()].xp = 450; // Level 4: 3 points.
        game.skill_tree_open = true;
        let click = |game: &mut UnitesWar, branch, tier| {
            let (p, z) = UnitesWar::skill_slot_rect(branch, tier, 960.0, 540.0);
            game.skill_tree_click(p + z * 0.5, 960.0, 540.0);
        };
        click(&mut game, 1, 1);
        assert_eq!(game.profile.tower(TowerKind::Bastion).skills[1], [0, 0, 0], "locked behind Muro duplo");
        for _ in 0..4 {
            click(&mut game, 1, 0);
        }
        assert_eq!(game.profile.tower(TowerKind::Bastion).skills[1], [3, 0, 0], "three points, three ranks");
        assert_eq!(game.profile.tower(TowerKind::Fortress).skills, SkillRanks::default(), "kinds keep their own");
        let (p, z) = UnitesWar::skill_tree_button_bar_rect(0, 960.0, 540.0);
        game.skill_tree_click(p + z * 0.5, 960.0, 540.0);
        assert_eq!(game.profile.tower(TowerKind::Bastion).skills, SkillRanks::default());
        let (p, z) = UnitesWar::skill_tree_button_bar_rect(1, 960.0, 540.0);
        game.skill_tree_click(p + z * 0.5, 960.0, 540.0);
        assert!(!game.skill_tree_open);
    }
}

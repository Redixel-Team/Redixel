use super::*;

fn gold() -> Color {
    Color::from_rgba8(230, 199, 123, 255)
}
fn parchment() -> Color {
    Color::from_rgba8(213, 210, 175, 255)
}

impl UnitesWar {
    pub(super) fn wood_panel(ctx: &mut dyn GameContext<Action>, pos: Vec2, size: Vec2, scale: f32, selected: bool) {
        Self::draw_hud_panel(
            ctx,
            pos,
            size,
            scale,
            if selected {
                Color::from_rgba8(74, 84, 49, 255)
            } else {
                Color::from_rgba8(44, 48, 35, 255)
            },
            if selected {
                gold()
            } else {
                Color::from_rgba8(109, 108, 73, 255)
            },
        );
        for x in [6.0 * scale, size.x - 6.0 * scale] {
            for y in [6.0 * scale, size.y - 6.0 * scale] {
                Self::ellipse(
                    ctx,
                    pos + Vec2::new(x, y),
                    Vec2::splat(1.4 * scale),
                    Color::from_rgba8(163, 149, 96, 255),
                );
            }
        }
    }

    pub(super) fn draw_war_menu(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        self.draw_forest_world(ctx, width, height);
        let s = Self::view_scale(width, height);
        ctx.draw_rect(Vec2::ZERO, Vec2::new(width, height), Color::from_rgba8(20, 31, 19, 115));
        let panel = Vec2::new(width * 0.5 - 225.0 * s, height * 0.12);
        Self::wood_panel(ctx, panel, Vec2::new(450.0 * s, height * 0.81), s, false);
        Self::draw_text_centered(ctx, "UNITES WAR", width * 0.5, height * 0.19, 4.4 * s, gold());
        Self::draw_text_centered(ctx, "A FLORESTA DOS GOBLINS", width * 0.5, height * 0.28, 1.65 * s, parchment());
        Self::draw_text_centered(
            ctx,
            "UM CLA. UMA TORRE. TODA A FLORESTA.",
            width * 0.5,
            height * 0.36,
            0.95 * s,
            Color::from_rgba8(156, 180, 123, 255),
        );
        for (i, label) in ["JOGAR", "CONFIGURAÇÕES", "SAIR"].into_iter().enumerate() {
            let (p, z) = Self::menu_button_rect(i, width, height);
            let hovered = ctx
                .input()
                .mouse_position()
                .is_some_and(|m| Self::point_in_rect(m, p, z));
            Self::wood_panel(ctx, p, z, s, hovered);
            Self::draw_text_centered(ctx, label, width * 0.5, p.y + 18.0 * s, 1.8 * s, gold());
        }
        Self::draw_text_centered(
            ctx,
            "RECRUTE. EVOLUA. CONQUISTE.",
            width * 0.5,
            height * 0.86,
            1.1 * s,
            parchment(),
        );
    }
}

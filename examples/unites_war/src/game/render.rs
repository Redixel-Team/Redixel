use super::*;

impl UnitesWar {
    pub(super) fn draw_quad(ctx: &mut dyn GameContext<Action>, p1: Vec2, p2: Vec2, p3: Vec2, p4: Vec2, color: Color) {
        ctx.draw_triangle(p1, p2, p3, color);
        ctx.draw_triangle(p1, p3, p4, color);
    }

    pub(super) fn draw_line(ctx: &mut dyn GameContext<Action>, start: Vec2, end: Vec2, width: f32, color: Color) {
        let direction: Vec2 = (end - start).normalise();
        let normal: Vec2 = Vec2::new(-direction.y, direction.x) * width * 0.5;
        Self::draw_quad(ctx, start + normal, end + normal, end - normal, start - normal, color);
    }

    /// Draws an extruded rectangle using the engine's existing triangle API.
    /// The offset represents the projected depth of the back face.
    pub(super) fn draw_prism(ctx: &mut dyn GameContext<Action>, pos: Vec2, size: Vec2, depth: Vec2, color: Color) {
        let top_left: Vec2 = pos;
        let top_right: Vec2 = pos + Vec2::new(size.x, 0.0);
        let bottom_right: Vec2 = pos + size;
        let bottom_left: Vec2 = pos + Vec2::new(0.0, size.y);

        Self::draw_quad(
            ctx,
            top_left + depth,
            top_right + depth,
            top_right,
            top_left,
            color.lerp(Color::WHITE, 0.24),
        );
        Self::draw_quad(
            ctx,
            top_right + depth,
            bottom_right + depth,
            bottom_right,
            top_right,
            color.lerp(Color::BLACK, 0.28),
        );
        Self::draw_quad(ctx, top_left, top_right, bottom_right, bottom_left, color);
    }

    pub(super) fn draw_chamfered_rect(
        ctx: &mut dyn GameContext<Action>,
        pos: Vec2,
        size: Vec2,
        corner: f32,
        color: Color,
    ) {
        let corner: f32 = corner.min(size.x * 0.25).min(size.y * 0.25);
        let center: Vec2 = pos + size * 0.5;
        let points: [Vec2; 8] = [
            pos + Vec2::new(corner, 0.0),
            pos + Vec2::new(size.x - corner, 0.0),
            pos + Vec2::new(size.x, corner),
            pos + Vec2::new(size.x, size.y - corner),
            pos + Vec2::new(size.x - corner, size.y),
            pos + Vec2::new(corner, size.y),
            pos + Vec2::new(0.0, size.y - corner),
            pos + Vec2::new(0.0, corner),
        ];
        for index in 0..points.len() {
            ctx.draw_triangle(center, points[index], points[(index + 1) % points.len()], color);
        }
    }

    pub(super) fn draw_hud_panel(
        ctx: &mut dyn GameContext<Action>,
        pos: Vec2,
        size: Vec2,
        scale: f32,
        fill: Color,
        border: Color,
    ) {
        Self::draw_chamfered_rect(ctx, pos, size, 11.0 * scale, border);
        Self::draw_chamfered_rect(
            ctx,
            pos + Vec2::splat(2.0 * scale),
            size - Vec2::splat(4.0 * scale),
            9.0 * scale,
            fill,
        );
        ctx.draw_rect(
            pos + Vec2::new(12.0, 3.0) * scale,
            Vec2::new((size.x - 24.0 * scale).max(0.0), 2.0 * scale),
            Color::from_rgba8(225, 237, 229, 80),
        );
    }

    pub(super) fn draw_bar(ctx: &mut dyn GameContext<Action>, pos: Vec2, size: Vec2, ratio: f32, fill: Color) {
        ctx.draw_rect(pos, size, Color::from_rgba8(28, 31, 35, 255));
        let inset: f32 = 3.0_f32.min(size.x * 0.25).min(size.y * 0.25);
        ctx.draw_rect(
            pos + Vec2::splat(inset),
            Vec2::new((size.x - inset * 2.0) * ratio.clamp(0.0, 1.0), size.y - inset * 2.0),
            fill,
        );
    }

    pub(super) fn glyph_rows(character: char) -> [u8; 7] {
        match character.to_ascii_uppercase() {
            'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
            'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
            'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111],
            'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
            'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
            'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
            'G' => [0b01111, 0b10000, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
            'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
            'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
            'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
            'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
            'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
            'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
            'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
            'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
            'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
            'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
            'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
            'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
            'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
            'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
            'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
            'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
            'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
            'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
            'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
            '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
            '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
            '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
            '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
            '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
            '5' => [0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110],
            '6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
            '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
            '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
            '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
            '/' => [1, 2, 2, 4, 8, 8, 16],
            '+' => [0, 4, 4, 31, 4, 4, 0],
            '%' => [17, 2, 4, 4, 8, 16, 17],
            '-' => [0, 0, 0, 0b11111, 0, 0, 0],
            ':' => [0, 0b00100, 0b00100, 0, 0b00100, 0b00100, 0],
            '.' => [0, 0, 0, 0, 0, 0b00100, 0b00100],
            '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
            ',' => [0, 0, 0, 0, 0, 0b00100, 0b01000],
            _ => [0; 7],
        }
    }

    /// A Portuguese accented letter as its plain letter and the two rows of
    /// its mark: above the letter, with a row of space, or under it for the
    /// cedilla.
    pub(super) fn accent(character: char) -> Option<(char, [u8; 2], bool)> {
        const ACUTE: [u8; 2] = [0b00010, 0b00100];
        const GRAVE: [u8; 2] = [0b01000, 0b00100];
        const CIRCUMFLEX: [u8; 2] = [0b00100, 0b01010];
        const TILDE: [u8; 2] = [0b01101, 0b10110];
        const CEDILLA: [u8; 2] = [0b00100, 0b01100];
        let (base, mark) = match character {
            'Á' | 'á' => ('A', ACUTE),
            'À' | 'à' => ('A', GRAVE),
            'Â' | 'â' => ('A', CIRCUMFLEX),
            'Ã' | 'ã' => ('A', TILDE),
            'É' | 'é' => ('E', ACUTE),
            'Ê' | 'ê' => ('E', CIRCUMFLEX),
            'Í' | 'í' => ('I', ACUTE),
            'Ó' | 'ó' => ('O', ACUTE),
            'Ô' | 'ô' => ('O', CIRCUMFLEX),
            'Õ' | 'õ' => ('O', TILDE),
            'Ú' | 'ú' => ('U', ACUTE),
            'Ç' | 'ç' => return Some(('C', CEDILLA, true)),
            _ => return None,
        };
        Some((base, mark, false))
    }

    /// Whether the font draws `character`: a space draws nothing on purpose.
    #[cfg(test)]
    pub(super) fn has_glyph(character: char) -> bool {
        let base = Self::accent(character).map_or(character, |(base, _, _)| base);
        base == ' ' || Self::glyph_rows(base) != [0; 7]
    }

    pub(super) fn text_width(text: &str, scale: f32) -> f32 {
        let count: usize = text.chars().count();
        if count == 0 {
            0.0
        } else {
            (count as f32 * 6.0 - 1.0) * scale
        }
    }

    pub(super) fn draw_text(ctx: &mut dyn GameContext<Action>, text: &str, pos: Vec2, scale: f32, color: Color) {
        for (character_index, character) in text.chars().enumerate() {
            let origin = pos + Vec2::new(character_index as f32 * 6.0 * scale, 0.0);
            let mut plot = |row: f32, bits: u8| {
                for column in 0..5 {
                    if bits & (1 << (4 - column)) != 0 {
                        ctx.draw_rect(origin + Vec2::new(column as f32, row) * scale, Vec2::splat(scale), color);
                    }
                }
            };
            let (base, mark) = match Self::accent(character) {
                Some((base, rows, below)) => (base, Some((rows, if below { 7.0 } else { -3.0 }))),
                None => (character, None),
            };
            for (row, bits) in Self::glyph_rows(base).into_iter().enumerate() {
                plot(row as f32, bits);
            }
            if let Some((rows, first)) = mark {
                plot(first, rows[0]);
                plot(first + 1.0, rows[1]);
            }
        }
    }

    pub(super) fn draw_text_centered(
        ctx: &mut dyn GameContext<Action>,
        text: &str,
        center_x: f32,
        y: f32,
        scale: f32,
        color: Color,
    ) {
        let x: f32 = center_x - Self::text_width(text, scale) * 0.5;
        Self::draw_text(ctx, text, Vec2::new(x, y), scale, color);
    }

    pub(super) fn draw_spell_icon(ctx: &mut dyn GameContext<Action>, center: Vec2, scale: f32, ready: bool) {
        let color: Color = if ready {
            Color::from_rgba8(111, 226, 209, 255)
        } else {
            Color::from_rgba8(91, 112, 118, 255)
        };
        Self::draw_quad(
            ctx,
            center + Vec2::new(-11.0, 0.0) * scale,
            center + Vec2::new(0.0, -15.0) * scale,
            center + Vec2::new(11.0, 0.0) * scale,
            center + Vec2::new(0.0, 15.0) * scale,
            color,
        );
        ctx.draw_triangle(
            center + Vec2::new(1.0, -10.0) * scale,
            center + Vec2::new(-5.0, 2.0) * scale,
            center + Vec2::new(2.0, 1.0) * scale,
            Color::from_rgba8(245, 236, 139, 255),
        );
        ctx.draw_triangle(
            center + Vec2::new(-2.0, 0.0) * scale,
            center + Vec2::new(5.0, -1.0) * scale,
            center + Vec2::new(-1.0, 11.0) * scale,
            Color::from_rgba8(245, 236, 139, 255),
        );
    }

    pub(super) fn draw_end_overlay(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        // The end screen waits for the tower's fall to play out.
        if self.state == BattleState::Playing || self.impact.finale > 0.0 {
            return;
        }
        let s = Self::view_scale(width, height);
        let victory = self.state == BattleState::Victory;
        let gold = Color::from_rgba8(230, 199, 123, 255);
        let green = Color::from_rgba8(167, 183, 140, 255);
        let bright = Color::from_rgba8(255, 236, 160, 255);
        let parchment = Color::from_rgba8(213, 210, 175, 255);
        ctx.draw_rect(Vec2::ZERO, Vec2::new(width, height), Color::from_rgba8(17, 25, 18, 180));
        let size = Vec2::new(560.0, 352.0) * s;
        let pos = Vec2::new(width * 0.5, height * 0.5) - size * 0.5;
        let center = width * 0.5;
        Self::wood_panel(ctx, pos, size, s, true);
        Self::draw_text_centered(
            ctx,
            if victory { "VITORIA DO CLA!" } else { "A TORRE CAIU" },
            center,
            pos.y + 26.0 * s,
            3.1 * s,
            gold,
        );
        Self::draw_text_centered(
            ctx,
            if victory {
                "A FLORESTA AGORA E SUA."
            } else {
                "REUNA SEUS GOBLINS E TENTE NOVAMENTE."
            },
            center,
            pos.y + 62.0 * s,
            1.1 * s,
            Color::WHITE,
        );
        Self::draw_text_centered(
            ctx,
            &format!(
                "{}   {} XP   {}:{:02}",
                self.clan.difficulty.name(),
                self.clan.experience[0] as u32,
                self.clan.elapsed as u32 / 60,
                self.clan.elapsed as u32 % 60
            ),
            center,
            pos.y + 86.0 * s,
            1.1 * s,
            green,
        );

        if let Some(report) = &self.report {
            // Lines appear one by one, then the renown bar fills.
            let line_time = 0.28;
            let (left, right) = (pos.x + 70.0 * s, pos.x + size.x - 70.0 * s);
            for (i, (label, value)) in report.lines.iter().enumerate() {
                if report.shown < i as f32 * line_time {
                    break;
                }
                let y = pos.y + (114.0 + i as f32 * 17.0) * s;
                Self::draw_text(ctx, label, Vec2::new(left, y), 1.0 * s, parchment);
                let amount = format!("+{value}");
                Self::draw_text(
                    ctx,
                    &amount,
                    Vec2::new(right - Self::text_width(&amount, 1.0 * s), y),
                    1.0 * s,
                    gold,
                );
            }
            let lines_done = report.lines.len() as f32 * line_time;
            let fill = ((report.shown - lines_done) / 1.3).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - fill).powi(3);
            let shown_reputation = report.before as f32 + report.total() as f32 * eased;
            if report.shown >= lines_done {
                Self::draw_text_centered(
                    ctx,
                    &format!("+{} DE REPUTACAO", report.total()),
                    center,
                    pos.y + 204.0 * s,
                    1.5 * s,
                    bright,
                );
            }

            let rank = profile::rank_index(shown_reputation as u32);
            let promoted = rank > profile::rank_index(report.before);
            let name = if promoted {
                format!("NOVO RENOME: {}", profile::RANKS[rank].name)
            } else {
                profile::RANKS[rank].name.to_string()
            };
            Self::draw_text_centered(
                ctx,
                &name,
                center,
                pos.y + 234.0 * s,
                1.2 * s,
                if promoted { bright } else { gold },
            );
            let bar = Vec2::new(400.0, 14.0) * s;
            Self::draw_bar(
                ctx,
                Vec2::new(center - bar.x * 0.5, pos.y + 252.0 * s),
                bar,
                profile::rank_progress(shown_reputation),
                if promoted { bright } else { gold },
            );
            let next = if fill >= 1.0 && report.ranked_up() {
                {
                    let earned = &profile::RANKS[profile::rank_index(report.before) + 1..=rank];
                    let rewards: Vec<_> = earned.iter().map(|rank| rank.reward).collect();
                    format!("DESBLOQUEADO: {}", rewards.join(" E "))
                }
            } else if let Some(next) = profile::RANKS.get(rank + 1) {
                format!(
                    "FALTAM {} PARA: {}",
                    next.reputation.saturating_sub(shown_reputation as u32),
                    next.reward
                )
            } else {
                "RENOME MAXIMO. A MATA E DO SEU CLA.".to_string()
            };
            Self::draw_text_centered(ctx, &next, center, pos.y + 274.0 * s, 0.95 * s, parchment);
        }

        let ready = self
            .report
            .as_ref()
            .is_none_or(|report| report.shown >= END_SCREEN_INPUT_DELAY);
        let button = Vec2::new(360.0, 36.0) * s;
        Self::wood_panel(ctx, Vec2::new(center - button.x * 0.5, pos.y + 296.0 * s), button, s, false);
        Self::draw_text_centered(
            ctx,
            "CLIQUE OU R PARA JOGAR NOVAMENTE",
            center,
            pos.y + 310.0 * s,
            1.1 * s,
            if ready { gold } else { green },
        );
        Self::draw_text_centered(ctx, "ESC VOLTA AO MENU", center, pos.y + size.y + 10.0 * s, s, green);
    }
}

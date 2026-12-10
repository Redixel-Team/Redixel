//! The hero's fixed bar beside the category buttons: summon, health, level,
//! orders and Fury stay in reach all battle. Level-up choices open above it.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeroButton {
    Summon,
    Retreat,
    Advance,
    Fury,
}

impl HeroButton {
    pub(super) const ALL: [Self; 4] = [Self::Summon, Self::Retreat, Self::Advance, Self::Fury];

    /// The hotkey, if the order has one; the chief is steered by clicking.
    fn key(self) -> Option<&'static str> {
        match self {
            Self::Summon => Some("5"),
            Self::Fury => Some("W"),
            Self::Retreat | Self::Advance => None,
        }
    }
}

const BAR_X: f32 = 252.0;
const BAR_SIZE: Vec2 = Vec2::new(330.0, 46.0);
const CARD_SIZE: Vec2 = Vec2::new(150.0, 70.0);
const CARD_GAP: f32 = 6.0;

fn gold() -> Color {
    Color::from_rgba8(230, 199, 123, 255)
}
fn bright() -> Color {
    Color::from_rgba8(255, 236, 160, 255)
}
fn text_color() -> Color {
    Color::from_rgba8(213, 210, 175, 255)
}
fn dim() -> Color {
    Color::from_rgba8(112, 113, 101, 255)
}

impl UnitesWar {
    pub(super) fn hero_bar_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        (Vec2::new(BAR_X * s, height - 54.0 * s), BAR_SIZE * s)
    }

    pub(super) fn hero_button_rect(button: HeroButton, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (bar, _) = Self::hero_bar_rect(width, height);
        match button {
            HeroButton::Summon => (bar + Vec2::splat(4.0 * s), Vec2::splat(38.0 * s)),
            HeroButton::Retreat => (bar + Vec2::new(204.0, 5.0) * s, Vec2::splat(36.0 * s)),
            HeroButton::Advance => (bar + Vec2::new(246.0, 5.0) * s, Vec2::splat(36.0 * s)),
            HeroButton::Fury => (bar + Vec2::new(288.0, 5.0) * s, Vec2::splat(36.0 * s)),
        }
    }

    pub(super) fn hero_offer_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (bar, _) = Self::hero_bar_rect(width, height);
        (
            Vec2::new(
                bar.x + index as f32 * (CARD_SIZE.x + CARD_GAP) * s,
                bar.y - (CARD_SIZE.y + 8.0) * s,
            ),
            CARD_SIZE * s,
        )
    }

    /// HUD areas of the hero bar and its open choices, kept off the field.
    pub(super) fn hero_bar_rects(&self, width: f32, height: f32) -> Vec<(Vec2, Vec2)> {
        let mut rects = vec![Self::hero_bar_rect(width, height)];
        rects.extend(
            (0..self.sides[Faction::Player].growth.offer.len()).map(|i| Self::hero_offer_rect(i, width, height)),
        );
        rects
    }

    pub(super) fn hero_button_enabled(&self, button: HeroButton) -> bool {
        match button {
            HeroButton::Summon => {
                self.clan.experience[0] >= HERO_UNLOCK_XP && !self.sides[Faction::Player].hero.summoned
            }
            HeroButton::Retreat | HeroButton::Advance => self.sides[Faction::Player].hero.alive(),
            HeroButton::Fury => {
                self.sides[Faction::Player].hero.alive() && self.sides[Faction::Player].fury_cooldown <= 0.0
            }
        }
    }

    pub(super) fn hero_button_locked(&self, button: HeroButton) -> bool {
        match button {
            HeroButton::Summon => self.clan.experience[0] < HERO_UNLOCK_XP,
            _ => !self.sides[Faction::Player].hero.alive(),
        }
    }

    pub(super) fn hero_status(&self) -> String {
        if self.clan.experience[0] < HERO_UNLOCK_XP {
            format!("LIBERA COM {} XP", HERO_UNLOCK_XP as u32)
        } else if !self.sides[Faction::Player].hero.summoned {
            "PRONTO PARA CONVOCAR".into()
        } else if !self.sides[Faction::Player].hero.alive() {
            format!(
                "VOLTA EM {} S",
                (HERO_RETURN_COOLDOWN - self.sides[Faction::Player].hero_respawn).ceil() as u32
            )
        } else if self.sides[Faction::Player].fury_time > 0.0 {
            format!("FURIA - {} S", self.sides[Faction::Player].fury_time.ceil() as u32)
        } else if self.sides[Faction::Player].hero.move_direction < 0.0 {
            "RECUANDO".into()
        } else {
            "AVANCANDO".into()
        }
    }

    fn press_hero_button(&mut self, button: HeroButton) {
        if self.hero_button_locked(button) {
            self.announce(format!("CHEFE - {}", self.hero_status()));
            return;
        }
        self.command(match button {
            HeroButton::Summon => Order::SummonHero,
            HeroButton::Retreat => Order::HeroRetreat,
            HeroButton::Advance => Order::HeroAdvance,
            HeroButton::Fury => Order::Fury,
        });
    }

    /// Returns true when the click landed on the hero bar or its choices.
    /// Upgrades can be chosen while paused; orders wait for the battle.
    pub(super) fn handle_hero_bar_click(&mut self, mouse: Vec2, width: f32, height: f32) -> bool {
        for index in 0..self.sides[Faction::Player].growth.offer.len() {
            let (p, z) = Self::hero_offer_rect(index, width, height);
            if Self::point_in_rect(mouse, p, z) {
                self.click();
                self.command(Order::HeroUpgrade(index));
                return true;
            }
        }
        let (p, z) = Self::hero_bar_rect(width, height);
        if !Self::point_in_rect(mouse, p, z) {
            return false;
        }
        if !self.clan.paused
            && let Some(button) = HeroButton::ALL.into_iter().find(|button| {
                let (p, z) = Self::hero_button_rect(*button, width, height);
                Self::point_in_rect(mouse, p, z)
            })
        {
            self.click();
            self.press_hero_button(button);
        }
        true
    }

    /// Draws the bar and any open choices; returns a tooltip for a hovered
    /// order.
    pub(super) fn draw_hero_bar(
        &self,
        ctx: &mut dyn GameContext<Action>,
        width: f32,
        height: f32,
    ) -> Option<(String, String)> {
        let s = Self::view_scale(width, height);
        let mouse = ctx.input().mouse_position();
        let hovered = |(p, z): (Vec2, Vec2)| mouse.is_some_and(|m| Self::point_in_rect(m, p, z));
        let (bar, size) = Self::hero_bar_rect(width, height);
        let growth = &self.sides[Faction::Player].growth;
        Self::wood_panel(ctx, bar, size, s, growth.pending > 0);

        // Level, health and progress to the next level.
        let info = bar + Vec2::new(50.0, 6.0) * s;
        let level = format!("CHEFE NV {}", growth.level);
        Self::draw_text(ctx, &level, info, 0.9 * s, gold());
        if growth.pending > 0 {
            let x = info.x + Self::text_width(&level, 0.9 * s) + 6.0 * s;
            Self::draw_text(ctx, &format!("+{}", growth.pending), Vec2::new(x, info.y), 0.9 * s, bright());
        }
        let health = if self.sides[Faction::Player].hero.max_health > 0.0 {
            self.sides[Faction::Player].hero.health / self.sides[Faction::Player].hero.max_health
        } else {
            0.0
        };
        Self::draw_bar(
            ctx,
            info + Vec2::new(0.0, 10.0) * s,
            Vec2::new(146.0, 7.0) * s,
            health,
            if self.sides[Faction::Player].hero.alive() {
                Color::from_rgba8(122, 196, 92, 255)
            } else {
                dim()
            },
        );
        let progress = if growth.level >= hero_growth::MAX_HERO_LEVEL {
            1.0
        } else {
            growth.xp / HeroGrowth::xp_to_next(growth.level)
        };
        Self::draw_bar(
            ctx,
            info + Vec2::new(0.0, 19.0) * s,
            Vec2::new(146.0, 5.0) * s,
            progress,
            gold(),
        );
        Self::draw_text(
            ctx,
            &self.hero_status(),
            info + Vec2::new(0.0, 28.0) * s,
            0.68 * s,
            text_color(),
        );

        let mut tooltip = None;
        for button in HeroButton::ALL {
            let rect = Self::hero_button_rect(button, width, height);
            let (p, z) = rect;
            let over = hovered(rect);
            Self::wood_panel(ctx, p, z, s, over);
            let enabled = self.hero_button_enabled(button);
            let color = if enabled { gold() } else { dim() };
            let center = p + z * 0.5;
            match button {
                HeroButton::Summon => {
                    if !self.draw_unit_portrait(ctx, p + Vec2::new(19.0, 34.0) * s, 30.0 * s, UnitKind::Archer, true) {
                        Self::draw_goblin(
                            ctx,
                            p + Vec2::new(19.0, 34.0) * s,
                            0.6 * s,
                            UnitKind::Archer,
                            Faction::Player,
                            Vec2::ZERO,
                            false,
                            true,
                        );
                    }
                }
                HeroButton::Retreat | HeroButton::Advance => {
                    let d = if button == HeroButton::Advance { 1.0 } else { -1.0 };
                    ctx.draw_triangle(
                        center + Vec2::new(9.0 * d, 0.0) * s,
                        center + Vec2::new(-7.0 * d, -9.0) * s,
                        center + Vec2::new(-7.0 * d, 9.0) * s,
                        color,
                    );
                }
                HeroButton::Fury => Self::draw_spell_icon(ctx, center, 0.6 * s, enabled),
            }
            if !enabled {
                ctx.draw_rect(p, z, Color::from_rgba8(24, 24, 22, 115));
            }
            if self.hero_button_locked(button) {
                self.draw_lock_icon(ctx, center, 24.0 * s);
            } else if button == HeroButton::Fury
                && self.sides[Faction::Player].hero.alive()
                && self.sides[Faction::Player].fury_cooldown > 0.0
            {
                let seconds = format!("{}", self.sides[Faction::Player].fury_cooldown.ceil() as u32);
                Self::draw_text_centered(ctx, &seconds, center.x, center.y - 3.0 * s, 0.9 * s, gold());
            }
            if let Some(key) = button.key() {
                Self::draw_text(ctx, key, p + Vec2::splat(3.0 * s), 0.6 * s, gold());
            }
            if over && growth.offer.is_empty() {
                let (title, detail) = match button {
                    HeroButton::Summon => ("CONVOCAR CHEFE", "O CHEFE NAO OCUPA POPULACAO. TECLA 5."),
                    HeroButton::Retreat => ("RECUAR", "VOLTA AO CASTELO. NOVA CONVOCACAO EM 30 S."),
                    HeroButton::Advance => ("AVANCAR", "O CHEFE AVANCA ATE ENCONTRAR UM ALVO."),
                    HeroButton::Fury => ("FURIA", "DOBRA O DANO DO CHEFE POR ALGUNS SEGUNDOS. TECLA W."),
                };
                tooltip = Some((title.to_string(), format!("{} - {}", self.hero_status(), detail)));
            }
        }

        if !growth.offer.is_empty() {
            let (first, _) = Self::hero_offer_rect(0, width, height);
            let heading = if growth.pending > 1 {
                format!("ESCOLHA UMA MELHORIA DO CHEFE ({} PENDENTES)", growth.pending)
            } else {
                "ESCOLHA UMA MELHORIA DO CHEFE".to_string()
            };
            let heading_size = Vec2::new(Self::text_width(&heading, 0.9 * s) + 16.0 * s, 18.0 * s);
            Self::wood_panel(ctx, first - Vec2::new(0.0, 22.0 * s), heading_size, s, false);
            Self::draw_text(ctx, &heading, first + Vec2::new(8.0, -17.0) * s, 0.9 * s, bright());
        }
        for (index, upgrade) in growth.offer.iter().enumerate() {
            let rect = Self::hero_offer_rect(index, width, height);
            let (p, z) = rect;
            Self::wood_panel(ctx, p, z, s, hovered(rect));
            Self::draw_text(
                ctx,
                upgrade.name(self.clan.hero_kind),
                p + Vec2::new(8.0, 8.0) * s,
                0.85 * s,
                gold(),
            );
            let mut lines = vec![String::new()];
            for word in upgrade.description(self.clan.hero_kind).split_whitespace() {
                let line = lines.last_mut().unwrap();
                let candidate = if line.is_empty() {
                    word.to_owned()
                } else {
                    format!("{line} {word}")
                };
                if Self::text_width(&candidate, 0.72 * s) > z.x - 16.0 * s && !line.is_empty() {
                    lines.push(word.to_owned());
                } else {
                    *line = candidate;
                }
            }
            for (i, line) in lines.iter().enumerate() {
                Self::draw_text(
                    ctx,
                    line,
                    p + Vec2::new(8.0, 23.0 + i as f32 * 10.0) * s,
                    0.72 * s,
                    text_color(),
                );
            }
            let level = growth.level_of(*upgrade);
            Self::draw_text(
                ctx,
                &format!("NIVEL {} DE {}", level + 1, upgrade.max_level()),
                p + Vec2::new(8.0, z.y / s - 13.0) * s,
                0.68 * s,
                bright(),
            );
        }
        tooltip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(game: &mut UnitesWar, button: HeroButton) {
        let (p, z) = UnitesWar::hero_button_rect(button, 960.0, 540.0);
        assert!(game.handle_hero_bar_click(p + z * 0.5, 960.0, 540.0));
    }

    #[test]
    fn the_hero_bar_summons_orders_and_rages_without_opening_a_tab() {
        let mut game = UnitesWar::new();
        game.start_battle();
        press(&mut game, HeroButton::Summon);
        assert!(!game.sides[Faction::Player].hero.summoned, "the hero is locked until enough XP");
        game.clan.experience[0] = HERO_UNLOCK_XP;
        press(&mut game, HeroButton::Summon);
        assert!(game.sides[Faction::Player].hero.alive());
        press(&mut game, HeroButton::Retreat);
        assert_eq!(game.sides[Faction::Player].hero.move_direction, -1.0);
        press(&mut game, HeroButton::Advance);
        assert_eq!(game.sides[Faction::Player].hero.move_direction, 1.0);
        press(&mut game, HeroButton::Fury);
        assert_eq!(game.sides[Faction::Player].fury_time, FURY_DURATION);
        assert!(!game.hero_button_enabled(HeroButton::Fury));
        assert!(!game.clan.panel_open);
    }

    #[test]
    fn the_hero_bar_counts_down_the_return_after_a_retreat() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.clan.experience[0] = HERO_UNLOCK_XP;
        press(&mut game, HeroButton::Summon);
        press(&mut game, HeroButton::Retreat);
        game.update_hero_movement(Faction::Player, 10.0, WORLD_WIDTH, WORLD_HEIGHT);
        assert!(game.sides[Faction::Player].hero.in_castle);
        assert_eq!(game.hero_status(), "VOLTA EM 30 S");
        assert!(
            HeroButton::ALL
                .into_iter()
                .all(|button| !game.hero_button_enabled(button))
        );
        game.update_clan(HERO_RETURN_COOLDOWN);
        assert_eq!(game.hero_status(), "PRONTO PARA CONVOCAR");
        press(&mut game, HeroButton::Summon);
        assert!(game.sides[Faction::Player].hero.alive());
        assert_eq!(game.sides[Faction::Player].hero.health, HERO_MAX_HEALTH);
    }

    #[test]
    fn upgrade_choices_are_clickable_even_while_paused() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.clan.experience[0] = HERO_UNLOCK_XP;
        game.summon_hero(Faction::Player, WORLD_WIDTH, WORLD_HEIGHT);
        game.gain_hero_xp(Faction::Player, HeroGrowth::xp_to_next(1));
        let choice = game.sides[Faction::Player].growth.offer[1];
        game.clan.paused = true;
        let (p, z) = UnitesWar::hero_offer_rect(1, 960.0, 540.0);
        assert!(game.handle_hero_bar_click(p + z * 0.5, 960.0, 540.0));
        assert_eq!(game.sides[Faction::Player].growth.level_of(choice), 1);
        // Orders still wait for the battle to resume.
        let (p, z) = UnitesWar::hero_button_rect(HeroButton::Retreat, 960.0, 540.0);
        assert!(game.handle_hero_bar_click(p + z * 0.5, 960.0, 540.0));
        assert_eq!(game.sides[Faction::Player].hero.move_direction, 1.0);
    }

    #[test]
    fn the_hero_bar_and_choices_fit_beside_the_tabs_and_block_the_field() {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.clan.experience[0] = HERO_UNLOCK_XP;
        game.summon_hero(Faction::Player, WORLD_WIDTH, WORLD_HEIGHT);
        game.gain_hero_xp(Faction::Player, HeroGrowth::xp_to_next(1));
        for (width, height) in [(960.0, 540.0), (1280.0, 720.0), (1920.0, 1080.0), (1024.0, 768.0)] {
            let (bar, size) = UnitesWar::hero_bar_rect(width, height);
            let (tab, tab_size) = UnitesWar::sidebar_tab_rect(3, width, height);
            assert!(tab.x + tab_size.x < bar.x);
            let (map, _) = UnitesWar::minimap_rect(width, height);
            assert!(bar.x + size.x < map.x);
            for (p, z) in game.hero_bar_rects(width, height) {
                assert!(p.x + z.x < width && p.y > 38.0 && p.y + z.y <= height);
                assert!(!game.is_battlefield_point(p + z * 0.5, width, height));
            }
            for button in HeroButton::ALL {
                let (p, z) = UnitesWar::hero_button_rect(button, width, height);
                assert!(p.x >= bar.x && p.y >= bar.y && p.x + z.x <= bar.x + size.x && p.y + z.y <= bar.y + size.y);
            }
        }
    }
}

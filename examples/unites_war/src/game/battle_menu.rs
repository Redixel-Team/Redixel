//! The menu opened with Esc in the middle of a battle. It pauses the battle
//! while it is open, and from it the settings can be changed without leaving
//! the battle: closing them comes back here.

use super::*;

const PANEL: Vec2 = Vec2::new(300.0, 286.0);
const BUTTON: Vec2 = Vec2::new(252.0, 40.0);
const BUTTON_TOP: f32 = 66.0;
const BUTTON_STEP: f32 = 52.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuItem {
    Resume,
    Settings,
    Restart,
    Quit,
}

impl MenuItem {
    pub(super) const ALL: [Self; 4] = [Self::Resume, Self::Settings, Self::Restart, Self::Quit];

    fn label(self) -> &'static str {
        match self {
            Self::Resume => "CONTINUAR",
            Self::Settings => "CONFIGURAÇÕES",
            Self::Restart => "REINICIAR",
            Self::Quit => "SAIR PARA O MENU",
        }
    }
}

impl UnitesWar {
    pub(super) fn battle_menu_open(&self) -> bool {
        self.battle_menu.is_some()
    }

    /// Opens the menu and pauses the battle, remembering whether it was
    /// already paused.
    pub(super) fn open_battle_menu(&mut self) {
        if self.battle_menu.is_none() {
            self.battle_menu = Some(self.clan.paused);
            self.clan.paused = true;
            self.clan.selected_spell = None;
        }
    }

    /// Closes the menu; the battle runs again unless it was paused before.
    pub(super) fn close_battle_menu(&mut self) {
        if let Some(was_paused) = self.battle_menu.take() {
            self.clan.paused = was_paused;
        }
    }

    pub(super) fn choose_battle_menu(&mut self, item: MenuItem) {
        self.click();
        match item {
            MenuItem::Resume => self.close_battle_menu(),
            // The menu stays open behind the settings, so the battle stays
            // paused and closing them comes back to it.
            MenuItem::Settings => self.open_settings_from(ScreenState::Battle),
            MenuItem::Restart => self.reset(),
            MenuItem::Quit => {
                self.close_battle_menu();
                self.screen = ScreenState::Menu;
            }
        }
    }

    fn battle_menu_rect(width: f32, height: f32) -> (Vec2, Vec2) {
        let size = PANEL * Self::view_scale(width, height);
        ((Vec2::new(width, height) - size) * 0.5, size)
    }

    pub(super) fn battle_menu_button_rect(index: usize, width: f32, height: f32) -> (Vec2, Vec2) {
        let s = Self::view_scale(width, height);
        let (panel, _) = Self::battle_menu_rect(width, height);
        (
            panel + Vec2::new((PANEL.x - BUTTON.x) * 0.5, BUTTON_TOP + index as f32 * BUTTON_STEP) * s,
            BUTTON * s,
        )
    }

    /// Esc closes the menu; a click picks an item.
    pub(super) fn handle_battle_menu(&mut self, ctx: &dyn GameContext<Action>, width: f32, height: f32) {
        if ctx.input().just_pressed(Action::Exit) {
            self.close_battle_menu();
            return;
        }
        if ctx.input().just_pressed(Action::Click)
            && let Some(mouse) = ctx.input().mouse_position()
            && let Some(item) = MenuItem::ALL.into_iter().enumerate().find_map(|(i, item)| {
                let (pos, size) = Self::battle_menu_button_rect(i, width, height);
                Self::point_in_rect(mouse, pos, size).then_some(item)
            })
        {
            self.choose_battle_menu(item);
        }
    }

    pub(super) fn draw_battle_menu(&self, ctx: &mut dyn GameContext<Action>, width: f32, height: f32) {
        let s = Self::view_scale(width, height);
        let mouse = ctx.input().mouse_position();
        ctx.draw_rect(Vec2::ZERO, Vec2::new(width, height), Color::from_rgba8(6, 8, 6, 140));
        let (panel, size) = Self::battle_menu_rect(width, height);
        Self::iron_panel(ctx, panel, size, s);
        Self::draw_text_centered(
            ctx,
            "PARTIDA PAUSADA",
            width * 0.5,
            panel.y + 26.0 * s,
            1.9 * s,
            Color::from_rgba8(230, 199, 123, 255),
        );
        for (i, item) in MenuItem::ALL.into_iter().enumerate() {
            let (pos, size) = Self::battle_menu_button_rect(i, width, height);
            let hovered = mouse.is_some_and(|m| Self::point_in_rect(m, pos, size));
            let quit = item == MenuItem::Quit;
            ctx.draw_rect(
                pos,
                size,
                if hovered {
                    Color::from_rgba8(230, 199, 123, 255)
                } else {
                    Color::from_rgba8(150, 144, 122, 255)
                },
            );
            ctx.draw_rect(
                pos + Vec2::splat(1.5 * s),
                size - Vec2::splat(3.0 * s),
                Color::from_rgba8(16, 15, 12, 255),
            );
            let fill = match (quit, hovered) {
                (true, true) => Color::from_rgba8(132, 60, 50, 255),
                (true, false) => Color::from_rgba8(96, 46, 40, 255),
                (false, true) => Color::from_rgba8(84, 80, 64, 255),
                (false, false) => Color::from_rgba8(58, 56, 46, 255),
            };
            ctx.draw_rect(pos + Vec2::splat(2.5 * s), size - Vec2::splat(5.0 * s), fill);
            Self::draw_text_centered(
                ctx,
                item.label(),
                pos.x + size.x * 0.5,
                pos.y + size.y * 0.5 - 5.0 * s,
                1.5 * s,
                Color::WHITE,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle() -> UnitesWar {
        let mut game = UnitesWar::new();
        game.start_battle();
        game
    }

    #[test]
    fn the_menu_pauses_the_battle_and_resuming_restores_it() {
        let mut game = battle();
        game.clan.selected_spell = Some(Spell::Lightning);
        game.open_battle_menu();
        assert!(game.battle_menu_open() && game.clan.paused);
        assert!(game.clan.selected_spell.is_none());
        let elapsed = game.clan.elapsed;
        game.step_battle(0.5);
        assert_eq!(game.clan.elapsed, elapsed, "nothing moves behind the menu");
        game.choose_battle_menu(MenuItem::Resume);
        assert!(!game.battle_menu_open() && !game.clan.paused);

        // A battle paused before the menu stays paused after it.
        game.clan.paused = true;
        game.open_battle_menu();
        game.close_battle_menu();
        assert!(game.clan.paused);
    }

    #[test]
    fn settings_from_the_menu_come_back_to_the_paused_battle() {
        let mut game = battle();
        game.open_battle_menu();
        game.choose_battle_menu(MenuItem::Settings);
        assert_eq!(game.screen, ScreenState::Settings);
        game.close_settings();
        assert_eq!(game.screen, ScreenState::Battle);
        assert!(game.battle_menu_open() && game.clan.paused);

        // From the title menu they still go back there.
        game.screen = ScreenState::Menu;
        game.open_settings();
        game.close_settings();
        assert_eq!(game.screen, ScreenState::Menu);
    }

    #[test]
    fn restart_and_quit_leave_no_menu_behind() {
        let mut game = battle();
        game.sides[Faction::Player].coins = 999.0;
        game.open_battle_menu();
        game.choose_battle_menu(MenuItem::Restart);
        assert_eq!(game.screen, ScreenState::Battle);
        assert!(!game.battle_menu_open() && !game.clan.paused);
        assert_eq!(game.sides[Faction::Player].coins, STARTING_COINS);

        game.open_battle_menu();
        game.choose_battle_menu(MenuItem::Quit);
        assert_eq!(game.screen, ScreenState::Menu);
        assert!(!game.battle_menu_open());
    }

    #[test]
    fn the_menu_buttons_fit_inside_it_on_every_resolution() {
        for (width, height) in [(960.0, 540.0), (1366.0, 768.0), (1920.0, 1080.0)] {
            let (panel, size) = UnitesWar::battle_menu_rect(width, height);
            for i in 0..MenuItem::ALL.len() {
                let (pos, button) = UnitesWar::battle_menu_button_rect(i, width, height);
                assert!(pos.x >= panel.x && pos.y >= panel.y);
                assert!(pos.x + button.x <= panel.x + size.x && pos.y + button.y <= panel.y + size.y);
            }
        }
    }
}

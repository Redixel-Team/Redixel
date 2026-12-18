//! The battlefields a player can fight on, chosen first on the pre-battle
//! screen. A stage is a pre-rendered background (see forest_sprites.rs) and
//! the light it casts on the armies; the rules of the battle are the same.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Stage {
    /// The forest by day, rendered by tools/export_forest_sprites.py.
    #[default]
    ForestDay,
    /// The same forest under a crescent moon, with stars and campfires at the
    /// camps, rendered by tools/export_night_forest.py.
    ForestNight,
}

impl Stage {
    pub(super) const ALL: [Self; 2] = [Self::ForestDay, Self::ForestNight];

    pub(super) fn index(self) -> usize {
        self as usize
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::ForestDay => "FLORESTA DOS GOBLINS",
            Self::ForestNight => "FLORESTA SOB A LUA",
        }
    }

    pub(super) fn description(self) -> &'static str {
        match self {
            Self::ForestDay => "A BATALHA A LUZ DO DIA",
            Self::ForestNight => "MEIA-LUA, ESTRELAS E FOGUEIRAS",
        }
    }

    /// The light the armies, towers and projectiles are drawn in, chosen
    /// against the rendered background so they neither glow nor vanish.
    pub(super) fn light(self) -> Color {
        match self {
            Self::ForestDay => Color::WHITE,
            Self::ForestNight => Color::rgba(0.62, 0.70, 0.90, 1.0),
        }
    }

    /// Fills the window below the map when it is taller than 16:9: the
    /// colour of the soil at the bottom of the render.
    pub(super) fn soil(self) -> Color {
        match self {
            Self::ForestDay => Color::from_rgba8(76, 71, 52, 255),
            Self::ForestNight => Color::from_rgba8(27, 27, 24, 255),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_are_listed_in_index_order() {
        for (index, stage) in Stage::ALL.into_iter().enumerate() {
            assert_eq!(stage.index(), index);
        }
        assert_eq!(Stage::default(), Stage::ALL[0]);
    }

    #[test]
    fn the_chosen_stage_survives_a_restart() {
        let mut game = UnitesWar::new();
        game.clan.stage = Stage::ForestNight;
        game.start_battle();
        game.reset();
        assert_eq!(game.clan.stage, Stage::ForestNight);
    }

    #[test]
    fn the_menus_play_their_calm_track_and_each_battle_its_own() {
        use impact::Track;
        for stage in Stage::ALL {
            for screen in [ScreenState::Menu, ScreenState::Settings, ScreenState::StageSelect] {
                assert_eq!(Track::for_screen(screen, stage), Track::Menu, "{screen:?} {stage:?}");
            }
        }
        assert_eq!(Track::for_screen(ScreenState::Battle, Stage::ForestDay), Track::Day);
        assert_eq!(Track::for_screen(ScreenState::Battle, Stage::ForestNight), Track::Night);
    }

    #[test]
    fn the_settings_keep_the_music_they_were_opened_over() {
        use impact::Track;
        let mut game = UnitesWar::new();
        game.open_settings();
        assert_eq!(game.track(), Track::Menu);
        game.close_settings();

        game.clan.stage = Stage::ForestNight;
        game.start_battle();
        assert_eq!(game.track(), Track::Night);
        game.open_settings_from(ScreenState::Battle);
        assert_eq!(
            game.track(),
            Track::Night,
            "a pause for the settings does not stop the battle's music"
        );
    }
}

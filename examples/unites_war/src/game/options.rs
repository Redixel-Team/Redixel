//! The player's game options: how the camera moves, which feedback effects
//! play and whether the frame rate shows. They are kept in `opcoes.txt`
//! beside the clan profile. The volumes and the window are the engine's and
//! live in config/config.json.

use std::path::PathBuf;

use super::*;

/// How fast the arrow keys and the screen edge pan the battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CameraSpeed {
    Slow,
    Normal,
    Fast,
}

impl CameraSpeed {
    pub(super) const ALL: [Self; 3] = [Self::Slow, Self::Normal, Self::Fast];

    /// World pixels per second.
    pub(super) fn pixels_per_second(self) -> f32 {
        match self {
            Self::Slow => 300.0,
            Self::Normal => 460.0,
            Self::Fast => 700.0,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Slow => "lenta",
            Self::Normal => "normal",
            Self::Fast => "rapida",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Options {
    /// The mouse at the left or right edge pans the battle.
    pub(super) edge_scroll:  bool,
    pub(super) camera_speed: CameraSpeed,
    pub(super) screen_shake: bool,
    /// Heavy hits freeze the battle for a few hundredths of a second.
    pub(super) hit_pause:    bool,
    /// Damage and gold numbers over the battle.
    pub(super) numbers:      bool,
    /// Coins from kills flying to the gold counter.
    pub(super) flying_coins: bool,
    pub(super) show_fps:     bool,
    path:                    Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            edge_scroll:  true,
            camera_speed: CameraSpeed::Normal,
            screen_shake: true,
            hit_pause:    true,
            numbers:      true,
            flying_coins: true,
            show_fps:     false,
            path:         None,
        }
    }
}

impl Options {
    pub(super) fn load() -> Self {
        let Some(path) = profile::data_file("opcoes.txt") else {
            return Self::default();
        };
        let mut options = std::fs::read_to_string(&path)
            .map(|text| Self::parse(&text))
            .unwrap_or_default();
        options.path = Some(path);
        options
    }

    /// Unknown keys and bad values keep their defaults.
    fn parse(text: &str) -> Self {
        let mut options = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let flag = match value.trim() {
                "sim" => Some(true),
                "nao" => Some(false),
                _ => None,
            };
            let key = key.trim();
            match (key, flag) {
                ("borda", Some(on)) => options.edge_scroll = on,
                ("tremor", Some(on)) => options.screen_shake = on,
                ("pausa_de_impacto", Some(on)) => options.hit_pause = on,
                ("numeros", Some(on)) => options.numbers = on,
                ("moedas", Some(on)) => options.flying_coins = on,
                ("fps", Some(on)) => options.show_fps = on,
                ("camera", _) => {
                    if let Some(speed) = CameraSpeed::ALL.into_iter().find(|speed| speed.key() == value.trim()) {
                        options.camera_speed = speed;
                    }
                }
                _ => {}
            }
        }
        options
    }

    fn serialize(&self) -> String {
        let flag = |on: bool| if on { "sim" } else { "nao" };
        format!(
            "borda={}\ncamera={}\ntremor={}\npausa_de_impacto={}\nnumeros={}\nmoedas={}\nfps={}\n",
            flag(self.edge_scroll),
            self.camera_speed.key(),
            flag(self.screen_shake),
            flag(self.hit_pause),
            flag(self.numbers),
            flag(self.flying_coins),
            flag(self.show_fps),
        )
    }

    /// Writes the options, if the game has a folder for them.
    pub(super) fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let temporary = path.with_extension("tmp");
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&temporary, self.serialize()))
            .and_then(|()| std::fs::rename(&temporary, path));
        if let Err(error) = result {
            log::warn!("Failed to save the options to {}: {error}", path.display());
        }
    }

    /// Every option back to its default, kept in the same file.
    pub(super) fn restore_defaults(&mut self) {
        *self = Self {
            path: self.path.take(),
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_survive_a_round_trip_through_their_file() {
        let options = Options {
            edge_scroll: false,
            camera_speed: CameraSpeed::Fast,
            screen_shake: false,
            hit_pause: false,
            numbers: false,
            flying_coins: false,
            show_fps: true,
            ..Options::default()
        };
        assert_eq!(Options::parse(&options.serialize()), options);
        assert_eq!(Options::parse(&Options::default().serialize()), Options::default());
    }

    #[test]
    fn a_damaged_options_file_keeps_the_defaults() {
        let options = Options::parse("tremor=talvez\ncamera=voando\nlixo\nfps=sim\n");
        assert_eq!(
            options,
            Options {
                show_fps: true,
                ..Options::default()
            }
        );
    }

    #[test]
    fn restoring_defaults_keeps_the_file() {
        let mut options = Options {
            show_fps: true,
            path: Some(PathBuf::from("opcoes.txt")),
            ..Options::default()
        };
        options.restore_defaults();
        assert!(!options.show_fps);
        assert_eq!(options.path, Some(PathBuf::from("opcoes.txt")));
    }
}

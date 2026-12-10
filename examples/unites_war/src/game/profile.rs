//! Clan renown kept between battles. Every battle, won or lost, banks
//! reputation; the total climbs a ladder of ranks, and each rank gives the
//! player's clan a small permanent bonus. The enemy never gets them.

use std::path::PathBuf;

use super::*;

pub(super) struct Rank {
    pub(super) name:       &'static str,
    /// Total reputation that reaches this rank.
    pub(super) reputation: u32,
    /// The bonus this rank unlocks, as shown to the player.
    pub(super) reward:     &'static str,
}

pub(super) const RANKS: [Rank; 7] = [
    Rank {
        name:       "BANDO SEM NOME",
        reputation: 0,
        reward:     "",
    },
    Rank {
        name:       "BANDO DA TRILHA",
        reputation: 60,
        reward:     "+30 DE OURO INICIAL",
    },
    Rank {
        name:       "CLA DO MUSGO",
        reputation: 160,
        reward:     "TREINO 10% MAIS RAPIDO",
    },
    Rank {
        name:       "CLA DAS RAIZES",
        reputation: 320,
        reward:     "CHEFE COM +15% DE VIDA",
    },
    Rank {
        name:       "CLA DO CARVALHO",
        reputation: 540,
        reward:     "RAIO RECARREGA 20% MAIS RAPIDO",
    },
    Rank {
        name:       "CLA DA LUA VERDE",
        reputation: 820,
        reward:     "TORRE COM +150 DE VIDA",
    },
    Rank {
        name:       "SENHORES DA MATA",
        reputation: 1200,
        reward:     "+1 DE OURO POR SEGUNDO",
    },
];

/// Every battle fought, even a lost one, is worth this much.
const BATTLE_REPUTATION: u32 = 5;
const FIRST_VICTORY_REPUTATION: u32 = 50;
const INTACT_TOWER_REPUTATION: u32 = 15;
/// A victory with the tower at or above this health is an intact one.
const INTACT_TOWER_HEALTH: f32 = 0.75;

impl Difficulty {
    fn index(self) -> usize {
        self as usize
    }

    fn victory_reputation(self) -> u32 {
        match self {
            Self::Scout => 20,
            Self::Warrior => 40,
            Self::Warlord => 70,
        }
    }
}

pub(super) fn rank_index(reputation: u32) -> usize {
    RANKS
        .iter()
        .rposition(|rank| reputation >= rank.reputation)
        .unwrap_or(0)
}

/// Progress through the current rank, from 0 to 1; 1 at the last rank.
pub(super) fn rank_progress(reputation: f32) -> f32 {
    let index = rank_index(reputation as u32);
    let Some(next) = RANKS.get(index + 1) else {
        return 1.0;
    };
    let low = RANKS[index].reputation as f32;
    ((reputation - low) / (next.reputation as f32 - low)).clamp(0.0, 1.0)
}

/// What one battle earned, line by line, for the end screen.
pub(super) struct BattleReport {
    pub(super) lines:  Vec<(String, u32)>,
    pub(super) before: u32,
    pub(super) after:  u32,
    /// Seconds the end screen has been shown, for its animation.
    pub(super) shown:  f32,
}

impl BattleReport {
    pub(super) fn total(&self) -> u32 {
        self.after - self.before
    }

    pub(super) fn ranked_up(&self) -> bool {
        rank_index(self.after) > rank_index(self.before)
    }
}

#[derive(Default, Debug, PartialEq)]
pub(super) struct Profile {
    /// Total reputation ever earned. It is never spent.
    pub(super) reputation: u32,
    pub(super) battles:    u32,
    pub(super) victories:  [u32; 3],
    /// Where the profile is saved; `None` keeps it in memory only (tests and
    /// platforms without a writable data folder).
    path:                  Option<PathBuf>,
}

impl Profile {
    pub(super) fn load() -> Self {
        let Some(path) = data_file("perfil.txt") else {
            return Self::default();
        };
        let mut profile = std::fs::read_to_string(&path)
            .map(|text| Self::parse(&text))
            .unwrap_or_default();
        profile.path = Some(path);
        profile
    }

    fn parse(text: &str) -> Self {
        let mut profile = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let Ok(value) = value.trim().parse::<u32>() else {
                continue;
            };
            match key.trim() {
                "reputation" => profile.reputation = value,
                "battles" => profile.battles = value,
                "victories_scout" => profile.victories[0] = value,
                "victories_warrior" => profile.victories[1] = value,
                "victories_warlord" => profile.victories[2] = value,
                _ => {}
            }
        }
        profile
    }

    fn serialize(&self) -> String {
        format!(
            "# Unites War: renome do cla\nreputation={}\nbattles={}\nvictories_scout={}\nvictories_warrior={}\nvictories_warlord={}\n",
            self.reputation, self.battles, self.victories[0], self.victories[1], self.victories[2]
        )
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        // Write beside the profile, then replace it, so a crash never leaves
        // half a file.
        let temporary = path.with_extension("tmp");
        let result = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&temporary, self.serialize()))
            .and_then(|()| std::fs::rename(&temporary, path));
        if let Err(error) = result {
            log::warn!("Failed to save the clan profile to {}: {error}", path.display());
        }
    }

    pub(super) fn rank(&self) -> usize {
        rank_index(self.reputation)
    }

    fn has(&self, rank: usize) -> bool {
        self.rank() >= rank
    }

    pub(super) fn bonus_coins(&self) -> f32 {
        if self.has(1) { 30.0 } else { 0.0 }
    }

    pub(super) fn recruit_interval(&self) -> f32 {
        RECRUIT_INTERVAL * if self.has(2) { 0.9 } else { 1.0 }
    }

    pub(super) fn hero_health(&self) -> f32 {
        HERO_MAX_HEALTH * if self.has(3) { 1.15 } else { 1.0 }
    }

    pub(super) fn spell_cooldown(&self) -> f32 {
        SPELL_COOLDOWN * if self.has(4) { 0.8 } else { 1.0 }
    }

    pub(super) fn bonus_castle_health(&self) -> f32 {
        if self.has(5) { 150.0 } else { 0.0 }
    }

    pub(super) fn bonus_income(&self) -> f32 {
        if self.has(6) { 1.0 } else { 0.0 }
    }

    /// Banks a finished battle and saves the profile.
    pub(super) fn record_battle(
        &mut self,
        victory: bool,
        difficulty: Difficulty,
        kills: u32,
        tower_health: f32,
    ) -> BattleReport {
        let mut lines = vec![
            (format!("{kills} ABATES"), kills),
            ("BATALHA TRAVADA".to_string(), BATTLE_REPUTATION),
        ];
        if victory {
            let wins = &mut self.victories[difficulty.index()];
            lines.push((format!("VITORIA NO {}", difficulty.name()), difficulty.victory_reputation()));
            if *wins == 0 {
                lines.push(("PRIMEIRA VITORIA NESTE DESAFIO".to_string(), FIRST_VICTORY_REPUTATION));
            }
            if tower_health >= INTACT_TOWER_HEALTH {
                lines.push(("TORRE QUASE INTACTA".to_string(), INTACT_TOWER_REPUTATION));
            }
            *wins += 1;
        }
        let before = self.reputation;
        self.reputation += lines.iter().map(|(_, value)| value).sum::<u32>();
        self.battles += 1;
        self.save();
        BattleReport {
            lines,
            before,
            after: self.reputation,
            shown: 0.0,
        }
    }
}

/// The per-user data folder on desktop; mobile and web keep no file.
/// A file in the game's data folder, beside the clan profile. None where
/// the game has no folder to write to.
pub(super) fn data_file(name: &str) -> Option<PathBuf> {
    if cfg!(any(target_arch = "wasm32", target_os = "android", target_os = "ios")) {
        return None;
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| home().map(|home| home.join(".local/share")))
    }?;
    Some(base.join("unites_war").join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_battle_still_banks_its_kills() {
        let mut profile = Profile::default();
        let report = profile.record_battle(false, Difficulty::Warrior, 12, 0.0);
        assert_eq!(report.total(), 12 + BATTLE_REPUTATION);
        assert_eq!(profile.reputation, 17);
        assert_eq!(profile.victories, [0; 3]);
    }

    #[test]
    fn the_first_victory_on_a_difficulty_pays_a_bonus_once() {
        let mut profile = Profile::default();
        let first = profile.record_battle(true, Difficulty::Warlord, 30, 0.8);
        assert_eq!(first.total(), 30 + 5 + 70 + 50 + 15);
        let second = profile.record_battle(true, Difficulty::Warlord, 30, 0.5);
        assert_eq!(second.total(), 30 + 5 + 70);
        assert_eq!(profile.victories, [0, 0, 2]);
        assert_eq!(profile.battles, 2);
    }

    #[test]
    fn ranks_unlock_bonuses_in_order() {
        let mut profile = Profile::default();
        assert_eq!(profile.bonus_coins(), 0.0);
        assert_eq!(profile.recruit_interval(), RECRUIT_INTERVAL);
        profile.reputation = 160;
        assert_eq!(profile.rank(), 2);
        assert_eq!(profile.bonus_coins(), 30.0);
        assert!(profile.recruit_interval() < RECRUIT_INTERVAL);
        assert_eq!(profile.hero_health(), HERO_MAX_HEALTH);
        profile.reputation = 5_000;
        assert_eq!(profile.rank(), RANKS.len() - 1);
        assert_eq!(rank_progress(5_000.0), 1.0);
        assert!((rank_progress(110.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_saved_profile_reads_back() {
        let mut profile = Profile::default();
        profile.record_battle(true, Difficulty::Scout, 9, 1.0);
        let read = Profile::parse(&profile.serialize());
        assert_eq!(read, profile);
        assert_eq!(
            Profile::parse("lixo\nreputation=abc\nbattles=3"),
            Profile {
                battles: 3,
                ..Profile::default()
            }
        );
    }

    #[test]
    fn a_battle_is_saved_to_disk_and_loads_back() {
        let folder = std::env::temp_dir().join(format!("unites_war_perfil_{}", std::process::id()));
        let path = folder.join("perfil.txt");
        let mut profile = Profile {
            path: Some(path.clone()),
            ..Profile::default()
        };
        profile.record_battle(true, Difficulty::Warrior, 7, 0.2);
        let mut read = Profile::parse(&std::fs::read_to_string(&path).unwrap());
        read.path = Some(path);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(read, profile);
        assert_eq!(read.reputation, 7 + 5 + 40 + 50);
    }
}

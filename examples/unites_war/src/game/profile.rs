//! What every tower kind has earned, kept between battles. Each battle, won
//! or lost, banks XP for the kind of tower the player fought with; the XP
//! raises that kind's level (see tower_levels.rs). Kinds level apart.

use std::path::PathBuf;

use super::*;

/// Every battle fought, even a lost one, is worth this much.
const BATTLE_XP: u32 = 5;
const FIRST_VICTORY_XP: u32 = 50;
const INTACT_TOWER_XP: u32 = 15;
/// A victory with the tower at or above this health is an intact one.
const INTACT_TOWER_HEALTH: f32 = 0.75;
const DIFFICULTY_KEYS: [&str; 3] = ["scout", "warrior", "warlord"];

impl Difficulty {
    fn index(self) -> usize {
        self as usize
    }

    fn victory_xp(self) -> u32 {
        match self {
            Self::Scout => 20,
            Self::Warrior => 40,
            Self::Warlord => 70,
        }
    }
}

/// What one battle earned its tower, line by line, for the end screen.
pub(super) struct BattleReport {
    pub(super) tower:  TowerKind,
    pub(super) lines:  Vec<(String, u32)>,
    /// The tower kind's XP before and after the battle.
    pub(super) before: u32,
    pub(super) after:  u32,
    /// Seconds the end screen has been shown, for its animation.
    pub(super) shown:  f32,
}

impl BattleReport {
    pub(super) fn total(&self) -> u32 {
        self.after - self.before
    }

    pub(super) fn leveled_up(&self) -> bool {
        TowerLevel::of(self.after).level > TowerLevel::of(self.before).level
    }
}

/// One tower kind's record.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct TowerProgress {
    /// Total XP ever earned. It is never spent.
    pub(super) xp:        u32,
    pub(super) battles:   u32,
    pub(super) victories: [u32; 3],
    /// Ranks learned in the kind's skill tree; see skills.rs.
    pub(super) skills:    SkillRanks,
}

#[derive(Default, Debug, PartialEq)]
pub(super) struct Profile {
    pub(super) towers:     [TowerProgress; TowerKind::ALL.len()],
    /// The tower that fought last, chosen again on the next visit.
    pub(super) last_tower: TowerKind,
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

    /// Reads `torre=<key>`, `<key>.habilidades=<nine ranks>` and
    /// `<key>.<field>=<number>` lines. Anything else, such as the clan renown
    /// of older profiles, is skipped.
    fn parse(text: &str) -> Self {
        let mut profile = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            if key == "torre" {
                profile.last_tower = TowerKind::from_key(value).unwrap_or_default();
                continue;
            }
            if let Some(tower) = key.strip_suffix(".habilidades").and_then(TowerKind::from_key) {
                let ranks: Vec<u8> = value.split(',').filter_map(|rank| rank.trim().parse().ok()).collect();
                if ranks.len() == BRANCHES * SKILL_TIERS {
                    let skills = &mut profile.towers[tower.index()].skills;
                    for (i, rank) in ranks.into_iter().enumerate() {
                        skills[i / SKILL_TIERS][i % SKILL_TIERS] = rank;
                    }
                }
                continue;
            }
            let (Some((tower, field)), Ok(value)) = (key.split_once('.'), value.parse::<u32>()) else {
                continue;
            };
            let Some(tower) = TowerKind::from_key(tower) else {
                continue;
            };
            let progress = &mut profile.towers[tower.index()];
            match field {
                "xp" => progress.xp = value,
                "battles" => progress.battles = value,
                _ => {
                    if let Some(i) = DIFFICULTY_KEYS.iter().position(|d| field == format!("victories_{d}")) {
                        progress.victories[i] = value;
                    }
                }
            }
        }
        profile
    }

    fn serialize(&self) -> String {
        let mut text = format!("# Unites War: niveis das torres\ntorre={}\n", self.last_tower.key());
        for tower in TowerKind::ALL {
            let progress = &self.towers[tower.index()];
            let key = tower.key();
            text += &format!("{key}.xp={}\n{key}.battles={}\n", progress.xp, progress.battles);
            for (d, wins) in DIFFICULTY_KEYS.iter().zip(progress.victories) {
                text += &format!("{key}.victories_{d}={wins}\n");
            }
            let ranks: Vec<String> = progress.skills.iter().flatten().map(u8::to_string).collect();
            text += &format!("{key}.habilidades={}\n", ranks.join(","));
        }
        text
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
            log::warn!("Failed to save the profile to {}: {error}", path.display());
        }
    }

    pub(super) fn tower(&self, tower: TowerKind) -> &TowerProgress {
        &self.towers[tower.index()]
    }

    pub(super) fn tower_level(&self, tower: TowerKind) -> TowerLevel {
        TowerLevel::of(self.tower(tower).xp)
    }

    /// What the learned skills of `tower` add in battle.
    pub(super) fn skill_bonuses(&self, tower: TowerKind) -> SkillBonuses {
        SkillBonuses::of(tower, &self.tower(tower).skills)
    }

    /// Points `tower` has earned and not spent in its tree.
    pub(super) fn free_skill_points(&self, tower: TowerKind) -> u32 {
        self.tower_level(tower).skill_points().saturating_sub(skills::spent(&self.tower(tower).skills))
    }

    /// Spends a point of `tower` in a skill of its tree and saves.
    pub(super) fn learn_skill(&mut self, tower: TowerKind, branch: usize, tier: usize) -> Result<(), LearnBlock> {
        let points = self.tower_level(tower).skill_points();
        let skills = &mut self.towers[tower.index()].skills;
        skills::can_learn(tower, skills, points, branch, tier)?;
        skills[branch][tier] += 1;
        self.save();
        Ok(())
    }

    /// Gives back every point spent in `tower`'s tree and saves.
    pub(super) fn reset_skills(&mut self, tower: TowerKind) {
        self.towers[tower.index()].skills = SkillRanks::default();
        self.save();
    }

    /// Banks a finished battle for the `tower` kind and saves the profile.
    pub(super) fn record_battle(
        &mut self,
        tower: TowerKind,
        victory: bool,
        difficulty: Difficulty,
        kills: u32,
        tower_health: f32,
    ) -> BattleReport {
        let progress = &mut self.towers[tower.index()];
        let mut lines = vec![
            (format!("{kills} ABATES"), kills),
            ("BATALHA TRAVADA".to_string(), BATTLE_XP),
        ];
        if victory {
            let wins = &mut progress.victories[difficulty.index()];
            lines.push((format!("VITORIA NO {}", difficulty.name()), difficulty.victory_xp()));
            if *wins == 0 {
                lines.push(("PRIMEIRA VITORIA NESTE DESAFIO".to_string(), FIRST_VICTORY_XP));
            }
            if tower_health >= INTACT_TOWER_HEALTH {
                lines.push(("TORRE QUASE INTACTA".to_string(), INTACT_TOWER_XP));
            }
            *wins += 1;
        }
        let before = progress.xp;
        progress.xp += lines.iter().map(|(_, value)| value).sum::<u32>();
        progress.battles += 1;
        let after = progress.xp;
        self.last_tower = tower;
        self.save();
        BattleReport {
            tower,
            lines,
            before,
            after,
            shown: 0.0,
        }
    }
}

/// The per-user data folder on desktop; mobile and web keep no file.
/// A file in the game's data folder, beside the profile. None where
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
        let report = profile.record_battle(TowerKind::Watchtower, false, Difficulty::Warrior, 12, 0.0);
        assert_eq!(report.total(), 12 + BATTLE_XP);
        assert_eq!(profile.tower(TowerKind::Watchtower).xp, 17);
        assert_eq!(profile.tower(TowerKind::Watchtower).victories, [0; 3]);
        assert_eq!(profile.last_tower, TowerKind::Watchtower);
    }

    #[test]
    fn the_first_victory_on_a_difficulty_pays_a_bonus_once() {
        let mut profile = Profile::default();
        let first = profile.record_battle(TowerKind::Fortress, true, Difficulty::Warlord, 30, 0.8);
        assert_eq!(first.total(), 30 + 5 + 70 + 50 + 15);
        assert!(first.leveled_up());
        let second = profile.record_battle(TowerKind::Fortress, true, Difficulty::Warlord, 30, 0.5);
        assert_eq!(second.total(), 30 + 5 + 70);
        assert_eq!(profile.tower(TowerKind::Fortress).victories, [0, 0, 2]);
        assert_eq!(profile.tower(TowerKind::Fortress).battles, 2);
    }

    #[test]
    fn each_tower_levels_on_its_own() {
        let mut profile = Profile::default();
        profile.record_battle(TowerKind::Bastion, true, Difficulty::Warlord, 40, 1.0);
        assert_eq!(profile.tower_level(TowerKind::Bastion).level, 2);
        assert_eq!(profile.tower_level(TowerKind::Fortress).level, 1);
        assert_eq!(*profile.tower(TowerKind::Sanctuary), TowerProgress::default());
        // Another tower's first victory still pays its bonus.
        let other = profile.record_battle(TowerKind::Sanctuary, true, Difficulty::Warlord, 0, 0.0);
        assert_eq!(other.total(), 5 + 70 + 50);
    }

    #[test]
    fn a_saved_profile_reads_back() {
        let mut profile = Profile::default();
        profile.record_battle(TowerKind::Watchtower, true, Difficulty::Scout, 9, 1.0);
        profile.record_battle(TowerKind::Bastion, false, Difficulty::Warlord, 3, 0.0);
        profile.towers[TowerKind::Sanctuary.index()].skills = [[3, 2, 1], [0, 0, 0], [1, 0, 0]];
        let read = Profile::parse(&profile.serialize());
        assert_eq!(read, profile);
        assert_eq!(read.last_tower, TowerKind::Bastion);
        assert_eq!(
            Profile::parse("lixo\nreputation=300\ntorre=nenhuma\nbastiao.xp=abc\nbastiao.battles=3"),
            Profile {
                towers: [
                    TowerProgress::default(),
                    TowerProgress {
                        battles: 3,
                        ..TowerProgress::default()
                    },
                    TowerProgress::default(),
                    TowerProgress::default(),
                    TowerProgress::default(),
                ],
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
        profile.record_battle(TowerKind::Fortress, true, Difficulty::Warrior, 7, 0.2);
        let mut read = Profile::parse(&std::fs::read_to_string(&path).unwrap());
        read.path = Some(path);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(read, profile);
        assert_eq!(read.tower(TowerKind::Fortress).xp, 7 + 5 + 40 + 50);
    }
}

//! The training ground: calling in enemies and bosses, handing out cards,
//! weapons and quirks, and turning rules on and off, to try out a build.

use redixel::prelude::{GameContext, Vec2};

use super::{Phase, Voidstrike};
use crate::{
    audio::Sfx,
    boss::Attack,
    deck::{Card, Tuning},
    enemy::{EnemyKind, Guard},
    game::Action,
    hud::MID,
    menu::{self, Menu, Pick, ui_cursor},
    quirk::{Flaw, Perk, Quirk},
    relic::Relic,
    sector::{Mutation, Rule, Voyage},
    upgrade::Loadout,
    weapon::WeaponType,
    world::{Player, Stats},
};

/// How many points to spend the tree is always topped up to.
const POINTS: u32 = 99;

/// How far from the middle of an item a click uses it, rather than choosing
/// another of what it offers.
const USE_REACH: f32 = 110.0;

/// The items of the bench, in the order they are drawn.
pub const ITEMS: usize = 15;
const RESUME: usize = 0;
const SPAWN: usize = 1;
const GUARD: usize = 2;
const MOVE: usize = 3;
const DUMMY: usize = 4;
const CARD: usize = 5;
const WEAPON: usize = 6;
const QUIRK: usize = 7;
const RELIC: usize = 8;
const RULE: usize = 9;
const UPGRADES: usize = 10;
const GOD: usize = 11;
const CLEAR: usize = 12;
const RESET: usize = 13;

/// What is chosen on each item of the bench that offers a choice.
#[derive(Default)]
pub struct Bench {
    enemy:  usize,
    guard:  usize,
    attack: usize,
    card:   usize,
    weapon: usize,
    quirk:  usize,
    relic:  usize,
    rule:   usize,
}

/// Every card there is, the repair first, then each weapon's in turn.
fn every_card() -> Vec<Card> {
    let mut cards: Vec<Card> = vec![Card::Repair];
    for weapon in WeaponType::ALL {
        cards.extend(Tuning::ALL.map(|t: Tuning| Card::Tune(weapon, t)));
        cards.extend(weapon.fusions().map(Card::Fusion));
        cards.push(Card::Mastery(weapon));
    }
    cards
}

fn card_name(card: Card) -> String {
    match card {
        Card::Repair => "REPAIR".into(),
        Card::Tune(weapon, tuning) => format!("{}: {}", weapon.name(), tuning.about(weapon).0),
        Card::Fusion(upgrade) => {
            let weapon: &str = upgrade.weapon().map_or("", WeaponType::name);
            format!("{weapon}: {}", upgrade.info().name)
        }
        Card::Mastery(weapon) => format!("{}: MASTERY", weapon.name()),
    }
}

/// A boss's own moves, or a single one over and over.
fn attack_at(index: usize) -> Option<Attack> {
    index.checked_sub(1).map(|i: usize| Attack::ALL[i])
}

/// A boss's own way of guarding itself, or another.
fn guard_at(index: usize) -> Option<Guard> {
    index.checked_sub(1).map(|i: usize| Guard::ALL[i])
}

/// A rule of sectors, or one way enemies mutate.
fn rule_at(index: usize) -> Result<Rule, Mutation> {
    Rule::ALL
        .get(index)
        .copied()
        .ok_or_else(|| Mutation::ALL[index - Rule::ALL.len()])
}

fn quirk_at(index: usize) -> Quirk {
    Quirk {
        perk: Perk::ALL[index / Flaw::ALL.len()],
        flaw: Flaw::ALL[index % Flaw::ALL.len()],
    }
}

/// Turns `index` by `step` among `count`.
fn turn(index: &mut usize, step: i32, count: usize) {
    *index = (*index as i32 + step).rem_euclid(count as i32) as usize;
}

fn upper(name: impl std::fmt::Debug) -> String {
    format!("{name:?}").to_uppercase()
}

impl Voidstrike {
    /// Keeps the tree on a training ground as full of points as ever.
    pub(super) fn keep_training(&mut self) {
        if self.world.training {
            self.world.players[self.me].loadout.points = POINTS;
        }
    }

    /// What each item of the bench says.
    pub(super) fn bench_labels(&self) -> [String; ITEMS] {
        let bench: &Bench = &self.bench;
        let quirk: Quirk = quirk_at(bench.quirk);
        let rule: String = match rule_at(bench.rule) {
            Ok(rule) => {
                let on: bool = self.world.ruled_by(rule);
                format!("RULE: {} {}", rule.name(), if on { "ON" } else { "OFF" })
            }
            Err(mutation) => {
                let level: u32 = self.world.voyage.as_ref().map_or(0, |v: &Voyage| v.level(mutation));
                format!("MUTATION: {} {level}", mutation.name())
            }
        };
        let guard: String = guard_at(bench.guard).map_or("OWN".into(), upper);
        let attack: &str = attack_at(bench.attack).map_or("OWN", Attack::name);
        [
            "RESUME".into(),
            format!("SPAWN: {}", upper(EnemyKind::ALL[bench.enemy])),
            format!("BOSS GUARD: {guard}"),
            format!("BOSS MOVE: {attack}"),
            "TARGET DUMMY".into(),
            format!("CARD: {}", card_name(every_card()[bench.card])),
            format!("WEAPON: {}", WeaponType::ALL[bench.weapon].name()),
            format!("QUIRK: {} / {}", quirk.perk.name(), quirk.flaw.name()),
            format!("RELIC: {}", Relic::ALL[bench.relic].name()),
            rule,
            "UPGRADES".into(),
            format!("GOD MODE: {}", if self.world.demo { "ON" } else { "OFF" }),
            "CLEAR ARENA".into(),
            "RESET SHIP".into(),
            "QUIT TO TITLE".into(),
        ]
    }

    /// Runs the bench over a frozen training ground.
    pub(super) fn run_bench(
        &mut self,
        mut menu: Menu,
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.world.settle(dt);
        let pick: Option<Pick> = self.run_list(&mut menu, ctx, dt, ITEMS, menu::BENCH_TOP);
        if back || ctx.input().just_pressed(Action::Pause) {
            return Phase::Playing;
        }
        let Some(pick) = pick else { return Phase::Bench { menu } };

        let keyed: bool = ctx.input().just_pressed(Action::Confirm);
        let central: bool = ui_cursor(ctx).is_none_or(|pos: Vec2| (pos.x - MID).abs() < USE_REACH);
        let (used, step): (bool, i32) = match (keyed, pick.pressed) {
            (true, _) => (true, 0),
            (false, true) if central => (true, 0),
            (false, true) => (false, pick.step),
            (false, false) => (false, pick.step),
        };
        if step != 0 {
            self.choose(pick.item, step);
            return Phase::Bench { menu };
        }
        if !used {
            return Phase::Bench { menu };
        }
        self.use_item(pick.item, ctx).unwrap_or(Phase::Bench { menu })
    }

    /// Chooses another of what the item `item` offers.
    fn choose(&mut self, item: usize, step: i32) {
        let bench: &mut Bench = &mut self.bench;
        match item {
            SPAWN => turn(&mut bench.enemy, step, EnemyKind::ALL.len()),
            GUARD => turn(&mut bench.guard, step, Guard::ALL.len() + 1),
            MOVE => turn(&mut bench.attack, step, Attack::ALL.len() + 1),
            CARD => turn(&mut bench.card, step, every_card().len()),
            WEAPON => turn(&mut bench.weapon, step, WeaponType::ALL.len()),
            QUIRK => turn(&mut bench.quirk, step, Perk::ALL.len() * Flaw::ALL.len()),
            RELIC => turn(&mut bench.relic, step, Relic::ALL.len()),
            RULE => turn(&mut bench.rule, step, Rule::ALL.len() + Mutation::ALL.len()),
            GOD => self.world.demo = !self.world.demo,
            _ => {}
        }
    }

    /// Does what the item `item` is for, and says what to show next if it is not
    /// the bench.
    fn use_item(&mut self, item: usize, ctx: &mut dyn GameContext<Action>) -> Option<Phase> {
        let me: usize = self.me;
        match item {
            RESUME => return Some(Phase::Playing),
            SPAWN => {
                let kind: EnemyKind = EnemyKind::ALL[self.bench.enemy];
                let called: (Option<Guard>, Option<Attack>) =
                    (guard_at(self.bench.guard), attack_at(self.bench.attack));
                self.world.summon(kind, called);
                self.sound(ctx, Sfx::Portal, 0.6);
                return Some(Phase::Playing);
            }
            DUMMY => {
                self.world.add_dummy();
                return Some(Phase::Playing);
            }
            CARD => {
                let card: Card = every_card()[self.bench.card];
                if !self.world.players[me].loadout.can_play(card) {
                    self.sound(ctx, Sfx::Move, 0.5);
                    return None;
                }
                self.play_card(card);
                self.sound(ctx, Sfx::Upgrade, 0.6);
            }
            WEAPON => {
                self.world.players[me].equip(WeaponType::ALL[self.bench.weapon]);
                self.sound(ctx, Sfx::Pickup, 0.6);
            }
            QUIRK => {
                if self.world.players[me].special.is_none() {
                    self.sound(ctx, Sfx::Move, 0.5);
                    return None;
                }
                self.world.players[me].quirk = Some(quirk_at(self.bench.quirk));
                self.sound(ctx, Sfx::Pickup, 0.6);
            }
            RELIC => {
                let taken: bool = self.world.take_relic(me, Relic::ALL[self.bench.relic]);
                self.sound(ctx, if taken { Sfx::Upgrade } else { Sfx::Move }, 0.6);
            }
            RULE => match rule_at(self.bench.rule) {
                Ok(rule) => self.world.toggle_rule(rule),
                Err(mutation) => self.world.cycle_mutation(mutation),
            },
            UPGRADES => {
                return Some(Phase::Upgrades {
                    age:           0.0,
                    between_waves: false,
                });
            }
            GOD => self.world.demo = !self.world.demo,
            CLEAR => self.world.clear_arena(),
            RESET => {
                let player: &mut Player = &mut self.world.players[me];
                player.loadout = Loadout::new(player.loadout.ship);
                player.special = None;
                player.special_drawn = false;
                player.quirk = None;
                player.stats = Stats::default();
                player.recent.clear();
                player.health = player.loadout.max_health();
            }
            _ => return Some(self.leave_run(ctx)),
        }
        self.keep_training();
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ship::Ship, upgrade::Upgrade, world::World};

    #[test]
    fn every_card_is_there_once() {
        let cards: Vec<Card> = every_card();
        let mut ids: Vec<usize> = cards.iter().map(|c: &Card| c.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), cards.len());
        assert_eq!(cards.len(), 1 + WeaponType::ALL.len() * 5);
    }

    #[test]
    fn every_rule_and_mutation_and_quirk_can_be_chosen() {
        let rules: usize = Rule::ALL.len() + Mutation::ALL.len();
        assert_eq!(rule_at(0), Ok(Rule::ALL[0]));
        assert_eq!(rule_at(rules - 1), Err(Mutation::ALL[Mutation::ALL.len() - 1]));
        let last: Quirk = quirk_at(Perk::ALL.len() * Flaw::ALL.len() - 1);
        assert_eq!((last.perk, last.flaw), (Perk::ALL[7], Flaw::ALL[3]));
        assert_eq!(guard_at(0), None);
        assert_eq!(guard_at(Guard::ALL.len()), Some(Guard::ALL[Guard::ALL.len() - 1]));
    }

    #[test]
    fn the_tree_never_runs_out_of_points_while_training() {
        let mut game: Voidstrike = Voidstrike::new();
        game.world = World::training(1, Ship::Phantom);
        let tree: Vec<Upgrade> = Upgrade::tree(Ship::Phantom).collect();
        for upgrade in tree.iter().cycle().take(60).copied() {
            game.keep_training();
            if game.world.players[0].loadout.obstacle(upgrade).is_none() {
                assert!(game.world.take_upgrade(0, upgrade));
            }
        }
        game.keep_training();
        assert_eq!(game.world.players[0].loadout.points, POINTS);
    }
}

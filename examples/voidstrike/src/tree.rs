use redixel::prelude::{Color, Vec2};

use crate::{
    art::Art,
    common::{PIXEL, Rgb, opaque},
    font::Style,
    headline::Headline,
    hud::{DIM, GOLD, MID, TREE_SHADE, draw_overlay},
    ship::Ship,
    upgrade::{Group, Info, Loadout, Obstacle, Upgrade},
    view::{Bounds, Canvas},
    weapon::WeaponType,
};

const PANEL: Color = Color::rgba(0.008, 0.008, 0.02, 0.92);
const LOCKED: Color = Color::rgb(0.05, 0.055, 0.08);

const NODE_SIZE: f32 = 48.0;

/// The columns of the ship, of the three general branches, and of the arsenal.
const SHIP_COLUMN: f32 = 120.0;
const BRANCH_COLUMNS: [f32; 3] = [336.0, 516.0, 696.0];
const ARSENAL_LEFT: f32 = 846.0;
const ARSENAL_COLUMNS: [f32; 2] = [1068.0, 1194.0];

const FIRST_ROW: f32 = 198.0;
const ROW_HEIGHT: f32 = 81.0;
const ARSENAL_ROW_HEIGHT: f32 = 54.0;

/// Where the pair of upgrades at the end of a branch is: its row, and how far
/// each is to the side.
const LAST_ROW: usize = 4;
const PAIR_SIDE: f32 = 42.0;

const INFO_POS: Vec2 = Vec2::new(MID - 330.0, 570.0);
const INFO_SIZE: Vec2 = Vec2::new(660.0, 87.0);

const BUTTON_POS: Vec2 = Vec2::new(MID - 150.0, 669.0);
const BUTTON_SIZE: Vec2 = Vec2::new(300.0, 36.0);

/// What is under the cursor on the upgrade tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeSpot {
    Upgrade(Upgrade),
    Button,
}

/// How far down its group an upgrade is, and which side of a pair it is on, if
/// it is one of two to choose from.
fn place_in_group(upgrade: Upgrade) -> (usize, Option<f32>) {
    let info: Info = upgrade.info();
    let index: usize = Upgrade::ALL
        .into_iter()
        .filter(|t: &Upgrade| t.info().group == info.group)
        .position(|t: Upgrade| t == upgrade)
        .unwrap_or_default();

    match info.rival {
        Some(rival) if (rival as usize) > upgrade as usize => (index, Some(-1.0)),
        Some(_) => (index - 1, Some(1.0)),
        None => (index, None),
    }
}

/// The center of an upgrade's place on the screen.
fn node_center(upgrade: Upgrade) -> Vec2 {
    let (row, side): (usize, Option<f32>) = place_in_group(upgrade);

    let column: f32 = match upgrade.info().group {
        Group::Ship(_) => SHIP_COLUMN,
        Group::Attack => BRANCH_COLUMNS[0],
        Group::Hull => BRANCH_COLUMNS[1],
        Group::Charge => BRANCH_COLUMNS[2],
        Group::Arsenal(weapon) => {
            let x: f32 = ARSENAL_COLUMNS[usize::from(side == Some(1.0))];
            return Vec2::new(x, arsenal_row(weapon));
        }
    };
    let row: usize = if side.is_some() { LAST_ROW } else { row };
    Vec2::new(
        column + side.unwrap_or_default() * PAIR_SIDE,
        FIRST_ROW + row as f32 * ROW_HEIGHT,
    )
}

fn arsenal_row(weapon: WeaponType) -> f32 {
    FIRST_ROW + weapon as usize as f32 * ARSENAL_ROW_HEIGHT
}

fn group_color(group: Group) -> Rgb {
    match group {
        Group::Ship(ship) => ship.stats().color,
        Group::Attack => (255, 120, 100),
        Group::Hull => (110, 240, 140),
        Group::Charge => (255, 205, 90),
        Group::Arsenal(weapon) => weapon.color(),
    }
}

/// What `cursor` points at on `ship`'s upgrade tree.
pub fn tree_spot(ship: Ship, cursor: Vec2) -> Option<TreeSpot> {
    let within = |pos: Vec2, size: Vec2| -> bool {
        let offset: Vec2 = cursor - pos;
        (0.0..size.x).contains(&offset.x) && (0.0..size.y).contains(&offset.y)
    };

    if within(BUTTON_POS, BUTTON_SIZE) {
        return Some(TreeSpot::Button);
    }
    Upgrade::available(ship)
        .find(|t: &Upgrade| within(node_center(*t) - Vec2::splat(NODE_SIZE / 2.0), Vec2::splat(NODE_SIZE)))
        .map(TreeSpot::Upgrade)
}

/// Draws the upgrade tree over whatever is behind it. `age` is how long it has
/// been open, in seconds.
pub fn draw_tree(
    canvas: &mut Canvas,
    art: &Art,
    bounds: Bounds,
    loadout: &Loadout,
    cursor: Option<Vec2>,
    clock: (f32, f32),
) {
    let (age, time): (f32, f32) = clock;
    let ship: Ship = loadout.ship;
    let ship_color: Rgb = ship.stats().color;

    draw_overlay(canvas, bounds, TREE_SHADE);
    Headline::new("UPGRADES", 24.0, Style::Medium, ship_color).draw(canvas, age, time);
    let points: String = format!("POINTS TO SPEND: {}", loadout.points);
    let points_color: Color = if loadout.points > 0 { opaque(GOLD) } else { DIM };
    canvas.text_centered(&points, MID, 81.0, Style::Tiny, points_color);

    for (title, x) in [
        (ship.name(), SHIP_COLUMN),
        ("GENERAL", BRANCH_COLUMNS[1]),
        ("ARSENAL", (ARSENAL_LEFT + ARSENAL_COLUMNS[1]) / 2.0 + 12.0),
    ] {
        canvas.text_centered(title, x, 111.0, Style::Small, Color::WHITE);
    }
    for x in [228.0, 804.0] {
        canvas.rect(Vec2::new(x, 111.0), Vec2::new(PIXEL, 444.0), LOCKED);
    }
    for (name, group, x) in [
        ("ATTACK", Group::Attack, BRANCH_COLUMNS[0]),
        ("HULL", Group::Hull, BRANCH_COLUMNS[1]),
        ("CHARGE", Group::Charge, BRANCH_COLUMNS[2]),
    ] {
        canvas.text_centered(name, x, 147.0, Style::Tiny, opaque(group_color(group)));
        canvas.text_centered("OR", x, FIRST_ROW + LAST_ROW as f32 * ROW_HEIGHT - 6.0, Style::Tiny, DIM);
    }
    for weapon in WeaponType::ALL {
        let y: f32 = arsenal_row(weapon) - 7.5;
        let mid: f32 = (ARSENAL_COLUMNS[0] + ARSENAL_COLUMNS[1]) / 2.0;
        canvas.text(weapon.name(), Vec2::new(ARSENAL_LEFT, y), Style::Tiny, opaque(weapon.color()));
        canvas.text_centered("OR", mid, y, Style::Tiny, DIM);
    }

    let hovered: Option<TreeSpot> = cursor.and_then(|pos: Vec2| tree_spot(ship, pos));
    for upgrade in Upgrade::available(ship) {
        draw_link(canvas, loadout, upgrade);
    }
    for upgrade in Upgrade::available(ship) {
        draw_node(canvas, art, loadout, upgrade, hovered == Some(TreeSpot::Upgrade(upgrade)), time);
    }

    canvas.rect(INFO_POS, INFO_SIZE, PANEL);
    canvas.frame(INFO_POS, INFO_SIZE, LOCKED);
    match hovered {
        Some(TreeSpot::Upgrade(upgrade)) => draw_info(canvas, loadout, upgrade),
        _ => {
            let hint: &str = "POINT AT AN UPGRADE TO SEE IT, CLICK TO TAKE IT";
            canvas.text_centered(hint, MID, INFO_POS.y + 36.0, Style::Tiny, DIM);
        }
    }

    let lit: bool = hovered == Some(TreeSpot::Button);
    let color: Color = if lit { Color::WHITE } else { opaque(ship_color) };
    canvas.rect(BUTTON_POS, BUTTON_SIZE, PANEL);
    canvas.frame(BUTTON_POS, BUTTON_SIZE, color);
    canvas.text_centered("CONTINUE - ENTER", MID, BUTTON_POS.y + 10.5, Style::Tiny, color);
}

/// How brightly an upgrade shows: gray while out of reach, dim once within it,
/// bright when taken and gold when there is no more of it to take.
fn node_color(loadout: &Loadout, upgrade: Upgrade) -> Color {
    let color: Color = opaque(group_color(upgrade.info().group));

    match loadout.obstacle(upgrade) {
        Some(Obstacle::Maxed) => opaque(GOLD),
        _ if loadout.has(upgrade) => color,
        Some(Obstacle::Parent(_) | Obstacle::Rival(_) | Obstacle::WrongShip) => LOCKED,
        _ => color.lerp(Color::BLACK, 0.55),
    }
}

/// Draws the line from an upgrade up to the one it takes to reach it.
fn draw_link(canvas: &mut Canvas, loadout: &Loadout, upgrade: Upgrade) {
    let Some(parent) = upgrade.info().parent else { return };
    let (to, from): (Vec2, Vec2) = (node_center(upgrade), node_center(parent));
    let color: Color = node_color(loadout, upgrade);
    let fork: f32 = to.y - NODE_SIZE / 2.0 - 12.0;
    let half: Vec2 = Vec2::X * (PIXEL / 2.0);

    canvas.rect(from - half, Vec2::new(PIXEL, fork - from.y), color);
    let (left, right): (f32, f32) = (from.x.min(to.x), from.x.max(to.x));
    canvas.rect(Vec2::new(left, fork) - half, Vec2::new(right - left + PIXEL, PIXEL), color);
    canvas.rect(Vec2::new(to.x, fork) - half, Vec2::new(PIXEL, to.y - fork), color);
}

fn draw_node(canvas: &mut Canvas, art: &Art, loadout: &Loadout, upgrade: Upgrade, hovered: bool, time: f32) {
    let info: Info = upgrade.info();
    let center: Vec2 = node_center(upgrade);
    let corner: Vec2 = center - Vec2::splat(NODE_SIZE / 2.0);
    let color: Color = node_color(loadout, upgrade);

    let blink: bool = loadout.obstacle(upgrade).is_none() && (time * 2.5).fract() < 0.5;
    let border: Color = if hovered || blink { Color::WHITE } else { color };
    canvas.rect(corner, Vec2::splat(NODE_SIZE), PANEL);
    canvas.frame(corner, Vec2::splat(NODE_SIZE), border);

    if info.cap == 1 {
        canvas.image(art.icon(upgrade), center, 1.0, color);
        return;
    }

    canvas.image(art.icon(upgrade), center - Vec2::Y * 4.5, 1.0, color);
    let stride: f32 = 3.0 * PIXEL;
    let width: f32 = info.cap as f32 * stride - PIXEL;
    for i in 0..info.cap {
        let pos: Vec2 = Vec2::new(center.x - width / 2.0 + i as f32 * stride, corner.y + NODE_SIZE - 12.0);
        let filled: Color = if i < loadout.rank(upgrade) { color } else { LOCKED };
        canvas.rect(pos, Vec2::splat(2.0 * PIXEL), filled);
    }
}

fn draw_info(canvas: &mut Canvas, loadout: &Loadout, upgrade: Upgrade) {
    let info: Info = upgrade.info();
    let top: f32 = INFO_POS.y;

    let status: String = match loadout.obstacle(upgrade) {
        None => format!("CLICK TO SPEND {} POINT{}", info.cost, if info.cost == 1 { "" } else { "S" }),
        Some(Obstacle::Maxed) => "TAKEN".into(),
        Some(Obstacle::Parent(parent)) => format!("TAKE {} FIRST", parent.info().name),
        Some(Obstacle::Rival(rival)) => format!("RULED OUT BY {}", rival.info().name),
        Some(Obstacle::WrongShip) => "FOR ANOTHER SHIP".into(),
        Some(Obstacle::Points) => format!("NEEDS {} POINTS, CLEAR WAVES TO EARN THEM", info.cost),
    };
    let title: String = format!("{} {}/{}", info.name, loadout.rank(upgrade), info.cap);

    canvas.text_centered(&title, MID, top + 12.0, Style::Small, opaque(group_color(info.group)));
    canvas.text_centered(info.description, MID, top + 42.0, Style::Tiny, Color::WHITE);
    canvas.text_centered(&status, MID, top + 63.0, Style::Tiny, DIM);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::VIEW_SIZE;

    #[test]
    fn every_upgrade_is_clickable_on_screen_and_out_of_the_others_way() {
        for ship in Ship::ALL {
            let half: Vec2 = Vec2::splat(NODE_SIZE / 2.0);
            for upgrade in Upgrade::available(ship) {
                let center: Vec2 = node_center(upgrade);
                for corner in [center, center - half + Vec2::ONE, center + half - Vec2::ONE] {
                    assert_eq!(tree_spot(ship, corner), Some(TreeSpot::Upgrade(upgrade)));
                }
                assert!((center - half).x >= 0.0 && (center + half).x <= VIEW_SIZE.x, "{upgrade:?}");
                assert!((center + half).y <= INFO_POS.y, "{upgrade:?}");
            }
        }
        assert_eq!(
            tree_spot(Ship::Vanguard, BUTTON_POS + BUTTON_SIZE / 2.0),
            Some(TreeSpot::Button)
        );
        assert_eq!(tree_spot(Ship::Vanguard, Vec2::ZERO), None);
    }

    #[test]
    fn upgrade_texts_fit_their_panel_and_weapon_names_their_column() {
        for upgrade in Upgrade::ALL {
            let info: Info = upgrade.info();
            assert!(Style::Tiny.width(info.description) < INFO_SIZE.x, "{upgrade:?}");
            assert!(Style::Small.width(info.name) < INFO_SIZE.x / 2.0, "{upgrade:?}");
        }
        for weapon in WeaponType::ALL {
            assert!(ARSENAL_LEFT + Style::Tiny.width(weapon.name()) < ARSENAL_COLUMNS[0] - NODE_SIZE / 2.0);
        }
    }
}

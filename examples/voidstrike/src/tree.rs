use redixel::prelude::{Color, Vec2};

use crate::{
    art::{Art, Sprite},
    cards::tier_color,
    common::{PIXEL, Rgb, opaque},
    deck::{TUNING_CAP, Tier, Tuning},
    font::Style,
    headline::Headline,
    hud::{DIM, GOLD, MENU_SHADE, MID, draw_overlay},
    ship::Ship,
    upgrade::{Group, Info, Loadout, Obstacle, Upgrade},
    view::{Bounds, Canvas},
    weapon::WeaponType,
};

const PANEL: Color = Color::rgb(0.008, 0.008, 0.02);
const LOCKED: Color = Color::rgb(0.05, 0.055, 0.08);

const NODE_SIZE: f32 = 45.0;

/// The columns of the ship, of the three general branches, and of the weapons and
/// what cards did to them.
const SHIP_COLUMN: f32 = 121.5;
const SHIP_EDGE: f32 = 228.0;
const BRANCH_COLUMNS: [f32; 3] = [337.5, 517.5, 697.5];
const ARSENAL_LEFT: f32 = 846.0;
const TUNING_COLUMNS: [f32; 2] = [996.0, 1062.0];
const ARSENAL_COLUMNS: [f32; 2] = [1144.5, 1192.5];
const ARSENAL_SLOT: f32 = 39.0;

/// The box around the marks of a tuning.
const TUNING_OFFSET: Vec2 = Vec2::new(-6.0, -13.5);
const TUNING_SIZE: Vec2 = Vec2::new(57.0, 27.0);

const FIRST_ROW: f32 = 205.5;
const ROW_HEIGHT: f32 = 75.0;
const ARSENAL_ROW_HEIGHT: f32 = 51.0;

/// Where the pair of upgrades at the end of a branch is: its row, and how far
/// each is to the side.
const LAST_ROW: usize = 4;
const PAIR_SIDE: f32 = 39.0;

/// How far apart what a ship's ability learnt from cards is shown.
const TRICK_SPACING: f32 = 48.0;

/// How many of those fit in a row, and where the rows are when it takes two.
const TRICKS_A_ROW: usize = 3;
const TRICK_ROWS: [f32; 2] = [478.5, 523.5];

const INFO_POS: Vec2 = Vec2::new(MID - 360.0, 558.0);
const INFO_SIZE: Vec2 = Vec2::new(720.0, 96.0);

const BUTTON_POS: Vec2 = Vec2::new(MID - 120.0, 672.0);
const BUTTON_SIZE: Vec2 = Vec2::new(240.0, 30.0);

/// What is under the cursor on the upgrade tree. Fusions, tunings and tricks come
/// from cards, so there they are only to look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeSpot {
    Upgrade(Upgrade),
    Fusion(WeaponType, Upgrade),
    Trick(Upgrade),
    Tuning(WeaponType, Tuning),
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
        Some(rival) if (rival as usize) > upgrade as usize => (LAST_ROW, Some(-1.0)),
        Some(_) => (LAST_ROW, Some(1.0)),
        None => (index, None),
    }
}

/// The center of an upgrade's place on the screen.
fn node_center(upgrade: Upgrade) -> Vec2 {
    let (row, side): (usize, Option<f32>) = place_in_group(upgrade);
    let column: f32 = match upgrade.info().group {
        Group::Attack => BRANCH_COLUMNS[0],
        Group::Hull => BRANCH_COLUMNS[1],
        Group::Charge => BRANCH_COLUMNS[2],
        _ => SHIP_COLUMN,
    };
    Vec2::new(
        column + side.unwrap_or_default() * PAIR_SIDE,
        FIRST_ROW + row as f32 * ROW_HEIGHT,
    )
}

/// What `ship`'s ability can learn, and where each is shown, in a row under what
/// the tree has for it.
fn tricks(ship: Ship) -> impl Iterator<Item = (Upgrade, Vec2)> {
    let count: usize = Upgrade::tricks(ship).count();
    Upgrade::tricks(ship)
        .enumerate()
        .map(move |(i, trick): (usize, Upgrade)| {
            let (row, column): (usize, usize) = (i / TRICKS_A_ROW, i % TRICKS_A_ROW);
            let across: usize = (count - row * TRICKS_A_ROW).min(TRICKS_A_ROW);
            let x: f32 = SHIP_COLUMN + (column as f32 - (across as f32 - 1.0) / 2.0) * TRICK_SPACING;
            let y: f32 = if count > TRICKS_A_ROW {
                TRICK_ROWS[row]
            } else {
                FIRST_ROW + LAST_ROW as f32 * ROW_HEIGHT
            };
            (trick, Vec2::new(x, y))
        })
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
    for (weapon, y) in arsenal(ship) {
        for (x, fusion) in ARSENAL_COLUMNS.into_iter().zip(weapon.fusions()) {
            if within(Vec2::new(x, y) - Vec2::splat(ARSENAL_SLOT / 2.0), Vec2::splat(ARSENAL_SLOT)) {
                return Some(TreeSpot::Fusion(weapon, fusion));
            }
        }
        for (x, tuning) in TUNING_COLUMNS.into_iter().zip(Tuning::ALL) {
            if within(Vec2::new(x, y) + TUNING_OFFSET, TUNING_SIZE) {
                return Some(TreeSpot::Tuning(weapon, tuning));
            }
        }
    }
    let slot: Vec2 = Vec2::splat(ARSENAL_SLOT);
    if let Some((trick, _)) = tricks(ship).find(|(_, at): &(Upgrade, Vec2)| within(*at - slot / 2.0, slot)) {
        return Some(TreeSpot::Trick(trick));
    }
    Upgrade::tree(ship)
        .find(|t: &Upgrade| within(node_center(*t) - Vec2::splat(NODE_SIZE / 2.0), Vec2::splat(NODE_SIZE)))
        .map(TreeSpot::Upgrade)
}

/// Draws the upgrade tree over whatever is behind it. `age` is how long it has
/// been open, in seconds. Once `waiting` for the rest of the crew, the button
/// says so.
pub fn draw_tree(
    canvas: &mut Canvas,
    art: &Art,
    bounds: Bounds,
    (loadout, waiting): (&Loadout, bool),
    cursor: Option<Vec2>,
    clock: (f32, f32),
) {
    let (age, time): (f32, f32) = clock;
    let ship: Ship = loadout.ship;
    let ship_color: Rgb = ship.stats().color;

    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("UPGRADES", 30.0, Style::Medium, ship_color).draw(canvas, age, time);
    let points: String = format!("POINTS TO SPEND: {}", loadout.points);
    let points_color: Color = if loadout.points > 0 { opaque(GOLD) } else { DIM };
    canvas.text_centered(&points, MID, 81.0, Style::Fine, points_color);

    for (title, x) in [
        (ship.name(), SHIP_COLUMN),
        ("GENERAL", BRANCH_COLUMNS[1]),
        ("ARSENAL", (ARSENAL_LEFT + ARSENAL_COLUMNS[1]) / 2.0 + 12.0),
    ] {
        canvas.text_centered(title, x, 120.0, Style::Small, Color::WHITE);
    }
    for x in [SHIP_EDGE, 804.0] {
        canvas.rect(Vec2::new(x, 120.0), Vec2::new(PIXEL, 411.0), LOCKED);
    }
    for (name, group, x) in [
        ("ATTACK", Group::Attack, BRANCH_COLUMNS[0]),
        ("HULL", Group::Hull, BRANCH_COLUMNS[1]),
        ("CHARGE", Group::Charge, BRANCH_COLUMNS[2]),
    ] {
        canvas.text_centered(name, x, 156.0, Style::Fine, opaque(group.color()));
        canvas.text_centered("OR", x, FIRST_ROW + LAST_ROW as f32 * ROW_HEIGHT - 4.5, Style::Fine, DIM);
    }

    let hovered: Option<TreeSpot> = cursor.and_then(|pos: Vec2| tree_spot(ship, pos));
    draw_arsenal(canvas, art, loadout, hovered);
    for (trick, at) in tricks(ship) {
        draw_slot(canvas, art, loadout, (trick, at), hovered == Some(TreeSpot::Trick(trick)));
    }
    for upgrade in Upgrade::tree(ship) {
        draw_link(canvas, loadout, upgrade);
    }
    for upgrade in Upgrade::tree(ship) {
        draw_node(canvas, art, loadout, upgrade, hovered == Some(TreeSpot::Upgrade(upgrade)), time);
    }

    canvas.rect(INFO_POS, INFO_SIZE, PANEL);
    canvas.frame(INFO_POS, INFO_SIZE, LOCKED);
    match hovered.and_then(|spot: TreeSpot| details(loadout, spot)) {
        Some(details) => draw_details(canvas, &details),
        None => {
            let hint: &str = "POINT AT AN UPGRADE TO SEE IT, CLICK TO TAKE IT";
            canvas.text_centered(hint, MID, INFO_POS.y + 42.0, Style::Fine, DIM);
        }
    }

    let lit: bool = hovered == Some(TreeSpot::Button);
    let (label, color): (&str, Color) = match (waiting, lit) {
        (true, _) => ("WAITING FOR THE CREW...", opaque(GOLD)),
        (false, true) => ("CONTINUE - ENTER", Color::WHITE),
        (false, false) => ("CONTINUE - ENTER", opaque(ship_color)),
    };
    canvas.rect(BUTTON_POS, BUTTON_SIZE, PANEL);
    canvas.frame(BUTTON_POS, BUTTON_SIZE, color);
    canvas.text_centered(label, MID, BUTTON_POS.y + 9.0, Style::Fine, color);
}

/// The weapons a ship can get hold of, its own first, and how far down the middle
/// of each one's row is.
fn arsenal(ship: Ship) -> impl Iterator<Item = (WeaponType, f32)> {
    std::iter::once(ship.weapon())
        .chain(WeaponType::PICKUPS)
        .enumerate()
        .map(|(row, weapon): (usize, WeaponType)| (weapon, FIRST_ROW + row as f32 * ARSENAL_ROW_HEIGHT))
}

/// Draws what cards have done to each weapon so far: the fusions it has, and how
/// many times it was tuned.
fn draw_arsenal(canvas: &mut Canvas, art: &Art, loadout: &Loadout, hovered: Option<TreeSpot>) {
    let mid: f32 = (ARSENAL_COLUMNS[0] + ARSENAL_COLUMNS[1]) / 2.0;
    canvas.text(
        "STEEL",
        Vec2::new(TUNING_COLUMNS[0], 156.0),
        Style::Fine,
        opaque(tier_color(Tier::Steel, 0.0)),
    );
    canvas.text_centered("SOLAR / VOID", mid, 156.0, Style::Fine, opaque(tier_color(Tier::Solar, 0.0)));

    for (weapon, y) in arsenal(loadout.ship) {
        let color: Color = opaque(weapon.color());
        let lit: Color = if loadout.invested_in(weapon) {
            color
        } else {
            color.lerp(Color::BLACK, 0.75)
        };
        canvas.text(weapon.name(), Vec2::new(ARSENAL_LEFT, y - 4.5), Style::Fine, lit);

        for (x, tuning) in TUNING_COLUMNS.into_iter().zip(Tuning::ALL) {
            let rank: u32 = loadout.tuned(weapon, tuning);
            let sign: &Sprite = art.tuning(weapon, tuning);
            let shade: Color = if rank > 0 { color } else { LOCKED };
            if hovered == Some(TreeSpot::Tuning(weapon, tuning)) {
                canvas.frame(Vec2::new(x, y) + TUNING_OFFSET, TUNING_SIZE, Color::WHITE);
            }
            canvas.icon(sign, Vec2::new(x + 6.0, y), 0.5, shade);
            for i in 0..TUNING_CAP {
                let pip: Vec2 = Vec2::new(x + 19.5 + i as f32 * 9.0, y - 3.0);
                canvas.rect(pip, Vec2::splat(2.0 * PIXEL), if i < rank { color } else { LOCKED });
            }
        }
        for (column, fusion) in ARSENAL_COLUMNS.into_iter().zip(weapon.fusions()) {
            let pointed: bool = hovered == Some(TreeSpot::Fusion(weapon, fusion));
            draw_slot(canvas, art, loadout, (fusion, Vec2::new(column, y)), pointed);
        }
    }
}

/// Draws the place of something that comes from cards, `at` its middle: empty
/// until the ship has it.
fn draw_slot(canvas: &mut Canvas, art: &Art, loadout: &Loadout, (upgrade, at): (Upgrade, Vec2), hovered: bool) {
    let corner: Vec2 = at - Vec2::splat(ARSENAL_SLOT / 2.0);
    let color: Color = opaque(upgrade.info().group.color());
    let has: bool = loadout.has(upgrade);
    canvas.rect(corner, Vec2::splat(ARSENAL_SLOT), PANEL);
    let border: Color = match has {
        _ if hovered => Color::WHITE,
        true => color,
        false => LOCKED,
    };
    canvas.frame(corner, Vec2::splat(ARSENAL_SLOT), border);
    if has {
        canvas.icon(art.icon(upgrade), at, 1.0, color);
    }
}

/// How brightly an upgrade shows: gray while out of reach, dim once within it,
/// bright when taken and gold when there is no more of it to take.
fn node_color(loadout: &Loadout, upgrade: Upgrade) -> Color {
    let color: Color = opaque(upgrade.info().group.color());

    match loadout.obstacle(upgrade) {
        Some(Obstacle::Maxed) => opaque(GOLD),
        _ if loadout.has(upgrade) => color,
        Some(Obstacle::Parent(_) | Obstacle::Rival(_) | Obstacle::ElsewhereOnly) => LOCKED,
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
        canvas.icon(art.icon(upgrade), center, 1.0, color);
        return;
    }

    canvas.icon(art.icon(upgrade), center - Vec2::Y * PIXEL, 1.0, color);
    let stride: f32 = 2.0 * PIXEL;
    let width: f32 = info.cap as f32 * stride - PIXEL;
    for i in 0..info.cap {
        let pos: Vec2 = Vec2::new(center.x - width / 2.0 + i as f32 * stride, corner.y + NODE_SIZE - 9.0);
        let filled: Color = if i < loadout.rank(upgrade) { color } else { LOCKED };
        canvas.rect(pos, Vec2::new(PIXEL, 1.5 * PIXEL), filled);
    }
}

/// What there is to know about something on the tree: what it is called, in which
/// color, what it does, and how to get it.
struct Details {
    title:  String,
    color:  Rgb,
    words:  String,
    status: String,
}

fn details(loadout: &Loadout, spot: TreeSpot) -> Option<Details> {
    match spot {
        TreeSpot::Button => None,
        TreeSpot::Upgrade(upgrade) => {
            let info: Info = upgrade.info();
            let rank: u32 = loadout.rank(upgrade);
            let gain: Option<String> = loadout.gain(upgrade).filter(|_: &String| rank < info.cap);
            Some(Details {
                title:  format!("{} {rank}/{}", info.name, info.cap),
                color:  info.group.color(),
                words:  match gain {
                    Some(gain) => format!("{} - {gain}", info.description),
                    None => info.description.into(),
                },
                status: match loadout.obstacle(upgrade) {
                    None => "CLICK TO SPEND A POINT".into(),
                    Some(Obstacle::Maxed) => "TAKEN".into(),
                    Some(Obstacle::Parent(parent)) => format!("TAKE {} FIRST", parent.info().name),
                    Some(Obstacle::Rival(rival)) => format!("RULED OUT BY {}", rival.info().name),
                    Some(Obstacle::ElsewhereOnly) => "NOT ON THIS TREE".into(),
                    Some(Obstacle::Points) => "CLEAR A WAVE TO EARN A POINT".into(),
                },
            })
        }
        TreeSpot::Fusion(weapon, fusion) => Some(Details {
            title:  format!("{} - {}", weapon.name(), fusion.info().name),
            color:  weapon.color(),
            words:  fusion.info().description.into(),
            status: if loadout.has(fusion) {
                "FITTED".into()
            } else {
                "COMES FROM SOLAR OR VOID CARDS".into()
            },
        }),
        TreeSpot::Trick(trick) => {
            let info: Info = trick.info();
            Some(Details {
                title:  format!("{} - {}", info.group.name(), info.name),
                color:  info.group.color(),
                words:  info.description.into(),
                status: if loadout.has(trick) {
                    "LEARNT".into()
                } else {
                    "COMES FROM SOLAR CARDS".into()
                },
            })
        }
        TreeSpot::Tuning(weapon, tuning) => {
            let (name, description, what, each): (&str, &str, &str, u32) = tuning.about(weapon);
            let rank: u32 = loadout.tuned(weapon, tuning);
            Some(Details {
                title:  format!("{} - {name} {rank}/{TUNING_CAP}", weapon.name()),
                color:  weapon.color(),
                words:  match rank {
                    0 => description.into(),
                    _ => format!("{description} - {what} +{}%", rank * each),
                },
                status: if rank < TUNING_CAP {
                    "COMES FROM STEEL CARDS".into()
                } else {
                    "MAXED OUT".into()
                },
            })
        }
    }
}

fn draw_details(canvas: &mut Canvas, details: &Details) {
    let top: f32 = INFO_POS.y;
    canvas.text_centered(&details.title, MID, top + 15.0, Style::Small, opaque(details.color));
    canvas.text_centered(&details.words, MID, top + 48.0, Style::Fine, Color::WHITE);
    canvas.text_centered(&details.status, MID, top + 72.0, Style::Fine, DIM);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{art::ICON_PIXELS, common::VIEW_SIZE, deck::Card};

    #[test]
    fn every_upgrade_is_clickable_on_screen_and_out_of_the_others_way() {
        for ship in Ship::ALL {
            let half: Vec2 = Vec2::splat(NODE_SIZE / 2.0);
            for upgrade in Upgrade::tree(ship) {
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
    fn icons_sit_in_the_middle_of_their_squares() {
        let whole = |length: f32| -> bool { (length / PIXEL).fract() == 0.0 };
        let icon: f32 = ICON_PIXELS as f32 * PIXEL;
        for size in [NODE_SIZE, ARSENAL_SLOT] {
            assert!(whole((size - icon) / 2.0), "{size}");
        }
        for ship in Ship::ALL {
            for upgrade in Upgrade::tree(ship) {
                let corner: Vec2 = node_center(upgrade) - Vec2::splat(NODE_SIZE / 2.0);
                assert!(whole(corner.x) && whole(corner.y), "{upgrade:?}");
            }
        }
        for column in ARSENAL_COLUMNS {
            assert!(whole(column - ARSENAL_SLOT / 2.0));
        }
        assert!(whole(FIRST_ROW - ARSENAL_SLOT / 2.0) && whole(ARSENAL_ROW_HEIGHT));
    }

    #[test]
    fn upgrade_texts_fit_their_panel_and_weapons_their_column() {
        for ship in Ship::ALL {
            let mut loadout: Loadout = Loadout::new(ship);
            loadout.points = u32::MAX;
            for _ in 0..8 {
                let mut spots: Vec<TreeSpot> = Upgrade::tree(ship).map(TreeSpot::Upgrade).collect();
                spots.extend(Upgrade::tricks(ship).map(TreeSpot::Trick));
                for (weapon, _) in arsenal(ship) {
                    spots.extend(weapon.fusions().map(|fusion: Upgrade| TreeSpot::Fusion(weapon, fusion)));
                    spots.extend(Tuning::ALL.map(|tuning: Tuning| TreeSpot::Tuning(weapon, tuning)));
                }
                for spot in spots {
                    let details: Details = details(&loadout, spot).unwrap();
                    assert!(Style::Small.width(&details.title) < INFO_SIZE.x - 18.0, "{spot:?}");
                    for line in [&details.words, &details.status] {
                        assert!(Style::Fine.width(line) < INFO_SIZE.x - 18.0, "{spot:?}");
                    }
                }
                for upgrade in Upgrade::tree(ship) {
                    loadout.take(upgrade);
                }
                for (weapon, _) in arsenal(ship) {
                    loadout.play(Card::Mastery(weapon));
                    for tuning in Tuning::ALL {
                        if loadout.tuned(weapon, tuning) < TUNING_CAP {
                            loadout.play(Card::Tune(weapon, tuning));
                        }
                    }
                }
            }
            for (weapon, y) in arsenal(ship) {
                assert!(y + ARSENAL_SLOT / 2.0 < INFO_POS.y);
                assert!(ARSENAL_LEFT + Style::Fine.width(weapon.name()) < TUNING_COLUMNS[0]);
            }
        }
    }

    #[test]
    fn everything_from_cards_can_be_pointed_at() {
        for ship in Ship::ALL {
            for (trick, at) in tricks(ship) {
                assert_eq!(tree_spot(ship, at), Some(TreeSpot::Trick(trick)));
                let half: f32 = ARSENAL_SLOT / 2.0;
                assert!(
                    at.x - half >= 0.0 && at.x + half < SHIP_EDGE && at.y + half < INFO_POS.y,
                    "{trick:?}"
                );
                let clear = |other: Vec2, size: f32| -> bool {
                    (other.x - at.x).abs() >= half + size / 2.0 || (other.y - at.y).abs() >= half + size / 2.0
                };
                assert!(
                    Upgrade::tree(ship).all(|u: Upgrade| clear(node_center(u), NODE_SIZE)),
                    "{trick:?}"
                );
                assert!(tricks(ship).all(|(t, pos): (Upgrade, Vec2)| t == trick || clear(pos, ARSENAL_SLOT)));
            }
            for (weapon, y) in arsenal(ship) {
                for (x, fusion) in ARSENAL_COLUMNS.into_iter().zip(weapon.fusions()) {
                    let spot: Option<TreeSpot> = tree_spot(ship, Vec2::new(x, y));
                    assert_eq!(spot, Some(TreeSpot::Fusion(weapon, fusion)));
                }
                for (x, tuning) in TUNING_COLUMNS.into_iter().zip(Tuning::ALL) {
                    let spot: Option<TreeSpot> = tree_spot(ship, Vec2::new(x, y));
                    assert_eq!(spot, Some(TreeSpot::Tuning(weapon, tuning)));
                }
            }
        }
    }
}

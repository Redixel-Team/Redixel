use std::{collections::VecDeque, f32::consts::TAU};

use redixel::prelude::Vec2;

use crate::common::{ARENA_SIZE, Rng, from_angle};

pub const CELL: f32 = 48.0;
pub const COLS: usize = 54;
pub const ROWS: usize = 30;

/// How far a body moves between two wall checks, in arena units.
const SLIDE_STEP: f32 = 8.0;

/// How many cells around the middle of the map stay open, for the ship to
/// start in.
const CLEARING: f32 = 4.0;

/// How the rocks of a map are laid out.
///
/// - `Field`: many small asteroids.
/// - `Islands`: a few big ones.
/// - `Belts`: winding trails of them.
/// - `Ring`: one ring, broken in places.
/// - `Maze`: rooms with doors between them.
/// - `Wreck`: what is left of a giant ship.
/// - `Rings`: one ring inside another.
/// - `Open`: next to nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    Field,
    Islands,
    Belts,
    Ring,
    Maze,
    Wreck,
    Rings,
    Open,
}

impl Shape {
    pub const ALL: [Shape; 8] = [
        Shape::Field,
        Shape::Islands,
        Shape::Belts,
        Shape::Ring,
        Shape::Maze,
        Shape::Wreck,
        Shape::Rings,
        Shape::Open,
    ];

    /// How many of them, from the first, known space is made of.
    const KNOWN: usize = 4;
}

/// How many cells across the rooms of a maze are, and which of those along a wall
/// its door takes up.
const ROOM: usize = 6;
const DOOR: std::ops::Range<usize> = 2..5;

/// How likely it is for two rooms of a maze to be joined without need.
const SHORTCUT: f32 = 0.2;

/// Where a body ended up after [`Arena::slide`], and which axes a wall stopped.
pub struct Slide {
    pub pos:   Vec2,
    pub hit_x: bool,
    pub hit_y: bool,
}

/// The walls of the current map. Everything outside the arena counts as wall.
///
/// `rocks` are what the walls look like: together they cover every wall cell.
pub struct Arena {
    pub rocks: Vec<Rock>,
    solid:     Vec<bool>,
}

/// A single obstacle, one cell across or two. `variant` picks between looks.
pub struct Rock {
    pub center:  Vec2,
    pub large:   bool,
    pub variant: usize,
}

impl Arena {
    /// A map with no walls but its borders.
    pub fn open() -> Self {
        Self::from_solid(vec![false; COLS * ROWS])
    }

    /// Makes up a map like those of known space.
    pub fn random(rng: &mut Rng) -> Self {
        let shape: Shape = Shape::ALL[rng.index(Shape::KNOWN)];
        Self::shaped(shape, rng)
    }

    /// Makes up a map of a certain shape. Every open cell can be reached from
    /// every other.
    pub fn shaped(shape: Shape, rng: &mut Rng) -> Self {
        let mut solid: Vec<bool> = vec![false; COLS * ROWS];

        match shape {
            Shape::Field => Self::scatter(&mut solid, rng, 24, 0.7, 1.1),
            Shape::Islands => Self::scatter(&mut solid, rng, 11, 1.4, 1.5),
            Shape::Belts => {
                for _ in 0..4 {
                    Self::wind_belt(&mut solid, rng);
                }
                Self::scatter(&mut solid, rng, 6, 0.6, 0.8);
            }
            Shape::Ring => {
                Self::break_ring(&mut solid, rng);
                Self::scatter(&mut solid, rng, 10, 0.6, 0.9);
            }
            Shape::Maze => Self::wall_rooms(&mut solid, rng),
            Shape::Wreck => {
                Self::strand_wreck(&mut solid, rng);
                Self::scatter(&mut solid, rng, 7, 0.6, 0.6);
            }
            Shape::Rings => Self::nest_rings(&mut solid, rng),
            Shape::Open => Self::scatter(&mut solid, rng, 6, 0.6, 0.6),
        }

        let sketch: Self = Self {
            rocks: Vec::new(),
            solid,
        };
        let reach: FlowField = FlowField::new(&sketch, center());
        Self::from_solid(reach.distance.iter().map(|d: &u32| *d == u32::MAX).collect())
    }

    /// A map with exactly these walls, by column and row.
    #[cfg(test)]
    pub fn with_walls(walls: &[(usize, usize)]) -> Self {
        let solid: Vec<bool> = (0..COLS * ROWS)
            .map(|i: usize| walls.contains(&(i % COLS, i / COLS)))
            .collect();
        Self::from_solid(solid)
    }

    fn from_solid(solid: Vec<bool>) -> Self {
        let mut arena: Self = Self {
            rocks: Vec::new(),
            solid,
        };
        arena.rocks = arena.lay_rocks();
        arena
    }

    /// A random point of the map, in cells.
    fn random_point(rng: &mut Rng) -> Vec2 {
        Vec2::new(rng.unit() * COLS as f32, rng.unit() * ROWS as f32)
    }

    /// Fills in the cells within `radius` of `point`, both in cells, short of
    /// the borders and of the middle of the map.
    fn stamp(solid: &mut [bool], point: Vec2, radius: f32) {
        let middle: Vec2 = Vec2::new(COLS as f32, ROWS as f32) / 2.0;

        for row in 1..ROWS - 1 {
            for col in 1..COLS - 1 {
                let cell: Vec2 = Vec2::new(col as f32 + 0.5, row as f32 + 0.5);
                if (cell - point).length() <= radius && (cell - middle).length() > CLEARING {
                    solid[row * COLS + col] = true;
                }
            }
        }
    }

    /// Drops `count` rocks anywhere, at least `least` across and up to `extra` more.
    fn scatter(solid: &mut [bool], rng: &mut Rng, count: usize, least: f32, extra: f32) {
        for _ in 0..count {
            let point: Vec2 = Self::random_point(rng);
            Self::stamp(solid, point, least + rng.unit() * extra);
        }
    }

    /// Lays a trail of rocks that wanders across the map, with gaps to fly through.
    fn wind_belt(solid: &mut [bool], rng: &mut Rng) {
        let mut point: Vec2 = Self::random_point(rng);
        let mut heading: f32 = rng.unit() * TAU;

        for step in 0..22 {
            point += from_angle(heading) * 1.1;
            heading += rng.signed() * 0.4;
            if step % 7 < 5 {
                Self::stamp(solid, point, 0.85);
            }
        }
    }

    /// Lays a ring of rocks around somewhere near the middle, broken in places.
    fn break_ring(solid: &mut [bool], rng: &mut Rng) {
        let middle: Vec2 = Vec2::new(COLS as f32 / 2.0 + rng.signed() * 5.0, ROWS as f32 / 2.0 + rng.signed() * 2.0);
        let radius: Vec2 = Vec2::new(13.0 + rng.unit() * 5.0, 7.5 + rng.unit() * 3.0);
        let turn: f32 = rng.unit() * TAU;

        for step in 0..72 {
            let angle: f32 = turn + TAU * step as f32 / 72.0;
            if step % 18 < 12 {
                let wobble: f32 = 1.0 + (angle * 5.0).sin() * 0.08;
                let dir: Vec2 = from_angle(angle);
                Self::stamp(solid, middle + Vec2::new(dir.x * radius.x, dir.y * radius.y) * wobble, 0.85);
            }
        }
    }

    /// Fills in a single cell, short of the borders and of the middle of the map.
    fn fill(solid: &mut [bool], col: usize, row: usize) {
        Self::stamp(solid, Vec2::new(col as f32 + 0.5, row as f32 + 0.5), 0.1);
    }

    /// Walls the map into rooms, all of them joined by doors one way or another.
    fn wall_rooms(solid: &mut [bool], rng: &mut Rng) {
        const WIDE: usize = COLS / ROOM;
        const TALL: usize = ROWS / ROOM;

        let mut joined: Vec<(usize, usize)> = Vec::new();
        let mut seen: Vec<bool> = vec![false; WIDE * TALL];
        let mut path: Vec<usize> = vec![rng.index(WIDE * TALL)];
        while let Some(&room) = path.last() {
            seen[room] = true;
            let next: Vec<usize> = Self::rooms_around(room, WIDE, TALL)
                .into_iter()
                .filter(|r: &usize| !seen[*r])
                .collect();
            if next.is_empty() {
                path.pop();
                continue;
            }
            let chosen: usize = next[rng.index(next.len())];
            joined.push((room.min(chosen), room.max(chosen)));
            path.push(chosen);
        }

        for room in 0..WIDE * TALL {
            for other in Self::rooms_around(room, WIDE, TALL) {
                if other < room {
                    continue;
                }
                let door: bool = joined.contains(&(room, other)) || rng.unit() < SHORTCUT;
                let (left, top): (usize, usize) = (other % WIDE * ROOM, other / WIDE * ROOM);
                for along in (0..ROOM).filter(|a: &usize| !door || !DOOR.contains(a)) {
                    if other == room + 1 {
                        Self::fill(solid, left, top + along);
                    } else {
                        Self::fill(solid, left + along, top);
                    }
                }
            }
        }
    }

    /// The rooms next to one, in a maze so many of them `wide` and `tall`.
    fn rooms_around(room: usize, wide: usize, tall: usize) -> Vec<usize> {
        let (col, row): (usize, usize) = (room % wide, room / wide);
        let mut around: Vec<usize> = Vec::new();
        if col > 0 {
            around.push(room - 1);
        }
        if col + 1 < wide {
            around.push(room + 1);
        }
        if row > 0 {
            around.push(room - wide);
        }
        if row + 1 < tall {
            around.push(room + wide);
        }
        around
    }

    /// Leaves the hull of a giant ship across the map, breached and gutted.
    fn strand_wreck(solid: &mut [bool], rng: &mut Rng) {
        const LENGTH: usize = 44;
        const BOW: usize = (COLS - LENGTH) / 2;

        let keel: f32 = ROWS as f32 / 2.0;
        let faces_left: bool = rng.unit() < 0.5;
        let wear: usize = rng.index(9);
        let girth =
            |at: usize| -> f32 { 2.0 + 8.5 * (std::f32::consts::PI * (at as f32 / LENGTH as f32).powf(0.7)).sin() };

        for at in 0..LENGTH {
            let col: usize = if faces_left { BOW + at } else { BOW + LENGTH - 1 - at };
            let half: f32 = girth(at);
            for (side, lag) in [(-1.0, 0), (1.0, 4)] {
                if (at + wear + lag) % 9 > 2 {
                    Self::stamp(solid, Vec2::new(col as f32 + 0.5, keel + side * half), 0.75);
                }
            }
            if at % 8 == 5 {
                let reach: i32 = half as i32;
                for off in (-reach..=reach).filter(|o: &i32| o.abs() > 2 && rng.unit() < 0.8) {
                    Self::fill(solid, col, (keel as i32 + off) as usize);
                }
            }
        }
    }

    /// Lays rings of rocks one inside another, each broken in other places.
    fn nest_rings(solid: &mut [bool], rng: &mut Rng) {
        const STEPS: usize = 160;

        let middle: Vec2 = Vec2::new(COLS as f32, ROWS as f32) / 2.0;
        for radius in [Vec2::new(8.0, 6.0), Vec2::new(15.0, 9.5), Vec2::new(22.0, 13.0)] {
            let turn: f32 = rng.unit() * TAU;
            for step in (0..STEPS).filter(|s: &usize| s % 40 < 27) {
                let dir: Vec2 = from_angle(turn + TAU * step as f32 / STEPS as f32);
                Self::stamp(solid, middle + Vec2::new(dir.x * radius.x, dir.y * radius.y), 0.6);
            }
        }
    }

    /// Covers the walls with large rocks wherever one fits, and small ones
    /// everywhere else.
    fn lay_rocks(&self) -> Vec<Rock> {
        let mut covered: Vec<bool> = vec![false; COLS * ROWS];
        let mut rocks: Vec<Rock> = Vec::new();

        for index in 0..COLS * ROWS {
            let (col, row): (i32, i32) = ((index % COLS) as i32, (index / COLS) as i32);
            let open = |covered: &[bool], col: i32, row: i32| -> bool {
                self.cell_solid(col, row) && Self::cell_index(col, row).is_some_and(|i: usize| !covered[i])
            };
            if !open(&covered, col, row) {
                continue;
            }

            let block: [(i32, i32); 4] = [(col, row), (col + 1, row), (col, row + 1), (col + 1, row + 1)];
            let large: bool = block.into_iter().all(|(c, r): (i32, i32)| open(&covered, c, r));
            for (c, r) in block.into_iter().take(if large { 4 } else { 1 }) {
                if let Some(i) = Self::cell_index(c, r) {
                    covered[i] = true;
                }
            }

            let offset: Vec2 = if large { Vec2::splat(CELL / 2.0) } else { Vec2::ZERO };
            rocks.push(Rock {
                center: Self::cell_center(col, row) + offset,
                large,
                variant: (col * 7 + row * 13 + col * row) as usize,
            });
        }

        rocks
    }

    /// The cell containing `pos`, which may lie outside the arena.
    fn cell_of(pos: Vec2) -> (i32, i32) {
        ((pos.x / CELL).floor() as i32, (pos.y / CELL).floor() as i32)
    }

    /// The center of the cell at `(col, row)`.
    fn cell_center(col: i32, row: i32) -> Vec2 {
        Vec2::new((col as f32 + 0.5) * CELL, (row as f32 + 0.5) * CELL)
    }

    fn cell_index(col: i32, row: i32) -> Option<usize> {
        let inside: bool = (0..COLS as i32).contains(&col) && (0..ROWS as i32).contains(&row);
        inside.then(|| row as usize * COLS + col as usize)
    }

    fn cell_solid(&self, col: i32, row: i32) -> bool {
        Self::cell_index(col, row).is_none_or(|index: usize| self.solid[index])
    }

    /// Whether the point `pos` is inside a wall.
    pub fn solid_at(&self, pos: Vec2) -> bool {
        let (col, row): (i32, i32) = Self::cell_of(pos);
        self.cell_solid(col, row)
    }

    /// Whether a square centered on `center` touches a wall.
    pub fn blocked(&self, center: Vec2, size: f32) -> bool {
        let half: Vec2 = Vec2::splat(size / 2.0 - 0.01);
        let (min_col, min_row): (i32, i32) = Self::cell_of(center - half);
        let (max_col, max_row): (i32, i32) = Self::cell_of(center + half);

        (min_row..=max_row).any(|row: i32| (min_col..=max_col).any(|col: i32| self.cell_solid(col, row)))
    }

    /// Moves a square by `delta`, sliding along any wall in the way. Never
    /// tunnels, however long `delta` is.
    pub fn slide(&self, pos: Vec2, size: f32, delta: Vec2) -> Slide {
        let mut result: Slide = Slide {
            pos,
            hit_x: false,
            hit_y: false,
        };

        let steps: usize = (delta.length() / SLIDE_STEP).ceil() as usize;
        for _ in 0..steps {
            let step: Vec2 = delta / steps as f32;

            let moved_x: Vec2 = result.pos + Vec2::X * step.x;
            if self.blocked(moved_x, size) {
                result.hit_x = true;
            } else {
                result.pos = moved_x;
            }

            let moved_y: Vec2 = result.pos + Vec2::Y * step.y;
            if self.blocked(moved_y, size) {
                result.hit_y = true;
            } else {
                result.pos = moved_y;
            }
        }

        result
    }

    /// Whether a body `width` across can go straight from `from` to `to`.
    pub fn clear_path(&self, from: Vec2, to: Vec2, width: f32) -> bool {
        let span: Vec2 = to - from;
        let dir: Vec2 = span.normalise();
        let side: Vec2 = Vec2::new(-dir.y, dir.x) * (width * 0.45);
        let steps: usize = (span.length() / (CELL / 4.0)).ceil().max(1.0) as usize;

        (0..=steps).all(|i: usize| {
            let point: Vec2 = from + span * (i as f32 / steps as f32);
            !self.solid_at(point) && !self.solid_at(point + side) && !self.solid_at(point - side)
        })
    }

    /// Where a ray from `from` along `dir` meets a wall, at most `reach` away.
    pub fn raycast(&self, from: Vec2, dir: Vec2, reach: f32) -> Vec2 {
        let step: f32 = CELL / 4.0;
        let mut travelled: f32 = 0.0;
        while travelled < reach && !self.solid_at(from + dir * (travelled + step)) {
            travelled += step;
        }

        from + dir * travelled.min(reach)
    }

    /// The centers of every cell that is (`true`) or is not (`false`) a wall.
    pub fn cells(&self, solid: bool) -> impl Iterator<Item = Vec2> + '_ {
        (0..COLS * ROWS)
            .filter(move |&index: &usize| self.solid[index] == solid)
            .map(|index: usize| Self::cell_center((index % COLS) as i32, (index / COLS) as i32))
    }
}

/// Travelling distance from every cell to one target, so any number of enemies can
/// find their way around the walls from a single search.
pub struct FlowField {
    targets:  Vec<(i32, i32)>,
    distance: Vec<u32>,
}

impl FlowField {
    /// Searches outward from `target` across every reachable cell of `arena`.
    pub fn new(arena: &Arena, target: Vec2) -> Self {
        Self::toward(arena, &[target])
    }

    /// Searches outward from every one of `targets` at once, so that the way
    /// from anywhere leads to the nearest of them.
    pub fn toward(arena: &Arena, targets: &[Vec2]) -> Self {
        let cells: Vec<(i32, i32)> = targets.iter().map(|t: &Vec2| Arena::cell_of(*t)).collect();
        let mut distance: Vec<u32> = vec![u32::MAX; COLS * ROWS];
        let mut frontier: VecDeque<(i32, i32)> = VecDeque::new();

        for &(col, row) in &cells {
            if let Some(index) = Arena::cell_index(col, row)
                && distance[index] == u32::MAX
            {
                distance[index] = 0;
                frontier.push_back((col, row));
            }
        }

        while let Some((col, row)) = frontier.pop_front() {
            let Some(here) = Arena::cell_index(col, row) else {
                continue;
            };

            for (next_col, next_row) in Self::neighbours(col, row) {
                if let Some(next) = Arena::cell_index(next_col, next_row)
                    && !arena.solid[next]
                    && distance[next] == u32::MAX
                {
                    distance[next] = distance[here] + 1;
                    frontier.push_back((next_col, next_row));
                }
            }
        }

        Self {
            targets: cells,
            distance,
        }
    }

    /// Whether `target` is in none of the cells this field was built for.
    pub fn is_stale(&self, target: Vec2) -> bool {
        !self.targets.contains(&Arena::cell_of(target))
    }

    /// Whether this field was built for `targets`, each still in its cell.
    pub fn leads_to(&self, targets: &[Vec2]) -> bool {
        self.targets.len() == targets.len()
            && self
                .targets
                .iter()
                .zip(targets)
                .all(|(cell, t): (&(i32, i32), &Vec2)| *cell == Arena::cell_of(*t))
    }

    fn neighbours(col: i32, row: i32) -> [(i32, i32); 4] {
        [(col + 1, row), (col - 1, row), (col, row + 1), (col, row - 1)]
    }

    fn distance_at(&self, col: i32, row: i32) -> u32 {
        Arena::cell_index(col, row).map_or(u32::MAX, |index: usize| self.distance[index])
    }

    /// The direction to go from `pos`, or zero once in the target's own cell.
    pub fn direction(&self, pos: Vec2) -> Vec2 {
        let (col, row): (i32, i32) = Arena::cell_of(pos);
        let here: u32 = self.distance_at(col, row);

        Self::neighbours(col, row)
            .into_iter()
            .filter(|&(c, r): &(i32, i32)| self.distance_at(c, r) < here)
            .min_by_key(|&(c, r): &(i32, i32)| self.distance_at(c, r))
            .map_or(Vec2::ZERO, |(c, r): (i32, i32)| (Arena::cell_center(c, r) - pos).normalise())
    }
}

/// The middle of the arena, which every map leaves open.
pub fn center() -> Vec2 {
    ARENA_SIZE / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_is_connected_open_in_the_middle_and_covered_in_rocks() {
        assert_eq!(Vec2::new(COLS as f32 * CELL, ROWS as f32 * CELL), ARENA_SIZE);

        for seed in 0..200 {
            let arena: Arena = Arena::random(&mut Rng::new(seed));
            let flow: FlowField = FlowField::new(&arena, center());
            assert!(!arena.blocked(center(), CELL * 4.0), "map {seed}");

            for cell in arena.cells(false) {
                let (col, row): (i32, i32) = Arena::cell_of(cell);
                assert_ne!(flow.distance_at(col, row), u32::MAX, "map {seed} at {col},{row}");
            }

            let walls: usize = arena.cells(true).count();
            assert!((20..COLS * ROWS / 3).contains(&walls), "map {seed} has {walls} walls");

            let covered: usize = arena.rocks.iter().map(|r: &Rock| if r.large { 4 } else { 1 }).sum();
            assert_eq!(covered, walls, "map {seed}");
        }
    }

    #[test]
    fn every_shape_of_map_can_be_crossed_and_is_unlike_the_others() {
        for shape in Shape::ALL {
            let mut most: usize = 0;
            for seed in 0..200 {
                let arena: Arena = Arena::shaped(shape, &mut Rng::new(seed));
                let flow: FlowField = FlowField::new(&arena, center());
                assert!(!arena.blocked(center(), CELL * 4.0), "{shape:?} {seed}");
                for cell in arena.cells(false) {
                    let (col, row): (i32, i32) = Arena::cell_of(cell);
                    assert_ne!(flow.distance_at(col, row), u32::MAX, "{shape:?} {seed}");
                }

                let walls: usize = arena.cells(true).count();
                assert!(walls < COLS * ROWS / 3, "{shape:?} {seed} has {walls} walls");
                most = most.max(walls);
            }
            assert_eq!(most < 60, shape == Shape::Open, "{shape:?} has up to {most} walls");
        }
    }

    #[test]
    fn maps_differ_and_are_not_mirrored() {
        let maps: Vec<Arena> = (0..40).map(|seed: u64| Arena::random(&mut Rng::new(seed))).collect();

        for (index, map) in maps.iter().enumerate() {
            let mirrored: usize = (0..COLS * ROWS)
                .filter(|i: &usize| map.solid[*i] && map.solid[i / COLS * COLS + COLS - 1 - i % COLS])
                .count();
            assert!(mirrored * 2 < map.cells(true).count(), "map {index} looks mirrored");
            assert!(maps[index + 1..].iter().all(|other: &Arena| other.solid != map.solid));
        }
    }

    #[test]
    fn the_flow_field_walks_a_wide_body_to_the_target_from_anywhere() {
        for seed in 0..8 {
            let arena: Arena = Arena::random(&mut Rng::new(seed));
            let flow: FlowField = FlowField::new(&arena, center());

            for start in arena.cells(false).step_by(11) {
                let mut pos: Vec2 = start;
                for _ in 0..1200 {
                    pos = arena.slide(pos, 34.0, flow.direction(pos) * 5.0).pos;
                }
                assert!(!flow.is_stale(pos), "map {seed} from {start:?} stopped at {pos:?}");
            }
        }
    }

    #[test]
    fn walls_block_sight_and_movement() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let left: Vec2 = Vec2::new(100.0, 190.0);
        let right: Vec2 = Vec2::new(340.0, 190.0);

        assert!(!arena.clear_path(left, right, 8.0));
        assert!(arena.clear_path(left, Vec2::new(100.0, 600.0), 8.0));
        assert!((arena.raycast(left, Vec2::X, 900.0).x - 192.0).abs() <= CELL / 4.0);

        let slide: Slide = arena.slide(left, 24.0, right - left);
        assert!(slide.hit_x);
        assert!(slide.pos.x < 192.0);
    }

    #[test]
    fn nothing_slides_out_of_the_arena() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let slide: Slide = arena.slide(Vec2::splat(20.0), 24.0, Vec2::splat(-5000.0));
        assert!(slide.pos.x >= 12.0 && slide.pos.y >= 12.0);
    }
}

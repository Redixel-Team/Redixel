use std::f32::consts::{PI, TAU};

use redixel::prelude::Vec2;

use crate::{
    common::{Rgb, Rng, from_angle},
    enemy::EnemyKind,
};

/// The size of each picture, in pixels.
const NEBULA: usize = 256;
const PLANET: usize = 150;
const SMALL_ROCK: usize = 24;
const LARGE_ROCK: usize = 44;

/// A picture, made up a pixel at a time.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub width:  usize,
    pub height: usize,
    pub pixels: Vec<[u8; 4]>,
}

impl Picture {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0; 4]; width * height],
        }
    }

    /// The same, as a PNG file.
    pub fn png(&self) -> Vec<u8> {
        let mut rows: Vec<u8> = Vec::new();
        for row in self.pixels.chunks(self.width) {
            rows.push(0);
            rows.extend(row.iter().flatten());
        }

        let mut header: Vec<u8> = Vec::new();
        header.extend((self.width as u32).to_be_bytes());
        header.extend((self.height as u32).to_be_bytes());
        header.extend([8, 6, 0, 0, 0]);

        let mut file: Vec<u8> = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in [(b"IHDR", header), (b"IDAT", zlib(&rows)), (b"IEND", Vec::new())] {
            file.extend((data.len() as u32).to_be_bytes());
            let start: usize = file.len();
            file.extend(kind);
            file.extend(data);
            let sum: u32 = crc(&file[start..]);
            file.extend(sum.to_be_bytes());
        }
        file
    }

    fn inside(&self, x: i32, y: i32) -> Option<usize> {
        let inside: bool = (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
        inside.then(|| y as usize * self.width + x as usize)
    }

    fn set(&mut self, x: i32, y: i32, (r, g, b): Rgb) {
        if let Some(i) = self.inside(x, y) {
            self.pixels[i] = [r, g, b, 255];
        }
    }

    fn solid(&self, x: i32, y: i32) -> bool {
        self.inside(x, y).is_some_and(|i: usize| self.pixels[i][3] > 0)
    }

    /// The same shape, all white.
    fn silhouette(&self) -> Self {
        let mut white: Self = self.clone();
        for pixel in &mut white.pixels {
            if pixel[3] > 0 {
                *pixel = [255; 4];
            }
        }
        white
    }
}

/// Wraps `data` up the way PNG files want it, without making it any smaller.
fn zlib(data: &[u8]) -> Vec<u8> {
    const BLOCK: usize = 65_535;

    let mut wrapped: Vec<u8> = vec![0x78, 0x01];
    let count: usize = data.len().div_ceil(BLOCK);
    for (i, block) in data.chunks(BLOCK).enumerate() {
        let length: u16 = block.len() as u16;
        wrapped.push(u8::from(i + 1 == count));
        wrapped.extend(length.to_le_bytes());
        wrapped.extend((!length).to_le_bytes());
        wrapped.extend(block);
    }

    let (mut a, mut b): (u32, u32) = (1, 0);
    for byte in data {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    wrapped.extend((b << 16 | a).to_be_bytes());
    wrapped
}

/// The checksum of a stretch of a PNG file.
fn crc(data: &[u8]) -> u32 {
    let table: [u32; 256] = std::array::from_fn(|n: usize| {
        (0..8).fold(
            n as u32,
            |c: u32, _: i32| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 },
        )
    });
    !data.iter().fold(!0, |c: u32, byte: &u8| {
        table[((c ^ u32::from(*byte)) & 0xFF) as usize] ^ (c >> 8)
    })
}

/// Smooth random values over space.
struct Noise(u64);

impl Noise {
    fn lattice(&self, x: i32, y: i32, z: i32) -> f32 {
        let mut h: u64 = self.0 ^ (x as u32 as u64) ^ ((y as u32 as u64) << 21) ^ ((z as u32 as u64) << 42);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((h ^ (h >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// The value at a point, from 0 to 1. Repeats every `period` across x and y.
    fn at(&self, p: [f32; 3], period: i32) -> f32 {
        let cell: [i32; 3] = p.map(|v: f32| v.floor() as i32);
        let t: [f32; 3] = std::array::from_fn(|i: usize| {
            let f: f32 = p[i] - cell[i] as f32;
            f * f * (3.0 - 2.0 * f)
        });
        let wrap = |v: i32| -> i32 { v.rem_euclid(period) };
        let mut sum: f32 = 0.0;
        for corner in 0..8 {
            let on: [i32; 3] = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
            let weight: f32 = (0..3)
                .map(|i: usize| if on[i] == 1 { t[i] } else { 1.0 - t[i] })
                .product();
            sum += weight * self.lattice(wrap(cell[0] + on[0]), wrap(cell[1] + on[1]), cell[2] + on[2]);
        }
        sum
    }

    /// Several layers of it, each finer than the last.
    fn cloud(&self, p: [f32; 3], layers: u32, period: i32) -> f32 {
        let (mut sum, mut reach, mut weight): (f32, f32, f32) = (0.0, 0.0, 1.0);
        let mut scale: i32 = 1;
        for layer in 0..layers {
            let q: [f32; 3] = [
                p[0] * scale as f32,
                p[1] * scale as f32,
                p[2] * scale as f32 + layer as f32 * 17.0,
            ];
            sum += self.at(q, period.saturating_mul(scale)) * weight;
            reach += weight;
            weight *= 0.5;
            scale *= 2;
        }
        sum / reach
    }

    /// Thin bright lines, like cracks or veins.
    fn veins(&self, p: [f32; 3]) -> f32 {
        1.0 - (self.cloud(p, 3, FOREVER) * 2.0 - 1.0).abs() * 2.2
    }
}

const FOREVER: i32 = 1 << 20;

fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t: f32 = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The color of a hue, in turns, with some saturation and brightness.
fn hsv(hue: f32, saturation: f32, value: f32) -> Rgb {
    let channel = |n: f32| -> u8 {
        let k: f32 = (n + hue.rem_euclid(1.0) * 6.0) % 6.0;
        let v: f32 = value * (1.0 - saturation * k.min(4.0 - k).clamp(0.0, 1.0));
        (v.clamp(0.0, 1.0) * 255.0) as u8
    };
    (channel(5.0), channel(3.0), channel(1.0))
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t) as u8 };
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// Shades from dark to light, cooler in the dark and warmer in the light.
#[derive(Clone)]
struct Ramp(Vec<Rgb>);

impl Ramp {
    fn new(hue: f32, saturation: f32, darkest: f32, brightest: f32, shades: usize) -> Self {
        Self(
            (0..shades)
                .map(|i: usize| {
                    let t: f32 = i as f32 / (shades - 1) as f32;
                    let cool: f32 = hue + (0.5 - t) * 0.07;
                    let s: f32 = saturation * (1.15 - 0.55 * t * t);
                    hsv(cool, s.min(1.0), darkest + (brightest - darkest) * t)
                })
                .collect(),
        )
    }

    /// The shade `t` of the way, dithered between the two nearest.
    fn shade(&self, t: f32, x: usize, y: usize) -> Rgb {
        let steps: f32 = (self.0.len() - 1) as f32;
        let i: usize = (t.clamp(0.0, 1.0) * steps + bayer(x, y)) as usize;
        self.0[i.min(self.0.len() - 1)]
    }
}

/// An even spread of thresholds from 0 to 1 for dithering.
fn bayer(x: usize, y: usize) -> f32 {
    const ORDER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    (ORDER[(y % 4) * 4 + x % 4] as f32 + 0.5) / 16.0
}

/// The colors of a sector.
pub struct Palette {
    hue:        f32,
    second:     f32,
    glow:       f32,
    pub edge:   Rgb,
    pub accent: Rgb,
    rock:       Ramp,
}

impl Palette {
    fn new(rng: &mut Rng) -> Self {
        let pretty = |hue: f32| -> f32 {
            if (0.12..0.3).contains(&hue.rem_euclid(1.0)) {
                hue + 0.36
            } else {
                hue
            }
        };
        let hue: f32 = pretty(rng.unit());
        let second: f32 = pretty(hue + [0.08, -0.1, 0.33, 0.5, 0.42][rng.index(5)] + rng.signed() * 0.03);
        let glow: f32 = hue + [0.5, 0.33, 0.16, 0.6][rng.index(4)] + rng.signed() * 0.04;
        let dust: f32 = [hue, second, glow][rng.index(3)];
        let gray: f32 = 0.12 + rng.unit() * 0.5;
        Self {
            hue,
            second,
            glow,
            edge: hsv(second, 0.75, 0.85),
            accent: hsv(glow, 0.8, 1.0),
            rock: Ramp::new(dust, gray, 0.1, 0.62 + rng.unit() * 0.25, 6),
        }
    }
}

/// What drifts through a sector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    Clear,
    Snow,
    Embers,
    Dust,
    Spores,
    Rain,
}

impl Weather {
    pub const ALL: [Weather; 6] = [
        Weather::Clear,
        Weather::Snow,
        Weather::Embers,
        Weather::Dust,
        Weather::Spores,
        Weather::Rain,
    ];
}

/// How somewhere beyond known space looks. `rocks` are its small and large ones.
pub struct Scene {
    pub palette: Palette,
    pub weather: Weather,
    pub nebula:  Picture,
    pub planet:  Picture,
    pub rocks:   [Vec<Picture>; 2],
    pub enemies: Vec<[Picture; 3]>,
}

impl Scene {
    /// Makes one up from `seed`, with every kind of enemy as big as the `sizes`, in
    /// pixels.
    pub fn new(seed: u64, sizes: &[(usize, usize)]) -> Self {
        let mut rng: Rng = Rng::new(seed);
        let palette: Palette = Palette::new(&mut rng);
        let stone: Stone = Stone::ALL[rng.index(Stone::ALL.len())];
        Self {
            weather: Weather::ALL[rng.index(Weather::ALL.len())],
            planet: planet(&mut rng, &palette),
            nebula: nebula(&mut rng, &palette),
            rocks: [(4, SMALL_ROCK), (2, LARGE_ROCK)].map(|(looks, size): (usize, usize)| {
                (0..looks)
                    .map(|_: usize| rock(stone, size, &mut rng, &palette))
                    .collect()
            }),
            enemies: EnemyKind::ALL
                .into_iter()
                .zip(sizes)
                .map(|(kind, size): (EnemyKind, &(usize, usize))| creature(kind, *size, &mut rng, &palette))
                .collect(),
            palette,
        }
    }
}

/// The color a place is remembered by.
pub fn accent(seed: u64) -> Rgb {
    Palette::new(&mut Rng::new(seed)).accent
}

/// A name nobody has been to: `KEPLER MAW`.
pub fn name(seed: u64) -> String {
    const START: [&str; 24] = [
        "KEP", "VESP", "ORI", "THAL", "ZYR", "MOR", "AEL", "NYX", "ULTH", "CYR", "DRAK", "ELD", "HAL", "IXI", "QUOR",
        "RHEN", "SOL", "TYR", "UMBR", "XAN", "VEL", "ASH", "KAL", "SEPH",
    ];
    const END: [&str; 14] = [
        "ARA", "ON", "IS", "ETH", "IX", "EON", "OS", "AR", "YS", "ULA", "ERIS", "ANOR", "IRA", "EDON",
    ];
    const PLACE: [&str; 20] = [
        "MAW", "REACH", "DRIFT", "VEIL", "HOLLOW", "CROWN", "ABYSS", "EXPANSE", "GRAVE", "SPIRE", "CRADLE", "THRONE",
        "WOUND", "GATE", "SHROUD", "DEEP", "FORGE", "CHOIR", "TOMB", "ECLIPSE",
    ];
    let mut rng: Rng = Rng::new(!seed);
    let mut pick = |list: &[&'static str]| -> &'static str { list[rng.index(list.len())] };
    let (start, mut end): (&str, &str) = (pick(&START), pick(&END));
    if start.ends_with('I') && end.starts_with(['I', 'E']) {
        end = "ON";
    }
    format!("{start}{end} {}", pick(&PLACE))
}

/// A cloud of gas that repeats in every direction.
fn nebula(rng: &mut Rng, palette: &Palette) -> Picture {
    let noise: Noise = Noise((rng.unit() * 1e9) as u64);
    let style: usize = rng.index(4);
    let first: Ramp = Ramp::new(palette.hue, 0.85, 0.0, 0.34, 7);
    let second: Ramp = Ramp::new(palette.second, 0.85, 0.0, 0.36, 7);
    let (wide, tall): (i32, i32) = [(4, 4), (4, 4), (3, 6), (6, 3)][style];
    let mut picture: Picture = Picture::new(NEBULA, NEBULA);

    for y in 0..NEBULA {
        for x in 0..NEBULA {
            let (u, v): (f32, f32) = (x as f32 / NEBULA as f32 * wide as f32, y as f32 / NEBULA as f32 * tall as f32);
            let wrapped = |dx: f32, dy: f32, z: f32, layers: u32| -> f32 {
                let q: [f32; 3] = [(u + dx).rem_euclid(wide as f32), (v + dy).rem_euclid(tall as f32), z];
                tiled(&noise, q, layers, (wide, tall))
            };
            let warp: (f32, f32) = (wrapped(0.0, 0.0, 3.0, 2) - 0.5, wrapped(0.0, 0.0, 9.0, 2) - 0.5);
            let gas: f32 = wrapped(warp.0 * 1.6, warp.1 * 1.6, 0.0, 5);
            let thick: f32 = match style {
                1 => (1.0 - ((gas - 0.5) * 5.0).abs()).max(0.0).powi(2) * 0.9,
                _ => smooth(0.42, 0.8, gas),
            };
            let other: f32 = smooth(0.4, 0.62, wrapped(0.3, 0.7, 30.0, 3));
            let ramp: &Ramp = if other > bayer(x + 1, y + 2) { &second } else { &first };
            picture.set(x as i32, y as i32, ramp.shade(thick, x, y));
        }
    }
    picture
}

/// Layered noise that repeats after `size` along x and y.
fn tiled(noise: &Noise, p: [f32; 3], layers: u32, (wide, tall): (i32, i32)) -> f32 {
    let (mut sum, mut reach, mut weight): (f32, f32, f32) = (0.0, 0.0, 1.0);
    for layer in 0..layers {
        let scale: i32 = 1 << layer;
        let (px, py): (f32, f32) = (p[0] * scale as f32, p[1] * scale as f32);
        let (cx, cy): (i32, i32) = (px.floor() as i32, py.floor() as i32);
        let ease = |f: f32| -> f32 { f * f * (3.0 - 2.0 * f) };
        let (tx, ty): (f32, f32) = (ease(px - cx as f32), ease(py - cy as f32));
        let z: i32 = p[2] as i32 + layer as i32 * 57;
        let at = |dx: i32, dy: i32| -> f32 {
            noise.lattice((cx + dx).rem_euclid(wide * scale), (cy + dy).rem_euclid(tall * scale), z)
        };
        let top: f32 = at(0, 0) * (1.0 - tx) + at(1, 0) * tx;
        let bottom: f32 = at(0, 1) * (1.0 - tx) + at(1, 1) * tx;
        sum += (top * (1.0 - ty) + bottom * ty) * weight;
        reach += weight;
        weight *= 0.5;
    }
    sum / reach
}

/// What hangs in the sky of a sector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sky {
    Gas,
    Cratered,
    Lava,
    Ice,
    Living,
    Shattered,
    Galaxy,
    Star,
    BlackHole,
    Machine,
}

fn planet(rng: &mut Rng, palette: &Palette) -> Picture {
    const ALL: [Sky; 10] = [
        Sky::Gas,
        Sky::Cratered,
        Sky::Lava,
        Sky::Ice,
        Sky::Living,
        Sky::Shattered,
        Sky::Galaxy,
        Sky::Star,
        Sky::BlackHole,
        Sky::Machine,
    ];
    let sky: Sky = ALL[rng.index(ALL.len())];
    let mut picture: Picture = Picture::new(PLANET, PLANET);
    let ringed: bool = match sky {
        Sky::Gas => rng.unit() < 0.7,
        Sky::Ice | Sky::Cratered | Sky::Machine => rng.unit() < 0.35,
        _ => false,
    };
    let radius: f32 = if ringed {
        36.0 + rng.unit() * 6.0
    } else {
        46.0 + rng.unit() * 14.0
    };
    let tilt: f32 = rng.signed() * 0.6;
    let noise: Noise = Noise((rng.unit() * 1e9) as u64);
    let side: f32 = if rng.unit() < 0.5 { -1.0 } else { 1.0 };

    if sky == Sky::BlackHole {
        black_hole(&mut picture, palette, radius, tilt);
        return picture;
    }
    if sky == Sky::Galaxy {
        galaxy(&mut picture, palette, &noise, (tilt, side));
        return picture;
    }
    if sky == Sky::Star {
        star(&mut picture, palette, radius * 0.8, &noise);
        return picture;
    }

    let ball: Ball = Ball::new(sky, rng, palette, noise, (radius, tilt, side));
    if ringed {
        rings(&mut picture, palette, &ball, false);
    }
    ball.draw(&mut picture, rng);
    if ringed {
        rings(&mut picture, palette, &ball, true);
    }
    if rng.unit() < 0.4 && sky != Sky::Shattered {
        let angle: f32 = -PI / 4.0 * side + PI + rng.signed() * 0.4;
        let spot: Vec2 = Vec2::splat(PLANET as f32 / 2.0) + from_angle(angle) * (radius + 10.0);
        let moon: Ball = Ball {
            radius: 5.0 + rng.unit() * 4.0,
            center: spot,
            sky: Sky::Cratered,
            ..ball.twin()
        };
        moon.draw(&mut picture, rng);
    }
    picture
}

/// A sphere with something on its surface.
struct Ball {
    sky:     Sky,
    center:  Vec2,
    radius:  f32,
    tilt:    f32,
    light:   [f32; 3],
    noise:   Noise,
    main:    Ramp,
    other:   Ramp,
    glow:    Rgb,
    craters: Vec<([f32; 3], f32)>,
    bands:   f32,
}

impl Ball {
    fn new(sky: Sky, rng: &mut Rng, palette: &Palette, noise: Noise, (radius, tilt, side): (f32, f32, f32)) -> Self {
        let (hue, saturation, dark, bright): (f32, f32, f32, f32) = match sky {
            Sky::Lava => (palette.glow + 0.5, 0.35, 0.04, 0.32),
            Sky::Ice => (palette.second, 0.34, 0.1, 0.74),
            Sky::Machine => (palette.hue, 0.22, 0.08, 0.55),
            _ => (palette.second, 0.6, 0.06, 0.72),
        };
        let craters: Vec<([f32; 3], f32)> = (0..18)
            .map(|_: i32| {
                let (a, z): (f32, f32) = (rng.unit() * TAU, rng.signed());
                let flat: f32 = (1.0 - z * z).sqrt();
                ([a.cos() * flat, a.sin() * flat, z], 0.06 + rng.unit() * 0.2)
            })
            .collect();
        Self {
            sky,
            center: Vec2::splat(PLANET as f32 / 2.0),
            radius,
            tilt,
            light: [-0.62 * side, -0.5, 0.6],
            noise,
            main: Ramp::new(hue, saturation, dark, bright, 7),
            other: Ramp::new(palette.hue + 0.04, 0.6, 0.05, 0.6, 7),
            glow: palette.accent,
            craters,
            bands: 4.0 + rng.unit() * 6.0,
        }
    }

    fn twin(&self) -> Self {
        Self {
            noise: Noise(self.noise.0 ^ 77),
            main: self.other.clone(),
            other: self.other.clone(),
            craters: self.craters.clone(),
            ..*self
        }
    }

    /// The color where the surface faces `n`, at a pixel.
    fn surface(&self, n: [f32; 3], x: usize, y: usize) -> Rgb {
        let lit: f32 = (n[0] * self.light[0] + n[1] * self.light[1] + n[2] * self.light[2]).max(0.0);
        let lit: f32 = 0.04 + lit * 0.98;
        let (sin, cos): (f32, f32) = self.tilt.sin_cos();
        let r: [f32; 3] = [n[0] * cos - n[1] * sin, n[0] * sin + n[1] * cos, n[2]];
        let rough = |scale: f32, layers: u32| -> f32 {
            self.noise
                .cloud([r[0] * scale + 9.0, r[1] * scale + 9.0, r[2] * scale + 9.0], layers, FOREVER)
        };

        match self.sky {
            Sky::Gas => {
                let swirl: f32 = rough(2.5, 4) - 0.5;
                let band: f32 = 0.5 + 0.5 * ((r[1] * self.bands + swirl * 2.6) * PI).sin();
                let fine: f32 = 0.8 + 0.2 * ((r[1] * self.bands * 3.7 + swirl * 4.0) * PI).sin();
                let ramp: &Ramp = if band > 0.5 { &self.main } else { &self.other };
                ramp.shade(lit * fine * (0.75 + 0.25 * band), x, y)
            }
            Sky::Lava => {
                let crack: f32 = self.noise.veins([r[0] * 2.2 + 5.0, r[1] * 2.2, r[2] * 2.2]);
                if crack > 0.84 + 0.25 * (1.0 - n[2]) * bayer(x, y) {
                    return mix(self.glow, (255, 255, 220), smooth(0.9, 1.0, crack) * 0.7);
                }
                self.main.shade(lit * (0.6 + 0.8 * rough(4.0, 3)), x, y)
            }
            Sky::Ice => {
                let crack: f32 = self.noise.veins([r[0] * 2.0 + 3.0, r[1] * 3.0, r[2] * 2.0]);
                self.main.shade(
                    lit * (0.75 + 0.35 * rough(3.0, 3)) - smooth(0.86, 1.0, crack) * 0.35 * lit,
                    x,
                    y,
                )
            }
            Sky::Living => {
                let height: f32 = rough(1.9, 5);
                let cloud: f32 = self
                    .noise
                    .cloud([r[0] * 2.4 + 40.0, r[1] * 5.0, r[2] * 2.4], 4, FOREVER);
                if cloud > 0.6 || r[1].abs() > 0.88 {
                    return Ramp::new(0.6, 0.08, 0.05, 0.95, 7).shade(lit, x, y);
                }
                if height > 0.5 {
                    self.main.shade(lit * (0.55 + height * 0.8), x, y)
                } else {
                    self.other.shade(lit * 0.85, x, y)
                }
            }
            Sky::Machine => {
                let (lon, lat): (f32, f32) = (r[0].atan2(r[2]) * 5.0, r[1].clamp(-1.0, 1.0).asin() * 5.0);
                let seam: bool = lon.rem_euclid(1.0) < 0.1 || lat.rem_euclid(1.0) < 0.12;
                let plate: f32 = self.noise.lattice(lon.floor() as i32, lat.floor() as i32, 3);
                let lamp: bool = plate > 0.72 && (lon * 4.0).rem_euclid(1.0) < 0.4 && (lat * 4.0).rem_euclid(1.0) < 0.5;
                if lamp && !seam {
                    return if plate > 0.86 {
                        self.glow
                    } else {
                        mix(self.glow, (0, 0, 0), 0.5)
                    };
                }
                self.main.shade(lit * if seam { 0.35 } else { 0.7 + plate * 0.4 }, x, y)
            }
            _ => {
                let mut ground: f32 = 0.7 + 0.5 * rough(3.0, 4);
                for (spot, size) in &self.craters {
                    let gap: f32 = (0..3).map(|i: usize| (r[i] - spot[i]).powi(2)).sum::<f32>().sqrt();
                    if gap < *size {
                        let inner: f32 = gap / size;
                        let slope: f32 = (r[0] - spot[0]) * self.light[0] + (r[1] - spot[1]) * self.light[1];
                        ground = if inner > 0.78 {
                            1.15 - slope / size * 0.3
                        } else {
                            0.55 + slope / size * -0.35
                        };
                    }
                }
                self.main.shade(lit * ground, x, y)
            }
        }
    }

    fn draw(&self, picture: &mut Picture, rng: &mut Rng) {
        let shards: Vec<(Vec2, f32)> = (0..9)
            .map(|i: i32| {
                (
                    from_angle(i as f32 * 2.4) * (0.2 + 0.7 * (i as f32 / 9.0)),
                    4.0 + rng.unit() * 11.0,
                )
            })
            .collect();
        if self.sky == Sky::Shattered {
            let core: f32 = self.radius * 0.42;
            self.disc(picture, core, |d: f32| mix((255, 255, 230), self.glow, smooth(0.2, 0.9, d)));
        }

        for y in 0..PLANET {
            for x in 0..PLANET {
                let mut p: Vec2 = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - self.center;
                if self.sky == Sky::Shattered {
                    let Some(q) = self.unshatter(p, &shards) else { continue };
                    p = q;
                }
                let d: f32 = p.length() / self.radius;
                if d < 1.0 {
                    let n: [f32; 3] = [p.x / self.radius, p.y / self.radius, (1.0 - d * d).sqrt()];
                    picture.set(x as i32, y as i32, self.surface(n, x, y));
                }
            }
        }
    }

    /// Where on the whole planet a pixel of a broken one comes from.
    fn unshatter(&self, p: Vec2, shards: &[(Vec2, f32)]) -> Option<Vec2> {
        let nearest = |q: Vec2| -> (usize, f32) {
            let mut order: Vec<(usize, f32)> = shards
                .iter()
                .enumerate()
                .map(|(i, (c, _)): (usize, &(Vec2, f32))| (i, (q / self.radius - *c).length()))
                .collect();
            order.sort_by(|a: &(usize, f32), b: &(usize, f32)| a.1.total_cmp(&b.1));
            (order[0].0, order[1].1 - order[0].1)
        };
        for (i, (c, push)) in shards.iter().enumerate() {
            let q: Vec2 = p - c.normalise() * (*push * c.length());
            let (owner, margin): (usize, f32) = nearest(q);
            if owner == i && q.length() < self.radius && margin > 0.035 {
                return Some(q);
            }
        }
        None
    }

    fn disc(&self, picture: &mut Picture, radius: f32, color: impl Fn(f32) -> Rgb) {
        for y in 0..PLANET {
            for x in 0..PLANET {
                let d: f32 = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - self.center).length() / radius;
                if d < 1.0 {
                    picture.set(x as i32, y as i32, color(d + (bayer(x, y) - 0.5) * 0.2));
                }
            }
        }
    }
}

/// The half of a planet's rings behind it, or in front.
fn rings(picture: &mut Picture, palette: &Palette, ball: &Ball, front: bool) {
    let ramp: Ramp = Ramp::new(palette.glow, 0.35, 0.15, 0.8, 6);
    let (sin, cos): (f32, f32) = ball.tilt.sin_cos();
    for y in 0..PLANET {
        for x in 0..PLANET {
            let p: Vec2 = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - ball.center;
            let q: Vec2 = Vec2::new(p.x * cos + p.y * -sin, p.x * sin + p.y * cos);
            let reach: f32 = (q.x.powi(2) + (q.y / 0.26).powi(2)).sqrt() / ball.radius;
            let band: f32 = ball.noise.at([reach * 14.0, 0.0, 0.0], FOREVER);
            let shadow: bool = p.x * ball.light[0] < 0.0 && q.y < 0.0 && p.length() < ball.radius * 1.3;
            if (1.3..1.95).contains(&reach) && (q.y > 0.0) == front && band > 0.3 + 0.3 * bayer(x, y) {
                picture.set(
                    x as i32,
                    y as i32,
                    ramp.shade(if shadow { 0.1 } else { 0.35 + band * 0.6 }, x, y),
                );
            }
        }
    }
}

fn star(picture: &mut Picture, palette: &Palette, radius: f32, noise: &Noise) {
    let center: Vec2 = Vec2::splat(PLANET as f32 / 2.0);
    for y in 0..PLANET {
        for x in 0..PLANET {
            let p: Vec2 = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - center;
            let angle: f32 = p.y.atan2(p.x);
            let flare: f32 = noise.at([angle.cos() * 4.0 + 8.0, angle.sin() * 4.0 + 8.0, 0.0], FOREVER);
            let d: f32 = p.length() / radius;
            if d < 1.0 {
                let grain: f32 = noise.cloud([p.x * 0.09 + 50.0, p.y * 0.09 + 50.0, 1.0], 3, FOREVER);
                let heat: f32 = (1.0 - d * d).sqrt() * 0.6 + grain * 0.6 + (bayer(x, y) - 0.5) * 0.25;
                let color: Rgb = if heat > 0.85 {
                    mix(palette.accent, (255, 255, 255), 0.35)
                } else if heat > 0.55 {
                    palette.accent
                } else {
                    mix(palette.accent, (30, 4, 12), 0.35)
                };
                let color: Rgb = mix(color, (0, 0, 0), 0.38);
                picture.set(x as i32, y as i32, color);
            } else {
                let corona: f32 = 1.0 - (d - 1.0) / (0.25 + flare * 0.6);
                if corona > bayer(x, y) {
                    picture.set(x as i32, y as i32, mix((20, 10, 20), palette.accent, corona * 0.5));
                }
            }
        }
    }
}

/// A far galaxy, seen at a slant: two arms winding out of a bright core.
fn galaxy(picture: &mut Picture, palette: &Palette, noise: &Noise, (tilt, side): (f32, f32)) {
    const REACH: f32 = 75.0;
    const FLAT: f32 = 0.62;

    let center: Vec2 = Vec2::splat(PLANET as f32 / 2.0);
    let (sin, cos): (f32, f32) = tilt.sin_cos();
    let inner: Ramp = Ramp::new(palette.glow, 0.7, 0.12, 0.95, 6);
    let outer: Ramp = Ramp::new(palette.second, 0.75, 0.1, 0.8, 6);

    for y in 0..PLANET {
        for x in 0..PLANET {
            let p: Vec2 = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - center;
            let q: Vec2 = Vec2::new((p.x * cos - p.y * sin) * side, (p.x * sin + p.y * cos) / FLAT) / REACH;
            let d: f32 = q.length();
            let wind: f32 = (d + 0.08).ln() * 2.6;
            let arm: f32 = 0.5 + 0.5 * (2.0 * (q.y.atan2(q.x) - wind)).cos();
            let dust: f32 = noise.cloud([q.x * 4.0 + 9.0, q.y * 4.0 + 9.0, 2.0], 4, FOREVER);
            let fade: f32 = smooth(1.0, 0.55, d);
            let core: f32 = (-(d * 4.8).powi(2)).exp();
            let haze: f32 = (-(d * 2.0).powi(2)).exp() * 0.5;
            let light: f32 =
                core * 1.2 + haze + arm.powi(2) * fade * (0.2 + dust * 1.1) * 0.9 - (1.0 - arm) * dust * 0.16 * fade;
            let speck: f32 = noise.lattice(x as i32, y as i32, 9);
            let young: bool = speck > 0.965 && arm > 0.45 && d < 0.95;

            if young {
                picture.set(x as i32, y as i32, if speck > 0.985 { (235, 240, 255) } else { palette.accent });
            } else if light > 0.1 + 0.26 * bayer(x, y) {
                let ramp: &Ramp = if d < 0.3 + 0.25 * bayer(x + 2, y + 1) {
                    &inner
                } else {
                    &outer
                };
                let hot: Rgb = mix(palette.accent, (255, 250, 235), 0.75);
                picture.set(
                    x as i32,
                    y as i32,
                    if core > 0.5 + 0.2 * bayer(x, y) {
                        hot
                    } else {
                        ramp.shade(light * 0.95, x, y)
                    },
                );
            }
        }
    }
}

fn black_hole(picture: &mut Picture, palette: &Palette, radius: f32, tilt: f32) {
    let center: Vec2 = Vec2::splat(PLANET as f32 / 2.0);
    let (sin, cos): (f32, f32) = tilt.sin_cos();
    let hole: f32 = radius * 0.5;
    for y in 0..PLANET {
        for x in 0..PLANET {
            let p: Vec2 = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - center;
            let q: Vec2 = Vec2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos);
            let d: f32 = p.length() / hole;
            let disk: f32 = (q.x.powi(2) + (q.y / 0.2).powi(2)).sqrt() / hole;
            let arch: f32 = (q.x.powi(2) + (q.y * 1.02).powi(2)).sqrt() / hole;
            let hot = |t: f32| -> Rgb {
                let t: f32 = t + (bayer(x, y) - 0.5) * 0.3;
                if t > 0.85 {
                    mix(palette.accent, (255, 255, 255), 0.7)
                } else if t > 0.55 {
                    mix(palette.accent, (255, 255, 255), 0.25)
                } else if t > 0.25 {
                    palette.accent
                } else {
                    mix(palette.accent, (12, 4, 14), 0.6)
                }
            };
            let streak: f32 = 0.5 + 0.5 * (disk * 9.0 + q.x * 0.02).sin();
            let front: bool = q.y > 0.0 && (1.25..2.7).contains(&disk);
            let glow: f32 = 1.0 - (arch - 1.08) / 0.5;
            if front && 1.0 - (disk - 1.25) / 1.45 + streak * 0.25 > bayer(x, y) * 0.6 {
                picture.set(x as i32, y as i32, hot(1.1 - (disk - 1.25) / 1.45 + streak * 0.15));
            } else if d < 1.0 {
                picture.set(x as i32, y as i32, (2, 1, 4));
            } else if (1.08..1.58).contains(&arch) && glow > bayer(x, y) * 0.8 {
                picture.set(x as i32, y as i32, hot(glow));
            } else if d < 1.08 {
                picture.set(x as i32, y as i32, (2, 1, 4));
            } else if q.y <= 0.0 && (1.25..2.7).contains(&disk) && 1.0 - (disk - 1.25) / 1.45 > bayer(x, y) {
                picture.set(x as i32, y as i32, hot(0.7 - (disk - 1.25) / 2.2));
            }
        }
    }
}

/// What the rocks of a sector are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stone {
    Boulder,
    Veined,
    Crystal,
    Facet,
    Machine,
    Geode,
    Cubes,
    Coral,
}

impl Stone {
    const ALL: [Stone; 8] = [
        Stone::Boulder,
        Stone::Veined,
        Stone::Crystal,
        Stone::Facet,
        Stone::Machine,
        Stone::Geode,
        Stone::Cubes,
        Stone::Coral,
    ];
}

fn rock(style: Stone, size: usize, rng: &mut Rng, palette: &Palette) -> Picture {
    match style {
        Stone::Crystal => crystal(size, rng, palette),
        Stone::Machine => machine(size, rng, palette),
        Stone::Cubes => cubes(size, rng, palette),
        _ => lump(style, size, rng, palette),
    }
}

fn lump(style: Stone, size: usize, rng: &mut Rng, palette: &Palette) -> Picture {
    let mut picture: Picture = Picture::new(size, size);
    let noise: Noise = Noise((rng.unit() * 1e9) as u64);
    let center: Vec2 = Vec2::splat(size as f32 / 2.0);
    let full: f32 = size as f32 * 0.47;
    let grain: f32 = 5.0 / 24.0;
    let pits: Vec<(Vec2, f32)> = (0..size / 5)
        .map(|_: usize| {
            (
                center + from_angle(rng.unit() * TAU) * (rng.unit().sqrt() * full * 0.85),
                size as f32 * (0.05 + rng.unit() * 0.1),
            )
        })
        .collect();
    let mouth: Vec2 = center + from_angle(rng.unit() * TAU) * (full * 0.15);
    let crack: f32 = rng.unit() * TAU;
    let cells: Vec<(Vec2, f32)> = (0..size / 3)
        .map(|_: usize| (center + from_angle(rng.unit() * TAU) * (rng.unit().sqrt() * full), rng.unit()))
        .collect();

    for y in 0..size {
        for x in 0..size {
            let at: Vec2 = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let p: Vec2 = at - center;
            let dir: Vec2 = p.normalise();
            let reach: f32 = full
                * (0.76 + 0.24 * noise.cloud([dir.x * 1.6 + 5.0, dir.y * 1.6 + 5.0, 0.0], 3, FOREVER) * 1.3).min(1.0);
            let d: f32 = p.length() / reach;
            if d >= 1.0 {
                continue;
            }
            let height: f32 = (1.0 - d * d).sqrt();
            let lit: f32 = (-p.x / reach * 0.55 - p.y / reach * 0.6 + height * 0.6).max(0.0);
            let bump: f32 = noise.cloud([x as f32 * grain + 20.0, y as f32 * grain, 4.0], 3, FOREVER) - 0.5;
            let mut t: f32 = 0.1 + lit * 0.75 + bump * 0.5;
            let mut color: Option<Rgb> = None;

            match style {
                Stone::Veined => {
                    let vein: f32 = noise.veins([x as f32 * grain * 0.55 + 3.0, y as f32 * grain * 0.55, 9.0]);
                    if vein > 0.82 {
                        color = Some(mix(palette.accent, (20, 8, 20), if vein > 0.9 { 0.0 } else { 0.5 }));
                    }
                }
                Stone::Facet => {
                    let mut order: Vec<(f32, usize)> = cells
                        .iter()
                        .enumerate()
                        .map(|(i, (c, _)): (usize, &(Vec2, f32))| ((at - *c).length(), i))
                        .collect();
                    order.sort_by(|a: &(f32, usize), b: &(f32, usize)| a.0.total_cmp(&b.0));
                    let (cell, shade): (Vec2, f32) = cells[order[0].1];
                    let slope: Vec2 = (cell - center) / full;
                    t = 0.45 - slope.x * 0.35 - slope.y * 0.4 + (shade - 0.5) * 0.35;
                    if order[1].0 - order[0].0 < 0.8 {
                        t += 0.22;
                    }
                }
                Stone::Geode => {
                    let (sin, cos): (f32, f32) = crack.sin_cos();
                    let gap: Vec2 = at - mouth;
                    let q: Vec2 = Vec2::new(gap.x * cos + gap.y * sin, gap.y * cos - gap.x * sin) / full;
                    let ragged: f32 = noise.cloud([q.x * 5.0 + 60.0, q.y * 5.0 + 60.0, 7.0], 2, FOREVER) - 0.5;
                    let wide: f32 = 0.3 * (1.0 - (q.x / 0.95).powi(2)).max(0.0) + ragged * 0.16;
                    let depth: f32 = q.y.abs() / wide.max(0.01);
                    if wide > 0.06 && depth < 1.35 {
                        let mut near: Vec<(f32, usize)> = cells
                            .iter()
                            .enumerate()
                            .map(|(i, (c, _)): (usize, &(Vec2, f32))| ((at - (*c - center) * 0.8 - mouth).length(), i))
                            .collect();
                        near.sort_by(|a: &(f32, usize), b: &(f32, usize)| a.0.total_cmp(&b.0));
                        let facet: f32 = cells[near[0].1].1;
                        let glint: bool = near[1].0 - near[0].0 < 0.7;
                        color = Some(match depth {
                            e if e > 1.0 => palette.rock.0[0],
                            _ if glint => mix(palette.accent, (255, 255, 255), 0.6),
                            _ if facet > 0.6 => mix(palette.accent, (255, 255, 255), 0.2),
                            _ if facet > 0.3 => mix(palette.accent, (10, 4, 18), 0.25),
                            _ => mix(palette.accent, (10, 4, 18), 0.55),
                        });
                    }
                }
                Stone::Coral | Stone::Boulder => {
                    for (spot, wide) in &pits {
                        let gap: Vec2 = at - *spot;
                        let inner: f32 = gap.length() / wide;
                        if inner < 1.0 && style == Stone::Boulder {
                            t = if inner > 0.7 {
                                t + 0.12 - (gap.x + gap.y) / wide * 0.12
                            } else {
                                0.12 + (gap.x + gap.y) / wide * 0.16
                            };
                        } else if inner < 0.8 && style == Stone::Coral {
                            t = if inner < 0.55 { 0.0 } else { t + 0.2 };
                            if inner < 0.28 {
                                color = Some(palette.accent);
                            }
                        }
                    }
                }
                _ => {}
            }
            if d > 0.9 && lit < 0.35 {
                t *= 0.6;
            }
            picture.set(x as i32, y as i32, color.unwrap_or_else(|| palette.rock.shade(t, x, y)));
        }
    }
    picture
}

fn crystal(size: usize, rng: &mut Rng, palette: &Palette) -> Picture {
    let mut picture: Picture = Picture::new(size, size);
    let center: Vec2 = Vec2::splat(size as f32 / 2.0);
    let ramp: Ramp = Ramp::new(palette.glow, 0.65, 0.14, 1.0, 6);
    let shards: usize = if size > 30 { 13 } else { 8 };
    let turn: f32 = rng.unit() * TAU;
    let mut spikes: Vec<(Vec2, f32, f32)> = (0..shards)
        .map(|i: usize| {
            let dir: Vec2 = from_angle(turn + TAU * i as f32 / shards as f32 + rng.signed() * 0.25);
            (
                dir,
                size as f32 * (0.3 + rng.unit() * 0.19),
                size as f32 * (0.08 + rng.unit() * 0.06),
            )
        })
        .collect();
    spikes.sort_by(|a: &(Vec2, f32, f32), b: &(Vec2, f32, f32)| a.0.y.total_cmp(&b.0.y));

    for (dir, length, width) in spikes {
        let side: Vec2 = Vec2::new(-dir.y, dir.x);
        for y in 0..size {
            for x in 0..size {
                let p: Vec2 = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - center;
                let (along, across): (f32, f32) = (p.dot(dir) / length, p.dot(side) / width);
                let half: f32 = if along < 0.6 {
                    0.55 + along * 0.75
                } else {
                    (1.0 - along) / 0.4
                };
                if !(-0.1..1.0).contains(&along) || across.abs() > half {
                    continue;
                }
                let face: Vec2 = if across < 0.0 { side * -1.0 } else { side };
                let mut t: f32 = 0.45 - face.x * 0.28 - face.y * 0.32 + along * 0.15;
                if across.abs() < 0.2 {
                    t += 0.3;
                } else if across.abs() > half - 0.22 {
                    t -= 0.22;
                }
                picture.set(x as i32, y as i32, ramp.shade(t, 0, 0));
            }
        }
    }
    picture
}

fn machine(size: usize, rng: &mut Rng, palette: &Palette) -> Picture {
    let mut picture: Picture = Picture::new(size, size);
    let ramp: Ramp = Ramp::new(palette.hue, 0.22, 0.07, 0.6, 6);
    let (far, cut): (i32, i32) = (size as i32 - 2, size as i32 / 7);
    let design: usize = rng.index(4);
    let mid: f32 = (size as f32 - 1.0) / 2.0;

    for y in 1..=far {
        for x in 1..=far {
            let edge: i32 = (x - 1).min(y - 1).min(far - x).min(far - y);
            let corner: i32 = (x - 1).min(far - x) + (y - 1).min(far - y);
            if corner < cut {
                continue;
            }
            let rim: i32 = edge.min(corner - cut);
            let raised: bool = x + y < far + 2;
            let (dx, dy): (f32, f32) = (x as f32 - mid, y as f32 - mid);
            let d: f32 = (dx * dx + dy * dy).sqrt();
            let ring: f32 = size as f32 * 0.24;
            let mut t: f32 = match rim {
                0 => {
                    if raised {
                        0.75
                    } else {
                        0.12
                    }
                }
                1 | 2 => 0.42,
                3 => {
                    if raised {
                        0.14
                    } else {
                        0.5
                    }
                }
                _ => 0.3,
            };
            let mut color: Option<Rgb> = None;
            match design {
                0 if d < ring => {
                    t = if d > ring - 1.6 { 0.1 } else { 0.5 };
                    if d < ring - 2.0 {
                        color = Some(mix((255, 255, 255), palette.accent, (d / (ring - 2.0)).min(1.0).powf(0.6)));
                    }
                    if d < ring - 2.0 && d > ring * 0.55 {
                        color = Some(mix(palette.accent, (0, 0, 0), 0.55));
                    }
                }
                1 if rim > 4 && (y % 4) < 2 => t = 0.12,
                2 if rim > 3 && (dx.abs() < 1.2 || dy.abs() < 1.2) => {
                    color = Some(if d < size as f32 * 0.14 {
                        (255, 255, 255)
                    } else {
                        palette.accent
                    });
                }
                3 if rim > 4 => t = if (x + y) % 8 < 4 { 0.5 } else { 0.2 },
                _ => {}
            }
            if corner - cut < 5 && rim > 1 && (x % 5 == 2) && (y % 5 == 2) {
                color = Some(palette.accent);
            }
            picture.set(x, y, color.unwrap_or_else(|| ramp.shade(t, 0, 0)));
        }
    }
    picture
}

fn cubes(size: usize, rng: &mut Rng, palette: &Palette) -> Picture {
    let mut picture: Picture = Picture::new(size, size);
    let count: usize = if size > 30 { 11 } else { 5 };
    let mut spots: Vec<(f32, f32, f32)> = (0..count)
        .map(|_: usize| {
            let side: f32 = size as f32
                * if size > 30 {
                    0.1 + rng.unit() * 0.07
                } else {
                    0.15 + rng.unit() * 0.08
                };
            let spread: Vec2 = from_angle(rng.unit() * TAU) * (rng.unit().sqrt() * (size as f32 * 0.5 - side * 1.9));
            (size as f32 / 2.0 + spread.x, size as f32 / 2.0 + spread.y, side)
        })
        .collect();
    spots.sort_by(|a: &(f32, f32, f32), b: &(f32, f32, f32)| a.1.total_cmp(&b.1));
    for (cx, cy, side) in spots {
        let lamp: bool = rng.unit() < 0.25;
        for y in 0..size {
            for x in 0..size {
                let (dx, dy): (f32, f32) =
                    ((x as f32 + 0.5 - cx) / (side * 1.75), (y as f32 + 0.5 - cy) / (side * 2.0));
                if dx.abs() > 1.0 {
                    continue;
                }
                let slant: f32 = dx.abs() * 0.5;
                let top: bool = dy >= -1.0 + slant && dy < -slant;
                let wall: bool = dy >= -slant && dy < 1.0 - slant;
                let t: f32 = if top {
                    0.88
                } else if dx < 0.0 {
                    0.5
                } else {
                    0.22
                };
                if top || wall {
                    let seam: bool = wall && dx.abs() < 0.06;
                    let color: Rgb = if lamp && top {
                        palette.accent
                    } else {
                        palette.rock.shade(t - if seam { 0.15 } else { 0.0 }, 0, 0)
                    };
                    picture.set(x as i32, y as i32, color);
                }
            }
        }
    }
    picture
}

/// How a kind of enemy is put together: how much of its picture its body takes
/// up, how many legs, horns and eyes it has, and whether it shows its teeth.
struct Plan {
    body:  (f32, f32),
    legs:  usize,
    horns: usize,
    eyes:  Eyes,
    teeth: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Eyes {
    Pair,
    Single,
    Cross,
    Many,
}

impl Plan {
    fn of(kind: EnemyKind) -> Self {
        let (body, legs, horns, eyes, teeth): ((f32, f32), usize, usize, Eyes, bool) = match kind {
            EnemyKind::Skitter => ((0.78, 0.74), 2, 0, Eyes::Pair, false),
            EnemyKind::Spitter => ((0.88, 0.8), 1, 1, Eyes::Pair, false),
            EnemyKind::Burster => ((0.95, 0.9), 0, 2, Eyes::Pair, false),
            EnemyKind::Behemoth => ((0.9, 0.78), 2, 0, Eyes::Pair, true),
            EnemyKind::Amoeba => ((1.0, 0.95), 0, 0, Eyes::Pair, false),
            EnemyKind::Spore => ((1.0, 1.0), 0, 0, Eyes::Single, false),
            EnemyKind::Gorer => ((0.84, 0.76), 1, 2, Eyes::Pair, true),
            EnemyKind::Gazer => ((1.0, 1.0), 0, 0, Eyes::Single, false),
            EnemyKind::Mender => ((0.95, 0.9), 1, 0, Eyes::Cross, false),
            EnemyKind::Pylon => ((0.55, 1.0), 1, 0, Eyes::Cross, false),
            EnemyKind::Egg => ((0.95, 1.0), 0, 0, Eyes::Many, false),
            EnemyKind::Overlord => ((0.72, 0.72), 2, 2, Eyes::Pair, true),
            EnemyKind::Hive => ((0.95, 0.86), 3, 0, Eyes::Many, false),
            EnemyKind::Reaper => ((0.78, 0.8), 3, 1, Eyes::Pair, true),
            EnemyKind::Warden => ((0.82, 0.82), 4, 4, Eyes::Single, false),
            EnemyKind::Nemesis => ((0.74, 0.74), 3, 3, Eyes::Many, true),
            EnemyKind::Twin => ((0.86, 0.78), 3, 2, Eyes::Pair, true),
            EnemyKind::Leviathan => ((0.92, 0.86), 0, 1, Eyes::Pair, true),
        };
        Self {
            body,
            legs,
            horns,
            eyes,
            teeth,
        }
    }
}

/// An enemy made up from scratch, as two frames of crawling and a white
/// silhouette. Its eyes are always the color of its kind.
fn creature(kind: EnemyKind, (width, height): (usize, usize), rng: &mut Rng, palette: &Palette) -> [Picture; 3] {
    let plan: Plan = Plan::of(kind);
    let big: bool = kind.is_boss();
    let hue: f32 = [palette.hue, palette.second, palette.glow][rng.index(3)] + rng.signed() * 0.06;
    let ramp: Ramp = Ramp::new(hue, 0.45 + rng.unit() * 0.35, 0.22, if big { 0.95 } else { 1.0 }, 5);
    let noise: Noise = Noise((rng.unit() * 1e9) as u64);
    let boxy: f32 = [1.3, 2.0, 2.0, 2.6, 4.0][rng.index(5)];
    let eye: Rgb = kind.stats().color;
    let mid: f32 = (width as f32 - 1.0) / 2.0;
    let legs: Vec<(f32, f32)> = (0..plan.legs)
        .map(|i: usize| {
            (
                0.25 + (i as f32 + rng.unit() * 0.6) * 0.95 / plan.legs as f32,
                0.8 + rng.unit() * 0.5,
            )
        })
        .collect();
    let horns: Vec<(f32, f32)> = (0..plan.horns)
        .map(|i: usize| {
            (
                -0.45 - (i as f32 + rng.unit() * 0.5) * 0.95 / plan.horns as f32,
                0.9 + rng.unit() * 0.5,
            )
        })
        .collect();
    let marks: usize = rng.index(3);
    let lumps: f32 = 0.12 + rng.unit() * 0.22;
    let middle: f32 = match (plan.legs > 0, plan.horns > 0) {
        (true, false) => 0.5 * plan.body.1,
        (false, true) => 1.0 - 0.5 * plan.body.1,
        _ => 0.5,
    } * (height as f32 - 1.0);

    let frame = |step: usize| -> Picture {
        let mut picture: Picture = Picture::new(width, height);
        let (rx, ry): (f32, f32) = (plan.body.0 * width as f32 / 2.0, plan.body.1 * height as f32 / 2.0);
        for y in 0..height {
            for x in 0..width {
                let (dx, dy): (f32, f32) = ((x as f32 - mid).abs() / rx, (y as f32 - middle) / ry);
                let wobble: f32 =
                    1.0 + (noise.at([dx * 2.0 + 3.0, dy * 2.0 + 3.0, step as f32 * 0.15], FOREVER) - 0.5) * 2.0 * lumps;
                if dx.powf(boxy) + dy.abs().powf(boxy) < wobble {
                    picture.set(x as i32, y as i32, ramp.0[2]);
                }
            }
        }

        let swing = |i: usize| -> f32 { if (i + step).is_multiple_of(2) { 0.0 } else { 0.28 } };
        for (i, (angle, reach)) in legs.iter().chain(&horns).enumerate() {
            let dir: Vec2 = from_angle(angle + if i < legs.len() { swing(i) } else { 0.0 });
            let length: f32 = reach * width.max(height) as f32 * 0.62;
            let thick: f32 = if big { width as f32 * 0.085 } else { 0.5 };
            for at in 0..(length * 3.0) as usize {
                let along: f32 = at as f32 / 3.0;
                let fat: f32 = thick * (1.0 - along / length * 0.75);
                let bend: f32 = (along / length).powi(2) * length * if i < legs.len() { 0.25 } else { -0.2 };
                for side in [-1.0, 1.0] {
                    let spot: Vec2 = Vec2::new(mid + side * dir.x * along, middle + dir.y * along + bend);
                    let wide: i32 = fat.ceil() as i32 - 1;
                    for oy in -wide..=wide {
                        for ox in -wide..=wide {
                            let (px, py): (i32, i32) = (spot.x.round() as i32 + ox, spot.y.round() as i32 + oy);
                            if !picture.solid(px, py) {
                                picture.set(px, py, ramp.0[2]);
                            }
                        }
                    }
                }
            }
        }

        let shape: Picture = picture.clone();
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                if !shape.solid(x, y) {
                    continue;
                }
                let dx: f32 = (x as f32 - mid).abs() / rx;
                let dy: f32 = (y as f32 - middle) / ry;
                let mark: bool = match marks {
                    0 => noise.at([dx * 3.0 + 30.0, dy * 3.0 + 30.0, 5.0], FOREVER) > 0.66,
                    1 => ((dy + 2.0) * if big { 6.0 } else { 2.6 }).fract() < 0.3,
                    _ => (dx * if big { 5.0 } else { 2.2 } + dy * 0.8 + 4.0).fract() < 0.26,
                };
                let shade: usize = match () {
                    _ if !shape.solid(x, y - 1) => 4,
                    _ if !shape.solid(x, y + 1) => 0,
                    _ if !shape.solid(x + 1, y) && x as f32 > mid => 1,
                    _ if !shape.solid(x - 1, y) && (x as f32) < mid => 3,
                    _ if mark => 1,
                    _ if big && dy < -0.35 => 3,
                    _ => 2,
                };
                picture.set(x, y, ramp.0[shade]);
            }
        }
        look(&mut picture, &plan, big, (mid, middle, rx, ry), eye, &ramp);
        picture
    };

    let (first, second): (Picture, Picture) = (frame(0), frame(1));
    let white: Picture = first.silhouette();
    [first, second, white]
}

/// Gives a creature its eyes and teeth.
fn look(
    picture: &mut Picture,
    plan: &Plan,
    big: bool,
    (mid, middle, rx, ry): (f32, f32, f32, f32),
    eye: Rgb,
    ramp: &Ramp,
) {
    let ball = |picture: &mut Picture, cx: f32, cy: f32, radius: f32| {
        let reach: i32 = radius.ceil() as i32 + 1;
        for oy in -reach..=reach {
            for ox in -reach..=reach {
                let (x, y): (i32, i32) = ((cx + ox as f32).round() as i32, (cy + oy as f32).round() as i32);
                let d: f32 = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                let color: Rgb = match d {
                    d if d > radius + 0.9 => continue,
                    d if d > radius => ramp.0[0],
                    d if d < radius * 0.38 && radius > 1.0 => (10, 6, 14),
                    _ => eye,
                };
                if picture.solid(x, y) {
                    picture.set(x, y, color);
                }
            }
        }
        if radius > 1.6 {
            picture.set(
                (cx - radius * 0.5).round() as i32,
                (cy - radius * 0.5).round() as i32,
                (255, 255, 255),
            );
        }
    };

    let spot: f32 = if big { rx.min(ry) * 0.24 } else { 0.6 };
    match plan.eyes {
        Eyes::Single => ball(picture, mid, middle, (rx.min(ry) * 0.5).max(1.1)),
        Eyes::Pair if !big => {
            let (left, top): (i32, i32) =
                ((mid - (rx * 0.5).max(1.5)).round() as i32, (middle - ry * 0.35).round() as i32);
            let right: i32 = (2.0 * mid) as i32 - left;
            for (inner, outer) in [(left + 1, left), (right - 1, right)] {
                for y in top..top + 2 {
                    picture.set(inner, y, eye);
                    picture.set(outer, y, eye);
                }
                picture.set(outer, top, mix(eye, (255, 255, 255), 0.65));
                picture.set(inner, top + 1, (16, 8, 20));
            }
        }
        Eyes::Pair => {
            for side in [-1.0, 1.0] {
                ball(picture, mid + side * rx * 0.45, middle - ry * 0.15, spot);
            }
        }
        Eyes::Cross => {
            let reach: i32 = (rx.min(ry) * 0.6).round().max(1.0) as i32;
            for i in -reach..=reach {
                picture.set(mid.round() as i32 + i, middle.round() as i32, eye);
                picture.set(mid.round() as i32, middle.round() as i32 + i, eye);
            }
        }
        Eyes::Many => {
            let spots: &[(f32, f32)] = &[(0.0, -0.1), (0.48, -0.4), (-0.48, -0.4), (0.5, 0.22), (-0.5, 0.22)];
            for (i, (x, y)) in spots.iter().enumerate() {
                let size: f32 = if !big {
                    0.5
                } else if i == 0 {
                    spot * 1.3
                } else {
                    spot * 0.75
                };
                ball(picture, mid + x * rx, middle + y * ry, size);
            }
        }
    }

    if plan.teeth {
        let wide: i32 = (rx * 0.55) as i32;
        let y: i32 = (middle + ry * 0.48).round() as i32;
        let tall: i32 = if big { 3 } else { 1 };
        for ox in -wide..=wide {
            for oy in 0..tall {
                let (x, y): (i32, i32) = (mid.round() as i32 + ox, y + oy);
                let tooth: bool = big && ox.rem_euclid(3) != 1 && (oy == 0 || (oy == 2 && ox.rem_euclid(3) == 0));
                if picture.solid(x, y) {
                    picture.set(x, y, if tooth { (240, 235, 225) } else { (14, 8, 18) });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const SIZES: [(usize, usize); 16] = [(12, 9); 16];

    #[test]
    fn places_look_the_same_every_time_and_like_no_other() {
        let scenes: Vec<Scene> = (0..6).map(|seed: u64| Scene::new(seed, &SIZES)).collect();
        assert!(Scene::new(2, &SIZES).planet == scenes[2].planet);

        for (i, scene) in scenes.iter().enumerate() {
            assert_eq!(scene.palette.accent, accent(i as u64));
            assert!(scenes[i + 1..].iter().all(|other: &Scene| other.nebula != scene.nebula));
            for picture in [&scene.nebula, &scene.planet]
                .into_iter()
                .chain(scene.rocks.iter().flatten())
            {
                let drawn: usize = picture.pixels.iter().filter(|p: &&[u8; 4]| p[3] > 0).count();
                assert!(drawn > picture.pixels.len() / 12);
            }
        }
    }

    #[test]
    fn enemies_keep_their_size_and_eyes_and_can_be_told_apart() {
        let sizes: Vec<(usize, usize)> = EnemyKind::ALL
            .map(|kind: EnemyKind| (kind.stats().size as usize / 3, kind.stats().size as usize / 3))
            .into();
        for seed in 0..40 {
            let mut rng: Rng = Rng::new(seed);
            let palette: Palette = Palette::new(&mut rng);
            let mut seen: HashSet<Vec<[u8; 4]>> = HashSet::new();
            for (kind, size) in EnemyKind::ALL.into_iter().zip(&sizes) {
                let [walk, step, hit]: [Picture; 3] = creature(kind, *size, &mut rng, &palette);
                let (r, g, b): Rgb = kind.stats().color;
                for frame in [&walk, &step] {
                    assert_eq!((frame.width, frame.height), *size);
                    assert!(frame.pixels.contains(&[r, g, b, 255]), "{kind:?} of {seed} has no eyes");
                }
                assert!(hit.pixels.iter().all(|p: &[u8; 4]| p[3] == 0 || *p == [255; 4]));
                assert!(seen.insert(walk.pixels), "{kind:?} of {seed} looks like another");
            }
        }
    }

    #[test]
    fn names_are_pronounceable_and_many() {
        let names: HashSet<String> = (0..500).map(name).collect();
        assert!(names.len() > 400);
        assert!(names.iter().all(|n: &String| n.len() < 20 && n.contains(' ')));
    }

    #[test]
    fn pictures_make_well_formed_files() {
        let picture: Picture = Picture::new(300, 100);
        let file: Vec<u8> = picture.png();
        assert!(file.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(file[16..24], [0, 0, 1, 44, 0, 0, 0, 100]);
        assert!(file.ends_with(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]));
    }
}

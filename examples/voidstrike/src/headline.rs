use redixel::prelude::{Color, Layer, Vec2};

use crate::{
    common::{PIXEL, Rgb, VIEW_SIZE, opaque},
    font::Style,
    view::{Canvas, NUDGE, snapped},
};

/// Where headlines are drawn: under the interface, so that unlike it they glow.
pub const LAYER: Layer = Layer(990);

/// How long a letter takes to drop into place, and how far behind the last one
/// it is, in seconds.
const DROP_TIME: f32 = 0.28;
const DROP_STAGGER: f32 = 0.05;
const DROP_HEIGHT: f32 = 90.0;

/// How tall the rows letters are drawn in are.
const ROW: f32 = PIXEL / 2.0;

/// How fast the gleam crosses the letters, and how far before it comes back.
const GLEAM_SPEED: f32 = 700.0;
const GLEAM_PERIOD: f32 = 2600.0;
const GLEAM_WIDTH: f32 = 24.0;

/// A few words in big, shiny letters across the middle of the screen.
pub struct Headline<'a> {
    text:  &'a str,
    y:     f32,
    style: Style,
    color: Rgb,
    alpha: f32,
    pace:  f32,
}

impl<'a> Headline<'a> {
    pub fn new(text: &'a str, y: f32, style: Style, color: Rgb) -> Self {
        Self {
            text,
            y,
            style,
            color,
            alpha: 1.0,
            pace: DROP_STAGGER,
        }
    }

    /// The same, but see-through.
    pub fn faded(self, alpha: f32) -> Self {
        Self { alpha, ..self }
    }

    /// The same, but with its letters that many seconds behind one another.
    pub fn paced(self, pace: f32) -> Self {
        Self { pace, ..self }
    }

    /// Draws it, leaving the interface selected. `age` is how long it has been
    /// there, in seconds, as its letters drop into place one by one; `time` is
    /// any running clock, for what keeps moving afterwards.
    pub fn draw(&self, canvas: &mut Canvas, age: f32, time: f32) {
        let letters: Vec<(char, Vec2)> = self.letters(age, time);
        let dot: f32 = self.style.dot();
        let depth: f32 = (dot * 0.6 / ROW).round() * ROW;
        let dark: Color = opaque(self.color).lerp(Color::BLACK, 0.88).with_alpha(self.alpha);
        let outline: Color = Color::rgba(0.0, 0.0, 0.0, self.alpha);

        canvas.layer(LAYER);
        for &(c, corner) in &letters {
            for cell in self.style.dots(c) {
                let pos: Vec2 = corner + cell - Vec2::splat(PIXEL);
                let size: Vec2 = Vec2::splat(dot + 2.0 * PIXEL) + Vec2::Y * depth;
                canvas.rect(pos, size, outline);
            }
        }
        let wide: f32 = self.style.columns() as f32 * dot;
        for &(c, corner) in &letters {
            for (y, bits) in rows(self.style, c) {
                let pos: Vec2 = corner + Vec2::Y * ((y + 1) as f32 * dot);
                canvas.letter_row(bits, pos, Vec2::new(wide, depth), dark);
            }
        }
        for &(c, corner) in &letters {
            for (y, bits) in rows(self.style, c) {
                self.draw_row(canvas, corner, (y, bits), time);
            }
        }
        canvas.layer(Layer::UI);
    }

    /// Each letter and where its top-left corner is by now.
    fn letters(&self, age: f32, time: f32) -> Vec<(char, Vec2)> {
        let start: f32 = (VIEW_SIZE.x - self.style.width(self.text)) / 2.0;

        self.text
            .chars()
            .enumerate()
            .filter_map(|(i, c): (usize, char)| {
                let fallen: f32 = ((age - i as f32 * self.pace) / DROP_TIME).min(1.0);
                let bob: f32 = (time * 3.5 - i as f32 * 0.8).sin() * PIXEL;
                let height: f32 = (1.0 - overshoot(fallen)) * DROP_HEIGHT;
                let x: f32 = start + i as f32 * self.style.advance();
                (fallen > 0.0).then(|| (c, snapped(Vec2::new(x, self.y - height + bob))))
            })
            .collect()
    }

    /// Draws the row `y` of the letter at `corner`, lit as `bits` say, a strip
    /// at a time, with the gleam on the dots it is crossing.
    fn draw_row(&self, canvas: &mut Canvas, corner: Vec2, (y, bits): (usize, u8), time: f32) {
        let (dot, columns): (f32, usize) = (self.style.dot(), self.style.columns());
        let sweep: f32 = (time * GLEAM_SPEED) % GLEAM_PERIOD;

        for strip in 0..(dot / ROW) as usize {
            let top: f32 = y as f32 * dot + strip as f32 * ROW;
            let pos: Vec2 = corner + Vec2::Y * top;
            let gleam: u8 = (0..columns)
                .filter(|&x: &usize| (pos.x + x as f32 * dot + pos.y * 0.6 - sweep).abs() < GLEAM_WIDTH)
                .fold(0, |lit: u8, x: usize| lit | (1 << (columns - 1 - x)));
            let size: Vec2 = Vec2::new(columns as f32 * dot, ROW);
            let shade: Color = chrome(opaque(self.color), top / self.style.height());
            canvas.letter_row(bits & !gleam, pos, size, shade.with_alpha(self.alpha));
            canvas.letter_row(bits & gleam, pos, size, Color::WHITE.with_alpha(self.alpha));
        }
    }
}

/// Draws a line of shiny letters that stay put, from its top-left corner.
pub fn draw_shiny(canvas: &mut Canvas, text: &str, pos: Vec2, style: Style, color: Rgb) {
    let dot: f32 = style.dot();
    let start: Vec2 = snapped(pos) + Vec2::splat(NUDGE);

    let wide: f32 = style.columns() as f32 * dot;
    for (i, c) in text.chars().enumerate() {
        let corner: Vec2 = start + Vec2::X * (i as f32 * style.advance());
        canvas.letter(style, c, corner + Vec2::splat(ROW), Color::BLACK);
        for (y, bits) in rows(style, c) {
            for strip in 0..(dot / ROW) as usize {
                let top: f32 = y as f32 * dot + strip as f32 * ROW;
                let shade: Color = chrome(opaque(color), top / style.height());
                canvas.letter_row(bits, corner + Vec2::Y * top, Vec2::new(wide, ROW), shade);
            }
        }
    }
}

/// Each row of `c` with any dots lit, from the top, and which are, in the face
/// of `style`: the larger one, as rows are only drawn of it.
fn rows(style: Style, c: char) -> impl Iterator<Item = (usize, u8)> {
    debug_assert!(style != Style::Tiny, "only the larger face is drawn a row at a time");
    style
        .glyph(c)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter(|&(_, bits): &(usize, u8)| bits != 0)
}

/// The shade of polished metal of the given color, from the top of a letter at
/// 0 to its bottom at 1: sky, a bright horizon, then the ground.
fn chrome(color: Color, down: f32) -> Color {
    if down < 0.45 {
        Color::WHITE.lerp(color, down / 0.45)
    } else if down < 0.55 {
        Color::WHITE
    } else {
        color.lerp(Color::BLACK, 0.5).lerp(color, (down - 0.55) / 0.45)
    }
}

/// Goes from 0 to 1 as `t` does, but past 1 and back just before the end.
fn overshoot(t: f32) -> f32 {
    let left: f32 = t - 1.0;
    1.0 + 2.7 * left * left * left + 1.7 * left * left
}

/// Draws a pair of lines shooting out sideways from under a headline.
pub fn draw_rule(canvas: &mut Canvas, y: f32, color: Rgb, alpha: f32, age: f32) {
    let reach: f32 = (age * 1200.0).min(240.0);
    let mid: f32 = VIEW_SIZE.x / 2.0;
    let color: Color = opaque(color).with_alpha(alpha);
    canvas.rect(Vec2::new(mid - reach, y), Vec2::new(2.0 * reach, PIXEL), color);
    for side in [-1.0, 1.0] {
        canvas.square(Vec2::new(mid + side * reach, y + PIXEL / 2.0), 3.0 * PIXEL, color);
    }
}

/// Draws a band of hazard stripes across the screen, sliding along.
pub fn draw_hazard(canvas: &mut Canvas, y: f32, slide: f32, alpha: f32) {
    const HEIGHT: f32 = 24.0;
    const STRIDE: f32 = 54.0;

    let (left, right): (f32, f32) = (-VIEW_SIZE.x, 2.0 * VIEW_SIZE.x);
    canvas.rect(
        Vec2::new(left, y),
        Vec2::new(right - left, HEIGHT),
        Color::rgba(0.0, 0.0, 0.0, alpha * 0.8),
    );
    let mut x: f32 = left + slide.rem_euclid(STRIDE);
    while x < right {
        let (top, bottom): (Vec2, Vec2) = (Vec2::new(x + HEIGHT, y + PIXEL), Vec2::new(x, y + HEIGHT - PIXEL));
        canvas.line(top, bottom, 15.0, Color::rgba(1.0, 0.12, 0.08, alpha));
        x += STRIDE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_drop_in_one_by_one_and_land_in_place() {
        let clear: Headline = Headline::new("CLEAR!", 200.0, Style::Large, (255, 255, 255));
        assert!(clear.letters(0.0, 0.0).is_empty());

        let halfway: usize = clear.letters(0.12, 0.0).len();
        assert!((1..6).contains(&halfway));

        let landed: Vec<(char, Vec2)> = clear.letters(5.0, 0.0);
        assert_eq!(landed.len(), 6);
        assert!(
            landed
                .iter()
                .all(|(_, pos): &(char, Vec2)| (pos.y - 200.0).abs() <= 2.0 * PIXEL)
        );
    }

    #[test]
    fn the_biggest_headlines_fit_the_screen() {
        for (text, style) in [
            ("VOIDSTRIKE", Style::Huge),
            ("GAME OVER", Style::Large),
            ("WAVE 9999", Style::Large),
        ] {
            assert!(style.width(text) < VIEW_SIZE.x - 40.0, "{text}");
        }
    }
}

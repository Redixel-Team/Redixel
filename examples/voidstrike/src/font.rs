use redixel::prelude::{TextureRegion, Vec2};

use crate::{common::PIXEL, genesis::Picture};

/// Rows in a letter of the larger face; the smaller one leaves the last blank.
const ROWS: usize = 7;

/// How the letters lie in the font's sheet: in rows of this many, by their
/// codes from the space on, a pixel apart; the larger face, then the smaller,
/// then the rows a letter of the larger face can have, by the bits lit in them.
const SHEET_COLUMNS: u32 = 16;
const TINY_TOP: u32 = 48;
const ROWS_TOP: u32 = 84;

/// Where the letter `c` of the face of `style` lies in the font's sheet.
pub fn letter_cell(style: Style, c: char) -> TextureRegion {
    let (columns, rows): (u32, u32) = (style.columns() as u32, style.rows() as u32);
    let top: u32 = if style == Style::Tiny { TINY_TOP } else { 0 };
    let index: u32 = (c as u32).saturating_sub(' ' as u32);
    TextureRegion::new(
        index % SHEET_COLUMNS * (columns + 1),
        top + index / SHEET_COLUMNS * (rows + 1),
        columns,
        rows,
    )
}

/// Where a row of a letter of the larger face, lit as `bits` say, lies in the
/// font's sheet.
pub fn row_cell(bits: u8) -> TextureRegion {
    let index: u32 = u32::from(bits).saturating_sub(1);
    TextureRegion::new(index % SHEET_COLUMNS * 6, ROWS_TOP + index / SHEET_COLUMNS * 2, 5, 1)
}

/// How text looks: which of the two faces, and how many game pixels each dot
/// of it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Fine,
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
}

impl Style {
    /// How many arena units a dot covers.
    pub fn dot(self) -> f32 {
        PIXEL
            * match self {
                Style::Fine => 0.5,
                Style::Tiny | Style::Small => 1.0,
                Style::Medium => 1.5,
                Style::Large => 2.5,
                Style::Huge => 4.0,
            }
    }

    /// Columns in a letter, the leftmost in the highest bit.
    pub fn columns(self) -> usize {
        if self == Style::Tiny { 3 } else { 5 }
    }

    /// How tall a line is, in arena units.
    pub fn height(self) -> f32 {
        let rows: usize = if self == Style::Tiny { 5 } else { ROWS };
        rows as f32 * self.dot()
    }

    /// How far apart two letters start, in arena units.
    pub fn advance(self) -> f32 {
        (self.columns() + 1) as f32 * self.dot()
    }

    /// How wide `text` is, in arena units.
    pub fn width(self, text: &str) -> f32 {
        (text.chars().count() as f32 * self.advance() - self.dot()).max(0.0)
    }

    /// Breaks `text` into lines no wider than `width`, between words.
    pub fn wrap(self, text: &str, width: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(' ') {
            match lines.last_mut() {
                Some(line) if self.width(line) + self.width(word) + 2.0 * self.advance() <= width => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.into()),
            }
        }
        lines
    }

    /// Where each lit dot of `c` is, from the letter's top-left corner, in arena
    /// units. None if the face lacks it.
    pub fn dots(self, c: char) -> impl Iterator<Item = Vec2> {
        let rows: [u8; ROWS] = self.glyph(c).unwrap_or_default();
        let (columns, dot): (usize, f32) = (self.columns(), self.dot());

        (0..ROWS * columns)
            .map(move |i: usize| (i % columns, i / columns))
            .filter(move |&(x, y): &(usize, usize)| rows[y] & (1 << (columns - 1 - x)) != 0)
            .map(move |(x, y): (usize, usize)| Vec2::new(x as f32, y as f32) * dot)
    }

    /// The bitmap of `c` as a picture, a pixel for each dot, as tall as the
    /// face's letters are: `None` if the face lacks it or it has no dots.
    pub fn picture(self, c: char) -> Option<Picture> {
        let rows: [u8; ROWS] = self
            .glyph(c)
            .filter(|rows: &[u8; ROWS]| rows.iter().any(|r: &u8| *r != 0))?;
        let (width, height): (usize, usize) = (self.columns(), self.rows());
        let pixels: Vec<[u8; 4]> = (0..width * height)
            .map(|i: usize| {
                let lit: bool = rows[i / width] & (1 << (width - 1 - i % width)) != 0;
                if lit { [255; 4] } else { [0; 4] }
            })
            .collect();
        Some(Picture { width, height, pixels })
    }

    /// How many rows its letters take up.
    pub fn rows(self) -> usize {
        if self == Style::Tiny { 5 } else { ROWS }
    }

    /// The bitmap of `c`, one byte per row, or `None` if the face lacks it.
    pub fn glyph(self, c: char) -> Option<[u8; ROWS]> {
        let c: char = c.to_ascii_uppercase();
        if self != Style::Tiny {
            return large_glyph(c);
        }

        let mut rows: [u8; ROWS] = [0; ROWS];
        rows[..5].copy_from_slice(&tiny_glyph(c)?);
        Some(rows)
    }
}

fn tiny_glyph(c: char) -> Option<[u8; 5]> {
    Some(match c {
        ' ' => [0, 0, 0, 0, 0],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 6, 3],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 2, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [6, 1, 2, 4, 7],
        '3' => [6, 1, 2, 1, 6],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 6, 1, 6],
        '6' => [3, 4, 6, 5, 2],
        '7' => [7, 1, 2, 2, 2],
        '8' => [2, 5, 2, 5, 2],
        '9' => [2, 5, 3, 1, 6],
        ',' => [0, 0, 0, 2, 4],
        '.' => [0, 0, 0, 0, 2],
        ':' => [0, 2, 0, 2, 0],
        '!' => [2, 2, 2, 0, 2],
        '?' => [6, 1, 2, 0, 2],
        '+' => [0, 2, 7, 2, 0],
        '-' => [0, 0, 7, 0, 0],
        '%' => [5, 1, 2, 4, 5],
        '/' => [1, 1, 2, 4, 4],
        '<' => [1, 2, 4, 2, 1],
        '>' => [4, 2, 1, 2, 4],
        '(' => [1, 2, 2, 2, 1],
        ')' => [4, 2, 2, 2, 4],
        _ => return None,
    })
}

fn large_glyph(c: char) -> Option<[u8; ROWS]> {
    Some(match c {
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x0C, 0x04, 0x08],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '/' => [0x00, 0x01, 0x02, 0x04, 0x08, 0x10, 0x00],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::THEMES,
        enemy::WaveEvent,
        ship::Ship,
        upgrade::{Info, Upgrade},
        weapon::WeaponType,
    };

    #[test]
    fn both_faces_cover_letters_digits_and_every_data_driven_text() {
        let mut text: String = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 /!+-%:,.<>()".into();
        for upgrade in Upgrade::ALL {
            let info: Info = upgrade.info();
            text.push_str(info.name);
            text.push_str(info.description);
        }
        for ship in Ship::ALL {
            text.push_str(ship.name());
            text.push_str(ship.summary());
            text.push_str(ship.ability());
        }
        for weapon in WeaponType::ALL {
            text.push_str(weapon.name());
            text.push_str(weapon.charged_name());
        }
        for event in [
            WaveEvent::Swarm,
            WaveEvent::Elite,
            WaveEvent::Asteroids,
            WaveEvent::Boss,
        ] {
            text.push_str(event.name().unwrap_or_default());
        }
        for theme in THEMES {
            text.push_str(theme.name);
        }

        for c in text.chars() {
            assert!(Style::Tiny.glyph(c).is_some(), "no tiny glyph for {c:?}");
            assert!(Style::Small.glyph(c).is_some(), "no large glyph for {c:?}");
        }
    }

    /// Where the font's sheet is kept.
    fn sheet_file() -> String {
        format!("{}/assets/atlas/font.png", env!("CARGO_MANIFEST_DIR"))
    }

    /// Every letter and every row, each where [`letter_cell`] and [`row_cell`]
    /// say it lies.
    fn sheet() -> Picture {
        let (width, height): (usize, usize) = (96, 88);
        let mut sheet: Picture = Picture {
            width,
            height,
            pixels: vec![[0; 4]; width * height],
        };
        let mut paste = |picture: &Picture, cell: TextureRegion| {
            assert_eq!((picture.width, picture.height), (cell.width as usize, cell.height as usize));
            for y in 0..picture.height {
                for x in 0..picture.width {
                    let at: usize = (cell.y as usize + y) * width + cell.x as usize + x;
                    sheet.pixels[at] = picture.pixels[y * picture.width + x];
                }
            }
        };
        for (style, c, picture) in letters() {
            paste(&picture, letter_cell(style, c));
        }
        for bits in 1..32 {
            paste(&row_picture(bits), row_cell(bits));
        }
        sheet
    }

    /// A row of `bits`, the leftmost dot in the highest of five.
    fn row_picture(bits: u8) -> Picture {
        let pixels: Vec<[u8; 4]> = (0..5)
            .map(|x: u8| if bits & (16 >> x) != 0 { [255; 4] } else { [0; 4] })
            .collect();
        Picture {
            width: 5,
            height: 1,
            pixels,
        }
    }

    /// Every letter there is a picture of, in each face.
    fn letters() -> Vec<(Style, char, Picture)> {
        [Style::Small, Style::Tiny]
            .into_iter()
            .flat_map(|style: Style| {
                (' '..='~').filter_map(move |c: char| style.picture(c).map(|p: Picture| (style, c, p)))
            })
            .filter(|&(_, c, _): &(Style, char, Picture)| !c.is_ascii_lowercase())
            .collect()
    }

    #[test]
    #[ignore = "writes the font's sheet out anew from its bitmaps"]
    fn write_the_font_sheet() {
        std::fs::write(sheet_file(), sheet().png()).unwrap();
    }

    #[test]
    fn the_font_sheet_is_its_letters_dot_for_dot() {
        assert!(std::fs::read(sheet_file()).unwrap_or_default() == sheet().png());
    }

    #[test]
    fn no_two_cells_of_the_font_sheet_overlap() {
        let mut cells: Vec<TextureRegion> = letters()
            .into_iter()
            .map(|(style, c, _): (Style, char, Picture)| letter_cell(style, c))
            .chain((1..32).map(row_cell))
            .collect();
        let overlap = |a: &TextureRegion, b: &TextureRegion| -> bool {
            a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
        };
        while let Some(cell) = cells.pop() {
            assert!(cell.x + cell.width <= 96 && cell.y + cell.height <= 88, "{cell:?}");
            assert!(cells.iter().all(|other: &TextureRegion| !overlap(&cell, other)), "{cell:?}");
        }
    }

    #[test]
    fn wrapping_keeps_every_word_and_the_width() {
        let text: &str = "CRITICALS DOUBLE THE DAMAGE AND HURT NEIGHBORS";
        for width in [150.0, 200.0, 400.0, 900.0] {
            let lines: Vec<String> = Style::Tiny.wrap(text, width);
            assert_eq!(lines.join(" "), text);
            assert!(lines.iter().all(|l: &String| Style::Tiny.width(l) <= width));
        }
    }

    #[test]
    fn text_width_leaves_no_trailing_gap() {
        assert_eq!(Style::Small.width(""), 0.0);
        assert_eq!(Style::Small.width("A"), 5.0 * PIXEL);
        assert_eq!(Style::Small.width("AB"), 11.0 * PIXEL);
        assert_eq!(Style::Tiny.width("AB"), 7.0 * PIXEL);
    }
}

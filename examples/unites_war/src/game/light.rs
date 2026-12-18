//! The light a stage casts on what stands in it. The armies, towers and
//! projectiles are rendered once, in daylight; at night they are multiplied
//! by the moon's colour so they sit in the scene instead of glowing on it.
//! The light holds only while the world is drawn (see `Scope`), so the
//! interface, cards and portraits keep their own colours.

use std::cell::Cell;

use super::*;

thread_local! {
    static LIGHT: Cell<Color> = const { Cell::new(Color::WHITE) };
}

/// The current light, white outside a lit scene.
pub(super) fn tint() -> Color {
    LIGHT.with(Cell::get)
}

/// `color` as seen under the current light; alpha is kept.
pub(super) fn lit(color: Color) -> Color {
    let light = tint();
    Color::rgba(color.r * light.r, color.g * light.g, color.b * light.b, color.a)
}

/// Sets the light until dropped, then restores the one before it.
pub(super) struct Scope(Color);

impl Scope {
    pub(super) fn new(light: Color) -> Self {
        Self(LIGHT.with(|cell| cell.replace(light)))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        LIGHT.with(|cell| cell.set(self.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_lights_only_while_it_lives() {
        assert_eq!(tint(), Color::WHITE);
        {
            let _night = Scope::new(Color::rgba(0.5, 0.5, 1.0, 1.0));
            let seen = lit(Color::rgba(1.0, 0.8, 0.4, 0.5));
            assert_eq!(seen, Color::rgba(0.5, 0.4, 0.4, 0.5));
            {
                let _inner = Scope::new(Color::WHITE);
                assert_eq!(tint(), Color::WHITE);
            }
            assert_eq!(tint(), Color::rgba(0.5, 0.5, 1.0, 1.0));
        }
        assert_eq!(tint(), Color::WHITE);
        assert_eq!(lit(Color::WHITE), Color::WHITE);
    }
}

use redixel::prelude::{Color, Touch, TouchId, TouchPhase, Vec2};

use crate::{
    art::Art,
    common::{PIXEL, Rgb, opaque},
    font::Style,
    upgrade::Upgrade,
    view::{Bounds, Canvas},
    weapon::WeaponType,
};

/// How far a stick's knob goes from where the thumb came down.
pub const REACH: f32 = 90.0;

/// How far a stick has to be pushed, as a share of [`REACH`], to move the ship
/// and to fire.
const MOVE_DEAD: f32 = 0.15;
const AIM_DEAD: f32 = 0.3;

/// How much larger than it looks a button is to a thumb.
const SLACK: f32 = 1.2;

/// Where the sticks rest before a thumb picks them up, from the bottom corners.
const REST: [Vec2; 2] = [Vec2::new(210.0, 180.0), Vec2::new(210.0, 180.0)];

/// What a thumb can press, beside the two sticks.
///
/// - `Charge`: held to charge a shot, which fires once let go.
/// - `Ability`: held for the ship's own.
/// - `Swap`: tapped to swap weapons.
/// - `Pause`, `Upgrades`: tapped to open those screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Charge,
    Ability,
    Swap,
    Pause,
    Upgrades,
}

impl Button {
    pub const ALL: [Button; 5] = [
        Button::Charge,
        Button::Ability,
        Button::Swap,
        Button::Pause,
        Button::Upgrades,
    ];

    /// Where its middle is, on a screen with these `bounds`: the ones to hold
    /// around the aiming stick, inwards of the corner it rests in, the ones to tap
    /// by the plates at the top.
    pub fn center(self, bounds: Bounds) -> Vec2 {
        let (right, bottom, top): (f32, f32, f32) = (bounds.max.x, bounds.max.y, bounds.min.y);
        match self {
            Button::Charge => Vec2::new(right - 396.0, bottom - 84.0),
            Button::Ability => Vec2::new(right - 366.0, bottom - 234.0),
            Button::Swap => Vec2::new(right - 210.0, bottom - 360.0),
            Button::Pause => Vec2::new(right - 282.0, top + 42.0),
            Button::Upgrades => Vec2::new(right - 348.0, top + 42.0),
        }
    }

    pub fn radius(self) -> f32 {
        match self {
            Button::Charge => 57.0,
            Button::Ability => 45.0,
            Button::Swap => 39.0,
            Button::Pause | Button::Upgrades => 27.0,
        }
    }

    fn holds(self, pos: Vec2, bounds: Bounds) -> bool {
        (pos - self.center(bounds)).length() < self.radius() * SLACK
    }
}

/// A stick, from where the thumb came down to where it is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stick {
    id:         TouchId,
    pub origin: Vec2,
    pub at:     Vec2,
}

impl Stick {
    /// How far and which way it is pushed, at most 1 across.
    pub fn tilt(&self) -> Vec2 {
        let push: Vec2 = (self.at - self.origin) / REACH;
        if push.length() > 1.0 { push.normalise() } else { push }
    }
}

/// The controls on the screen, and the thumbs on them.
///
/// `active` is whether the game is being played by touch at all. The left half of
/// the screen moves the ship, the right half aims and fires, wherever a thumb
/// comes down there, and a few buttons do the rest.
#[derive(Default)]
pub struct TouchPad {
    pub active: bool,
    sticks:     [Option<Stick>; 2],
    pressed:    Vec<(TouchId, Button)>,
    tapped:     Vec<Button>,
}

impl TouchPad {
    /// Follows the thumbs through a frame. `to_screen` takes a touch to where it is
    /// on a screen with these `bounds`. Only while `playing` do new touches take
    /// hold of the controls, so that tapping through a menu fires nothing.
    pub fn update(&mut self, touches: &[Touch], to_screen: impl Fn(Vec2) -> Vec2, bounds: Bounds, playing: bool) {
        self.tapped.clear();
        let middle: f32 = (bounds.min.x + bounds.max.x) / 2.0;

        for touch in touches {
            let pos: Vec2 = to_screen(touch.position);
            match touch.phase {
                TouchPhase::Started => {
                    self.active = true;
                    if playing {
                        self.take(touch.id, pos, bounds, middle);
                    }
                }
                TouchPhase::Held => {
                    for stick in self
                        .sticks
                        .iter_mut()
                        .flatten()
                        .filter(|s: &&mut Stick| s.id == touch.id)
                    {
                        stick.at = pos;
                    }
                }
                TouchPhase::Ended | TouchPhase::Cancelled => self.release(touch.id),
            }
        }
    }

    /// Gives a thumb that just came down whatever is under it.
    fn take(&mut self, id: TouchId, pos: Vec2, bounds: Bounds, middle: f32) {
        if let Some(button) = Button::ALL.into_iter().find(|b: &Button| b.holds(pos, bounds)) {
            self.pressed.push((id, button));
            self.tapped.push(button);
            return;
        }

        let side: usize = usize::from(pos.x > middle);
        if self.sticks[side].is_none() {
            self.sticks[side] = Some(Stick {
                id,
                origin: pos,
                at: pos,
            });
        }
    }

    fn release(&mut self, id: TouchId) {
        for stick in &mut self.sticks {
            if stick.is_some_and(|s: Stick| s.id == id) {
                *stick = None;
            }
        }
        self.pressed.retain(|(held, _): &(TouchId, Button)| *held != id);
    }

    /// Lets go of everything, as when the game stops being played by touch.
    pub fn clear(&mut self) {
        self.sticks = [None, None];
        self.pressed.clear();
        self.tapped.clear();
    }

    pub fn move_stick(&self) -> Option<Stick> {
        self.sticks[0]
    }

    pub fn aim_stick(&self) -> Option<Stick> {
        self.sticks[1]
    }

    /// Where the ship is being steered, at most 1 across.
    pub fn steer(&self) -> Vec2 {
        self.sticks[0]
            .map(|s: Stick| s.tilt())
            .filter(|tilt: &Vec2| tilt.length() > MOVE_DEAD)
            .unwrap_or(Vec2::ZERO)
    }

    /// Which way the ship is aiming, if it is pushed far enough to fire.
    pub fn aim(&self) -> Option<Vec2> {
        self.sticks[1]
            .map(|s: Stick| s.tilt())
            .filter(|tilt: &Vec2| tilt.length() > AIM_DEAD)
            .map(Vec2::normalise)
    }

    pub fn held(&self, button: Button) -> bool {
        self.pressed.iter().any(|(_, b): &(TouchId, Button)| *b == button)
    }

    /// Whether a thumb just came down on it.
    pub fn tapped(&self, button: Button) -> bool {
        self.tapped.contains(&button)
    }
}

/// What the controls show besides themselves: the ship's color, how charged its
/// shot is, from 0 to 1, and the weapon to swap to, if there is one.
pub struct Look {
    pub color:  Rgb,
    pub charge: f32,
    pub spare:  Option<WeaponType>,
}

/// Draws the sticks, where the thumbs have them or faintly where they rest, and
/// the buttons.
pub fn draw(canvas: &mut Canvas, art: &Art, pad: &TouchPad, bounds: Bounds, look: &Look) {
    let color: Color = opaque(look.color);
    let rests: [Vec2; 2] = [
        Vec2::new(bounds.min.x + REST[0].x, bounds.max.y - REST[0].y),
        Vec2::new(bounds.max.x - REST[1].x, bounds.max.y - REST[1].y),
    ];
    for (stick, rest) in [pad.move_stick(), pad.aim_stick()].into_iter().zip(rests) {
        match stick {
            Some(stick) => draw_stick(canvas, stick.origin, stick.origin + stick.tilt() * REACH, color, 0.8),
            None => draw_stick(canvas, rest, rest, color, 0.25),
        }
    }

    for button in Button::ALL {
        let spare: Option<WeaponType> = look.spare.filter(|_: &WeaponType| button == Button::Swap);
        if button == Button::Swap && spare.is_none() {
            continue;
        }
        let (center, radius): (Vec2, f32) = (button.center(bounds), button.radius());
        let lit: bool = pad.held(button) || (button == Button::Charge && look.charge >= 1.0);
        let shade: f32 = if lit { 0.45 } else { 0.8 };
        canvas.disc(center, radius, Color::BLACK.with_alpha(0.55));
        canvas.ring(center, radius, color.lerp(Color::BLACK, shade - 0.3));
        if button == Button::Charge {
            canvas.ring(center, radius - 2.0 * PIXEL, opaque((255, 210, 80)).with_alpha(look.charge));
        }

        let tint: Color = if lit {
            Color::WHITE
        } else {
            color.lerp(Color::WHITE, 0.3)
        };
        match (button, spare) {
            (Button::Swap, Some(weapon)) => canvas.icon(art.weapon(weapon), center, 1.0, Color::WHITE),
            (Button::Charge, _) => canvas.icon(art.icon(Upgrade::Capacitor), center, 2.0, tint),
            (Button::Ability, _) => canvas.icon(art.icon(Upgrade::FuelCell), center, 2.0, tint),
            (Button::Pause, _) => {
                for side in [-1.0, 1.0] {
                    canvas.rect(center + Vec2::new(side * 6.0 - 3.0, -9.0), Vec2::new(PIXEL * 2.0, 18.0), tint);
                }
            }
            (Button::Upgrades, _) => canvas.text_centered("UP", center.x, center.y - 5.0, Style::Fine, tint),
            _ => {}
        }
    }
}

fn draw_stick(canvas: &mut Canvas, origin: Vec2, knob: Vec2, color: Color, alpha: f32) {
    canvas.disc(origin, REACH, Color::BLACK.with_alpha(0.3 * alpha));
    canvas.ring(origin, REACH, color.with_alpha(alpha));
    canvas.disc(knob, REACH * 0.4, color.lerp(Color::BLACK, 0.5).with_alpha(alpha * 0.7));
    canvas.ring(knob, REACH * 0.4, color.lerp(Color::WHITE, 0.4).with_alpha(alpha));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::VIEW_SIZE;

    fn bounds() -> Bounds {
        Bounds {
            min: Vec2::ZERO,
            max: VIEW_SIZE,
        }
    }

    fn touch(id: u64, x: f32, y: f32, phase: TouchPhase) -> Touch {
        Touch {
            id: TouchId::new(id),
            position: Vec2::new(x, y),
            phase,
        }
    }

    fn feed(pad: &mut TouchPad, touches: &[Touch]) {
        pad.update(touches, |pos: Vec2| pos, bounds(), true);
    }

    #[test]
    fn the_left_thumb_steers_as_far_as_it_pushes() {
        let mut pad: TouchPad = TouchPad::default();
        feed(&mut pad, &[touch(1, 200.0, 500.0, TouchPhase::Started)]);
        assert_eq!(pad.steer(), Vec2::ZERO);
        feed(&mut pad, &[touch(1, 245.0, 500.0, TouchPhase::Held)]);
        assert!((pad.steer() - Vec2::new(0.5, 0.0)).length() < 0.001);
        feed(&mut pad, &[touch(1, 200.0, 900.0, TouchPhase::Held)]);
        assert!((pad.steer() - Vec2::new(0.0, 1.0)).length() < 0.001);
        assert!(pad.aim().is_none());
        feed(&mut pad, &[touch(1, 200.0, 900.0, TouchPhase::Ended)]);
        assert_eq!(pad.steer(), Vec2::ZERO);
    }

    #[test]
    fn the_right_thumb_fires_only_once_pushed_past_its_dead_zone() {
        let mut pad: TouchPad = TouchPad::default();
        feed(&mut pad, &[touch(1, 800.0, 400.0, TouchPhase::Started)]);
        feed(&mut pad, &[touch(1, 810.0, 400.0, TouchPhase::Held)]);
        assert!(pad.aim().is_none());
        feed(&mut pad, &[touch(1, 800.0, 340.0, TouchPhase::Held)]);
        assert_eq!(pad.aim(), Some(Vec2::new(0.0, -1.0)));
    }

    #[test]
    fn both_thumbs_work_at_once() {
        let mut pad: TouchPad = TouchPad::default();
        feed(
            &mut pad,
            &[
                touch(1, 200.0, 500.0, TouchPhase::Started),
                touch(2, 800.0, 400.0, TouchPhase::Started),
            ],
        );
        feed(
            &mut pad,
            &[
                touch(1, 290.0, 500.0, TouchPhase::Held),
                touch(2, 800.0, 490.0, TouchPhase::Held),
            ],
        );
        assert_eq!((pad.steer(), pad.aim()), (Vec2::X, Some(Vec2::Y)));

        feed(&mut pad, &[touch(3, 300.0, 300.0, TouchPhase::Started)]);
        assert_eq!(pad.steer(), Vec2::X);
    }

    #[test]
    fn buttons_answer_only_to_their_own_spot() {
        for button in Button::ALL {
            let mut pad: TouchPad = TouchPad::default();
            let spot: Vec2 = button.center(bounds());
            feed(&mut pad, &[touch(1, spot.x, spot.y, TouchPhase::Started)]);
            for other in Button::ALL {
                assert_eq!(pad.held(other), other == button, "{button:?} {other:?}");
                assert_eq!(pad.tapped(other), other == button, "{button:?} {other:?}");
            }
            assert!(pad.aim_stick().is_none() && pad.move_stick().is_none());

            feed(&mut pad, &[touch(1, spot.x, spot.y, TouchPhase::Held)]);
            assert!(pad.held(button) && !pad.tapped(button));
            feed(&mut pad, &[touch(1, spot.x, spot.y, TouchPhase::Ended)]);
            assert!(!pad.held(button));
        }

        let spots: Vec<Vec2> = Button::ALL.map(|b: Button| b.center(bounds())).into();
        let aim_rest: Vec2 = bounds().max - REST[1];
        for (i, a) in Button::ALL.into_iter().enumerate() {
            let clear: f32 = (spots[i] - aim_rest).length();
            assert!(clear > REACH + a.radius() * SLACK, "{a:?} over the aiming stick");
            for b in &Button::ALL[i + 1..] {
                let gap: f32 = (spots[i] - b.center(bounds())).length();
                assert!(gap > (a.radius() + b.radius()) * SLACK, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn holding_charge_then_letting_go_releases_it() {
        let mut pad: TouchPad = TouchPad::default();
        let spot: Vec2 = Button::Charge.center(bounds());
        feed(&mut pad, &[touch(4, spot.x, spot.y, TouchPhase::Started)]);
        feed(&mut pad, &[touch(4, spot.x + 30.0, spot.y, TouchPhase::Held)]);
        assert!(pad.held(Button::Charge));
        feed(&mut pad, &[touch(4, spot.x + 30.0, spot.y, TouchPhase::Ended)]);
        assert!(!pad.held(Button::Charge));
    }

    #[test]
    fn touches_through_a_menu_take_hold_of_nothing() {
        let mut pad: TouchPad = TouchPad::default();
        let fire: Touch = touch(1, 800.0, 400.0, TouchPhase::Started);
        pad.update(&[fire], |pos: Vec2| pos, bounds(), false);
        pad.update(&[touch(1, 800.0, 300.0, TouchPhase::Held)], |pos: Vec2| pos, bounds(), true);
        assert!(pad.active && pad.aim().is_none() && pad.aim_stick().is_none());
    }
}

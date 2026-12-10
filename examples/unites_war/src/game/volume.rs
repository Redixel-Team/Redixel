//! The volume sliders of the settings screen: minus, ten steps, plus.
//!
//! They set the engine's master, music and effects volumes, which the engine
//! writes back to config/config.json when the game closes cleanly, so they
//! last between runs.

use super::*;

const STEPS: usize = 10;
const SEGMENT: Vec2 = Vec2::new(22.0, 20.0);
const SEGMENT_GAP: f32 = 4.0;
/// Between the minus button, the steps and the plus button.
const BUTTON_GAP: f32 = 10.0;

/// The step a volume shows, 0 (silent) to `STEPS`.
fn volume_step(volume: f32) -> usize {
    ((volume.clamp(0.0, 1.0) * STEPS as f32).round() as usize).min(STEPS)
}

fn step_volume(step: usize) -> f32 {
    step.min(STEPS) as f32 / STEPS as f32
}

/// One of the engine's volume controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bus {
    Master,
    Channel(AudioChannel),
}

impl Bus {
    fn get(self, ctx: &dyn GameContext<Action>) -> f32 {
        match self {
            Self::Master => ctx.master_volume(),
            Self::Channel(channel) => ctx.channel_volume(channel),
        }
    }

    fn set(self, ctx: &mut dyn GameContext<Action>, volume: f32) {
        match self {
            Self::Master => ctx.set_master_volume(volume),
            Self::Channel(channel) => ctx.set_channel_volume(channel, volume),
        }
    }
}

impl UnitesWar {
    /// The slider inside a settings row's control area. 0: minus, 1: plus.
    fn volume_button_rect(control: (Vec2, Vec2), index: usize, scale: f32) -> (Vec2, Vec2) {
        let (pos, size) = control;
        let bar = (SEGMENT.x * STEPS as f32 + SEGMENT_GAP * (STEPS - 1) as f32) * scale;
        let x = index as f32 * (size.y + BUTTON_GAP * scale * 2.0 + bar);
        (pos + Vec2::new(x, 0.0), Vec2::splat(size.y))
    }

    fn volume_segment_rect(control: (Vec2, Vec2), index: usize, scale: f32) -> (Vec2, Vec2) {
        let (pos, size) = control;
        let x = size.y + BUTTON_GAP * scale + index as f32 * (SEGMENT.x + SEGMENT_GAP) * scale;
        (pos + Vec2::new(x, (size.y - SEGMENT.y * scale) * 0.5), SEGMENT * scale)
    }

    /// Returns true when the click landed on the slider.
    pub(super) fn handle_volume_click(
        &mut self,
        bus: Bus,
        control: (Vec2, Vec2),
        mouse: Vec2,
        scale: f32,
        ctx: &mut dyn GameContext<Action>,
    ) -> bool {
        let step = volume_step(bus.get(ctx));
        let mut chosen = None;
        for (index, change) in [(0, -1), (1, 1)] {
            let (pos, size) = Self::volume_button_rect(control, index, scale);
            if Self::point_in_rect(mouse, pos, size) {
                chosen = Some(step.saturating_add_signed(change).min(STEPS));
            }
        }
        for index in 0..STEPS {
            let (pos, size) = Self::volume_segment_rect(control, index, scale);
            if Self::point_in_rect(mouse, pos, size) {
                // The first segment toggles between silence and one step.
                chosen = Some(if index == 0 && step == 1 { 0 } else { index + 1 });
            }
        }
        let Some(new_step) = chosen else { return false };
        bus.set(ctx, step_volume(new_step));
        match bus {
            // The music itself is the sample of its level.
            Bus::Channel(AudioChannel::Music) => self.click(),
            // A sample of the new level.
            _ => self.play(Sfx::Coin, 1.0),
        }
        true
    }

    pub(super) fn draw_volume_slider(ctx: &mut dyn GameContext<Action>, bus: Bus, control: (Vec2, Vec2), scale: f32) {
        let mouse = ctx.input().mouse_position();
        let step = volume_step(bus.get(ctx));
        let lit = Color::from_rgba8(249, 220, 137, 255);
        for (index, text) in [(0, "-"), (1, "+")] {
            let (pos, size) = Self::volume_button_rect(control, index, scale);
            let hovered = mouse.is_some_and(|m| Self::point_in_rect(m, pos, size));
            let color = if hovered {
                Color::from_rgba8(63, 104, 128, 255)
            } else {
                Color::from_rgba8(43, 64, 72, 255)
            };
            Self::draw_prism(ctx, pos, size, Vec2::new(3.0, -3.0) * scale, color);
            Self::draw_text_centered(
                ctx,
                text,
                pos.x + size.x * 0.5,
                pos.y + size.y * 0.5 - 7.0 * scale,
                2.0 * scale,
                Color::WHITE,
            );
        }
        for index in 0..STEPS {
            let (pos, size) = Self::volume_segment_rect(control, index, scale);
            // Louder steps stand a little taller.
            let rise = size.y * 0.45 * (1.0 - index as f32 / (STEPS - 1) as f32);
            let color = if index < step {
                lit
            } else {
                Color::from_rgba8(55, 70, 72, 255)
            };
            ctx.draw_rect(pos + Vec2::new(0.0, rise), size - Vec2::new(0.0, rise), color);
        }
        let (plus, plus_size) = Self::volume_button_rect(control, 1, scale);
        let percent = if step == 0 {
            "MUDO".to_string()
        } else {
            format!("{}%", step * 100 / STEPS)
        };
        let at = plus + Vec2::new(plus_size.x + 12.0 * scale, plus_size.y * 0.5 - 5.0 * scale);
        Self::draw_text(ctx, &percent, at, 1.4 * scale, lit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_steps_round_trip_and_stay_in_range() {
        for step in 0..=STEPS {
            assert_eq!(volume_step(step_volume(step)), step);
        }
        assert_eq!(volume_step(2.0), STEPS);
        assert_eq!(volume_step(-1.0), 0);
        assert_eq!(volume_step(0.74), 7);
    }

    #[test]
    fn a_slider_and_its_percentage_fit_its_row() {
        for (width, height) in [(960.0, 540.0), (1366.0, 768.0), (1920.0, 1080.0)] {
            let scale = UnitesWar::view_scale(width, height);
            let control = UnitesWar::settings_control_rect(0, width, height);
            let (plus, size) = UnitesWar::volume_button_rect(control, 1, scale);
            let (last, last_size) = UnitesWar::volume_segment_rect(control, STEPS - 1, scale);
            assert!(last.x + last_size.x < plus.x);
            let percent = UnitesWar::text_width("100%", 1.4 * scale) + 12.0 * scale;
            assert!(plus.x + size.x + percent <= control.0.x + control.1.x + 0.01);
        }
    }
}

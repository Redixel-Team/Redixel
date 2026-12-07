use std::collections::{HashMap, HashSet};

use redixel_core::{
    InternalResolution,
    game::{InputBind, InputQuery},
    input::{InputAction, InputSource, KeyState},
};
use redixel_math::Vec2;
use winit::{
    event::{ElementState, MouseButton, MouseScrollDelta, PointerKind, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

/// Owns all input state for the current frame and the action→source bindings.
///
/// # Lifecycle (called by the Runtime each frame)
/// ```text
/// process_event(e)  ← called for each OS window event (buffers events safely)
/// tick()            ← flushes buffer, advances JustPressed→Held, JustReleased→Up
/// [game on_update]  ← game queries just_pressed / held / just_released
/// ```
///
/// This manager utilizes a Double Buffer strategy to prevent "Phantom Clicks"
/// (where rapid press/release events within the same frame are swallowed).
pub struct InputManager<A: InputAction> {
    key_states:              HashMap<KeyCode, KeyState>,
    mouse_states:            HashMap<MouseButton, KeyState>,
    mouse_position:          Option<Vec2>,
    window_size:             Vec2,
    internal_resolution:     Option<InternalResolution>,
    pending_keys:            Vec<(KeyCode, ElementState)>,
    pending_mouse:           Vec<(MouseButton, ElementState)>,
    deferred_key_releases:   Vec<(KeyCode, ElementState)>,
    deferred_mouse_releases: Vec<(MouseButton, ElementState)>,
    refocus_held:            HashSet<KeyCode>,
    scroll_accumulator:      Vec2,
    scroll_delta:            Vec2,
    bindings:                HashMap<A, HashSet<InputSource>>,
}

impl<A: InputAction> InputManager<A> {
    pub fn new() -> Self {
        Self {
            key_states:              HashMap::new(),
            mouse_states:            HashMap::new(),
            mouse_position:          None,
            window_size:             Vec2::ZERO,
            internal_resolution:     None,
            pending_keys:            Vec::new(),
            pending_mouse:           Vec::new(),
            deferred_key_releases:   Vec::new(),
            deferred_mouse_releases: Vec::new(),
            refocus_held:            HashSet::new(),
            scroll_accumulator:      Vec2::ZERO,
            scroll_delta:            Vec2::ZERO,
            bindings:                HashMap::new(),
        }
    }

    /// Advances the input state machine at the start of a new frame.
    ///
    /// This method flushes the event queues gathered by `process_event`. It also
    /// guarantees that any rapid "Press and Release" combination happening within
    /// the exact same frame boundary is deferred to the next frame to prevent
    /// engine blindness, along with whatever that input did after it.
    ///
    /// A release of an input that is not down is dropped: losing focus already
    /// released it, so the one the OS may still deliver later is stale.
    pub fn tick(&mut self) {
        Self::advance_states(&mut self.key_states);
        Self::advance_states(&mut self.mouse_states);
        Self::apply(&mut self.key_states, &mut self.pending_keys, &mut self.deferred_key_releases);
        Self::apply(
            &mut self.mouse_states,
            &mut self.pending_mouse,
            &mut self.deferred_mouse_releases,
        );

        self.scroll_delta = self.scroll_accumulator;
        self.scroll_accumulator = Vec2::ZERO;
    }

    /// Feeds a raw OS window event into the input manager's double buffer.
    ///
    /// Returns `true` if the event was successfully consumed (keyboard, mouse button,
    /// cursor move, scroll, or focus change) and should not be forwarded further.
    ///
    /// Losing focus releases everything held, because most platforms never
    /// report a release that happens while another window has focus. The
    /// presses X11 and Windows synthesise for keys already down when focus
    /// returns are ignored, and so is the one X11 then reports for the first
    /// auto-repeat, so a key counts again only once pressed anew.
    ///
    /// A touch leaving releases it too, because the OS never reports the
    /// release of one it cancels.
    pub fn process_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput {
                event: key_event,
                is_synthetic,
                ..
            } => {
                if let PhysicalKey::Code(code) = key_event.physical_key {
                    let pressed: bool = key_event.state == ElementState::Pressed;

                    if pressed && *is_synthetic {
                        self.refocus_held.insert(code);
                    } else if !pressed {
                        self.refocus_held.remove(&code);
                    }

                    if !key_event.repeat && !(pressed && self.refocus_held.contains(&code)) {
                        self.pending_keys.push((code, key_event.state));
                    }
                }

                true
            }

            WindowEvent::PointerButton { state, button, .. } => {
                let mouse_btn: Option<MouseButton> = match button {
                    winit::event::ButtonSource::Mouse(btn) => Some(*btn),
                    winit::event::ButtonSource::Touch { .. } => Some(MouseButton::Left),
                    _ => None,
                };

                if let Some(btn) = mouse_btn {
                    self.pending_mouse.push((btn, *state));
                }

                true
            }

            WindowEvent::PointerMoved { position, .. } => {
                self.mouse_position = Some(Vec2::new(position.x as f32, position.y as f32));
                true
            }

            WindowEvent::PointerLeft { kind, .. } => {
                if matches!(kind, PointerKind::Touch(_)) {
                    self.pending_mouse.push((MouseButton::Left, ElementState::Released));
                }

                self.mouse_position = None;
                true
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy): (f32, f32) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (*x, *y),
                    MouseScrollDelta::PixelDelta(px) => (px.x as f32 / 20.0, px.y as f32 / 20.0),
                };

                self.scroll_accumulator += Vec2::new(dx, dy);
                true
            }

            WindowEvent::Focused(focused) => {
                if !focused {
                    self.refocus_held.clear();
                    Self::release_all(&self.key_states, &mut self.pending_keys);
                    Self::release_all(&self.mouse_states, &mut self.pending_mouse);
                }

                true
            }

            _ => false,
        }
    }

    // Queues a release for every input that is down or about to be. One that
    // turns out to be up by then is dropped by 'tick'.
    fn release_all<K: std::hash::Hash + Eq + Copy>(
        states: &HashMap<K, KeyState>,
        pending: &mut Vec<(K, ElementState)>,
    ) {
        let down: HashSet<K> = states
            .keys()
            .copied()
            .chain(pending.iter().map(|(input, _): &(K, ElementState)| *input))
            .collect();

        pending.extend(down.into_iter().map(|input: K| (input, ElementState::Released)));
    }

    // Applies the pending events in order. A release of an input pressed in the
    // same batch stays pending, along with whatever that input did after it.
    fn apply<K: std::hash::Hash + Eq + Copy>(
        states: &mut HashMap<K, KeyState>,
        pending: &mut Vec<(K, ElementState)>,
        deferred: &mut Vec<(K, ElementState)>,
    ) {
        for (input, state) in pending.drain(..) {
            let waiting: bool = deferred.iter().any(|(other, _): &(K, ElementState)| *other == input);

            match (state, states.get(&input)) {
                _ if waiting => deferred.push((input, state)),
                (ElementState::Pressed, _) => {
                    states.insert(input, KeyState::JustPressed);
                }
                (ElementState::Released, Some(KeyState::JustPressed)) => deferred.push((input, state)),
                (ElementState::Released, Some(KeyState::Held)) => {
                    states.insert(input, KeyState::JustReleased);
                }
                (ElementState::Released, _) => {}
            }
        }

        pending.append(deferred);
    }

    // Sweeps the state map and advances the lifecycle of each input.
    // 'JustPressed' becomes 'Held', and 'JustReleased' is removed.
    fn advance_states<K: std::hash::Hash + Eq>(states: &mut HashMap<K, KeyState>) {
        states.retain(|_, state: &mut KeyState| match state {
            KeyState::JustPressed => {
                *state = KeyState::Held;
                true
            }
            KeyState::Held => true,
            KeyState::JustReleased => false,
            KeyState::Up => false,
        });
    }

    /// Sets what the mouse position is measured in: pixels of `resolution`, as
    /// shown in a `window_size` window, or of the window itself for `None`.
    pub fn set_resolution(&mut self, window_size: Vec2, resolution: Option<InternalResolution>) {
        self.window_size = window_size;
        self.internal_resolution = resolution;
    }

    // Safely retrieves the state of a specific key.
    // Defaults to 'Up' if the key is not currently tracked.
    fn key_state(&self, key: KeyCode) -> KeyState {
        self.key_states.get(&key).copied().unwrap_or(KeyState::Up)
    }

    // Safely retrieves the state of a specific mouse button.
    // Defaults to 'Up' if the button is not currently tracked.
    fn mouse_state(&self, button: MouseButton) -> KeyState {
        self.mouse_states.get(&button).copied().unwrap_or(KeyState::Up)
    }

    // Resolves the state of a generic InputSource by checking either
    // the keyboard map or the mouse map.
    fn source_state(&self, source: &InputSource) -> KeyState {
        match source {
            InputSource::Key(k) => self.key_state(*k),
            InputSource::Mouse(b) => self.mouse_state(*b),
        }
    }

    // Returns an iterator over all input sources currently bound to the given action.
    fn sources_for<'a>(&'a self, action: &A) -> impl Iterator<Item = &'a InputSource> {
        self.bindings
            .get(action)
            .into_iter()
            .flat_map(|set: &HashSet<InputSource>| set.iter())
    }
}

impl<A: InputAction> Default for InputManager<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: InputAction> InputQuery<A> for InputManager<A> {
    fn just_pressed(&self, action: A) -> bool {
        self.sources_for(&action)
            .any(|s: &InputSource| self.source_state(s) == KeyState::JustPressed)
    }

    fn held(&self, action: A) -> bool {
        self.sources_for(&action)
            .any(|s: &InputSource| self.source_state(s).is_down())
    }

    fn just_released(&self, action: A) -> bool {
        self.sources_for(&action)
            .any(|s: &InputSource| self.source_state(s) == KeyState::JustReleased)
    }

    fn key_held(&self, key: KeyCode) -> bool {
        self.key_state(key).is_down()
    }

    fn key_just_pressed(&self, key: KeyCode) -> bool {
        self.key_state(key) == KeyState::JustPressed
    }

    fn key_just_released(&self, key: KeyCode) -> bool {
        self.key_state(key) == KeyState::JustReleased
    }

    fn mouse_held(&self, button: MouseButton) -> bool {
        self.mouse_state(button).is_down()
    }

    fn mouse_just_pressed(&self, button: MouseButton) -> bool {
        self.mouse_state(button) == KeyState::JustPressed
    }

    fn mouse_just_released(&self, button: MouseButton) -> bool {
        self.mouse_state(button) == KeyState::JustReleased
    }

    fn mouse_position(&self) -> Option<Vec2> {
        let pixel: Vec2 = self.mouse_position?;

        Some(match self.internal_resolution {
            Some(resolution) => resolution.window_to_game(pixel, self.window_size),
            None => pixel,
        })
    }

    fn scroll_delta(&self) -> Vec2 {
        self.scroll_delta
    }
}

impl<A: InputAction> InputBind<A> for InputManager<A> {
    fn bind(&mut self, action: A, source: InputSource) {
        self.bindings.entry(action).or_default().insert(source);
    }

    fn unbind(&mut self, action: A) {
        self.bindings.remove(&action);
    }

    fn clear_bindings(&mut self) {
        self.bindings.clear();
    }
}

#[cfg(test)]
mod tests {
    use winit::event::{FingerId, MouseButton};

    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    enum Action {
        Jump,
        Shoot,
        Fire,
    }

    fn key_event(code: KeyCode, state: ElementState, repeat: bool) -> WindowEvent {
        use winit::{
            event::KeyEvent,
            keyboard::{Key, KeyLocation, NativeKey},
        };

        WindowEvent::KeyboardInput {
            device_id:    None,
            is_synthetic: false,
            event:        KeyEvent {
                physical_key: PhysicalKey::Code(code),
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                text: None,
                text_with_all_modifiers: None,
                location: KeyLocation::Standard,
                state,
                repeat,
                key_without_modifiers: Key::Unidentified(NativeKey::Unidentified),
            },
        }
    }

    fn synthetic(event: WindowEvent) -> WindowEvent {
        let WindowEvent::KeyboardInput { device_id, event, .. } = event else {
            panic!("only keyboard events can be synthetic");
        };

        WindowEvent::KeyboardInput {
            device_id,
            event,
            is_synthetic: true,
        }
    }

    fn mouse_event(button: MouseButton, state: ElementState) -> WindowEvent {
        WindowEvent::PointerButton {
            device_id: None,
            state,
            position: winit::dpi::PhysicalPosition::new(0.0, 0.0),
            button: winit::event::ButtonSource::Mouse(button),
            primary: true,
        }
    }

    fn scroll_event(x: f32, y: f32) -> WindowEvent {
        WindowEvent::MouseWheel {
            device_id: None,
            delta:     MouseScrollDelta::LineDelta(x, y),
            phase:     winit::event::TouchPhase::Moved,
        }
    }

    fn pointer_event(x: f64, y: f64) -> WindowEvent {
        WindowEvent::PointerMoved {
            device_id: None,
            position:  winit::dpi::PhysicalPosition::new(x, y),
            primary:   true,
            source:    winit::event::PointerSource::Mouse,
        }
    }

    #[test]
    fn key_lifecycle_just_pressed_to_held() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        assert!(!mgr.just_pressed(Action::Jump));

        mgr.tick();
        assert!(mgr.just_pressed(Action::Jump));
        assert!(mgr.held(Action::Jump));

        mgr.tick();
        assert!(!mgr.just_pressed(Action::Jump));
        assert!(mgr.held(Action::Jump));
    }

    #[test]
    fn key_lifecycle_just_released() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        mgr.tick();

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Released, false));
        mgr.tick();

        assert!(mgr.just_released(Action::Jump));
        assert!(!mgr.held(Action::Jump));

        mgr.tick();
        assert!(!mgr.just_released(Action::Jump));
    }

    #[test]
    fn ignore_keyboard_repeat_events() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        mgr.tick();

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, true));
        mgr.tick();

        assert!(!mgr.just_pressed(Action::Jump));
        assert!(mgr.held(Action::Jump));
    }

    #[test]
    fn multiple_keys_bound_to_same_action() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());
        mgr.bind(Action::Jump, KeyCode::ArrowUp.into());

        mgr.process_event(&key_event(KeyCode::ArrowUp, ElementState::Pressed, false));
        mgr.tick();

        assert!(mgr.just_pressed(Action::Jump));
    }

    #[test]
    fn mouse_button_lifecycle() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Shoot, MouseButton::Left.into());

        mgr.process_event(&mouse_event(MouseButton::Left, ElementState::Pressed));
        mgr.tick();

        assert!(mgr.just_pressed(Action::Shoot));
        assert!(mgr.mouse_just_pressed(MouseButton::Left));

        mgr.tick();
        assert!(!mgr.just_pressed(Action::Shoot));
        assert!(mgr.held(Action::Shoot));

        mgr.process_event(&mouse_event(MouseButton::Left, ElementState::Released));
        mgr.tick();

        assert!(mgr.just_released(Action::Shoot));
    }

    #[test]
    fn mouse_scroll_double_buffering() {
        let mut mgr: InputManager<Action> = InputManager::new();

        mgr.process_event(&scroll_event(0.0, 1.0));
        mgr.process_event(&scroll_event(0.0, 2.0));

        assert_eq!(mgr.scroll_delta(), Vec2::ZERO);

        mgr.tick();
        let delta: Vec2 = mgr.scroll_delta();
        assert!((delta.y - 3.0).abs() < 1e-3);

        mgr.tick();
        assert_eq!(mgr.scroll_delta(), Vec2::ZERO);
    }

    #[test]
    fn mouse_position_tracking() {
        let mut mgr: InputManager<Action> = InputManager::new();

        mgr.process_event(&pointer_event(320.0, 240.0));

        let pos: Vec2 = mgr.mouse_position().unwrap();
        assert!((pos.x - 320.0).abs() < 1e-3);
        assert!((pos.y - 240.0).abs() < 1e-3);
    }

    #[test]
    fn mouse_position_follows_the_internal_resolution() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.process_event(&pointer_event(640.0, 500.0));

        mgr.set_resolution(Vec2::new(1280.0, 1000.0), Some(InternalResolution::new(320, 180)));
        assert_eq!(mgr.mouse_position(), Some(Vec2::new(160.0, 90.0)));

        mgr.set_resolution(Vec2::new(1280.0, 1000.0), None);
        assert_eq!(mgr.mouse_position(), Some(Vec2::new(640.0, 500.0)));
    }

    #[test]
    fn phantom_click_deferral_prevents_lost_inputs() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Fire, MouseButton::Right.into());

        mgr.process_event(&mouse_event(MouseButton::Right, ElementState::Pressed));
        mgr.process_event(&mouse_event(MouseButton::Right, ElementState::Released));

        mgr.tick();

        assert!(mgr.just_pressed(Action::Fire));
        assert!(mgr.held(Action::Fire));
        assert!(!mgr.just_released(Action::Fire));

        mgr.tick();

        assert!(!mgr.just_pressed(Action::Fire));
        assert!(!mgr.held(Action::Fire));
        assert!(mgr.just_released(Action::Fire));
    }

    #[test]
    fn mixed_source_same_action_either_triggers() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Fire, KeyCode::KeyF.into());
        mgr.bind(Action::Fire, MouseButton::Right.into());

        mgr.process_event(&key_event(KeyCode::KeyF, ElementState::Pressed, false));
        mgr.tick();
        assert!(mgr.just_pressed(Action::Fire));

        mgr.process_event(&key_event(KeyCode::KeyF, ElementState::Released, false));
        mgr.tick();
        assert!(mgr.just_released(Action::Fire));
        mgr.tick();

        mgr.process_event(&mouse_event(MouseButton::Right, ElementState::Pressed));
        mgr.tick();
        assert!(mgr.just_pressed(Action::Fire));

        mgr.process_event(&mouse_event(MouseButton::Right, ElementState::Released));
        mgr.tick();
        assert!(mgr.just_released(Action::Fire));
        mgr.tick();

        mgr.process_event(&key_event(KeyCode::KeyF, ElementState::Pressed, false));
        mgr.process_event(&mouse_event(MouseButton::Right, ElementState::Pressed));
        mgr.tick();
        assert!(mgr.just_pressed(Action::Fire));
        assert!(mgr.held(Action::Fire));

        mgr.process_event(&key_event(KeyCode::KeyF, ElementState::Released, false));
        mgr.tick();
        assert!(mgr.held(Action::Fire));
        assert!(mgr.key_just_released(KeyCode::KeyF));
        assert!(mgr.mouse_held(MouseButton::Right));

        mgr.process_event(&mouse_event(MouseButton::Right, ElementState::Released));
        mgr.tick();
        assert!(!mgr.held(Action::Fire));
        assert!(mgr.just_released(Action::Fire));
    }

    #[test]
    fn losing_focus_releases_everything_held() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());
        mgr.bind(Action::Shoot, MouseButton::Left.into());

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        mgr.process_event(&mouse_event(MouseButton::Left, ElementState::Pressed));
        mgr.tick();
        mgr.tick();
        assert!(mgr.held(Action::Jump) && mgr.held(Action::Shoot));

        mgr.process_event(&WindowEvent::Focused(false));
        mgr.tick();
        assert!(!mgr.held(Action::Jump) && !mgr.held(Action::Shoot));
        assert!(mgr.just_released(Action::Jump) && mgr.just_released(Action::Shoot));

        mgr.process_event(&WindowEvent::Focused(true));
        mgr.tick();
        assert!(!mgr.held(Action::Jump) && !mgr.held(Action::Shoot));
        assert!(!mgr.just_released(Action::Jump) && !mgr.just_released(Action::Shoot));
    }

    #[test]
    fn losing_focus_releases_a_press_still_pending() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        mgr.process_event(&WindowEvent::Focused(false));

        mgr.tick();
        assert!(mgr.just_pressed(Action::Jump));
        mgr.tick();
        assert!(mgr.just_released(Action::Jump));
        mgr.tick();
        assert!(!mgr.held(Action::Jump) && !mgr.just_released(Action::Jump));
    }

    #[test]
    fn a_key_held_across_a_focus_change_needs_a_new_press() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        mgr.tick();
        mgr.process_event(&synthetic(key_event(KeyCode::Space, ElementState::Released, false)));
        mgr.process_event(&WindowEvent::Focused(false));
        mgr.tick();
        assert!(mgr.just_released(Action::Jump));

        mgr.process_event(&WindowEvent::Focused(true));
        mgr.process_event(&synthetic(key_event(KeyCode::Space, ElementState::Pressed, false)));
        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        mgr.tick();
        assert!(!mgr.just_pressed(Action::Jump) && !mgr.held(Action::Jump));

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Released, false));
        mgr.tick();
        assert!(!mgr.just_released(Action::Jump));

        mgr.process_event(&key_event(KeyCode::Space, ElementState::Pressed, false));
        mgr.tick();
        assert!(mgr.just_pressed(Action::Jump));
    }

    #[test]
    fn a_press_after_a_deferred_release_stays_down() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Jump, KeyCode::Space.into());

        for state in [ElementState::Pressed, ElementState::Released, ElementState::Pressed] {
            mgr.process_event(&key_event(KeyCode::Space, state, false));
        }

        for _ in 0..3 {
            mgr.tick();
            assert!(mgr.held(Action::Jump));
        }
    }

    #[test]
    fn a_cancelled_touch_is_released() {
        let finger: FingerId = FingerId::from_raw(1);
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.process_event(&WindowEvent::PointerButton {
            device_id: None,
            state:     ElementState::Pressed,
            position:  winit::dpi::PhysicalPosition::new(0.0, 0.0),
            button:    winit::event::ButtonSource::Touch {
                finger_id: finger,
                force:     None,
            },
            primary:   true,
        });
        mgr.tick();
        assert!(mgr.mouse_held(MouseButton::Left));

        mgr.process_event(&WindowEvent::PointerLeft {
            device_id: None,
            position:  None,
            primary:   true,
            kind:      PointerKind::Touch(finger),
        });
        mgr.tick();
        assert!(mgr.mouse_just_released(MouseButton::Left));
    }
}

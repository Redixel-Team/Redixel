use std::collections::{HashMap, HashSet};

use redixel_core::{
    InternalResolution,
    game::{InputBind, InputQuery},
    input::{InputAction, InputSource, KeyState, Touch, TouchId, TouchPhase},
};
use redixel_math::Vec2;
use winit::{
    dpi::PhysicalPosition,
    event::{
        ButtonSource, ElementState, FingerId, MouseButton, MouseScrollDelta, PointerKind, PointerSource, WindowEvent,
    },
    keyboard::{KeyCode, PhysicalKey},
};

/// A finger on the screen, as the OS knows it: its own identity, where it is in
/// window pixels, and whether it is the one acting as the mouse.
struct Finger {
    id:    TouchId,
    pixel: Vec2,
    mouse: bool,
}

/// What a finger did since the last frame.
enum TouchEvent {
    Start(TouchId, Vec2),
    Move(TouchId, Vec2),
    End(TouchId, Vec2, TouchPhase),
}

/// A touch as the game sees it, in window pixels until the frame is handed over.
struct TouchRecord {
    id:    TouchId,
    pixel: Vec2,
    phase: TouchPhase,
}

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
    fingers:                 HashMap<FingerId, Finger>,
    next_touch:              u64,
    mouse_emulation:         bool,
    pending_touches:         Vec<TouchEvent>,
    touch_records:           Vec<TouchRecord>,
    touches:                 Vec<Touch>,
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
            fingers:                 HashMap::new(),
            next_touch:              0,
            mouse_emulation:         true,
            pending_touches:         Vec::new(),
            touch_records:           Vec::new(),
            touches:                 Vec::new(),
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
        self.tick_touches();
    }

    /// Moves touches on a frame, the way [`tick`](Self::tick) moves keys: a touch
    /// that ended is dropped a frame after it was reported, and one that ends in
    /// the same batch it started in is reported as started first.
    fn tick_touches(&mut self) {
        self.touch_records
            .retain(|t: &TouchRecord| matches!(t.phase, TouchPhase::Started | TouchPhase::Held));
        for record in &mut self.touch_records {
            record.phase = TouchPhase::Held;
        }

        let mut deferred: Vec<TouchEvent> = Vec::new();
        for event in self.pending_touches.drain(..) {
            let (id, pixel): (TouchId, Vec2) = match &event {
                TouchEvent::Start(id, pixel) | TouchEvent::Move(id, pixel) | TouchEvent::End(id, pixel, _) => {
                    (*id, *pixel)
                }
            };
            let waiting: bool = deferred
                .iter()
                .any(|e: &TouchEvent| matches!(e, TouchEvent::End(other, ..) if *other == id));
            let record: Option<&mut TouchRecord> =
                self.touch_records.iter_mut().find(|t: &&mut TouchRecord| t.id == id);

            match (event, record) {
                (event, _) if waiting => deferred.push(event),
                (TouchEvent::Start(..), _) => self.touch_records.push(TouchRecord {
                    id,
                    pixel,
                    phase: TouchPhase::Started,
                }),
                (TouchEvent::Move(..), Some(record)) => record.pixel = pixel,
                (event @ TouchEvent::End(..), Some(record)) if record.phase == TouchPhase::Started => {
                    deferred.push(event);
                }
                (TouchEvent::End(_, _, phase), Some(record)) => {
                    record.pixel = pixel;
                    record.phase = phase;
                }
                (_, None) => {}
            }
        }
        self.pending_touches = deferred;

        let (window, resolution): (Vec2, Option<InternalResolution>) = (self.window_size, self.internal_resolution);
        self.touches = self
            .touch_records
            .iter()
            .map(|t: &TouchRecord| Touch {
                id:       t.id,
                position: Self::to_game(t.pixel, window, resolution),
                phase:    t.phase,
            })
            .collect();
    }

    /// A window pixel in the pixels the game measures in.
    fn to_game(pixel: Vec2, window: Vec2, resolution: Option<InternalResolution>) -> Vec2 {
        match resolution {
            Some(resolution) => resolution.window_to_game(pixel, window),
            None => pixel,
        }
    }

    /// Puts a finger down: it gets an identity of its own, and acts as the mouse
    /// if the game wants one and no other finger already does. A finger still
    /// down from before the game wanted one does not stand in the way.
    fn touch_down(&mut self, finger: FingerId, pixel: Vec2) {
        let id: TouchId = TouchId::new(self.next_touch);
        self.next_touch += 1;
        let mouse: bool = self.mouse_emulation && !self.fingers.values().any(|f: &Finger| f.mouse);
        if mouse {
            self.mouse_position = Some(pixel);
            self.pending_mouse.push((MouseButton::Left, ElementState::Pressed));
        }

        self.fingers.insert(finger, Finger { id, pixel, mouse });
        self.pending_touches.push(TouchEvent::Start(id, pixel));
    }

    fn touch_moved(&mut self, finger: FingerId, pixel: Vec2) {
        let Some(touch) = self.fingers.get_mut(&finger) else {
            return;
        };
        touch.pixel = pixel;
        if touch.mouse {
            self.mouse_position = Some(pixel);
        }
        self.pending_touches.push(TouchEvent::Move(touch.id, pixel));
    }

    /// Lifts a finger, or gives up on it in the `Cancelled` phase, along with the
    /// mouse button it held, if any.
    fn touch_up(&mut self, finger: FingerId, pixel: Option<Vec2>, phase: TouchPhase) {
        let Some(touch) = self.fingers.remove(&finger) else {
            return;
        };
        let pixel: Vec2 = pixel.unwrap_or(touch.pixel);
        if touch.mouse {
            self.mouse_position = (phase == TouchPhase::Ended).then_some(pixel);
            self.pending_mouse.push((MouseButton::Left, ElementState::Released));
        }
        self.pending_touches.push(TouchEvent::End(touch.id, pixel, phase));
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
    /// Each finger is tracked on its own, for [`touches`](InputQuery::touches).
    /// One at a time acts as the left mouse button: the first to touch down
    /// while the game wants that and no other finger is acting as the mouse. A touch leaving without being lifted is
    /// cancelled, releasing the button it held, because the OS never reports
    /// the release of one it cancels. So is every touch when focus is lost.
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

            WindowEvent::PointerButton {
                state,
                button,
                position,
                ..
            } => {
                let pixel: Vec2 = Vec2::new(position.x as f32, position.y as f32);
                match (button, state) {
                    (ButtonSource::Mouse(btn), _) => self.pending_mouse.push((*btn, *state)),
                    (ButtonSource::Touch { finger_id, .. }, ElementState::Pressed) => {
                        self.touch_down(*finger_id, pixel);
                    }
                    (ButtonSource::Touch { finger_id, .. }, ElementState::Released) => {
                        self.touch_up(*finger_id, Some(pixel), TouchPhase::Ended);
                    }
                    _ => {}
                }

                true
            }

            WindowEvent::PointerMoved { position, source, .. } => {
                let pixel: Vec2 = Vec2::new(position.x as f32, position.y as f32);
                match source {
                    PointerSource::Touch { finger_id, .. } => self.touch_moved(*finger_id, pixel),
                    _ => self.mouse_position = Some(pixel),
                }
                true
            }

            WindowEvent::PointerLeft { kind, position, .. } => {
                match kind {
                    PointerKind::Touch(finger) => {
                        let pixel: Option<Vec2> =
                            position.map(|p: PhysicalPosition<f64>| Vec2::new(p.x as f32, p.y as f32));
                        self.touch_up(*finger, pixel, TouchPhase::Cancelled);
                    }
                    _ => self.mouse_position = None,
                }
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
                    let fingers: Vec<FingerId> = self.fingers.keys().copied().collect();
                    for finger in fingers {
                        self.touch_up(finger, None, TouchPhase::Cancelled);
                    }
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
        Some(Self::to_game(pixel, self.window_size, self.internal_resolution))
    }

    fn scroll_delta(&self) -> Vec2 {
        self.scroll_delta
    }

    fn touches(&self) -> &[Touch] {
        &self.touches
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

    fn set_mouse_emulation(&mut self, on: bool) {
        self.mouse_emulation = on;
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

    fn finger(raw: usize) -> FingerId {
        FingerId::from_raw(raw)
    }

    fn touch(raw: usize, state: ElementState, x: f64, y: f64, primary: bool) -> WindowEvent {
        WindowEvent::PointerButton {
            device_id: None,
            state,
            position: winit::dpi::PhysicalPosition::new(x, y),
            button: winit::event::ButtonSource::Touch {
                finger_id: finger(raw),
                force:     None,
            },
            primary,
        }
    }

    fn drag(raw: usize, x: f64, y: f64, primary: bool) -> WindowEvent {
        WindowEvent::PointerMoved {
            device_id: None,
            position: winit::dpi::PhysicalPosition::new(x, y),
            primary,
            source: winit::event::PointerSource::Touch {
                finger_id: finger(raw),
                force:     None,
            },
        }
    }

    fn phases(mgr: &InputManager<Action>) -> Vec<(u64, TouchPhase)> {
        mgr.touches().iter().map(|t: &Touch| (t.id.index(), t.phase)).collect()
    }

    #[test]
    fn two_fingers_are_read_apart_and_lifting_one_leaves_the_other() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.process_event(&touch(7, ElementState::Pressed, 10.0, 20.0, true));
        mgr.process_event(&touch(8, ElementState::Pressed, 300.0, 40.0, false));
        mgr.tick();
        assert_eq!(phases(&mgr), vec![(0, TouchPhase::Started), (1, TouchPhase::Started)]);

        mgr.process_event(&drag(7, 15.0, 25.0, true));
        mgr.process_event(&drag(8, 320.0, 60.0, false));
        mgr.tick();
        let at: Vec<Vec2> = mgr.touches().iter().map(|t: &Touch| t.position).collect();
        assert_eq!(at, vec![Vec2::new(15.0, 25.0), Vec2::new(320.0, 60.0)]);

        mgr.process_event(&touch(7, ElementState::Released, 15.0, 25.0, true));
        mgr.tick();
        assert_eq!(phases(&mgr), vec![(0, TouchPhase::Ended), (1, TouchPhase::Held)]);
        mgr.tick();
        assert_eq!(phases(&mgr), vec![(1, TouchPhase::Held)]);
    }

    #[test]
    fn a_tap_without_dragging_is_where_it_landed_even_within_one_frame() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.process_event(&touch(1, ElementState::Pressed, 50.0, 60.0, true));
        mgr.process_event(&touch(1, ElementState::Released, 50.0, 60.0, true));
        mgr.tick();
        assert_eq!(phases(&mgr), vec![(0, TouchPhase::Started)]);
        assert_eq!(mgr.touches()[0].position, Vec2::new(50.0, 60.0));
        assert!(mgr.mouse_just_pressed(MouseButton::Left));

        mgr.tick();
        assert_eq!(phases(&mgr), vec![(0, TouchPhase::Ended)]);
        mgr.tick();
        assert!(mgr.touches().is_empty());
    }

    #[test]
    fn only_the_first_finger_acts_as_the_mouse() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.bind(Action::Fire, MouseButton::Left.into());
        mgr.process_event(&touch(1, ElementState::Pressed, 10.0, 10.0, true));
        mgr.process_event(&touch(2, ElementState::Pressed, 400.0, 10.0, false));
        mgr.process_event(&drag(2, 420.0, 30.0, false));
        mgr.tick();
        assert!(mgr.just_pressed(Action::Fire));
        assert_eq!(mgr.mouse_position(), Some(Vec2::new(10.0, 10.0)));

        mgr.process_event(&touch(2, ElementState::Released, 420.0, 30.0, false));
        mgr.tick();
        assert!(mgr.held(Action::Fire));

        mgr.process_event(&touch(1, ElementState::Released, 10.0, 10.0, true));
        mgr.tick();
        assert!(mgr.just_released(Action::Fire));
    }

    #[test]
    fn mouse_emulation_can_be_turned_off_for_the_next_touches() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.process_event(&touch(1, ElementState::Pressed, 10.0, 10.0, true));
        mgr.set_mouse_emulation(false);
        mgr.tick();
        assert!(mgr.mouse_held(MouseButton::Left));

        mgr.process_event(&touch(1, ElementState::Released, 10.0, 10.0, true));
        mgr.tick();
        mgr.tick();
        mgr.process_event(&touch(2, ElementState::Pressed, 90.0, 90.0, true));
        mgr.tick();
        assert!(!mgr.mouse_held(MouseButton::Left));
        assert_eq!(phases(&mgr), vec![(1, TouchPhase::Started)]);
    }

    #[test]
    fn a_finger_left_down_from_before_does_not_keep_the_next_from_clicking() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.set_mouse_emulation(false);
        mgr.process_event(&touch(1, ElementState::Pressed, 10.0, 10.0, true));
        mgr.tick();
        mgr.set_mouse_emulation(true);
        mgr.process_event(&touch(2, ElementState::Pressed, 200.0, 50.0, false));
        mgr.tick();
        assert!(mgr.mouse_just_pressed(MouseButton::Left));
        assert_eq!(mgr.mouse_position(), Some(Vec2::new(200.0, 50.0)));
    }

    #[test]
    fn losing_focus_cancels_every_touch() {
        let mut mgr: InputManager<Action> = InputManager::new();
        mgr.process_event(&touch(1, ElementState::Pressed, 10.0, 10.0, true));
        mgr.process_event(&touch(2, ElementState::Pressed, 90.0, 10.0, false));
        mgr.tick();
        mgr.process_event(&WindowEvent::Focused(false));
        mgr.tick();
        assert_eq!(phases(&mgr), vec![(0, TouchPhase::Cancelled), (1, TouchPhase::Cancelled)]);
        assert!(!mgr.mouse_held(MouseButton::Left));

        mgr.process_event(&touch(1, ElementState::Pressed, 10.0, 10.0, true));
        mgr.tick();
        assert_eq!(phases(&mgr), vec![(2, TouchPhase::Started)]);
    }

    #[test]
    fn touches_are_measured_in_the_internal_resolution() {
        let mut mgr: InputManager<Action> = InputManager::new();
        let resolution: InternalResolution = InternalResolution::new(320, 180);
        mgr.set_resolution(Vec2::new(1280.0, 720.0), Some(resolution));
        mgr.process_event(&touch(1, ElementState::Pressed, 640.0, 360.0, false));
        mgr.tick();
        let expected: Vec2 = resolution.window_to_game(Vec2::new(640.0, 360.0), Vec2::new(1280.0, 720.0));
        assert_eq!(mgr.touches()[0].position, expected);
        assert_eq!(expected, Vec2::new(160.0, 90.0));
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

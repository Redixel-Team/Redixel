//! Keeping the screen on while a game wants it, so that a phone, a tablet or a
//! browser tab left untouched does not dim, lock and suspend the game.

use winit::event_loop::ActiveEventLoop;

/// Whether the screen is kept on, as last asked of the system.
///
/// Off to begin with. On Android it sets `KEEP_SCREEN_ON` on the activity's
/// window, on iOS it turns off the application's idle timer, and in a browser
/// it holds a screen wake lock, asked for again whenever the tab becomes visible
/// since the browser lets go of it while hidden. Elsewhere it does nothing.
#[derive(Default)]
pub struct ScreenAwake {
    on:  bool,
    #[cfg(target_arch = "wasm32")]
    web: web::Lock,
}

impl ScreenAwake {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the screen is kept on.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Keeps the screen on, or lets it go dark again. Asking for what already
    /// holds does nothing.
    pub fn set(&mut self, event_loop: &dyn ActiveEventLoop, on: bool) {
        if !self.switch(on) {
            return;
        }

        #[cfg(target_os = "android")]
        android(event_loop, on);
        #[cfg(target_os = "ios")]
        ios(on);
        #[cfg(target_arch = "wasm32")]
        self.web.set(on);
        let _ = event_loop;
    }

    /// Records `on`, and says whether that changes anything.
    fn switch(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.on, on) != on
    }
}

#[cfg(target_os = "android")]
fn android(event_loop: &dyn ActiveEventLoop, on: bool) {
    use winit::platform::android::{ActiveEventLoopExtAndroid, activity::WindowManagerFlags};

    let flag: WindowManagerFlags = WindowManagerFlags::KEEP_SCREEN_ON;
    let none: WindowManagerFlags = WindowManagerFlags::empty();
    let (add, remove): (WindowManagerFlags, WindowManagerFlags) = if on { (flag, none) } else { (none, flag) };
    event_loop.android_app().set_window_flags(add, remove);
}

#[cfg(target_os = "ios")]
fn ios(on: bool) {
    use objc2::MainThreadMarker;
    use objc2_ui_kit::UIApplication;

    match MainThreadMarker::new() {
        Some(main) => UIApplication::sharedApplication(main).setIdleTimerDisabled(on),
        None => log::warn!("The screen can only be kept on from the main thread."),
    }
}

/// The browser side: `navigator.wakeLock`, bound by hand because `web-sys` only
/// offers it behind its unstable APIs.
#[cfg(target_arch = "wasm32")]
mod web {
    use std::{
        cell::{RefCell, RefMut},
        rc::Rc,
    };

    use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    #[wasm_bindgen]
    extern "C" {
        type WakeLock;

        #[wasm_bindgen(method)]
        fn request(this: &WakeLock, kind: &str) -> js_sys::Promise;

        type WakeLockSentinel;

        #[wasm_bindgen(method)]
        fn release(this: &WakeLockSentinel) -> js_sys::Promise;
    }

    /// What is wanted, the lock held if any, and what asks for it again when the
    /// tab comes back into view.
    #[derive(Default)]
    struct State {
        wanted:   bool,
        sentinel: Option<WakeLockSentinel>,
    }

    #[derive(Default)]
    pub struct Lock {
        state:    Rc<RefCell<State>>,
        watching: Option<Closure<dyn FnMut()>>,
    }

    impl Lock {
        pub fn set(&mut self, on: bool) {
            self.state.borrow_mut().wanted = on;
            if on {
                self.watch();
                request(&self.state);
            } else if let Some(sentinel) = self.state.borrow_mut().sentinel.take() {
                let _ = sentinel.release();
            }
        }

        /// Asks for the lock again each time the tab becomes visible, once.
        fn watch(&mut self) {
            if self.watching.is_some() {
                return;
            }
            let Some(document) = web_sys::window().and_then(|w: web_sys::Window| w.document()) else {
                return;
            };
            let state: Rc<RefCell<State>> = Rc::clone(&self.state);
            let shown: Closure<dyn FnMut()> = Closure::new(move || {
                let visible: bool = web_sys::window()
                    .and_then(|w: web_sys::Window| w.document())
                    .is_some_and(|d: web_sys::Document| !d.hidden());
                if visible && state.borrow().wanted {
                    request(&state);
                }
            });
            let added: Result<(), JsValue> =
                document.add_event_listener_with_callback("visibilitychange", shown.as_ref().unchecked_ref());
            if added.is_ok() {
                self.watching = Some(shown);
            }
        }
    }

    /// Asks the browser for a screen wake lock, keeping it if it is still wanted
    /// once granted. Browsers without the API, or refusing it, leave the screen
    /// as it is.
    fn request(state: &Rc<RefCell<State>>) {
        let Some(navigator) = web_sys::window().map(|w: web_sys::Window| w.navigator()) else {
            return;
        };
        let lock: JsValue =
            js_sys::Reflect::get(&navigator, &JsValue::from_str("wakeLock")).unwrap_or(JsValue::UNDEFINED);
        if lock.is_undefined() || lock.is_null() {
            log::debug!("This browser cannot keep the screen on.");
            return;
        }

        let promise: js_sys::Promise = lock.unchecked_into::<WakeLock>().request("screen");
        let state: Rc<RefCell<State>> = Rc::clone(state);
        spawn_local(async move {
            match JsFuture::from(promise).await {
                Ok(granted) => {
                    let sentinel: WakeLockSentinel = granted.unchecked_into();
                    let mut held: RefMut<State> = state.borrow_mut();
                    if held.wanted {
                        if let Some(old) = held.sentinel.replace(sentinel) {
                            let _ = old.release();
                        }
                    } else {
                        let _ = sentinel.release();
                    }
                }
                Err(e) => log::debug!("The browser would not keep the screen on: {e:?}"),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_off() {
        assert!(!ScreenAwake::new().is_on());
    }

    #[test]
    fn only_a_change_reaches_the_system() {
        let mut awake: ScreenAwake = ScreenAwake::new();
        assert!(!awake.switch(false));
        assert!(awake.switch(true));
        assert!(!awake.switch(true));
        assert!(awake.is_on());
        assert!(awake.switch(false));
        assert!(!awake.switch(false));
        assert!(!awake.is_on());
    }

    #[test]
    fn toggling_many_times_ends_where_last_asked() {
        let mut awake: ScreenAwake = ScreenAwake::new();
        let changes: usize = (0..9).filter(|i: &i32| awake.switch(i % 2 == 0)).count();
        assert_eq!(changes, 9);
        assert!(awake.is_on());
        assert!(awake.switch(false));
        assert!(!awake.is_on());
    }
}

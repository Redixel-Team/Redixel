//! Stopping a browser game's engine from the page, so that a page showing one
//! game after another runs one engine at a time.

use std::cell::RefCell;

use js_sys::{Function, Promise};
use wasm_bindgen::JsValue;
use winit::event_loop::EventLoopProxy;

/// Whether an engine is running in this page and how to wake its loop, and
/// what the page waits on until it has stopped.
#[derive(Default)]
struct Control {
    proxy:     Option<EventLoopProxy>,
    requested: bool,
    stopped:   Vec<Function>,
}

thread_local! {
    static CONTROL: RefCell<Control> = RefCell::new(Control::default());
}

/// Records that an engine runs, woken through `proxy`.
pub(crate) fn running(proxy: EventLoopProxy) {
    CONTROL.with_borrow_mut(|control: &mut Control| {
        control.proxy = Some(proxy);
        control.requested = false;
    });
}

/// Whether the page asked the engine to stop.
pub(crate) fn requested() -> bool {
    CONTROL.with_borrow(|control: &Control| control.requested)
}

/// Records that the engine has stopped, letting go of its loop, and settles
/// whatever the page was waiting on.
pub(crate) fn stopped() {
    let waiting: Vec<Function> = CONTROL.with_borrow_mut(|control: &mut Control| {
        control.proxy = None;
        control.requested = false;
        std::mem::take(&mut control.stopped)
    });
    for resolve in waiting {
        let _ = resolve.call0(&JsValue::UNDEFINED);
    }
}

/// Asks the engine running in this page to stop: its loop ends, and with it
/// the window's listeners, and the GPU device is given back. The promise
/// settles once all of that is done, at once if no engine runs.
pub fn shut_down() -> Promise {
    Promise::new(&mut |resolve: Function, _reject: Function| {
        let proxy: Option<EventLoopProxy> = CONTROL.with_borrow_mut(|control: &mut Control| {
            let proxy: Option<EventLoopProxy> = control.proxy.clone();
            if proxy.is_some() {
                control.requested = true;
                control.stopped.push(resolve.clone());
            }
            proxy
        });
        match proxy {
            Some(proxy) => proxy.wake_up(),
            None => {
                let _ = resolve.call0(&JsValue::UNDEFINED);
            }
        }
    })
}

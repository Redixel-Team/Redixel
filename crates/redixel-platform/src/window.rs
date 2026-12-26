#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use std::{sync::Arc, time::Duration};

use redixel_core::RedixelError;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::LogicalSize;
use winit::{
    dpi::PhysicalSize,
    event_loop::ActiveEventLoop,
    monitor::Fullscreen,
    window::{Window, WindowAttributes},
};

/// How long a fullscreen request is taken at its word before the window is
/// asked again: platforms answer one a few frames later, and a browser that
/// refuses it never does.
const FULLSCREEN_ANSWER: Duration = Duration::from_secs(1);

#[derive(Debug, Clone)]
pub struct WindowConfig {
    pub title:       String,
    pub width:       u32,
    pub height:      u32,
    pub fullscreen:  bool,
    /// Whether the title bar shows the frame rate, and the network RTT when
    /// connected, after the title.
    pub title_stats: bool,
}

/// Owns the OS window and exposes a minimal surface for the rest of the engine.
///
/// Nothing outside this crate should hold a direct reference to the underlying
/// `winit::Window` — use the methods here instead.
#[derive(Debug)]
pub struct WindowManager {
    window: Arc<dyn Window>,
    // The browser tab's title belongs to the host page, so the web build never reads this.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    title:  String,
    asked:  Option<(bool, Instant)>,
}

impl WindowManager {
    pub fn new(event_loop: &dyn ActiveEventLoop, config: &WindowConfig) -> Result<Self, RedixelError> {
        let attrs: WindowAttributes = Self::build_attributes(config)?;

        Ok(Self {
            window: Arc::from(event_loop.create_window(attrs)?),
            title:  config.title.clone(),
            asked:  None,
        })
    }

    /// Returns a cloned `Arc` so the renderer can share ownership of the window.
    pub fn window_arc(&self) -> Arc<dyn Window> {
        self.window.clone()
    }

    pub fn surface_size(&self) -> PhysicalSize<u32> {
        self.window.surface_size()
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    /// Asks for fullscreen, borderless on the current monitor, or for a window.
    pub fn set_fullscreen(&mut self, on: bool) {
        self.window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        self.asked = Some((on, Instant::now()));
    }

    /// Whether the window is fullscreen, or what was last asked while the
    /// platform may still be answering it.
    pub fn fullscreen(&self) -> bool {
        let now: bool = self.window.fullscreen().is_some();
        match self.asked {
            Some((on, at)) if on != now && at.elapsed() < FULLSCREEN_ANSWER => on,
            _ => now,
        }
    }

    /// Requests a physical surface size. Some display systems apply it
    /// asynchronously and report the result in a later resize event.
    pub fn request_surface_size(&self, width: u32, height: u32) -> Option<PhysicalSize<u32>> {
        self.window
            .request_surface_size(PhysicalSize::new(width, height).into())
    }

    /// Updates the title bar with the configured title followed by the current
    /// FPS, and the network RTT in milliseconds when `rtt_ms` is `Some` (a
    /// connected client). No-op on WASM.
    #[allow(unused_variables)]
    pub fn set_title_stats(&self, fps: f64, rtt_ms: Option<f64>) {
        #[cfg(not(target_arch = "wasm32"))]
        match rtt_ms {
            Some(ms) => self
                .window
                .set_title(&format!("{} — {fps:.0} FPS — {ms:.0} ms", self.title)),
            None => self.window.set_title(&format!("{} — {fps:.0} FPS", self.title)),
        }
    }

    fn build_attributes(config: &WindowConfig) -> Result<WindowAttributes, RedixelError> {
        let attrs: WindowAttributes = WindowAttributes::default().with_title(config.title.clone());
        Self::apply_platform_attrs(attrs, config)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_platform_attrs(
        mut attrs: WindowAttributes,
        config: &WindowConfig,
    ) -> Result<WindowAttributes, RedixelError> {
        attrs = attrs.with_surface_size(LogicalSize::new(config.width, config.height));

        if config.fullscreen {
            attrs = attrs.with_fullscreen(Some(winit::monitor::Fullscreen::Borderless(None)));
        }

        Ok(attrs)
    }

    #[cfg(target_arch = "wasm32")]
    fn set_css_property(style: &web_sys::CssStyleDeclaration, prop: &str, val: &str) -> Result<(), RedixelError> {
        style
            .set_property(prop, val)
            .map_err(|_| RedixelError::JsException("Failed to set CSS property.".into()))
    }

    #[cfg(target_arch = "wasm32")]
    fn apply_platform_attrs(attrs: WindowAttributes, config: &WindowConfig) -> Result<WindowAttributes, RedixelError> {
        use winit::platform::web::WindowAttributesWeb;

        let web_window: web_sys::Window =
            web_sys::window().ok_or(RedixelError::JsException("Global 'window' not found.".into()))?;

        let document: web_sys::Document = web_window
            .document()
            .ok_or(RedixelError::JsException("Global 'document' not found.".into()))?;

        let body: web_sys::HtmlElement = document
            .body()
            .ok_or(RedixelError::JsException("Global 'body' not found.".into()))?;

        let canvas: web_sys::HtmlCanvasElement = match document.get_element_by_id("redixel-canvas") {
            Some(elem) => elem
                .dyn_into::<web_sys::HtmlCanvasElement>()
                .map_err(|_| RedixelError::JsException("Element is not a <canvas>.".into()))?,
            None => {
                log::info!("Injecting Redixel canvas into DOM...");

                let elem: web_sys::Element = document
                    .create_element("canvas")
                    .map_err(|_| RedixelError::JsException("Failed to create <canvas>.".into()))?;

                elem.set_id("redixel-canvas");

                body.append_child(&elem)
                    .map_err(|_| RedixelError::JsException("Failed to append canvas to body.".into()))?;

                elem.dyn_into::<web_sys::HtmlCanvasElement>().unwrap()
            }
        };

        let body_style: web_sys::CssStyleDeclaration = body.style();
        let canvas_style: web_sys::CssStyleDeclaration = canvas.style();

        Self::set_css_property(&body_style, "margin", "0")?;
        Self::set_css_property(&body_style, "padding", "0")?;
        Self::set_css_property(&body_style, "overflow", "hidden")?;

        Self::set_css_property(&body_style, "display", "flex")?;
        Self::set_css_property(&body_style, "justify-content", "center")?;
        Self::set_css_property(&body_style, "align-items", "center")?;
        Self::set_css_property(&body_style, "height", "100vh")?;

        if config.fullscreen {
            Self::set_css_property(&canvas_style, "width", "100vw")?;
            Self::set_css_property(&canvas_style, "height", "100vh")?;
        } else {
            Self::set_css_property(&canvas_style, "width", &format!("{}px", config.width))?;
            Self::set_css_property(&canvas_style, "height", &format!("{}px", config.height))?;
        }

        let web_attrs: WindowAttributesWeb = WindowAttributesWeb::default().with_canvas(Some(canvas));
        Ok(attrs.with_platform_attributes(Box::new(web_attrs)))
    }
}

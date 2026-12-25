# Running on Web (WASM)

Redixel uses a pure-Rust pipeline for WebAssembly, requiring no manual HTML or JS files.

1.  **Install the WASM target and server runner:**

    ```sh
    rustup target add wasm32-unknown-unknown
    cargo install wasm-server-runner
    ```

2.  **Configure your game's project** in `.cargo/config.toml`, so that `cargo run` serves the build. The `net` feature does not compile for the browser without the flag:

    ```toml
    [target.wasm32-unknown-unknown]
    runner = "wasm-server-runner"
    rustflags = ["--cfg=web_sys_unstable_apis"]
    ```

3.  **Run your game:**

    ```sh
    cargo run --release --target wasm32-unknown-unknown
    ```

> This will automatically compile, generate bindings and start a local server at `http://127.0.0.1:1334`.

> **Audio:** browsers keep audio blocked until the page receives a user gesture, so sound starts on the first key press, click or touch. Music started before then begins at that moment; sound effects played before then are dropped.

## WebGPU on Linux (Chromium-based browsers)

On Linux, **WebGPU is not fully enabled by default** on Chrome, Edge, Chromium, Opera, or Brave.
As documented in the official GPUWeb Implementation Status, Linux support is **behind flags**.

To run Redixel with WebGPU enabled on Linux, launch your browser with:

```sh
microsoft-edge \
  --enable-unsafe-webgpu \
  --ozone-platform=x11 \
  --use-angle=vulkan \
  --enable-features=Vulkan,VulkanFromANGLE
```

Or for Chrome/Chromium:

```sh
chromium \
  --enable-unsafe-webgpu \
  --ozone-platform=x11 \
  --use-angle=vulkan \
  --enable-features=Vulkan,VulkanFromANGLE
```

> Reference: [WebGPU Implementation Status](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status#implementation-status)

> **Note (Wayland):** These flags force XWayland, which can hurt performance. For best results, log into an **Xorg/X11 session** first.

## Fatal errors

An error that stops the engine is logged to the console, and the page hears of it too, so that it can show a message rather than guess from the console. An error while the module starts, before the engine's loop is up, rejects the promise of its initialisation. Any later one, such as no WebGPU or WebGL2 adapter being found, the GPU device being lost or a panic, dispatches a `redixel-fatal` event on `window`, whose `detail` is the message:

```js
window.addEventListener("redixel-fatal", (event) => showCrash(event.detail));
await init();
```

## Stopping and starting again

A page that shows one game after another, rather than one per page, stops each before the next. The module exports `shutdown`, which ends the engine's loop, removes its listeners and gives the GPU back, returning a promise that settles once it has, and `restart`, which starts the engine again afterwards. Initialising a module a second time does not start its engine again, so a game shown again is restarted rather than loaded anew, and its `.wasm` is not downloaded twice:

```js
const game = await import("./my_game.js");
await game.default();      // starts the engine
await game.shutdown();     // stops it
game.restart();            // starts it again
```

`games_manifest.json` gives each game a `version` that changes with its build, for a page to put in the URLs it loads the game from, so that a new build is not hidden behind a cached one.

## Keeping the screen on

A device left untouched dims its screen, locks and suspends the game. A game that should stay on, such as one being watched or one hosting a match, asks for it with `GameContext::set_keep_screen_on(true)` and turns it off the same way. It is off by default. In the browser it holds a screen wake lock, which the browser lets go of while the tab is hidden and the engine asks for again once it is visible. Browsers without the Screen Wake Lock API, and pages not served over HTTPS or `localhost`, leave the screen as it is.

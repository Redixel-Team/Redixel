# Redixel Configuration Guide

This document details the configuration options available for the **Redixel** engine. The configuration is read at startup from `config/config.json`, resolved **relative to the process's working directory** — so run a game from the directory that holds its `config/` folder. Any missing or malformed key falls back to its default.

> **Desktop only.** The browser has no filesystem and mobile apps start in their own working directory, so on Web, Android and iOS the file is never found and every value below uses its default.

## Structure Overview

The configuration is divided into five main sections:

1.  **[app](#app)**: General application metadata.
2.  **[engine](#engine)**: Simulation timing.
3.  **[window](#window)**: Display and windowing settings.
4.  **[renderer](#renderer)**: Graphics API and presentation logic.
5.  **[audio](#audio)**: Master and per-channel volume.

---

### `app`

General application settings.

| Field  | Type   | Description                                                                                        |
| :----- | :----- | :------------------------------------------------------------------------------------------------- |
| `name` | String | The name of the application, shown in the window title (followed by the live FPS) and the taskbar. |

**Example:**

```json
"app": {
    "name": "Redixel"
}
```

---

### `engine`

Settings for the fixed-update simulation loop.

| Field      | Type  | Description                                                                                                                                            |
| :--------- | :---- | :----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tickrate` | Float | Rate in Hz of `on_fixed_update`, independent of the render framerate (default `60.0`). A networked client adopts the server's tickrate once connected. |

**Example:**

```json
"engine": {
    "tickrate": 60.0
}
```

---

### `window`

Settings controlling the application window dimensions and behavior.

| Field                    | Type    | Description                                                                                                                                                                                                                                                                                                   |
| :----------------------- | :------ | :------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `width`                  | Integer | The initial width of the window in pixels.                                                                                                                                                                                                                                                                    |
| `height`                 | Integer | The initial height of the window in pixels.                                                                                                                                                                                                                                                                   |
| `fullscreen`             | Boolean | `true` to start in fullscreen mode, `false` for windowed mode.                                                                                                                                                                                                                                                |
| `title_stats`            | Boolean | `true` to show the FPS, and the network RTT when connected, after the title in the title bar (default `false`). Ignored on the web.                                                                                                                                                                             |
| `target_fps`             | Float   | Cap on the render loop's frames per second (`0` uncaps it). Ignored on the web, where the browser paces frames.                                                                                                                                                                                               |
| `event_pump_interval_us` | Integer | How long, in microseconds, frames may run back to back before window events are dispatched again (default `500` on desktop). Input is at most this late; below `1 000 000 / value` FPS it changes nothing. `0` returns to the event loop after every frame, which costs about a dozen system calls per frame. Ignored on Windows and the web. |

**Example:**

```json
"window": {
    "width": 1280,
    "height": 720,
    "fullscreen": false,
    "title_stats": true,
    "target_fps": 60.0,
    "event_pump_interval_us": 500
}
```

---

### `renderer`

Technical settings for the graphics backend.

**Note:** `backend` and `present_mode` are **integer mappings** that correspond directly to the underlying graphics library's enums (e.g., `wgpu_types::Backends` and `wgpu_types::PresentMode`).

#### `avoid_gpu_irq_cpus`

Boolean, `true` by default on Linux and ignored elsewhere. Moves the frame thread off the CPUs that service the GPU's interrupts, read from `/proc/interrupts`. A GPU raises thousands of interrupts a second while frames are in flight, and a frame thread placed on the CPU that services them can run its frame work at half speed for the whole session. `false` leaves the thread wherever the scheduler puts it.

#### `backend`

Determines which Graphics API (driver) the engine uses to render. Natively the engine tries Vulkan, Metal, DX12 and OpenGL in that order, skipping any this value excludes or the platform lacks, and falls back to the next when one fails to start.

| Value | Backend API    | Description                                                                |
| :---- | :------------- | :------------------------------------------------------------------------- |
| **0** | **Auto / All** | Automatically selects the best supported backend for the system. (Default) |
| **1** | **Vulkan**     | Forces the Vulkan backend.                                                 |
| **2** | **OpenGL**     | Forces the OpenGL backend.                                                 |
| **3** | **Metal**      | Forces Apple Metal (macOS/iOS only).                                       |
| **4** | **DirectX 12** | Forces DirectX 12 (Windows only).                                          |
| **5** | **WebGPU**     | Forces the WebGPU backend (Browser/Wasm).                                  |
| **6** | **Primary**    | Selects the primary backend for the platform.                              |
| **7** | **Secondary**  | Selects the secondary/fallback backend.                                    |

#### `internal_width`, `internal_height`

Integers, `0` by default. When both are set, the game renders at this resolution and the result is scaled to the window without distortion, with black bars where the proportions differ. A game that calls `GameContext::set_internal_resolution` overrides them, and does so on every platform.

- `internal_scaling`: `"fit"` (default) for as large as fits, or `"integer"` for the largest whole multiple, which keeps pixel art even.
- `internal_filter`: `"nearest"` (default) for hard-edged pixels, or `"linear"` for smooth ones.

#### `present_mode`

Determines how the engine synchronizes with the display (VSync behavior).

| Value | Mode            | Description                                                                                                                         |
| :---- | :-------------- | :---------------------------------------------------------------------------------------------------------------------------------- |
| **0** | **AutoVsync**   | Use VSync if supported, otherwise fallback. Best for tearing-free mobile/low-power usage.                                           |
| **1** | **AutoNoVsync** | Try to disable VSync for lowest latency.                                                                                            |
| **2** | **Fifo**        | **(VSync)** hard cap. The presentation queue is First-In-First-Out. Tearing is impossible.                                          |
| **3** | **FifoRelaxed** | Similar to Fifo, but if the app is late, it presents immediately (might tear).                                                      |
| **4** | **Immediate**   | **(No VSync)**. Images are presented immediately. Lowest latency, but screen tearing will occur.                                    |
| **5** | **Mailbox**     | **(Fast VSync)**. The system waits for VSync but constantly replaces the queued image with the newest one. Low latency, no tearing. |

#### `present_spin`

Boolean, `true` by default on desktop and `false` on Android and iOS. Native renderers present each frame on a dedicated thread; with this on, the frame thread busy-waits for at most 2 ms for the previous present instead of sleeping, which saves the wake-up latency at the cost of a busy core while waiting. The web build ignores it.

**Example:**

```json
"renderer": {
    "present_mode": 0,
    "backend": 0,
    "avoid_gpu_irq_cpus": true,
    "present_spin": true,
    "internal_width": 0,
    "internal_height": 0,
    "internal_scaling": "fit",
    "internal_filter": "nearest"
}
```

---

### `audio`

Master and per-channel volume, each from `0.0` (silent) to `1.0` (unattenuated); values outside that range are clamped.

Unlike the other sections, the engine also writes this one back: a volume the game changed with `GameContext::set_master_volume` or `set_channel_volume` is saved to `config.json` when the app exits cleanly, leaving every other key and its order untouched. Nothing is written if the file failed to load, and the web build has no file to write to.

| Field           | Type  | Description                                          |
| :-------------- | :---- | :--------------------------------------------------- |
| `master_volume` | Float | Overall volume, multiplied into both channels below. |
| `sfx_volume`    | Float | Volume of sound effects played with `play_sound`.    |
| `music_volume`  | Float | Volume of music played with `play_music`.            |

**Example:**

```json
"audio": {
    "master_volume": 1.0,
    "sfx_volume": 1.0,
    "music_volume": 1.0
}
```

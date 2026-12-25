# Running on iOS

Redixel supports iOS through the same `Game`/`GameContext` API as every other platform, exposed via an `ios_main` entry point — the same idea as Android's JNI-loaded `android_main`, just embedded into an Xcode project instead of loaded by the OS directly.

> **Requires a Mac with Xcode.** Building for iOS needs Apple's proprietary SDK and frameworks (Foundation, UIKit, Metal), which only ship with Xcode — there is no cross-compilation path from Linux or Windows.

1. **Add the target:**

   ```sh
   rustup target add aarch64-apple-ios
   ```

2. **Set up your game's `Cargo.toml`:** Xcode links the game as a static library, so `crate-type` needs `staticlib` (see [your game's project](../getting-started.md#your-games-project)).

3. **Build the library:**

   ```sh
   cargo build --release --target aarch64-apple-ios --lib
   ```

4. **Embed it in an Xcode project:** link the static library (`libmy_game.a` for a package named `my_game`, in `target/aarch64-apple-ios/release/`) into an Xcode app target with no competing `main.swift`/`AppDelegate`, set `ios_main` as that target's entry point, then build/run from Xcode as usual.

> **Note:** Redixel doesn't generate the `.xcodeproj`/`.ipa` itself — that project lives in Xcode.

## Keeping the screen on

A device left untouched dims its screen, locks and suspends the game. A game that should stay on, such as one being watched or one hosting a match, asks for it with `GameContext::set_keep_screen_on(true)` and turns it off the same way. It is off by default. On iOS it turns off the application's idle timer.

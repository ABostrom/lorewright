# Lorewright on a phone

An Android app for reading and searching a vault, with or without a connection. It keeps a copy of a
public GitHub repository on the phone and fetches only what changed when asked for the latest. It
can't edit yet, and nothing it does changes the repository.

- `ui/`: the screens, in plain HTML, CSS and JavaScript.
- `../crates/mobile`: the engine they ask for everything, built on `lorewright-core`. Tested with the
  rest of the workspace.
- `MainActivity.kt`: replaces the one `tauri android init` makes, to keep the phone's clock readable.
- `src-tauri/`: the Android shell ([Tauri](https://tauri.app)). A workspace of its own, so building
  Lorewright never needs Tauri.

## Working on it

The screens run in a browser on a computer, with the real engine behind them:

```
cargo run -p lorewright-mobile --example serve -- /tmp/phone-vault
```

Then open http://127.0.0.1:4177 in the browser's phone view.

For the app itself you need the Android SDK and NDK, and
`rustup target add aarch64-linux-android x86_64-linux-android`. The commands are the steps of
`.github/workflows/phone.yml`, which builds the APK on every change and tries it in an emulator with
`try-apk.py`. The Android project (`src-tauri/gen`) is made by `tauri android init` and not kept.

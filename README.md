# Gesto for Windows

System-wide mouse gestures for Windows 11. Draw a gesture with the mouse and trigger an action in any app, without the keyboard.

This is a Rust port of [Gesto](https://github.com/paulp143/Gesto), which runs on macOS and Linux (X11).

> **Status:** Early development, no release yet. Mouse gestures trigger shortcuts in the foreground app, close its window or open the Gesto settings. While you draw, a small HUD shows the recognized directions, the action and up to three possible next gestures. The settings window changes gestures, shortcuts, the trigger button, the look of the trail, the HUD and the apps to leave out; everything is stored in [settings files](docs/settings.md) that you can also edit yourself. A tray icon opens the settings, pauses and resumes gestures, opens the settings folder, turns starting at login on or off (off by default) and quits Gesto. While gestures are paused, the right mouse button behaves as if Gesto were not running. There is no installer yet. The settings window does not support screen readers yet.

## Platforms

- Windows 11 x86_64
- Windows 11 aarch64 (ARM64)

Windows 10 is not a supported target.

## Privacy

Gesto collects no data. Gestures, keystrokes and text are never stored, logged or transmitted. The background process and the settings window have no network access. Settings are kept locally in `%APPDATA%\Gesto`. Starting at login is a single entry in the current user's registry.

## Building

You need [rustup](https://rustup.rs). The toolchain is pinned in `rust-toolchain.toml` and installed automatically on the first build.

The tests of `gesto-core` compare it with the original files of Gesto v1.6.0. Before running them, clone that release once and point `GESTO_REFERENCE_DIR` to it with an absolute path. Without the variable the tests fail.

```sh
git clone --depth 1 --branch v1.6.0 https://github.com/paulp143/Gesto target/gesto-reference
```

PowerShell:

```powershell
$env:GESTO_REFERENCE_DIR = (Resolve-Path target/gesto-reference).Path
```

POSIX shell:

```sh
export GESTO_REFERENCE_DIR="$PWD/target/gesto-reference"
```

Then:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
```

## License

Licensed under the [Apache License 2.0](LICENSE).

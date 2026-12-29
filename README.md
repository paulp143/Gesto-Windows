# Gesto for Windows

System-wide mouse gestures for Windows 11. Draw a gesture with the mouse and trigger an action in any app, without the keyboard.

This is a Rust port of [Gesto](https://github.com/paulp143/Gesto), which runs on macOS and Linux (X11).

> **Status:** Early development, no release yet. Mouse gestures trigger shortcuts in the foreground app. You can change the gestures, the trigger button and the apps to leave out in [settings files](docs/settings.md). A tray icon pauses and resumes gestures, opens the settings folder, turns starting at login on or off (off by default) and quits Gesto. While gestures are paused, the right mouse button behaves as if Gesto were not running. **Settings…** in the tray menu opens a settings window, which is still being built. There is no installer yet.

## Platforms

- Windows 11 x86_64
- Windows 11 aarch64 (ARM64)

Windows 10 is not a supported target.

## Privacy

Gesto collects no data. Gestures, keystrokes and text are never stored, logged or transmitted. The background process has no network access. Settings are kept locally in `%APPDATA%\Gesto`. Starting at login is a single entry in the current user's registry.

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

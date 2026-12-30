# Gesto for Windows

System-wide mouse gestures for Windows 11. Draw a gesture with the mouse and trigger an action in any app, without the keyboard.

## Install

1. Download the setup file from the [latest release](https://github.com/paulp143/Gesto-Windows/releases/latest) (Windows 11, x64 and ARM64).
2. Start it. Gesto is not signed yet, so Windows shows a warning: choose **More info**, then **Run anyway**.

No administrator rights needed. More in the [installation guide](docs/installation.md): checking the file, updating, uninstalling.

## Use

Hold the right mouse button, draw, release. While you draw, Gesto shows the action and possible next gestures. The icon in the notification area opens the settings and pauses Gesto. Everything is stored in [settings files](docs/settings.md) that you can also edit yourself.

## Privacy

Gesto collects no data and has no network access. Gestures, keystrokes and text are never stored, logged or transmitted.

## More

- [Building from source](docs/building.md)
- [Gesto for macOS and Linux](https://github.com/paulp143/Gesto), the original of this Rust port

Licensed under the [Apache License 2.0](LICENSE).

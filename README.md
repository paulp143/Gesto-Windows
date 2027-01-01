# Gesto for Windows

System-wide mouse gestures for Windows 11. Draw a gesture with the mouse and trigger an action in any app, without the keyboard.

## Install

1. Download the setup file from the [latest release](https://github.com/paulp143/Gesto-Windows/releases/latest) (Windows 11, x64 and ARM64).
2. Start it. Gesto is not signed yet, so Windows shows a warning. If the file comes from that page, choose **More info**, then **Run anyway**.

No administrator rights needed. More in the [installation guide](docs/installation.md): checking the file, updating, uninstalling.

## Use

Hold the right mouse button, draw, release. For example, left goes back and right goes forward. While you draw, Gesto shows the action and possible next gestures. A short tutorial shows you how when you start Gesto for the first time. The icon in the notification area opens the settings and pauses Gesto. Your settings are stored in [files](docs/settings.md) that you can also edit yourself.

## Privacy

Gesto collects no data. What you draw and type is never stored, logged or transmitted. Only gestures, shortcuts and settings that you set up yourself are saved, on your PC. If you block websites, Gesto reads the address bar of your browser and compares it in memory only.

Gesto uses the network only if you turn on the update check, which is off by default. It then asks GitHub for the latest version at every start and when you press **Check now**. It downloads a new version only when you press **Install now**. GitHub sees your IP address; nothing else about you or your PC is sent, only the version of Gesto.

## More

- [Website](https://paulp143.github.io/Gesto-Windows/), where you can try the gestures
- [Building from source](docs/building.md)
- [Gesto for macOS and Linux](https://github.com/paulp143/Gesto), the original of this Rust port

Licensed under the [Apache License 2.0](LICENSE).

# Installing Gesto

Gesto runs on Windows 11, on x64 and ARM64. One setup file covers both. You need no administrator rights.

## Install

1. Download `Gesto-Setup-X.Y.Z.exe` from the [latest release](https://github.com/paulp143/Gesto-Windows/releases/latest).
2. If you like, [check the file](#check-the-file).
3. Start it. Gesto is not signed, so Windows may show “Windows protected your PC”. Choose **More info**, then **Run anyway**.
4. Follow the setup. **Launch at login** is off; you can change it later in the settings.

Start the setup normally. It refuses to run with “Run as administrator”, because Gesto is meant to run without administrator rights.

Gesto is installed for your user account in `%LOCALAPPDATA%\Programs\Gesto`. The start menu has **Gesto** and **Gesto Settings**.

## Check the file

The release page lists the SHA-256 checksum. Compare it in PowerShell:

```powershell
Get-FileHash .\Gesto-Setup-X.Y.Z.exe
```

With the [GitHub CLI](https://cli.github.com) you can also check that GitHub built the file from this repository:

```powershell
gh attestation verify .\Gesto-Setup-X.Y.Z.exe --repo paulp143/Gesto-Windows
```

## Update

Gesto does not look for updates by itself. The settings window shows your version under **General**. To update, download the new setup file and start it. It closes Gesto, replaces it and starts it again at the end. Your settings stay as they are.

If the setup says that Gesto could not be closed, quit Gesto from its icon in the notification area and try again.

## Uninstall

Open **Settings → Apps → Installed apps** in Windows and uninstall Gesto. You are asked whether to delete your settings in `%APPDATA%\Gesto` as well. The default is to keep them.

## If something does not work

[Open an issue](https://github.com/paulp143/Gesto-Windows/issues/new) and name the version of Gesto, the version of Windows, and whether your PC is x64 or ARM64.

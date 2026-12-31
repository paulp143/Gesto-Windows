# Installing Gesto

Gesto runs on Windows 11, on x64 and ARM64. One setup file covers both. You need no administrator rights.

## Install

1. Download `Gesto-Setup-X.Y.Z.exe` from the [latest release](https://github.com/paulp143/Gesto-Windows/releases/latest).
2. If you like, [check the file](#check-the-file).
3. Start it. Gesto is not signed, so Windows may show “Windows protected your PC”. If the file comes from the release page above, choose **More info**, then **Run anyway**. Stop if Windows reports a virus instead.
4. Follow the setup. **Launch at login** is off; you can change it later in the settings.

Start the setup normally. It refuses to run with “Run as administrator”, because Gesto is meant to run without administrator rights.

Do not turn off SmartScreen, Smart App Control or your virus scanner for Gesto. If Smart App Control blocks the setup, Gesto cannot be installed on that PC for now.

Gesto is installed for your user account in `%LOCALAPPDATA%\Programs\Gesto`. The start menu has **Gesto** and **Gesto Settings**.

## Check the file

The release page lists the SHA-256 checksum. It shows that the download is complete. Open PowerShell in the folder with the file and compare it. Upper and lower case do not matter:

```powershell
Get-FileHash .\Gesto-Setup-X.Y.Z.exe
```

With the [GitHub CLI](https://cli.github.com) and a GitHub account you can also check that the file comes from the release workflow of this repository. Run `gh auth login` once before, and put in your version in both places:

```powershell
gh attestation verify .\Gesto-Setup-X.Y.Z.exe --repo paulp143/Gesto-Windows --signer-workflow paulp143/Gesto-Windows/.github/workflows/release.yml --source-ref refs/tags/vX.Y.Z
```

The file that ends in `.sig` is for Gesto itself: the update check uses it to make sure that a new version is genuine. You do not need it.

If this check fails, do not start the file.

## Update

Turn on **Check for updates** under **General** in the settings. Gesto then looks for a new version at every start and tells you. **Install now** downloads the setup file, checks its signature, asks you once and restarts Gesto. Your settings stay as they are. Nothing is downloaded without your click.

Version 0.1.0 and the pre-release 0.1.1 cannot do this yet. To update from them, or if you keep the check off, download the new setup file and start it. If Gesto is running, the setup closes it and starts it again at the end.

If the setup says that Gesto could not be closed, quit Gesto from its icon in the notification area, close the settings window and try again.

## Uninstall

Open **Settings → Apps → Installed apps** in Windows and uninstall Gesto. You are asked whether to delete your settings in `%APPDATA%\Gesto` as well. The default is to keep them.

## If something does not work

[Open an issue](https://github.com/paulp143/Gesto-Windows/issues/new) and name the version of Gesto, the version of Windows, and whether your PC is x64 or ARM64.

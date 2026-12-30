# Settings

Gesto for Windows reads its settings from `settings.json` in the Gesto folder:

```
%APPDATA%\Gesto
```

The easiest way to change settings is the settings window: choose **Settings…** in the tray menu.
It changes only what you change there. Everything else in the file stays as it is, including
entries that this version does not know.

The folder is created when Gesto starts. `settings.json` is created at the first start, because Gesto notes there which news you have seen.
A missing file means the defaults. If the file is broken when something is saved, the broken text is
kept as `settings.json.invalid`.

Every start, and every later load, writes `load-report.txt` next to it. The report lists what
Gesto skipped, replaced or ignored, one line per problem, with the file, the place and the reason.
It never contains values from your file, and it holds at most 200 lines. A new report replaces the
old one.

## Profiles

Your own app profiles go into the `profiles` folder next to `settings.json`, one JSON file per app:

```
%APPDATA%\Gesto\profiles\work.json
```

The file has the same format as the profiles of Gesto for macOS and Linux. Its
`bundleIdentifier` is the name of the program's `.exe` file, for example `work.exe`. Case does not
matter.

- A profile for an app that has no bundled profile adds that app.
- A profile for an app that has a bundled profile replaces the bundled profile completely. The
  report says so.
- If two files give the same app, the file that comes first by name wins, and the report names the
  other one.
- A file that cannot be read as a profile keeps the last valid version of it, or the bundled
  profile if there was none. The report says which applies.
- Deleting a file brings back the bundled profile of that app.

Only files ending in `.json` are read, and subfolders are ignored.

The tray menu has an entry **Open Settings Folder**, which opens the Gesto folder in Explorer. The
folder is created again if you deleted it.

## Format

The format is the same as in Gesto for macOS and Linux. Unknown keys are ignored. A field with a
wrong type, or an entry that cannot be used, takes its default and is reported. The other entries
still apply.

### Global gestures

`globalBindingOverrides` changes gestures for every app. Each entry names a gesture and exactly
one of these keys:

| Key | Meaning |
|---|---|
| `action` | A built-in action, by name: `"back"`, `"forward"`, `"undo"`, `"redo"`, `"closeTab"`, `"reopenTab"`, `"openSettings"`, `"closeWindow"` or `"openGestoSettings"`. Other names are reported, because this version cannot carry them out. |
| `userShortcut` | The id of an entry in `userShortcuts`. |
| `removed` | `true` removes the gesture's default. |
| `system` | Reported and ignored: system functions do not run on Windows yet. |
| `activateApp` | Reported and ignored: bringing apps to the front does not run on Windows yet. |

A gesture is a list of directions, `"up"`, `"down"`, `"left"` or `"right"`. The first valid entry
of a gesture wins.

```json
{
  "globalBindingOverrides": [
    { "gesture": ["left"], "removed": true },
    { "gesture": ["up", "right"], "userShortcut": "reload" }
  ]
}
```

### Your shortcuts

`userShortcuts` defines shortcuts with an id and a title. A shortcut uses the key and modifiers
of a profile file: a key such as `"r"`, `"leftArrow"` or `"tab"`, and modifiers such as `"command"`,
`"control"`, `"option"` or `"shift"`. The comma is the only punctuation key Gesto can send on Windows. Control together with
option cannot send a letter or digit, because Windows treats that combination as AltGr. Such a
shortcut is reported and dropped, and its gesture has no action.

```json
{
  "userShortcuts": [
    {
      "id": "reload",
      "title": "Reload",
      "shortcut": { "key": "r", "modifiers": ["control"] }
    }
  ]
}
```

### Changes for one app

`appProfiles` changes gestures for a single app. Each entry names the app by its `.exe` file name
(case does not matter) and has a `bindingOverrides` list, in the same format as
`globalBindingOverrides`, plus the key `profileShortcut`:

- `profileShortcut` takes the title of a shortcut that the app's profile already has, for example
  `"Reload"`. If the profile has no shortcut with that title, the gesture has no action, and the
  global gesture does not apply.
- `removed: true` removes the app's own binding of that gesture. The global gesture applies again.

The changes are laid over the app's profile: the bundled one, or your own file from `profiles`. An
app without a profile file gets a profile that holds only these changes.

```json
{
  "appProfiles": [
    {
      "bundleIdentifier": "chrome.exe",
      "bindingOverrides": [
        { "gesture": ["down", "right"], "profileShortcut": "Reload" },
        { "gesture": ["up", "left"], "removed": true }
      ]
    }
  ]
}
```

Set `"isEnabled": false` to switch off an app's profile, so the app uses the global gestures only.
`"deleted": true` does the same. Both have no effect on an app that has no profile file, except
that `deleted` leaves no profile for it. A second entry for the same app is reported and ignored.

### Excluded apps

`disabledApps` lists apps in which gestures are off. The right button, or the trigger you chose,
then behaves as if Gesto were not running: presses and releases go to the app unchanged. Gesto
follows the app in front, so switching apps with Alt+Tab takes effect at once.

```json
{
  "disabledApps": [
    { "bundleIdentifier": "game.exe", "name": "Game" },
    { "bundleIdentifier": "tool.exe", "paused": true }
  ]
}
```

`bundleIdentifier` is the `.exe` file name, and case does not matter. `name` is optional. An entry with
`"paused": true` stays in the file but does not exclude its app. The first entry of an app counts, and a
repeated one is reported.

Limits: Gesto learns of a switch just after it happens, so the first press right after switching may
still count for the app before it. Gesto may not be able to tell which app is in front, for example
for a window that runs with administrator rights, and then gestures stay on. Apps from the Microsoft
Store can appear as `applicationframehost.exe`, and an entry for them must use that name.

### Blocked websites

`disabledSites` lists websites on which gestures are off, in Chrome, Edge, Firefox and Brave, also
in private windows. The trigger then behaves as if Gesto were not running. An entry stands for the
domain and all its subdomains.

```json
{
  "disabledSites": ["figma.com", "docs.example.org"]
}
```

The settings window accepts a full address and keeps only its domain. In the file, an entry must be
the domain alone. Domains with letters such as `ü` are kept in their ASCII form, for example
`xn--mller-kva.de`. The first entry of a website counts, and a repeated one is reported.

Gesto for macOS and Linux can also block single links and pause entries. Windows reports such
entries and leaves them out. They stay in the file.

Gesto reads the address bar through the accessibility interface of Windows. It compares the address
in memory and never saves or sends it. If no website is listed, nothing is read.

Limits: The address is read just after you switch to a browser, a tab or a page, so the first press
right after that may still count for the page before it. While the cursor is in the address bar, the
state from before counts. If you empty the address bar on a blocked page, gestures stay on there until
the page is loaded again or you switch. If the address cannot be read, gestures stay on. A blocked
browser in `disabledApps` stays blocked on every page.

### Disabled actions and tolerance

`disabledActions` lists built-in actions that trigger nothing in any app, for example
`["back", "forward"]`.

`directionTolerance` sets the shortest movement, in pixels, that counts as a direction. It is an
integer from 5 to 80, the default is 20. Values outside the range are clamped.

```json
{
  "disabledActions": ["back"],
  "directionTolerance": 30
}
```

### Look of the trail

`trailStyle` and `trailEffects` set how the line of a gesture looks. A change applies from the next
stroke on.

| Field | Meaning | Default |
|---|---|---|
| `trailStyle.width` | Width of the line in pixels, 1 to 12 | 4 |
| `trailStyle.color` | `"accent"` for the accent color of Windows, or a color such as `"#3584E4"` | `"accent"` |
| `trailEffects.arrow` | Whether an arrow shows the direction | `true` |
| `trailEffects.arrowSize` | Size of the arrow in percent, 50 to 200 | 100 |

Numbers are rounded, and values outside the range are clamped. `trailEffects.glow` is ignored,
because the trail has no glow on Windows.

```json
{
  "trailStyle": { "width": 6, "color": "#3584E4" },
  "trailEffects": { "arrowSize": 150 }
}
```

### HUD

While you draw, a small box at the bottom center of the screen on which the stroke starts shows the recognized directions,
the action and up to three gestures that continue from there. It stays for a moment after the
release. `hudEnabled` set to `false` switches it off, the default is `true`. The trail does not
depend on it. A change applies from the next stroke on. Gesto for macOS and Linux does not know this key and ignores it.

```json
{ "hudEnabled": false }
```

### Trigger

`gestureTrigger` chooses the mouse button that starts a gesture. The default is the right button.

| Value | Button |
|---|---|
| `"secondaryButtonDrag"` | Right (the default) |
| `"middleButtonDrag"` | Middle |
| `"optionPrimaryButtonDrag"` | Left with alt |
| `"controlPrimaryButtonDrag"` | Left with control |
| `"shiftPrimaryButtonDrag"` | Left with shift |
| `{"button": 0}` to `{"button": 4}` | Left, right, middle, first side button, second side button |

```json
{ "gestureTrigger": { "button": 2 } }
```

The left button needs a modifier key to start a gesture, because a plain left click would delay every
click. A trigger can hold modifier keys, which are written as `"modifiers"` with the names `"control"`
(or `"command"`), `"shift"` and `"option"` (alt on Windows):

```json
{ "gestureTrigger": { "button": 0, "modifiers": ["control"] } }
```

The trigger starts a gesture only while exactly these keys are held. Another held key, even the
Windows key, lets the press pass to the app. Buttons 5 to 31 and key triggers are reported and not
used, and the right button applies in that case.

**Alt as a modifier:** Gesto sends a shortcut with the trigger keys released, and it keeps the menu bar
closed. In classic programs and in Explorer this works. Modern apps, such as the new Windows editor,
may still show their key hints in the menu bar. Control and shift are the safer choice for a trigger
modifier.

A stroke that is open when the trigger changes ends with its old button. The new button applies from
the next press on.

### Updates

`checksForUpdates` set to `true` lets Gesto ask GitHub for new versions. The default is `false`, and
then Gesto never uses the network. GitHub sees your IP address and the version of Gesto. Nothing
else is sent.

```json
{ "checksForUpdates": true }
```

Gesto writes `announcedUpdate` itself: the newest version it has told you about, so that each version is announced once.

Gesto writes `releaseNotesSeen` and `tutorialFinished` itself. `releaseNotesSeen` is the newest version whose news you have seen. `tutorialFinished` is `true` once you have finished or skipped the tutorial.

### Pause

`gesturesEnabled` is `false` to pause gestures. The pause from the tray menu and the switch in the
settings window write this key, so the pause survives a restart. A change of the key in the file
takes effect at once, and an unchanged key does not undo a pause that could not be saved. If the file cannot be written, Gesto
shows a message, and the pause lasts until Gesto quits.

## Changes take effect at once

Gesto watches the Gesto folder. Saving `settings.json` or a profile file reloads it, a moment
after the first change, and the next gesture uses the new settings. A stroke that is already
running finishes with the settings it started with. Editors that save by replacing the file are
covered too. If the file cannot be read yet, Gesto tries again a few times, and the last valid
settings stay in use until then.

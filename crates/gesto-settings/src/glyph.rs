//! The symbols of the window, as code points of the icon font of Windows 11 (Segoe Fluent Icons).

/// Gear: general settings.
pub const GENERAL: char = '\u{E713}';
/// Palette and brush: appearance.
pub const APPEARANCE: char = '\u{E771}';
/// Pointing hand: gestures.
pub const GESTURES: char = '\u{E7C9}';
/// Grid of squares: apps.
pub const APPS: char = '\u{E71D}';
/// Crossed circle: blocked apps.
pub const BLOCKED: char = '\u{F140}';
/// Globe: blocked websites.
pub const WEBSITES: char = '\u{E774}';
/// Power switch: starting at login.
pub const LOGIN: char = '\u{E7E8}';
/// Pen: the line of the trail.
pub const LINE: char = '\u{E76D}';
/// Sliders: recognition.
pub const RECOGNITION: char = '\u{E9E9}';
/// Screen: the HUD.
pub const HUD: char = '\u{E7F4}';
/// Keyboard: shortcuts.
pub const KEYBOARD: char = '\u{E765}';
/// Plus: add.
pub const ADD: char = '\u{E710}';
/// Cross: close or remove.
pub const CLOSE: char = '\u{E711}';
/// Waste bin: delete.
pub const DELETE: char = '\u{E74D}';
/// Magnifying glass: search.
pub const SEARCH: char = '\u{E721}';
/// Arrow turning back: reset to the default.
pub const RESET: char = '\u{E7A7}';
/// Arrow into a tray: updates.
pub const UPDATE: char = '\u{E896}';

/// Mortarboard: the tutorial.
pub const TUTORIAL: char = '\u{E7BE}';

/// All symbols, for the sample that the first version of the window shows.
pub const ALL: [char; 18] = [
    GENERAL,
    APPEARANCE,
    GESTURES,
    APPS,
    BLOCKED,
    WEBSITES,
    LOGIN,
    LINE,
    RECOGNITION,
    HUD,
    KEYBOARD,
    ADD,
    CLOSE,
    DELETE,
    SEARCH,
    RESET,
    UPDATE,
    TUTORIAL,
];

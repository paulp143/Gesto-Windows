/// Printable keys a shortcut may use, as typed without shift on a US layout.
const SUPPORTED_KEYS: &str = "abcdefghijklmnopqrstuvwxyz0123456789-=[]\\;',./`";

/// A non-printable key of a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecialKey {
    /// Arrow left.
    LeftArrow,
    /// Arrow right.
    RightArrow,
    /// Arrow up.
    UpArrow,
    /// Arrow down.
    DownArrow,
    /// Tab.
    Tab,
    /// Space bar.
    Space,
    /// Escape.
    Escape,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Home.
    Home,
    /// End.
    End,
    /// Backspace.
    Backspace,
}

impl SpecialKey {
    const ALL: [Self; 12] = [
        Self::LeftArrow,
        Self::RightArrow,
        Self::UpArrow,
        Self::DownArrow,
        Self::Tab,
        Self::Space,
        Self::Escape,
        Self::PageUp,
        Self::PageDown,
        Self::Home,
        Self::End,
        Self::Backspace,
    ];

    /// The name in Gesto's JSON files.
    pub fn name(self) -> &'static str {
        match self {
            Self::LeftArrow => "leftArrow",
            Self::RightArrow => "rightArrow",
            Self::UpArrow => "upArrow",
            Self::DownArrow => "downArrow",
            Self::Tab => "tab",
            Self::Space => "space",
            Self::Escape => "escape",
            Self::PageUp => "pageUp",
            Self::PageDown => "pageDown",
            Self::Home => "home",
            Self::End => "end",
            Self::Backspace => "backspace",
        }
    }

    /// The key with this JSON name. Names are case-sensitive.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.name() == name)
    }

    /// These keys type or delete text or move the focus, so they need command or control.
    fn requires_command_or_control(self) -> bool {
        matches!(self, Self::Space | Self::Tab | Self::Backspace)
    }
}

/// The key of a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutKey {
    /// A printable key.
    Character(char),
    /// A non-printable key.
    Special(SpecialKey),
}

impl ShortcutKey {
    /// The name in Gesto's JSON files: the character itself or the name of the special key.
    pub fn name(self) -> String {
        match self {
            Self::Character(character) => character.to_string(),
            Self::Special(key) => key.name().to_owned(),
        }
    }

    /// Inverse of [`name`](Self::name). Case-sensitive; only supported printable keys count.
    pub fn from_name(name: &str) -> Option<Self> {
        let mut characters = name.chars();
        match (characters.next(), characters.next()) {
            (Some(character), None) if SUPPORTED_KEYS.contains(character) => {
                Some(Self::Character(character))
            }
            _ => SpecialKey::from_name(name).map(Self::Special),
        }
    }
}

/// Modifier keys of a shortcut. The platform layer maps them to its own keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShortcutModifiers {
    /// The command key.
    pub command: bool,
    /// The shift key.
    pub shift: bool,
    /// The option key.
    pub option: bool,
    /// The control key.
    pub control: bool,
}

impl ShortcutModifiers {
    /// Only the modifier with this JSON name. Names are case-sensitive.
    pub fn named(name: &str) -> Option<Self> {
        let mut modifiers = Self::default();
        match name {
            "command" => modifiers.command = true,
            "shift" => modifiers.shift = true,
            "option" => modifiers.option = true,
            "control" => modifiers.control = true,
            _ => return None,
        }
        Some(modifiers)
    }

    /// The JSON names of the held modifiers, always in the same order.
    pub fn names(self) -> Vec<&'static str> {
        [
            (self.command, "command"),
            (self.control, "control"),
            (self.option, "option"),
            (self.shift, "shift"),
        ]
        .into_iter()
        .filter_map(|(is_held, name)| is_held.then_some(name))
        .collect()
    }
}

/// One key plus modifiers.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyCombination {
    key: ShortcutKey,
    modifiers: ShortcutModifiers,
}

impl KeyCombination {
    /// `None` for an unsupported printable key, and for a printable key, space, tab or backspace
    /// without command or control, so that a profile can never type plain text into an app.
    ///
    /// Option together with command or control is accepted, although Windows treats Control and
    /// Alt as AltGr, which can type text on some layouts. The Windows layer refuses to send such a
    /// shortcut with a printable key.
    pub fn new(key: ShortcutKey, modifiers: ShortcutModifiers) -> Option<Self> {
        let needs_command_or_control = match key {
            ShortcutKey::Character(character) => {
                if !SUPPORTED_KEYS.contains(character) {
                    return None;
                }
                true
            }
            ShortcutKey::Special(special) => special.requires_command_or_control(),
        };
        if needs_command_or_control && !(modifiers.command || modifiers.control) {
            return None;
        }
        Some(Self { key, modifiers })
    }

    /// The key.
    pub fn key(&self) -> ShortcutKey {
        self.key
    }

    /// The modifiers.
    pub fn modifiers(&self) -> ShortcutModifiers {
        self.modifiers
    }

    /// Whether Windows can send this combination. Punctuation marks are refused, because their
    /// position depends on the layout. The comma is the exception: Windows has one key code for it
    /// on every layout. Control and option with a printable key are refused,
    /// because Windows treats them as AltGr.
    pub fn is_sendable(&self) -> bool {
        match self.key {
            ShortcutKey::Character(character) => {
                let control = self.modifiers.command || self.modifiers.control;
                is_sendable_character(character) && !(control && self.modifiers.option)
            }
            ShortcutKey::Special(_) => true,
        }
    }
}

fn is_sendable_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == ','
}

/// Why a recorded key press cannot become a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutProblem {
    /// Gesto cannot send this key.
    UnsupportedKey,
    /// The key alone would type, delete or move the focus, so it needs control.
    NeedsControl,
    /// The place of punctuation marks depends on the keyboard layout.
    Punctuation,
    /// Windows takes control with alt for AltGr, which types characters.
    AltGr,
}

impl KeyCombination {
    /// The shortcut of a recorded key press, or why Windows cannot send it. `key` is `None` for
    /// a key that no shortcut can use.
    pub fn recorded(
        key: Option<ShortcutKey>,
        modifiers: ShortcutModifiers,
    ) -> Result<Self, ShortcutProblem> {
        let key = key.ok_or(ShortcutProblem::UnsupportedKey)?;
        if matches!(key, ShortcutKey::Character(character) if !is_sendable_character(character)) {
            return Err(ShortcutProblem::Punctuation);
        }
        let keys = Self::new(key, modifiers).ok_or(ShortcutProblem::NeedsControl)?;
        if keys.is_sendable() {
            Ok(keys)
        } else {
            Err(ShortcutProblem::AltGr)
        }
    }
}

#[cfg(test)]
mod tests;

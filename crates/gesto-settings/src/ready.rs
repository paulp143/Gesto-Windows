//! Which parts of the window can save already. The others are greyed out.

/// One flag per part. `true` lets the user operate it.
#[derive(Clone, Copy, Debug)]
pub struct Ready {
    /// The trigger.
    pub trigger: bool,
    /// Starting at login.
    pub autostart: bool,
    /// The global gestures.
    pub gestures: bool,
    /// Shortcuts of the user and switching actions off.
    pub shortcuts: bool,
    /// Blocked apps.
    pub blocked: bool,
    /// Gestures of single apps.
    pub apps: bool,
    /// Trail and recognition.
    pub appearance: bool,
}

impl Ready {
    /// What this version can save.
    pub const NOW: Self = Self {
        trigger: false,
        autostart: false,
        gestures: false,
        shortcuts: false,
        blocked: false,
        apps: false,
        appearance: false,
    };
}

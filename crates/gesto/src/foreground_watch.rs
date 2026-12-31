//! Tells the input queue whether the app in front has gestures switched off.

use std::cell::RefCell;
use std::sync::Arc;

use gesto_core::BlockRules;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

use crate::daemon::INPUT;
use crate::foreground;
use crate::site_gate::SiteGate;
use crate::site_watch::SiteWatch;

/// Every change of the block goes through it, so that a late reading of an address cannot undo a
/// newer decision.
pub(crate) static GATE: SiteGate = SiteGate::new();

thread_local! {
    /// Where gestures are off. Thread-local, because the callback receives no user data. The
    /// callback runs on the thread that installed the hook.
    static RULES: RefCell<Arc<BlockRules>> = RefCell::default();
    /// Reads addresses while a browser is in front and websites are listed.
    static SITES: RefCell<SiteWatch> = RefCell::default();
}

/// Watches the app in front while some apps are excluded. Only then is a hook installed.
#[derive(Debug, Default)]
pub struct ForegroundWatch {
    hook: Option<HWINEVENTHOOK>,
}

impl ForegroundWatch {
    /// A watch that has no hook.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets where gestures are off, and checks the app in front at once. Empty rules remove the
    /// hook and lift the block. If the hook cannot be installed, gestures stay on, which is the
    /// same as an app that is not excluded.
    pub fn set_rules(&mut self, rules: BlockRules) {
        let empty = rules.is_empty();
        if !rules.has_sites() {
            // Ends the reading thread as well.
            SITES.set(SiteWatch::new());
        }
        RULES.set(Arc::new(rules));
        if empty {
            self.remove();
            SITES.set(SiteWatch::new());
            GATE.enter(&INPUT, false);
            return;
        }
        if self.hook.is_none() {
            self.hook = install();
        }
        if self.hook.is_none() {
            // Without the hook no later change would lift a block, so there is none.
            SITES.set(SiteWatch::new());
            GATE.enter(&INPUT, false);
            return;
        }
        // SAFETY: Has no preconditions.
        check(unsafe { GetForegroundWindow() });
    }

    /// Whether the hook is installed.
    pub fn is_installed(&self) -> bool {
        self.hook.is_some()
    }

    /// Removes the hook, and tells whether there was one.
    fn remove(&mut self) -> bool {
        match self.hook.take() {
            Some(hook) => {
                // SAFETY: The hook was installed by `install` and is removed only here.
                let _ = unsafe { UnhookWinEvent(hook) };
                true
            }
            None => false,
        }
    }
}

impl Drop for ForegroundWatch {
    fn drop(&mut self) {
        self.remove();
        SITES.set(SiteWatch::new());
        GATE.enter(&INPUT, false);
    }
}

/// Installs the hook for foreground changes that happen outside this process.
fn install() -> Option<HWINEVENTHOOK> {
    // SAFETY: The callback is a plain function that lives for the whole program, and no process
    // or thread filter is passed.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    (!hook.is_invalid()).then_some(hook)
}

/// Runs for every change of the foreground window, with the window that became the foreground.
unsafe extern "system" fn on_foreground(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    check(window);
}

/// Decides about the window that is now in front. An app that cannot be found is not blocked. If a
/// website may be, gestures are on until its address is read.
fn check(window: HWND) {
    let rules = RULES.with_borrow(Arc::clone);
    let app = foreground::app_of(window);
    let blocked = app.as_deref().is_some_and(|app| rules.blocks_app(app));
    let ticket = GATE.enter(&INPUT, blocked);
    let browser = app.as_deref().and_then(|app| rules.needs_address(app));
    SITES.with_borrow_mut(|sites| match (app, browser) {
        (Some(app), Some(browser)) => sites.follow(window, app, browser, rules, ticket),
        _ => sites.stop(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> BlockRules {
        BlockRules::new(vec!["game.exe".to_owned()], Vec::new())
    }

    #[test]
    fn empty_rules_install_no_hook() {
        let mut watch = ForegroundWatch::new();

        watch.set_rules(BlockRules::default());

        assert!(!watch.is_installed());
    }

    #[test]
    fn an_excluded_app_installs_the_hook_and_clearing_the_rules_removes_it() {
        let mut watch = ForegroundWatch::new();

        watch.set_rules(game());
        assert!(watch.is_installed());

        watch.set_rules(BlockRules::default());
        assert!(!watch.is_installed());
    }

    #[test]
    fn empty_rules_lift_a_block_and_do_not_block() {
        let mut watch = ForegroundWatch::new();
        INPUT.set_blocked(true);

        watch.set_rules(BlockRules::default());

        assert!(!INPUT.is_blocked());
    }

    #[test]
    fn removing_the_hook_reports_it_once() {
        let mut watch = ForegroundWatch::new();
        watch.set_rules(game());

        assert!(watch.remove());
        assert!(!watch.remove());
        assert!(!watch.is_installed());
    }

    #[test]
    fn rules_for_apps_alone_never_read_an_address() {
        let mut watch = ForegroundWatch::new();

        watch.set_rules(game());

        assert!(!SITES.with_borrow(SiteWatch::is_installed));
    }
}

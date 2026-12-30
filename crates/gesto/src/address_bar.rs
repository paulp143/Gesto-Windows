//! Reads the address bar of browsers through UI Automation. What it reads is only handed to the
//! caller. It is never stored or logged.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use gesto_core::{Address, Browser};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition,
    IUIAutomationElement, IUIAutomationValuePattern, TreeScope_Children,
    UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId, UIA_ControlTypePropertyId,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_TabItemControlTypeId, UIA_ValuePatternId,
};
use windows::core::Result;

/// Longest time to reach a browser, in milliseconds.
const CONNECTION_TIMEOUT: u32 = 250;
/// Longest time for one answer, in milliseconds.
const TRANSACTION_TIMEOUT: u32 = 500;
/// Most elements that one search looks at. The browsers need fewer than 100.
const SEARCH_LIMIT: usize = 300;
/// Longest time for a whole search. A window whose parts do not answer is given up.
const SEARCH_TIME: Duration = Duration::from_secs(2);
/// For how many windows the address bar is kept.
const KNOWN_LIMIT: usize = 4;
/// End of the class of the address bar in browsers built on Chromium. Brave puts its name in front.
const CHROMIUM_CLASS: &str = "OmniboxViewViews";
/// The window that holds a page in Chromium. Looking inside would make it describe the whole page.
const CHROMIUM_PAGE_CLASS: &str = "Chrome_RenderWidgetHostHWND";
/// The identifier of the address bar in Firefox.
const FIREFOX_ID: &str = "urlbar-input";

/// Finds and reads address bars. It belongs to one thread.
pub struct AddressBar {
    automation: IUIAutomation2,
    /// Matches every element.
    everything: IUIAutomationCondition,
    /// The address bars found last, with their windows.
    known: Vec<(isize, IUIAutomationElement)>,
}

impl AddressBar {
    /// For a thread of its own that has joined the multithreaded apartment.
    pub fn new() -> Result<Self> {
        // SAFETY: The caller has started COM on this thread.
        let automation: IUIAutomation2 =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }?;
        // SAFETY: The object is alive.
        unsafe { automation.SetConnectionTimeout(CONNECTION_TIMEOUT) }?;
        // SAFETY: As above.
        unsafe { automation.SetTransactionTimeout(TRANSACTION_TIMEOUT) }?;
        // SAFETY: As above.
        let everything = unsafe { automation.CreateTrueCondition() }?;
        Ok(Self {
            automation,
            everything,
            known: Vec::new(),
        })
    }

    /// What the address bar of `window` says. `None` if there is no address bar, or not yet.
    pub fn read(&mut self, window: HWND, browser: Browser) -> Option<Address> {
        let id = window.0 as isize;
        let known = self.known.iter().find(|(known, _)| *known == id);
        if let Some(address) = known.and_then(|(_, field)| address_in(field)) {
            return Some(address);
        }
        // A new window, or the element is gone.
        self.known.retain(|(known, _)| *known != id);
        let field = self.search(window, browser).ok().flatten()?;
        let address = address_in(&field)?;
        if self.known.len() == KNOWN_LIMIT {
            self.known.remove(0);
        }
        self.known.push((id, field));
        Some(address)
    }

    /// Looks through the window level by level, but never into a page.
    fn search(&self, window: HWND, browser: Browser) -> Result<Option<IUIAutomationElement>> {
        let request = self.cache(browser)?;
        // SAFETY: The objects are alive. A window that is gone gives an error.
        let root = unsafe {
            self.automation
                .ElementFromHandleBuildCache(window, &request)
        }?;
        let mut parents = VecDeque::from([root]);
        let mut seen = 0;
        let end = Instant::now() + SEARCH_TIME;
        while let Some(parent) = parents.pop_front() {
            if Instant::now() >= end {
                return Ok(None);
            }
            // SAFETY: The objects are alive.
            let children =
                unsafe { parent.FindAllBuildCache(TreeScope_Children, &self.everything, &request) };
            // A part of the window that does not answer does not hide the others.
            let Ok(children) = children else {
                continue;
            };
            // SAFETY: The array is alive.
            let count = unsafe { children.Length() }?;
            for index in 0..count {
                // SAFETY: The index is within the array.
                let child = unsafe { children.GetElement(index) }?;
                let kind = kind_of(&child, browser)?;
                // Pages and tabs are not searched, so they do not use up the limit either.
                if matches!(kind, Kind::Skip) {
                    continue;
                }
                seen += 1;
                if seen > SEARCH_LIMIT {
                    return Ok(None);
                }
                match kind {
                    Kind::AddressBar => return Ok(Some(child)),
                    _ => parents.push_back(child),
                }
            }
        }
        Ok(None)
    }

    /// What is fetched together with each element.
    fn cache(&self, browser: Browser) -> Result<IUIAutomationCacheRequest> {
        // SAFETY: The object is alive.
        let request = unsafe { self.automation.CreateCacheRequest() }?;
        // SAFETY: As above.
        unsafe { request.AddProperty(UIA_ControlTypePropertyId) }?;
        // SAFETY: As above.
        unsafe { request.AddProperty(UIA_ClassNamePropertyId) }?;
        // Chromium turns on its costly mode for screen readers when it is asked for this one.
        if browser == Browser::Firefox {
            // SAFETY: As above.
            unsafe { request.AddProperty(UIA_AutomationIdPropertyId) }?;
        }
        Ok(request)
    }
}

/// What an element means for the search.
#[derive(Debug)]
enum Kind {
    AddressBar,
    /// A page or a tab. Nothing in it is the address bar, so it is not searched.
    Skip,
    Other,
}

fn kind_of(element: &IUIAutomationElement, browser: Browser) -> Result<Kind> {
    // SAFETY: The element is alive and was fetched with this property.
    let control = unsafe { element.CachedControlType() }?;
    if control == UIA_DocumentControlTypeId || control == UIA_TabItemControlTypeId {
        return Ok(Kind::Skip);
    }
    let is_address_bar = match browser {
        Browser::Chromium => {
            // SAFETY: As above.
            let class = unsafe { element.CachedClassName() }?.display().to_string();
            if class == CHROMIUM_PAGE_CLASS {
                return Ok(Kind::Skip);
            }
            control == UIA_EditControlTypeId && class.ends_with(CHROMIUM_CLASS)
        }
        // SAFETY: As above.
        Browser::Firefox => unsafe { element.CachedAutomationId() }? == FIREFOX_ID,
    };
    Ok(if is_address_bar {
        Kind::AddressBar
    } else {
        Kind::Other
    })
}

/// What the element says now. `None` if it is gone.
fn address_in(field: &IUIAutomationElement) -> Option<Address> {
    // Asked first: text that is half typed must not count once the focus has just left.
    // SAFETY: The element is alive. One that left its window gives an error.
    let is_focused = unsafe { field.CurrentHasKeyboardFocus() }.ok()?.as_bool();
    // SAFETY: As above.
    let pattern =
        unsafe { field.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }
            .ok()?;
    // SAFETY: The pattern is alive.
    let text = unsafe { pattern.CurrentValue() }
        .ok()?
        .display()
        .to_string();
    Some(if text.is_empty() {
        Address::Unreadable
    } else if is_focused {
        Address::Editing(text)
    } else {
        Address::Shown(text)
    })
}

#[cfg(test)]
mod tests {
    use std::thread;

    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    use super::*;

    #[test]
    fn a_window_that_is_gone_has_no_address_bar() {
        let found = thread::spawn(|| {
            // SAFETY: Takes a constant, on a thread that ends right after the test.
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
                .ok()
                .expect("COM starts");
            let mut bar = AddressBar::new().expect("UI Automation is there");
            [Browser::Chromium, Browser::Firefox]
                .map(|browser| bar.read(HWND::default(), browser).is_some())
        })
        .join()
        .expect("the thread ends");

        assert_eq!(found, [false, false]);
    }
}

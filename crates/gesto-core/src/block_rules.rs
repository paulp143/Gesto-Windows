//! Decides whether gestures are off in the app in front.

use std::fmt;

use crate::BlockedSite;

/// The browsers whose address can be read, by the way their windows are built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    /// Chrome and the browsers made from it.
    Chromium,
    /// Firefox.
    Firefox,
}

impl Browser {
    /// The browser with this app key. `None` for every other app.
    pub fn of_app(app: &str) -> Option<Self> {
        match app {
            "chrome.exe" | "msedge.exe" | "brave.exe" => Some(Self::Chromium),
            "firefox.exe" => Some(Self::Firefox),
            _ => None,
        }
    }
}

/// What the address bar of a browser says. The address is only compared, never kept.
#[derive(Clone, PartialEq, Eq)]
pub enum Address {
    /// It cannot be read, or it is empty.
    Unreadable,
    /// The user is typing in it.
    Editing,
    /// It shows this text.
    Shown(String),
}

// Debug shows no text of an address: a visited address must never end up in a log or a message.
impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => f.write_str("Unreadable"),
            Self::Editing => f.write_str("Editing"),
            Self::Shown(_) => f.write_str("Shown(..)"),
        }
    }
}

/// The apps and websites in which gestures are off.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockRules {
    /// By app key, in lower case.
    apps: Vec<String>,
    sites: Vec<BlockedSite>,
}

impl BlockRules {
    /// The rules for these app keys and websites.
    pub fn new(apps: Vec<String>, sites: Vec<BlockedSite>) -> Self {
        Self { apps, sites }
    }

    /// Whether nothing is blocked anywhere.
    pub fn is_empty(&self) -> bool {
        self.apps.is_empty() && self.sites.is_empty()
    }

    /// Whether any website is listed.
    pub fn has_sites(&self) -> bool {
        !self.sites.is_empty()
    }

    /// Whether gestures are off in the whole app.
    pub fn blocks_app(&self, app: &str) -> bool {
        self.apps.iter().any(|blocked| blocked == app)
    }

    /// The browser whose address decides. `None` if the app alone decides or no website is listed.
    pub fn needs_address(&self, app: &str) -> Option<Browser> {
        if self.sites.is_empty() || self.blocks_app(app) {
            return None;
        }
        Browser::of_app(app)
    }

    /// Whether gestures are off in `app` while its address bar says `address`. `before` is what
    /// held for the same window until now. It stays while the user types.
    pub fn blocks(&self, app: &str, address: &Address, before: bool) -> bool {
        if self.blocks_app(app) {
            return true;
        }
        if self.needs_address(app).is_none() {
            return false;
        }
        match address {
            Address::Unreadable => false,
            Address::Editing => before,
            Address::Shown(text) => BlockedSite::of_address(text)
                .is_some_and(|page| self.sites.iter().any(|site| site.covers(&page))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(apps: &[&str], sites: &[&str]) -> BlockRules {
        BlockRules::new(
            apps.iter().map(|app| (*app).to_owned()).collect(),
            sites
                .iter()
                .map(|site| BlockedSite::parse(site).expect("an address"))
                .collect(),
        )
    }

    fn blocks(text: &str) -> bool {
        rules(&[], &["figma.com"]).blocks("chrome.exe", &Address::Shown(text.to_owned()), false)
    }

    #[test]
    fn a_website_and_its_subdomains_are_blocked() {
        for text in [
            "figma.com",
            "FIGMA.com",
            "www.figma.com/files",
            "https://figma.com:443/files?a=b",
            "docs.figma.com",
            "https://a.b.figma.com/",
        ] {
            assert!(blocks(text), "{text}");
        }
    }

    #[test]
    fn similar_names_and_other_places_are_not_blocked() {
        for text in [
            "notfigma.com",
            "figma.com.example.org",
            "example.org/figma.com",
            "example.org?next=figma.com",
            "https://figma.com@example.org/",
            "com",
        ] {
            assert!(!blocks(text), "{text}");
        }
    }

    #[test]
    fn a_blocked_subdomain_leaves_its_domain_alone() {
        let rules = rules(&[], &["docs.figma.com"]);
        let blocks =
            |text: &str| rules.blocks("chrome.exe", &Address::Shown(text.to_owned()), false);

        assert!(blocks("docs.figma.com"));
        assert!(!blocks("figma.com"));
    }

    #[test]
    fn ip_addresses_match_exactly() {
        let rules = rules(&[], &["10.0.0.1"]);
        let blocks =
            |text: &str| rules.blocks("chrome.exe", &Address::Shown(text.to_owned()), false);

        assert!(blocks("10.0.0.1:8080/a"));
        assert!(!blocks("110.0.0.1"));
    }

    #[test]
    fn search_text_and_an_unreadable_address_do_not_block() {
        for text in ["", "how to use figma.com", "chrome://settings"] {
            assert!(!blocks(text), "{text}");
        }
        let rules = rules(&[], &["figma.com"]);
        assert!(!rules.blocks("chrome.exe", &Address::Unreadable, true));
    }

    #[test]
    fn typing_keeps_what_held_before() {
        let rules = rules(&[], &["figma.com"]);

        for before in [true, false] {
            assert_eq!(
                rules.blocks("chrome.exe", &Address::Editing, before),
                before
            );
        }
    }

    #[test]
    fn a_blocked_browser_is_blocked_on_every_page() {
        let rules = rules(&["chrome.exe"], &["figma.com"]);

        for address in [
            Address::Unreadable,
            Address::Editing,
            Address::Shown("example.org".to_owned()),
        ] {
            assert!(rules.blocks("chrome.exe", &address, false));
        }
        assert_eq!(rules.needs_address("chrome.exe"), None);
    }

    #[test]
    fn only_a_browser_with_listed_websites_needs_its_address() {
        assert_eq!(
            rules(&[], &["figma.com"]).needs_address("msedge.exe"),
            Some(Browser::Chromium)
        );
        assert_eq!(rules(&[], &["figma.com"]).needs_address("code.exe"), None);
        assert_eq!(rules(&["game.exe"], &[]).needs_address("chrome.exe"), None);
        let shown = Address::Shown("figma.com".to_owned());
        assert!(!rules(&[], &["figma.com"]).blocks("code.exe", &shown, true));
    }

    #[test]
    fn rules_are_empty_only_without_apps_and_websites() {
        assert!(BlockRules::default().is_empty());
        assert!(!rules(&["game.exe"], &[]).is_empty());
        assert!(!rules(&[], &["figma.com"]).is_empty());
        assert!(!BlockRules::default().has_sites());
        assert!(rules(&[], &["figma.com"]).has_sites());
        assert!(!rules(&["game.exe"], &[]).has_sites());
    }

    #[test]
    fn debug_output_shows_no_address() {
        let shown = Address::Shown("figma.com".to_owned());
        assert_eq!(format!("{shown:?}"), "Shown(..)");
    }

    #[test]
    fn an_ip_address_and_a_name_with_umlauts_match_their_spelling() {
        let address = |text: &str| Address::Shown(text.to_owned());

        assert!(rules(&[], &["::1"]).blocks("chrome.exe", &address("[::1]:8080/a"), false));
        assert!(rules(&[], &["müller.de"]).blocks(
            "chrome.exe",
            &address("www.shop.müller.de"),
            false
        ));
    }

    #[test]
    fn without_rules_no_address_blocks() {
        let shown = Address::Shown("figma.com".to_owned());
        assert!(!BlockRules::default().blocks("chrome.exe", &shown, false));
    }

    #[test]
    fn the_four_browsers_are_known() {
        for app in ["chrome.exe", "msedge.exe", "brave.exe"] {
            assert_eq!(Browser::of_app(app), Some(Browser::Chromium), "{app}");
        }
        assert_eq!(Browser::of_app("firefox.exe"), Some(Browser::Firefox));
        assert_eq!(Browser::of_app("opera.exe"), None);
    }

    #[test]
    fn a_page_with_blanks_in_its_path_is_blocked() {
        let rules = rules(&[], &["figma.com"]);
        let shown =
            |text: &str| rules.blocks("chrome.exe", &Address::Shown(text.to_owned()), false);

        for text in [
            "figma.com/files/My File",
            "https://www.figma.com/a b?x=c d",
            "FIGMA.com/ä ö",
        ] {
            assert!(shown(text), "{text}");
        }
        for text in [
            "how to use figma.com",
            "how to use figma.com/a b",
            "example.org/figma.com x",
            "about:figma.com",
            "ftp://figma.com/a",
        ] {
            assert!(!shown(text), "{text}");
        }
    }

    #[test]
    fn an_address_inside_the_query_is_not_the_website() {
        let rules = rules(&[], &["figma.com"]);
        let shown =
            |text: &str| rules.blocks("chrome.exe", &Address::Shown(text.to_owned()), false);

        for text in [
            "figma.com/login?next=https://example.org",
            "figma.com/a b?u=http://x.org",
            "https://user:pw@figma.com/",
        ] {
            assert!(shown(text), "{text}");
        }
        for text in [
            "example.org?next=https://figma.com",
            "ftp://figma.com/a",
            "view-source:https://figma.com/",
        ] {
            assert!(!shown(text), "{text}");
        }
    }
}

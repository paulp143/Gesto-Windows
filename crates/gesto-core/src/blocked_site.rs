//! The websites on which gestures are off.

mod punycode;

use std::net::{Ipv4Addr, Ipv6Addr};

use crate::profile::trim;

/// Longest host name in bytes (RFC 1035).
const MAXIMUM_HOST: usize = 253;
/// Longest part of a host name between two dots, in bytes.
const MAXIMUM_LABEL: usize = 63;
/// Where the host and port of an address end. Browsers read `\` as `/`.
const HOST_END: [char; 4] = ['/', '?', '#', '\\'];

/// A website: its host in lower case and without `www.`. It stands for its subdomains, too.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockedSite(String);

/// Why a text names no website.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteProblem {
    /// There is no text.
    Empty,
    /// The address has a scheme other than `http` and `https`.
    UnsupportedScheme,
    /// The text is no address.
    NotAnAddress,
}

impl BlockedSite {
    /// The website of an address that a user enters or a browser shows. Scheme, user name, port,
    /// path, query and fragment are left out.
    pub fn parse(input: &str) -> Result<Self, SiteProblem> {
        let text = trim(input);
        if text.is_empty() {
            return Err(SiteProblem::Empty);
        }
        if text
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        {
            return Err(SiteProblem::NotAnAddress);
        }
        let (rest, has_scheme) = without_scheme(text)?;
        let authority = until(rest, &HOST_END);
        let authority = match authority.rsplit_once('@') {
            Some((_, host)) if has_scheme => host,
            _ => authority,
        };
        Self::from_host(without_port(authority)).ok_or(SiteProblem::NotAnAddress)
    }

    /// The website of an address that a browser shows. Browsers show blanks in the path as blanks,
    /// so the path is cut away before the host is read. Text that a user enters goes through `parse`.
    pub(crate) fn of_address(text: &str) -> Option<Self> {
        let start = strip_web_scheme(text).map_or(0, |rest| text.len() - rest.len());
        // Another scheme, such as `ftp://`, is no website. A "://" behind the host, in a path or a
        // query, is only text.
        if start == 0
            && let Some((before, _)) = text.split_once("://")
            && !before.contains(HOST_END)
        {
            return None;
        }
        let end = text[start..]
            .find(HOST_END)
            .map_or(text.len(), |offset| start + offset);
        // The scheme stays, so that parse also drops a user name in front of the host.
        Self::parse(&text[..end]).ok()
    }

    /// The website with this host name or IP address, which must stand alone.
    pub(crate) fn from_host(host: &str) -> Option<Self> {
        if host.contains(':') {
            let address = host
                .strip_prefix('[')
                .and_then(|host| host.strip_suffix(']'))
                .unwrap_or(host);
            let address = address.parse::<Ipv6Addr>().ok()?;
            return Some(Self(address.to_string()));
        }
        let host = host.to_lowercase();
        let labels: Option<Vec<String>> = host
            .strip_suffix('.')
            .unwrap_or(&host)
            .split('.')
            .map(ascii_label)
            .collect();
        let host = labels?.join(".");
        if host.len() > MAXIMUM_HOST {
            return None;
        }
        let mut name = host.as_str();
        let last = name.rsplit('.').next().unwrap_or(name);
        if last.bytes().all(|byte| byte.is_ascii_digit()) {
            let address = name.parse::<Ipv4Addr>().ok()?;
            return Some(Self(address.to_string()));
        }
        while let Some(rest) = name.strip_prefix("www.")
            && rest.contains('.')
        {
            name = rest;
        }
        Some(Self(name.to_owned()))
    }

    /// The host name, as it stands in the settings file.
    pub fn host(&self) -> &str {
        &self.0
    }

    /// Whether `page` is this website or one of its subdomains. An IP address has none, and no
    /// host name ends like one.
    pub(crate) fn covers(&self, page: &Self) -> bool {
        page.0
            .strip_suffix(&self.0)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'))
    }
}

/// `text` without `http://` or `https://`, whatever the case. `None` for any other text.
fn strip_web_scheme(text: &str) -> Option<&str> {
    ["https://", "http://"].into_iter().find_map(|scheme| {
        let prefix = text.get(..scheme.len())?;
        prefix
            .eq_ignore_ascii_case(scheme)
            .then(|| &text[scheme.len()..])
    })
}

/// `text` up to the first of `ends`.
fn until<'a>(text: &'a str, ends: &[char]) -> &'a str {
    text.split(ends).next().unwrap_or(text)
}

/// `text` without `http://`, `https://` or `//`, and whether one of them was there.
fn without_scheme(text: &str) -> Result<(&str, bool), SiteProblem> {
    if let Some(rest) = text.strip_prefix("//") {
        return Ok((rest, true));
    }
    if text.starts_with('[') || text.parse::<Ipv6Addr>().is_ok() {
        return Ok((text, false));
    }
    let Some((before, after)) = text.split_once(':') else {
        return Ok((text, false));
    };
    // The colon belongs to a path or a query.
    if before.contains(HOST_END) {
        return Ok((text, false));
    }
    let is_web = before.eq_ignore_ascii_case("http") || before.eq_ignore_ascii_case("https");
    if let Some(rest) = after.strip_prefix("//") {
        return if is_web {
            Ok((rest, true))
        } else {
            Err(SiteProblem::UnsupportedScheme)
        };
    }
    if is_web {
        return Err(SiteProblem::NotAnAddress);
    }
    if is_port(until(after, &HOST_END)) {
        Ok((text, false))
    } else {
        Err(SiteProblem::UnsupportedScheme)
    }
}

/// A host without the port behind it.
fn without_port(host: &str) -> &str {
    if host.parse::<Ipv6Addr>().is_ok() {
        return host;
    }
    match host.rsplit_once(':') {
        Some((host, port)) if is_port(port) => host,
        _ => host,
    }
}

/// Whether `text` can stand behind the colon of a host. Browsers allow an empty port.
fn is_port(text: &str) -> bool {
    text.len() <= 5 && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// The part of a host name between two dots in ASCII, as browsers send it.
fn ascii_label(label: &str) -> Option<String> {
    if label.is_empty() || !label.chars().all(is_allowed) {
        return None;
    }
    let label = if label.is_ascii() {
        label.to_owned()
    } else {
        if label.chars().count() > MAXIMUM_LABEL {
            return None;
        }
        format!("xn--{}", punycode::encode(label)?)
    };
    (label.len() <= MAXIMUM_LABEL).then_some(label)
}

/// Whether a host name can contain `character`. Of the characters beyond ASCII, only invisible
/// ones, punctuation and wide forms are ruled out.
fn is_allowed(character: char) -> bool {
    if character.is_ascii() {
        return character.is_ascii_alphanumeric() || matches!(character, '-' | '_');
    }
    !character.is_whitespace()
        && !character.is_control()
        && !matches!(
            character,
            '\u{AD}'
                | '\u{34F}'
                | '\u{61C}'
                | '\u{115F}'..='\u{1160}'
                | '\u{180B}'..='\u{180F}'
                | '\u{2000}'..='\u{206F}'
                | '\u{3000}'..='\u{3004}'
                | '\u{3008}'..='\u{3020}'
                | '\u{3030}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FF00}'..='\u{FFEF}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(input: &str) -> Result<String, SiteProblem> {
        BlockedSite::parse(input).map(|site| site.host().to_owned())
    }

    #[test]
    fn an_address_gives_its_host() {
        for input in [
            "figma.com",
            "  Figma.COM  ",
            "www.figma.com",
            "www.www.figma.com",
            "figma.com.",
            "figma.com/files",
            "figma.com:8080",
            "figma.com:/x",
            "figma.com?next=https://example.org",
            "figma.com#top",
            "https://figma.com",
            "HTTPS://www.figma.com:443/files?a=b#c",
            "http://user:secret@figma.com/",
            "//figma.com/files",
            "figma.com\\@example.org",
        ] {
            assert_eq!(host(input).as_deref(), Ok("figma.com"), "{input}");
        }
    }

    #[test]
    fn subdomains_and_short_names_are_kept() {
        assert_eq!(host("docs.figma.com").as_deref(), Ok("docs.figma.com"));
        assert_eq!(host("www.com").as_deref(), Ok("www.com"));
        assert_eq!(host("localhost:3000").as_deref(), Ok("localhost"));
        assert_eq!(
            host("my_host-1.example").as_deref(),
            Ok("my_host-1.example")
        );
    }

    #[test]
    fn ip_addresses_are_hosts() {
        assert_eq!(host("192.168.0.1:8080/a").as_deref(), Ok("192.168.0.1"));
        for input in ["::1", "[::1]", "[::1]:8080", "http://[0:0::1]/a"] {
            assert_eq!(host(input).as_deref(), Ok("::1"), "{input}");
        }
        for input in ["1.2.3", "256.1.1.1", "example.1", "[::1", "[figma.com]"] {
            assert_eq!(host(input), Err(SiteProblem::NotAnAddress), "{input}");
        }
    }

    #[test]
    fn nothing_and_blanks_are_empty() {
        for input in ["", "   ", "\u{200B}"] {
            assert_eq!(host(input), Err(SiteProblem::Empty));
        }
    }

    #[test]
    fn other_schemes_are_refused() {
        for input in [
            "ftp://figma.com",
            "file:///C:/a.html",
            "chrome://settings",
            "about:blank",
            "mailto:somebody@figma.com",
            "javascript:alert(1)",
        ] {
            assert_eq!(host(input), Err(SiteProblem::UnsupportedScheme), "{input}");
        }
    }

    #[test]
    fn what_is_no_address_is_refused() {
        let long_label = format!("{}.com", "a".repeat(64));
        let long_host = format!("{}com", "abcdefghi.".repeat(26));
        for input in [
            "figma com",
            "gestures in figma.com",
            "https:figma.com",
            "https://",
            "/files",
            ".com",
            "figma..com",
            "somebody@figma.com",
            "figma.com,example.org",
            &long_label,
            &long_host,
        ] {
            assert_eq!(host(input), Err(SiteProblem::NotAnAddress), "{input}");
        }
    }

    #[test]
    fn the_host_of_a_site_gives_the_same_site() {
        for input in ["www.figma.com", "[::1]:80", "10.0.0.1"] {
            let site = BlockedSite::parse(input).expect("an address");
            assert_eq!(BlockedSite::from_host(site.host()), Some(site));
        }
    }

    #[test]
    fn letters_beyond_ascii_are_the_same_site_in_both_spellings() {
        for input in ["müller.de", "MÜLLER.de", "https://www.xn--mller-kva.de/a"] {
            assert_eq!(host(input).as_deref(), Ok("xn--mller-kva.de"), "{input}");
        }
        assert_eq!(host("例え.テスト").as_deref(), Ok("xn--r8jz45g.xn--zckzah"));
    }

    #[test]
    fn quotes_and_invisible_characters_are_refused() {
        let long = format!("{}.de", "ü".repeat(63));
        for input in [
            "„figma.com“",
            "fig\u{AD}ma.com",
            "figma\u{FEFF}.com",
            "fig\u{34F}ma.com",
            "fig\u{61C}ma.com",
            "fig\u{115F}ma.com",
            "fig\u{180B}ma.com",
            "fig\u{3164}ma.com",
            "fig\u{FE0F}ma.com",
            "fig\u{E0001}ma.com",
            &long,
        ] {
            assert_eq!(host(input), Err(SiteProblem::NotAnAddress), "{input}");
        }
    }

    #[test]
    fn the_ideographic_marks_of_japanese_names_are_allowed() {
        assert_eq!(host("佐々木.jp").as_deref(), Ok("xn--u6jy55gilq.jp"));
        assert_eq!(
            host("xn--u6jy55gilq.jp").as_deref(),
            Ok("xn--u6jy55gilq.jp")
        );
    }

    #[test]
    fn a_label_of_more_than_63_characters_is_refused() {
        let long = format!("{}.de", "ü".repeat(64));
        assert_eq!(host(&long), Err(SiteProblem::NotAnAddress));
    }

    #[test]
    fn user_input_with_blanks_in_its_path_is_refused() {
        assert_eq!(host("figma.com/a b"), Err(SiteProblem::NotAnAddress));
        assert_eq!(
            BlockedSite::of_address("figma.com/a b")
                .map(|site| site.host().to_owned())
                .as_deref(),
            Some("figma.com")
        );
    }
}

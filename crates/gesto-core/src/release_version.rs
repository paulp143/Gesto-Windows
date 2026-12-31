//! The version of a release, `X.Y.Z`.

use std::fmt;

/// A version such as `0.2.0`. Later versions are greater.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReleaseVersion {
    // The order of the fields is the order of comparison.
    major: u32,
    minor: u32,
    patch: u32,
}

impl ReleaseVersion {
    /// The version of this program. All programs of the workspace share it.
    pub const RUNNING: Self = Self::new(
        number(env!("CARGO_PKG_VERSION_MAJOR")),
        number(env!("CARGO_PKG_VERSION_MINOR")),
        number(env!("CARGO_PKG_VERSION_PATCH")),
    );

    /// The version `major.minor.patch`.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Reads exactly `X.Y.Z`: no prefix, no suffix, no sign and no leading zeros.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut numbers = [0; 3];
        for number in &mut numbers {
            let part = parts.next()?;
            *number = part.parse().ok()?;
            if number.to_string() != part {
                return None;
            }
        }
        let [major, minor, patch] = numbers;
        parts
            .next()
            .is_none()
            .then_some(Self::new(major, minor, patch))
    }

    /// The address of the page of this release. It never comes from an answer of the network.
    pub fn page(self) -> String {
        format!("{}/releases/tag/v{self}", env!("CARGO_PKG_REPOSITORY"))
    }
}

impl fmt::Display for ReleaseVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A number that cargo passes as text. Evaluated by the compiler.
const fn number(text: &str) -> u32 {
    let digits = text.as_bytes();
    let mut value = 0;
    let mut index = 0;
    while index < digits.len() {
        value = value * 10 + (digits[index] - b'0') as u32;
        index += 1;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_by_number() {
        let version = |text| ReleaseVersion::parse(text).expect("a version");

        assert!(version("0.2.0") > version("0.1.9"));
        assert!(version("0.10.0") > version("0.9.0"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("0.2.0"), ReleaseVersion::new(0, 2, 0));
    }

    #[test]
    fn only_three_plain_numbers_are_a_version() {
        for text in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "v1.2.3",
            "1.2.3-rc.1",
            "01.2.3",
            "+1.2.3",
            "1.2.",
            " 1.2.3",
            "1.2.99999999999",
        ] {
            assert_eq!(ReleaseVersion::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_running_version_is_that_of_the_package() {
        assert_eq!(
            ReleaseVersion::RUNNING.to_string(),
            env!("CARGO_PKG_VERSION")
        );
    }

    #[test]
    fn the_page_belongs_to_this_repository() {
        assert_eq!(
            ReleaseVersion::new(0, 3, 1).page(),
            format!("{}/releases/tag/v0.3.1", env!("CARGO_PKG_REPOSITORY"))
        );
    }
}

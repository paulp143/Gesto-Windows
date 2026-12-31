//! Reads what GitHub answers when asked for the latest release.

use serde_json::{Map, Value};

use crate::{ReleaseVersion, UpdateFailure};

/// The version of the release in `body`. Only the tag and the two flags count: addresses in the
/// answer are never used.
pub(crate) fn published_version(body: &[u8]) -> Result<ReleaseVersion, UpdateFailure> {
    let Ok(Value::Object(release)) = serde_json::from_slice::<Value>(body) else {
        return Err(UpdateFailure::Unexpected);
    };
    if !is_off(&release, "draft") || !is_off(&release, "prerelease") {
        return Err(UpdateFailure::NoRelease);
    }
    release
        .get("tag_name")
        .and_then(Value::as_str)
        .and_then(|tag| tag.strip_prefix('v'))
        .and_then(ReleaseVersion::parse)
        .ok_or(UpdateFailure::NoRelease)
}

/// Whether a flag is missing, `null` or `false`. A flag of another type counts as set.
fn is_off(release: &Map<String, Value>, flag: &str) -> bool {
    matches!(
        release.get(flag),
        None | Some(Value::Null | Value::Bool(false))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(body: &str) -> Result<ReleaseVersion, UpdateFailure> {
        published_version(body.as_bytes())
    }

    #[test]
    fn a_published_release_gives_its_version() {
        let expected = Ok(ReleaseVersion::new(0, 3, 0));

        assert_eq!(
            read(
                r#"{"tag_name":"v0.3.0","draft":false,"prerelease":false,"html_url":"https://example.org"}"#
            ),
            expected
        );
        assert_eq!(read(r#"{"tag_name":"v0.3.0","draft":null}"#), expected);
    }

    #[test]
    fn drafts_previews_and_unknown_tags_are_no_release() {
        for body in [
            r#"{"tag_name":"v0.3.0","draft":true}"#,
            r#"{"tag_name":"v0.3.0","prerelease":true}"#,
            r#"{"tag_name":"v0.3.0","prerelease":"no"}"#,
            r#"{"tag_name":"v0.3.0-rc.1"}"#,
            r#"{"tag_name":"0.3.0"}"#,
            r#"{"tag_name":3}"#,
            "{}",
        ] {
            assert_eq!(read(body), Err(UpdateFailure::NoRelease), "{body}");
        }
    }

    #[test]
    fn anything_but_an_object_is_unexpected() {
        let deep = "[".repeat(100_000);
        for body in ["", "null", "[]", "<html>", r#"{"tag_name":"#, deep.as_str()] {
            assert_eq!(read(body), Err(UpdateFailure::Unexpected));
        }
        assert_eq!(published_version(&[0xFF]), Err(UpdateFailure::Unexpected));
    }
}

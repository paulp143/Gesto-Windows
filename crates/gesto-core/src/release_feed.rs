//! Reads the answer of GitHub about the latest release. Nothing in it is trusted: addresses are
//! built from checked numbers and never taken from the answer.

use serde_json::Value;

use crate::release_version::ReleaseVersion;

/// Length of the signature: two numbers of 32 bytes.
pub(crate) const SIGNATURE_LENGTH: usize = 64;
/// The largest setup file that is downloaded. The one of 0.1.0 has 8.6 MB.
pub(crate) const MAX_SETUP: usize = 64 * 1024 * 1024;

/// A file of a release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Asset {
    /// The number under which GitHub serves it.
    pub(crate) id: u64,
    /// The announced size in bytes.
    pub(crate) size: usize,
}

/// A published release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Release {
    pub(crate) version: ReleaseVersion,
    /// `None` if it is missing, ambiguous or unusable.
    pub(crate) setup: Option<Asset>,
    /// `None` under the same rules.
    pub(crate) signature: Option<Asset>,
}

/// What the answer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Feed {
    Release(Release),
    /// A draft, a prerelease or a tag that is not a version.
    NoRelease,
    /// Not a JSON object.
    Invalid,
}

/// Reads the answer to a request for the latest release.
pub(crate) fn parse(body: &[u8]) -> Feed {
    // The parser itself refuses deep nesting.
    let Ok(Value::Object(release)) = serde_json::from_slice(body) else {
        return Feed::Invalid;
    };
    let is_off = |field: &str| {
        matches!(
            release.get(field),
            None | Some(Value::Null | Value::Bool(false))
        )
    };
    let version = release
        .get("tag_name")
        .and_then(Value::as_str)
        .and_then(|tag| tag.strip_prefix('v'))
        .and_then(ReleaseVersion::parse);
    let Some(version) = version.filter(|_| is_off("draft") && is_off("prerelease")) else {
        return Feed::NoRelease;
    };
    let assets = release
        .get("assets")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let name = format!("Gesto-Setup-{version}.exe");
    Feed::Release(Release {
        version,
        setup: asset(assets, &name).filter(|setup| setup.size <= MAX_SETUP),
        signature: asset(assets, &format!("{name}.sig"))
            .filter(|signature| signature.size == SIGNATURE_LENGTH),
    })
}

/// The only asset called `name`, if it is complete.
fn asset(assets: &[Value], name: &str) -> Option<Asset> {
    let mut matches = assets
        .iter()
        .filter(|asset| asset.get("name").and_then(Value::as_str) == Some(name));
    let asset = matches.next()?;
    if matches.next().is_some() || asset.get("state").and_then(Value::as_str) != Some("uploaded") {
        return None;
    }
    let id = asset.get("id")?.as_u64().filter(|id| *id > 0)?;
    let size = asset.get("size")?.as_u64().filter(|size| *size > 0)?;
    Some(Asset {
        id,
        size: usize::try_from(size).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETUP: &str =
        r#"{"name":"Gesto-Setup-0.3.0.exe","id":11,"size":1000,"state":"uploaded"}"#;
    const SIGNATURE: &str =
        r#"{"name":"Gesto-Setup-0.3.0.exe.sig","id":12,"size":64,"state":"uploaded"}"#;

    fn release(fields: &str, assets: &[&str]) -> Feed {
        let assets = assets.join(",");
        parse(format!(r#"{{"tag_name":"v0.3.0"{fields},"assets":[{assets}]}}"#).as_bytes())
    }

    fn files(assets: &[&str]) -> (Option<Asset>, Option<Asset>) {
        match release("", assets) {
            Feed::Release(release) => (release.setup, release.signature),
            other => panic!("no release: {other:?}"),
        }
    }

    #[test]
    fn a_release_has_a_version_a_setup_and_a_signature() {
        assert_eq!(
            release(r#","draft":false,"prerelease":null"#, &[SETUP, SIGNATURE]),
            Feed::Release(Release {
                version: ReleaseVersion::new(0, 3, 0),
                setup: Some(Asset { id: 11, size: 1000 }),
                signature: Some(Asset { id: 12, size: 64 }),
            })
        );
    }

    #[test]
    fn drafts_prereleases_and_flags_of_another_type_are_no_release() {
        for fields in [
            r#","draft":true"#,
            r#","prerelease":true"#,
            r#","draft":"false""#,
            r#","prerelease":0"#,
        ] {
            assert_eq!(release(fields, &[SETUP]), Feed::NoRelease, "{fields}");
        }
    }

    #[test]
    fn only_a_plain_version_with_v_is_a_release() {
        for tag in ["0.3.0", "v0.3", "v0.3.0-rc.1", "nightly", ""] {
            let body = format!(r#"{{"tag_name":"{tag}"}}"#);
            assert_eq!(parse(body.as_bytes()), Feed::NoRelease, "{tag}");
        }
        assert_eq!(parse(br#"{"tag_name":3}"#), Feed::NoRelease);
        assert_eq!(parse(b"{}"), Feed::NoRelease);
    }

    #[test]
    fn anything_but_an_object_is_invalid() {
        for body in ["", "[]", "null", "{", "<html>"] {
            assert_eq!(parse(body.as_bytes()), Feed::Invalid, "{body}");
        }
        assert_eq!(parse("[".repeat(100_000).as_bytes()), Feed::Invalid);
    }

    #[test]
    fn a_release_without_files_is_still_a_release() {
        assert_eq!(files(&[]), (None, None));
        let body = br#"{"tag_name":"v0.3.0","assets":"none"}"#;
        assert!(matches!(parse(body), Feed::Release(_)));
    }

    #[test]
    fn an_ambiguous_or_unfinished_file_does_not_count() {
        assert_eq!(files(&[SETUP, SETUP]).0, None);
        assert_eq!(files(&[&SETUP.replace("uploaded", "starter")]).0, None);
        assert_eq!(files(&[&SETUP.replace("0.3.0", "0.2.0")]).0, None);
        assert_eq!(files(&[&SETUP.replace(":11", ":0")]).0, None);
        assert_eq!(files(&[&SETUP.replace(":11", ":-1")]).0, None);
        assert_eq!(files(&[&SETUP.replace(":11", r#":"11""#)]).0, None);
    }

    #[test]
    fn sizes_have_limits() {
        let sized = |size: usize| SETUP.replace("1000", &size.to_string());
        assert_eq!(files(&[&sized(0)]).0, None);
        assert!(files(&[&sized(MAX_SETUP)]).0.is_some());
        assert_eq!(files(&[&sized(MAX_SETUP + 1)]).0, None);
        assert_eq!(files(&[&SIGNATURE.replace(":64", ":65")]).1, None);
    }
}

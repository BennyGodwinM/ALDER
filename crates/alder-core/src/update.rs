//! In-app update check: pure logic shared by every front end (desktop, iPad, web).
//!
//! The shell fetches `https://api.github.com/repos/BennyGodwinM/ALDER/releases/latest` and hands
//! the JSON body to [`check`]. No network code lives here, so it runs unchanged under WASM.

use serde::Deserialize;
use std::cmp::Ordering;

/// URL of the latest-release endpoint the shell should fetch.
pub const LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/BennyGodwinM/ALDER/releases/latest";

/// A parsed semantic version (`major.minor.patch[-pre]`; build metadata ignored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl Version {
    /// Parse `1.2.3`, `v1.2.3` or `1.2.3-rc.1`.
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim().trim_start_matches('v');
        let s = s.split('+').next()?;
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p.to_string())),
            Some(_) => return None,
            None => (s, None),
        };
        let mut it = core.split('.');
        let v = Version {
            major: it.next()?.parse().ok()?,
            minor: it.next()?.parse().ok()?,
            patch: it.next()?.parse().ok()?,
            pre,
        };
        it.next().is_none().then_some(v)
    }
}

impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(o.major, o.minor, o.patch))
            .then_with(|| match (&self.pre, &o.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater, // a release outranks its pre-releases
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => cmp_pre(a, b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// SemVer pre-release precedence: numeric identifiers compare numerically and sort below text.
fn cmp_pre(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.split('.'), b.split('.'));
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) => {
                let o = match (p.parse::<u64>(), q.parse::<u64>()) {
                    (Ok(m), Ok(n)) => m.cmp(&n),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => p.cmp(q),
                };
                if o != Ordering::Equal {
                    return o;
                }
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<RawAsset>,
}

#[derive(Debug, Deserialize)]
struct RawAsset {
    name: String,
    browser_download_url: String,
}

/// Everything the UI needs to offer an update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    pub title: String,
    /// Release notes (the CHANGELOG section), Markdown.
    pub notes: String,
    pub page_url: String,
    /// Download URL of the asset for the requested target, if one was published.
    pub asset_url: Option<String>,
    /// URL of the `SHA256SUMS` file, used to verify the download before installing.
    pub checksums_url: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UpdateError {
    BadCurrentVersion(String),
    BadResponse(String),
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateError::BadCurrentVersion(v) => write!(f, "invalid current version '{v}'"),
            UpdateError::BadResponse(e) => write!(f, "unreadable release response: {e}"),
        }
    }
}

impl std::error::Error for UpdateError {}

/// Compare `current` with a GitHub "latest release" JSON body.
///
/// Returns `Ok(Some(update))` when the release is newer, `Ok(None)` when up to date, drafts or
/// unparsable tags are ignored. `target` is a Rust target triple such as
/// `x86_64-pc-windows-msvc`; the asset is matched by the name the release workflow publishes.
pub fn check(
    current: &str,
    release_json: &str,
    target: &str,
) -> Result<Option<Update>, UpdateError> {
    let cur = Version::parse(current)
        .ok_or_else(|| UpdateError::BadCurrentVersion(current.to_string()))?;
    let raw: RawRelease =
        serde_json::from_str(release_json).map_err(|e| UpdateError::BadResponse(e.to_string()))?;
    if raw.draft {
        return Ok(None);
    }
    let Some(latest) = Version::parse(&raw.tag_name) else {
        return Ok(None);
    };
    // Stable users are not offered pre-releases.
    if latest <= cur || (raw.prerelease && cur.pre.is_none()) {
        return Ok(None);
    }
    let asset_url = raw
        .assets
        .iter()
        .find(|a| a.name.contains(target) && !a.name.ends_with(".sha256"))
        .map(|a| a.browser_download_url.clone());
    let checksums_url = raw
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS")
        .map(|a| a.browser_download_url.clone());
    Ok(Some(Update {
        title: raw.name.unwrap_or_else(|| raw.tag_name.clone()),
        version: latest,
        notes: raw.body.unwrap_or_default(),
        page_url: raw.html_url,
        asset_url,
        checksums_url,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, pre: bool, draft: bool) -> String {
        format!(
            r#"{{"tag_name":"{tag}","name":"ALDER {tag}","body":"Added\n- x","html_url":"https://example.test/r","prerelease":{pre},"draft":{draft},
            "assets":[{{"name":"alder-{tag}-x86_64-pc-windows-msvc.zip","browser_download_url":"https://example.test/w.zip"}},
            {{"name":"alder-{tag}-x86_64-pc-windows-msvc.zip.sha256","browser_download_url":"https://example.test/w.sha"}},
            {{"name":"SHA256SUMS","browser_download_url":"https://example.test/sums"}}]}}"#
        )
    }

    #[test]
    fn parses_and_orders() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("0.2.0") > v("0.1.9"));
        assert!(v("1.0.0") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.2") > v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.10") > v("1.0.0-rc.2"));
        assert!(v("1.0.0-1") < v("1.0.0-alpha"));
        assert_eq!(v("v1.2.3+build5"), v("1.2.3"));
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
        assert!(Version::parse("1.2.3-").is_none());
        assert!(Version::parse("x.y.z").is_none());
    }

    #[test]
    fn offers_newer_release_with_asset() {
        let u = check(
            "0.1.0",
            &rel("v0.2.0", false, false),
            "x86_64-pc-windows-msvc",
        )
        .unwrap()
        .unwrap();
        assert_eq!(u.version, Version::parse("0.2.0").unwrap());
        assert_eq!(u.asset_url.as_deref(), Some("https://example.test/w.zip"));
        assert_eq!(
            u.checksums_url.as_deref(),
            Some("https://example.test/sums")
        );
        assert!(u.notes.contains("- x"));
    }

    #[test]
    fn missing_target_asset_still_offers_notes() {
        let u = check(
            "0.1.0",
            &rel("v0.2.0", false, false),
            "aarch64-apple-darwin",
        )
        .unwrap()
        .unwrap();
        assert!(u.asset_url.is_none());
    }

    #[test]
    fn up_to_date_draft_and_prerelease_are_ignored() {
        let t = "x86_64-pc-windows-msvc";
        assert!(check("0.2.0", &rel("v0.2.0", false, false), t)
            .unwrap()
            .is_none());
        assert!(check("0.3.0", &rel("v0.2.0", false, false), t)
            .unwrap()
            .is_none());
        assert!(check("0.1.0", &rel("v0.2.0", false, true), t)
            .unwrap()
            .is_none());
        assert!(check("0.1.0", &rel("v0.2.0-rc.1", true, false), t)
            .unwrap()
            .is_none());
        assert!(check("0.2.0-rc.1", &rel("v0.2.0-rc.2", true, false), t)
            .unwrap()
            .is_some());
        assert!(check("0.1.0", &rel("nightly", false, false), t)
            .unwrap()
            .is_none());
    }

    #[test]
    fn errors_are_reported() {
        assert_eq!(
            check("bad", "{}", "t"),
            Err(UpdateError::BadCurrentVersion("bad".into()))
        );
        assert!(matches!(
            check("0.1.0", "not json", "t"),
            Err(UpdateError::BadResponse(_))
        ));
    }
}

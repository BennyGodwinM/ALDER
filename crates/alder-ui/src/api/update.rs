//! Update check for the app. The browser fetches the latest-release JSON from GitHub when the
//! user asks (nothing is sent automatically, and nothing about the project leaves the machine);
//! this turns it into what the dialog shows, using the same logic as `alder --check-update`.

use alder_core::update::{self, Version};
use serde_json::{json, Value};

/// The Rust target triple this build was made for (selects the release asset).
pub const TARGET: &str = env!("ALDER_TARGET");

fn ver(v: &Version) -> String {
    let base = format!("{}.{}.{}", v.major, v.minor, v.patch);
    match &v.pre {
        Some(p) => format!("{base}-{p}"),
        None => base,
    }
}

/// `release_json` is the body of `update::LATEST_RELEASE_URL`.
pub fn check(current: &str, release_json: &str, target: &str) -> Result<Value, String> {
    match update::check(current, release_json, target) {
        Ok(Some(u)) => Ok(json!({
            "state": "available",
            "current": current,
            "version": ver(&u.version),
            "title": u.title,
            "notes": u.notes,
            "page_url": u.page_url,
            "asset_url": u.asset_url,
            "checksums_url": u.checksums_url,
        })),
        Ok(None) => Ok(json!({"state": "current", "current": current})),
        Err(e) => Err(format!(
            "Could not read the release information: {e}. Try again later, or open the Releases page."
        )),
    }
}

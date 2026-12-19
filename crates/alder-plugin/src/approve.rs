//! Approval of Tier 3 compute modules: once per plugin id, version and content hash.
//!
//! Stored in `~/.alder/approved_compute.toml` (or the file named by `ALDER_APPROVALS`).
//! Any change to the plugin changes its hash, so an updated plugin must be approved again.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Approvals {
    #[serde(default, rename = "approved")]
    pub approved: Vec<Approval>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Approval {
    pub id: String,
    pub version: String,
    pub sha256: String,
}

pub fn store_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ALDER_APPROVALS") {
        return Some(PathBuf::from(p));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(
        PathBuf::from(home)
            .join(".alder")
            .join("approved_compute.toml"),
    )
}

impl Approvals {
    pub fn load() -> Approvals {
        store_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn is_approved(&self, id: &str, version: &str, sha256: &str) -> bool {
        self.approved
            .iter()
            .any(|a| a.id == id && a.version == version && a.sha256 == sha256)
    }

    /// Record an approval (no duplicates) and write the store.
    pub fn approve(&mut self, id: &str, version: &str, sha256: &str) -> Result<(), String> {
        if !self.is_approved(id, version, sha256) {
            self.approved.push(Approval {
                id: id.into(),
                version: version.into(),
                sha256: sha256.into(),
            });
        }
        self.save()
    }

    /// Withdraw every approval of this plugin id and version.
    pub fn revoke(&mut self, id: &str, version: &str) -> Result<(), String> {
        self.approved
            .retain(|a| !(a.id == id && a.version == version));
        self.save()
    }

    fn save(&self) -> Result<(), String> {
        let p =
            store_path().ok_or("cannot find a home folder; set ALDER_APPROVALS to a file path")?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)
                .map_err(|e| format!("cannot create {}: {e}", d.display()))?;
        }
        let t = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&p, t).map_err(|e| format!("cannot write {}: {e}", p.display()))
    }
}

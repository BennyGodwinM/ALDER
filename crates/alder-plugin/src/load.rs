//! Read a plugin folder into memory and hash its content.

use crate::model::*;
use sha2::{Digest, Sha256};
use std::path::{Component, Path};

/// Largest single file read from a plugin (bytes).
pub const MAX_FILE_BYTES: u64 = 1_000_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plugin {
    pub manifest: Option<Manifest>,
    pub standards: Vec<StandardFile>,
    pub parameters: Vec<Parameter>,
    pub factors: Vec<Factor>,
    pub envelopes: Vec<Envelope>,
    pub loadcases: Vec<LoadCase>,
    pub checks: Vec<Check>,
    pub tests: Vec<Test>,
    /// Declared compute modules with their bytes (hashed with the plugin).
    pub compute: Vec<(ComputeDecl, Vec<u8>)>,
    /// Contents of `plugin.sig`, if present. Not part of the hash.
    pub signature: Option<crate::sign::Sig>,
    /// SHA-256 over the manifest and every listed file (path and bytes), hex.
    pub sha256: String,
    /// Problems found while reading, as (path, message, action).
    pub read_errors: Vec<(String, String, String)>,
}

/// True for a plain relative path inside the plugin folder (no `..`, root or drive).
pub fn is_safe_relative(p: &str) -> bool {
    !p.is_empty()
        && Path::new(p)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Load `dir/plugin.toml` and the files it lists. Problems are collected in `read_errors`
/// so the validator can report all of them at once.
pub fn load_dir(dir: &Path) -> Plugin {
    let mut pl = Plugin::default();
    let mut hasher = Sha256::new();
    let mpath = dir.join("plugin.toml");
    let text = match std::fs::read_to_string(&mpath) {
        Ok(t) => t,
        Err(e) => {
            pl.read_errors.push((
                "plugin.toml".into(),
                format!("cannot read: {e}"),
                "Run 'alder plugin new' or point at the plugin folder.".into(),
            ));
            return pl;
        }
    };
    hasher.update(b"plugin.toml\0");
    hasher.update(text.as_bytes());
    let manifest: Manifest = match toml::from_str(&text) {
        Ok(m) => m,
        Err(e) => {
            pl.read_errors.push((
                "plugin.toml".into(),
                e.message().to_string(),
                "Fix the manifest; see the plugin author guide.".into(),
            ));
            return pl;
        }
    };
    let mut files = manifest.content.files();
    files.sort();
    for (kind, rel) in files {
        if !is_safe_relative(rel) {
            pl.read_errors.push((
                rel.into(),
                "path must be relative and stay inside the plugin folder".into(),
                "Use a path such as data/checks.toml.".into(),
            ));
            continue;
        }
        let p = dir.join(rel);
        match std::fs::metadata(&p) {
            Ok(m) if m.len() > MAX_FILE_BYTES => {
                pl.read_errors.push((
                    rel.into(),
                    format!("file is larger than {MAX_FILE_BYTES} bytes"),
                    "Split it into several files.".into(),
                ));
                continue;
            }
            Err(e) => {
                pl.read_errors.push((
                    rel.into(),
                    format!("cannot read: {e}"),
                    "Create the file or remove it from [content] in plugin.toml.".into(),
                ));
                continue;
            }
            _ => {}
        }
        let Ok(t) = std::fs::read_to_string(&p) else {
            pl.read_errors.push((
                rel.into(),
                "not valid UTF-8 text".into(),
                "Save it as UTF-8.".into(),
            ));
            continue;
        };
        hasher.update(rel.as_bytes());
        hasher.update(b"\0");
        hasher.update(t.as_bytes());
        let err = |pl: &mut Plugin, e: toml::de::Error| {
            pl.read_errors.push((
                rel.into(),
                e.message().to_string(),
                "Fix the file; see the plugin author guide.".into(),
            ))
        };
        macro_rules! parse {
            ($ty:ty, $f:expr) => {
                match toml::from_str::<$ty>(&t) {
                    Ok(v) => $f(&mut pl, v),
                    Err(e) => err(&mut pl, e),
                }
            };
        }
        match kind {
            "standards" => parse!(StandardFile, |pl: &mut Plugin, v| pl.standards.push(v)),
            "parameters" => parse!(ParameterFile, |pl: &mut Plugin, v: ParameterFile| pl
                .parameters
                .extend(v.parameter)),
            "factors" => parse!(FactorFile, |pl: &mut Plugin, v: FactorFile| pl
                .factors
                .extend(v.factor)),
            "envelopes" => parse!(EnvelopeFile, |pl: &mut Plugin, v: EnvelopeFile| pl
                .envelopes
                .extend(v.envelope)),
            "loadcases" => parse!(LoadCaseFile, |pl: &mut Plugin, v: LoadCaseFile| pl
                .loadcases
                .extend(v.loadcase)),
            "checks" => parse!(CheckFile, |pl: &mut Plugin, v: CheckFile| pl
                .checks
                .extend(v.check)),
            "tests" => parse!(TestFile, |pl: &mut Plugin, v: TestFile| pl
                .tests
                .extend(v.test)),
            _ => {}
        }
    }
    for d in &manifest.compute {
        let mut paths = vec![d.module.as_str()];
        paths.extend(d.source.as_deref());
        let mut wasm = Vec::new();
        for (i, rel) in paths.into_iter().enumerate() {
            if !is_safe_relative(rel) {
                pl.read_errors.push((
                    rel.into(),
                    "path must be relative and stay inside the plugin folder".into(),
                    "Use a path such as compute/gust.wasm.".into(),
                ));
                continue;
            }
            let p = dir.join(rel);
            match std::fs::metadata(&p).map(|m| m.len()) {
                Ok(n) if n > MAX_FILE_BYTES => pl.read_errors.push((
                    rel.into(),
                    format!("file is larger than {MAX_FILE_BYTES} bytes"),
                    "Make the module smaller (build in release mode, strip).".into(),
                )),
                Ok(_) => match std::fs::read(&p) {
                    Ok(b) => {
                        hasher.update(rel.as_bytes());
                        hasher.update(b"\0");
                        hasher.update(&b);
                        if i == 0 {
                            wasm = b;
                        }
                    }
                    Err(e) => pl.read_errors.push((
                        rel.into(),
                        format!("cannot read: {e}"),
                        "Create the file or fix the path in [[compute]].".into(),
                    )),
                },
                Err(e) => pl.read_errors.push((
                    rel.into(),
                    format!("cannot read: {e}"),
                    "Create the file or fix the path in [[compute]].".into(),
                )),
            }
        }
        pl.compute.push((d.clone(), wasm));
    }
    if let Ok(t) = std::fs::read_to_string(dir.join("plugin.sig")) {
        match toml::from_str(&t) {
            Ok(sig) => pl.signature = Some(sig),
            Err(e) => pl.read_errors.push((
                "plugin.sig".into(),
                e.message().to_string(),
                "Delete the file or sign the plugin again with 'alder plugin pack --key'.".into(),
            )),
        }
    }
    pl.sha256 = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    pl.manifest = Some(manifest);
    pl
}

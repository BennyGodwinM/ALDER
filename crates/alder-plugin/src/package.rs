//! `.alderplugin` packages: a zip of the plugin folder (manifest, listed data files, README and
//! LICENSE). Packing is deterministic. Unpacking treats the archive as untrusted input: entry
//! count and size are capped, names must stay inside the folder, links are refused, and the
//! result must validate before it is moved into place.

use crate::load::{is_safe_relative, load_dir};
use crate::validate::{validate, Severity};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const MAX_ENTRIES: usize = 200;
pub const MAX_TOTAL_BYTES: u64 = 20_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct PackInfo {
    pub id: String,
    pub version: String,
    /// Content hash, as printed by `alder plugin validate` and pinned in `[[plugins]]`.
    pub sha256: String,
    pub files: Vec<String>,
}

fn first_error(dir: &Path) -> Result<crate::load::Plugin, String> {
    let pl = load_dir(dir);
    let errs: Vec<String> = validate(&pl)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}", i.path, i.message))
        .collect();
    if errs.is_empty() {
        Ok(pl)
    } else {
        Err(format!(
            "the plugin has {} error(s): {}. Run 'alder plugin validate' and fix them.",
            errs.len(),
            errs.join("; ")
        ))
    }
}

/// Write `<id>-<version>.alderplugin` into `out_dir`; the plugin must validate.
/// `signing` is (secret key as hex, signer name): the package then carries `plugin.sig`.
pub fn pack(
    dir: &Path,
    out_dir: &Path,
    signing: Option<(&str, &str)>,
) -> Result<(PathBuf, PackInfo), String> {
    let pl = first_error(dir)?;
    let m = &pl.manifest.as_ref().expect("validated").plugin;
    let mut files: Vec<String> = vec!["plugin.toml".into()];
    files.extend(
        pl.manifest
            .as_ref()
            .expect("validated")
            .content
            .files()
            .into_iter()
            .map(|(_, p)| p.to_string()),
    );
    for d in &pl.manifest.as_ref().expect("validated").compute {
        files.push(d.module.clone());
        files.extend(d.source.clone());
    }
    for extra in ["README.md", "LICENSE"] {
        if dir.join(extra).is_file() {
            files.push(extra.into());
        }
    }
    files.retain(|f| f != "plugin.sig");
    files.sort();
    files.dedup();
    let sig = match signing {
        Some((key, who)) => {
            let sg = crate::sign::sign(&m.id, &m.version, &pl.sha256, key, who)?;
            Some(toml::to_string(&sg).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    let out = out_dir.join(format!("{}-{}.alderplugin", m.id, m.version));
    std::fs::create_dir_all(out_dir).map_err(|e| {
        format!(
            "cannot create '{}': {e}. Choose a writable folder.",
            out_dir.display()
        )
    })?;
    let f = std::fs::File::create(&out).map_err(|e| {
        format!(
            "cannot write '{}': {e}. Choose a writable folder.",
            out.display()
        )
    })?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for name in &files {
        let bytes =
            std::fs::read(dir.join(name)).map_err(|e| format!("cannot read '{name}': {e}"))?;
        z.start_file(name.as_str(), opts)
            .map_err(|e| e.to_string())?;
        z.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    if let Some(t) = &sig {
        z.start_file("plugin.sig", opts)
            .map_err(|e| e.to_string())?;
        z.write_all(t.as_bytes()).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    Ok((
        out,
        PackInfo {
            id: m.id.clone(),
            version: m.version.clone(),
            sha256: pl.sha256.clone(),
            files,
        },
    ))
}

/// Unpack a package into `tmp` with every safety check, without validating the plugin.
/// `tmp` is created if missing. The caller removes it. Used by `install` and by the UI preview.
pub fn extract(file: &Path, tmp: &Path) -> Result<(), String> {
    let f = std::fs::File::open(file)
        .map_err(|e| format!("cannot read '{}': {e}. Check the path.", file.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| {
        format!(
            "'{}' is not a plugin package: {e}. Re-download or re-pack it.",
            file.display()
        )
    })?;
    if z.len() > MAX_ENTRIES {
        return Err(format!(
            "the package has more than {MAX_ENTRIES} files. It is not a valid plugin."
        ));
    }
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().to_string();
        if e.is_dir() {
            continue;
        }
        if !is_safe_relative(&name) || e.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err(format!(
                "the package contains an unsafe entry '{name}'. Do not install it."
            ));
        }
        total += e.size();
        if total > MAX_TOTAL_BYTES {
            return Err(
                "the package is larger than 20 MB when unpacked. It is not a valid plugin.".into(),
            );
        }
        let mut buf = Vec::new();
        e.by_ref()
            .take(MAX_TOTAL_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|e| e.to_string())?;
        let dest = tmp.join(&name);
        std::fs::create_dir_all(dest.parent().unwrap_or(tmp)).map_err(|e| e.to_string())?;
        std::fs::write(&dest, buf).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Extract a package into `<dest_root>/<id>-<version>` after checking it. Refuses to overwrite.
pub fn install(file: &Path, dest_root: &Path) -> Result<(PathBuf, PackInfo), String> {
    std::fs::File::open(file)
        .map_err(|e| format!("cannot read '{}': {e}. Check the path.", file.display()))?;
    std::fs::create_dir_all(dest_root).map_err(|e| {
        format!(
            "cannot create '{}': {e}. Choose a writable folder.",
            dest_root.display()
        )
    })?;
    // Not the process id: WASI (the browser build) has none and std panics asking for it.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let tmp = dest_root.join(format!(".installing-{stamp}"));
    let _ = std::fs::remove_dir_all(&tmp);
    let result = (|| -> Result<(PathBuf, PackInfo), String> {
        extract(file, &tmp)?;
        let pl = first_error(&tmp)?;
        let m = &pl.manifest.as_ref().expect("validated").plugin;
        let dest = dest_root.join(format!("{}-{}", m.id, m.version));
        if dest.exists() {
            return Err(format!(
                "'{}' already exists. Remove it first if you mean to replace this version.",
                dest.display()
            ));
        }
        std::fs::rename(&tmp, &dest)
            .map_err(|e| format!("cannot move into '{}': {e}", dest.display()))?;
        Ok((
            dest,
            PackInfo {
                id: m.id.clone(),
                version: m.version.clone(),
                sha256: pl.sha256.clone(),
                files: Vec::new(),
            },
        ))
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugins/example-spec")
    }
    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("alder-pkg-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn pack_is_deterministic_and_install_round_trips_the_hash() {
        let d = tmp("a");
        let (f1, info) = pack(&example(), &d, None).unwrap();
        let first = std::fs::read(&f1).unwrap();
        let (f2, _) = pack(&example(), &d, None).unwrap();
        assert_eq!(first, std::fs::read(&f2).unwrap());
        assert!(f1.ends_with("com.example.str-001-1.0.0.alderplugin"));
        let (dest, inst) = install(&f1, &d.join("installed")).unwrap();
        assert_eq!(inst.sha256, info.sha256);
        assert!(dest.join("plugin.toml").is_file());
        assert!(install(&f1, &d.join("installed"))
            .unwrap_err()
            .contains("already exists"));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn compute_module_and_source_travel_in_the_package() {
        let d = tmp("c");
        let src =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugins/example-compute");
        let (f, info) = pack(&src, &d, None).unwrap();
        let (dest, inst) = install(&f, &d.join("installed")).unwrap();
        assert_eq!(inst.sha256, info.sha256);
        assert!(dest.join("compute/vc_min.wasm").is_file());
        assert!(dest.join("compute/vc_min.wat").is_file());
        assert_eq!(load_dir(&dest).sha256, load_dir(&src).sha256);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn signed_package_installs_and_verifies() {
        let d = tmp("s");
        let (sk, pk) = crate::sign::keygen();
        let (f, _) = pack(&example(), &d, Some((&sk, "Example Aerospace"))).unwrap();
        let (dest, _) = install(&f, &d.join("installed")).unwrap();
        let pl = load_dir(&dest);
        let store = crate::sign::TrustStore {
            require_signed: true,
            key: vec![crate::sign::TrustedKey {
                name: "EA".into(),
                public_key: pk,
            }],
        };
        assert_eq!(
            crate::sign::trust(&pl, &store),
            crate::sign::Trust::SignedTrusted {
                signer: "Example Aerospace".into()
            }
        );
        // the signature does not change the content hash
        assert_eq!(pl.sha256, load_dir(&example()).sha256);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn unsafe_and_invalid_packages_are_refused() {
        let d = tmp("b");
        std::fs::create_dir_all(&d).unwrap();
        let bad = d.join("bad.alderplugin");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&bad).unwrap());
        z.start_file("../evil.toml", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        assert!(install(&bad, &d.join("out"))
            .unwrap_err()
            .contains("unsafe"));
        assert!(!d.join("evil.toml").exists());

        let junk = d.join("junk.alderplugin");
        std::fs::write(&junk, b"not a zip").unwrap();
        assert!(install(&junk, &d.join("out"))
            .unwrap_err()
            .contains("not a plugin package"));

        let empty = d.join("empty.alderplugin");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&empty).unwrap());
        z.start_file("README.md", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.finish().unwrap();
        assert!(install(&empty, &d.join("out")).is_err());
        let left = std::fs::read_dir(d.join("out"))
            .map(|r| {
                r.flatten()
                    .filter(|e| e.file_name().to_string_lossy().starts_with(".installing-"))
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(left, 0);
        std::fs::remove_dir_all(&d).ok();
    }
}

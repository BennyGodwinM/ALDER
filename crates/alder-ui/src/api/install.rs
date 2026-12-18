//! In-app update install. Runs only after the user accepts in the update dialog, and only for a
//! release found by the check: the asset and checksum URLs are the ones the server stored from
//! that check, never values sent with the install request.
//!
//! Steps: download the platform asset, look its SHA-256 up in the release's `SHA256SUMS` and
//! compare, unpack the `alder` binary, run it with `--version` as a sanity check, replace the
//! running binary (`self-replace` handles Windows' locked-executable rule) and restart.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Release downloads must come from this project's GitHub releases.
const ALLOWED_PREFIX: &str = "https://github.com/BennyGodwinM/ALDER/releases/download/";
const MAX_ASSET: u64 = 300 * 1024 * 1024;

/// Debug builds (tests) may point at a local server with `ALDER_UPDATE_ALLOW_PREFIX`. Release
/// builds ignore it.
pub fn allowed_prefix() -> String {
    if cfg!(debug_assertions) {
        if let Ok(p) = std::env::var("ALDER_UPDATE_ALLOW_PREFIX") {
            return p;
        }
    }
    ALLOWED_PREFIX.to_string()
}

pub fn url_allowed(prefix: &str, url: &str) -> bool {
    url.starts_with(prefix)
}

fn download(url: &str, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .build();
    let resp = agent.get(url).call().map_err(|e| {
        format!("Could not download {url}: {e}. Check your network connection and try again.")
    })?;
    let mut r = resp.into_reader().take(MAX_ASSET + 1);
    let mut out = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Update cancelled. Nothing was changed.".into());
        }
        let n = r
            .read(&mut buf)
            .map_err(|e| format!("The download was interrupted: {e}. Try again."))?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        if out.len() as u64 > MAX_ASSET {
            return Err("The download is larger than any ALDER release. It was discarded.".into());
        }
    }
    Ok(out)
}

fn file_name(url: &str) -> &str {
    url.rsplit('/').next().unwrap_or(url)
}

/// The hex digest listed for `asset` in a `sha256sum`-format file.
pub fn digest_for<'a>(sums: &'a str, asset: &str) -> Option<&'a str> {
    sums.lines().find_map(|l| {
        let (hex, name) = l.split_once(char::is_whitespace)?;
        (name.trim().trim_start_matches('*') == asset).then_some(hex.trim())
    })
}

/// The `alder` / `alder.exe` binary inside a release archive (`.zip` or `.tar.gz`).
pub fn extract_binary(archive: &[u8], asset: &str) -> Result<Vec<u8>, String> {
    let want = if asset.contains("windows") {
        "alder.exe"
    } else {
        "alder"
    };
    let mut out = Vec::new();
    if asset.ends_with(".zip") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(archive))
            .map_err(|e| format!("The downloaded archive is not a valid zip: {e}."))?;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| e.to_string())?;
            if f.is_file() && f.name().rsplit('/').next() == Some(want) {
                f.read_to_end(&mut out).map_err(|e| e.to_string())?;
                return Ok(out);
            }
        }
    } else {
        let gz = flate2::read::GzDecoder::new(archive);
        let mut t = tar::Archive::new(gz);
        for e in t
            .entries()
            .map_err(|e| format!("The downloaded archive is not a valid tar.gz: {e}."))?
        {
            let mut e = e.map_err(|e| e.to_string())?;
            let is_bin = e.header().entry_type().is_file()
                && e.path()
                    .map_err(|e| e.to_string())?
                    .file_name()
                    .is_some_and(|n| n == want);
            if is_bin {
                e.read_to_end(&mut out).map_err(|e| e.to_string())?;
                return Ok(out);
            }
        }
    }
    Err(format!(
        "The downloaded archive has no '{want}'. Download the release by hand from its page."
    ))
}

/// Download and verify; returns the new binary's bytes.
pub fn fetch_verified(
    prefix: &str,
    asset_url: &str,
    sums_url: &str,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, String> {
    for u in [asset_url, sums_url] {
        if !url_allowed(prefix, u) {
            return Err("The release points outside ALDER's GitHub releases. Nothing was downloaded; download it by hand from the release page.".into());
        }
    }
    let sums = String::from_utf8_lossy(&download(sums_url, cancel)?).into_owned();
    let asset = file_name(asset_url);
    let want = digest_for(&sums, asset).ok_or_else(|| {
        format!("SHA256SUMS has no entry for {asset}, so the download cannot be verified. Nothing was installed.")
    })?;
    let data = download(asset_url, cancel)?;
    let got: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if !got.eq_ignore_ascii_case(want) {
        return Err(format!(
            "The download does not match its checksum (expected {want}, got {got}). It was discarded and nothing was installed. Try again, or report this if it repeats."
        ));
    }
    extract_binary(&data, asset)
}

/// Write the binary to a temp file, run `--version` and compare with `version`.
pub fn stage(bin: &[u8], version: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("alder-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot write to the temp folder: {e}."))?;
    let p = dir.join(if cfg!(windows) { "alder.exe" } else { "alder" });
    let mut f = std::fs::File::create(&p).map_err(|e| e.to_string())?;
    f.write_all(bin).map_err(|e| e.to_string())?;
    drop(f);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755));
    }
    let out = std::process::Command::new(&p)
        .arg("--version")
        .output()
        .map_err(|e| {
            format!(
                "The downloaded program does not run on this computer: {e}. Nothing was installed."
            )
        })?;
    let text = String::from_utf8_lossy(&out.stdout);
    let expect = format!("alder v{version}");
    if text.trim() != expect {
        return Err(format!(
            "The downloaded program reports '{}', not '{expect}'. Nothing was installed.",
            text.trim()
        ));
    }
    Ok(p)
}

/// Replace the running binary with `staged`.
pub fn apply(staged: &Path) -> Result<(), String> {
    self_replace::self_replace(staged).map_err(|e| {
        format!("Could not replace ALDER: {e}. Close other copies of ALDER, or install the release by hand.")
    })?;
    let _ = std::fs::remove_dir_all(staged.parent().unwrap_or(staged));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_lookup_matches_exact_name() {
        let s = "aa11  alder-v1-x.tar.gz\nbb22 *alder-v1-y.zip\n";
        assert_eq!(digest_for(s, "alder-v1-x.tar.gz"), Some("aa11"));
        assert_eq!(digest_for(s, "alder-v1-y.zip"), Some("bb22"));
        assert_eq!(digest_for(s, "alder-v1"), None);
    }

    #[test]
    fn only_project_release_urls_are_allowed() {
        assert!(url_allowed(
            ALLOWED_PREFIX,
            "https://github.com/BennyGodwinM/ALDER/releases/download/v1/a.zip"
        ));
        assert!(!url_allowed(
            ALLOWED_PREFIX,
            "https://evil.example/BennyGodwinM/ALDER/releases/download/v1/a.zip"
        ));
        assert!(!url_allowed(
            ALLOWED_PREFIX,
            "http://github.com/BennyGodwinM/ALDER/releases/download/v1/a.zip"
        ));
    }

    fn targz(bin: &[u8]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        for (name, data) in [("alder-v9/README.md", &b"hi"[..]), ("alder-v9/alder", bin)] {
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_mode(0o755);
            h.set_cksum();
            b.append_data(&mut h, name, data).unwrap();
        }
        b.into_inner().unwrap().finish().unwrap()
    }

    fn zipped(bin: &[u8]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        w.start_file(
            "alder-v9/alder.exe",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        w.write_all(bin).unwrap();
        w.finish().unwrap().into_inner()
    }

    fn hex(d: &[u8]) -> String {
        Sha256::digest(d)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// Serve `files` (path -> body) from 127.0.0.1 until the process ends.
    fn serve(files: Vec<(String, Vec<u8>)>) -> String {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let base = format!(
            "http://127.0.0.1:{}/dl/",
            server.server_addr().to_ip().unwrap().port()
        );
        std::thread::spawn(move || {
            for r in server.incoming_requests() {
                let url = r.url().to_string();
                match files.iter().find(|(p, _)| url == format!("/dl/{p}")) {
                    Some((_, b)) => {
                        let _ = r.respond(tiny_http::Response::from_data(b.clone()));
                    }
                    None => {
                        let _ =
                            r.respond(tiny_http::Response::from_string("no").with_status_code(404));
                    }
                }
            }
        });
        base
    }

    #[test]
    fn verified_download_extracts_tar_and_zip_and_rejects_bad_checksum() {
        let no = AtomicBool::new(false);
        let tgz = targz(b"BINARY");
        let zp = zipped(b"EXE");
        let sums = format!(
            "{}  alder-v9-x86_64-unknown-linux-gnu.tar.gz\n{}  alder-v9-x86_64-pc-windows-msvc.zip\n{}  alder-v9-bad.tar.gz\n",
            hex(&tgz), hex(&zp), "0".repeat(64)
        );
        let base = serve(vec![
            (
                "alder-v9-x86_64-unknown-linux-gnu.tar.gz".into(),
                tgz.clone(),
            ),
            ("alder-v9-x86_64-pc-windows-msvc.zip".into(), zp),
            ("alder-v9-bad.tar.gz".into(), tgz),
            ("SHA256SUMS".into(), sums.into_bytes()),
        ]);
        let sums_url = format!("{base}SHA256SUMS");
        let got = fetch_verified(
            &base,
            &format!("{base}alder-v9-x86_64-unknown-linux-gnu.tar.gz"),
            &sums_url,
            &no,
        )
        .unwrap();
        assert_eq!(got, b"BINARY");
        let got = fetch_verified(
            &base,
            &format!("{base}alder-v9-x86_64-pc-windows-msvc.zip"),
            &sums_url,
            &no,
        )
        .unwrap();
        assert_eq!(got, b"EXE");
        let e = fetch_verified(&base, &format!("{base}alder-v9-bad.tar.gz"), &sums_url, &no)
            .unwrap_err();
        assert!(
            e.contains("does not match its checksum") && e.contains("nothing was installed"),
            "{e}"
        );
        let e = fetch_verified(
            &base,
            &format!("{base}alder-v9-unlisted.tar.gz"),
            &sums_url,
            &no,
        )
        .unwrap_err();
        assert!(e.contains("no entry"), "{e}");
        let e = fetch_verified("https://github.com/x/", &format!("{base}a"), &sums_url, &no)
            .unwrap_err();
        assert!(e.contains("outside"), "{e}");
        let yes = AtomicBool::new(true);
        let e = fetch_verified(
            &base,
            &format!("{base}alder-v9-x86_64-unknown-linux-gnu.tar.gz"),
            &sums_url,
            &yes,
        )
        .unwrap_err();
        assert!(e.contains("cancelled"), "{e}");
    }
}

//! Optional ed25519 signing of plugins. The signature covers the plugin id, version and content
//! hash, so it breaks if any listed file changes. `plugin.sig` sits beside `plugin.toml` and is not
//! part of the hash. Trust is the user's or organisation's choice: a signature proves who made
//! the plugin only for keys the trust store lists.

use crate::load::Plugin;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sig {
    /// Who signed, as the signer chose to name themselves (not verified by itself).
    pub signer: String,
    /// Public key, 64 hex characters.
    pub public_key: String,
    /// Signature, 128 hex characters.
    pub signature: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustStore {
    /// When true, plugins that are not signed by a trusted key are refused.
    #[serde(default)]
    pub require_signed: bool,
    #[serde(default)]
    pub key: Vec<TrustedKey>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustedKey {
    pub name: String,
    pub public_key: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Trust {
    Unsigned,
    Invalid(String),
    SignedUntrusted { signer: String },
    SignedTrusted { signer: String },
}

impl Trust {
    pub fn label(&self) -> String {
        match self {
            Trust::Unsigned => "unsigned".into(),
            Trust::Invalid(_) => "invalid signature".into(),
            Trust::SignedUntrusted { signer } => format!("signed by {signer} (key not trusted)"),
            Trust::SignedTrusted { signer } => format!("signed by {signer} (trusted)"),
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

fn message(id: &str, version: &str, sha256: &str) -> Vec<u8> {
    format!("alder-plugin-v1 {id} {version} {sha256}").into_bytes()
}

/// A new key pair as (secret hex, public hex).
pub fn keygen() -> (String, String) {
    let k = SigningKey::generate(&mut rand_core::OsRng);
    (hex(&k.to_bytes()), hex(k.verifying_key().as_bytes()))
}

/// Sign a plugin's identity and content hash with a secret key given as 64 hex characters.
pub fn sign(
    id: &str,
    version: &str,
    sha256: &str,
    secret_hex: &str,
    signer: &str,
) -> Result<Sig, String> {
    let sk: [u8; 32] = unhex(secret_hex.trim()).ok_or(
        "the key file is not a 64-character hex secret key. Create one with 'alder plugin keygen'.",
    )?;
    let k = SigningKey::from_bytes(&sk);
    let sig = k.sign(&message(id, version, sha256));
    Ok(Sig {
        signer: signer.to_string(),
        public_key: hex(k.verifying_key().as_bytes()),
        signature: hex(&sig.to_bytes()),
    })
}

/// Check a loaded plugin's signature against the trust store.
pub fn trust(pl: &Plugin, store: &TrustStore) -> Trust {
    let (Some(sig), Some(m)) = (&pl.signature, &pl.manifest) else {
        return Trust::Unsigned;
    };
    let bad = |why: &str| Trust::Invalid(why.to_string());
    let Some(pk) = unhex::<32>(&sig.public_key).and_then(|b| VerifyingKey::from_bytes(&b).ok())
    else {
        return bad("the public key is malformed");
    };
    let Some(sg) = unhex::<64>(&sig.signature).map(|b| Signature::from_bytes(&b)) else {
        return bad("the signature is malformed");
    };
    if pk
        .verify(&message(&m.plugin.id, &m.plugin.version, &pl.sha256), &sg)
        .is_err()
    {
        return bad("the plugin changed after it was signed, or the signature is forged");
    }
    if store
        .key
        .iter()
        .any(|k| k.public_key.eq_ignore_ascii_case(&sig.public_key))
    {
        Trust::SignedTrusted {
            signer: sig.signer.clone(),
        }
    } else {
        Trust::SignedUntrusted {
            signer: sig.signer.clone(),
        }
    }
}

/// Load the trust store: `ALDER_TRUSTED_KEYS` if set, else `~/.alder/trusted_keys.toml`.
/// A missing file is an empty store; a malformed one is an error.
pub fn load_store() -> Result<TrustStore, String> {
    let path = match std::env::var_os("ALDER_TRUSTED_KEYS") {
        Some(p) => std::path::PathBuf::from(p),
        None => match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            Some(h) => Path::new(&h).join(".alder").join("trusted_keys.toml"),
            None => return Ok(TrustStore::default()),
        },
    };
    match std::fs::read_to_string(&path) {
        Ok(t) => toml::from_str(&t).map_err(|e| {
            format!(
                "trust store '{}' is not valid: {}. Fix the file.",
                path.display(),
                e.message()
            )
        }),
        Err(_) => Ok(TrustStore::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plugin() -> Plugin {
        crate::load_dir(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/plugins/example-spec"
        )))
    }

    #[test]
    fn sign_verify_and_trust_levels() {
        let (sk, pk) = keygen();
        let mut pl = plugin();
        assert_eq!(trust(&pl, &TrustStore::default()), Trust::Unsigned);
        let m = pl.manifest.clone().unwrap().plugin;
        pl.signature = Some(sign(&m.id, &m.version, &pl.sha256, &sk, "Example Aerospace").unwrap());
        let none = TrustStore::default();
        assert_eq!(
            trust(&pl, &none),
            Trust::SignedUntrusted {
                signer: "Example Aerospace".into()
            }
        );
        let store = TrustStore {
            require_signed: false,
            key: vec![TrustedKey {
                name: "EA".into(),
                public_key: pk.to_uppercase(),
            }],
        };
        assert_eq!(
            trust(&pl, &store),
            Trust::SignedTrusted {
                signer: "Example Aerospace".into()
            }
        );
        // Any change to the content breaks the signature.
        pl.sha256 = "0".repeat(64);
        assert!(matches!(trust(&pl, &store), Trust::Invalid(_)));
        // A signature by another key over the same message does not verify under a swapped key.
        let (sk2, _) = keygen();
        let mut pl = plugin();
        let mut s = sign(&m.id, &m.version, &pl.sha256, &sk2, "x").unwrap();
        s.public_key = pk;
        pl.signature = Some(s);
        assert!(matches!(trust(&pl, &store), Trust::Invalid(_)));
        assert!(sign("a", "1", "h", "nothex", "x").is_err());
    }
}

//! Trust-store behaviour. Sets `ALDER_TRUSTED_KEYS`, so everything runs in one test (one process).

use alder_core::contract::Contract;
use alder_plugin::{package, runtime::compute_vn, sign};
use std::path::PathBuf;

#[test]
fn trust_policy_signatures_and_tampering() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let d = std::env::temp_dir().join(format!("alder-trust-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (sk, pk) = sign::keygen();
    let (pkg, _) =
        package::pack(&root.join("plugins/example-spec"), &d, Some((&sk, "EA"))).unwrap();
    let plugins = d.join("proj/plugins");
    let (dest, _) = package::install(&pkg, &plugins).unwrap();
    let cp = d.join("proj/plugin_light_twin.toml");
    std::fs::copy(root.join("plugin_light_twin.toml"), &cp).unwrap();
    let c = Contract::from_toml_str(&std::fs::read_to_string(&cp).unwrap()).unwrap();
    let store = d.join("trust.toml");
    std::env::set_var("ALDER_TRUSTED_KEYS", &store);

    // No store: a signed plugin with an unknown key runs, with a warning.
    let r = compute_vn(&c, &cp).unwrap();
    assert!(r
        .issues
        .iter()
        .any(|i| i.message.contains("key not trusted")));

    // Trusted key: no trust warning.
    std::fs::write(
        &store,
        format!("[[key]]\nname=\"EA\"\npublic_key=\"{pk}\"\n"),
    )
    .unwrap();
    let r = compute_vn(&c, &cp).unwrap();
    assert!(!r
        .issues
        .iter()
        .any(|i| i.message.contains("author is not verified")));

    // Policy: require signed by a trusted key. Trusted passes; an untrusted key is refused.
    std::fs::write(
        &store,
        format!("require_signed = true\n[[key]]\nname=\"EA\"\npublic_key=\"{pk}\"\n"),
    )
    .unwrap();
    assert!(compute_vn(&c, &cp).is_ok());
    std::fs::write(&store, "require_signed = true\n").unwrap();
    assert!(compute_vn(&c, &cp).unwrap_err()[0]
        .message
        .contains("trust policy"));

    // Editing any file after signing is refused, even under a lax policy.
    std::fs::write(
        &store,
        format!("[[key]]\nname=\"EA\"\npublic_key=\"{pk}\"\n"),
    )
    .unwrap();
    let f = dest.join("data/parameters.toml");
    let t = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, t.replace("default = 5.5", "default = 5.6")).unwrap();
    let e = compute_vn(&c, &cp).unwrap_err();
    assert!(e[0].message.contains("invalid signature") || e[0].message.contains("content hash"));
    std::fs::remove_dir_all(&d).ok();
}

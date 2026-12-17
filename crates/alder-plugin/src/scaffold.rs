//! `alder plugin new`: write a minimal valid plugin folder.

use std::path::Path;

/// Create `dir` with a manifest, one clause, one parameter, one check and its two golden tests.
pub fn scaffold(dir: &Path, id: &str) -> Result<(), String> {
    if dir.exists() {
        return Err(format!(
            "'{}' already exists. Choose a new folder name.",
            dir.display()
        ));
    }
    let w = |rel: &str, text: String| -> Result<(), String> {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(dir))
            .and_then(|_| std::fs::write(&p, text))
            .map_err(|e| {
                format!(
                    "cannot write '{}': {e}. Check the folder is writable.",
                    p.display()
                )
            })
    };
    w(
        "plugin.toml",
        format!(
            r#"[plugin]
id = "{id}"
name = "My requirements"
version = "0.1.0"
alder_plugin_api = "1"
requires_contract = ">=0.10"
license = "proprietary"

[provenance]
author = "My company"
source_documents = ["MY-DOC-001 rev A"]

[content]
standards = ["data/standard.toml"]
parameters = ["data/parameters.toml"]
checks = ["data/checks.toml"]
tests = ["tests/golden.toml"]
"#
        ),
    )?;
    w(
        "data/standard.toml",
        r#"[standard]
id = "MY-DOC-001"
title = "My structural criteria"
issuer = "My company"
revision = "A"

[[clause]]
id = "4.1"
title = "Limit manoeuvre load factor"
cite = "MY-DOC-001 rev A, section 4.1"
"#
        .into(),
    )?;
    w(
        "data/parameters.toml",
        r#"[[parameter]]
id = "n_pos"
unit = "1"
default = 3.8
range = [2.5, 9.0]
clause = "4.1"
cite = "MY-DOC-001 rev A, section 4.1"
"#
        .into(),
    )?;
    w(
        "data/checks.toml",
        r#"[[check]]
id = "n-pos-min"
clause = "4.1"
cite = "MY-DOC-001 rev A, section 4.1"
expr = "n_pos >= 3.8"
message = "The positive limit load factor must be at least 3.8. Raise n_pos."
"#
        .into(),
    )?;
    w(
        "tests/golden.toml",
        r#"[[test]]
check = "n-pos-min"
inputs = { n_pos = 4.4 }
expect = "pass"

[[test]]
check = "n-pos-min"
inputs = { n_pos = 3.0 }
expect = "fail"
"#
        .into(),
    )?;
    w(
        "README.md",
        "# My requirements\n\nWhat this plugin covers, and what it does not.\n".into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{load_dir, validate, Severity};

    #[test]
    fn scaffold_is_valid_and_refuses_overwrite() {
        let d = std::env::temp_dir().join(format!("alder-plugin-new-{}", std::process::id()));
        scaffold(&d, "com.mycompany.str-001").unwrap();
        let issues = validate(&load_dir(&d));
        assert!(
            issues.iter().all(|i| i.severity != Severity::Error),
            "{issues:?}"
        );
        assert!(scaffold(&d, "com.mycompany.str-001").is_err());
        std::fs::remove_dir_all(&d).ok();
    }
}

//! `GET /api/gust`: the Part 25 dynamic gust and continuous turbulence analyses of the open project
//! (25.341), the same numbers as `alder gust` and `alder turbulence`. The analyses are slow (about
//! 10 to 25 s for the flexible example), so the screen asks for them on demand with the options it
//! shows. Query: `kind=gust|turbulence|nacelle` (nacelle: the 25.341(c) and 25.371 loads of the wing
//! engines, which use both axes), `axis=vertical|lateral`, `quasi_steady`, `correlated`,
//! `discrete` (turbulence, vertical: also the discrete gust, to name the governing one),
//! `multi_axis` and `round_clock` (lateral gust).

use alder_core::contract::Severity;
use serde_json::{json, Value};
use std::path::Path;

fn flag(q: &std::collections::BTreeMap<&str, &str>, k: &str) -> bool {
    q.get(k).is_some_and(|v| matches!(*v, "1" | "true" | "on"))
}

fn first_error(issues: &[alder_core::contract::Issue]) -> String {
    issues
        .iter()
        .find(|i| i.severity == Severity::Error)
        .or(issues.first())
        .map_or_else(
            || "The analysis failed. Check the project and try again.".to_string(),
            |i| format!("{}: {} {}", i.path, i.message, i.action),
        )
}

pub fn gust(contract_path: Option<&Path>, query: &str) -> Result<Value, String> {
    let path = contract_path.ok_or(
        "No project is open. Start 'alder ui <contract.toml>' or open a project from the Welcome screen.",
    )?;
    let q: std::collections::BTreeMap<&str, &str> = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .collect();
    let kind = q.get("kind").copied().unwrap_or("gust");
    let axis = q.get("axis").copied().unwrap_or("vertical");
    if !matches!(kind, "gust" | "turbulence" | "nacelle") || !matches!(axis, "vertical" | "lateral")
    {
        return Err(
            "Unknown analysis. Choose discrete gust, continuous turbulence (vertical or lateral) or nacelle loads."
                .into(),
        );
    }
    let quasi = flag(&q, "quasi_steady");
    let c = super::spanwise_api::read_contract(path)?;
    if let Some(e) = alder_core::contract::validate(&c)
        .iter()
        .find(|i| i.severity == Severity::Error)
    {
        return Err(format!(
            "The project has errors, so the analysis cannot run: {}: {} {}",
            e.path, e.message, e.action
        ));
    }
    if !c.aircraft.cert_basis.is_part25() {
        return Err(format!(
            "25.341 applies to cert_basis = \"far25\" or \"cs25\" and this project is not. Set it on the Project screen{}.",
            match kind {
                "gust" => " (discrete gust)",
                "turbulence" => " (continuous turbulence)",
                _ => " (nacelle loads)",
            }
        ));
    }
    let json_text = if kind == "nacelle" {
        let r = alder_core::gustlat::compute_nacelle(&c, !quasi).map_err(|i| first_error(&i))?;
        alder_core::gustlat::to_json(&r)
    } else if axis == "lateral" {
        let r = if kind == "turbulence" {
            alder_core::gustlat::compute_turbulence(&c, !quasi)
        } else if flag(&q, "round_clock") {
            alder_core::gustlat::compute_round_clock(&c, !quasi)
        } else if flag(&q, "multi_axis") {
            alder_core::gustlat::compute_multi_axis(&c, !quasi)
        } else if quasi {
            alder_core::gustlat::compute_quasi_steady(&c)
        } else {
            alder_core::gustlat::compute(&c)
        }
        .map_err(|i| first_error(&i))?;
        alder_core::gustlat::to_json(&r)
    } else if kind == "turbulence" {
        let r = alder_core::turbulence::compute(&c, flag(&q, "discrete"), !quasi)
            .map_err(|i| first_error(&i))?;
        alder_core::turbulence::to_json(&r)
    } else {
        let r = if quasi {
            alder_core::gust25::compute_quasi_steady(&c)
        } else {
            alder_core::gust25::compute(&c)
        }
        .map_err(|i| first_error(&i))?;
        alder_core::gust25::to_json(&r)
    };
    let mut v: Value = serde_json::from_str(&json_text).map_err(|e| {
        format!("The analysis result could not be read ({e}). Report this as a bug.")
    })?;
    if kind == "nacelle" {
        // the engines that move on `mount_modes`, so the screen can name each station's mounting
        v["flexible_mounts"] = json!(alder_core::gustnacelle::wing_engines(&c)
            .iter()
            .filter(|e| !e.mount_modes.is_empty())
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>());
    }
    v["kind"] = json!(kind);
    v["axis"] = json!(axis);
    v["project"] = json!(path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default());
    v["options"] = json!({
        "quasi_steady": quasi, "correlated": flag(&q, "correlated"), "discrete": flag(&q, "discrete"),
        "multi_axis": flag(&q, "multi_axis"), "round_clock": flag(&q, "round_clock"),
    });
    Ok(v)
}

//! The limit load factors of a `cert_basis = "none"` project, chosen on the Load cases screen and
//! sent as a query string by every screen that needs them: the user's own (`n_pos`, `n_neg`,
//! `n_vd_neg`, `ude_vc`, `ude_vd`) or MIL-A-8861B(AS) Table I (`mil_class`, `mil_basic_kg`).
//! Nothing is chosen for the user. The V-n comes from the same alder-core calls as `alder vn`.

use alder_core::contract::{Contract, Issue};
use alder_core::milspec::{self, MilClass};
use alder_core::vn::VnResult;
use alder_core::vn_user::{self, UserLimits};
use serde_json::{json, Map, Value};

/// A choice of limits.
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    /// The user's values, or the Table I values at the basic weight.
    pub limits: UserLimits,
    /// Class and basic flight design gross weight (MTOW if `None`) when Table I was chosen.
    pub mil: Option<(MilClass, Option<f64>)>,
}

impl Choice {
    /// The V-n of `c` under these limits, as `alder vn` computes it.
    pub fn vn(&self, c: &Contract) -> Result<VnResult, Vec<Issue>> {
        match self.mil {
            Some((class, basic_kg)) => milspec::vn(c, class, &self.limits, basic_kg),
            None => vn_user::compute(c, &self.limits),
        }
    }

    /// What the screens and the report say about these limits.
    pub fn used(&self, c: &Contract) -> alder_report::LimitsUsed {
        alder_report::limits_used(c, &self.limits, self.mil)
    }

    /// "mil" or "own".
    pub fn source(&self) -> &'static str {
        if self.mil.is_some() {
            "mil"
        } else {
            "own"
        }
    }
}

/// The range check of the `alder vn` flag, worded for a field: "Must be from 0 to 100, got 1e9".
pub(crate) fn range(flag: &str, value: &str) -> Result<(), String> {
    alder_core::input::flag(flag, value).map_err(|e| {
        let rest = e.strip_prefix(flag).unwrap_or(&e);
        let rest = rest.trim_start_matches([':', ' ']);
        let mut c = rest.chars();
        c.next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default()
    })
}

/// `Ok(None)`: nothing chosen. `Err`: a map of field name to the problem and the fix.
pub fn parse(query: &str) -> Result<Option<Choice>, Map<String, Value>> {
    let m: std::collections::BTreeMap<&str, &str> = query
        .trim_start_matches('?')
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k, v.trim()))
        .collect();
    let mut errs = Map::new();
    if let Some(class) = m.get("mil_class") {
        let class = MilClass::parse(class);
        if class.is_none() {
            errs.insert("mil_class".into(), json!("Choose an airplane class."));
        }
        let basic_kg = match m.get("mil_basic_kg").filter(|v| !v.is_empty()) {
            None => None,
            Some(v) => match v.parse::<f64>() {
                Ok(x) if x.is_finite() && x > 0.0 => {
                    if let Err(why) = range("--mil-basic-kg", v) {
                        errs.insert("mil_basic_kg".into(), json!(why));
                    }
                    Some(x)
                }
                _ => {
                    errs.insert(
                        "mil_basic_kg".into(),
                        json!("Enter a positive number of kilograms, or leave it blank for MTOW."),
                    );
                    None
                }
            },
        };
        return match class {
            Some(c) if errs.is_empty() => Ok(Some(Choice {
                limits: milspec::limits(c),
                mil: Some((c, basic_kg)),
            })),
            _ => Err(errs),
        };
    }
    if !m.contains_key("n_pos") && !m.contains_key("n_neg") {
        return Ok(None);
    }
    let mut num = |k: &str, required: bool| -> Option<f64> {
        match m.get(k).filter(|v| !v.is_empty()) {
            None => {
                if required {
                    errs.insert(k.into(), json!("Enter a number."));
                }
                None
            }
            Some(v) => match v.parse::<f64>() {
                Ok(x) if x.is_finite() => {
                    if let Err(why) = range(&format!("--{}", k.replace('_', "-")), v) {
                        errs.insert(k.into(), json!(why));
                    }
                    Some(x)
                }
                _ => {
                    errs.insert(k.into(), json!("Enter a number, for example 3.8."));
                    None
                }
            },
        }
    };
    let n_pos = num("n_pos", true);
    let n_neg = num("n_neg", true);
    let n_vd_neg = num("n_vd_neg", false);
    let ude_vc_fps = num("ude_vc", false);
    let ude_vd_fps = num("ude_vd", false);
    if n_pos.is_some_and(|p| p <= 1.0) {
        errs.insert("n_pos".into(), json!("Must exceed 1, for example 3.8."));
    }
    if n_neg.is_some_and(|n| n >= 0.0) {
        errs.insert("n_neg".into(), json!("Must be negative, for example -1.5."));
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    Ok(Some(Choice {
        limits: UserLimits {
            n_pos: n_pos.unwrap_or(0.0),
            n_neg: n_neg.unwrap_or(0.0),
            n_vd_neg: n_vd_neg.unwrap_or(0.0),
            ude_vc_fps,
            ude_vd_fps,
            ude_vg_fps: None,
        },
        mil: None,
    }))
}

/// [`parse`] for the screens that show one message rather than a form.
pub fn parse_or_message(query: &str) -> Result<Option<Choice>, String> {
    parse(query).map_err(|errs| {
        let list: Vec<String> = errs
            .iter()
            .map(|(k, v)| format!("Limit '{k}': {}", v.as_str().unwrap_or_default()))
            .collect();
        format!("{} Correct it on the Load cases screen.", list.join(" "))
    })
}

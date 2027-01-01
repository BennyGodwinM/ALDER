//! Certification basis: which rule family applies, and EASA CS citations.
//!
//! The calculations are written against 14 CFR Parts 23 and 25. EASA's CS-25 and CS-23 carry the
//! same paragraph numbers, so a CS basis runs the same method with the CS differences applied in
//! each module, and every citation in the result is then rewritten to the CS paragraph.
//!
//! - **CS-25**: compared with CS-25 Amendment 28.
//! - **CS-23 Amendment 4 and earlier** (prescriptive): compared with CS-23 Amendment 4.
//! - **CS-23 Amendment 5 and later** (performance based, CS 23.2000 onwards): the loads are computed
//!   by the AMC2 route of AMC & GM Issue 5, which accepts the CS-23 Amendment 4 paragraphs as means
//!   of compliance. AMC1 (ASTM F3116 and related standards) is not built in.

use crate::contract::{CertBasis, Contract, Issue, PropulsorKind, Severity};

/// MTOW limit of CS-23 normal, utility and aerobatic aeroplanes (CS 23.1(a)(1), Amendment 4).
pub const CS23_NORMAL_MAX_KG: f64 = 5670.0;
/// MTOW limit of CS-23 commuter aeroplanes (CS 23.1(a)(2), Amendment 4) and of the AMC2 route.
pub const CS23_COMMUTER_MAX_KG: f64 = 8618.0;

const CS25_AMENDMENT: u32 = 28;

impl CertBasis {
    /// 14 CFR Part 23 or CS-23.
    pub fn is_part23(self) -> bool {
        matches!(self, CertBasis::Far23 | CertBasis::Cs23)
    }

    /// 14 CFR Part 25 or CS-25.
    pub fn is_part25(self) -> bool {
        matches!(self, CertBasis::Far25 | CertBasis::Cs25)
    }

    /// An EASA certification specification (CS-23 or CS-25).
    pub fn is_easa(self) -> bool {
        matches!(self, CertBasis::Cs23 | CertBasis::Cs25)
    }
}

/// How a CS-23 amendment states its structural loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cs23Route {
    /// Amendment 4 or earlier: the numbered paragraphs are the requirement.
    Prescriptive {
        /// Amendment number, 0 for the initial issue.
        amendment: u32,
    },
    /// Amendment 5 or later: CS 23.2200-23.2270, computed through AMC2 (CS-23 Amendment 4).
    PerformanceBased {
        /// Amendment number.
        amendment: u32,
    },
}

/// The number after "Amdt"/"Amendment" (or a bare number) in an amendment text.
fn amendment_number(text: &str) -> Option<u32> {
    let t = text.to_ascii_lowercase();
    if t.contains("initial") {
        return Some(0);
    }
    let t = t.replace("cs-23", " ").replace("cs-25", " ");
    let t = t.replace("cs 23", " ").replace("cs 25", " ");
    let t = t.replace("cs23", " ").replace("cs25", " ");
    let from = ["amendment", "amdt", "amd"]
        .iter()
        .find_map(|k| t.find(k).map(|i| i + k.len()))
        .unwrap_or(0);
    let rest = t[from..].trim_start_matches(|c: char| !c.is_ascii_digit());
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    // "23-64" is a 14 CFR amendment, not a CS one.
    if rest[digits.len()..].starts_with('-') {
        return None;
    }
    digits.parse().ok()
}

/// Which CS-23 route an amendment text means; `None` if it is not a CS-23 amendment.
pub fn cs23_route(amendment: &str) -> Option<Cs23Route> {
    match amendment_number(amendment)? {
        n @ 0..=4 => Some(Cs23Route::Prescriptive { amendment: n }),
        n @ 5..=9 => Some(Cs23Route::PerformanceBased { amendment: n }),
        _ => None,
    }
}

/// Section numbers ALDER's texts cite. A bare number is only treated as a paragraph reference if
/// it is one of these, so that computed values such as "23.456 m/s" are left alone.
const SECTIONS: &[&str] = &[
    "23.1", "23.3", "23.301", "23.302", "23.303", "23.305", "23.307", "23.321", "23.331", "23.333",
    "23.335", "23.337", "23.341", "23.343", "23.345", "23.347", "23.349", "23.351", "23.361",
    "23.363", "23.365", "23.367", "23.369", "23.371", "23.373", "23.391", "23.393", "23.395",
    "23.397", "23.399", "23.405", "23.407", "23.409", "23.415", "23.421", "23.423", "23.425",
    "23.427", "23.441", "23.443", "23.445", "23.455", "23.459", "23.471", "23.473", "23.477",
    "23.479", "23.481", "23.483", "23.485", "23.493", "23.497", "23.499", "23.505", "23.507",
    "23.509", "23.511", "23.521", "23.523", "23.525", "23.527", "23.529", "23.531", "23.533",
    "23.535", "23.537", "23.561", "23.571", "23.572", "23.573", "23.629", "23.723", "25.301",
    "25.302", "25.303", "25.305", "25.321", "25.331", "25.333", "25.335", "25.337", "25.341",
    "25.343", "25.345", "25.349", "25.351", "25.353", "25.361", "25.362", "25.363", "25.365",
    "25.367", "25.371", "25.373", "25.391", "25.393", "25.395", "25.397", "25.399", "25.405",
    "25.407", "25.409", "25.415", "25.421", "25.425", "25.427", "25.445", "25.457", "25.459",
    "25.473", "25.471", "25.477", "25.479", "25.481", "25.483", "25.485", "25.487", "25.489",
    "25.491", "25.493", "25.495", "25.497", "25.499", "25.503", "25.507", "25.509", "25.511",
    "25.519", "25.561", "25.562", "25.563", "25.571", "25.629", "25.723", "25.1527",
];

/// Fixed wording replaced before the paragraph numbers are prefixed. FAA advisory circular
/// paragraphs become the EASA AMC ones.
const PHRASES: &[(&str, &str)] = &[
    (
        "14 CFR Part 23 through Amdt 23-48 (14 CFR edition of 1 Jan 2017)",
        "CS-23",
    ),
    (" (14 CFR edition of 1 Jan 2017)", ""),
    // Records of which pages of the US rule were read stay about the US rule.
    (
        "14 CFR Part 23, 1 Jan 2017 edition (govinfo PDF, Amdt 23-48 text)",
        "US rule, 1 Jan 2017 edition (govinfo PDF)",
    ),
    (
        "14 CFR Part 25, 1 Jan 2017 edition (govinfo PDF)",
        "US rule, 1 Jan 2017 edition (govinfo PDF)",
    ),
    ("14 CFR (2017) ", "US rule (1 Jan 2017 edition) "),
    (
        "14 CFR 25.302 as added by 89 FR",
        "US rule section added by 89 FR",
    ),
    // Statements of which printed pages a formula was transcribed from stay about the US rule.
    (
        " of the 1 Jan 2017 edition",
        " of the US rule (1 Jan 2017 edition)",
    ),
    (
        "the 1 Jan 2017 printed pages",
        "the printed pages of the US rule (1 Jan 2017 edition)",
    ),
    (
        "from Federal Register 89 FR",
        "from the US rule, Federal Register 89 FR",
    ),
    (" (Amdt 23-48 text)", ""),
    ("AC 25.341-1 (12/12/14) para ", "AC 25.341-1 para "),
    ("AC 25.341-1 (12/12/14) ", "AC 25.341-1 para "),
    ("AC 25.341-1 para 6.2.3", "AMC 25.341 para 5.b(3)"),
    ("AC 25.341-1 para 6.2.4.2", "AMC 25.341 para 5.b(4)"),
    ("AC 25.341-1 para 6.3.2.3", "AMC 25.341 para 5.c(2)"),
    ("AC 25.341-1 para 7.3", "AMC 25.341 para 6.c"),
    ("AC 25.341-1 para 7.4.2", "AMC 25.341 para 6.d"),
    ("AC 25.341-1 para 7.4.3", "AMC 25.341 para 6.d"),
    ("AC 25.341-1 6.3.2.3", "AMC 25.341 para 5.c(2)"),
    ("AC 25.341-1 6.2.4.2", "AMC 25.341 para 5.b(4)"),
    ("AC 25.341-1 6.2.3", "AMC 25.341 para 5.b(3)"),
    ("AC 25.341-1", "AMC 25.341"),
    ("14 CFR Part 23 or 25", "CS-23 or CS-25"),
    ("14 CFR 23 Appendix", "CS-23 Appendix"),
    ("14 CFR Part 23", "CS-23"),
    ("14 CFR Part 25", "CS-25"),
    ("14 CFR A23", "CS-23 A23"),
    ("14 CFR Appendix", "CS Appendix"),
    ("14 CFR 23.", "23."),
    ("14 CFR 25.", "25."),
    ("14 CFR § ", ""),
    ("14 CFR §", ""),
    ("14 CFR", "CS"),
    ("FAR Part 23", "CS-23"),
    ("FAR Part 25", "CS-25"),
    ("FAR 23", "CS-23"),
    ("FAR 25", "CS-25"),
    ("Part 23", "CS-23"),
    ("Part 25", "CS-25"),
];

/// Rewrite 14 CFR citations in a text as CS citations.
pub fn cs_text(text: &str) -> String {
    let mut s = text.to_string();
    for (from, to) in PHRASES {
        if s.contains(from) {
            s = s.replace(from, to);
        }
    }
    if s.contains("A23.") {
        s = s
            .replace("A23.", "CS-23 A23.")
            .replace("CS-23 CS-23 A23.", "CS-23 A23.")
            .replace("AMC CS-23 A23.", "AMC A23.")
            .replace("CS-23 Appendix CS-23 A23.", "CS-23 Appendix A23.");
    }
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 16);
    let mut copied = 0;
    let mut i = 0;
    while i + 3 < b.len() {
        let is_part = (b[i] == b'2') && (b[i + 1] == b'3' || b[i + 1] == b'5') && b[i + 2] == b'.';
        let start_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'.');
        if !(is_part && start_ok) {
            i += 1;
            continue;
        }
        let mut end = i + 3;
        while end < b.len() && b[end].is_ascii_digit() {
            end += 1;
        }
        let section = &s[i..end];
        let before = &s[..i];
        if SECTIONS.contains(&section) && !already_cs(before) && !is_quantity(&s[end..]) {
            // "§ 23.473" becomes "CS 23.473".
            let keep = before.trim_end_matches(['§', ' ']);
            let cut = if before[keep.len()..].contains('§') {
                keep.len()
            } else {
                i
            };
            out.push_str(&s[copied..cut]);
            if cut < i && cut > 0 {
                out.push(' ');
            }
            out.push_str("CS ");
            copied = i;
        }
        i = end;
    }
    out.push_str(&s[copied..]);
    out
}

fn already_cs(before: &str) -> bool {
    ["CS ", "AMC ", "AMC1 ", "AMC2 ", "AMC3 ", "CS-"]
        .iter()
        .any(|p| before.ends_with(p))
}

/// True if what follows a number is a unit, so it is a value and not a paragraph.
fn is_quantity(after: &str) -> bool {
    let Some(rest) = after.strip_prefix(' ') else {
        return after.starts_with('%');
    };
    let word: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphabetic() || *c == '/' || *c == '%')
        .collect();
    matches!(
        word.as_str(),
        "m" | "mm" | "kg" | "N" | "kN" | "s" | "deg" | "rad" | "%" | "kt" | "ft" | "fps" | "m/s"
    )
}

/// Data whose text carries citations. [`Cite::cite`] rewrites them as CS citations.
pub trait Cite {
    /// Rewrite every citation in `self`.
    fn cite(&mut self);
}

impl Cite for String {
    fn cite(&mut self) {
        if ["23.", "25.", "CFR", "Part 2", "FAR ", "1 Jan 2017"]
            .iter()
            .any(|k| self.contains(k))
        {
            *self = cs_text(self);
        }
    }
}

impl<T: Cite> Cite for Vec<T> {
    fn cite(&mut self) {
        self.iter_mut().for_each(Cite::cite);
    }
}

impl<T: Cite> Cite for Option<T> {
    fn cite(&mut self) {
        if let Some(x) = self {
            x.cite();
        }
    }
}

impl Cite for Issue {
    fn cite(&mut self) {
        self.message.cite();
        self.action.cite();
    }
}

/// Implement [`Cite`] for a struct by naming the fields that can carry citations.
#[macro_export]
macro_rules! cite_fields {
    ($($t:ty { $($f:ident),* $(,)? })*) => {
        $(impl $crate::basis::Cite for $t {
            fn cite(&mut self) {
                $($crate::basis::Cite::cite(&mut self.$f);)*
            }
        })*
    };
}

/// A module result that carries its own assumptions and issues.
pub trait Result_: Cite + std::fmt::Debug {
    /// The assumption list and the issue list.
    fn notes(&mut self) -> (&mut Vec<String>, &mut Vec<Issue>);
}

/// Implement [`Result_`] for results with `assumptions` and `issues` fields.
#[macro_export]
macro_rules! cs_result {
    ($($t:ty),*) => {
        $(impl $crate::basis::Result_ for $t {
            fn notes(
                &mut self,
            ) -> (&mut Vec<String>, &mut Vec<$crate::contract::Issue>) {
                (&mut self.assumptions, &mut self.issues)
            }
        })*
    };
}

fn warning(path: &str, message: impl Into<String>, action: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.to_string(),
        message: message.into(),
        action: action.into(),
    }
}

/// Apply the certification basis of `c` to a module's result: for a CS basis, rewrite the
/// citations and add the notes and warnings that belong to that basis.
pub fn finish<T: Result_>(
    c: &Contract,
    result: std::result::Result<T, Vec<Issue>>,
) -> std::result::Result<T, Vec<Issue>> {
    if !c.aircraft.cert_basis.is_easa() {
        return result;
    }
    match result {
        Err(mut issues) => {
            issues.cite();
            Err(issues)
        }
        Ok(mut r) => {
            r.cite();
            let cited = cs23_sections(&format!("{r:?}"));
            let (assumptions, issues) = r.notes();
            for note in notes(c, &cited) {
                if !assumptions.contains(&note) {
                    assumptions.push(note);
                }
            }
            for w in warnings(c) {
                if !issues.contains(&w) {
                    issues.push(w);
                }
            }
            Ok(r)
        }
    }
}

/// Apply the certification basis to a part of a result that has no notes of its own.
pub fn finish_part<T: Cite>(
    c: &Contract,
    result: std::result::Result<T, Vec<Issue>>,
) -> std::result::Result<T, Vec<Issue>> {
    if !c.aircraft.cert_basis.is_easa() {
        return result;
    }
    match result {
        Ok(mut r) => {
            r.cite();
            Ok(r)
        }
        Err(mut issues) => {
            issues.cite();
            Err(issues)
        }
    }
}

/// CS 23 paragraphs named in `text`.
fn cs23_sections(text: &str) -> Vec<&'static str> {
    let mut found = Vec::new();
    for (i, _) in text.match_indices("CS 23.") {
        let rest = &text[i + 3..];
        let end = 3 + rest[3..]
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len() - 3);
        if let Some(s) = SECTIONS.iter().find(|s| **s == &rest[..end]) {
            if !found.contains(s) {
                found.push(*s);
            }
        }
    }
    found.sort_unstable();
    found
}

/// The CS 23.22xx paragraph whose AMC2 (AMC & GM to CS-23 Issue 5) lists a CS-23 Amendment 4
/// paragraph.
pub fn amc2_paragraph(section: &str) -> Option<&'static str> {
    Some(match section {
        "23.321" => "23.2200 and 23.2210",
        "23.333" => "23.2200 and 23.2215",
        "23.335" | "23.337" | "23.341" => "23.2200",
        "23.301" => "23.2210 and 23.2230",
        "23.343" | "23.345" | "23.471" | "23.473" | "23.507" | "23.509" | "23.511" => "23.2210",
        "23.331" | "23.347" | "23.349" | "23.351" | "23.367" => "23.2215",
        "23.477" | "23.479" | "23.481" | "23.483" | "23.485" | "23.493" | "23.505" => "23.2220",
        "23.302" | "23.361" | "23.363" | "23.365" | "23.369" | "23.371" | "23.373" | "23.391"
        | "23.393" | "23.395" | "23.397" | "23.399" | "23.405" | "23.407" | "23.409" | "23.415"
        | "23.421" | "23.423" | "23.425" | "23.427" | "23.441" | "23.443" | "23.445" | "23.455"
        | "23.459" | "23.497" | "23.499" => "23.2225",
        "23.521" | "23.523" | "23.525" | "23.527" | "23.537" => "23.2210",
        "23.529" | "23.531" => "23.2220",
        "23.533" | "23.535" => "23.2225",
        "23.571" | "23.572" | "23.573" => "23.2240",
        "23.303" => "23.2230",
        "23.723" => "23.2235",
        "23.561" => "23.2270",
        _ => return None,
    })
}

/// Standing assumptions of a CS basis.
fn notes(c: &Contract, cs23_cited: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let amendment = c.aircraft.cert_amendment.as_deref().unwrap_or("");
    match c.aircraft.cert_basis {
        CertBasis::Cs25 => out.push(format!(
            "Certification basis CS-25: the same method as for the US rule, with the CS-25 \
             Amendment {CS25_AMENDMENT} differences applied; paragraph numbers are CS-25 ones."
        )),
        CertBasis::Cs23 => match cs23_route(amendment) {
            Some(Cs23Route::PerformanceBased { amendment }) => {
                let listed: Vec<String> = cs23_cited
                    .iter()
                    .filter_map(|s| amc2_paragraph(s).map(|p| format!("CS {s} (under CS {p})")))
                    .collect();
                out.push(format!(
                    "Certification basis CS-23 Amendment {amendment} (performance based): loads \
                     by the AMC2 route of AMC & GM Issue 5, which accepts CS-23 Amendment 4 \
                     paragraphs as means of compliance. AMC1 (ASTM F3116 and related standards) \
                     is not built in; a company plugin can add it."
                ));
                if !listed.is_empty() {
                    out.push(format!(
                        "CS-23 Amendment 4 paragraphs cited here and the CS 23.2xxx paragraph \
                         whose AMC2 lists them: {}.",
                        listed.join(", ")
                    ));
                }
            }
            _ => out.push(
                "Certification basis CS-23 (prescriptive): the same method as for the US rule, \
                 with the CS-23 Amendment 4 differences applied; paragraph numbers are CS-23 \
                 ones."
                    .to_string(),
            ),
        },
        _ => {}
    }
    out
}

/// A warning that only a CS-25 project gets.
pub(crate) fn cs25_warning(c: &Contract, path: &str, message: &str, action: &str) -> Option<Issue> {
    (c.aircraft.cert_basis == CertBasis::Cs25).then(|| warning(path, message, action))
}

/// A warning for a CS project: `conditions` were written from the FAA rule only.
pub(crate) fn cs_not_compared(c: &Contract, path: &str, conditions: &str) -> Option<Issue> {
    c.aircraft.cert_basis.is_easa().then(|| {
        warning(
            path,
            format!(
                "{conditions} were written from the FAA rule text; the EASA text was not compared"
            ),
            "Check the CS paragraph and its AMC.",
        )
    })
}

/// A warning that only a CS-23 project gets.
pub(crate) fn cs23_warning(c: &Contract, path: &str, message: &str, action: &str) -> Option<Issue> {
    (c.aircraft.cert_basis == CertBasis::Cs23).then(|| warning(path, message, action))
}

/// Warnings that belong to a CS basis whatever is being computed.
fn warnings(c: &Contract) -> Vec<Issue> {
    let mut out = Vec::new();
    let amendment = c.aircraft.cert_amendment.as_deref().unwrap_or("");
    let mtow = c.aircraft.mtow_kg;
    match c.aircraft.cert_basis {
        CertBasis::Cs25 => {
            if amendment_number(amendment) != Some(CS25_AMENDMENT) {
                out.push(warning(
                    "aircraft.cert_amendment",
                    format!(
                        "ALDER compared CS-25 Amendment {CS25_AMENDMENT}; \"{amendment}\" may \
                         differ"
                    ),
                    "Check the differences of your amendment.",
                ));
            }
            out.push(warning(
                "aircraft.cert_basis",
                "CS 25.302 and Appendix K (safety factors for system failures) are not applied to \
                 these loads; `alder residual` applies them to the failure loads you give",
                "Assess flight control, load alleviation and similar systems separately.",
            ));
        }
        CertBasis::Cs23 => {
            let route = cs23_route(amendment);
            if let Some(Cs23Route::Prescriptive { amendment }) = route {
                if amendment < 4 {
                    out.push(warning(
                        "aircraft.cert_amendment",
                        format!("ALDER compared CS-23 Amendment 4, not Amendment {amendment}"),
                        "Check the differences of your amendment.",
                    ));
                }
            }
            let commuter = c.aircraft.category == crate::contract::Category::Commuter;
            let (limit, what) = if commuter {
                (CS23_COMMUTER_MAX_KG, "commuter")
            } else {
                (CS23_NORMAL_MAX_KG, "normal, utility and aerobatic")
            };
            if matches!(route, Some(Cs23Route::Prescriptive { .. })) {
                if mtow > limit {
                    out.push(warning(
                        "aircraft.mtow_kg",
                        format!(
                            "{mtow:.0} kg is above the {limit:.0} kg CS 23.1 limit for {what} \
                             aeroplanes"
                        ),
                        "Check that CS-23 applies.",
                    ));
                }
                let props = c
                    .propulsion
                    .iter()
                    .filter(|p| p.kind.drives_propeller())
                    .count();
                let others = c
                    .propulsion
                    .iter()
                    .any(|p| p.kind == PropulsorKind::Turbofan);
                if commuter && (props != 2 || others) {
                    out.push(warning(
                        "aircraft.category",
                        "CS-23 commuter category is for propeller-driven twin-engined aeroplanes \
                         (CS 23.1(a)(2))",
                        "Check the category and the propulsors.",
                    ));
                }
            }
            if matches!(route, Some(Cs23Route::PerformanceBased { .. })) {
                out.push(warning(
                    "aircraft.cert_amendment",
                    "CS-23 Amendment 5 and later is performance based: these loads follow the AMC2 \
                     route (CS-23 Amendment 4 paragraphs); AMC1 (ASTM F3116) is not built in",
                    "Agree the means of compliance with EASA, or add ASTM loads with a plugin.",
                ));
            }
            if matches!(route, Some(Cs23Route::PerformanceBased { .. }))
                && mtow > CS23_COMMUTER_MAX_KG
            {
                out.push(warning(
                    "aircraft.mtow_kg",
                    format!(
                        "{mtow:.0} kg is above the {CS23_COMMUTER_MAX_KG:.0} kg limit of the AMC2 \
                         route (it applies to at most 19 passenger seats and that mass)"
                    ),
                    "Use AMC1 (ASTM standards) through a plugin, or another basis.",
                ));
            }
        }
        _ => {}
    }
    out
}

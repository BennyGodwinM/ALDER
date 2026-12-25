//! Record of which regulation clauses ALDER's equations were checked against a printed source page.
//!
//! A clause listed here was read from a rendered image of the printed page (not from OCR or eCFR
//! text, which drop equations and figures) by an ALDER development session, on the date given.
//! Anything not listed has no recorded check, and reports say so. This is a check of the
//! transcription of the equation, not an independent validation of the results.

/// One recorded page check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verification {
    /// Source document and edition.
    pub document: &'static str,
    /// Where in that document (printed pages, or PDF pages where the printed number was not recorded).
    pub pages: &'static str,
    /// Date of the check (ISO 8601).
    pub checked: &'static str,
}

impl Verification {
    /// One-line text for a report: document, pages, date and method.
    pub fn describe(&self) -> String {
        format!(
            "{}, {}; checked against the rendered printed page on {} by an ALDER development session",
            self.document, self.pages, self.checked
        )
    }
}

const CFR23: &str = "14 CFR Part 23, 1 Jan 2017 edition (govinfo PDF, Amdt 23-48 text)";
const CFR25: &str = "14 CFR Part 25, 1 Jan 2017 edition (govinfo PDF)";
const DATE: &str = "2026-12-13";
const CS23: &str = "EASA CS-23 Amendment 4";
const CS25: &str = "EASA CS-25 Amendment 28";
const CS_DATE: &str = "2026-12-22";
/// The CS pages of the flap, zero wing fuel, Appendix A and special-configuration paragraphs.
const CS_DATE_DEVICES: &str = "2026-12-25";
const FR302: &str =
    "14 CFR 25.302 as added by 89 FR 68732 (Federal Register, 27 Aug 2024, govinfo PDF)";
/// Pages read again for the gust altitudes and the ground loads.
const DATE_GROUND: &str = "2026-12-22";
/// Date of the control surface and Appendix A checks (issue 198).
const DATE_CONTROLS: &str = "2026-12-22";

/// Water load pages (`water.rs`).
const WATER_DATE: &str = "2026-12-22";

/// The water load sections and their appendix figures.
fn water_pages(section: &str) -> Option<(&'static str, &'static str)> {
    Some(match section {
        "23.521" | "23.523" => (CFR23, "PDF p. 58 (printed 234)"),
        "23.525" => (CFR23, "PDF pp. 58-59 (printed 234-235)"),
        "23.527" => (
            CFR23,
            "PDF p. 59 (printed 235) and Appendix I figure 2, PDF p. 191 (printed 367)",
        ),
        "23.529" => (CFR23, "PDF pp. 59-60 (printed 235-236)"),
        "23.531" => (CFR23, "PDF p. 60 (printed 236)"),
        "23.533" => (
            CFR23,
            "PDF pp. 60-61 (printed 236-237) and Appendix I, PDF pp. 190-191 (printed 366-367)",
        ),
        "23.535" => (CFR23, "PDF pp. 61-62 (printed 237-238)"),
        "23.537" => (CFR23, "PDF p. 62 (printed 238)"),
        "25.521" | "25.523" => (CFR25, "PDF pp. 61-62 (printed 444-445)"),
        "25.525" => (CFR25, "PDF p. 62 (printed 445)"),
        "25.527" => (
            CFR25,
            "PDF p. 62 (printed 445) and Appendix B figure 2, PDF p. 188 (printed 571)",
        ),
        "25.529" => (CFR25, "PDF pp. 62-63 (printed 445-446)"),
        "25.531" => (CFR25, "PDF p. 63 (printed 446)"),
        "25.533" => (
            CFR25,
            "PDF pp. 63-64 (printed 446-447) and Appendix B, PDF pp. 187-189 (printed 570-572)",
        ),
        "25.535" => (CFR25, "PDF pp. 64-65 (printed 447-448)"),
        "25.537" => (CFR25, "PDF p. 65 (printed 448)"),
        _ => return None,
    })
}

/// Section number such as `23.337` from a clause string like `23.337(a)`, `14 CFR 25.333(b), 25.335(c)`.
fn first_section(clause: &str) -> Option<&str> {
    let b = clause.as_bytes();
    for i in 0..b.len().saturating_sub(5) {
        let ok = b[i].is_ascii_digit()
            && b[i + 1].is_ascii_digit()
            && b[i + 2] == b'.'
            && b[i + 3..i + 6].iter().all(|c| c.is_ascii_digit())
            && (i == 0 || !b[i - 1].is_ascii_digit());
        if ok {
            return Some(&clause[i..i + 6]);
        }
    }
    None
}

/// The recorded check of a CS paragraph.
fn lookup_cs(section: &str) -> Option<Verification> {
    let (document, pages) = match section {
        "23.301" | "23.302" | "23.303" => (CS23, "PDF p. 30"),
        "23.321" | "23.331" => (CS23, "PDF pp. 30-31"),
        "23.333" => (CS23, "PDF pp. 31-32"),
        "23.335" => (CS23, "PDF pp. 32-33"),
        "23.337" => (CS23, "PDF p. 33"),
        "23.341" => (CS23, "PDF pp. 33-34"),
        "23.343" | "23.345" => (CS23, "PDF p. 34"),
        "23.347" | "23.349" | "23.351" => (CS23, "PDF pp. 34-35"),
        "23.361" | "23.363" => (CS23, "PDF pp. 35-36"),
        "23.365" => (CS23, "PDF p. 36"),
        "23.371" => (CS23, "PDF pp. 36-37"),
        "23.373" => (CS23, "PDF p. 37"),
        "23.391" | "23.393" | "23.395" => (CS23, "PDF p. 37"),
        "23.397" => (CS23, "PDF pp. 37-38"),
        "23.399" | "23.405" | "23.407" | "23.409" => (CS23, "PDF p. 38"),
        "23.415" => (CS23, "PDF pp. 38-39"),
        "23.421" | "23.423" => (CS23, "PDF pp. 39-40"),
        "23.425" => (CS23, "PDF p. 40"),
        "23.427" => (CS23, "PDF pp. 40-41"),
        "23.441" => (CS23, "PDF p. 41"),
        "23.443" => (CS23, "PDF pp. 41-42"),
        "23.445" | "23.455" | "23.459" => (CS23, "PDF p. 42"),
        "23.471" | "23.473" | "23.477" => (CS23, "PDF pp. 42-43"),
        "23.479" | "23.481" | "23.483" | "23.485" | "23.493" | "23.497" => (CS23, "PDF pp. 43-44"),
        "23.499" => (CS23, "PDF p. 45"),
        "23.561" => (CS23, "PDF pp. 50-51"),
        "25.321" => (CS25, "p. 195"),
        "25.331" => (CS25, "pp. 196-198"),
        "25.333" => (CS25, "p. 199"),
        "25.335" => (CS25, "pp. 200-202"),
        "25.337" => (CS25, "p. 205"),
        "25.341" => (CS25, "pp. 206-209"),
        "25.343" => (CS25, "pp. 226-227"),
        "25.345" => (CS25, "pp. 227-228"),
        "25.349" => (CS25, "pp. 228-229"),
        "25.351" => (CS25, "pp. 229-230"),
        "25.353" => (CS25, "pp. 230-233"),
        "25.361" => (CS25, "pp. 234-235"),
        "25.362" => (CS25, "pp. 235-239"),
        "25.363" => (CS25, "p. 239"),
        "25.365" => (CS25, "pp. 239-240"),
        "25.371" | "25.373" => (CS25, "p. 241"),
        "25.391" | "25.393" | "25.395" => (CS25, "pp. 242-243"),
        "25.397" => (CS25, "p. 243"),
        "25.399" => (CS25, "p. 244"),
        "25.405" | "25.407" | "25.409" => (CS25, "pp. 244-245"),
        "25.415" => (CS25, "pp. 245-247"),
        "25.427" => (CS25, "pp. 247-248"),
        "25.445" | "25.457" => (CS25, "p. 248"),
        "25.473" => (CS25, "pp. 249-250"),
        "25.479" => (CS25, "pp. 250-251"),
        "25.481" | "25.483" => (CS25, "p. 251"),
        "25.485" => (CS25, "pp. 251-252"),
        "25.487" | "25.489" => (CS25, "p. 252"),
        "25.491" => (CS25, "pp. 252-255"),
        "25.493" => (CS25, "pp. 267-268"),
        "25.495" | "25.497" => (CS25, "p. 268"),
        "25.499" => (CS25, "pp. 268-269"),
        "25.503" | "25.507" => (CS25, "p. 269"),
        "25.509" => (CS25, "pp. 269-272"),
        "25.511" => (CS25, "pp. 272-273"),
        "25.519" => (CS25, "pp. 273-274"),
        "25.561" => (CS25, "pp. 275-276"),
        _ => return None,
    };
    let checked = match section {
        "23.302" | "23.373" | "25.343" | "25.373" | "25.457" => CS_DATE_DEVICES,
        _ => CS_DATE,
    };
    Some(Verification {
        document,
        pages,
        checked,
    })
}

/// The recorded check for the first section named in `clause`, if there is one.
pub fn lookup(clause: &str) -> Option<Verification> {
    // Plugin-declared clauses are never page-checked by ALDER, whatever section numbers their
    // citation text happens to contain.
    if clause.trim_start().starts_with("plugin ") {
        return None;
    }
    let cs = clause.contains("CS-23") || clause.starts_with("CS ");
    if cs && clause.contains("A23.11") {
        return Some(Verification {
            document: CS23,
            pages: "PDF pp. 140-149 (App A-1 to A-10)",
            checked: CS_DATE,
        });
    }
    if cs && clause.contains("A23.") {
        return Some(Verification {
            document: CS23,
            pages: "PDF pp. 140-149 (App A-1 to A-10), Figures A1 to A4 and Table 1",
            checked: CS_DATE_DEVICES,
        });
    }
    // Appendix A to Part 23 (A23.11, Figures A5-A7): the clause numbers have two digits after the dot.
    if clause.contains("A23.11") {
        return Some(Verification {
            document: CFR23,
            pages: "PDF pp. 164-174 (printed 340-350), Table 2 on printed p. 344",
            checked: DATE_CONTROLS,
        });
    }
    // Appendix A flight, load factor and engine-mount conditions (A23.1 to A23.9).
    if clause.contains("A23.") {
        return Some(Verification {
            document: CFR23,
            pages: "PDF pp. 164-174 (printed 340-350), Figures A1 to A4 and Table 1",
            checked: "2026-12-22",
        });
    }
    if let Some((document, pages)) = first_section(clause).and_then(water_pages) {
        return Some(Verification {
            document,
            pages,
            checked: WATER_DATE,
        });
    }
    let section = first_section(clause)?;
    if clause.contains(&format!("CS {section}")) || clause.contains(&format!("AMC {section}")) {
        return lookup_cs(section);
    }
    // Ground balance, handling and tie-down: Part 25 ground pages and Appendix A read again.
    let ground_pages = match section {
        "25.471" => Some("PDF p. 55 (printed 438)"),
        "25.479" | "25.481" => Some(
            "PDF pp. 55-56 (printed 438-439), Appendix A Figures 2-3 (PDF p. 183, printed 566)",
        ),
        "25.489" | "25.493" => {
            Some("PDF pp. 57-58 (printed 440-441), Appendix A Figure 6 (PDF p. 185, printed 568)")
        }
        "25.497" | "25.499" => Some("PDF pp. 58-59 (printed 441-442)"),
        "25.507" | "25.509" | "25.511" => Some("PDF pp. 59-61 (printed 442-444)"),
        "25.519" => Some("PDF p. 61 (printed 444)"),
        _ => None,
    };
    if let Some(pages) = ground_pages {
        return Some(Verification {
            document: CFR25,
            pages,
            checked: "2026-12-22",
        });
    }
    // Pitch manoeuvres, flap tail loads: pages read again for them.
    let special_pages = match section {
        "23.302" => Some((CFR23, "PDF p. 40 (printed 216)")),
        "23.341" if clause.contains("(b)") => Some((CFR23, "PDF p. 44 (printed 220)")),
        "23.347" if clause.contains("(b)") => Some((CFR23, "PDF p. 45 (printed 221)")),
        _ => None,
    };
    if let Some((document, pages)) = special_pages {
        return Some(Verification {
            document,
            pages,
            checked: "2026-12-22",
        });
    }
    let pitch_pages = match section {
        "23.423" => Some((CFR23, "PDF p. 50 (printed 226)")),
        "25.255" => Some((CFR25, "PDF p. 38 (printed 421)")),
        "25.331" => Some((CFR25, "PDF pp. 40-42 (printed 423-425)")),
        "23.441" => Some((CFR23, "PDF pp. 51-53 (printed 227-229)")),
        "23.443" | "23.445" => Some((CFR23, "PDF p. 53 (printed 229)")),
        _ => None,
    };
    if let Some((document, pages)) = pitch_pages {
        return Some(Verification {
            document,
            pages,
            checked: "2026-12-22",
        });
    }
    let checked =
        match section {
            "23.333" | "23.415" | "23.425" | "23.443" | "23.471" | "23.473" | "23.477"
            | "23.479" | "23.481" | "23.483" | "23.485" | "23.493" | "23.497" | "23.499"
            | "23.505" | "23.507" | "23.509" | "23.511" | "25.473" | "25.477" | "25.479"
            | "25.481" | "25.483" | "25.485" | "25.489" | "25.491" | "25.493" | "25.495"
            | "25.497" | "25.499" | "25.511" | "23.725" | "25.305" => DATE_GROUND,
            // Rolling, engine-failure, pitch and empennage sections read again on 2026-12-22.
            "23.331" | "23.347" | "23.349" | "23.367" | "23.427" | "23.445" | "25.337"
            | "25.349" | "25.351" | "25.367" | "25.371" | "25.427" | "25.445" => "2026-12-22",
            // Engine mount, cabin, landing and residual strength sections read again from the page images on 2026-12-22.
            "23.361" | "23.365" | "23.369" | "23.371" | "23.561" | "23.562" | "23.571"
            | "23.572" | "23.573" | "25.302" | "25.361" | "25.362" | "25.365" | "25.561"
            | "25.571" => "2026-12-22",
            // High-lift, speed-control and fuel load sections read again from the page images.
            "23.335" | "23.343" | "23.345" | "23.373" | "25.335" | "25.343" | "25.345"
            | "25.373" | "25.457" | "23.301" | "23.303" | "23.321" | "23.337" | "25.301"
            | "25.303" | "25.321" => "2026-12-22",
            _ => DATE,
        };
    let (document, pages) = match section {
        "23.333" => (CFR23, "PDF p. 42 (printed 218)"),
        "23.301" | "23.303" => (CFR23, "PDF p. 40 (printed 216)"),
        "23.321" => (CFR23, "PDF p. 41 (printed 217)"),
        "25.301" | "25.303" => (CFR25, "PDF p. 39 (printed 422)"),
        "25.321" => (CFR25, "PDF p. 40 (printed 423)"),
        "23.335" | "23.337" => (CFR23, "PDF pp. 43-44 (printed 219-220)"),
        "23.341" | "23.345" => (CFR23, "PDF pp. 44-45 (printed 220-221)"),
        "23.347" | "23.349" => (CFR23, "PDF p. 45 (printed 221)"),
        "23.361" | "23.363" | "23.365" => (CFR23, "PDF p. 46 (printed 222)"),
        "23.371" => (CFR23, "PDF p. 47 (printed 223)"),
        "23.561" => (CFR23, "PDF p. 62 (printed 238)"),
        "23.562" => (CFR23, "PDF pp. 63-64 (printed 239-240)"),
        "23.369" => (CFR23, "PDF p. 47 (printed 223)"),
        "23.571" | "23.572" | "23.573" => (CFR23, "PDF pp. 64-66 (printed 240-242)"),
        "25.571" => (CFR25, "PDF pp. 67-68 (printed 450-451)"),
        "25.302" => (FR302, "pp. 68732-68734, including Figures 1 and 2"),
        "23.391" => (CFR23, "PDF p. 47 (printed 223)"),
        "23.393" | "23.395" | "23.397" => (CFR23, "PDF p. 48 (printed 224)"),
        "23.399" | "23.405" | "23.407" | "23.409" | "23.415" => (CFR23, "PDF p. 49 (printed 225)"),
        "23.455" | "23.459" => (CFR23, "PDF pp. 53-54 (printed 229-230)"),
        "25.459" => (CFR25, "PDF p. 55 (printed 438)"),
        "25.391" => (CFR25, "PDF pp. 51-52 (printed 434-435)"),
        "25.393" | "25.395" | "25.397" | "25.399" | "25.405" => (CFR25, "PDF p. 52 (printed 435)"),
        "25.407" | "25.409" | "25.415" => (CFR25, "PDF pp. 53-54 (printed 436-437)"),
        "23.421" | "23.423" | "23.425" | "23.427" => (CFR23, "PDF pp. 50-51 (printed 226-227)"),
        "23.331" => (CFR23, "PDF p. 41 (printed 217)"),
        "23.367" => (CFR23, "PDF pp. 46-47 (printed 222-223)"),
        "25.367" => (CFR25, "PDF p. 51 (printed 434)"),
        "23.471" | "23.473" | "23.477" => (CFR23, "PDF pp. 54-55 (printed 230-231)"),
        "23.479" => (
            CFR23,
            "PDF p. 55 (printed 231), Appendix C and Appendix D (PDF pp. 175-176, printed 351-352)",
        ),
        "23.725" => (CFR23, "PDF pp. 76-77 (printed 252-253)"),
        "25.305" => (CFR25, "PDF p. 39 (printed 422)"),
        "23.481" | "23.483" | "23.485" => (
            CFR23,
            "PDF pp. 55-56 (printed 231-232), Appendix C (PDF pp. 174-175, printed 350-351)",
        ),
        "23.493" | "23.497" => (CFR23, "PDF p. 56 (printed 232)"),
        "23.499" | "23.505" | "23.507" => (CFR23, "PDF pp. 56-57 (printed 232-233)"),
        "23.509" | "23.511" => (CFR23, "PDF pp. 57-58 (printed 233-234)"),
        "25.473" | "25.477" | "25.479" | "25.481" | "25.483" | "25.485" => (
            CFR25,
            "PDF pp. 55-57 (printed 438-440), Appendix A Figures 2-5 (printed 566-567)",
        ),
        "25.493" | "25.495" => (
            CFR25,
            "PDF pp. 57-58 (printed 440-441), Appendix A Figures 6-7 (printed 568)",
        ),
        "25.487" | "25.489" | "25.491" | "25.497" | "25.499" => {
            (CFR25, "PDF pp. 57-58 (printed 440-441)")
        }
        "25.503" | "25.507" | "25.509" | "25.511" => (CFR25, "PDF pp. 59-61 (printed 442-444)"),
        "25.519" => (CFR25, "PDF p. 61 (printed 444)"),
        "25.361" | "25.362" => (CFR25, "PDF p. 49 (printed 432)"),
        "25.363" | "25.365" => (CFR25, "PDF p. 50 (printed 433)"),
        "25.371" => (CFR25, "PDF p. 51 (printed 434)"),
        "25.561" => (CFR25, "PDF p. 65 (printed 448)"),
        "25.351" => (CFR25, "PDF pp. 48-49 (printed 431-432)"),
        "25.349" => (CFR25, "PDF p. 48 (printed 431)"),
        "25.345" => (CFR25, "PDF pp. 47-48 (printed 430-431)"),
        "25.427" | "25.445" | "25.457" => (CFR25, "PDF p. 54 (printed 437)"),
        "23.343" => (CFR23, "PDF p. 44 (printed 220)"),
        "23.373" => (CFR23, "PDF p. 47 (printed 223)"),
        "25.343" => (CFR25, "PDF p. 47 (printed 430)"),
        "25.373" => (CFR25, "PDF p. 51 (printed 434)"),
        "25.341" => (CFR25, "PDF pp. 45-46 (printed 428-429)"),
        "25.333" | "25.335" | "25.337" => (CFR25, "PDF pp. 42-46"),
        _ => return None,
    };
    let controls = [
        "23.391", "23.393", "23.395", "23.397", "23.399", "23.405", "23.407", "23.409", "23.415",
        "23.455", "23.459", "25.391", "25.393", "25.395", "25.397", "25.399", "25.405", "25.407",
        "25.409", "25.415", "25.459",
    ];
    Some(Verification {
        document,
        pages,
        checked: if controls.contains(&section) {
            DATE_CONTROLS
        } else {
            checked
        },
    })
}

/// `lookup` as report text.
pub fn describe(clause: &str) -> Option<String> {
    lookup(clause).map(|v| v.describe())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_first_section() {
        assert_eq!(first_section("14 CFR 23.337(a), formulas"), Some("23.337"));
        assert_eq!(first_section("25.333(b), 25.335(c)"), Some("25.333"));
        assert_eq!(first_section("statics (definition)"), None);
    }

    #[test]
    fn cs_paragraphs_point_at_the_easa_documents() {
        let v = lookup("CS 23.337(a)").unwrap();
        assert!(v.document.contains("CS-23") && v.pages.contains("33"));
        let v = lookup("CS 25.365(d)").unwrap();
        assert!(v.document.contains("CS-25") && v.pages.contains("239"));
        assert!(lookup("CS-23 A23.11(c)")
            .unwrap()
            .document
            .contains("CS-23"));
        assert!(lookup("AMC 25.491 5.a").is_some());
    }

    #[test]
    fn lookup_reports_document_pages_and_date() {
        let v = lookup("23.425(d)").unwrap();
        assert!(
            v.document.contains("Part 23") && v.pages.contains("226") && v.checked == "2026-12-22"
        );
        assert!(describe("25.337(b)").unwrap().contains("Part 25"));
        let p = lookup("25.331(c)(2)").unwrap();
        assert!(p.pages.contains("423-425") && p.checked == "2026-12-22");
        assert!(lookup("23.509").unwrap().pages.contains("233-234"));
        assert!(lookup("23.371(a)(2)").unwrap().pages.contains("223"));
        assert!(lookup("25.519(b)(1)").unwrap().pages.contains("444"));
        assert!(lookup("25.361(a)(2)(ii)").unwrap().pages.contains("432"));
        assert!(lookup("25.362(b)(2)").unwrap().pages.contains("432"));
        assert!(lookup("25.363(a)").unwrap().pages.contains("433"));
        assert!(lookup("25.371").unwrap().pages.contains("434"));
        assert!(lookup("25.489").unwrap().pages.contains("440"));
        // 25.341(a)(2)-(6): gust shape, Uds and Fg, read from printed p. 428 (PDF p. 45); (b) on p. 429.
        let g = lookup("25.341(a)").unwrap();
        assert!(
            g.document.contains("Part 25") && g.pages.contains("428") && g.pages.contains("45")
        );
        // Factor of safety and design speeds.
        assert!(lookup("23.303").unwrap().pages.contains("216"));
        assert!(lookup("25.303").unwrap().pages.contains("422"));
        assert!(lookup("25.321(c)").unwrap().pages.contains("423"));
        assert!(lookup("23.337(c)").unwrap().pages.contains("219-220"));
        // High-lift, speed-control and reserve fuel pages.
        assert!(lookup("23.373(a)").unwrap().pages.contains("223"));
        assert!(lookup("25.373(a), 25.333(b)")
            .unwrap()
            .pages
            .contains("434"));
        assert!(lookup("25.457").unwrap().pages.contains("437"));
        assert!(lookup("23.343(c)(1)").unwrap().pages.contains("220"));
        assert!(lookup("25.343(b)(1)").unwrap().pages.contains("430"));
        assert_eq!(lookup("25.345(a)(2)").unwrap().checked, "2026-12-22");
        // Control surface and system loads: Part 23 pp. 223-225, Part 25 pp. 434-437.
        assert!(lookup("23.415(b)").unwrap().pages.contains("225"));
        assert!(lookup("23.397(b)").unwrap().pages.contains("224"));
        assert!(lookup("25.415(c)").unwrap().pages.contains("436"));
        assert!(lookup("25.397(c)").unwrap().pages.contains("435"));
        assert!(lookup("25.341(b)(2)").unwrap().pages.contains("429"));
        assert!(lookup("A23.11(c)(1), Figure A5")
            .unwrap()
            .pages
            .contains("340-350"));
        assert_eq!(lookup("23.455(a)(2)").unwrap().checked, "2026-12-22");
        assert!(lookup("O. Schrenk, NACA TM 948").is_none());
        assert!(lookup("plugin com.x.y 1.0.0 clause 4.1: tailoring of 23.337(a)").is_none());
    }
}

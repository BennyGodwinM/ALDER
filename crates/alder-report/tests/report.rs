use alder_core::contract::{Contract, SCHEMA_VERSION};
use alder_core::manifest::RunManifest;
use alder_report::*;

const CONTRACT: &str = include_str!("../../../examples/light_twin_far23.toml");
const RESULTS: &str = include_str!("../../../examples/light_twin_far23_results_SYNTHETIC.json");

fn report(with_results: bool) -> Report {
    let c = Contract::from_toml_str(CONTRACT).unwrap();
    let m = RunManifest::new(CONTRACT.as_bytes(), SCHEMA_VERSION);
    let r: LoadsResults = serde_json::from_str(RESULTS).unwrap();
    build(
        &Input {
            contract: &c,
            manifest: &m,
            results: with_results.then_some(&r),
        },
        &Options::default(),
    )
}

fn pending(r: &Report) -> usize {
    r.blocks
        .iter()
        .filter(|b| matches!(b, Block::Pending { .. }))
        .count()
}

#[test]
fn twelve_numbered_sections_and_three_appendices() {
    let r = report(false);
    let c = r.contents();
    assert_eq!(c.len(), 19);
    assert!(c[0].starts_with("1 Introduction"));
    assert!(c[1].starts_with("2 Governing equations"));
    assert!(c[2].starts_with("3 Assumptions and limitations"));
    assert!(c[9].starts_with("10 Wing box margins"));
    assert!(c[10].starts_with("11 Dynamic gust response"));
    assert!(c[11].starts_with("12 Other load analyses"));
    assert!(c[12].starts_with("13 Military specification"));
    assert!(c[15].starts_with("16 Open items"));
    assert!(c[16].starts_with("Appendix A"));
}

#[test]
fn without_results_load_sections_say_not_computed_and_invent_nothing() {
    let r = report(false);
    // load cases, V-n, components, critical cases, wing box margins, load-method equations
    assert_eq!(pending(&r), 7);
    assert_eq!(r.figures().count(), 0);
    assert!(r.cover.abstract_text.contains("not been computed"));
    // the always-present equations are only the report's own
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T2-1").unwrap();
    assert!(rows.iter().all(|row| row[4].contains("definition")));
}

#[test]
fn with_results_sections_fill_and_critical_case_is_the_maximum() {
    let r = report(true);
    // only the wing box margins and the dynamic gust stay pending: no [wing_box], no [[flexible]]
    assert_eq!(pending(&r), 2);
    assert_eq!(r.figures().count(), 4); // V-n + wing shear/bending/torque
    let res: LoadsResults = serde_json::from_str(RESULTS).unwrap();
    let max_shear = res
        .components
        .iter()
        .flat_map(|c| c.stations.iter().map(|s| s.shear_n))
        .fold(0.0f64, |a, v| if v.abs() > a.abs() { v } else { a });
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T9-1").unwrap();
    let shear = rows.iter().find(|row| row[1] == "Shear").unwrap();
    assert_eq!(shear[3], format!("{:.2}", max_shear / 1000.0));
    // ultimate = limit x 1.5 (the contract's ultimate factor)
    let lim: f64 = shear[3].parse().unwrap();
    let ult: f64 = shear[4].parse().unwrap();
    assert!((ult - 1.5 * lim).abs() < 0.011);
    assert!(
        shear[7].contains("SYNTHETIC"),
        "clause of the case is cited"
    );
}

#[test]
fn unverified_equation_is_flagged_not_hidden() {
    let r = report(true);
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T2-2").unwrap();
    let e3 = rows.iter().find(|row| row[0] == "E-S3").unwrap();
    assert!(e3[5].starts_with("NOT verified"));
    let e1 = rows.iter().find(|row| row[0] == "E-S1").unwrap();
    assert!(e1[5].starts_with("verified against"));
    let md = markdown(&r);
    assert!(md.contains("Equations not verified against their source page: E-S3"));
}

#[test]
fn method_assumptions_and_limitations_are_carried_into_the_report() {
    let md = markdown(&report(true));
    assert!(md.contains("M-stat.A1."));
    assert!(md.contains("M-stat.L2."));
    assert!(md.contains("L3. No damage-tolerance"));
}

#[test]
fn output_is_deterministic_in_every_format() {
    let (a, b) = (report(true), report(true));
    assert_eq!(markdown(&a), markdown(&b));
    assert_eq!(html(&a), html(&b));
    assert_eq!(json(&a), json(&b));
    assert_eq!(tables_csv(&a), tables_csv(&b));
    assert_eq!(pdf(&a), pdf(&b));
    assert_eq!(xlsx(&a).unwrap(), xlsx(&b).unwrap());
}

#[test]
fn formats_are_well_formed() {
    let r = report(true);
    let p = pdf(&r);
    assert!(p.starts_with(b"%PDF-1.4"));
    assert!(p.ends_with(b"%%EOF\n"));
    assert!(xlsx(&r).unwrap().starts_with(b"PK"));
    let back: Report = serde_json::from_str(&json(&r)).unwrap();
    // serde_json's default float parser can differ from the printed value in the last digit, so
    // compare the text content exactly and the chart data to 1e-9.
    assert_eq!(back.cover, r.cover);
    assert_eq!(back.blocks.len(), r.blocks.len());
    assert_eq!(
        back.tables()
            .map(|t| (t.0, t.3.to_vec()))
            .collect::<Vec<_>>(),
        r.tables().map(|t| (t.0, t.3.to_vec())).collect::<Vec<_>>()
    );
    for (a, b) in back.figures().zip(r.figures()) {
        for (sa, sb) in a.2.series.iter().zip(&b.2.series) {
            for (pa, pb) in sa.points.iter().zip(&sb.points) {
                assert!((pa.0 - pb.0).abs() < 1e-9 && (pa.1 - pb.1).abs() < 1e-9);
            }
        }
    }
    let h = html(&r);
    assert!(h.contains("<svg") && !h.contains("<script"));
    let csv = tables_csv(&r);
    assert!(csv.starts_with("table_id,caption,row,column,value\n"));
    assert!(csv.lines().count() > 50);
}

#[test]
fn pdf_contents_carry_page_numbers() {
    // page numbers are laid out in a second pass; the text is in the content stream
    let p = String::from_utf8_lossy(&pdf(&report(true))).to_string();
    assert!(p.contains("(CONTENTS)") || p.contains("CONTENTS"));
    assert!(p.contains("page 1 of"));
}

#[test]
fn write_all_writes_every_file_and_figure_links_resolve() {
    let dir = std::env::temp_dir().join(format!("alder-report-test-{}", std::process::id()));
    let r = report(true);
    let files = write_all(&r, &dir, &Format::ALL).unwrap();
    for f in &files {
        assert!(f.metadata().unwrap().len() > 0, "{}", f.display());
    }
    let md = std::fs::read_to_string(dir.join("alder_report.md")).unwrap();
    for (id, _, _) in r.figures() {
        assert!(md.contains(&format!("figures/{id}.svg")));
        assert!(dir.join(format!("figures/{id}.svg")).exists());
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn long_hash_does_not_overflow_and_report_number_uses_input_hash() {
    let r = report(false);
    let c = Contract::from_toml_str(CONTRACT).unwrap();
    let m = RunManifest::new(CONTRACT.as_bytes(), SCHEMA_VERSION);
    let _ = c;
    assert_eq!(
        r.cover.report_no,
        format!("ALDER-TR-{}", &m.inputs_sha256[..8])
    );
    assert!(!pdf(&r).is_empty());
}

#[test]
fn vn_results_from_alder_core_fill_the_vn_sections() {
    let c = Contract::from_toml_str(CONTRACT).unwrap();
    let vn = alder_core::vn::compute(&c).expect("example computes");
    let mut m = RunManifest::new(CONTRACT.as_bytes(), SCHEMA_VERSION);
    m.results.extend(vn_manifest_records(&vn, true));
    let mut loads = LoadsResults::default();
    merge_missing(&mut loads, from_vn(&vn));
    let r = build(
        &Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &Options::default(),
    );
    assert_eq!(r.figures().count(), vn.diagrams.len());
    assert!(!loads.cases.is_empty());
    // every governing point is a case with a clause and has a manifest record
    for k in &loads.cases {
        assert!(k.clause.contains("23.3"), "{}", k.clause);
        assert!(m.results.iter().any(|x| x.id == k.id), "{}", k.id);
    }
    // V-n sections are filled; component loads are still honestly pending
    let md = markdown(&r);
    assert!(md.contains("23.337"));
    assert!(md.contains("E-VN3"));
    // the V-n clauses carry the recorded page check (document, pages, date)
    assert!(md.contains("verified against 14 CFR Part 23, 1 Jan 2017 edition"));
    assert!(md.contains("checked against the rendered printed page on 2026-12-13"));
    assert!(pending(&r) >= 2); // components and critical cases
                               // the engine's own warning (Amdt 23-64) is carried into the limitations
    assert!(md.contains("Amdt 23-64"));
}

#[test]
fn a_results_file_wins_over_computed_vn() {
    let c = Contract::from_toml_str(CONTRACT).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let mut loads: LoadsResults = serde_json::from_str(RESULTS).unwrap();
    let before = loads.vn.clone();
    merge_missing(&mut loads, from_vn(&vn));
    assert_eq!(loads.vn, before);
}

#[test]
fn latex_is_balanced_escaped_and_deterministic() {
    let r = report(true);
    let t = latex(&r);
    assert_eq!(t, latex(&r));
    assert!(t.starts_with("\\documentclass"));
    assert!(t.trim_end().ends_with("\\end{document}"));
    for env in [
        "longtable",
        "itemize",
        "figure",
        "verbatim",
        "tabular",
        "document",
    ] {
        let b = t.matches(&format!("\\begin{{{env}}}")).count();
        let e = t.matches(&format!("\\end{{{env}}}")).count();
        assert_eq!(b, e, "{env}");
        assert!(
            b > 0 || env == "figure" && r.figures().count() == 0,
            "{env}"
        );
    }
    // ids with underscores or hashes must be escaped outside verbatim
    assert!(t.contains("vn.man.pos.va"));
    assert!(escape_check());
}

fn escape_check() -> bool {
    // 50% & #1_a {x} ~ ^ \ < >
    let e = alder_report::latex_escape("50% & #1_a {x} ~ ^ \\ < >");
    !e.contains("& #") && e.contains("\\%") && e.contains("\\_") && e.contains("\\textbackslash{}")
}

fn full(c: &Contract) -> (LoadsResults, RunManifest) {
    let vn = alder_core::vn::compute(c).unwrap();
    let w = alder_core::wing::compute(c, &vn).expect("wing loads compute for the example");
    let mut m = RunManifest::new(CONTRACT.as_bytes(), SCHEMA_VERSION);
    m.results.extend(vn_manifest_records(&vn, true));
    m.results.extend(wing_manifest_records(&w, true));
    let mut loads = LoadsResults::default();
    merge_missing(&mut loads, from_vn(&vn));
    add_wing(&mut loads, &w);
    (loads, m)
}

#[test]
fn wing_loads_fill_sections_8_and_9_with_matching_case_ids() {
    let c = Contract::from_toml_str(CONTRACT).unwrap();
    let (loads, m) = full(&c);
    assert!(!loads.components.is_empty());
    for k in &loads.components {
        assert!(
            loads.cases.iter().any(|c| c.id == k.case_id),
            "component case {} has a load case",
            k.case_id
        );
        assert!(m
            .results
            .iter()
            .any(|r| r.id == format!("{}.root", k.case_id)));
    }
    let r = build(
        &Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &Options::default(),
    );
    assert_eq!(pending(&r), 2);
    // 25 cases: figures show the envelope; critical table has wing shear, bending and torque
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T9-1").unwrap();
    assert_eq!(rows.len(), 3);
    // each critical value equals the extreme root load of the engine (same number, kN)
    let w = alder_core::wing::compute(&c, &alder_core::vn::compute(&c).unwrap()).unwrap();
    let max_shear = w
        .cases
        .iter()
        .flat_map(|k| k.stations.iter().map(|s| s.shear_n))
        .fold(0.0f64, |a, v| if v.abs() > a.abs() { v } else { a });
    let shear = rows.iter().find(|row| row[1] == "Shear").unwrap();
    assert_eq!(shear[3], format!("{:.2}", max_shear / 1000.0));
    // the breakdown table exists and its contributors sum to the root load
    let (_, _, _, parts) = r.tables().find(|t| t.0 == "T8-1-parts").unwrap();
    assert!(!parts.is_empty());
    for case in loads.components.iter().map(|k| &k.case_id) {
        let sum: f64 = loads
            .root_breakdown
            .iter()
            .filter(|b| &b.case_id == case)
            .map(|b| b.shear_n)
            .sum();
        let root = loads
            .components
            .iter()
            .find(|k| &k.case_id == case)
            .unwrap()
            .stations[0]
            .shear_n;
        assert!(
            (sum - root).abs() < 1e-6 * root.abs().max(1.0),
            "{case}: {sum} vs {root}"
        );
    }
}

#[test]
fn decimated_station_tables_keep_first_and_last() {
    let c = Contract::from_toml_str(CONTRACT).unwrap();
    let (loads, m) = full(&c);
    let r = build(
        &Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &Options::default(),
    );
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T8-1-env").unwrap();
    assert_eq!(rows.len(), 21);
    assert_eq!(rows[0][0], "0.000");
    assert_eq!(rows[20][0], "1.000");
}

#[test]
fn part_25_report_cites_part_25_not_part_23() {
    let src = include_str!("../../../examples/transport_far25.toml");
    let c = Contract::from_toml_str(src).unwrap();
    let vn = alder_core::vn::compute(&c).expect("far25 example computes");
    assert_eq!(vn.part, "25");
    let mut loads = LoadsResults::default();
    merge_missing(&mut loads, from_vn(&vn));
    let m = RunManifest::new(src.as_bytes(), SCHEMA_VERSION);
    let r = build(
        &Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &Options::default(),
    );
    let md = markdown(&r);
    assert!(md.contains("25.337(b)"));
    assert!(
        !md.contains("23.337") && !md.contains("23.341") && !md.contains("23.333"),
        "no Part 23 clause may appear in a Part 25 report"
    );
    assert!(md.contains("not a 25.341 means of compliance"));
}

const BOX_CONTRACT: &str = include_str!("../../../examples/light_twin_wing_box.toml");

fn box_report() -> (Report, LoadsResults) {
    let c = Contract::from_toml_str(BOX_CONTRACT).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let bx = alder_core::wingbox::compute(&c, &w).unwrap();
    let mut m = RunManifest::new(BOX_CONTRACT.as_bytes(), SCHEMA_VERSION);
    m.results.extend(wing_box_manifest_records(true));
    let mut loads = LoadsResults::default();
    merge_missing(&mut loads, from_vn(&vn));
    add_wing(&mut loads, &w);
    add_wing_box(&mut loads, &bx);
    let r = build(
        &Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &Options::default(),
    );
    (r, loads)
}

#[test]
fn wing_box_margins_fill_section_10_and_say_preliminary() {
    let (r, loads) = box_report();
    assert_eq!(pending(&r), 1);
    let bx = loads.wing_box.as_ref().unwrap();
    // every box check appears in the full table, with its margin to two decimals
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T10-2").unwrap();
    let n: usize = bx.sections.iter().map(|s| s.checks.len()).sum();
    assert_eq!(rows.len(), n);
    let (_, _, _, low) = r.tables().find(|t| t.0 == "T10-1").unwrap();
    assert_eq!(low.len(), bx.sections.len());
    // the lowest margin per section equals the engine's minimum
    let c = Contract::from_toml_str(BOX_CONTRACT).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let eng = alder_core::wingbox::compute(&c, &w).unwrap();
    for (row, sec) in low.iter().zip(&eng.sections) {
        assert_eq!(row[2], format!("{:+.2}", sec.min_margin));
    }
    let md = markdown(&r);
    assert!(md.contains("PRELIMINARY SIZING, not a stress substantiation"));
    assert!(md.contains("Wing box margins of safety (preliminary sizing)"));
    // the stringer crippling check made it into the report
    assert!(rows.iter().any(|row| row[2] == "crippling"));
}

#[test]
fn wing_box_equations_carry_their_true_verification_status() {
    let (r, _) = box_report();
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T2-2").unwrap();
    let get = |id: &str| {
        rows.iter()
            .find(|row| row[0] == id)
            .unwrap_or_else(|| panic!("{id}"))
    };
    // verified against printed pages: plate buckling, shear buckling, interaction, Gerard crippling
    // (NACA TN 3781 and 3784), Johnson parabola, stringer column and joints (NASA TM X-73305/73306)
    for (id, source) in [
        ("E-B1", "NACA TN 2661"),
        ("E-B2", "NASA TM X-73306"),
        ("E-B3", "NACA TN 2661"),
        ("E-B4", "NACA TN 3781"),
        ("E-B5", "NACA TN 3781"),
        ("E-B6", "NACA TN 3781"),
        ("E-B7", "NASA TM X-73306"),
        ("E-B8", "NACA TN 3784"),
        ("E-B10", "NASA TM X-73306"),
        ("E-B11", "NASA TM X-73305"),
    ] {
        assert!(
            get(id)[5].starts_with("verified against"),
            "{id}: {}",
            get(id)[5]
        );
        assert!(get(id)[5].contains(source), "{id}");
    }
    // the joint shear-out form has no printed source: the record of E-B11 says so
    assert!(get("E-B11")[5].contains("is not verified"));
}

#[test]
fn wing_box_report_is_deterministic_in_every_format() {
    let (a, _) = box_report();
    let (b, _) = box_report();
    assert_eq!(markdown(&a), markdown(&b));
    assert_eq!(html(&a), html(&b));
    assert_eq!(pdf(&a), pdf(&b));
    assert!(latex(&a).contains("PRELIMINARY SIZING"));
}

#[test]
fn dynamic_gust_fills_section_11() {
    const FLEX: &str = include_str!("../../../examples/transport_far25_flexible.toml");
    let c = Contract::from_toml_str(FLEX).unwrap();
    let g = alder_core::gust25::compute(&c).unwrap();
    assert!(!g.dynamic.is_empty());
    let mut loads = LoadsResults::default();
    add_gust_dynamic(&mut loads, &g);
    let gd = loads.gust_dynamic.as_ref().unwrap();
    assert_eq!(gd.rows.len(), g.dynamic.len());
    assert_eq!(
        gd.rows[0].channels[0].flexible_peak,
        g.dynamic[0].channels[0].flexible.peak()
    );
    let m = RunManifest::new(FLEX.as_bytes(), SCHEMA_VERSION);
    let r = build(
        &Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &Options::default(),
    );
    let (_, _, _, rows) = r.tables().find(|t| t.0 == "T11-1").unwrap();
    assert_eq!(
        rows.len(),
        g.dynamic.iter().map(|d| d.channels.len()).sum::<usize>()
    );
    let (_, _, _, corr) = r.tables().find(|t| t.0 == "T11-C1").unwrap();
    assert_eq!(corr.len(), rows.len());
    assert!(corr[0][4].contains("root_shear"));
}

#[test]
fn fuselage_steps_keep_the_value_just_behind_each_load() {
    let c = Contract::from_toml_str(include_str!("../../../examples/light_twin_wing_box.toml"))
        .unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).ok();
    let f = alder_core::fuselage::compute(&c, &w, t.as_ref()).unwrap();
    let mut out = LoadsResults::default();
    add_fuselage(&mut out, &f);
    for k in &f.cases {
        let loads = out
            .components
            .iter()
            .find(|x| x.case_name.as_deref() == Some(k.label.as_str()))
            .unwrap();
        for s in &k.sections {
            let st = loads
                .stations
                .iter()
                .min_by(|a, b| (a.y_m - s.x_m).abs().total_cmp(&(b.y_m - s.x_m).abs()))
                .unwrap();
            assert!(
                (st.y_m - s.x_m).abs() < 1e-11 && (st.shear_n - s.shear_n).abs() < 1e-6,
                "{} at x {}: report {} at {}, command {}",
                k.label,
                s.x_m,
                st.shear_n,
                st.y_m,
                s.shear_n
            );
        }
    }
}

/// The input listing holds the names of the contract. One with the text that ends a LaTeX
/// `verbatim` or a Markdown fence must stay inside the listing.
#[test]
fn a_name_in_the_contract_cannot_close_the_input_listing() {
    let mut c = Contract::from_toml_str(CONTRACT).unwrap();
    c.mass.items[0].name = "a\n\\end{verbatim}\\input{x}\n```\n<b>".into();
    let m = RunManifest::new(b"x", SCHEMA_VERSION);
    let r = build(
        &Input {
            contract: &c,
            manifest: &m,
            results: None,
        },
        &Options::default(),
    );
    let t = latex(&r);
    assert_eq!(
        t.matches("\\end{verbatim}").count(),
        t.matches("\\begin{verbatim}").count()
    );
    assert!(t.contains("\\end {verbatim}\\input{x}"));
    let md = markdown(&r);
    let fence = md.lines().find(|l| l.ends_with("toml")).unwrap();
    assert_eq!(fence, "````toml");
}

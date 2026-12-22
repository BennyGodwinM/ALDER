//! Structural checks of the exported files (no solver is run). See `alder_fea::check`.
use alder_core::contract::Contract;
use alder_fea::check::{check, verify};
use alder_fea::{render, Format, Level, LoadSet, NodalLoad, NodalLoadModel, Node, Options};

/// Two-node model worked by hand: root 1001 at the origin, tip 1002 at (0.1, 2.5, 0.2) carrying
/// Fz = 1000 N, Mx = -500 N m, My = 0, in load set 7. About the root:
/// shear 1000, Mx = 1000 * 2.5 - 500 = 2000, My = -1000 * 0.1 = -100.
fn hand() -> NodalLoadModel {
    NodalLoadModel {
        surface: "wing".into(),
        level: Level::Limit,
        factor: 1.0,
        nodes: vec![
            Node {
                id: 1001,
                x: 0.0,
                y: 0.0,
                z: 0.0,
                eta: 0.0,
            },
            Node {
                id: 1002,
                x: 0.1,
                y: 2.5,
                z: 0.2,
                eta: 1.0,
            },
        ],
        sets: vec![LoadSet {
            id: 7,
            label: "A+".into(),
            condition: "full load".into(),
            clause: "23.333".into(),
            loads: vec![NodalLoad {
                node: 1,
                fz_n: 1000.0,
                mx_nm: -500.0,
                my_nm: 0.0,
            }],
            root_shear_n: 1000.0,
            root_mx_nm: 2000.0,
            root_my_nm: -100.0,
        }],
        notes: vec![],
    }
}

fn models() -> Vec<(&'static str, NodalLoadModel, bool)> {
    let light =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    let vn = alder_core::vn::compute(&light).unwrap();
    let w = alder_core::wing::compute(&light, &vn).unwrap();
    let wing = alder_fea::from_wing(&w, &Options::default()).unwrap();
    let wing_ult = alder_fea::from_wing(
        &w,
        &Options {
            level: Level::Ultimate,
            segments: 4,
            ..Options::default()
        },
    )
    .unwrap();
    let t = alder_core::tail::compute(&light, &vn, &w).unwrap();
    let tail = alder_fea::from_tail(&light, &t, w.ultimate_factor, &Options::default()).unwrap();
    let gear =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml"))
            .unwrap();
    let gvn = alder_core::vn::compute(&gear).unwrap();
    let gw = alder_core::wing::compute(&gear, &gvn).unwrap();
    let gt = alder_core::tail::compute(&gear, &gvn, &gw).ok();
    let f = alder_core::fuselage::compute(&gear, &gw, gt.as_ref()).unwrap();
    let fus = alder_fea::from_fuselage(&f, &Options::default()).unwrap();
    vec![
        ("wing", wing, true),
        ("wing ultimate", wing_ult, true),
        ("htail", tail, true),
        ("fuselage", fus, true),
    ]
}

#[test]
fn every_part_and_format_passes_the_structure_check() {
    for (name, m, with_check) in models() {
        for f in Format::ALL {
            let modes: &[bool] = if with_check { &[false, true] } else { &[false] };
            for &cm in modes {
                let p = verify(&m, f, cm);
                assert!(p.is_empty(), "{name} {f:?} check_model={cm}: {p:#?}");
            }
        }
    }
}

#[test]
fn hand_model_nastran_columns_are_exact() {
    let t = render(&hand(), Format::NastranBdf, false);
    // 16-character right-justified fields in columns 9-24, 25-40, 41-56, 57-72; 1000 -> 1.000000000E+03.
    let force = format!(
        "FORCE*  {:>16}{:>16}{:>16}{:>16}\n*       {:>16}{:>16}{:>16}",
        "7", "1002", "0", "1.000000000E+03", "0.0", "0.0", "1.0"
    );
    assert!(t.contains(&force), "{t}");
    let m1 = format!(
        "MOMENT* {:>16}{:>16}{:>16}{:>16}\n*       {:>16}{:>16}{:>16}",
        "7", "1002", "0", "-5.000000000E+02", "1.0", "0.0", "0.0"
    );
    assert!(t.contains(&m1), "{t}");
    // My is zero: no card for it.
    assert_eq!(t.matches("MOMENT*").count(), 1);
    let grid = format!(
        "GRID*   {:>16}{:>16}{:>16}{:>16}\n*       {:>16}{:>16}",
        "1002", "0", "1.000000000E-01", "2.500000000E+00", "2.000000000E-01", "0"
    );
    assert!(t.contains(&grid), "{t}");
    for l in t.lines().filter(|l| !l.starts_with('$')) {
        assert!(l.len() <= 72, "{l}");
    }
    assert!(check(&hand(), Format::NastranBdf, false, &t).is_empty());
}

#[test]
fn hand_model_other_formats_have_the_expected_lines() {
    let m = hand();
    let abq = render(&m, Format::AbaqusInp, false);
    assert!(abq.contains("*Step, name=ALDER_7_A_\n*Static\n*Cload, op=NEW\n1002, 3, 1.000000000e3\n1002, 4, -5.000000000e2\n*End Step\n"), "{abq}");
    let ccx = render(&m, Format::CalculixInp, false);
    assert!(ccx.contains("*STEP\n*STATIC\n*CLOAD, OP=NEW\n1002, 3, 1.000000000e3\n1002, 4, -5.000000000e2\n*END STEP\n"), "{ccx}");
    let ans = render(&m, Format::AnsysApdl, false);
    assert!(
        ans.contains(
            "FDELE,ALL,ALL\nF,1002,FZ,1.000000000e3\nF,1002,MX,-5.000000000e2\nLSWRITE,1\n"
        ),
        "{ans}"
    );
    for f in Format::ALL {
        assert!(
            verify(&m, f, false).is_empty() && verify(&m, f, true).is_empty(),
            "{f:?}"
        );
    }
}

fn has(p: &[String], needle: &str) -> bool {
    p.iter().any(|s| s.contains(needle))
}

/// Replace the first occurrence of `from`; panics if it is absent so a test cannot pass by doing nothing.
fn mutate(t: &str, from: &str, to: &str) -> String {
    assert!(t.contains(from), "{from:?} not in text");
    t.replacen(from, to, 1)
}

#[test]
fn nastran_defects_are_caught() {
    let m = hand();
    let t = render(&m, Format::NastranBdf, true);
    let c = |s: &str| check(&m, Format::NastranBdf, true, s);
    assert!(c(&t).is_empty());
    // A FORCE card shifted one column right: the last field runs into the continuation field (columns 73-80).
    let shifted = mutate(&t, "FORCE*  ", "FORCE*   ");
    assert!(has(&c(&shifted), "beyond column 72"), "{:?}", c(&shifted));
    // A value straddling two 16-character fields (two numbers written with a single space between).
    let joined = mutate(&t, "               0.0", "         1.0 0.0");
    assert!(has(&c(&joined), "space inside"), "{:?}", c(&joined));
    // Missing continuation line.
    let lines: Vec<&str> = t.lines().collect();
    let k = lines.iter().position(|l| l.starts_with("FORCE*")).unwrap();
    let mut v = lines.clone();
    v.remove(k + 1);
    assert!(has(&c(&v.join("\n")), "continuation"));
    // Card line longer than 80 columns.
    let long = mutate(
        &t,
        "2700.\n",
        &format!("2700.{}\n", " ".repeat(10) + &"x".repeat(70)),
    );
    assert!(has(&c(&long), "at most 80"), "{:?}", c(&long));
    // Comment lines are ignored by Nastran whatever their length.
    assert!(c(&mutate(
        &t,
        "ENDDATA",
        &format!("$ {}\nENDDATA", "x".repeat(90))
    ))
    .is_empty());
    // Duplicate GRID id.
    let g = lines.iter().position(|l| l.starts_with("GRID*")).unwrap();
    let mut dl = lines.clone();
    dl.insert(g + 2, lines[g + 1]);
    dl.insert(g + 2, lines[g]);
    let dup = dl.join("\n");
    assert!(has(&c(&dup), "duplicate GRID id"));
    // Force on a node that has no GRID.
    let f_old = format!("FORCE*  {:>16}{:>16}", "7", "1002");
    let f_new = format!("FORCE*  {:>16}{:>16}", "7", "1999");
    assert!(has(&c(&mutate(&t, &f_old, &f_new)), "GRID 1999"));
    // CBAR and SPC1 references.
    assert!(has(
        &c(&mutate(
            &t,
            "SPC1    1       123456  1001",
            "SPC1    1       123456  1500"
        )),
        "GRID 1500"
    ));
    assert!(has(
        &c(&t.replacen("       1       1    1001", "       1       2    1001", 1)),
        "no PBAR"
    ));
    // Case control LOAD points at a missing set.
    assert!(has(&c(&mutate(&t, "LOAD = 7", "LOAD = 8")), "LOAD = 8"));
    // Real without a decimal point where a real is required.
    assert!(has(
        &c(&mutate(&t, "1.000000000E+03", "1000")),
        "expected a real"
    ));
    // Unknown card, missing ENDDATA, tab.
    assert!(has(&c(&mutate(&t, "MAT1    ", "MATX    ")), "unknown card"));
    assert!(has(&c(&mutate(&t, "ENDDATA\n", "")), "ENDDATA is missing"));
    assert!(has(&c(&mutate(&t, "SOL 101", "SOL\t101")), "tab"));
    // Include file must not end the parent deck.
    let inc = render(&m, Format::NastranBdf, false);
    assert!(has(
        &check(&m, Format::NastranBdf, false, &format!("{inc}ENDDATA\n")),
        "include file"
    ));
}

#[test]
fn round_trip_catches_a_changed_value_or_a_lost_load() {
    let m = hand();
    for f in [
        Format::NastranBdf,
        Format::OptiStructFem,
        Format::CalculixInp,
        Format::AbaqusInp,
        Format::AnsysApdl,
    ] {
        let t = render(&m, f, false);
        let (from, to) = match f {
            Format::NastranBdf | Format::OptiStructFem => ("1.000000000E+03", "1.100000000E+03"),
            Format::AnsysApdl => ("FZ,1.000000000e3", "FZ,1.100000000e3"),
            _ => ("3, 1.000000000e3", "3, 1.100000000e3"),
        };
        let p = check(&m, f, false, &mutate(&t, from, to));
        assert!(has(&p, "round trip"), "{f:?}: {p:?}");
        // Drop the Mx load line/card entirely.
        let dropped: String = match f {
            Format::NastranBdf | Format::OptiStructFem => {
                let ls: Vec<&str> = t.lines().collect();
                let k = ls.iter().position(|l| l.starts_with("MOMENT*")).unwrap();
                ls.iter()
                    .enumerate()
                    .filter(|(i, _)| *i != k && *i != k + 1)
                    .map(|(_, l)| format!("{l}\n"))
                    .collect()
            }
            _ => t
                .lines()
                .filter(|l| !(l.contains("-5.000000000e2")))
                .map(|l| format!("{l}\n"))
                .collect(),
        };
        let p = check(&m, f, false, &dropped);
        // CalculiX / Abaqus / ANSYS also count the lines per step; either message means the loss was caught.
        assert!(
            has(&p, "round trip") || has(&p, "*CLOAD lines"),
            "{f:?}: {p:?}"
        );
    }
}

#[test]
fn abaqus_and_calculix_integrity_defects_are_caught() {
    let m = hand();
    for (f, end, load) in [
        (Format::AbaqusInp, "*End Step", "*Cload, op=NEW"),
        (Format::CalculixInp, "*END STEP", "*CLOAD, OP=NEW"),
    ] {
        let t = render(&m, f, true);
        let c = |s: &str| check(&m, f, true, s);
        assert!(c(&t).is_empty(), "{:?}", c(&t));
        assert!(has(&c(&mutate(&t, end, "")), "no *END STEP"), "{f:?}");
        assert!(has(
            &c(&mutate(&t, "*NSET, NSET=ALDERROOT", "*NSET, NSET=OTHER")),
            "not defined before use"
        ));
        assert!(has(
            &c(&mutate(&t, "1001, 1, 6", "1005, 1, 6")),
            "not in the model"
        ));
        assert!(has(
            &c(&mutate(&t, "1001, 1, 6", "1001, 6, 1")),
            "*BOUNDARY data"
        ));
        assert!(has(
            &c(&mutate(&t, "MATERIAL=ALDERMAT", "MATERIAL=NOPE")),
            "material 'NOPE'"
        ));
        assert!(has(
            &c(&mutate(
                &t,
                "ELSET=ALDERBEAM, MATERIAL",
                "ELSET=GONE, MATERIAL"
            )),
            "element set 'GONE'"
        ));
        assert!(has(
            &c(&t.replacen(", OP=NEW", "", 1).replacen(", op=NEW", "", 1)),
            "OP=NEW"
        ));
        assert!(has(&c(&mutate(&t, "1002, 3,", "1002, 9,")), "dof 9"));
        assert!(has(
            &c(&mutate(&t, "*ELASTIC", "*ELASTICITY")),
            "not one ALDER writes"
        ));
        assert!(has(
            &c(&format!("{t}{load}\n1002, 3, 1.0\n")),
            "outside a step"
        ));
        // Element referring to a node the file does not define.
        assert!(has(
            &c(&mutate(&t, "1, 1001, 1002", "1, 1001, 1003")),
            "node 1003"
        ));
    }
    // Dialect keywords do not cross over.
    let abq = render(&m, Format::AbaqusInp, true);
    assert!(has(
        &check(
            &m,
            Format::CalculixInp,
            true,
            &abq.replace("*Step, name=ALDER_7_A_", "*STEP")
        ),
        "not one ALDER writes"
    ));
    // Abaqus step names must be unique, letters/digits/underscore.
    let two = {
        let mut m2 = hand();
        let mut s = m2.sets[0].clone();
        s.id = 8;
        m2.sets.push(s);
        m2
    };
    let t = render(&two, Format::AbaqusInp, false);
    assert!(check(&two, Format::AbaqusInp, false, &t).is_empty());
    assert!(has(
        &check(
            &two,
            Format::AbaqusInp,
            false,
            &t.replace("ALDER_8_A_", "ALDER_7_A_")
        ),
        "duplicate step name"
    ));
    assert!(has(
        &check(
            &two,
            Format::AbaqusInp,
            false,
            &t.replace("ALDER_8_A_", "ALDER 8")
        ),
        "step name"
    ));
}

#[test]
fn ansys_syntax_defects_are_caught() {
    let m = hand();
    let t = render(&m, Format::AnsysApdl, true);
    let c = |s: &str| check(&m, Format::AnsysApdl, true, s);
    assert!(c(&t).is_empty(), "{:?}", c(&t));
    assert!(has(&c(&mutate(&t, "LSWRITE,1", "LSWRITE,2")), "must be 1"));
    assert!(has(&c(&mutate(&t, "F,1002,FZ,", "F,1002,FX,")), "F is"));
    assert!(has(
        &c(&mutate(&t, "F,1002,FZ,", "F,1009,FZ,")),
        "node 1009"
    ));
    assert!(has(
        &c(&mutate(&t, "F,1002,FZ,1.000000000e3", "F,1002,FZ,1.0.0")),
        "F is"
    ));
    assert!(has(
        &c(&mutate(&t, "ANTYPE,STATIC", "ANTYPE,STATIC,1")),
        "takes 1 arguments"
    ));
    assert!(has(
        &c(&mutate(&t, "E,1001,1002", "E,1001,1003")),
        "node '1003'"
    ));
    assert!(has(&c(&mutate(&t, "ET,1,BEAM188\n", "")), "E before ET"));
    assert!(has(
        &c(&mutate(&t, "LSSOLVE,1,1", "LSSOLVE,1,3")),
        "LSSOLVE"
    ));
    assert!(has(
        &c(&mutate(&t, "FINISH\n/SOLU", "/SOLU")),
        "before FINISH"
    ));
    assert!(has(
        &c(&mutate(&t, "FDELE,ALL,ALL", "FDELETE,ALL,ALL")),
        "not one ALDER writes"
    ));
    assert!(has(&c(&format!("{t}F,1002,FZ,1.0e0\n")), "never written"));
    assert!(has(
        &c(&mutate(&t, "N,1002,", "N,1001,")),
        "duplicate node id"
    ));
}

#[test]
fn optistruct_deck_is_the_nastran_cards_with_its_own_output_request() {
    let m = hand();
    let nas = render(&m, Format::NastranBdf, true);
    let opt = render(&m, Format::OptiStructFem, true);
    assert!(opt.contains("SPCFORCES = ALL") && !opt.contains("SPCFORCE = ALL"));
    assert!(nas.contains("SPCFORCE = ALL"));
    assert!(opt.contains("OptiStruct"));
    // the same loads and nodes: strip comments and the output request and compare
    let strip = |t: &str| -> Vec<String> {
        t.lines()
            .filter(|l| !l.starts_with('$') && !l.contains("SPCFORCE"))
            .map(String::from)
            .collect()
    };
    assert_eq!(strip(&nas), strip(&opt));
    assert!(check(&m, Format::OptiStructFem, true, &opt).is_empty());
    let inc = render(&m, Format::OptiStructFem, false);
    assert!(!inc.contains("ENDDATA"));
    assert!(check(&m, Format::OptiStructFem, false, &inc).is_empty());
    assert_eq!(Format::parse("optistruct"), Some(Format::OptiStructFem));
    assert_eq!(
        Format::OptiStructFem.file_name(),
        "alder_fea_optistruct.fem"
    );
}

#[test]
fn csv_has_one_row_per_node_per_set_and_defects_are_caught() {
    let mut m = hand();
    m.sets[0].label = "gust, \"up\"".into();
    let t = render(&m, Format::Csv, false);
    assert_eq!(
        render(&m, Format::Csv, true),
        t,
        "check model does not apply to CSV"
    );
    assert_eq!(t.lines().count(), 1 + m.sets.len() * m.nodes.len());
    assert!(t.contains("\"gust, \"\"up\"\"\""));
    assert!(
        check(&m, Format::Csv, false, &t).is_empty(),
        "{:?}",
        check(&m, Format::Csv, false, &t)
    );
    let c = |s: &str| check(&m, Format::Csv, false, s);
    assert!(has(&c(&t.replacen("set_id", "set", 1)), "header"));
    assert!(has(
        &c(&mutate(&t, "1.000000000e3", "1.100000000e3")),
        "round trip"
    ));
    let dropped: String = t
        .lines()
        .enumerate()
        .filter(|(i, _)| *i != 2)
        .map(|(_, l)| format!("{l}\n"))
        .collect();
    assert!(has(&c(&dropped), "rows"));
    let first_row = t.lines().nth(1).unwrap().to_string();
    assert!(has(&c(&format!("{t}{first_row}\n")), "twice"));
    assert!(has(&c(&mutate(&t, ",1001,", ",9999,")), "not in the model"));
    assert!(has(&c(&format!("{t}1,x\n")), "fields"));
    assert!(has(&c(&mutate(&t, "e3", "eX")), "finite number"));
    assert_eq!(Format::parse("csv"), Some(Format::Csv));
    assert_eq!(Format::Csv.file_name(), "alder_fea_loads.csv");
}

/// Two cases loading different nodes: each ANSYS load step must state both nodes, so nothing carries over.
#[test]
fn ansys_load_steps_do_not_depend_on_the_step_before() {
    let mut m = hand();
    m.nodes.push(Node {
        id: 1003,
        x: 0.2,
        y: 5.0,
        z: 0.2,
        eta: 1.0,
    });
    let mut s = m.sets[0].clone();
    s.id = 8;
    s.loads = vec![NodalLoad {
        node: 2,
        fz_n: 10.0,
        mx_nm: 0.0,
        my_nm: 0.0,
    }];
    (s.root_shear_n, s.root_mx_nm, s.root_my_nm) = s.sum_about_root(&m.nodes);
    m.sets.push(s);
    let t = render(&m, Format::AnsysApdl, false);
    assert!(t.contains("F,1003,FZ,0.000000000e0\nLSWRITE,1\n"), "{t}");
    assert!(t.contains("F,1002,FZ,0.000000000e0\n"), "{t}");
    let c = |s: &str| check(&m, Format::AnsysApdl, false, s);
    assert!(c(&t).is_empty(), "{:?}", c(&t));
    assert!(has(
        &c(&mutate(&t, "F,1003,FZ,0.000000000e0\n", "")),
        "does not state every node"
    ));
    assert!(has(
        &c(&mutate(
            &t,
            "F,1003,FZ,0.000000000e0\n",
            "F,1003,FZ,0.000000000e0\nF,1003,FZ,0.000000000e0\n"
        )),
        "repeats node 1003"
    ));
}

#[test]
fn check_models_print_the_root_reactions() {
    let m = hand();
    let ans = render(&m, Format::AnsysApdl, true);
    let c = |s: &str| check(&m, Format::AnsysApdl, true, s);
    assert!(has(
        &c(&mutate(&ans, "*GET,ALDERMY,NODE,1001,RF,MY\n", "")),
        "root FZ, MX and MY"
    ));
    assert!(has(
        &c(&mutate(&ans, "NODE,1001,RF,FZ", "NODE,1002,RF,FZ")),
        "RF of the root node"
    ));
    assert!(has(
        &c(&mutate(&ans, "(F8.0,", "(F9.0,")),
        "format line next"
    ));
    assert!(has(
        &c(&mutate(&ans, "*DO,ALDERI,1,1", "*DO,ALDERI,1,2")),
        "every load step"
    ));
    let abq = render(&m, Format::AbaqusInp, true);
    assert!(abq.contains("*Node Print, nset=ALDERROOT\nRF, RM\n"));
    assert!(has(
        &check(
            &m,
            Format::AbaqusInp,
            true,
            &mutate(&abq, "RF, RM", "RF, RT")
        ),
        "*NODE PRINT requests"
    ));
}

/// Case labels come from the user's contract; Abaqus names stop at 80 characters.
#[test]
fn abaqus_step_names_are_cut_to_80_characters() {
    let mut m = hand();
    m.sets[0].label = "a very long mass case name ".repeat(6);
    let t = render(&m, Format::AbaqusInp, false);
    let name = t
        .lines()
        .find_map(|l| l.strip_prefix("*Step, name="))
        .unwrap();
    assert_eq!(name.len(), 80);
    assert!(check(&m, Format::AbaqusInp, false, &t).is_empty());
}

//! F06 mode import: parsing, node map, shape extraction. The F06 is hand-written (SYNTHETIC), not solver output.
use alder_core::import::modes::*;

fn f06() -> String {
    std::fs::read_to_string(format!(
        "{}/../../examples/modes/cantilever_SYNTHETIC.f06",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}
fn nodes() -> Vec<(i64, f64)> {
    parse_node_map(
        &std::fs::read_to_string(format!(
            "{}/../../examples/modes/cantilever_nodes.txt",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn parses_frequencies_masses_and_vectors() {
    let m = parse_f06(&f06()).unwrap();
    assert_eq!(m.len(), 2);
    assert!((m[0].frequency_hz - 5.032921).abs() < 1e-9);
    assert_eq!(m[1].generalised_mass, 100.0);
    assert_eq!(m[0].vectors.len(), 5);
    assert_eq!(m[1].vectors[1].1[2], -0.03);
}

#[test]
fn builds_flexible_entry_with_scaled_mass() {
    let m = parse_f06(&f06()).unwrap();
    let o = Options {
        source: "t".into(),
        condition: Some("MTOW".into()),
        mass_scale: 0.5,
        ..Default::default()
    };
    let (t, notes) = flexible_table(&m, &nodes(), &o).unwrap();
    let modes = t["modes"].as_array().unwrap();
    assert_eq!(modes.len(), 2);
    assert_eq!(modes[0]["generalised_mass_kg"].as_float(), Some(50.0));
    assert_eq!(modes[0]["phi"].as_array().unwrap().len(), 5);
    assert_eq!(t["condition"].as_str(), Some("MTOW"));
    assert!(!notes.is_empty());
}

#[test]
fn rigid_body_modes_and_missing_grids_are_handled() {
    let mut m = parse_f06(&f06()).unwrap();
    m[0].frequency_hz = 0.0;
    let o = Options {
        source: "t".into(),
        ..Default::default()
    };
    let (t, _) = flexible_table(&m, &nodes(), &o).unwrap();
    assert_eq!(t["modes"].as_array().unwrap().len(), 1);
    let mut bad = nodes();
    bad.push((999, 1.0));
    bad.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert!(flexible_table(&m, &[(101, 0.0), (999, 1.0)], &o).is_err());
}

#[test]
fn bad_inputs_name_the_fix() {
    assert!(parse_f06("nothing here")
        .unwrap_err()
        .to_string()
        .contains("SOL 103"));
    assert!(parse_node_map("101 0.0\n101 0.0\n").is_err());
    assert!(parse_node_map("101 1.5\n102 0.9\n")
        .unwrap_err()
        .to_string()
        .contains("eta"));
}

// ---- real MYSTRAN 18.0 output (tests/data/mystran_cantilever.*, SOL 103, 10 CBAR elements, 1 m steel bar) ----

fn data(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn reads_a_real_mystran_f06_and_its_frequencies_match_beam_theory() {
    let m = parse_f06(&data("mystran_cantilever.f06")).unwrap();
    assert_eq!(m.len(), 4, "two bending pairs");
    assert!((m[0].frequency_hz - 8.316839).abs() < 1e-5);
    assert!((m[2].frequency_hz - 51.54075).abs() < 1e-4);
    assert!(m.iter().all(|x| x.vectors.len() == 11));
    assert!(m.iter().all(|x| (x.generalised_mass - 1.0).abs() < 1e-9));
    // Euler-Bernoulli cantilever: f = (beta L)^2 / (2 pi) sqrt(EI / (rho A L^4)), EI = 2.1e11 * 8.333e-10, rho A = 0.785.
    let k = (2.1e11f64 * 8.333e-10 / 0.785).sqrt() / (2.0 * std::f64::consts::PI);
    let f1 = 1.875_104 * 1.875_104 * k;
    let f2 = 4.694_091 * 4.694_091 * k;
    // the 10-element model is a little soft (about 0.5 % and 1 %), as expected of a coarse beam model
    assert!(
        (m[0].frequency_hz / f1 - 1.0).abs() < 0.01,
        "{} {f1}",
        m[0].frequency_hz
    );
    assert!(
        (m[2].frequency_hz / f2 - 1.0).abs() < 0.02,
        "{} {f2}",
        m[2].frequency_hz
    );
    // tip displacement of mode 1 as printed (T2)
    let tip = m[0].vectors.last().unwrap();
    assert_eq!(tip.0, 111);
    assert!((tip.1[1] + 2.248420).abs() < 1e-6);
}

#[test]
fn real_mystran_modes_make_a_flexible_entry() {
    let m = parse_f06(&data("mystran_cantilever.f06")).unwrap();
    let nodes = parse_node_map(&data("mystran_cantilever_nodes.txt")).unwrap();
    let o = Options {
        source: "mystran".into(),
        component: Component::T2,
        max_modes: 1,
        ..Default::default()
    };
    let (t, _) = flexible_table(&m, &nodes, &o).unwrap();
    let modes = t["modes"].as_array().unwrap();
    assert_eq!(modes.len(), 1);
    assert_eq!(modes[0]["phi"].as_array().unwrap().len(), 11);
}

#[test]
fn real_mystran_op2_agrees_with_the_f06_of_the_same_run() {
    let f06 = parse_f06(&data("mystran_cantilever_plot.f06")).unwrap();
    let bytes = std::fs::read(format!(
        "{}/tests/data/mystran_cantilever.op2",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let op2 = parse_op2(&bytes, None).unwrap().modes;
    assert_eq!(op2.len(), f06.len());
    for (a, b) in op2.iter().zip(f06.iter()) {
        assert_eq!(a.number, b.number);
        // the OP2 is single precision
        assert!((a.frequency_hz / b.frequency_hz - 1.0).abs() < 1e-5);
        assert_eq!(a.vectors.len(), b.vectors.len());
        for (x, y) in a.vectors.iter().zip(b.vectors.iter()) {
            assert_eq!(x.0, y.0);
            for j in 0..6 {
                assert!(
                    (x.1[j] - y.1[j]).abs() < 1e-5 * (1.0 + y.1[j].abs()),
                    "{x:?} {y:?}"
                );
            }
        }
    }
}

#[test]
fn op2_errors_name_the_fix() {
    let e = parse_op2(&[1, 2, 3], None).unwrap_err().to_string();
    assert!(e.contains("OP2"), "{e}");
    assert!(parse_op2(&[], None).is_err());
}

#[test]
fn reads_a_real_mystran_punch_file_that_agrees_with_the_f06_of_the_same_model() {
    // MYSTRAN 18.0 writes the punch file and deletes it at the end of the run; it was kept by blocking the delete.
    let pch = parse_punch(&data("mystran_cantilever.pch"), 1.0).unwrap();
    let f06 = parse_f06(&data("mystran_cantilever.f06")).unwrap();
    assert_eq!(pch.len(), f06.len());
    for (a, b) in pch.iter().zip(&f06) {
        assert_eq!(a.number, b.number);
        assert!((a.frequency_hz / b.frequency_hz - 1.0).abs() < 1e-6);
        assert_eq!(a.vectors.len(), b.vectors.len());
        for (x, y) in a.vectors.iter().zip(&b.vectors) {
            assert_eq!(x.0, y.0);
            // a repeated bending pair may come out rotated or with the other sign from run to run,
            // so compare the size of the lateral displacement and rotation
            let size = |v: &[f64; 6]| (v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((size(&x.1) - size(&y.1)).abs() < 1e-5, "{x:?} {y:?}");
        }
    }
}

#[test]
fn punch_problems_are_reported_not_guessed() {
    let good = data("mystran_cantilever.pch");
    // keep everything up to the first grid point line, without its '-CONT-' line
    let first = good
        .lines()
        .position(|l| l.starts_with("$EIGENVALUE"))
        .unwrap();
    let cut: String = good
        .lines()
        .take(first + 2)
        .map(|l| format!("{l}\n"))
        .collect();
    let e = parse_punch(&cut, 1.0).unwrap_err().to_string();
    assert!(e.contains("cut short"), "{e}");
    let sort2 = good.replacen("$EIGENVALUE =", "$POINT ID =", 1);
    assert!(parse_punch(&sort2, 1.0)
        .unwrap_err()
        .to_string()
        .contains("SORT1"));
    let tables = &good[good.find("$TITLE").unwrap()..];
    let twice = format!("{good}{tables}");
    assert!(parse_punch(&twice, 1.0)
        .unwrap_err()
        .to_string()
        .contains("one subcase"));
    let complex = good.replacen("$REAL OUTPUT", "$REAL-IMAGINARY OUTPUT", 1);
    assert!(parse_punch(&complex, 1.0).is_err());
    assert!(parse_punch("$TITLE   =\n", 1.0).is_err());
}

#[test]
fn punch_skips_constraint_force_tables() {
    let good = data("mystran_cantilever.pch");
    let spcf = "$TITLE   =\n$SPCF\n$REAL OUTPUT\n$EIGENVALUE =  2.7307144E+03  MODE =     1\n       101       G      1.000000E+00      2.000000E+00      3.000000E+00       8\n-CONT-                  0.000000E+00      0.000000E+00      0.000000E+00       9\n";
    let with = parse_punch(&format!("{good}{spcf}"), 1.0).unwrap();
    assert_eq!(with, parse_punch(&good, 1.0).unwrap());
}

/// A full-airplane model: right wing grids 1 to 3, left wing grids 11 to 13. Mode 1 is symmetric bending,
/// mode 2 antisymmetric, mode 3 neither, mode 4 a fuselage mode with only noise on the wing.
fn full_model() -> Vec<F06Mode> {
    let mode = |number: usize, right: [f64; 3], left: [f64; 3], fuselage: f64| {
        let z = |g: i64, v: f64| (g, [0.0, 0.0, v, 0.0, 0.0, 0.0]);
        let mut vectors: Vec<_> = (0..3).map(|i| z(1 + i as i64, right[i])).collect();
        vectors.extend((0..3).map(|i| z(11 + i as i64, left[i])));
        vectors.push((99, [0.0, fuselage, 0.0, 0.0, 0.0, 0.0]));
        F06Mode {
            number,
            frequency_hz: number as f64 * 2.0,
            generalised_mass: 100.0,
            vectors,
        }
    };
    vec![
        mode(1, [0.0, 0.5, 1.0], [0.0, 0.5, 1.0], 0.0),
        mode(2, [0.0, 0.4, 1.0], [0.0, -0.41, -1.0], 0.0),
        mode(3, [0.0, 0.4, 1.0], [0.0, 0.0, 0.1], 0.0),
        mode(4, [0.0, 1e-12, 2e-12], [0.0, -1e-12, -2e-12], 1.0),
    ]
}

const FULL_NODES: &str = "1 0.0 11\n2 0.5 12\n3 1.0 13\n";

#[test]
fn a_full_model_is_split_into_symmetric_and_antisymmetric_modes() {
    let nodes = parse_node_map(FULL_NODES).unwrap();
    let pairs = parse_mirror_pairs(FULL_NODES).unwrap();
    assert_eq!(pairs, vec![(1, 11), (2, 12), (3, 13)]);
    for (antisymmetric, name, tip_middle) in [(false, "mode 1 ", 0.5), (true, "mode 2 ", 0.405)] {
        let o = Options {
            source: "t".into(),
            antisymmetric,
            mirror: pairs.clone(),
            ..Default::default()
        };
        let (t, notes) = flexible_table(&full_model(), &nodes, &o).unwrap();
        let modes = t["modes"].as_array().unwrap();
        assert_eq!(modes.len(), 1, "{notes:?}");
        assert!(modes[0]["name"].as_str().unwrap().starts_with(name));
        // the right-wing shape, averaged with the mirrored left one
        assert!((modes[0]["phi"][1].as_float().unwrap() - tip_middle).abs() < 1e-12);
        assert!(notes
            .iter()
            .any(|n| n.starts_with("mode 3") && n.contains("neither")));
        assert!(notes
            .iter()
            .any(|n| n.starts_with("mode 4") && n.contains("no displacement")));
    }
}

#[test]
fn lateral_fin_modes_on_the_plane_of_symmetry_are_antisymmetric() {
    let mode = F06Mode {
        number: 1,
        frequency_hz: 4.0,
        generalised_mass: 10.0,
        vectors: vec![(1, [0.0; 6]), (2, [0.0, 1.0, 0.0, 0.0, 0.0, 0.0])],
    };
    let text = "1 0.0 1\n2 1.0 2\n";
    let mut o = Options {
        source: "t".into(),
        antisymmetric: true,
        component: Component::T2,
        mirror: parse_mirror_pairs(text).unwrap(),
        ..Default::default()
    };
    let (t, _) = flexible_table(
        std::slice::from_ref(&mode),
        &parse_node_map(text).unwrap(),
        &o,
    )
    .unwrap();
    assert_eq!(t["modes"][0]["phi"][1].as_float(), Some(1.0));
    o.antisymmetric = false;
    assert!(flexible_table(&[mode], &parse_node_map(text).unwrap(), &o).is_err());
}

#[test]
fn node_map_third_column_is_all_or_none() {
    assert!(parse_node_map("1 0.0 11\n2 1.0\n")
        .unwrap_err()
        .to_string()
        .contains("every line"));
    assert!(parse_node_map("1 0.0 x\n2 1.0 12\n").is_err());
    assert!(parse_mirror_pairs("1 0.0\n2 1.0\n").unwrap().is_empty());
}

// ---- wing twist -----------------------------------------------------------------------------------

/// The real MYSTRAN cantilever lies along x, so its R2 is the rotation of the sections about y: it must be
/// `-dT3/dx`, the right-hand rule that makes `R2` nose up in a wing model with x aft, y right and z up.
#[test]
fn a_real_mystran_rotation_follows_the_right_hand_rule() {
    let m = parse_f06(&data("mystran_cantilever.f06")).unwrap();
    let mut checked = 0;
    for mode in m.iter().filter(|m| m.vectors.iter().any(|v| v.1[4] != 0.0)) {
        // grids 101 to 111 are 0.1 m apart
        let largest = mode.vectors.iter().fold(0.0f64, |a, v| a.max(v.1[4].abs()));
        for i in 1..mode.vectors.len() - 1 {
            let slope = (mode.vectors[i + 1].1[2] - mode.vectors[i - 1].1[2]) / 0.2;
            assert!(
                (mode.vectors[i].1[4] + slope).abs() < 0.1 * largest,
                "mode {} grid {i}: R2 {} slope {slope}",
                mode.number,
                mode.vectors[i].1[4]
            );
            checked += 1;
        }
    }
    assert!(checked >= 9, "no mode with vertical bending");
}

/// Two hand-written modes in a model in mm with both wings: a symmetric and an antisymmetric torsion mode
/// that do not move the elastic axis.
fn torsion_modes() -> Vec<F06Mode> {
    let mode = |number, left_sign: f64| {
        let at = |id: i64, t: f64| (id, [0.0, 0.0, 0.0, 0.0, t, 0.0]);
        F06Mode {
            number,
            frequency_hz: 6.0 + number as f64,
            generalised_mass: 2.0,
            vectors: vec![
                at(1, 0.0),
                at(2, 0.004),
                at(12, 0.004 * left_sign),
                (3, [0.0, 0.0, 0.0, 0.0, 0.01, 0.0]),
                (13, [0.0, 0.0, 0.0, 0.0, 0.01 * left_sign, 0.0]),
            ],
        }
    };
    vec![mode(1, 1.0), mode(2, -1.0)]
}

#[test]
fn twist_is_imported_in_radians_per_metre_with_its_sign_and_symmetry() {
    let map = [(1, 0.0), (2, 0.5), (3, 1.0)];
    let twist = |sign| Twist {
        axis: 1,
        sign,
        length_unit_m: 0.001,
    };
    let mut o = Options {
        source: "t".into(),
        mirror: vec![(1, 1), (2, 12), (3, 13)],
        twist: Some(twist(1.0)),
        ..Default::default()
    };
    let psi = |t: &toml::Table| -> Vec<f64> {
        t["modes"].as_array().unwrap()[0]["twist_rad_per_m"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_float().unwrap())
            .collect()
    };
    // R2 in rad per mm of modal coordinate: 0.01 is 10 rad per m
    let (sym, _) = flexible_table(&torsion_modes(), &map, &o).unwrap();
    assert_eq!(sym["modes"].as_array().unwrap().len(), 1);
    assert_eq!(psi(&sym), vec![0.0, 4.0, 10.0]);
    assert!(sym["modes"].as_array().unwrap()[0]["name"]
        .as_str()
        .unwrap()
        .starts_with("mode 1 "));
    o.antisymmetric = true;
    o.twist = Some(twist(-1.0));
    let (anti, _) = flexible_table(&torsion_modes(), &map, &o).unwrap();
    assert!(anti["modes"].as_array().unwrap()[0]["name"]
        .as_str()
        .unwrap()
        .starts_with("mode 2 "));
    assert_eq!(psi(&anti), vec![0.0, -4.0, -10.0]);
    // a model with the span along x: R1 is then the rotation about the span axis, with the same parity
    let along_x: Vec<F06Mode> = torsion_modes()
        .into_iter()
        .map(|mut m| {
            for v in &mut m.vectors {
                v.1.swap(3, 4);
            }
            m
        })
        .collect();
    o.antisymmetric = false;
    o.twist = Some(Twist {
        axis: 0,
        ..twist(1.0)
    });
    let (sym, _) = flexible_table(&along_x, &map, &o).unwrap();
    assert!(sym["modes"].as_array().unwrap()[0]["name"]
        .as_str()
        .unwrap()
        .starts_with("mode 1 "));
    assert_eq!(psi(&sym), vec![0.0, 4.0, 10.0]);
    // an axis about which nothing rotates is pointed out (here the modes move nothing else either)
    let mut bending = torsion_modes();
    for v in &mut bending[0].vectors {
        v.1[2] = v.1[4];
        v.1[4] = 0.0;
    }
    o.twist = Some(twist(1.0));
    let (_, notes) = flexible_table(&bending[..1], &map, &o).unwrap();
    assert!(notes.iter().any(|n| n.starts_with("WARNING: the twist")));
    // without --twist the modes move nothing on the elastic axis and are left out, as before
    o.twist = None;
    o.antisymmetric = false;
    assert!(flexible_table(&torsion_modes(), &map, &o).is_err());
    assert_eq!(Twist::parse_axis("-r2"), Some((1, -1.0)));
    assert_eq!(Twist::parse_axis("T3"), None);
    assert_eq!(Twist::parse_length_unit("in"), Some(0.0254));
}

#[test]
fn punch_scalar_points_with_continuation_lines_are_skipped() {
    // MSC Nastran punches up to six consecutive scalar points on a line and its -CONT- line
    let good = data("mystran_cantilever.pch");
    let scalar = format!(
        "{:<8}{:>10}       S{:>18}{:>18}{:>18}\n{:<24}{:>18}{:>18}{:>18}\n",
        "", 9001, "1.0E+00", "2.0E+00", "3.0E+00", "-CONT-", "4.0E+00", "5.0E+00", "6.0E+00"
    );
    let at = good.match_indices("$EIGENVALUE").nth(1).unwrap().0;
    let mut text = good.clone();
    text.insert_str(at, &scalar);
    text.push_str(&scalar);
    assert_eq!(
        parse_punch(&text, 1.0).unwrap(),
        parse_punch(&good, 1.0).unwrap()
    );
}

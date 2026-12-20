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
    let op2 = parse_op2(&bytes, 1.0).unwrap();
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
    let e = parse_op2(&[1, 2, 3], 1.0).unwrap_err().to_string();
    assert!(e.contains("OP2"), "{e}");
    assert!(parse_op2(&[], 1.0).is_err());
}

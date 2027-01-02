//! MSC Nastran punch and OP2 mode files against the F06 of the same run, for files that this repository does not
//! redistribute (their projects are LGPL or carry no licence). `scripts/fetch_nastran_modes.sh <empty directory>`
//! downloads them; then run
//! `ALDER_NASTRAN_DIR=<that directory> cargo test -p alder-core --test import_modes_external -- --ignored --nocapture`.
use alder_core::import::modes::*;

#[test]
#[ignore = "needs files fetched by scripts/fetch_nastran_modes.sh"]
fn punch_and_op2_agree_with_the_f06_of_the_same_run() {
    let dir = std::env::var("ALDER_NASTRAN_DIR").expect("set ALDER_NASTRAN_DIR");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "pch"))
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no .pch file in {dir}");
    let (mut punch_values, mut op2_values) = (0usize, 0usize);
    for pch in names {
        let text =
            |p: &std::path::Path| String::from_utf8_lossy(&std::fs::read(p).unwrap()).into_owned();
        let from_punch = parse_punch(&text(&pch), 1.0).unwrap();
        let op2 = pch.with_extension("op2");
        let op2 = op2
            .exists()
            .then(|| parse_op2(&std::fs::read(&op2).unwrap(), None).unwrap());
        // a run without DISPLACEMENT(PRINT) has no eigenvector tables in its F06
        let Ok(f06) = parse_f06(&text(&pch.with_extension("f06"))) else {
            let o = op2.unwrap_or_else(|| panic!("{}: nothing to compare with", pch.display()));
            op2_values += compare(&pch.display().to_string(), &from_punch, &o.modes);
            println!(
                "{}: {} modes agree with the OP2",
                pch.display(),
                from_punch.len()
            );
            continue;
        };
        punch_values += compare(&pch.display().to_string(), &from_punch, &f06);
        if let Some(o) = op2 {
            compare(&pch.display().to_string(), &o.modes, &f06);
            for (a, b) in o.modes.iter().zip(&f06) {
                if o.mass_from_file {
                    let (x, y) = (a.generalised_mass, b.generalised_mass);
                    assert!((x - y).abs() <= 1e-5 * y.abs(), "mass {x} {y}");
                }
            }
        }
        println!(
            "{}: {} of the {} modes of the F06 agree",
            pch.display(),
            from_punch.len(),
            f06.len()
        );
    }
    println!("{punch_values} punch components agree with the F06, {op2_values} with the OP2 of the same run");
}

/// The modes of `a` (punch or OP2) against those of the F06: same modes, grids, all six components.
fn compare(name: &str, a: &[F06Mode], f06: &[F06Mode]) -> usize {
    let mut n = 0;
    for a in a {
        // a punch file may hold only some of the modes that the run printed
        let b = f06.iter().find(|m| m.number == a.number);
        let b = b.unwrap_or_else(|| panic!("{name}: mode {} is not in the F06", a.number));
        // rigid-body modes are solver noise near 0 Hz
        assert!(
            (a.frequency_hz - b.frequency_hz).abs() <= 1e-5 * b.frequency_hz.abs() + 1e-3,
            "{name} mode {}: {} {} Hz",
            a.number,
            a.frequency_hz,
            b.frequency_hz
        );
        assert_eq!(a.vectors.len(), b.vectors.len(), "{name} mode {}", a.number);
        let largest = b
            .vectors
            .iter()
            .flat_map(|v| v.1)
            .fold(0.0_f64, |m, x| m.max(x.abs()));
        for (p, q) in a.vectors.iter().zip(&b.vectors) {
            assert_eq!(p.0, q.0, "{name} mode {}", a.number);
            for k in 0..6 {
                // the files print six or seven figures, and OP2 holds single precision
                assert!(
                    (p.1[k] - q.1[k]).abs() <= 2e-6 * largest,
                    "{name} mode {} grid {} component {}: {} against {}",
                    a.number,
                    p.0,
                    k + 1,
                    p.1[k],
                    q.1[k]
                );
                n += 1;
            }
        }
    }
    n
}

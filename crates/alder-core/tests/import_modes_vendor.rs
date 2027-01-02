//! Mode import from real MSC and NX Nastran output (`tests/data/pynastran/`, see its README). The expected
//! values are the ones printed in those files; pyNastran reads the same ones from the OP2 files.
use alder_core::import::modes::*;

fn path(name: &str) -> String {
    format!("{}/tests/data/pynastran/{name}", env!("CARGO_MANIFEST_DIR"))
}
fn text(name: &str) -> String {
    std::fs::read_to_string(path(name)).unwrap()
}
fn op2(name: &str, mass: Option<f64>) -> Op2Modes {
    parse_op2(&std::fs::read(path(name)).unwrap(), mass).unwrap()
}
fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * a.abs().max(b.abs()).max(1e-9)
}

#[test]
fn msc_f06_reads_every_mode_and_stops_at_the_constraint_forces() {
    let m = parse_f06(&text("msc_modes_excerpt.f06")).unwrap();
    assert_eq!(m.iter().map(|x| x.number).collect::<Vec<_>>(), [1, 2, 3]);
    for x in &m {
        // the SPC force tables that follow must not be read as displacements
        assert_eq!(x.vectors.len(), 25, "mode {}", x.number);
        assert!(x.vectors.iter().all(|v| v.1.iter().all(|c| c.abs() < 10.0)));
        assert_eq!(x.generalised_mass, 1.0);
    }
    assert!(close(m[2].frequency_hz, 125.7872, 1e-6));
    assert_eq!(m[0].vectors[0].1[2], -0.112975);
}

#[test]
fn msc_op2_agrees_with_the_f06_of_the_same_run() {
    let f06 = parse_f06(&text("msc_modes_excerpt.f06")).unwrap();
    let o = op2("msc_modes.op2", None);
    assert!(!o.mass_from_file, "this OP2 has no LAMA table");
    assert_eq!(o.modes.len(), f06.len());
    for (a, b) in o.modes.iter().zip(&f06) {
        assert_eq!(a.number, b.number);
        assert!(close(a.frequency_hz, b.frequency_hz, 1e-5), "{a:?}");
        assert_eq!(a.vectors.len(), b.vectors.len());
        for (p, q) in a.vectors.iter().zip(&b.vectors) {
            assert_eq!(p.0, q.0);
            for k in 0..6 {
                assert!((p.1[k] - q.1[k]).abs() < 1e-5, "grid {}", p.0);
            }
        }
    }
}

#[test]
fn nx_f06_keeps_the_first_mode() {
    let m = parse_f06(&text("nx_beam_modes_excerpt.f06")).unwrap();
    assert_eq!(m.len(), 10);
    assert_eq!(m[0].number, 1);
    assert!(close(m[0].frequency_hz, 456.6603, 1e-6));
    assert!(close(m[0].generalised_mass, 8.801022e-3, 1e-6));
    assert!(m.iter().all(|x| x.vectors.len() == 12));
}

#[test]
fn msc_op2_takes_the_generalised_mass_from_lama() {
    let o = op2("msc_beam_modes.op2", None);
    assert!(o.mass_from_file);
    assert_eq!(o.modes.len(), 10);
    assert!(close(o.modes[0].frequency_hz, 456.66, 1e-5));
    assert!(close(o.modes[0].generalised_mass, 8.7192e-3, 1e-4));
    assert!(close(o.modes[2].generalised_mass, 1.7141e-2, 1e-4));
    // the caller's value replaces the file's
    let given = op2("msc_beam_modes.op2", Some(2.0));
    assert!(!given.mass_from_file);
    assert!(given.modes.iter().all(|m| m.generalised_mass == 2.0));
}

/// Solvers split a long table over several records. Re-split a real one into three.
#[test]
fn op2_table_split_over_several_records() {
    let bytes = std::fs::read(path("msc_modes.op2")).unwrap();
    let mut recs: Vec<Vec<u8>> = Vec::new();
    let mut i = 0;
    while i + 8 <= bytes.len() {
        let n = i32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        recs.push(bytes[i + 4..i + 4 + n].to_vec());
        i += 8 + n;
    }
    let word = |n: usize| (n as i32).to_le_bytes().to_vec();
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut k = 0;
    let mut split = 0;
    while k < recs.len() {
        // a 25-grid table: its length record, then 200 words
        if recs[k] == word(200) && recs.get(k + 1).is_some_and(|r| r.len() == 800) {
            for part in [
                &recs[k + 1][..320],
                &recs[k + 1][320..640],
                &recs[k + 1][640..],
            ] {
                out.push(word(part.len() / 4));
                out.push(part.to_vec());
            }
            split += 1;
            k += 2;
        } else {
            out.push(recs[k].clone());
            k += 1;
        }
    }
    assert!(split >= 3);
    let mut file = Vec::new();
    for r in out {
        file.extend_from_slice(&(r.len() as i32).to_le_bytes());
        file.extend_from_slice(&r);
        file.extend_from_slice(&(r.len() as i32).to_le_bytes());
    }
    let whole = op2("msc_modes.op2", None).modes;
    assert_eq!(parse_op2(&file, None).unwrap().modes, whole);
}

/// A table that runs over a page repeats its title. SYNTHETIC page break inside the real mode 1 table.
#[test]
fn f06_table_continued_on_a_new_page() {
    let t = text("msc_modes_excerpt.f06");
    let title = t
        .lines()
        .position(|l| l.contains("R E A L   E I G E N V E C T O R"))
        .unwrap();
    let lines: Vec<&str> = t.lines().collect();
    let mut out: Vec<&str> = lines[..title + 13].to_vec();
    out.push("1    MSC.NASTRAN JOB          OCTOBER  19, 2015  MSC.NASTRAN  6/17/05   PAGE    99");
    out.extend_from_slice(&lines[title - 1..title + 3]);
    out.extend_from_slice(&lines[title + 13..]);
    assert_eq!(parse_f06(&out.join("\n")).unwrap(), parse_f06(&t).unwrap());
}

#[test]
fn two_subcases_in_one_f06_are_refused() {
    let t = text("msc_modes_excerpt.f06");
    let e = parse_f06(&format!("{t}\n{t}")).unwrap_err().to_string();
    assert!(e.contains("more than one subcase"), "{e}");
}

#[test]
fn msc_op2_rotations_follow_the_right_hand_rule() {
    // pyNastran's beam_modes model: a cantilever along x, grids 1 to 11 one unit apart, clamped at grid 1.
    // Bending in z turns the sections by -dw/dx about y, bending in y by +dv/dx about z, so the rotations
    // summed along the beam give the tip translation (a few per cent short of it: shear deflection).
    let modes = op2("msc_beam_modes.op2", None).modes;
    let mut checked = 0;
    for m in &modes[..2] {
        let v = |id: i64| m.vectors.iter().find(|v| v.0 == id).unwrap().1;
        for (translation, rotation, sign) in [(2, 4, -1.0), (1, 5, 1.0)] {
            let from_rotation: f64 = (1..11)
                .map(|g| sign * 0.5 * (v(g)[rotation] + v(g + 1)[rotation]))
                .sum();
            let tip = v(11)[translation];
            assert!(close(from_rotation, tip, 0.05), "{from_rotation} {tip}");
            checked += 1;
        }
    }
    assert_eq!(checked, 4);
}

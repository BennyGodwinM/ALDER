use alder_core::contract::Contract;
use alder_fea::{from_wing, nastran, Level, Options};

fn wing() -> alder_core::wing::WingLoads {
    let text = include_str!("../../../examples/light_twin_far23.toml");
    let c = Contract::from_toml_str(text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    alder_core::wing::compute(&c, &vn).unwrap()
}

#[test]
fn nodal_loads_reproduce_root_and_every_station_resultant() {
    let w = wing();
    for level in [Level::Limit, Level::Ultimate] {
        let m = from_wing(
            &w,
            &Options {
                level,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(m.sets.len(), w.cases.len());
        for (s, c) in m.sets.iter().zip(&w.cases) {
            let (f, mx, my) = s.sum_about_root(&m.nodes);
            let tol = |v: f64| 1e-6 * v.abs().max(1.0);
            assert!(
                (f - c.root.shear_n * m.factor).abs() < tol(f),
                "shear {}",
                c.label
            );
            assert!(
                (mx - c.root.mx_nm * m.factor).abs() < tol(mx),
                "mx {}",
                c.label
            );
            assert!(
                (my - c.root.my_nm * m.factor).abs() < tol(my),
                "my {}",
                c.label
            );
        }
    }
}

/// Resultant at each interior node, from the nodal loads outboard of it, equals the engine's.
#[test]
fn interior_node_resultants_match() {
    let w = wing();
    let m = from_wing(&w, &Options::default()).unwrap();
    let s = &m.sets[0];
    let c = &w.cases[0];
    for k in 1..m.nodes.len() - 1 {
        let (mut f, mut mx, mut my) = (0.0, 0.0, 0.0);
        for l in s.loads.iter().filter(|l| l.node > k) {
            let n = &m.nodes[l.node];
            f += l.fz_n;
            mx += l.fz_n * (n.y - m.nodes[k].y) + l.mx_nm;
            my += -l.fz_n * (n.x - m.nodes[k].x) + l.my_nm;
        }
        // find the station of node k
        let i = w
            .y_m
            .iter()
            .position(|y| (*y - m.nodes[k].y).abs() < 1e-12)
            .unwrap();
        let r = &c.stations[i];
        let tol = |v: f64| 1e-6 * v.abs().max(1.0);
        assert!((f - r.shear_n).abs() < tol(f));
        assert!((mx - r.mx_nm).abs() < tol(mx));
        assert!((my - r.my_nm).abs() < tol(my));
    }
}

/// Parse the written large-field cards back and re-sum them.
#[test]
fn bdf_text_round_trips_to_the_same_loads() {
    let w = wing();
    let m = from_wing(&w, &Options::default()).unwrap();
    let text = nastran::write(&m, &nastran::NastranOptions::default());
    let mut sum = vec![0.0f64; m.sets.len()];
    let lines: Vec<&str> = text.lines().collect();
    for (i, l) in lines.iter().enumerate() {
        if l.starts_with("FORCE*") {
            assert!(l.len() <= 72 && lines[i + 1].starts_with("*       "));
            let sid: u32 = l[8..24].trim().parse().unwrap();
            let f: f64 = l[56..72].trim().parse().unwrap();
            let n3: f64 = lines[i + 1][40..56].trim().parse().unwrap();
            assert_eq!(n3, 1.0);
            sum[(sid - 1) as usize] += f;
        }
    }
    for (s, k) in m.sets.iter().zip(sum) {
        assert!((s.root_shear_n - k).abs() < 1e-5 * k.abs().max(1.0));
    }
}

#[test]
fn every_format_carries_every_case_and_every_load() {
    use alder_fea::{render, Format};
    let w = wing();
    let m = from_wing(&w, &Options::default()).unwrap();
    let nz: usize = m
        .sets
        .iter()
        .flat_map(|s| &s.loads)
        .map(|l| {
            [l.fz_n, l.mx_nm, l.my_nm]
                .iter()
                .filter(|v| **v != 0.0)
                .count()
        })
        .sum();
    let cal = render(&m, Format::CalculixInp, false);
    assert_eq!(cal.matches("*STEP").count(), m.sets.len());
    let abq = render(&m, Format::AbaqusInp, false);
    assert_eq!(abq.matches("*Step,").count(), m.sets.len());
    let ans = render(&m, Format::AnsysApdl, false);
    assert_eq!(ans.matches("LSWRITE").count(), m.sets.len());
    assert_eq!(ans.lines().filter(|l| l.starts_with("F,")).count(), nz);
    let loads = |t: &str| {
        t.lines()
            .filter(|l| l.split(',').count() == 3 && l.starts_with("10"))
            .count()
    };
    assert_eq!(loads(&cal), nz);
    assert_eq!(loads(&abq), nz);
}

#[test]
fn fuselage_sets_are_in_equilibrium_and_carry_the_case_loads() {
    let text = include_str!("../../../examples/light_twin_gear_far23.toml");
    let c = Contract::from_toml_str(text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).ok();
    let f = alder_core::fuselage::compute(&c, &w, t.as_ref()).unwrap();
    let m = alder_fea::from_fuselage(&f, &Options::default()).unwrap();
    let vertical: Vec<_> = f.cases.iter().filter(|k| k.plane == "vertical").collect();
    assert_eq!(m.sets.len(), vertical.len());
    for (s, k) in m.sets.iter().zip(&vertical) {
        let (fz, _, my) = s.sum_about_root(&m.nodes);
        let scale: f64 = k
            .loads
            .iter()
            .map(|l| l.force_n.abs())
            .sum::<f64>()
            .max(1.0);
        assert!(fz.abs() < 1e-6 * scale, "force residual {fz}");
        // Moment residual is the case's own closure error, under 1 % of force times length.
        let len = f.x_tail_m - f.x_nose_m;
        assert!(my.abs() < 0.01 * scale * len, "moment residual {my}");
    }
    let bdf = nastran::write(&m, &nastran::NastranOptions::default());
    assert!(bdf.contains("FORCE*") && bdf.contains("fuselage"));
}

#[test]
fn tail_stick_carries_the_semi_span_load_with_the_chord_weighted_moment() {
    let text = include_str!("../../../examples/light_twin_far23.toml");
    let c = Contract::from_toml_str(text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).unwrap();
    let m = alder_fea::from_tail(&c, &t, w.ultimate_factor, &Options::default()).unwrap();
    let ht = c.surfaces.iter().find(|s| s.name == "htail").unwrap();
    let half = ht.span_m / 2.0;
    // Chord-weighted mean span position of a linearly tapered semi-span: integral c y / integral c.
    let l = ht.taper;
    let ybar = half * (1.0 + 2.0 * l) / (3.0 * (1.0 + l));
    for s in &m.sets {
        let (_, mx, _) = s.sum_about_root(&m.nodes);
        let moment_arm = if s.root_shear_n != 0.0 {
            mx / s.root_shear_n
        } else {
            0.0
        };
        assert!(
            (moment_arm - ybar).abs() < 1e-9 * half.max(1.0),
            "{} vs {}",
            moment_arm,
            ybar
        );
        let applied: f64 = s.loads.iter().map(|l| l.fz_n).sum();
        // The root node's share is on the fixed node, so the nodal loads add up to the stated semi-span load.
        assert!(
            (applied - s.root_shear_n).abs() <= 1e-9 * s.root_shear_n.abs().max(1.0),
            "{applied} vs {}",
            s.root_shear_n
        );
    }
    assert!(nastran::write(&m, &nastran::NastranOptions::default()).contains("FORCE*"));
}

#[test]
fn a_left_wing_that_differs_gets_its_own_load_sets() {
    let text = include_str!("../../../examples/light_twin_far23.toml");
    let mut c = Contract::from_toml_str(text).unwrap();
    let mut pod = c.mass.items[0].clone();
    pod.name = "pod".into();
    pod.spanwise = None;
    pod.mass_kg = 60.0;
    pod.position_m = [0.4, 3.5, 0.0];
    c.mass.items.push(pod);
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let m = from_wing(&w, &Options::default()).unwrap();
    let n = w.cases.len();
    // At n = 0 the point masses load neither wing, so those cases have one set only.
    let left: Vec<_> = w.cases.iter().filter(|k| k.sides().count() == 2).collect();
    assert!(!left.is_empty());
    assert_eq!(m.sets.len(), n + left.len());
    for (s, k) in m.sets[n..].iter().zip(left) {
        assert_eq!(s.label, format!("{} (left wing)", k.label));
        let (f, mx, _) = s.sum_about_root(&m.nodes);
        assert!((f - k.root_left.shear_n).abs() < 1e-6 * f.abs().max(1.0));
        assert!((mx - k.root_left.mx_nm).abs() < 1e-6 * mx.abs().max(1.0));
    }
    assert!(m.sets.windows(2).all(|p| p[1].id == p[0].id + 1));
}

/// The transport's n = 0 cases load the wing with nothing at all: their `LOAD =` must still name a
/// set that is in the deck.
#[test]
fn a_case_without_load_still_has_its_nastran_set() {
    let text = include_str!("../../../examples/transport_far25.toml");
    let c = Contract::from_toml_str(text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let m = from_wing(&w, &Options::default()).unwrap();
    assert!(m.sets.iter().any(|s| s
        .loads
        .iter()
        .all(|l| l.fz_n == 0.0 && l.mx_nm == 0.0 && l.my_nm == 0.0)));
    for f in [
        alder_fea::Format::NastranBdf,
        alder_fea::Format::OptiStructFem,
    ] {
        let problems = alder_fea::check::verify(&m, f, true);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

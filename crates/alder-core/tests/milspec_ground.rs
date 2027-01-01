use alder_core::contract::{Contract, GearType};
use alder_core::loading::full_load_first;
use alder_core::milspec_ground::{compute, towing_load_kips, MilGround};
use alder_core::units::G0;

fn transport() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

fn run(landing: Option<f64>) -> MilGround {
    compute(&transport(), landing).unwrap()
}

fn sum(g: &MilGround, label: &str, f: impl Fn(&alder_core::ground::LegLoad) -> f64) -> f64 {
    g.cases
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no case {label}"))
        .legs
        .iter()
        .map(f)
        .sum()
}

#[test]
fn figure_10_is_continuous_at_30_and_100_kips() {
    assert!((towing_load_kips(30.0) - 9.0).abs() < 1e-12);
    assert!((towing_load_kips(100.0) - 15.0).abs() < 1e-12);
    assert!((towing_load_kips(50.0) - (6.0 * 50.0 + 450.0) / 70.0).abs() < 1e-12);
    assert!((towing_load_kips(120.0) - 18.0).abs() < 1e-12);
}

#[test]
fn braked_roll_uses_1_2_at_landing_weight_and_1_0_at_maximum() {
    let g = run(Some(15000.0));
    let v = sum(&g, "two-point braked roll, landing weight", |l| {
        l.vertical_n
    });
    assert!((v - 1.2 * 15000.0 * G0).abs() < 1e-6);
    let d = sum(&g, "two-point braked roll, landing weight", |l| l.drag_n);
    assert!((d / v - 0.8).abs() < 1e-12);
    let vm = sum(&g, "three-point braked roll, maximum design weight", |l| {
        l.vertical_n
    });
    assert!((vm - g.weight_max_n).abs() < 1e-6);
}

#[test]
fn unsymmetrical_braking_balances_forces_and_moments() {
    let g = run(None);
    let k = g
        .cases
        .iter()
        .find(|c| c.label == "unsymmetrical braking, main left braked")
        .unwrap();
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    assert!((v - g.weight_max_n).abs() < 1e-6, "vertical sums to W");
    let s: f64 = k.legs.iter().map(|l| l.side_n).sum();
    assert!(s.abs() < 1e-6, "side loads sum to zero");
    let braked = &k.legs[0];
    assert!((braked.drag_n / braked.vertical_n - 0.8).abs() < 1e-12);
    let nose = k.legs.iter().find(|l| l.leg == "nose").unwrap();
    assert!(nose.side_n.abs() <= 0.8 * nose.vertical_n + 1e-9);
    assert!(nose.vertical_n > 0.0 && nose.side_n != 0.0);
}

#[test]
fn turning_has_equal_side_ratio_and_half_weight_in_total() {
    let g = run(None);
    let k = g
        .cases
        .iter()
        .find(|c| c.label.starts_with("turning"))
        .unwrap();
    let ratio = k.legs[0].side_n / k.legs[0].vertical_n;
    for l in &k.legs {
        assert!((l.side_n / l.vertical_n - ratio).abs() < 1e-12);
        assert_eq!(l.drag_n, 0.0);
    }
    let s: f64 = k.legs.iter().map(|l| l.side_n.abs()).sum();
    assert!((s - 0.5 * g.weight_max_n).abs() < 1e-6);
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    assert!((v - g.weight_max_n).abs() < 1e-6);
}

#[test]
fn taxiing_sums_to_two_and_three_weights() {
    let g = run(None);
    let v = sum(&g, "taxiing, sum of vertical loads 2 W", |l| l.vertical_n);
    assert!((v - 2.0 * g.weight_max_n).abs() < 1e-6);
    let n = sum(&g, "taxiing, nose gear 3 W", |l| l.vertical_n);
    assert!((n - 3.0 * g.weight_max_n).abs() < 1e-6);
}

#[test]
fn handling_loads_follow_tables_ii_and_iii() {
    let g = run(None);
    let h = |label: &str| g.handling.iter().find(|h| h.label == label).unwrap();
    let t = towing_load_kips(g.weight_max_n / G0 * 2.204_622_621_848_776 / 1000.0)
        * 1000.0
        * 4.448_221_615_260_5;
    assert!((h("tow condition 1").forward_n - 0.75 * t).abs() < 1e-6);
    assert!((h("tow condition 5").forward_n - t).abs() < 1e-6);
    let c9 = h("tow condition 9");
    assert!((c9.forward_n - 0.5 * t * 45f64.to_radians().cos()).abs() < 1e-6);
    assert!((h("normal hoisting").vertical_n - 2.0 * g.weight_max_n).abs() < 1e-6);
    let jm = h("jacking at main left");
    assert!((jm.vertical_n / 1.35 - jm.forward_n / 0.4).abs() < 1e-6);
}

#[test]
fn a_tail_wheel_gets_no_3_w_taxi_case() {
    // 3.12.4 prints the separate 3 W case for the nose gear.
    let mut c = transport();
    let gear = c.gear.as_mut().unwrap();
    gear.kind = GearType::Taildragger;
    gear.legs[0].position_m[0] = 16.0;
    gear.legs[1].position_m[0] = 7.0;
    gear.legs[2].position_m[0] = 7.0;
    let g = compute(&c, None).unwrap();
    let taxi: Vec<_> = g.cases.iter().filter(|k| k.clause == "3.12.4").collect();
    assert_eq!(taxi.len(), 1);
    assert!(
        (taxi[0].legs.iter().map(|l| l.vertical_n).sum::<f64>() - 2.0 * g.weight_max_n).abs()
            < 1e-6
    );
    assert!(g.assumptions.iter().any(|a| a.contains("tail-wheel")));
}

#[test]
fn turning_resultant_passes_through_an_off_centre_cg() {
    let mut c = transport();
    for item in &mut c.mass.items {
        item.position_m[1] += 0.2;
    }
    let cond = full_load_first(&c).into_iter().next().unwrap();
    assert!((cond.cg_m[1] - 0.2).abs() < 1e-9);
    let g = compute(&c, None).unwrap();
    let gear = c.gear.as_ref().unwrap();
    let turns: Vec<_> = g.cases.iter().filter(|k| k.clause == "3.12.2").collect();
    assert_eq!(turns.len(), 2);
    let height = cond.cg_m[2] - gear.legs[1].position_m[2];
    let mut side_sums = Vec::new();
    for k in turns {
        let (mut v, mut s, mut roll) = (0.0, 0.0, 0.0);
        for l in &k.legs {
            let y = gear
                .legs
                .iter()
                .find(|x| x.name == l.leg)
                .unwrap()
                .position_m[1];
            v += l.vertical_n;
            s += l.side_n;
            roll += (y - cond.cg_m[1]) * l.vertical_n + height * l.side_n;
        }
        assert!((v - g.weight_max_n).abs() < 1e-6);
        assert!(roll.abs() < 1e-6, "roll moment about the CG {roll}");
        side_sums.push(s.abs() / g.weight_max_n);
    }
    // The CG toward +y: the +y main carries more in either turn.
    let main = |k: usize, name: &str| {
        g.cases
            .iter()
            .filter(|k| k.clause == "3.12.2")
            .nth(k)
            .unwrap()
            .legs
            .iter()
            .find(|l| l.leg == name)
            .unwrap()
            .vertical_n
    };
    assert!(main(0, "main right") > main(1, "main left"));
    assert!(side_sums.iter().all(|&r| r <= 0.5 + 1e-12));
}

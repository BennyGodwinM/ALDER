//! MIL-A-8863C(AS) supplemental gear, arresting and catapult loads, Navy version.
//!
//! Clause text, Figure 3 and the formulas were read from the page images (printed pp. 5, 9, 16, 17, 21, 22, 28, 29).
//!
//! * 3.10.1.2.3 holdback tension `H = 1.65 (T + 5500 + 0.2 W) / cos(theta) + 0.06 R` and 3.10.1.2.4 minimum release load
//!   `R = 1.35 (T + 5500 + 0.2 W) / cos(theta)` (T: maximum thrust at sea level on a cold day with augmentation, W: maximum design
//!   weight, pounds in the specification, newtons here, theta: holdback angle at release). 3.10.1.4 horizontal catapult load factor
//!   `(tow force + horizontal thrust) / W`. Needs `--thrust-n`, `--holdback-deg`, `--tow-n` from your catapult data (MIL-STD-2066).
//! * 3.11.3.5 drift landing: each auxiliary gear half its maximum symmetrical vertical load with a 0.4 side load either way;
//!   mains half their maximum vertical load with 0.8 side inward on one and 0.6 outward on the other. The maximum symmetrical vertical
//!   load is the static share times the ground reaction factor `--n-ground` from your drop test.
//! * 3.11.3.9.1 arrested run with side load: side load 1.0 W either way with the aft hook force above 2 W (needs `--hook-n`).
//!   3.11.3.9.2 arrested run with brakes: vertical loads sum to 2 W, drag 0.8 of the vertical on each main but the sum not above W.
//! * 3.12.6 steering: static three-point, nose gear vertical with the torque `--steering-torque-nm` you give.
//! * 3.14.1.1(e) sudden extension: load factor 20.0 on each leg's unsprung mass.
//! * 3.14.3.2 unequal inflation: 60 % of a dual-wheel unit's load on one wheel; 3.14.3.3 flat tire landing: 60 % (45 % for carrier
//!   landings, `--carrier`) of the unit's landing load on a single wheel; 3.14.3.4 flat tire taxiing: 50 % of the 2 W taxi load on a
//!   single wheel. Needs `wheels = 2` on the leg. "Wheel loads ... applied to each wheel separately" is read as the reduced unit load
//!   on one wheel (the other being flat); stated in the output.
//!
//! Not computed: 3.8 servicing variations, 3.9 and 3.10.2 field roughness, 3.11.3.2 drop-test geometry, 3.11.3.3/3.11.3.4 engagement,
//! 3.11.3.6 deck reactions (Figures 3 to 7), 3.11.3.7 obstructions, 3.11.3.8 roll-out, 3.11.3.10 barricade, 3.12.5 frozen ski,
//! 3.14.1.2/3 retraction and braking in air, 3.14.2 hook dynamics, 3.14.4 skis, 3.14.5 tail bumpers, 3.14.6 occupant load factor.

use crate::contract::{Contract, GearType, Issue, Severity};
use crate::ground::{GroundCase, LegLoad};
use crate::loading::conditions;
use crate::milspec_ground::HandlingLoad;
use crate::units::G0;

const N_PER_LBF: f64 = 4.448_221_615_260_5;

#[derive(Clone, Debug, Default)]
pub struct GearInput {
    /// Ground reaction factor (vertical ground load / W) of the maximum symmetrical landing impact, from the drop test.
    pub n_ground: Option<f64>,
    pub steering_torque_nm: Option<f64>,
    pub hook_force_n: Option<f64>,
    pub carrier: bool,
    pub thrust_n: Option<f64>,
    pub holdback_deg: Option<f64>,
    pub tow_force_n: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WheelLoad {
    pub case: String,
    pub leg: String,
    pub clause: String,
    pub wheel_vertical_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MilGear {
    pub cases: Vec<GroundCase>,
    pub handling: Vec<HandlingLoad>,
    pub wheels: Vec<WheelLoad>,
    pub catapult: Vec<(String, f64, String)>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn warn(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn leg(name: &str, v: f64, d: f64, s: f64) -> LegLoad {
    LegLoad {
        leg: name.into(),
        vertical_n: v,
        drag_n: d,
        side_n: s,
    }
}

pub fn compute(c: &Contract, inp: &GearInput) -> Result<MilGear, Vec<Issue>> {
    let base = crate::milspec_ground::compute(c, None)?;
    let gear = c.gear.as_ref().expect("checked by milspec_ground");
    let cond = conditions(c).into_iter().next().expect("checked");
    let cgx = cond.cg_m[0];
    let w = cond.mass_kg * G0;
    let (aux, mains): (Vec<_>, Vec<_>) = match gear.kind {
        GearType::Tricycle => gear.legs.iter().partition(|l| l.position_m[0] < cgx),
        GearType::Taildragger => gear.legs.iter().partition(|l| l.position_m[0] > cgx),
        _ => (Vec::new(), gear.legs.iter().collect()),
    };
    let nm = mains.len() as f64;
    let xm = mains.iter().map(|l| l.position_m[0]).sum::<f64>() / nm;
    let (vr, vf) = match aux.first() {
        Some(f) => {
            let d = (f.position_m[0] - xm).abs();
            ((f.position_m[0] - cgx).abs() / d, (xm - cgx).abs() / d)
        }
        None => (1.0, 0.0),
    };
    let mut cases = Vec::new();
    let mut handling = Vec::new();
    let mut wheels = Vec::new();
    let mut issues = base.issues.clone();
    issues.retain(|i| i.path != "aircraft.max_landing_mass_kg");
    let mut assumptions = vec!["Navy (AS) version of MIL-A-8863C. Limit loads.".to_string()];
    // 3.11.3.5 drift landing.
    if let Some(ng) = inp.n_ground {
        let mut legs = Vec::new();
        for (i, m) in mains.iter().enumerate() {
            let half = 0.5 * ng * w * vr / nm;
            let toward_centre = if m.position_m[1] > 0.0 { -1.0 } else { 1.0 };
            let (mag, dir) = if i == 0 {
                (0.8, toward_centre)
            } else {
                (0.6, -toward_centre)
            };
            legs.push(leg(&m.name, half, 0.0, dir * mag * half));
        }
        cases.push(GroundCase {
            label: "drift landing, mains (0.8 inward / 0.6 outward)".into(),
            clause: "3.11.3.5".into(),
            legs,
        });
        if let Some(f) = aux.first() {
            let v = 0.5 * ng * w * vf;
            for (tag, s) in [("right", 1.0), ("left", -1.0)] {
                cases.push(GroundCase {
                    label: format!("drift landing, auxiliary gear, side {tag}"),
                    clause: "3.11.3.5".into(),
                    legs: vec![leg(&f.name, v, 0.0, s * 0.4 * v)],
                });
            }
        }
        assumptions.push("3.11.3.5: the maximum symmetrical vertical load of each gear is the static share times --n-ground (nose-gear dynamic braking and obstruction loads are not included).".into());
        // Flat tire landing and unequal inflation applied to the symmetrical landing load.
        let f = if inp.carrier { 0.45 } else { 0.60 };
        for l in &gear.legs {
            if l.wheels.unwrap_or(1) >= 2 {
                let unit = ng
                    * w
                    * if mains.iter().any(|m| m.name == l.name) {
                        vr / nm
                    } else {
                        vf
                    };
                wheels.push(WheelLoad {
                    case: "flat tire landing".into(),
                    leg: l.name.clone(),
                    clause: "3.14.3.3".into(),
                    wheel_vertical_n: f * unit,
                });
                wheels.push(WheelLoad {
                    case: "symmetrical landing, unequal inflation".into(),
                    leg: l.name.clone(),
                    clause: "3.14.3.2".into(),
                    wheel_vertical_n: 0.6 * unit,
                });
            }
        }
    } else {
        issues.push(warn(
            "--n-ground",
            "3.11.3.5 drift landing and the 3.14.3.2/3.14.3.3 landing wheel loads skipped: they need the maximum symmetrical landing load",
            "Pass --n-ground <ground reaction factor> from your drop test.",
        ));
    }
    // 3.11.3.9.1 and 3.11.3.9.2 arrested runs (carrier).
    match inp.hook_force_n {
        Some(h) if h > 2.0 * w => {
            for (tag, s) in [("right", 1.0), ("left", -1.0)] {
                handling.push(HandlingLoad {
                    label: format!("arrested run with side load, {tag}"),
                    clause: "3.11.3.9.1".into(),
                    point: "airplane (hook)".into(),
                    forward_n: -h,
                    lateral_n: s * w,
                    vertical_n: 0.0,
                    note: "wheels just clear of the deck; side load 1.0 W with the aft hook force above 2 W".into(),
                });
            }
        }
        Some(h) => assumptions.push(format!(
            "3.11.3.9.1: the hook force {h:.0} N does not exceed 2 W, so the 1.0 W side load does not apply."
        )),
        None => assumptions.push("3.11.3.9.1 arrested run with side load needs --hook-n (the upper boundary of the arresting force from MIL-STD-2066); not computed.".into()),
    }
    {
        let vm = 2.0 * w * vr / nm;
        let mut legs: Vec<LegLoad> = mains
            .iter()
            .map(|m| leg(&m.name, vm, (0.8 * vm).min(w / nm), 0.0))
            .collect();
        if let Some(f) = aux.first() {
            legs.push(leg(&f.name, 2.0 * w * vf, 0.0, 0.0));
        }
        cases.push(GroundCase {
            label: "arrested run with brakes".into(),
            clause: "3.11.3.9.2".into(),
            legs,
        });
    }
    // 3.12.6 steering.
    if let (Some(f), Some(t)) = (aux.first(), inp.steering_torque_nm) {
        handling.push(HandlingLoad {
            label: "steering, nose gear swiveled in all positions".into(),
            clause: "3.12.6".into(),
            point: f.name.clone(),
            forward_n: 0.0,
            lateral_n: 0.0,
            vertical_n: w * vf,
            note: format!("static vertical with a torque of {t:.0} N m about the swivel axis"),
        });
    } else if !aux.is_empty() {
        assumptions.push("3.12.6 steering needs --steering-torque-nm (maximum available steering torque); not computed.".into());
    }
    // 3.14.1.1(e) sudden extension.
    for l in &gear.legs {
        if let Some(m) = l.unsprung_mass_kg {
            handling.push(HandlingLoad {
                label: format!("sudden extension, {}", l.name),
                clause: "3.14.1.1(e)".into(),
                point: l.name.clone(),
                forward_n: 0.0,
                lateral_n: 0.0,
                vertical_n: 20.0 * m * G0,
                note: "load factor 20.0 on the unsprung mass".into(),
            });
        }
    }
    // 3.14.3.2 and 3.14.3.4 for the maneuvering cases and the taxi case.
    for k in &base.cases {
        for lg in &k.legs {
            let two = gear
                .legs
                .iter()
                .any(|g| g.name == lg.leg && g.wheels.unwrap_or(1) >= 2);
            if !two {
                continue;
            }
            if k.clause == "3.12.4" && k.label.contains("2 W") {
                wheels.push(WheelLoad {
                    case: "flat tire taxiing".into(),
                    leg: lg.leg.clone(),
                    clause: "3.14.3.4".into(),
                    wheel_vertical_n: 0.5 * lg.vertical_n,
                });
            }
            wheels.push(WheelLoad {
                case: format!("{}, unequal inflation", k.label),
                leg: lg.leg.clone(),
                clause: "3.14.3.2".into(),
                wheel_vertical_n: 0.6 * lg.vertical_n,
            });
        }
    }
    if !gear.legs.iter().any(|l| l.wheels.unwrap_or(1) >= 2) {
        assumptions
            .push("3.14.3: no leg has `wheels = 2`, so no dual-wheel cases are listed.".into());
    } else {
        assumptions.push("3.14.3: 60/40 inflation puts 0.6 of a dual unit's load on one wheel (the drift and turning exception for the inboard or outboard wheel is not applied, so these are upper values); the flat tire cases are read as the reduced unit load carried by one wheel.".into());
    }
    // Catapult.
    let mut catapult = Vec::new();
    if let (Some(t), Some(deg)) = (inp.thrust_n, inp.holdback_deg) {
        let th = deg.to_radians();
        let wlb = w / N_PER_LBF;
        let tlb = t / N_PER_LBF;
        let r = 1.35 * (tlb + 5500.0 + 0.2 * wlb) / th.cos();
        let h = 1.65 * (tlb + 5500.0 + 0.2 * wlb) / th.cos() + 0.06 * r;
        catapult.push((
            "minimum release load R, 3.10.1.2.4".into(),
            r * N_PER_LBF,
            "N".into(),
        ));
        catapult.push((
            "holdback tension H, 3.10.1.2.3".into(),
            h * N_PER_LBF,
            "N".into(),
        ));
        assumptions.push("3.10.1.2: the formulas are in pounds; ALDER converts T and W and returns newtons. W is the full-load weight (maximum design weight).".into());
    } else {
        assumptions.push("3.10.1.2 holdback and release loads need --thrust-n (maximum thrust, cold day, augmented) and --holdback-deg.".into());
    }
    if let Some(tow) = inp.tow_force_n {
        let hthrust = inp.thrust_n.unwrap_or(0.0);
        catapult.push((
            "catapult horizontal load factor, 3.10.1.4".into(),
            (tow + hthrust) / w,
            "g".into(),
        ));
        assumptions.push("3.10.1.4: (tow force + horizontal thrust) / W at the weight of the contract's full load; use the primary mission weight and your tow force at that weight. Airframe and mass-item design takes the factor from a flexible dynamic analysis.".into());
    }
    assumptions.push("Not computed: 3.8, 3.9, 3.10.2, 3.11.3.2 to 3.11.3.4, 3.11.3.6 to 3.11.3.8, 3.11.3.10, 3.12.5 frozen ski, 3.14.1.2 to 3.14.2, 3.14.4 to 3.14.6.".into());
    Ok(MilGear {
        cases,
        handling,
        wheels,
        catapult,
        assumptions,
        issues,
    })
}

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
//! Not computed in this module: 3.9 and 3.10.2 field roughness, 3.11.3.7 and 3.11.3.8 (`alder mil-field`); 3.8, 3.11.3.3,
//! 3.14.5.1 and 3.14.6 (`alder mil-supplement`); 3.11.3.2 (`mil-drop`), 3.10.1.1 and 3.11.3.6 deck reactions
//! (`mil-deck`), 3.11.3.10 barricade (`mil-barricade`), 3.14.1.2 and 3.14.1.3 (`mil-retract`), 3.14.2 hook sudden
//! extension (`mil-hook`), 3.14.4 skis (`mil-ski`), 3.14.5.2 (`mil-bumper`). Hook impact and bounce cannot be computed.

use crate::contract::{Contract, GearType, Issue, Severity};
use crate::ground::{GroundCase, LegLoad};
use crate::loading::full_load_first;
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
    /// Arresting hook point in contract axes (x aft, z up), m: 3.11.3.4 taxi-in engagement.
    pub hook_pos_m: Option<[f64; 2]>,
    /// Tail bumper contact point in contract axes (x aft, z up), m: 3.14.5.
    pub bumper_pos_m: Option<[f64; 2]>,
    /// The bumper is a skid or pad (drag coefficient 0.4, 3.14.5); otherwise a wheel (no drag assumed).
    pub bumper_skid: bool,
    /// Thrust per engine at -60 F, N: 3.12.5 frozen ski (user-supplied).
    pub thrust_cold_n: Option<f64>,
    /// Weight required for the primary mission, kg: 3.10.1.3 and 3.10.1.4.
    pub primary_mission_kg: Option<f64>,
    /// Radius of the arresting hook point, m: 3.11.3.9 lateral offset of the hook force.
    pub hook_radius_m: Option<f64>,
}

impl GearInput {
    /// The hook height and tail bumper point from the command-line values.
    pub fn set_points(
        &mut self,
        hook_z: Option<f64>,
        bumper_x: Option<f64>,
        bumper_z: Option<f64>,
    ) -> Result<(), String> {
        self.hook_pos_m = hook_z.map(|z| [0.0, z]);
        self.bumper_pos_m = match (bumper_x, bumper_z) {
            (Some(x), Some(z)) => Some([x, z]),
            (None, None) => None,
            _ => return Err("--bumper-x-m and --bumper-z-m go together".into()),
        };
        Ok(())
    }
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
    let cond = full_load_first(c).into_iter().next().expect("checked");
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
        // Each main takes the 0.8 inward and the 0.6 outward side load, so both sides lead in turn.
        for (tag, inward_right) in [("left main inward", false), ("right main inward", true)] {
            let legs = mains
                .iter()
                .map(|m| {
                    let half = 0.5 * ng * w * vr / nm;
                    let right = m.position_m[1] > 0.0;
                    let toward_centre = if right { -1.0 } else { 1.0 };
                    let (mag, dir) = if right == inward_right {
                        (0.8, toward_centre)
                    } else {
                        (0.6, -toward_centre)
                    };
                    leg(&m.name, half, 0.0, dir * mag * half)
                })
                .collect();
            cases.push(GroundCase {
                label: format!("drift landing, mains (0.8 inward / 0.6 outward), {tag}"),
                clause: "3.11.3.5".into(),
                legs,
            });
        }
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
    // 3.11.3.9 arresting: the hook force to either side of the hook point centreline.
    if let (Some(h), Some(r)) = (inp.hook_force_n, inp.hook_radius_m) {
        for (tag, s) in [("right", 1.0), ("left", -1.0)] {
            handling.push(HandlingLoad {
                label: format!("arresting, hook force offset {tag}"),
                clause: "3.11.3.9".into(),
                point: "hook point".into(),
                forward_n: -h,
                lateral_n: 0.0,
                vertical_n: 0.0,
                note: format!(
                    "applied {:.4} m {tag} of the hook centreline (half the point radius): moment {:.0} N m, whose reaction adds to the side load at the hook attachment",
                    0.5 * r,
                    s * h * 0.5 * r
                ),
            });
        }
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
            if k.clause == "3.12.4" {
                wheels.push(WheelLoad {
                    case: if k.label.contains("2 W") {
                        "flat tire taxiing".into()
                    } else {
                        "flat tire taxiing, auxiliary gear 3 W".into()
                    },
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
    // 3.11.3.4 taxi-in engagement: free-rolling wheels, horizontal aft hook force.
    match (inp.hook_pos_m, inp.hook_force_n, aux.first()) {
        (Some([_, zh]), Some(h), Some(f)) => {
            // Aft hook force below the CG pitches the nose down: load moves forward, onto a nose gear and off a
            // tail wheel. The signed wheelbase (positive for a nose gear) carries the direction.
            let dz = cond.cg_m[2] - zh;
            let shift = h * dz / (xm - f.position_m[0]);
            let aux_n = w * vf + shift;
            let main_total = w * vr - shift;
            let mut legs: Vec<LegLoad> = mains
                .iter()
                .map(|m| leg(&m.name, main_total.max(0.0) / nm, 0.0, 0.0))
                .collect();
            legs.push(leg(&f.name, aux_n.max(0.0), 0.0, 0.0));
            cases.push(GroundCase {
                label: "taxi-in engagement, three-point attitude".into(),
                clause: "3.11.3.4".into(),
                legs,
            });
            if aux_n < 0.0 || main_total < 0.0 {
                let lifted = if aux_n < 0.0 { "auxiliary" } else { "main" };
                issues.push(warn(
                    "--hook-n",
                    format!("3.11.3.4: the hook force lifts the {lifted} gear off the deck in the three-point attitude, so the airplane rotates and the static loads are not valid"),
                    "Check the hook position and force; use a rotational analysis for this case.",
                ));
            }
            assumptions.push("3.11.3.4: wheels roll freely (no gear drag), the hook force is horizontal at the hook height `--hook-z-m` and equals --hook-n; the pitching moment H x (CG height - hook height) moves load forward (onto a nose gear, off a tail wheel). The maximum tail-down attitude, the cable plane angle and the range of arresting forces (MIL-STD-2066) are not modelled: run this per boundary force.".into());
        }
        (None, Some(_), Some(_)) => assumptions.push(
            "3.11.3.4 taxi-in engagement needs --hook-z-m (hook height) as well as --hook-n; not computed.".into(),
        ),
        (_, None, Some(_)) => assumptions.push(
            "3.11.3.4 taxi-in engagement needs --hook-z-m (hook height) and --hook-n; not computed.".into(),
        ),
        _ => {}
    }
    // 3.14.3.2 and 3.14.3.3 also cover the other 3.11 landing cases computed here (drift is enveloped by the
    // symmetrical landing rows).
    let flat = if inp.carrier { 0.45 } else { 0.60 };
    for k in &cases {
        if k.clause != "3.11.3.4" && k.clause != "3.11.3.9.2" {
            continue;
        }
        for lg in &k.legs {
            let two = gear
                .legs
                .iter()
                .any(|g| g.name == lg.leg && g.wheels.unwrap_or(1) >= 2);
            if !two {
                continue;
            }
            for (what, clause, factor) in [
                ("flat tire", "3.14.3.3", flat),
                ("unequal inflation", "3.14.3.2", 0.6),
            ] {
                wheels.push(WheelLoad {
                    case: format!("{}, {what}", k.label),
                    leg: lg.leg.clone(),
                    clause: clause.into(),
                    wheel_vertical_n: factor * lg.vertical_n,
                });
            }
        }
    }
    // 3.14.5.3 tail bumper tipback and 3.14.5 combined load.
    if let Some([xb, zb]) = inp.bumper_pos_m {
        let mu_b = if inp.bumper_skid { 0.4 } else { 0.0 };
        let mu_m = 0.95;
        let xmz = mains.iter().map(|l| l.position_m[2]).sum::<f64>() / nm;
        // With bumper and mains both on the deck the airplane's attitude to the deck is that of the line joining them.
        let contact = (zb - xmz).atan2(xb - xm);
        let ground = match (gear.kind, aux.first()) {
            (GearType::Tricycle, Some(f)) => {
                crate::milspec_drop::ground_attitude_rad(f.position_m, xm, xmz)
            }
            _ => 0.0,
        };
        if xb <= xm || contact <= ground {
            issues.push(warn(
                "--bumper-x-m / --bumper-z-m",
                "3.14.5.3: the bumper is not aft of the main wheels and clear of the ground in the static attitude, so no tipback load is listed",
                "Check the bumper contact point and the gear positions.",
            ));
        } else {
            // Contract axes to deck axes (x aft along the deck, z normal to it).
            let rot = |x: f64, z: f64| {
                (
                    x * contact.cos() + z * contact.sin(),
                    -x * contact.sin() + z * contact.cos(),
                )
            };
            let (xc, zc) = rot(cgx, cond.cg_m[2]);
            let (xm_r, zm_r) = rot(xm, xmz);
            let (xb_r, zb_r) = rot(xb, zb);
            // Moments about the CG with friction acting forward at the contact points; gravity, inclined or not,
            // acts at the CG and has none.
            let am = (xm_r - xc) + mu_m * (zm_r - zc);
            let ab = (xb_r - xc) + mu_b * (zb_r - zc);
            for (tag, deg) in [("5 deg nose up", 5.0_f64), ("5 deg nose down", -5.0_f64)] {
                if (am - ab).abs() < 1e-9 {
                    continue;
                }
                // N_m + N_b = W cos(5 deg); N_m am + N_b ab = 0  =>  N_b = W cos(5 deg) am / (am - ab)
                let normal = w * deg.to_radians().cos();
                let nb = normal * am / (am - ab);
                let nmn = normal - nb;
                if nb < 0.0 || nmn < 0.0 {
                    assumptions.push(format!(
                        "3.14.5.3 ({tag}): the braking moment does not press the bumper onto the deck (bumper load {nb:.0} N), so no tipback load is listed."
                    ));
                    continue;
                }
                // Nose up, the along-deck gravity component pulls aft, with the backward roll.
                let decel = (mu_m * nmn + mu_b * nb) / w - deg.to_radians().sin();
                handling.push(HandlingLoad {
                    label: format!("tipback, brakes on, {tag}"),
                    clause: "3.14.5.3".into(),
                    point: "tail bumper".into(),
                    forward_n: mu_b * nb,
                    lateral_n: 0.2 * nb,
                    vertical_n: nb,
                    note: format!(
                        "mains {nmn:.0} N with friction 0.95, deceleration {decel:.2} g; drag mu {mu_b}; 0.2 side load per 3.14.5; vertical and drag normal to and along the deck"
                    ),
                });
            }
        }
        assumptions.push("3.14.5.3: quasi-static equilibrium at the full loading only, with the bumper and the (braked) main wheels on the deck (which fixes the attitude to the deck; struts and tires rigid), friction 0.95 at the mains, the deck inclined 5 degrees either way (deck normal load W cos 5), nose gear unloaded, thrust and pitch inertia neglected. The 5 kn speed only sets the sign of the friction; the rotation onto the bumper and its impact are not modelled, so a dynamic overshoot is not covered. Check your other critical weights and CGs. Bumper drag is 0.4 for a skid or pad (`--bumper-skid`), none for a wheel. 3.14.5.1 (landing) is `alder mil-supplement`, 3.14.5.2 over-rotation is `alder mil-bumper`.".into());
    }
    if inp.bumper_pos_m.is_none() {
        assumptions.push("3.14.5.3 tail bumper tipback needs --bumper-x-m and --bumper-z-m (contact point); not computed.".into());
    }
    // 3.12.5 frozen ski.
    if let Some(t) = inp.thrust_cold_n {
        let eng: Vec<_> = c.propulsion.iter().collect();
        for fixed in &gear.legs {
            let ys = fixed.position_m[1];
            let operating: Vec<_> = eng
                .iter()
                .filter(|e| e.position_m[1] * ys < 0.0 || ys.abs() < 1e-6)
                .collect();
            if operating.is_empty() {
                issues.push(warn(
                    "--thrust-cold-n",
                    format!(
                        "3.12.5: no engine is on the side opposite the {} ski, so no frozen-ski case is listed for it",
                        fixed.name
                    ),
                    "Assess this ski with the thrust your program takes for a fixed ski.",
                ));
                continue;
            }
            let tot = t * operating.len() as f64;
            let yav =
                operating.iter().map(|e| e.position_m[1]).sum::<f64>() / operating.len() as f64;
            let static_n = if aux.iter().any(|a| a.name == fixed.name) {
                w * vf
            } else {
                w * vr / nm
            };
            let moment = tot * (yav - ys);
            let others: Vec<_> = aux
                .iter()
                .chain(mains.iter())
                .filter(|l| l.name != fixed.name)
                .collect();
            let note = match (aux.first(), others.is_empty()) {
                (Some(f), false) if f.name != fixed.name => {
                    let arm = (f.position_m[0] - xm).abs();
                    format!(
                        "yaw moment {moment:.0} N m about the fixed ski's line is reacted by a side-load couple of about {:.0} N at the nose and the mains",
                        moment.abs() / arm
                    )
                }
                _ => format!("yaw moment {moment:.0} N m to be reacted by the other skis"),
            };
            handling.push(HandlingLoad {
                label: format!("frozen ski, {} fixed", fixed.name),
                clause: "3.12.5".into(),
                point: fixed.name.clone(),
                forward_n: -tot,
                lateral_n: 0.0,
                vertical_n: static_n,
                note,
            });
        }
        assumptions.push("3.12.5: three-point attitude, each ski alternately fixed, thrust per engine (`--thrust-cold-n`, -60 F, user-supplied) on the engines on the opposite side of the airplane (all engines for a centreline ski). The other skis are taken to give no drag, so the fixed ski carries all the thrust as drag; the ski torque about its own axis and the distribution of the side reaction are not computed.".into());
    } else if !gear.legs.is_empty() && !c.propulsion.is_empty() {
        assumptions.push("3.12.5 frozen ski (SKI airplanes) needs --thrust-cold-n (thrust per engine at -60 F); not computed.".into());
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
    if let Some(deg) = inp.holdback_deg {
        catapult.push((
            "holdback tension during tensioning, 3.10.1.2.2".into(),
            5500.0 * N_PER_LBF / deg.to_radians().cos(),
            "N".into(),
        ));
        assumptions.push("3.10.1.2.2: the 5,500 lb horizontal tensioning force is reacted by the holdback at --holdback-deg (give the tensioning attitude if it differs from release). 3.10.1.2.1 buffing puts H of 3.10.1.2.3 on the holdback fitting.".into());
    }
    if let Some(tow) = inp.tow_force_n {
        let hthrust = inp.thrust_n.unwrap_or(0.0);
        let pm = inp.primary_mission_kg.map_or(w, |m| m * G0);
        let n_max = (tow + hthrust) / pm;
        catapult.push((
            "catapult horizontal load factor, 3.10.1.4".into(),
            n_max,
            "g".into(),
        ));
        if inp.primary_mission_kg.is_some() {
            // 3.10.1.3: below the primary mission weight the tow force gives the same load factor.
            for k in crate::loading::conditions(c) {
                if k.mass_kg * G0 < pm - 1.0 {
                    catapult.push((
                        format!("tow force at '{}', 3.10.1.3", k.name),
                        (n_max * k.mass_kg * G0 - hthrust).max(0.0),
                        "N".into(),
                    ));
                }
            }
            assumptions.push("3.10.1.4: (tow force + horizontal thrust) / W at --primary-mission-kg; --tow-n is the tow force at that weight. 3.10.1.3: heavier loadings use the maximum attainable tow force, lighter ones the reduced force listed. Airframe and mass-item design takes the factor from a flexible dynamic analysis.".into());
        } else {
            assumptions.push("3.10.1.4: (tow force + horizontal thrust) / W at the weight of the contract's full load; give --primary-mission-kg and your tow force at that weight (also gives the 3.10.1.3 reduced tow forces). Airframe and mass-item design takes the factor from a flexible dynamic analysis.".into());
        }
    }
    if inp.tow_force_n.is_none() {
        assumptions.push(
            "3.10.1.4 catapult horizontal load factor needs --tow-n (tow force); not computed."
                .into(),
        );
    }
    assumptions.push("Not in this command: 3.8, 3.11.3.3, 3.14.5.1, 3.14.6 (mil-supplement), 3.11.3.2 (mil-drop), deck reactions (mil-deck), 3.11.3.10 (mil-barricade), 3.14.1.2 and 3.14.1.3 (mil-retract), 3.14.2 hook (mil-hook), 3.14.4 (mil-ski), 3.14.5.2 (mil-bumper), field roughness (mil-field). Hook impact and bounce cannot be computed.".into());
    Ok(MilGear {
        cases,
        handling,
        wheels,
        catapult,
        assumptions,
        issues,
    })
}

//! `alder mil-flight`: MIL-A-8861B(AS) 3.1.7, 3.1.12, 3.1.13 and 3.3.3.8.

use crate::{
    compute_vn, extract_limits, load_contract, print_issues, refuse_own_limits, usage_error,
    validate, MIL_CLASS,
};
use alder_core::contract::{CertBasis, SurfaceKind};
use alder_core::milspec_flight as f;
use alder_report::analyses::MilFlight;
use std::collections::BTreeMap;

const FLAGS: [&str; 13] = [
    "--relief-pa",
    "--valve-tol-pa",
    "--tab-area-m2",
    "--tab-cn-delta",
    "--tab-deflection-deg",
    "--sideslip-deg",
    "--speed-ms",
    "--fig1-a-m",
    "--fig1-b-m",
    "--fig1-c-m",
    "--htail-dihedral-deg",
    "--dsf-n",
    "--dsf-x-m",
];

/// Report why there is no result, on stderr and to `alder report`.
fn fail(e: &str) -> i32 {
    crate::collect::message(e);
    error_line!("Error: {e}");
    1
}

pub fn run(all_args: &[String]) -> i32 {
    refuse_own_limits("mil-flight", all_args);
    let (args, lim) = extract_limits(all_args);
    let mut path = None;
    let mut v: BTreeMap<&str, f64> = BTreeMap::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            if path.replace(a.as_str()).is_some() {
                usage_error(&format!("unknown argument '{a}'"));
            }
            continue;
        }
        let Some(flag) = FLAGS.iter().find(|x| *x == a) else {
            usage_error(&format!("unknown argument '{a}'"))
        };
        let x = it
            .next()
            .and_then(|x| x.parse::<f64>().ok())
            .filter(|x| x.is_finite())
            .unwrap_or_else(|| usage_error(&format!("{a} needs a number")));
        v.insert(flag, x);
    }
    let Some(path) = path else {
        usage_error("mil-flight needs a contract file")
    };
    // A group of flags is all or nothing.
    let group = |flags: &[&str]| -> bool {
        let n = flags.iter().filter(|x| v.contains_key(*x)).count();
        if n != 0 && n != flags.len() {
            usage_error(&format!("give all of {}", flags.join(", ")));
        }
        n != 0
    };
    let pressure = group(&["--relief-pa", "--valve-tol-pa"]);
    let tab = group(&["--tab-area-m2", "--tab-cn-delta", "--tab-deflection-deg"]);
    let slip = group(&[
        "--sideslip-deg",
        "--speed-ms",
        "--fig1-a-m",
        "--fig1-b-m",
        "--fig1-c-m",
    ]);
    let dsf = group(&["--dsf-n", "--dsf-x-m"]);
    if !slip && v.contains_key("--htail-dihedral-deg") {
        usage_error(
            "--htail-dihedral-deg applies with --sideslip-deg and the other sideslip flags only",
        );
    }
    let contract = match load_contract(path) {
        Ok(c) => c,
        Err(e) => {
            error_line!("Error: {e}");
            return 1;
        }
    };
    if print_issues(&validate(&contract)) > 0 {
        return 1;
    }
    let mut r = MilFlight::default();
    if pressure {
        r.pressure = f::pressurization(v["--relief-pa"], v["--valve-tol-pa"]).to_vec();
    }
    if tab {
        // q at the limit speed VL (= VD), sea-level density with the equivalent speed.
        let q = 0.5 * alder_core::atmosphere::RHO0 * contract.speeds.vd_eas_ms.powi(2);
        let load = q
            * v["--tab-area-m2"]
            * v["--tab-cn-delta"]
            * v["--tab-deflection-deg"].to_radians().abs();
        r.tab = Some((contract.speeds.vd_eas_ms, load));
    }
    let preset = MIL_CLASS.get().is_some();
    let no_points = "3.1.13 symmetrical cases need --mil-class (V-n points).";
    let same_x = "apply the same x to the pitch manoeuvre tail loads of `alder pitch` (0.5 where the point is a stall or buffet point).";
    if preset {
        if contract.aircraft.cert_basis != CertBasis::None {
            return fail("the MIL V-n points of 3.1.13 need cert_basis = \"none\" in the contract; drop --mil-class for the other clauses.");
        }
        let vn_wing = compute_vn(&contract, &lim, path)
            .and_then(|vn| alder_core::wing::compute(&contract, &vn).map(|w| (vn, w)));
        let (vn, wing) = match vn_wing {
            Ok(x) => x,
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        };
        r.tail = f::unsymmetrical_tail(&contract, &vn, &wing);
    }
    if slip {
        let Some(ht) = contract
            .surfaces
            .iter()
            .find(|s| s.kind == SurfaceKind::Htail)
        else {
            return fail("no horizontal tail. Add it to [[surfaces]] with kind \"htail\".");
        };
        let q = 0.5 * alder_core::atmosphere::RHO0 * v["--speed-ms"].powi(2);
        let dihedral = v
            .get("--htail-dihedral-deg")
            .copied()
            .unwrap_or(ht.dihedral_deg);
        let fig = f::Figure1 {
            a_m: v["--fig1-a-m"],
            b_m: v["--fig1-b-m"],
            c_m: v["--fig1-c-m"],
        };
        let m = f::sideslip_rolling_moment(
            q,
            ht.area_m2,
            ht.span_m,
            v["--sideslip-deg"],
            dihedral,
            fig,
        );
        r.sideslip = Some((v["--sideslip-deg"], v["--speed-ms"], m));
    }
    if dsf {
        r.side_force = match f::direct_side_force(&contract, v["--dsf-n"], v["--dsf-x-m"]) {
            Ok(s) => s,
            Err(e) => {
                print_issues(&[e]);
                return 1;
            }
        };
    }
    if crate::collect::active() {
        r.notes
            .push(if preset { same_x } else { no_points }.to_string());
        if preset {
            r.notes.push(alder_core::wing::body_moment_note(&contract));
        }
        let a = alder_report::analyses::mil_flight(&r);
        crate::collect::push(crate::with_inputs(a, all_args));
        return 0;
    }
    println!("MIL-A-8861B(AS) general flight clauses, limit (Navy version)");
    if pressure {
        println!("\n3.1.7 limit pressure differential, Pa (safety valve setting plus tolerance):");
        for (what, p) in &r.pressure {
            println!("  {p:>10.0}  {what}");
        }
    }
    if let Some((vd, load)) = r.tab {
        println!("\n3.1.12 tab load at VL {vd:.1} m/s EAS, surfaces neutral, fixed surface at zero incidence: +- {load:.0} N per tab (your CN-delta, per radian of tab deflection)");
    }
    if preset {
        println!("\n3.1.13 unsymmetrical horizontal tail: balancing loads, (1 + x) one side and (1 - x) the other (mirror too)");
        println!("loading,point,v_eas_ms,n,x,total_n,heavy_side_n,light_side_n");
        for r in &r.tail {
            println!(
                "\"{}\",{},{:.1},{:.2},{},{:.0},{:.0},{:.0}",
                r.condition,
                r.point,
                r.v_eas_ms,
                r.n,
                r.x,
                r.total_n,
                r.heavy_side_n,
                r.light_side_n
            );
        }
        eprintln!("note: {same_x}");
        eprintln!("note: {}", alder_core::wing::body_moment_note(&contract));
    } else {
        eprintln!("note: {no_points}");
    }
    if let Some((beta, speed, m)) = r.sideslip {
        println!("\n3.1.13 horizontal tail rolling moment in sideslip {beta} deg at {speed} m/s EAS: {:.0} N m (+3B/C), {:.0} N m (-3B/C); the printed sign is +-, take the larger magnitude", m[0], m[1]);
    }
    if dsf {
        println!("\n3.3.3.8 direct side force control (abrupt, side load factor not above {}), at all speeds to VH:", f::NY_MAX);
        println!(
            "loading,force_n,limited,ny_at_application,yaw_accel_rad_s2,balancing_fin_n,ny_balanced"
        );
        for s in &r.side_force {
            println!(
                "\"{}\",{:.0},{},{:.2},{:.3},{:.0},{:.2}",
                s.condition,
                s.force_n,
                if s.limited { "yes" } else { "no" },
                s.ny_abrupt,
                s.yaw_accel_rad_s2,
                s.fin_n,
                s.ny_balanced
            );
        }
    }
    0
}

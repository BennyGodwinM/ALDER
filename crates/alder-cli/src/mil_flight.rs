//! `alder mil-flight`: MIL-A-8861B(AS) 3.1.7, 3.1.12, 3.1.13 and 3.3.3.8.

use crate::{
    compute_vn, extract_limits, load_contract, print_issues, usage_error, validate, MIL_CLASS,
};
use alder_core::contract::{CertBasis, SurfaceKind};
use alder_core::milspec_flight as f;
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

pub fn run(args: &[String]) -> i32 {
    let (args, lim) = extract_limits(args);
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
    let contract = match load_contract(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return 1;
        }
    };
    if print_issues(&validate(&contract)) > 0 {
        return 1;
    }
    println!("MIL-A-8861B(AS) general flight clauses, limit (Navy version)");
    if pressure {
        println!("\n3.1.7 limit pressure differential, Pa (safety valve setting plus tolerance):");
        for (what, p) in f::pressurization(v["--relief-pa"], v["--valve-tol-pa"]) {
            println!("  {p:>10.0}  {what}");
        }
    }
    if tab {
        // q at the limit speed VL (= VD), sea-level density with the equivalent speed.
        let q = 0.5 * alder_core::atmosphere::RHO0 * contract.speeds.vd_eas_ms.powi(2);
        let load = q
            * v["--tab-area-m2"]
            * v["--tab-cn-delta"]
            * v["--tab-deflection-deg"].to_radians().abs();
        println!("\n3.1.12 tab load at VL {:.1} m/s EAS, surfaces neutral, fixed surface at zero incidence: +- {load:.0} N per tab (your CN-delta, per radian of tab deflection)", contract.speeds.vd_eas_ms);
    }
    if MIL_CLASS.get().is_some() {
        if contract.aircraft.cert_basis != CertBasis::None {
            eprintln!("Error: the MIL V-n points of 3.1.13 need cert_basis = \"none\" in the contract; drop --mil-class for the other clauses.");
            return 1;
        }
        let r = compute_vn(&contract, &lim, path)
            .and_then(|vn| alder_core::wing::compute(&contract, &vn).map(|w| (vn, w)));
        let (vn, wing) = match r {
            Ok(x) => x,
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        };
        println!("\n3.1.13 unsymmetrical horizontal tail: balancing loads, (1 + x) one side and (1 - x) the other (mirror too)");
        println!("loading,point,v_eas_ms,n,x,total_n,heavy_side_n,light_side_n");
        for r in f::unsymmetrical_tail(&contract, &vn, &wing) {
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
        eprintln!("note: apply the same x to the pitch manoeuvre tail loads of `alder pitch` (0.5 where the point is a stall or buffet point).");
    } else {
        eprintln!("note: 3.1.13 symmetrical cases need --mil-class (V-n points).");
    }
    if slip {
        let Some(ht) = contract
            .surfaces
            .iter()
            .find(|s| s.kind == SurfaceKind::Htail)
        else {
            eprintln!("Error: no horizontal tail. Add it to [[surfaces]] with kind \"htail\".");
            return 1;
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
        println!("\n3.1.13 horizontal tail rolling moment in sideslip {} deg at {} m/s EAS: {:.0} N m (+3B/C), {:.0} N m (-3B/C); the printed sign is +-, take the larger magnitude", v["--sideslip-deg"], v["--speed-ms"], m[0], m[1]);
    }
    if dsf {
        let r = match f::direct_side_force(&contract, v["--dsf-n"], v["--dsf-x-m"]) {
            Ok(r) => r,
            Err(e) => {
                print_issues(&[e]);
                return 1;
            }
        };
        println!("\n3.3.3.8 direct side force control (abrupt, side load factor not above {}), at all speeds to VH:", f::NY_MAX);
        println!(
            "loading,force_n,limited,ny_at_application,yaw_accel_rad_s2,balancing_fin_n,ny_balanced"
        );
        for s in r {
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

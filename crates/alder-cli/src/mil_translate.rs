//! `alder mil-translate`: MIL-A-8861B(AS) 3.2.2.2 vertical translation manoeuvre (DLC, vertical TVC).

use crate::{
    extract_limits, load_contract, print_issues, refuse_own_limits, usage_error, validate,
    MIL_BASIC_KG, MIL_CLASS,
};
use alder_core::milspec_translate as m;

pub fn run(args: &[String]) -> i32 {
    refuse_own_limits("mil-translate", args);
    let (args, _) = extract_limits(args);
    let mut ctl = m::Controls {
        ramp_s: m::T_APPLY_MAX_S,
        ..Default::default()
    };
    let mut path = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            if path.replace(a.as_str()).is_some() {
                usage_error(&format!("unknown argument '{a}'"));
            }
            continue;
        }
        let x = it
            .next()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|x| x.is_finite())
            .unwrap_or_else(|| usage_error(&format!("{a} needs a number")));
        match a.as_str() {
            "--dlc-dcl" => ctl.dlc_dcl_up = Some(x),
            "--dlc-dcl-down" => ctl.dlc_dcl_down = Some(x),
            "--dlc-x-m" => ctl.dlc_x_m = Some(x),
            "--tvc-n" => ctl.tvc_up_n = Some(x),
            "--tvc-down-n" => ctl.tvc_down_n = Some(x),
            "--tvc-x-m" => ctl.tvc_x_m = Some(x),
            "--ramp-s" => ctl.ramp_s = x,
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    let Some(path) = path else {
        usage_error("mil-translate needs a contract file")
    };
    if ctl.dlc_x_m.is_some() && ctl.dlc_dcl_up.is_none() && ctl.dlc_dcl_down.is_none() {
        usage_error("--dlc-x-m applies with --dlc-dcl or --dlc-dcl-down only");
    }
    if ctl.tvc_x_m.is_some() && ctl.tvc_up_n.is_none() && ctl.tvc_down_n.is_none() {
        usage_error("--tvc-x-m applies with --tvc-n or --tvc-down-n only");
    }
    let Some(class) = MIL_CLASS.get() else {
        usage_error("mil-translate needs --mil-class <VF|VT|VO|VU|VS|VP>")
    };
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
    let r = match m::compute_mil(&contract, &ctl, class, MIL_BASIC_KG.get()) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    print_issues(&r.issues);
    if crate::collect::active() {
        let mut a = alder_report::analyses::mil_translate(&r);
        a.inputs
            .push(("--mil-class".into(), format!("{class:?}").to_uppercase()));
        if let Some(b) = MIL_BASIC_KG.get() {
            a.inputs.push(("--mil-basic-kg".into(), format!("{b} kg")));
        }
        for (name, v, unit) in [
            ("--dlc-dcl", ctl.dlc_dcl_up, ""),
            ("--dlc-dcl-down", ctl.dlc_dcl_down, ""),
            ("--dlc-x-m", ctl.dlc_x_m, " m"),
            ("--tvc-n", ctl.tvc_up_n, " N"),
            ("--tvc-down-n", ctl.tvc_down_n, " N"),
            ("--tvc-x-m", ctl.tvc_x_m, " m"),
            ("--ramp-s", Some(ctl.ramp_s), " s"),
        ] {
            if let Some(v) = v {
                a.inputs.push((name.into(), format!("{v}{unit}")));
            }
        }
        crate::collect::push(a);
        return 0;
    }
    println!("MIL-A-8861B(AS) 3.2.2.2 vertical translation manoeuvre (ESTIMATE: heave only, pitch held by the tail, ramp control)");
    println!("\n  condition                    speed  V m/s  control       DLC N      TVC N    tail N  moment Nm  dn instant  dn ramp  n peak  n design  note");
    for k in &r.cases {
        let mut note = Vec::new();
        if k.capped {
            note.push("capped at design n");
        }
        if k.beyond_lift {
            note.push("lift beyond K CNmax");
        }
        println!(
            "  {:<28} {:<5} {:>6.1}  {:<12}{:>8.0} {:>10.0} {:>9} {:>10.0} {:>11.3} {:>8.3} {:>7.2} {:>9.2}  {}",
            k.condition,
            k.speed,
            k.v_eas_ms,
            k.control,
            k.dlc_force_n,
            k.tvc_force_n,
            k.tail_load_n
                .map_or_else(|| "-".into(), |t| format!("{t:.0}")),
            k.moment_nm,
            k.dn_instant,
            k.dn_ramp,
            k.n_peak,
            k.n_design,
            note.join(", ")
        );
    }
    for a in &r.assumptions {
        println!("\nAssumption: {a}");
    }
    0
}

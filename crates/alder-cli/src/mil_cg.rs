//! `alder mil-cg`: design CG positions (MIL-A-8861B(AS) 3.1.2, MIL-A-8863C(AS) 3.2) and store asymmetry.

use crate::{load_contract, print_issues, usage_error, validate};
use alder_core::{milspec_cg as cg, milspec_stores};

pub fn run(args: &[String]) -> i32 {
    let mut inp = cg::Input::default();
    let (mut path, mut stores) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            if path.replace(a.as_str()).is_some() {
                usage_error(&format!("unknown argument '{a}'"));
            }
            continue;
        }
        let v = it
            .next()
            .unwrap_or_else(|| usage_error(&format!("{a} needs a value")));
        let num = || {
            v.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .unwrap_or_else(|| usage_error(&format!("{a} needs a number, not '{v}'")))
        };
        match a.as_str() {
            "--cg-fwd-m" => inp.cg_fwd_m = Some(num()),
            "--cg-aft-m" => inp.cg_aft_m = Some(num()),
            "--mac-m" => inp.mac_m = Some(num()),
            "--stores" => stores = Some(v.clone()),
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    let Some(path) = path else {
        usage_error("mil-cg needs a contract file")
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
    let stores = match stores.map(|p| {
        std::fs::read_to_string(&p)
            .map_err(|e| format!("could not read '{p}': {e}. Check the path."))
            .and_then(|t| milspec_stores::parse(&t))
    }) {
        Some(Err(e)) => {
            crate::collect::message(&e);
            error_line!("Error: {e}");
            return 1;
        }
        s => s.and_then(Result::ok),
    };
    inp.stores = stores.as_ref();
    let r = match cg::compute(&contract, &inp) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let notes = [
        "actual CG positions are those of the contract's loading conditions unless given; they must cover every practical distribution of useful load, attitude, fuel sequence and flexibility, including 8863C 3.2a (maximum internal fuel with stations empty and other useful load removed).",
        "8863C 3.2c prints 15 % MAC where 8861B prints 1.5 %; confirm with the procuring activity which applies.",
    ]
    .map(String::from);
    if crate::collect::active() {
        let a = alder_report::analyses::mil_cg(&r, &notes);
        crate::collect::push(crate::with_inputs(a, args));
        return 0;
    }
    println!("MIL design centre of gravity positions (Navy versions), x in the contract frame (aft positive)");
    println!(
        "MAC {:.4} m; actual CG {:.4} to {:.4} m",
        r.mac_m, r.actual_fwd_m, r.actual_aft_m
    );
    println!("\nclause,tolerance_m,design_forward_m,design_aft_m");
    for l in &r.limits {
        println!(
            "\"{}\",{:.4},{:.4},{:.4}",
            l.clause, l.tolerance_m, l.design_fwd_m, l.design_aft_m
        );
    }
    println!(
        "\n8861B 3.1.2.1 ballast support structure: a further {:.4} m (1.0 % MAC) on each end",
        r.ballast_m
    );
    if let Some(a) = &r.asymmetry {
        println!("\n8863C 3.2b asymmetric stores, rolling moment at 1 g (one side):");
        println!(
            "  1.2 x largest single station ({}): {:.0} N m",
            a.station,
            1.2 * a.single_station_nm
        );
        println!(
            "  one side fully loaded: {:.0} N m\n  required (the lesser): {:.0} N m",
            a.one_side_nm, a.required_nm
        );
    } else {
        println!("\n8863C 3.2b asymmetric stores: give --stores <stores.toml> with the stations.");
    }
    for n in &notes {
        eprintln!("note: {n}");
    }
    0
}

//! `alder mil-gust`: MIL-A-8861B(AS) 3.5 gust loads.

use crate::{
    compute_vn, extract_limits, load_contract, print_issues, refuse_own_limits, usage_error,
    validate, MIL_BASIC_KG, MIL_CLASS,
};
use alder_core::milspec_gust as g;
use std::fmt::Write;

pub fn run(all_args: &[String]) -> i32 {
    refuse_own_limits("mil-gust", all_args);
    let (args, lim) = extract_limits(all_args);
    let mut inp = g::Input {
        altitudes_m: Vec::new(),
        mcrit: None,
        htail_slope: None,
        vtail_slope: None,
        downwash: None,
        low_altitude_n_labs: None,
        vad_ms: None,
        extended_slope: None,
    };
    let (mut path, mut csv) = (None, None);
    let mut low = false;
    let mut labs = 0.0;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            if path.replace(a.as_str()).is_some() {
                usage_error(&format!("unknown argument '{a}'"));
            }
            continue;
        }
        if a == "--low-altitude" {
            low = true;
            continue;
        }
        let v = it
            .next()
            .unwrap_or_else(|| usage_error(&format!("{a} needs a value")));
        if a == "--csv" {
            csv = Some(v.clone());
            continue;
        }
        let x = v
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .unwrap_or_else(|| usage_error(&format!("{a} needs a number, not '{v}'")));
        match a.as_str() {
            "--altitude-m" => inp.altitudes_m.push(x),
            "--mcrit" => inp.mcrit = Some(x),
            "--htail-slope" => inp.htail_slope = Some(x),
            "--vtail-slope" => inp.vtail_slope = Some(x),
            "--downwash" => inp.downwash = Some(x),
            "--n-labs" => {
                labs = x;
                low = true;
            }
            "--vad-ms" => inp.vad_ms = Some(x),
            "--extended-slope" => inp.extended_slope = Some(x),
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    let Some(path) = path else {
        usage_error("mil-gust needs a contract file")
    };
    let Some(class) = MIL_CLASS.get() else {
        usage_error("mil-gust needs --mil-class <VF|VT|VO|VU|VS|VP>")
    };
    inp.low_altitude_n_labs = low.then_some(labs);
    if inp.altitudes_m.is_empty() {
        inp.altitudes_m = vec![0.0, 6096.0];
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
    // The wing pitching moment for the balancing tail load comes from the preset wing loads.
    let wing =
        compute_vn(&contract, &lim, path).and_then(|vn| alder_core::wing::compute(&contract, &vn));
    let wing = match wing {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let basic = MIL_BASIC_KG.get().unwrap_or(contract.aircraft.mtow_kg);
    let n_design = move |m: f64| alder_core::milspec::limits_at_mass(class, basic, m).n_pos;
    let rows = match g::compute(&contract, &wing, &n_design, &inp) {
        Ok(r) => r,
        Err(e) => {
            print_issues(&[e]);
            return 1;
        }
    };
    let envelope: Vec<(f64, f64, f64)> = inp
        .altitudes_m
        .iter()
        .map(|&h| {
            let ft = h / 0.3048;
            (h, g::design_envelope_fps(ft), g::scale_of_turbulence_ft(ft))
        })
        .collect();
    let notes = [
        "Kw, lift slopes (Helmbold for the tails unless given), downwash and the clean wing slope at VLF are inputs or estimates; give --mcrit, --htail-slope, --vtail-slope, --downwash and --extended-slope from your aerodynamic data.",
        "A of `alder turbulence` uses L = 2500 ft, so it matches 3.5.2.2 above 2500 ft only. Not computed: 3.5.2.1 rational probability analysis (needs publication SEG TDR 67-28 and mission profiles) and 3.5.2.4 low level contour operations (SEG-TR-65-04).",
    ]
    .map(String::from);
    let mut notes = notes.to_vec();
    notes.push(alder_core::wing::body_moment_note(&contract));
    notes.push(format!(
        "{} Slopes given by --htail-slope, --vtail-slope or --extended-slope are taken as low-speed values and corrected the same way.",
        alder_core::flight_effects::slope_note(&contract, "the gust formulas")
    ));
    if crate::collect::active() {
        let a = alder_report::analyses::mil_gust(class.name(), &rows, &envelope, &notes);
        crate::collect::push(crate::with_inputs(a, all_args));
        return 0;
    }
    let opt = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.0}"));
    let mut t = String::from("clause,loading,speed,altitude_m,v_eas_ms,ude_fps,mach,kw,n_up,n_down,htail_balance_n,htail_gust_n,vtail_gust_n\n");
    for r in &rows {
        let _ = writeln!(
            t,
            "{},\"{}\",{},{:.0},{:.1},{:.1},{:.3},{:.3},{:.2},{:.2},{},{},{}",
            r.clause,
            r.condition,
            r.speed,
            r.altitude_m,
            r.v_eas_ms,
            r.ude_fps,
            r.mach,
            r.kw,
            r.n_up,
            r.n_down,
            opt(r.htail_balance_n),
            opt(r.htail_gust_n),
            opt(r.vtail_gust_n)
        );
    }
    println!("MIL-A-8861B(AS) 3.5.1 discrete gust, limit loads (Navy version), class {}; tail gust loads act either way and add to the 1 g balancing load", class.name());
    match csv {
        Some(out) => {
            if let Err(e) = std::fs::write(&out, t) {
                error_line!("Error: could not write '{out}': {e}. Check the folder exists.");
                return 1;
            }
            println!("{} rows written to {out}", rows.len());
        }
        None => print!("\n{t}"),
    }
    println!("\n3.5.2.2 design envelope at VH: limit increment = (Yd/A) x A, A from a dynamic analysis with the von Karman spectrum of 3.5.2.3");
    println!("altitude_m,yd_over_a_fps_tas,scale_l_ft");
    for (h, yd_over_a, scale) in envelope {
        println!("{h:.0},{yd_over_a:.1},{scale:.0}");
    }
    for n in &notes {
        eprintln!("note: {n}");
    }
    0
}

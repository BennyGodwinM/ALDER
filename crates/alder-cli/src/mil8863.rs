//! Commands for the MIL-A-8863C(AS) clauses with figures, ski, barricade, drop-test, retraction, hook and tail-bumper
//! data: `mil-deck`, `mil-ski`, `mil-barricade`, `mil-drop`, `mil-retract`, `mil-hook`, `mil-bumper`.

use std::collections::BTreeMap;

use alder_core::contract::{validate, Contract};
use alder_core::{
    milspec_barricade, milspec_bumper, milspec_deck, milspec_drop, milspec_hook, milspec_retract,
    milspec_ski,
};

use crate::{load_contract, print_issues, usage_error};

/// Parsed `--flag value` pairs and switches.
struct Flags(BTreeMap<String, Vec<String>>);

impl Flags {
    fn parse(args: &[String], values: &[&str], switches: &[&str]) -> Self {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if switches.contains(&a.as_str()) {
                m.entry(a.clone()).or_default();
            } else if values.contains(&a.as_str()) {
                let v = it
                    .next()
                    .unwrap_or_else(|| usage_error(&format!("{a} needs a value")));
                m.entry(a.clone()).or_default().push(v.clone());
            } else {
                usage_error(&format!("unknown argument '{a}'"));
            }
        }
        Self(m)
    }

    fn has(&self, flag: &str) -> bool {
        self.0.contains_key(flag)
    }

    fn text(&self, flag: &str) -> Option<&str> {
        self.0.get(flag).and_then(|v| v.last()).map(String::as_str)
    }

    fn num(&self, flag: &str) -> Option<f64> {
        self.text(flag).map(|v| number(flag, v))
    }

    /// The values of the required flags, or a usage error naming every missing one.
    fn require<const N: usize>(&self, command: &str, flags: [&str; N]) -> [f64; N] {
        let missing: Vec<&str> = flags.iter().copied().filter(|f| !self.has(f)).collect();
        if !missing.is_empty() {
            usage_error(&format!("{command} needs {}", missing.join(", ")));
        }
        flags.map(|f| self.num(f).expect("checked above"))
    }
}

fn number(flag: &str, v: &str) -> f64 {
    v.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .unwrap_or_else(|| usage_error(&format!("{flag} needs a number, got '{v}'")))
}

fn fail(e: &str) -> i32 {
    crate::collect::message(e);
    error_line!("Error: {e}");
    1
}

/// Load and validate a contract; `Err` is the exit code.
fn contract(path: &str) -> Result<Contract, i32> {
    let c = load_contract(path).map_err(|e| fail(&e))?;
    if print_issues(&validate(&c)) > 0 {
        return Err(1);
    }
    Ok(c)
}

/// Push a result to `alder report`, with the values the command line gave.
fn report(a: alder_report::Analysis, args: &[String]) -> i32 {
    crate::collect::push(crate::with_inputs(a, args));
    0
}

fn notes(lines: &[String]) {
    for a in lines {
        eprintln!("note: {a}");
    }
}

/// `alder mil-deck`: allowable deck reactions, Figures 2, 3, 5, 6 and 7.
pub fn deck(args: &[String]) -> i32 {
    use milspec_deck as d;
    let f = Flags::parse(
        args,
        &[
            "--area",
            "--rated-load-n",
            "--tire-pa",
            "--rated-tire-pa",
            "--dual-spacing-m",
            "--load-n",
        ],
        &[],
    );
    let area = f
        .text("--area")
        .and_then(d::DeckArea::parse)
        .unwrap_or_else(|| usage_error("--area is catapult, carrier or amphibious"));
    let [rated, p, r] = f.require(
        "mil-deck",
        ["--rated-load-n", "--tire-pa", "--rated-tire-pa"],
    );
    let loads: Vec<(String, f64)> =
        f.0.get("--load-n")
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let (name, value) = match v.split_once('=') {
                    Some((n, x)) => (n.to_string(), x),
                    None => (format!("load {}", i + 1), v.as_str()),
                };
                let x = number("--load-n", value);
                if x < 0.0 {
                    usage_error("--load-n must not be negative");
                }
                (name, x)
            })
            .collect();
    let tire = d::Tire {
        rated_load_n: rated,
        pressure_pa: p,
        rated_pressure_pa: r,
    };
    let a = match d::allowable(area, tire, f.num("--dual-spacing-m")) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    let kips = |n: f64| n / d::N_PER_LBF / 1000.0;
    let no_load = "no gear load given: pass --load-n [name=]N (the maximum vertical load of one gear unit from your analysis) to check it.";
    let digitised = "values are read from the drawn nomogram and curves (reading precision about 0.3 kips and 0.005 in Ke); the gear loads of the catapult and landing conditions are yours, ALDER does not compute them.";
    if crate::collect::active() {
        let checked: Vec<(String, f64, bool)> = loads
            .iter()
            .map(|(name, load)| (name.clone(), *load, *load <= a.allowable_n))
            .collect();
        let mut lines = vec![digitised.to_string()];
        if loads.is_empty() {
            lines.push(no_load.into());
        }
        return report(alder_report::analyses::mil_deck(&a, &checked, &lines), args);
    }
    println!(
        "MIL-A-8863C(AS) {} allowable deck reaction per landing gear unit, {} (DIGITISED from the figures)",
        area.clause(),
        area.figures()
    );
    println!("  K = {:.3}   C = K P/p = {:.1}", a.k, a.c);
    println!(
        "  single wheel: {:.1} kips = {:.0} N",
        kips(a.single_n),
        a.single_n
    );
    if let Some((spacing, ke)) = a.dual {
        println!("  dual wheels at {spacing:.1} in: Ke = {ke:.3}");
    }
    println!(
        "  allowable: {:.1} kips = {:.0} N",
        kips(a.allowable_n),
        a.allowable_n
    );
    let mut failed = false;
    for (name, load) in &loads {
        let ok = *load <= a.allowable_n;
        failed |= !ok;
        println!(
            "  {}: {name} = {load:.0} N against {:.0} N ({:.0} %)",
            if ok { "PASS" } else { "FAIL" },
            a.allowable_n,
            100.0 * load / a.allowable_n
        );
    }
    if loads.is_empty() {
        eprintln!("note: {no_load}");
    }
    eprintln!("note: {digitised}");
    i32::from(failed)
}

/// `alder mil-ski`: 3.14.4 ski load distributions.
pub fn ski(args: &[String]) -> i32 {
    use milspec_ski as s;
    let f = Flags::parse(
        args,
        &[
            "--vertical-n",
            "--drag-n",
            "--side-n",
            "--length-m",
            "--width-m",
            "--pivot-m",
            "--treadwise-ratio",
        ],
        &[],
    );
    let [length, width] = f.require("mil-ski", ["--length-m", "--width-m"]);
    if length <= 0.0 || width <= 0.0 {
        usage_error("--length-m and --width-m must be positive");
    }
    let pivot = f.num("--pivot-m").unwrap_or(0.5 * length);
    let ratio = f.num("--treadwise-ratio").unwrap_or(s::DEFAULT_RATIO);
    if ratio != 2.0 && ratio != 3.0 {
        usage_error("--treadwise-ratio is 2 (Figure 12) or 3 (3.14.4(b) text, rolled landings)");
    }
    let loads: Vec<(&str, f64, &str)> = [
        ("vertical", "--vertical-n", "pitch"),
        ("drag", "--drag-n", ""),
        ("side", "--side-n", "yaw"),
    ]
    .into_iter()
    .filter_map(|(name, flag, axis)| f.num(flag).map(|v| (name, v, axis)))
    .collect();
    if loads.is_empty() {
        usage_error("mil-ski needs at least one of --vertical-n, --drag-n, --side-n");
    }
    let off = s::treadwise_offset_m(ratio, width);
    let factor = 2.0 * ratio / (ratio + 1.0);
    let lines = [
        format!("Figure 12 shows 2P to P; the 3.14.4(b) text says that for rolled landings it shall be 3 to 1, and refers the other treadwise distributions to Figure 11 (a lengthwise figure). ALDER uses {ratio:.0} to 1{}.", if f.has("--treadwise-ratio") { " (your --treadwise-ratio)" } else { " by default, the more severe; --treadwise-ratio 2 follows Figure 12" }),
        "peak pressure is the peak line load over the width times 2k/(k+1) for the k to 1 treadwise ratio. The figure does not say which end of the ski is forward. For skis with tines apply the side load distribution to either tine (3.14.4(a)). The specified total loads are yours (3.11, 3.12).".to_string(),
    ];
    if crate::collect::active() {
        let loads: Vec<alder_report::analyses::SkiLoad> = loads
            .iter()
            .map(|&(name, load, axis)| alder_report::analyses::SkiLoad {
                name,
                load_n: load,
                axis,
                shapes: s::distributions(load, length, width, pivot, ratio),
                treadwise: match name {
                    "side" => (
                        format!("{ratio:.0}:1: peak over the mean across the width"),
                        format!("{factor:.3}"),
                    ),
                    _ => (
                        format!(
                            "{ratio:.0}:1: {} moment, resultant {off:.4} m from the ski centreline (inboard and, alternately, outboard)",
                            if name == "vertical" { "roll" } else { "yaw" }
                        ),
                        format!("{:.0} N.m", load * off),
                    ),
                },
            })
            .collect();
        return report(
            alder_report::analyses::mil_ski(length, width, pivot, &loads, &lines),
            args,
        );
    }
    println!(
        "MIL-A-8863C(AS) 3.14.4 ski load distribution: length X {length} m, width {width} m, x from the left end of Figure 11, moments about x = {pivot} m"
    );
    for &(name, load, axis) in &loads {
        println!("\n  {name} load {load:.0} N, lengthwise (Figure 11)");
        println!("  shape                                            x=0     X/4     X/2    3X/4       X  N/m    peak Pa   x_res m   {axis} moment N m");
        for d in s::distributions(load, length, width, pivot, ratio) {
            let line: String = d.line_n_m.iter().map(|v| format!("{v:>8.0}")).collect();
            let moment = if axis.is_empty() {
                "-".to_string()
            } else {
                format!("{:.0}", d.moment_nm)
            };
            println!(
                "  {} {:<42}{line}     {:>10.0}{:>10.3}   {moment}",
                format_args!("{:?}", d.shape),
                d.shape.description(),
                d.peak_pa,
                d.x_resultant_m
            );
        }
        match name {
            "vertical" => println!(
                "  treadwise {ratio:.0}:1: resultant {off:.4} m from the ski centreline, roll moment {:.0} N m (inboard and, alternately, outboard)",
                load * off
            ),
            "drag" => println!(
                "  treadwise {ratio:.0}:1: resultant {off:.4} m from the ski centreline, yaw moment {:.0} N m (inboard and, alternately, outboard)",
                load * off
            ),
            _ => println!("  treadwise {ratio:.0}:1: peak {factor:.3} times the mean across the width"),
        }
    }
    notes(&lines);
    0
}

/// `alder mil-barricade`: 3.11.3.10 strap loads on the wing leading edge, Figure 9.
pub fn barricade(args: &[String]) -> i32 {
    use milspec_barricade as b;
    let f = Flags::parse(
        args,
        &[
            "--drag-n",
            "--sweep-deg",
            "--span-m",
            "--inboard-m",
            "--straps-per-side",
        ],
        &[],
    );
    let [drag, sweep, span, inboard] = f.require(
        "mil-barricade",
        ["--drag-n", "--sweep-deg", "--span-m", "--inboard-m"],
    );
    let straps = f.text("--straps-per-side").map(|v| {
        v.parse::<u32>()
            .ok()
            .filter(|n| (1..=1000).contains(n))
            .unwrap_or_else(|| usage_error("--straps-per-side needs a whole number from 1 to 1000"))
    });
    let r = match b::strap_loads(&b::Input {
        drag_n: drag,
        sweep_le_deg: sweep,
        span_m: span,
        inboard_m: inboard,
        straps_per_side: straps,
    }) {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    let note = "ALDER assumptions: equal load on every strap, the whole drag component on the wing leading-edge straps (none on fuselage, gear or tails), straps in the wing plane, first strap at --inboard-m, centred engagement. The specification leaves slipping, bunching and cut straps to the wing design: try --straps-per-side. The yaw moment of off-centre engagements is in alder mil-supplement --barricade-drag-n; gear on and clear of the deck (3.11.3.10(b)) is not resolved.";
    if crate::collect::active() {
        return report(
            alder_report::analyses::mil_barricade(&r, &[note.to_string()]),
            args,
        );
    }
    println!("MIL-A-8863C(AS) 3.11.3.10 barricade engagement, wing leading-edge strap loads (Figure 9), ULTIMATE");
    println!(
        "  {} straps per wing at {:.4} m (4 ft) along the leading edge",
        r.straps_per_side,
        b::STRAP_SPACING_M
    );
    println!(
        "  each strap: Ps = {:.0} N normal to the leading edge = {:.0} N aft and {:.0} N inboard",
        r.ps_n, r.aft_n, r.inboard_n
    );
    for (i, y) in r.stations_m.iter().enumerate() {
        println!("  strap {:>3}: y = +/- {y:.3} m", i + 1);
    }
    if r.stations_m.is_empty() {
        println!("  strap stations not listed: the bunched position is your assumption");
    }
    eprintln!("note: {note}");
    0
}

/// `alder mil-drop`: 3.11.3.2 three-point and tail-down drop test conditions.
pub fn drop_test(args: &[String]) -> i32 {
    use milspec_drop as d;
    let Some(path) = args.first().filter(|a| !a.starts_with("--")) else {
        usage_error("mil-drop needs a contract file")
    };
    let f = Flags::parse(
        &args[1..],
        &[
            "--type",
            "--vpa-kn",
            "--landing-kg",
            "--three-point-deg",
            "--alpha-tail-down-deg",
            "--cl-max-pa",
            "--cl-alpha-pa",
            "--alpha0-pa-deg",
        ],
        &["--reduced-sigma"],
    );
    let landing = f
        .text("--type")
        .and_then(alder_core::milspec_landing::LandingType::parse)
        .unwrap_or_else(|| usage_error("--type needs cb-a, cb-bc, cb-d, flared, lbt or stol"));
    let [vpa] = f.require("mil-drop", ["--vpa-kn"]);
    let curve = ["--cl-max-pa", "--cl-alpha-pa", "--alpha0-pa-deg"];
    let any_curve = curve.iter().any(|c| f.has(c));
    let tail_down = match (f.num("--alpha-tail-down-deg"), any_curve) {
        (Some(_), true) => usage_error(
            "give --alpha-tail-down-deg or the --cl-max-pa/--cl-alpha-pa/--alpha0-pa-deg curve, not both",
        ),
        (Some(a), false) => Some(d::TailDown::Attitude(a)),
        (None, true) => {
            let [cl_max, cl_alpha, alpha0] = f.require("the lift curve", curve);
            if cl_max <= 0.0 || cl_alpha <= 0.0 {
                usage_error("--cl-max-pa and --cl-alpha-pa must be positive");
            }
            Some(d::TailDown::Curve {
                cl_max,
                cl_alpha_per_rad: cl_alpha,
                alpha0_deg: alpha0,
            })
        }
        (None, false) => None,
    };
    let landing_kg = f.num("--landing-kg");
    if landing_kg.is_some_and(|m| m <= 0.0) {
        usage_error("--landing-kg needs a positive mass in kg");
    }
    let c = match contract(path) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let r = match d::compute(
        &c,
        &d::Input {
            landing,
            vpa_kn: vpa,
            landing_kg,
            three_point_deg: f.num("--three-point-deg"),
            tail_down,
            reduced_sigma: f.has("--reduced-sigma"),
        },
    ) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let errors = print_issues(&r.issues);
    if crate::collect::active() {
        return report(alder_report::analyses::mil_drop(&r), args);
    }
    println!("MIL-A-8863C(AS) 3.11.3.2 drop test conditions (Navy version): lift = weight, landing mass {:.0} kg", r.mass_kg);
    println!(
        "  maximum sinking speed {:.2} ft/s ({:.2} m/s); touchdown speed {:.1} to {:.1} kn (mean {:.1})",
        r.sink_fps,
        r.sink_fps * 0.3048,
        r.touchdown_kn[0],
        r.touchdown_kn[2],
        r.touchdown_kn[1]
    );
    println!("\n  no.  attitude       pitch deg   roll deg   touchdown kn");
    for (i, k) in r.cases.iter().enumerate() {
        println!(
            "  {:>3}  {:<13}{:>11.2}{:>11.1}{:>15.1}",
            i + 1,
            k.attitude,
            k.pitch_deg,
            k.roll_deg,
            k.touchdown_kn
        );
    }
    println!("\n  energy to absorb per leg     three-point J    tail-down J");
    for e in &r.energy {
        let td = if r.tail_down_deg.is_some() {
            format!("{:.0}", e.tail_down_j)
        } else {
            "-".to_string()
        };
        println!("  {:<26}{:>15.0}{:>15}", e.leg, e.three_point_j, td);
    }
    notes(&r.assumptions);
    i32::from(errors > 0)
}

/// `alder mil-retract`: 3.14.1.2 extension and retraction, 3.14.1.3 braking wheels in air.
pub fn retract(args: &[String]) -> i32 {
    use milspec_retract as m;
    let f = Flags::parse(
        args,
        &[
            "--cda-m2",
            "--limit-speed-ms",
            "--gear-mass-kg",
            "--n-max",
            "--n-min",
            "--accel-rad-s2",
            "--cg-radius-m",
            "--pivot-inertia-kgm2",
            "--rate-rad-s",
            "--wheel-inertia-kgm2",
            "--rolling-radius-m",
            "--vs-ms",
            "--wheels",
            "--brake-torque-nm",
            "--mode-hz",
        ],
        &[],
    );
    let wheels = f.text("--wheels").map(|v| {
        v.parse::<u32>()
            .unwrap_or_else(|_| usage_error("--wheels needs a whole number"))
    });
    let r = match m::compute(&m::Input {
        gear_cda_m2: f.num("--cda-m2"),
        limit_speed_ms: f.num("--limit-speed-ms"),
        gear_mass_kg: f.num("--gear-mass-kg"),
        n_max: f.num("--n-max"),
        n_min: f.num("--n-min"),
        accel_rad_s2: f.num("--accel-rad-s2"),
        cg_radius_m: f.num("--cg-radius-m"),
        pivot_inertia_kgm2: f.num("--pivot-inertia-kgm2"),
        rate_rad_s: f.num("--rate-rad-s"),
        wheel_inertia_kgm2: f.num("--wheel-inertia-kgm2"),
        rolling_radius_m: f.num("--rolling-radius-m"),
        vs_to_ms: f.num("--vs-ms"),
        wheels,
        brake_torque_nm: f.num("--brake-torque-nm"),
        mode_hz: f.num("--mode-hz"),
    }) {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    if crate::collect::active() {
        return report(alder_report::analyses::mil_retract(&r), args);
    }
    println!("MIL-A-8863C(AS) 3.14.1.2 extension and retraction, 3.14.1.3 braking wheels in air: one gear leg");
    println!("\n  clause      load                                                                                   value  unit");
    for l in &r.loads {
        println!(
            "  {:<11} {:<84}{:>12.3}  {}",
            l.clause, l.label, l.value, l.unit
        );
    }
    for n in &r.not_computed {
        println!("\n  not computed: {n}");
    }
    notes(&r.assumptions);
    0
}

/// `alder mil-hook`: 3.14.2 arresting hook sudden extension.
pub fn hook(args: &[String]) -> i32 {
    use milspec_hook as h;
    let f = Flags::parse(
        args,
        &[
            "--inertia-kgm2",
            "--mass-kg",
            "--cg-radius-m",
            "--up-deg",
            "--down-deg",
            "--drive-torque-nm",
            "--stop-travel-deg",
            "--stop-efficiency",
            "--stop-arm-m",
        ],
        &[],
    );
    if args.is_empty() {
        eprintln!("note: {}", h::NOT_COMPUTABLE);
    }
    let [inertia, mass, radius, up, down, torque, travel, eta] = f.require(
        "mil-hook",
        [
            "--inertia-kgm2",
            "--mass-kg",
            "--cg-radius-m",
            "--up-deg",
            "--down-deg",
            "--drive-torque-nm",
            "--stop-travel-deg",
            "--stop-efficiency",
        ],
    );
    let r = match h::sudden_extension(&h::Input {
        inertia_kgm2: inertia,
        mass_kg: mass,
        cg_radius_m: radius,
        up_deg: up,
        down_deg: down,
        drive_torque_nm: torque,
        stop_travel_deg: travel,
        stop_efficiency: eta,
        stop_arm_m: f.num("--stop-arm-m"),
    }) {
        Ok(r) => r,
        Err(e) => return fail(&e),
    };
    let note = "rigid hook about a fixed pivot; --up-deg and --down-deg are below horizontal; the drive torque is your mean net value (actuator or spring less damping); gravity at 1 g, no aerodynamic force and no airplane motion. --stop-efficiency is mean over peak stop torque.";
    if crate::collect::active() {
        return report(
            alder_report::analyses::mil_hook(&r, &[note.to_string()]),
            args,
        );
    }
    println!("MIL-A-8863C(AS) 3.14.2 sudden extension of the arresting hook, stop load by energy balance (ESTIMATE)");
    println!(
        "  energy at full extension {:.0} J, hook angular speed {:.2} rad/s",
        r.energy_j, r.speed_rad_s
    );
    println!(
        "  peak stop torque about the pivot {:.0} N m",
        r.peak_torque_nm
    );
    match r.peak_force_n {
        Some(n) => println!("  peak stop force {n:.0} N"),
        None => println!("  peak stop force: needs --stop-arm-m"),
    }
    println!("  {}", h::NOT_COMPUTABLE);
    eprintln!("note: {note}");
    0
}

/// `alder mil-bumper`: 3.14.5.2 tail bumper over-rotation on take-off.
pub fn bumper(args: &[String]) -> i32 {
    use milspec_bumper as b;
    let Some(path) = args.first().filter(|a| !a.starts_with("--")) else {
        usage_error("mil-bumper needs a contract file")
    };
    let f = Flags::parse(
        &args[1..],
        &[
            "--cl0",
            "--cm0",
            "--cl-max",
            "--takeoff-speed-ms",
            "--speed-step-ms",
            "--thrust-n",
            "--thrust-arm-m",
            "--bumper-x-m",
            "--bumper-z-m",
            "--stroke-m",
            "--efficiency",
        ],
        &["--bumper-skid"],
    );
    let [cl0, takeoff, x, z] = f.require(
        "mil-bumper",
        [
            "--cl0",
            "--takeoff-speed-ms",
            "--bumper-x-m",
            "--bumper-z-m",
        ],
    );
    if f.has("--thrust-n") != f.has("--thrust-arm-m") {
        usage_error("--thrust-n and --thrust-arm-m go together");
    }
    let c = match contract(path) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let r = match b::compute(
        &c,
        &b::Input {
            cl0,
            cm0: f.num("--cm0"),
            cl_max: f.num("--cl-max"),
            takeoff_speed_ms: takeoff,
            speed_step_ms: f.num("--speed-step-ms").unwrap_or(5.0),
            thrust_n: f.num("--thrust-n").unwrap_or(0.0),
            thrust_arm_m: f.num("--thrust-arm-m").unwrap_or(0.0),
            bumper_m: [x, z],
            skid: f.has("--bumper-skid"),
            stroke_m: f.num("--stroke-m"),
            efficiency: f.num("--efficiency"),
        },
    ) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let errors = print_issues(&r.issues);
    if crate::collect::active() {
        return report(alder_report::analyses::mil_bumper(&r), args);
    }
    println!("MIL-A-8863C(AS) 3.14.5.2 tail bumper over-rotation on take-off (ESTIMATE)");
    println!(
        "  pitch attitude: static {:.2} deg, bumper contact {:.2} deg, 0.9 CL max {:.2} deg",
        r.ground_deg, r.contact_deg, r.limit_deg
    );
    println!("\n  loading                     mass kg   V m/s  outcome          pitch deg  rate rad/s   time s    vertical N      drag N      side N");
    let mut worst: Option<(&b::Rotation, f64)> = None;
    for x in &r.runs {
        let outcome = match x.outcome {
            b::Outcome::NoRotation => "no rotation",
            b::Outcome::Returns => "falls back",
            b::Outcome::AttitudeLimit => "0.9 CLmax first",
            b::Outcome::Contact => "CONTACT",
        };
        let load = match x.load_n {
            Some([v, d, s]) => {
                if worst.is_none_or(|(_, w)| v > w) {
                    worst = Some((x, v));
                }
                format!("{v:>14.0}{d:>12.0}{s:>12.0}")
            }
            None => format!("{:>14}{:>12}{:>12}", "-", "-", "-"),
        };
        println!(
            "  {:<26}{:>9.0}{:>8.1}  {:<16}{:>10.2}{:>12.3}{:>9.2}{load}{}",
            x.condition,
            x.mass_kg,
            x.speed_ms,
            outcome,
            x.pitch_deg,
            x.rate_rad_s,
            x.time_s,
            if x.liftoff { "  lift-off" } else { "" }
        );
    }
    if let Some((x, v)) = worst {
        println!(
            "\n  largest bumper load: {v:.0} N vertical, loading '{}' at {:.1} m/s",
            x.condition, x.speed_ms
        );
    } else if !r.runs.iter().any(|x| x.outcome == b::Outcome::Contact) {
        println!("\n  no bumper contact in the speeds and loadings run");
    }
    notes(&r.assumptions);
    i32::from(errors > 0)
}

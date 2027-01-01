//! `alder` command line. Exit codes: 0 success, 1 operational failure or invalid contract,
//! 2 invalid invocation. stdout carries parseable output; diagnostics go to stderr.

use alder_core::contract::{validate, Contract, Severity, SCHEMA_VERSION};
use alder_core::manifest::RunManifest;

// first, so that every module prints through it
#[macro_use]
mod out;

/// Print an error, and keep it for the report or the interface when one is running the command.
macro_rules! error_line {
    ($($t:tt)*) => {{
        let line = format!($($t)*);
        eprintln!("{line}");
        $crate::collect::message(line.strip_prefix("Error: ").unwrap_or(&line));
    }};
}

mod collect;
mod flags;
pub use collect::{command_names, engine, set_bail};

/// The usage text, for the test that holds the interface forms to it.
pub fn usage() -> &'static str {
    USAGE
}

mod mil8860;
mod mil8863;
mod mil8865;
mod mil8870;
mod mil_cg;
mod mil_crack;
mod mil_flight;
mod mil_gust;
mod mil_hoist;
mod mil_multivariate;
mod mil_test;
mod mil_translate;
mod ultimate;
mod wb;

const USAGE: &str = "Usage:
  alder --version
  alder new <contract.toml>   write a commented starter file
  alder schema   print the JSON Schema of the contract
  alder validate <contract.toml|.json> [--manifest <out.json>]
  alder vn <contract.toml|.json> [--svg <dir>] [--json <out.json>]
    cert_basis none: --n-pos <n> --n-neg <n> [--n-vd-neg <n>] [--ude-vc <fps>] [--ude-vd <fps>]
    or --mil-class <VF|VT|VO|VU|VS|VP> [--mil-basic-kg <kg>]   (MIL-A-8861B(AS) Table I limits, Navy version; constant n.W above the basic weight)
  alder loads <contract.toml|.json> [--svg <dir>] [--json <out.json>]
  alder wb <contract.toml|.json> [--json <out.json>] [--csv <dir>] [--svg <dir>]   (detailed weight and balance: every loading condition with CG, percent MAC and inertias, the weight and CG envelope check, fuel burn travel, mass distributions)
  alder box <contract.toml|.json> [--json <out.json>]   (PRELIMINARY wing, tail and fuselage stresses and margins of safety from the critical-case loads; needs [wing_box], [[tail_boxes]] or [fuselage_box])
  alder tail <contract.toml|.json> [--json <out.json>]
  alder fuselage <contract.toml|.json> [--json <out.json>]
  alder residual <contract.toml|.json> [--json <out.json>]
  alder truss <contract.toml|.json> [--json <out.json>]
  alder flaps <contract.toml|.json> [--json <out.json>]
  alder highlift <contract.toml|.json> [--json <out.json>]   (flap positions and speed-control devices: 23.345, 23.373, 25.335(e)(f), 25.345, 25.373, 25.457; needs [high_lift])
  alder fuel <contract.toml|.json> [--json <out.json>]   (zero fuel in the wing with a structural reserve fuel: 23.343(c), 25.343(b)(1); needs [structural_reserve_fuel])
  alder turbulence <contract.toml|.json> [--discrete] [--correlated] [--lateral] [--quasi-steady] [--json <out.json>]   (Part 25: 25.341(b) continuous turbulence, von Karman, modal strip model)
  alder gust <contract.toml|.json> [--quasi-steady] [--correlated] [--lateral [--multi-axis | --round-clock] | --nacelle] [--json <out.json>]   (Part 25: 25.341(a) discrete gust, rigid heave; dynamic modal response with [[flexible]]; --lateral: lateral gust on the vertical tail and wing, --multi-axis: 25.341(c) combination, --round-clock: gust at any angle; --nacelle: 25.341(c) and 25.371 loads of each wing engine in six degrees of freedom)
  alder appendix-a <contract.toml|.json> [--cylinders <n>] [--json <out.json>]   (simplified criteria of Appendix A to Part 23: load factors, speeds, flight conditions, tail loads)
  alder special <contract.toml|.json> [--json <out.json>]   (canard and tandem wing loads and flick manoeuvre: 23.302, 23.341(b), 23.347(b), 23.423)
  alder controls <contract.toml|.json> [--json <out.json>]   (control surface and system loads: ground gust, hinge-parallel, pilot forces; 23.391-23.415, 25.391-25.415)
  alder roll <contract.toml|.json> [--aileron <eta0>:<eta1>:<deg>] [--json <out.json>]
  alder engine <contract.toml|.json> [--cylinders <n>] [--json <out.json>]
  alder roll <contract.toml|.json> --mil-class <class> [--mil-basic-kg <kg>] [--json <out.json>]   (MIL-A-8861B(AS) 3.3.1 rolling cases, needs [aileron])
  alder yaw <contract.toml|.json> [--json <out.json>]   (14 CFR 25.353 rudder reversal (ULTIMATE), 25.351 fuselage side force and 23.367/25.367 engine failure; needs [rudder]; 23.441 cases are in alder tail)
  alder yaw <contract.toml|.json> --mil-class <class>   (MIL-A-8861B(AS) 3.3.3 sideslip and rudder-kick cases on the vertical tail, ESTIMATE, needs [rudder])
  alder pitch <contract.toml|.json> [--json <out.json>]   (14 CFR 23.423(a) or 25.331(c) pitch manoeuvre time histories and tail loads, needs [pitch_control])
  alder pitch <contract.toml|.json> --mil-class <class> [--mil-basic-kg <kg>] [--cm-alpha-dot <per rad>]   (MIL-A-8861B(AS) 3.2.2 accelerated pitch, short-period ESTIMATE, needs [pitch_control])
  alder oei <contract.toml|.json> --mil-class <class> [--mil-basic-kg <kg>]   (MIL-A-8861B(AS) 3.3.3.5/3.3.3.6 engine-out vertical-tail loads, ESTIMATE, needs [rudder] and propulsion off the centreline)
  alder spin <contract.toml|.json> --mil-class <class> [--mil-basic-kg <kg>] [--engines <wing|fuselage>]   (MIL-A-8861B(AS) 3.4 spins: Table II INERTIA loads on the mass items; airloads are input-driven)
  alder mil-check [--vl <m/s> --vflutter <m/s>] [--g <g>] [--gain-db <dB> --phase-deg <deg>] [--surface <te-outboard|te-mid|te-inboard|all-movable|tab-short|tab-long|le-flap|wing-fold> --freeplay-deg <deg>] [--service-life <h> --analysis-life <h> --test-life <h>]   (record and check MIL-A-8870C(AS) flutter and MIL-A-8866C(AS) fatigue numbers you computed elsewhere; exit 1 if any fails)
  alder mil-field <contract.toml|.json> [--type cb|lb|lbt|stol|ski] [--max-speed-ms <v> --tire-k-npm <k> --strut-k-npm <k> [--strut-c-nspm <c>] [--stroke-time-s <s>] [--skew-deg <a>]...]   (MIL-A-8863C(AS) field roughness Figure 1, take-off and roll-out, obstructions; user-driven estimate)
  alder mil-supplement [--strut-pa <p> --oil <v> --tire-pa <p>] [--vpa-kn <kn>] [--barricade-drag-n <N>] [--bumper-landing-n <N> [--bumper-skid]] [--seat-g <n>]   (MIL-A-8863C(AS) 3.8 servicing, 3.11.3.3 free-flight engagement, 3.11.3.10 barricade, 3.14.5.1 bumper landing, 3.14.6 occupant factor)
  alder mil-gear <contract.toml|.json> [--n-ground <n>] [--steering-torque-nm <Nm>] [--hook-n <N>] [--carrier] [--thrust-n <N> --holdback-deg <deg>] [--tow-n <N>] [--primary-mission-kg <kg>] [--hook-radius-m <r>] [--hook-z-m <z>] [--bumper-x-m <x> --bumper-z-m <z> [--bumper-skid]] [--thrust-cold-n <N>]   (MIL-A-8863C(AS) taxi-in, tail bumper tipback, frozen ski, drift landing, arrested runs, catapult holdback, dual-wheel and flat-tire cases)
  alder mil-deck --area catapult|carrier|amphibious --rated-load-n <N> --tire-pa <p> --rated-tire-pa <p> [--dual-spacing-m <b>] [--load-n [name=]<N>]...   (MIL-A-8863C(AS) allowable deck reactions, Figures 2, 3, 5, 6, 7, digitised; exit 1 if a load exceeds it)
  alder mil-ski --length-m <X> --width-m <b> [--vertical-n <N>] [--drag-n <N>] [--side-n <N>] [--pivot-m <x>] [--treadwise-ratio 2|3]   (MIL-A-8863C(AS) 3.14.4 ski load distributions, Figures 11 and 12)
  alder mil-barricade --drag-n <N> --sweep-deg <deg> --span-m <b> --inboard-m <y> [--straps-per-side <n>]   (MIL-A-8863C(AS) 3.11.3.10 wing leading-edge strap loads, Figure 9)
  alder mil-drop <contract.toml|.json> --type <cb-a|cb-bc|cb-d|flared|lbt|stol> --vpa-kn <kn> [--alpha-tail-down-deg <deg> | --cl-max-pa <cl> --cl-alpha-pa <1/rad> --alpha0-pa-deg <deg>] [--three-point-deg <deg>] [--landing-kg <kg>] [--reduced-sigma]   (MIL-A-8863C(AS) 3.11.3.2 drop test conditions and energy per gear)
  alder mil-retract [--cda-m2 <m2> --limit-speed-ms <v>] [--gear-mass-kg <kg> --n-max <n> --n-min <n> --accel-rad-s2 <a> --cg-radius-m <r> --pivot-inertia-kgm2 <I>] [--vs-ms <v> --rolling-radius-m <R> --wheel-inertia-kgm2 <I> --rate-rad-s <w> --brake-torque-nm <T> --wheels <n> --mode-hz <Hz>]   (MIL-A-8863C(AS) 3.14.1.2 retraction and 3.14.1.3 braking wheels in air, one leg)
  alder mil-hook --inertia-kgm2 <I> --mass-kg <kg> --cg-radius-m <r> --up-deg <a> --down-deg <a> --drive-torque-nm <T> --stop-travel-deg <a> --stop-efficiency <eta> [--stop-arm-m <l>]   (MIL-A-8863C(AS) 3.14.2 arresting hook sudden extension stop load)
  alder mil-bumper <contract.toml|.json> --cl0 <cl> --takeoff-speed-ms <v> --bumper-x-m <x> --bumper-z-m <z> [--bumper-skid] [--stroke-m <s> --efficiency <eta>] [--cm0 <cm>] [--cl-max <cl>] [--speed-step-ms <v>] [--thrust-n <N> --thrust-arm-m <d>]   (MIL-A-8863C(AS) 3.14.5.2 over-rotation on take-off, ESTIMATE, needs [pitch_control] and tricycle [gear])
  alder mil-spectrum --landings <n> [--kind flared|non-flared] [--vv-fps <v> --sigma-fps <s> | --type <cb-a|cb-bc|cb-d|flared|lbt|stol> --vpa-kn <kn>] [--taxi-runs <n>] [--catapults <n>] [--arrestments <n>] [--touch-and-go <n>] [--gag-cycles <n>] [--transport] [--life-hours <h> --exceedance <csv> [--flight-hours <h>] [--seed <n>] [--sequence-csv <out>]] [--vh-fraction <f>] [--json <out>]   (MIL-A-8866C(AS) fatigue usage spectrum: Table I and II ground cycles, 3.7 per-event counts, exceedance table to flight-by-flight spectrum)
  alder mil-crack <case.toml> <spectrum.csv> [--max-lifetimes <n>] [--csv <out>]   (MIL-A-8866C(AS) 3.4 damage tolerance: Paris/Walker/Forman crack growth from your data; or --sequence <seq.csv> --stress-per-g-mpa|ksi <s> [--ground-stress-mpa|ksi <s>] instead of the spectrum; exit 1 if it does not pass)
  alder mil-translate <contract.toml|.json> --mil-class <class> [--mil-basic-kg <kg>] [--dlc-dcl <dCL>] [--dlc-dcl-down <dCL>] [--dlc-x-m <x>] [--tvc-n <N>] [--tvc-down-n <N>] [--tvc-x-m <x>] [--ramp-s <s>]   (MIL-A-8861B(AS) 3.2.2.2 vertical translation with direct lift control or thrust vectoring, ESTIMATE)
  alder mil-misc <input.toml> [--json <path>]   (MIL-A-8865B(AS): crash, assisted takeoff, ditching, floor, pilot, tail-to-wind, refuelling, store and drag parachute loads)
  alder mil-general <input.toml> [--json <path>]   (MIL-A-8860B(AS): design gross weights, takeoff and landing limit speed, casting, composite and fail-safe checks)
  alder mil-test <program.toml> [--json <out.json>] [--csv <matrix.csv>]   (MIL-A-8867C(AS) with Amendment 1 ground tests: static test matrix and load steps, pressure, proof, drop and fatigue programme, checks of your results; exit 1 if any fails)
  alder mil-flutter <envelope.csv> [--aeroacoustic-pa <Pa> --vibro-hours <h>]   (MIL-A-8870C(AS) required flutter boundary from your VL/ML envelope: 15 % at constant Mach and at constant altitude, damping g >= 0.03; checks flutter results you add; exit 1 if any fails)
  alder mil-balance --mass-kg <kg> [--mode-hz <Hz>]   (MIL-A-8870C(AS) 3.2.1.1.1.2/3 balance-weight design loads and minimum attachment frequency)
  alder mil-exposure --flight-hours <h> --catapults <n> [--jbd <n>] [--condition <name>=<h>]...   (MIL-A-8870C(AS) 3.1.2.1 vibroacoustic exposure times, scatter factor 2)
  alder mil-sonic <panel.toml>   (sonic fatigue ESTIMATE of one panel mode with the 3.1.2.1 exposure and 3.1.2.2 factors; exit 1 if it fails or is incomplete)
  alder mil-divergence <wing.toml>   (strip-theory torsional divergence ESTIMATE, unswept or aft-swept, against 1.15 VL; exit 1 if it fails)
  alder mil-stores <stores.toml> [--results <results.csv>] [--max <n>]   (MIL-A-8870C(AS) 3.2.1.2 store carriage configurations; checks your flutter speed and damping per configuration; exit 1 if any fails)
  alder jssg <program.toml> [--json <out.json>]   (JSSG-2006 record of the program blanks you filled, load factors and 3.2.10.3 landing attitude combinations; ALDER holds no JSSG values)
  alder mil-ground <contract.toml|.json> [--landing-kg <kg>] [--jack-point <name>=<static N>]...   (MIL-A-8863C(AS) 3.12 ground maneuvering and 3.13 towing, jacking, hoisting loads, Navy version)
  alder mil-cg <contract.toml|.json> [--cg-fwd-m <x>] [--cg-aft-m <x>] [--mac-m <c>] [--stores <stores.toml>]   (design CG limits, MIL-A-8861B(AS) 3.1.2 and MIL-A-8863C(AS) 3.2, and the 3.2b asymmetric store moment)
  alder mil-flight <contract.toml|.json> [--mil-class <class>] [--relief-pa <p> --valve-tol-pa <p>] [--tab-area-m2 <S> --tab-cn-delta <per rad> --tab-deflection-deg <d>] [--sideslip-deg <b> --speed-ms <v> --fig1-a-m <A> --fig1-b-m <B> --fig1-c-m <C> [--htail-dihedral-deg <g>]] [--dsf-n <N> --dsf-x-m <x>]   (MIL-A-8861B(AS) 3.1.7, 3.1.12, 3.1.13 and 3.3.3.8)
  alder mil-gust <contract.toml|.json> --mil-class <class> [--altitude-m <h>]... [--mcrit <M>] [--htail-slope <a>] [--vtail-slope <a>] [--downwash <de/da>] [--low-altitude] [--n-labs <n>] [--vad-ms <v>] [--extended-slope <a>] [--csv <out>]   (MIL-A-8861B(AS) 3.5.1 wing and tail gust formulas, 3.5.2.2 gust velocities)
  alder mil-hoist <contract.toml|.json> [--hoist-m <x,y,z>] [--azimuth-step-deg 15] [--csv <out>]   (MIL-A-8863C(AS) 3.13.3.2 emergency hoisting: gear on a 45 degree plane at all azimuths)
  alder mil-landing --type <cb-a|cb-bc|cb-d|flared|lbt|stol> --vpa-kn <knots>   (MIL-A-8863C(AS) Table I design sinking speed, Navy version)
  alder mil-multivariate --type <cb-a|cb-bc|cb-d|flared|lbt|stol> --vpa-kn <kn> --pitch-deg <deg> [--pitch-deg <deg>] [--lift-ratio 1.1] [--reduced-sigma] [--orders 1,2,8] [--csv <out>]   (MIL-A-8863C(AS) 3.11.3.1 landing impact conditions of constant joint probability PT)
  alder ground <contract.toml|.json> [--n-inertia <n>] [--json <out.json>]
  alder water <contract.toml|.json> [--json <out.json>]   (seaplane and amphibian water loads, 23.521-23.537 / 25.521-25.537, needs [water])
  alder ui [contract.toml] [--port N] [--open]   local web interface: plugin manager
  alder import avides <export.toml|.json> -o <contract.toml> [options]
  alder import modes <run.f06|.pch|.op2> --nodes <nodes.txt> --into <contract.toml> -o <out.toml> [--condition N] [--surface S] [--antisymmetric] [--component T1|T2|T3] [--twist [-]R1|R2|R3 --length-unit m|cm|mm|in|ft (wing torsion)] [--mass-scale F] [--generalised-mass M (punch; OP2 without LAMA)] [--max-modes N] [--fmin HZ] [--fmax HZ] [--damping Z]
                 (Nastran normal modes -> [[flexible]] for alder gust/turbulence)
  alder import orion <export.toml|.json> --into <contract.toml> -o <out.toml>
                 (alder import stokesfoam is a deprecated alias: ORION was called StokesFOAM)
  alder import mass <items.csv> --into <contract.toml> -o <out.toml> [--append]   (mass item list -> [[mass.items]])
  alder import avides --project <project.toml> --solution <solution.json> -o <contract.toml> [options]
    options: --vn <vn.json>  --category <avides category>  --avides-version <v>
             --supplement <file.toml|.json>  --cert-basis <far23|cs23|astm_f3116|far25|cs25|none>
             --cert-amendment <text>
  alder fea <contract.toml|.json> --out <dir> [--format nastran,optistruct,calculix,abaqus,ansys,csv|all] [--level limit|ultimate]
            [--part wing|fuselage|htail] [--segments <n>] [--first-node-id <id>] [--first-set-id <id>] [--check-model]
            (cert_basis none: the limit flags of alder report)
  alder report <contract.toml|.json> --out <dir> [--results <results.json>] [--analyses <analyses.toml>] [--format md,html,pdf,xlsx,csv,json,tex|all]
               [--author <text>] [--date <text>] [--title <text>]
               [--fea nastran,optistruct,calculix,abaqus,ansys,csv|all] [--fea-level limit|ultimate]
               cert_basis none: --n-pos <n> --n-neg <n> [--n-vd-neg <n>] [--ude-vc <fps>] [--ude-vd <fps>]
               or --mil-class <VF|VT|VO|VU|VS|VP> [--mil-basic-kg <kg>]   (without either, V-n and loads are left out)
               (--analyses lists MIL, JSSG and other load commands with their flags to add to the report)";

/// Set once a contract on a CS basis is loaded, so that fixed text printed here cites CS
/// paragraphs as the results do.
static CS_BASIS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn cited(s: String) -> String {
    if CS_BASIS.load(std::sync::atomic::Ordering::Relaxed) {
        alder_core::basis::cs_text(&s)
    } else {
        s
    }
}

/// `println!` that cites CS paragraphs on a CS basis.
macro_rules! println {
    () => {
        $crate::out::write(std::io::stdout(), format_args!("\n"))
    };
    ($($arg:tt)*) => {
        $crate::out::write(std::io::stdout(), format_args!("{}\n", cited(format!($($arg)*))))
    };
}

/// `alder mil-check`: compare flutter, freeplay and fatigue numbers with MIL-A-8870C(AS) and
/// MIL-A-8866C(AS) limits. ALDER computes none of them.
/// `alder pitch` without `--mil-class`: the civil manoeuvres 23.423(a) or 25.331(c).
fn civil_pitch_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("pitch needs a contract file")
    };
    let json_out = match &args[1..] {
        [] => None,
        [flag, out] if flag == "--json" => Some(out.clone()),
        rest => usage_error(&format!("unknown argument '{}'", rest[0])),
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
    let vn = match alder_core::vn::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let p = match alder_core::pitch::compute(&contract, &vn, &w) {
        Ok(p) => p,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::pitch_manoeuvres(&p));
        return 0;
    }
    print_issues(&p.issues);
    println!("Pitch manoeuvres, 14 CFR 23.423(a) / 25.331(c), limit horizontal tail loads (linear short-period model, designer's derivatives)");
    println!("\n  condition              clause             dir   V    alt m  w rad/s  hold s  scale  d deg  n ext  q max  q' max  tail up N  tail down N  reached");
    for m in &p.manoeuvres {
        let mut state = String::new();
        if m.trim_offset_deg != 0.0 {
            state = format!("  trim {:+.1} deg", m.trim_offset_deg);
        }
        if let Some(x) = &m.system {
            state = format!("{state}  with {x}");
        }
        println!(
            "  {:<22} {:<18} {:<5} {:<4} {:>5.0} {:>8} {:>7.2} {:>6.2} {:>6.1} {:>6.2} {:>6.2} {:>7.2} {:>10.0} {:>12.0}  {}{state}",
            m.condition,
            m.clause,
            if m.nose_up { "up" } else { "down" },
            m.speed,
            m.altitude_m,
            m.omega_rad_s
                .map(|x| format!("{x:.2}"))
                .unwrap_or_else(|| "-".into()),
            m.hold_s,
            m.scale,
            m.control_deg,
            m.n_extreme,
            m.pitch_rate_max_rad_s,
            m.pitch_accel_max_rad_s2,
            m.max_up.tail_load_n,
            m.max_down.tail_load_n,
            if m.reached { "yes" } else { "no" }
        );
    }
    for a in &p.assumptions {
        println!("\nnote: {a}");
    }
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::pitch::to_json(&p)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    0
}

fn pitch_cmd(args: &[String]) -> i32 {
    let given = args;
    refuse_own_limits("pitch", args);
    let (mut args, _) = extract_limits(args);
    let mut cm_alpha_dot = None;
    if let Some(k) = args.iter().position(|a| a == "--cm-alpha-dot") {
        let v = args
            .get(k + 1)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|x| x.is_finite())
            .unwrap_or_else(|| usage_error("--cm-alpha-dot needs a number (per radian)"));
        cm_alpha_dot = Some(v);
        args.drain(k..k + 2);
    }
    if MIL_CLASS.get().is_none() {
        if cm_alpha_dot.is_some() {
            usage_error("--cm-alpha-dot applies with --mil-class only");
        }
        return civil_pitch_cmd(&args);
    }
    let Some(path) = args.first() else {
        usage_error("pitch needs a contract file")
    };
    if args.len() > 1 {
        usage_error(&format!("unknown argument '{}'", args[1]));
    }
    let Some(class) = MIL_CLASS.get() else {
        usage_error("pitch needs --mil-class <VF|VT|VO|VU|VS|VP>")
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
    let t1 = class.table_i().t1_s;
    let lim = alder_core::milspec::load_factors(class, MIL_BASIC_KG.get());
    let n_vl = class.table_i().n_min_vl;
    let r = match alder_core::milspec_pitch::compute_with(
        &contract,
        t1,
        &lim,
        n_vl,
        true,
        cm_alpha_dot,
    ) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        let a = alder_report::analyses::pitch(&r, MIL_BASIC_KG.get());
        collect::push(with_inputs(a, given));
        return 0;
    }
    print_issues(&r.issues);
    let force = |x: Option<f64>| x.map_or_else(|| "-".into(), |x| format!("{x:.0}"));
    println!("MIL-A-8861B(AS) 3.2.2 accelerated pitch manoeuvres (ESTIMATE: linear short-period model, designer's derivatives)");
    println!("\n  case                                         V m/s  n target  shape                 d deg  hold s  n peak  q' rad/s2  tail inertia N  tail up N  tail down N  reached");
    for k in &r.cases {
        println!(
            "  {:<44} {:>5.1} {:>8.2}  {:<20} {:>7.2} {:>7.2} {:>7.2} {:>10.2} {:>15} {:>10} {:>12} {:>8}",
            k.condition,
            k.v_eas_ms,
            k.n_target,
            k.shape,
            k.delta_deg,
            k.hold_s,
            k.n_peak,
            k.pitch_accel_rad_s2,
            k.tail_inertia_n
                .map(|x| format!("{x:.0}"))
                .unwrap_or_else(|| "-".into()),
            force(k.tail_total_n.map(|x| x.0)),
            force(k.tail_total_n.map(|x| x.1)),
            k.reached.label()
        );
    }
    if !r.recoveries.is_empty() {
        println!("\n3.2.2d recovery: abrupt opposite stop from the largest load factor of the 3.2.2a case");
        println!("  case                                         V m/s  n target  reversal s  n at far end  q' rad/s2  tail inertia N  tail up N  tail down N");
        for k in &r.recoveries {
            println!(
                "  {:<44} {:>5.1} {:>8.2} {:>11.2} {:>13.2} {:>10.2} {:>15} {:>10} {:>12}",
                k.condition,
                k.v_eas_ms,
                k.n_target,
                k.reversal_s,
                k.n_recovery,
                k.pitch_accel_rad_s2,
                force(k.tail_inertia_n),
                force(k.tail_total_n.map(|x| x.0)),
                force(k.tail_total_n.map(|x| x.1))
            );
        }
    }
    if r.entry_speeds.is_empty() {
        println!("\n3.2.2.1 speed of point A not computed: add [aero] (cl_max_clean).");
    } else {
        println!(
            "\n3.2.2.1 speed V_e at which point A (design limit load factor) is attained, m/s EAS"
        );
        println!("  condition                                    n limit  (a) formula  (b) pull-out  contract VA");
        for k in &r.entry_speeds {
            println!(
                "  {:<44} {:>7.2} {:>12.1} {:>13} {:>12.1}",
                k.condition,
                k.n_limit,
                k.v_a_ms,
                if k.v_b_ms.is_nan() {
                    "not reached".to_string()
                } else {
                    format!("{:.1}", k.v_b_ms)
                },
                k.contract_va_ms
            );
        }
        println!("  3.2.2.1 says V_e is either speed; compare your VA with both.");
    }
    println!("\n3.2.2.2 vertical translation (DLC or thrust vectoring) is not part of this command: see `alder mil-translate`.");
    for a in &r.assumptions {
        println!("\nAssumption: {a}");
    }
    0
}

fn oei_cmd(args: &[String]) -> i32 {
    let given = args;
    refuse_own_limits("oei", args);
    let (args, _) = extract_limits(args);
    let Some(path) = args.first() else {
        usage_error("oei needs a contract file")
    };
    if args.len() > 1 {
        usage_error(&format!("unknown argument '{}'", args[1]));
    }
    let Some(class) = MIL_CLASS.get() else {
        usage_error("oei needs --mil-class <VF|VT|VO|VU|VS|VP>")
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
    let lim = alder_core::milspec::load_factors(class, MIL_BASIC_KG.get());
    let r = match alder_core::milspec_oei::compute(&contract, &lim) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        let a = alder_report::analyses::oei(&r, MIL_BASIC_KG.get());
        collect::push(with_inputs(a, given));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "MIL-A-8861B(AS) 3.3.3.5 and 3.3.3.6 engine-out vertical-tail loads, limit (ESTIMATE)"
    );
    println!("\n  condition / engine / case                                                         V m/s     n  yaw Nm   fin force N  clause");
    for k in &r.cases {
        println!(
            "  {:<80} {:>6.1} {:>5.2} {:>8.0} {:>12.0}  {}",
            format!("{} / {} / {}", k.condition, k.engine, k.label),
            k.v_eas_ms,
            k.n,
            k.yaw_moment_nm,
            k.fin_force_n,
            k.clause
        );
    }
    for a in &r.assumptions {
        println!("\nAssumption: {a}");
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn spin_cmd(args: &[String]) -> i32 {
    let given = args;
    refuse_own_limits("spin", args);
    let (args, _) = extract_limits(args);
    let Some(path) = args.first() else {
        usage_error("spin needs a contract file")
    };
    let mut engines: Option<bool> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--engines" => {
                engines = Some(match args.get(i + 1).map(|s| s.as_str()) {
                    Some("wing") => true,
                    Some("fuselage") => false,
                    _ => usage_error("--engines needs wing or fuselage"),
                })
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
    }
    let Some(class) = MIL_CLASS.get() else {
        usage_error("spin needs --mil-class <VF|VT|VO|VU>")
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
    let wing_mounted = engines.unwrap_or_else(|| alder_core::milspec_spin::wing_mounted(&contract));
    let lim = alder_core::milspec::load_factors(class, MIL_BASIC_KG.get());
    let r = match alder_core::milspec_spin::compute(&contract, class, wing_mounted, &lim) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        let a =
            alder_report::analyses::spin(&r, wing_mounted, engines.is_some(), MIL_BASIC_KG.get());
        collect::push(with_inputs(a, given));
        return 0;
    }
    print_issues(&r.issues);
    println!("MIL-A-8861B(AS) 3.4 spins, Table II parameters (INERTIA values only: airloads are input-driven)");
    println!(
        "\n  row  type                      roll   pitch    yaw     n   (first loading condition)"
    );
    for k in &r.rows {
        println!(
            "  {:>3}  {:<24} {:>5.1} {:>7.1} {:>6.1} {:>6.2}",
            k.no, k.kind, k.roll, k.pitch, k.yaw, k.n
        );
    }
    println!(
        "\n  attachment inertia load per mass item, governing row (N, frame x aft, y right, z up)"
    );
    println!("  condition / item                                  mass kg  row  q rad/s       Fx          Fy          Fz    resultant");
    for k in &r.loads {
        println!(
            "  {:<48} {:>8.1} {:>4} {:>6.1} {:>10.0} {:>11.0} {:>11.0} {:>11.0}",
            format!("{} / {}", k.condition, k.item),
            k.mass_kg,
            k.row,
            k.pitch_rad_s,
            k.force_n[0],
            k.force_n[1],
            k.force_n[2],
            k.resultant_n
        );
    }
    for a in &r.assumptions {
        println!("\nAssumption: {a}");
    }
    0
}

/// `alder yaw` without `--mil-class`: 25.353 reversals (ultimate), 25.351 body side force and engine failure.
fn civil_yaw_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("yaw needs a contract file")
    };
    let json_out = match &args[1..] {
        [] => None,
        [flag, out] if flag == "--json" => Some(out.clone()),
        rest => usage_error(&format!("unknown argument '{}'", rest[0])),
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
    let far25 = contract.aircraft.cert_basis.is_part25();
    // Three independent parts: each says why when it is not computed.
    let reversal = alder_core::yaw::rudder_reversal(&contract);
    let failure = alder_core::engine_failure::compute(&contract);
    let body = if far25 {
        alder_core::tail25::body_side_forces(&contract)
    } else {
        Vec::new()
    };
    let mut json = serde_json::json!({});
    match &reversal {
        Ok(t) => {
            print_issues(&t.issues);
            println!("25.353 rudder control reversal, vertical tail side force, ULTIMATE loads");
            println!("\n  condition              speed   V m/s  clause     rudder deg  sideslip deg  side force N (ultimate)");
            for k in &t.cases {
                println!(
                    "  {:<22} {:<5} {:>7.1}  {:<10} {:>10.1} {:>13.2} {:>13.0}",
                    k.condition,
                    k.speed,
                    k.v_eas_ms,
                    k.clause,
                    k.rudder_deg,
                    k.sideslip_deg,
                    k.ultimate_n
                );
            }
            for a in &t.assumptions {
                println!("\nAssumption: {a}");
            }
            json = serde_json::from_str(&alder_core::yaw::to_json(t)).expect("json");
        }
        Err(issues) => {
            if far25 {
                print_issues(issues);
            }
        }
    }
    if far25 {
        if body.is_empty() {
            println!("\n25.351 fuselage side force not computed: give rudder.fuselage_cy_beta_per_rad (with [rudder] and VA)");
        } else {
            println!("\n25.351 fuselage side force, limit (ESTIMATE: q S_w Cy_beta beta, acts with the fin's sideslip force)");
            println!("\n  speed    V m/s  clause     sideslip deg  side force N");
            for k in &body {
                println!(
                    "  {:<7} {:>6.1}  {:<10} {:>12.2} {:>13.0}",
                    k.speed, k.v_eas_ms, k.clause, k.sideslip_deg, k.force_n
                );
            }
            json["body_side_force_25_351"] = body
                .iter()
                .map(|k| {
                    serde_json::json!({"speed": k.speed, "v_eas_ms": k.v_eas_ms, "clause": k.clause,
                        "sideslip_deg": k.sideslip_deg, "force_n": k.force_n})
                })
                .collect();
        }
    }
    match &failure {
        Ok(f) => {
            print_issues(&f.issues);
            println!(
                "\nEngine failure, {}, vertical tail side force (ESTIMATE: yaw time history)",
                if far25 { "25.367" } else { "23.367" }
            );
            println!("\n  condition              engine          speed   V m/s  clause         level     yaw moment N m  pilot t s  sideslip deg  yaw rate rad/s  fin force N");
            for k in &f.cases {
                println!(
                    "  {:<22} {:<15} {:<5} {:>7.1}  {:<13}  {:<8} {:>15.0} {:>10.2} {:>13.2} {:>15.3} {:>12.0}",
                    k.condition,
                    k.engine,
                    k.speed,
                    k.v_eas_ms,
                    k.clause,
                    if k.ultimate { "ULTIMATE" } else { "limit" },
                    k.yaw_moment_nm,
                    k.pilot_time_s,
                    k.max_sideslip_deg,
                    k.max_yaw_rate_rad_s,
                    k.fin_force_n
                );
            }
            for a in &f.assumptions {
                println!("\nAssumption: {a}");
            }
            json["engine_failure"] = alder_core::engine_failure::to_json(f);
        }
        Err(issues) => {
            print_issues(issues);
        }
    }
    // An error only when nothing could be computed.
    if reversal.is_err() && failure.is_err() && body.is_empty() {
        return 1;
    }
    if let Some(out) = json_out {
        let text = serde_json::to_string_pretty(&json).expect("json");
        if let Err(e) = save(&out, text) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    0
}

/// Civil `alder yaw` for the report: the 25.353 rudder reversals, the 25.351 body side force and the
/// engine failure of 23.367 / 25.367. A part that cannot be computed is listed with its reason.
fn collect_civil_yaw(args: &[String]) -> i32 {
    use alder_report::AnalysisGroup::Load;
    let (contract, _) = match contract_and_json("yaw", args) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let part25 = contract.aircraft.cert_basis.is_part25();
    let reversal = alder_core::yaw::rudder_reversal(&contract);
    let failure = alder_core::engine_failure::compute(&contract);
    let body = if part25 {
        alder_core::tail25::body_side_forces(&contract)
    } else {
        Vec::new()
    };
    let why = |issues: &[alder_core::contract::Issue]| {
        issues
            .iter()
            .map(|i| format!("{}: {}", i.path, i.message))
            .collect::<Vec<_>>()
            .join("; ")
    };
    if reversal.is_err() && failure.is_err() && body.is_empty() {
        for r in [reversal.err(), failure.err()].into_iter().flatten() {
            print_issues(&r);
        }
        return 1;
    }
    match reversal {
        Ok(t) => collect::push(alder_report::analyses::rudder_reversal(&t)),
        Err(issues) if part25 => collect::push(alder_report::analyses::not_computed(
            Load,
            "Rudder control reversal (ULTIMATE loads)",
            "14 CFR 25.353",
            &why(&issues),
        )),
        Err(_) => {}
    }
    if !body.is_empty() {
        collect::push(alder_report::analyses::body_side_force(&body));
    }
    match failure {
        Ok(f) => collect::push(alder_report::analyses::engine_failure(&f, part25)),
        Err(issues) => collect::push(alder_report::analyses::not_computed(
            Load,
            "Unsymmetrical loads from engine failure",
            if part25 {
                "14 CFR 25.367"
            } else {
                "14 CFR 23.367"
            },
            &why(&issues),
        )),
    }
    0
}

fn yaw_cmd(args: &[String]) -> i32 {
    let given = args;
    refuse_own_limits("yaw", args);
    let (args, _) = extract_limits(args);
    if MIL_CLASS.get().is_none() {
        if collect::active() {
            return collect_civil_yaw(&args);
        }
        return civil_yaw_cmd(&args);
    }
    let Some(path) = args.first() else {
        usage_error("yaw needs a contract file")
    };
    if args.len() > 1 {
        usage_error(&format!("unknown argument '{}'", args[1]));
    }
    let Some(class) = MIL_CLASS.get() else {
        usage_error("yaw needs --mil-class <VF|VT|VO|VU|VS|VP>")
    };
    if MIL_BASIC_KG.get().is_some() {
        usage_error("alder yaw does not use --mil-basic-kg: remove it");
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
    let reversed = class.is_fighter_or_trainer();
    let (cases, assumptions, issues) = match alder_core::tail25::yaw_mil(&contract, reversed) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        let a = alder_report::analyses::yaw(&cases, &assumptions, &issues);
        collect::push(with_inputs(a, given));
        return 0;
    }
    print_issues(&issues);
    println!("MIL-A-8861B(AS) 3.3.3 sideslip and yaw cases, vertical tail, limit (ESTIMATE: 25.351 rudder model, sudden control, n = 1)");
    println!("\n  case                                                       V m/s   side force N  clause");
    for k in &cases {
        println!(
            "  {:<56} {:>6.1} {:>14.0}  {}",
            format!("{} {}", k.surface, k.label),
            k.v_eas_ms,
            k.total_n,
            k.clause
        );
    }
    for a in &assumptions {
        println!("\nAssumption: {a}");
    }
    0
}

fn mil_check_cmd(args: &[String]) -> i32 {
    use alder_core::milspec_check as mc;
    only_flags(
        args,
        &[
            "--vl",
            "--vflutter",
            "--g",
            "--gain-db",
            "--phase-deg",
            "--surface",
            "--freeplay-deg",
            "--service-life",
            "--analysis-life",
            "--test-life",
        ],
        &[],
    );
    let num = |flag: &str| -> Option<f64> {
        args.iter().position(|a| a == flag).map(|i| {
            args.get(i + 1)
                .and_then(|v| v.parse().ok())
                .unwrap_or_else(|| usage_error(&format!("{flag} needs a number")))
        })
    };
    let surface = args.iter().position(|a| a == "--surface").map(|i| {
        args.get(i + 1)
            .and_then(|v| mc::Freeplay::parse(v))
            .unwrap_or_else(|| usage_error("--surface needs a surface kind, see usage"))
    });
    let input = mc::CheckInput {
        vl: num("--vl"),
        vflutter: num("--vflutter"),
        g: num("--g"),
        gain_db: num("--gain-db"),
        phase_deg: num("--phase-deg"),
        surface,
        freeplay_deg: num("--freeplay-deg"),
        service_life: num("--service-life"),
        analysis_life: num("--analysis-life"),
        test_life: num("--test-life"),
    };
    let checks = mc::run(&input).unwrap_or_else(|e| usage_error(&e));
    if collect::active() {
        let a = alder_report::analyses::mil_check(&checks);
        collect::push(with_inputs(a, args));
        return 0;
    }
    let mut failed = 0;
    for c in &checks {
        println!(
            "{}: {} = {} (limit {}) [{}]",
            if c.pass { "PASS" } else { "FAIL" },
            c.item,
            c.value,
            c.limit,
            c.clause
        );
        failed += usize::from(!c.pass);
    }
    eprintln!("note: {}", mc::NOTE);
    i32::from(failed > 0)
}

/// `alder mil-field`: MIL-A-8863C(AS) field roughness (3.9, 3.10.2, 3.11.3.7, 3.11.3.8).
fn mil_field_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("mil-field needs a contract file")
    };
    let mut inp = alder_core::milspec_field::FieldInput::default();
    let mut i = 1;
    while i < args.len() {
        let num = |name: &str| -> f64 {
            args.get(i + 1)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or_else(|| usage_error(&format!("{name} needs a number")))
        };
        match args[i].as_str() {
            "--type" => {
                let v = args.get(i + 1).cloned().unwrap_or_default();
                inp.airplane_type = Some(
                    alder_core::milspec_field::AirplaneType::parse(&v)
                        .unwrap_or_else(|| usage_error("--type is cb, lb, lbt, stol or ski")),
                );
            }
            "--max-speed-ms" => inp.max_speed_ms = Some(num("--max-speed-ms")),
            "--tire-k-npm" => inp.tire_k_npm = Some(num("--tire-k-npm")),
            "--strut-k-npm" => inp.strut_k_npm = Some(num("--strut-k-npm")),
            "--strut-c-nspm" => inp.strut_c_nspm = Some(num("--strut-c-nspm")),
            "--stroke-time-s" => inp.stroke_time_s = Some(num("--stroke-time-s")),
            "--skew-deg" => inp.skews_deg.push(num("--skew-deg")),
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let r = match alder_core::milspec_field::compute(&contract, &inp) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(with_inputs(alder_report::analyses::mil_field(&r), args));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!("MIL-A-8863C(AS) field roughness, Figure 1 (Navy version)");
    println!("\n  class                    wavelength m   height from m   height to m");
    for row in &r.roughness {
        println!(
            "  {:<24}{:>12.1}{:>15.4}{:>14.4}",
            row.class.name(),
            row.wavelength_m,
            row.height_lo_m,
            row.height_hi_m
        );
    }
    if !r.responses.is_empty() {
        println!("\n  ESTIMATE (quarter-car, your stiffness values): worst case per leg and case");
        println!("  clause                 case                                          leg          V m/s  L m   H m  skew  static N    peak N  peak/static  static m  beyond m  note");
        for x in &r.responses {
            let fin = |v: f64, w: usize, d: usize| {
                if v.is_finite() {
                    format!("{v:>w$.d$}")
                } else {
                    format!("{:>w$}", "-")
                }
            };
            println!(
                "  {:<22} {:<45} {:<12}{}{}{:>6.3}{:>6.0}{:>10.0}{:>10.0}{:>11.2}{:>10.3}{:>10.3}  {}",
                x.clause,
                x.case,
                x.leg,
                fin(x.speed_ms, 6, 1),
                fin(x.wavelength_m, 7, 1),
                x.height_m,
                x.skew_deg,
                x.static_n,
                x.peak_tire_n,
                x.ratio(),
                x.static_stroke_m,
                x.peak_stroke_m,
                x.note()
            );
        }
    }
    for a in &r.assumptions {
        eprintln!("note: {a}");
    }
    i32::from(errors > 0)
}

/// `alder mil-supplement`: MIL-A-8863C(AS) 3.8, 3.11.3.3, 3.11.3.10, 3.14.5.1 and 3.14.6.
fn mil_supplement_cmd(args: &[String]) -> i32 {
    use alder_core::milspec_supp as m;
    let get = |flag: &str| -> Option<f64> {
        args.iter().position(|a| a == flag).map(|i| {
            args.get(i + 1)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or_else(|| usage_error(&format!("{flag} needs a positive number")))
        })
    };
    if args.is_empty() {
        usage_error("mil-supplement needs at least one case flag");
    }
    only_flags(
        args,
        &[
            "--strut-pa",
            "--oil",
            "--tire-pa",
            "--vpa-kn",
            "--barricade-drag-n",
            "--bumper-landing-n",
            "--seat-g",
        ],
        &["--bumper-skid"],
    );
    if args.iter().any(|a| a == "--bumper-skid") && get("--bumper-landing-n").is_none() {
        usage_error("--bumper-skid applies with --bumper-landing-n only");
    }
    let r = m::run(&m::SuppInput {
        strut_pa: get("--strut-pa"),
        oil: get("--oil"),
        tire_pa: get("--tire-pa"),
        vpa_kn: get("--vpa-kn"),
        barricade_drag_n: get("--barricade-drag-n"),
        bumper_landing_n: get("--bumper-landing-n"),
        bumper_skid: args.iter().any(|a| a == "--bumper-skid"),
        seat_g: get("--seat-g"),
    })
    .unwrap_or_else(|e| usage_error(&e));
    if collect::active() {
        let notes = [
            (r.barricade_drag_n.is_some(), m::BARRICADE_NOTE),
            (r.bumper.is_some(), m::BUMPER_NOTE),
            (r.occupant.is_some(), m::OCCUPANT_NOTE),
        ]
        .iter()
        .filter(|(run, _)| *run)
        .map(|(_, n)| (*n).to_string())
        .collect();
        let a = alder_report::analyses::mil_supplement(&alder_report::analyses::MilSupplement {
            servicing: r.servicing,
            free_flight: r.free_flight,
            barricade: r.barricade_drag_n.map(|d| (d, r.barricade)),
            bumper: r.bumper,
            seat: r.occupant,
            notes,
        });
        collect::push(with_inputs(a, args));
        return 0;
    }
    println!("MIL-A-8863C(AS) supplemental cases (Navy version)");
    if !r.servicing.is_empty() {
        println!("\n  3.8 servicing variations (your recommended values, all 8 combinations; attainability of +15 % oil and temperature effects not checked)");
        for s in &r.servicing {
            println!(
                "  strut {:>12.0} Pa   oil {:>10.4}   tire {:>12.0} Pa   [{}]",
                s.strut_pressure_pa, s.oil_volume, s.tire_pressure_pa, s.label
            );
        }
    }
    if let Some(f) = &r.free_flight {
        println!(
            "\n  3.11.3.3 free-flight engagement (type (a) carrier landing): mean sinking speed {:.2} ft/s (sigma {:.2}), V_TD {:.1} kn, V_E {:.1} kn",
            f.mean_sink_fps, f.sigma_fps, f.touchdown_kn, f.engaging_kn
        );
        for c in &f.cases {
            println!(
                "  L/W {:.1}, touchdown {:.1} kn: pitching velocity {:+.4} rad/s (3.11.3.3(i)){}",
                c.lift_over_weight,
                c.touchdown_kn,
                c.pitch_rate_rad_s,
                if c.obstruction_applies {
                    ""
                } else {
                    "; obstruction run-over need not apply"
                }
            );
        }
        for n in &f.notes {
            eprintln!("note: {n}");
        }
    }
    if let Some(d) = r.barricade_drag_n {
        println!("\n  3.11.3.10 barricade engagement: drag {d:.0} N (user-supplied, from your detail specification) in the plane of the straps");
        for b in &r.barricade {
            println!(
                "  offset {:+.3} m   yaw moment about the centreline axis {:+.0} N m",
                b.offset_m, b.yaw_moment_nm
            );
        }
        eprintln!("note: {}", m::BARRICADE_NOTE);
    }
    if let Some((n, d, s)) = r.bumper {
        println!(
            "\n  3.14.5.1 tail bumper landing: vertical {n:.0} N, drag {d:.0} N, side {s:.0} N"
        );
        eprintln!("note: {}", m::BUMPER_NOTE);
    }
    let mut failed = false;
    if let Some((g, margin)) = r.occupant {
        println!("\n  3.14.6 occupant peak vertical load factor {g:.1} (limit 20): margin {margin:.1}  {}", if margin >= 0.0 { "OK" } else { "EXCEEDS" });
        failed = margin < 0.0;
        eprintln!("note: {}", m::OCCUPANT_NOTE);
    }
    i32::from(failed)
}

/// `alder mil-gear`: MIL-A-8863C(AS) supplemental gear, arresting and catapult loads.
fn mil_gear_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("mil-gear needs a contract file")
    };
    let mut inp = alder_core::milspec_gear::GearInput::default();
    let (mut hook_z, mut bump_x, mut bump_z) = (None, None, None);
    let mut i = 1;
    while i < args.len() {
        let num = |name: &str| -> f64 {
            args.get(i + 1)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or_else(|| usage_error(&format!("{name} needs a number")))
        };
        match args[i].as_str() {
            "--carrier" => {
                inp.carrier = true;
                i += 1;
                continue;
            }
            "--bumper-skid" => {
                inp.bumper_skid = true;
                i += 1;
                continue;
            }
            "--n-ground" => inp.n_ground = Some(num("--n-ground")),
            "--steering-torque-nm" => inp.steering_torque_nm = Some(num("--steering-torque-nm")),
            "--hook-n" => inp.hook_force_n = Some(num("--hook-n")),
            "--thrust-n" => inp.thrust_n = Some(num("--thrust-n")),
            "--holdback-deg" => inp.holdback_deg = Some(num("--holdback-deg")),
            "--tow-n" => inp.tow_force_n = Some(num("--tow-n")),
            "--primary-mission-kg" => {
                inp.primary_mission_kg = Some(num("--primary-mission-kg"));
            }
            "--hook-radius-m" => inp.hook_radius_m = Some(num("--hook-radius-m")),
            "--thrust-cold-n" => inp.thrust_cold_n = Some(num("--thrust-cold-n")),
            "--hook-z-m" => hook_z = Some(num("--hook-z-m")),
            "--bumper-x-m" => bump_x = Some(num("--bumper-x-m")),
            "--bumper-z-m" => bump_z = Some(num("--bumper-z-m")),
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
    }
    if let Err(e) = inp.set_points(hook_z, bump_x, bump_z) {
        usage_error(&e);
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
    let r = match alder_core::milspec_gear::compute(&contract, &inp) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(with_inputs(alder_report::analyses::mil_gear(&r), args));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "MIL-A-8863C(AS) supplemental gear, arresting and catapult loads, limit (Navy version)"
    );
    println!("\n  case                                                leg           vertical N   drag N (aft)   side N  clause");
    for k in &r.cases {
        for l in &k.legs {
            println!(
                "  {:<52}{:<12}{:>12.0}{:>15.0}{:>9.0}  {}",
                k.label, l.leg, l.vertical_n, l.drag_n, l.side_n, k.clause
            );
        }
    }
    println!("\n  handling case                  point            forward N   lateral N   vertical N  clause");
    for h in &r.handling {
        println!(
            "  {:<30} {:<14}{:>11.0}{:>12.0}{:>12.0}  {}  [{}]",
            h.label, h.point, h.forward_n, h.lateral_n, h.vertical_n, h.clause, h.note
        );
    }
    if !r.wheels.is_empty() {
        println!("\n  single-wheel loads (dual-wheel units)");
        for w in &r.wheels {
            println!(
                "  {:<60} {:<12}{:>12.0} N  {}",
                w.case, w.leg, w.wheel_vertical_n, w.clause
            );
        }
    }
    for (label, v, unit) in &r.catapult {
        println!("\n  {label}: {v:.2} {unit}");
    }
    for a in &r.assumptions {
        eprintln!("note: {a}");
    }
    i32::from(errors > 0)
}

/// `alder mil-flutter`: MIL-A-8870C(AS) flutter margin envelope.
fn mil_flutter_cmd(args: &[String]) -> i32 {
    use alder_core::milspec_flutter as f;
    let Some(path) = args.first() else {
        usage_error("mil-flutter needs an envelope CSV file")
    };
    only_flags(&args[1..], &["--aeroacoustic-pa", "--vibro-hours"], &[]);
    let get = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    if get("--aeroacoustic-pa").is_some() != get("--vibro-hours").is_some() {
        usage_error("--aeroacoustic-pa and --vibro-hours go together");
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            error_line!("Error: could not read '{path}': {e}. Check the path.");
            collect::message(&format!("could not read the envelope CSV: {e}"));
            return 1;
        }
    };
    let res = f::parse_points(&text).and_then(|p| f::envelope(&p).map(|r| (p, r)));
    let (points, rows) = match res {
        Ok(r) => r,
        Err(e) => {
            error_line!("Error: {e}");
            collect::message(&e);
            return 1;
        }
    };
    let vibro = match (get("--aeroacoustic-pa"), get("--vibro-hours")) {
        (Some(p), Some(h)) => match (p.parse::<f64>(), h.parse::<f64>()) {
            (Ok(p), Ok(h)) => Some(f::vibroacoustic(p, h)),
            _ => usage_error("--aeroacoustic-pa and --vibro-hours need numbers"),
        },
        _ => None,
    };
    if collect::active() {
        let a = alder_report::analyses::mil_flutter(&points, &rows, vibro);
        collect::push(with_inputs(a, args));
        return 0;
    }
    println!("MIL-A-8870C(AS) 3.1.1 required flutter boundary (Navy version): 15 % equivalent-airspeed margin, damping g >= 0.03");
    println!("\n  point         VL Ve m/s  req Ve @ const M  req M @ const alt  req Ve @ const alt   margin @ M   margin @ alt  damping  result");
    let mut fail = false;
    for r in &rows {
        let pc = |v: Option<f64>| v.map_or("-".to_string(), |x| format!("{:.1} %", x * 100.0));
        let res = match r.pass {
            Some(true) => "PASS",
            Some(false) => {
                fail = true;
                "FAIL"
            }
            None => "no flutter data",
        };
        let d = r.damping_ok.map_or("-", |ok| if ok { "ok" } else { "LOW" });
        println!(
            "  {:<12}{:>10.1}{:>18.1}{:>18.3}{:>20.1}{:>13}{:>14}{:>9}  {}",
            r.label,
            r.vl_eas_mps,
            r.req_eas_const_mach_mps,
            r.req_mach_const_alt,
            r.req_eas_const_alt_mps,
            pc(r.margin_const_mach),
            pc(r.margin_const_alt),
            d,
            res
        );
    }
    if let Some((dp, eh)) = vibro {
        println!("\n  3.1.2.2: design aeroacoustic pressure {dp:.1} Pa (factor 1.5), vibroacoustic fatigue exposure to demonstrate {eh:.1} h (scatter factor 2)");
    }
    eprintln!("note: {}", f::NOTE);
    i32::from(fail)
}

/// `alder mil-balance`: MIL-A-8870C(AS) balance-weight design loads.
fn mil_balance_cmd(args: &[String]) -> i32 {
    use alder_core::milspec_flutter as f;
    only_flags(args, &["--mass-kg", "--mode-hz"], &[]);
    let get = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    let m: f64 = get("--mass-kg")
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| usage_error("--mass-kg needs the balance-weight mass in kg"));
    let hz = get("--mode-hz").map(|v| {
        v.parse::<f64>().unwrap_or_else(|_| {
            usage_error("--mode-hz needs the highest flutter-mode frequency in Hz")
        })
    });
    match f::balance_weight(m, hz) {
        Ok(b) => {
            if collect::active() {
                let a = alder_report::analyses::mil_balance(m, &b);
                collect::push(with_inputs(a, args));
                return 0;
            }
            println!("MIL-A-8870C(AS) 3.2.1.1.1.3 balance-weight attachment design loads for {m} kg (Navy version)");
            println!("  normal to the control surface plane: limit {:.0} N (100 g), repeated {:.0} N (60 g) for {:.0} cycles", b.normal_limit_n, b.normal_repeated_n, b.repeated_cycles);
            println!("  in the other two directions:         limit {:.0} N (50 g), repeated {:.0} N (30 g) for {:.0} cycles", b.inplane_limit_n, b.inplane_repeated_n, b.repeated_cycles);
            if let Some(h) = b.min_weight_hz {
                println!("  3.2.1.1.1.2: installed balance-weight natural frequency at least {h:.1} Hz (twice the flutter mode)");
            }
            0
        }
        Err(e) => {
            error_line!("Error: {e}");
            collect::message(&e);
            1
        }
    }
}

/// Refuse the `alder mil-spectrum` flags that the other flags leave without an effect.
fn spectrum_flags_apply(
    args: &[String],
    flared: bool,
    landing_type: Option<alder_core::milspec_landing::LandingType>,
) {
    let given = |f: &str| args.iter().any(|a| a == f);
    let first = |flags: &[&'static str]| flags.iter().copied().find(|f| given(f));
    if !given("--landings") {
        if let Some(f) = first(&["--kind", "--type", "--vv-fps", "--sigma-fps", "--vpa-kn"]) {
            usage_error(&format!("{f} applies with --landings only"));
        }
    }
    let speeds = first(&["--vv-fps", "--sigma-fps"]);
    match (landing_type, speeds) {
        (Some(_), Some(f)) => usage_error(&format!(
            "--type gives the sinking speeds: remove {f}, or remove --type"
        )),
        (None, Some(f)) if flared => usage_error(&format!(
            "the flared column of Table I is fixed: remove {f}"
        )),
        _ => {}
    }
    if let Some(t) = landing_type {
        let flared_type = t == alder_core::milspec_landing::LandingType::Flared;
        if given("--kind") && flared != flared_type {
            usage_error("--kind and --type disagree: give one of them");
        }
    } else if given("--vpa-kn") {
        usage_error("--vpa-kn applies with --type only");
    }
    if !given("--exceedance") {
        if let Some(f) = first(&["--life-hours", "--flight-hours", "--seed", "--sequence-csv"]) {
            usage_error(&format!("{f} applies with --exceedance only"));
        }
    }
    // On the command line a flight sequence is made only to be written; the report summarises one
    // from --flight-hours.
    let (needed, needs) = if collect::active() {
        (given("--flight-hours"), "--flight-hours")
    } else {
        (given("--sequence-csv"), "--sequence-csv")
    };
    if !needed {
        if let Some(f) = first(&["--flight-hours", "--seed"]) {
            usage_error(&format!("{f} applies with {needs} only"));
        }
    }
}

/// `alder mil-spectrum`: MIL-A-8866C(AS) fatigue usage spectrum.
fn mil_spectrum_cmd(args: &[String]) -> i32 {
    use alder_core::milspec_fatigue as f;
    only_flags(
        args,
        &[
            "--landings",
            "--kind",
            "--vv-fps",
            "--sigma-fps",
            "--type",
            "--vpa-kn",
            "--taxi-runs",
            "--catapults",
            "--arrestments",
            "--touch-and-go",
            "--gag-cycles",
            "--life-hours",
            "--exceedance",
            "--flight-hours",
            "--seed",
            "--sequence-csv",
            "--vh-fraction",
            "--json",
        ],
        &["--transport"],
    );
    let get = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    let num = |flag: &str| -> Option<f64> {
        get(flag).map(|v| {
            v.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .unwrap_or_else(|| usage_error(&format!("{flag} needs a number")))
        })
    };
    let flared = match get("--kind").map(String::as_str) {
        None | Some("non-flared") => false,
        Some("flared") => true,
        Some(_) => usage_error("--kind needs flared or non-flared"),
    };
    let (vv, sg) = (num("--vv-fps"), num("--sigma-fps"));
    let landing_type = get("--type").map(|t| {
        alder_core::milspec_landing::LandingType::parse(t)
            .unwrap_or_else(|| usage_error("--type needs cb-a, cb-bc, cb-d, flared, lbt or stol"))
    });
    spectrum_flags_apply(args, flared, landing_type);
    let mut inp = f::SpectrumInput {
        usage: f::Usage {
            landings: num("--landings").unwrap_or(0.0),
            flared,
            vv_fps: vv,
            sigma_fps: sg,
            taxi_runs: num("--taxi-runs").unwrap_or(0.0),
            catapults: num("--catapults").unwrap_or(0.0),
            arrestments: num("--arrestments").unwrap_or(0.0),
            touch_and_go: num("--touch-and-go").unwrap_or(0.0),
            ground_air_ground: num("--gag-cycles").unwrap_or(0.0),
            large_transport: args.iter().any(|a| a == "--transport"),
        },
        landing_type,
        vpa_kn: num("--vpa-kn"),
        ..Default::default()
    };
    if let Some(path) = get("--exceedance") {
        inp.life_hours = num("--life-hours");
        if inp.life_hours.is_none_or(|h| h <= 0.0) {
            usage_error("--exceedance needs --life-hours (service life in flight hours)")
        }
        match std::fs::read_to_string(path) {
            Ok(t) => inp.exceedance = Some((format!("'{path}'"), t)),
            Err(e) => {
                error_line!("Error: could not read '{path}': {e}. Check the path.");
                let name = std::path::Path::new(path)
                    .file_name()
                    .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                collect::message(&format!("could not read '{name}': {e}"));
                return 1;
            }
        }
        // the report summarises the dealing; on the command line it is only made to be written
        if get("--sequence-csv").is_some() || (collect::active() && get("--flight-hours").is_some())
        {
            inp.sequence = true;
            inp.flight_hours = num("--flight-hours");
            inp.seed = num("--seed");
        }
    }
    inp.vh_fraction = num("--vh-fraction");
    let r = match f::spectrum(&inp) {
        Ok(r) => r,
        Err(f::SpectrumError::Input(e)) => usage_error(&e),
        Err(f::SpectrumError::Usage(e)) => {
            error_line!("Error: {e}");
            collect::message(&e);
            return 2;
        }
        Err(f::SpectrumError::Data(e)) => {
            error_line!("Error: {e}");
            let e = match get("--exceedance") {
                Some(path) => {
                    let name = std::path::Path::new(path)
                        .file_name()
                        .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                    e.replace(path.as_str(), &name)
                }
                None => e,
            };
            collect::message(&e);
            return 1;
        }
    };
    if collect::active() {
        let a = alder_report::analyses::mil_spectrum(&alder_report::analyses::MilSpectrum {
            rows: &r.rows,
            notes: &r.notes,
            bands: &r.bands,
            life_hours: r.life_hours,
            sequence: r.sequence.as_ref().map(|q| {
                // one CSV line per event, "flight,event,nz"
                let mut per_flight = std::collections::BTreeMap::<&str, usize>::new();
                for line in q.csv.lines().skip(1) {
                    *per_flight
                        .entry(line.split(',').next().unwrap_or(""))
                        .or_default() += 1;
                }
                let events = per_flight.values().sum();
                let most = per_flight.values().copied().max().unwrap_or(0);
                (q.flights, q.seed, events, most)
            }),
            gust: r.gust.clone(),
        });
        collect::push(with_inputs(a, args));
        return 0;
    }
    println!("MIL-A-8866C(AS) usage spectrum per service life (Navy version); analysis runs 4 lives, test 2 lives (3.3.2)");
    println!("\n  clause            event                                                        level                                             cycles/life    x4 (analysis)   x2 (test)  note");
    for x in &r.rows {
        let (a, t) = f::scatter_lives(x.cycles);
        println!(
            "  {:<17} {:<60} {:<50}{:>11.2}{:>16.2}{:>12.2}  {}",
            x.clause, x.event, x.level, x.cycles, a, t, x.note
        );
    }
    if let Some(hours) = r.life_hours {
        println!("\n  3.5 maneuver spectrum from your exceedance table ({hours} flight hours per life; bands loaded at the UPPER edge, an ALDER choice)");
        println!("  nz from   nz to (load level)   occurrences/life");
        for x in &r.bands {
            println!(
                "  {:>7.2}   {:>7.2}             {:>12.2}",
                x.lower, x.upper, x.occurrences
            );
        }
        if let (Some(q), Some(out)) = (&r.sequence, get("--sequence-csv")) {
            if let Err(e) = std::fs::write(out, &q.csv) {
                error_line!("Error: could not write '{out}': {e}. Check the folder exists.");
                return 1;
            }
            eprintln!("note: {} flights dealt at random with seed {} written to {out}; the dealing is an ALDER choice (3.3.1 asks for random order consistent with flight-by-flight operation).", q.flights, q.seed);
        }
    }
    let mut status = 0;
    if let Some((ok, msg)) = &r.gust {
        println!(
            "\n  3.6 gust usage: {msg}: {}",
            if *ok { "PASS" } else { "FAIL" }
        );
        if !ok {
            status = 1;
        }
    }
    for n in &r.notes {
        eprintln!("note: {n}");
    }
    if let Some(out) = get("--json") {
        if let Err(e) = std::fs::write(out, f::spectrum_json(&r)) {
            error_line!("Error: could not write '{out}': {e}. Check the folder exists.");
            return 1;
        }
    }
    status
}

/// `alder jssg`: JSSG-2006 program blanks and the landing attitude combinations.
fn jssg_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("jssg needs a program file (TOML)")
    };
    only_flags(&args[1..], &["--json"], &[]);
    let json = args.iter().position(|a| a == "--json").map(|i| {
        args.get(i + 1)
            .cloned()
            .unwrap_or_else(|| usage_error("--json needs an output path"))
    });
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            error_line!("Error: could not read '{path}': {e}. Check the path.");
            return 1;
        }
    };
    let spec = match alder_core::jssg::parse(&text) {
        Ok(s) => s,
        Err(e) => {
            error_line!("Error: {e}");
            return 1;
        }
    };
    let r = alder_core::jssg::compute(&spec);
    if collect::active() {
        collect::push(alder_report::analyses::jssg(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "JSSG-2006 program record{}",
        if r.program.is_empty() {
            String::new()
        } else {
            format!(": {}", r.program)
        }
    );
    println!("\n  clause      item                                                                                  value                         source");
    for e in &r.entries {
        println!(
            "  {:<11} {:<84}{:<30}{}",
            e.clause, e.item, e.value, e.source
        );
    }
    if !r.unfilled.is_empty() {
        println!("\n  unfilled blanks (JSSG-2006 leaves these to the program specification):");
        for u in &r.unfilled {
            println!("    {u}");
        }
    }
    if !r.landing_points.is_empty() {
        println!(
            "\n  3.2.10.3 landing attitudes     roll deg   yaw deg  pitch deg  sink m/s  sink"
        );
        for p in &r.landing_points {
            println!(
                "  {:<42}{:>7.2}{:>10.2}{:>11.2}{:>10.2}  {}",
                p.label, p.roll_deg, p.yaw_deg, p.pitch_deg, p.sink_mps, p.sink_kind
            );
        }
    }
    for a in &r.assumptions {
        eprintln!("note: {a}");
    }
    if let Some(out) = json {
        match serde_json::to_string_pretty(&r) {
            Ok(t) => {
                if let Err(e) = save(&out, t) {
                    error_line!("Error: could not write '{out}': {e}. Check the folder exists.");
                    return 1;
                }
            }
            Err(e) => {
                error_line!("Error: {e}");
                return 1;
            }
        }
    }
    i32::from(errors > 0)
}

/// `alder mil-ground`: MIL-A-8863C(AS) ground maneuvering and handling loads.
fn mil_ground_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("mil-ground needs a contract file")
    };
    let mut landing = None;
    let mut jacks = Vec::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--jack-point" => jacks.push(
                args.get(i + 1)
                    .and_then(|v| v.rsplit_once('='))
                    .and_then(|(name, f)| Some((name, f.parse::<f64>().ok()?)))
                    .filter(|(_, f)| *f > 0.0 && f.is_finite())
                    .unwrap_or_else(|| {
                        usage_error("--jack-point needs <name>=<static vertical reaction in N>")
                    }),
            ),
            "--landing-kg" => {
                landing = Some(
                    args.get(i + 1)
                        .and_then(|v| v.parse::<f64>().ok())
                        .filter(|v| *v > 0.0)
                        .unwrap_or_else(|| usage_error("--landing-kg needs a mass in kg")),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let r = match alder_core::milspec_ground::compute(&contract, landing) {
        Ok(mut r) => {
            r.handling.extend(
                jacks
                    .iter()
                    .map(|(n, f)| alder_core::milspec_ground::jack_point(n, *f)),
            );
            r
        }
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(with_inputs(alder_report::analyses::mil_ground(&r), args));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "MIL-A-8863C(AS) ground maneuvering and handling, limit loads (Navy version): maximum design weight {:.0} N, landing design weight {:.0} N",
        r.weight_max_n, r.weight_landing_n
    );
    println!("\n  case                                                leg           vertical N   drag N (aft)   side N  clause");
    for k in &r.cases {
        for l in &k.legs {
            println!(
                "  {:<52}{:<12}{:>12.0}{:>15.0}{:>9.0}  {}",
                k.label, l.leg, l.vertical_n, l.drag_n, l.side_n, k.clause
            );
        }
    }
    println!("\n  handling case                  point            forward N   lateral N   vertical N  clause");
    for h in &r.handling {
        println!(
            "  {:<30} {:<14}{:>11.0}{:>12.0}{:>12.0}  {}  [{}]",
            h.label, h.point, h.forward_n, h.lateral_n, h.vertical_n, h.clause, h.note
        );
    }
    for a in &r.assumptions {
        eprintln!("note: {a}");
    }
    i32::from(errors > 0)
}

/// `alder mil-landing`: MIL-A-8863C(AS) Table I design sinking speed.
fn mil_landing_cmd(args: &[String]) -> i32 {
    only_flags(args, &["--type", "--vpa-kn"], &[]);
    let get = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    let t = get("--type")
        .and_then(|v| alder_core::milspec_landing::LandingType::parse(v))
        .unwrap_or_else(|| usage_error("--type needs cb-a, cb-bc, cb-d, flared, lbt or stol"));
    let vpa: f64 = get("--vpa-kn")
        .and_then(|v| v.parse().ok())
        .filter(|v: &f64| *v > 0.0)
        .unwrap_or_else(|| usage_error("--vpa-kn needs the power approach speed in knots"));
    use alder_core::milspec_landing as l;
    let v_td = l::touchdown_kn(vpa);
    let s = l::sink_speed(t, v_td);
    if collect::active() {
        let name = get("--type").map_or("", |s| s.as_str());
        let a = alder_report::analyses::mil_landing(name, v_td, &s, s.design_fps * 0.3048);
        collect::push(with_inputs(a, args));
        return 0;
    }
    println!(
        "MIL-A-8863C(AS) Table I (Navy version), 3.11.3.1: mean touchdown speed 1.05 VPA = {:.1} kn",
        v_td
    );
    println!(
        "sinking speed: mean {:.2} ft/s, sigma {:.2}, skewness {}, P0 {:e}",
        s.mean_fps, s.sigma_fps, s.skew, s.p0
    );
    println!(
        "design (extreme) sinking speed = mean + {:.3} sigma = {:.2} ft/s ({:.2} m/s){}",
        s.k,
        s.design_fps,
        s.design_fps * 0.3048,
        if s.skew != 0.0 {
            format!("  [{}]", l::SKEW_NOTE)
        } else {
            String::new()
        }
    );
    eprintln!("note: {}", l::NOTE);
    0
}

/// Refuse everything but the listed flags: `values` take one value each, `switches` none.
fn only_flags(args: &[String], values: &[&str], switches: &[&str]) {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if values.contains(&a.as_str()) {
            if it.next().is_none() {
                usage_error(&format!("{a} needs a value"));
            }
        } else if !switches.contains(&a.as_str()) {
            usage_error(&format!("unknown argument '{a}'"));
        }
    }
}

/// Refuse the arguments after the first `n`.
fn no_more(args: &[String], n: usize) {
    if let Some(a) = args.get(n) {
        usage_error(&format!("unknown argument '{a}'"));
    }
}

/// The flags that give your own limit load factors.
const OWN_LIMITS: [&str; 5] = ["--n-pos", "--n-neg", "--n-vd-neg", "--ude-vc", "--ude-vd"];

/// For the commands that take their load factors from `--mil-class` or the certification basis only.
fn refuse_own_limits(command: &str, args: &[String]) {
    if let Some(f) = args.iter().find(|a| OWN_LIMITS.contains(&a.as_str())) {
        usage_error(&format!(
            "alder {command} does not use your own limits: remove {f}"
        ));
    }
}

/// The limit flags choose the load factors of `cert_basis = "none"` only.
fn refuse_unused_limits(c: &Contract, limits: &Option<alder_core::vn_user::UserLimits>) {
    let none = c.aircraft.cert_basis == alder_core::contract::CertBasis::None;
    if !none && (limits.is_some() || MIL_CLASS.get().is_some()) {
        usage_error("the limit flags (--mil-class, --mil-basic-kg, --n-pos, --n-neg, ...) apply to cert_basis = \"none\" only: this contract's certification basis sets the load factors. Remove them.");
    }
}

fn usage_error(msg: &str) -> ! {
    // Run by the report or the interface: give the message back instead of ending the process.
    if collect::active() {
        collect::bail(msg);
    }
    error_line!("Error: {msg}\n{USAGE}");
    std::process::exit(2);
}

fn validate_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("validate needs a contract file")
    };
    no_more(args, 3);
    let manifest_out = match args.get(1).map(String::as_str) {
        Some("--manifest") => Some(
            args.get(2)
                .unwrap_or_else(|| usage_error("--manifest needs a path")),
        ),
        Some(other) => usage_error(&format!("unknown argument '{other}'")),
        None => None,
    };
    let bytes = match alder_core::input::read(path) {
        Ok(b) => b,
        Err(e) => {
            error_line!("Error: cannot read '{path}': {e}. Check the path and permissions.");
            return 1;
        }
    };
    let text = match alder_core::input::text(&bytes) {
        Ok(t) => t,
        Err(e) => {
            error_line!("Error: cannot read '{path}': {e}");
            return 1;
        }
    };
    let parsed = if path.ends_with(".json") {
        Contract::from_json_str(text)
    } else {
        Contract::from_toml_str(text)
    };
    let contract = match parsed {
        Ok(c) => c,
        Err(e) => {
            error_line!("Error: {e}. Fix the file and run 'alder validate' again.");
            return 1;
        }
    };
    let issues = validate(&contract);
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    for i in &issues {
        let tag = if i.severity == Severity::Error {
            "error"
        } else {
            "warning"
        };
        println!("{tag}: {}: {} -> {}", i.path, i.message, i.action);
    }
    println!("{} error(s), {} warning(s)", errors, issues.len() - errors);
    if errors == 0 {
        if let Some(out) = manifest_out {
            let m = RunManifest::new(&bytes, SCHEMA_VERSION);
            if let Err(e) = std::fs::write(out, m.to_json_string()) {
                error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
                return 1;
            }
        }
        0
    } else {
        1
    }
}

fn load_contract(path: &str) -> Result<Contract, String> {
    let bytes = alder_core::input::read(path)
        .map_err(|e| format!("cannot read '{path}': {e}. Check the path and permissions."))?;
    let text = alder_core::input::text(&bytes).map_err(|e| format!("cannot read '{path}': {e}"))?;
    let parsed = if path.ends_with(".json") {
        Contract::from_json_str(text)
    } else {
        Contract::from_toml_str(text)
    };
    let c = parsed.map_err(|e| format!("{e}. Fix the file and run 'alder validate' again."))?;
    CS_BASIS.store(
        c.aircraft.cert_basis.is_easa(),
        std::sync::atomic::Ordering::Relaxed,
    );
    Ok(c)
}

/// A result for the report, with the values the command line gave.
fn with_inputs(mut a: alder_report::Analysis, args: &[String]) -> alder_report::Analysis {
    a.inputs = alder_report::analyses::flag_inputs(args);
    a
}

fn print_issues(issues: &[alder_core::contract::Issue]) -> usize {
    collect::issues(issues);
    let mut errors = 0;
    for i in issues {
        let tag = if i.severity == Severity::Error {
            errors += 1;
            "error"
        } else {
            "warning"
        };
        let line = format!("{tag}: {}: {} -> {}", i.path, i.message, i.action);
        // stdout of `alder report` lists only the files it wrote
        if collect::active() {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    }
    errors
}

/// Pull the user-defined limit flags out of `args`: returns the remaining arguments and the limits
/// (present when `--n-pos` and `--n-neg` are given). For `cert_basis = "none"` contracts.
fn extract_limits(args: &[String]) -> (Vec<String>, Option<alder_core::vn_user::UserLimits>) {
    let (rest, lim, _) = extract_limits_mil(args);
    (rest, lim)
}

/// `--mil-class` and `--mil-basic-kg` of the command being run. Reset between the commands that
/// `alder report` runs, so one never inherits another's.
static MIL_CLASS: Setting<alder_core::milspec::MilClass> = Setting::new();
static MIL_BASIC_KG: Setting<f64> = Setting::new();

struct Setting<T>(std::sync::Mutex<Option<T>>);

impl<T: Copy> Setting<T> {
    const fn new() -> Self {
        Setting(std::sync::Mutex::new(None))
    }
    fn set(&self, v: T) {
        *self.0.lock().expect("setting lock") = Some(v);
    }
    fn get(&self) -> Option<T> {
        *self.0.lock().expect("setting lock")
    }
    fn clear(&self) {
        *self.0.lock().expect("setting lock") = None;
    }
}

fn reset_mil_class() {
    MIL_CLASS.clear();
    MIL_BASIC_KG.clear();
}

/// Like [`extract_limits`], plus `--mil-class <VF|VT|VO|VU|VS|VP>`: MIL-A-8861B(AS) Table I limits.
fn extract_limits_mil(
    args: &[String],
) -> (
    Vec<String>,
    Option<alder_core::vn_user::UserLimits>,
    Option<alder_core::milspec::MilClass>,
) {
    let mut mil = None;
    let mut filtered = Vec::new();
    let mut k = 0;
    while k < args.len() {
        if args[k] == "--mil-class" {
            let v = args.get(k + 1).map(|s| s.as_str()).unwrap_or("");
            mil = Some(alder_core::milspec::MilClass::parse(v).unwrap_or_else(|| {
                usage_error("--mil-class needs one of VF, VA, VT, VO, VU, VS, VW, VR, VP")
            }));
            k += 2;
        } else if args[k] == "--mil-basic-kg" {
            let v = args
                .get(k + 1)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| *v > 0.0)
                .unwrap_or_else(|| usage_error("--mil-basic-kg needs a positive number (kg)"));
            MIL_BASIC_KG.set(v);
            k += 2;
        } else {
            filtered.push(args[k].clone());
            k += 1;
        }
    }
    if let Some(c) = mil {
        MIL_CLASS.set(c);
    }
    let args = &filtered[..];
    // Flags that could not take effect are refused, not dropped.
    let given = |f: &str| args.iter().any(|a| a == f);
    let own = OWN_LIMITS.into_iter().any(given);
    if own && (mil.is_some() || MIL_BASIC_KG.get().is_some()) {
        usage_error("give either --mil-class or your own limits (--n-pos, --n-neg, ...), not both")
    }
    if own && !(given("--n-pos") && given("--n-neg")) {
        usage_error("your own limits need both --n-pos and --n-neg")
    }
    if MIL_BASIC_KG.get().is_some() && mil.is_none() {
        usage_error("--mil-basic-kg applies with --mil-class only")
    }
    let mut rest = Vec::new();
    let (mut n_pos, mut n_neg, mut n_e, mut u_c, mut u_d) = (None, None, 0.0, None, None);
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        if matches!(
            flag,
            "--n-pos" | "--n-neg" | "--n-vd-neg" | "--ude-vc" | "--ude-vd"
        ) {
            let v = args
                .get(i + 1)
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or_else(|| usage_error(&format!("{flag} needs a number")));
            match flag {
                "--n-pos" => n_pos = Some(v),
                "--n-neg" => n_neg = Some(v),
                "--n-vd-neg" => n_e = v,
                "--ude-vc" => u_c = Some(v),
                _ => u_d = Some(v),
            }
            i += 2;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    let lim = match (n_pos, n_neg) {
        (Some(p), Some(n)) => Some(alder_core::vn_user::UserLimits {
            n_pos: p,
            n_neg: n,
            n_vd_neg: n_e,
            ude_vc_fps: u_c,
            ude_vd_fps: u_d,
            ude_vg_fps: None,
        }),
        _ => None,
    };
    match (mil, lim) {
        (Some(c), None) => (rest, Some(alder_core::milspec::limits(c)), mil),
        (m, l) => (rest, l, m),
    }
}

/// The limit flags of the commands that write files (`report`, `fea`). Those files state which
/// limits were used, so an incomplete or contradictory set of flags is an error here.
#[allow(clippy::type_complexity)]
fn output_limits(
    args: &[String],
) -> (
    Vec<String>,
    Option<alder_core::vn_user::UserLimits>,
    Option<(alder_core::milspec::MilClass, Option<f64>)>,
) {
    reset_mil_class();
    let (rest, limits, class) = extract_limits_mil(args);
    let mil = class.map(|c| (c, MIL_BASIC_KG.get()));
    (rest, limits, mil)
}

/// V-n for a contract: Part 23 or 25 by `cert_basis`, the user-defined limits for `none`, or the
/// pinned plugin's envelope for `plugin` (plugins are searched relative to `contract_path`).
fn compute_vn(
    c: &alder_core::contract::Contract,
    lim: &Option<alder_core::vn_user::UserLimits>,
    contract_path: &str,
) -> Result<alder_core::vn::VnResult, Vec<alder_core::contract::Issue>> {
    match (c.aircraft.cert_basis, lim) {
        (alder_core::contract::CertBasis::Plugin, _) => {
            alder_plugin::runtime::compute_vn(c, std::path::Path::new(contract_path))
        }
        (alder_core::contract::CertBasis::None, Some(l)) => {
            if let Some(mc) = MIL_CLASS.get() {
                alder_core::milspec::vn(c, mc, l, MIL_BASIC_KG.get())
            } else {
                alder_core::vn_user::compute(c, l)
            }
        }
        (alder_core::contract::CertBasis::None, None) => Err(vec![alder_core::contract::Issue {
            severity: alder_core::contract::Severity::Error,
            path: "aircraft.cert_basis".into(),
            message: "cert_basis \"none\" needs user-defined limits".into(),
            action: "Pass --n-pos and --n-neg (and optionally --n-vd-neg, --ude-vc, --ude-vd), or --mil-class."
                .into(),
        }]),
        _ => alder_core::vn::compute(c),
    }
}

fn vn_cmd(args: &[String]) -> i32 {
    let (args, user_limits) = extract_limits(args);
    let args = &args[..];
    let Some(path) = args.first() else {
        usage_error("vn needs a contract file")
    };
    let mut svg_dir = None;
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--svg" => {
                svg_dir = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--svg needs a directory"))
                        .clone(),
                )
            }
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    refuse_unused_limits(&contract, &user_limits);
    let result = match compute_vn(&contract, &user_limits, path) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let errors = print_issues(&result.issues);
    let p = if result.part == "user" {
        String::new()
    } else {
        format!(" ({}.337)", result.part)
    };
    println!(
        "V-n per {} ({}): n+ = {:.3}{p}, n- = {:.3}{p}, n at VD negative side = {:.1}",
        result.clause_set, contract.aircraft.name, result.n_pos, result.n_neg, result.n_at_vd_neg
    );
    if result.part == "23" {
        println!(
            "Minimum VC {:.1} m/s (23.335(a)), minimum VD {:.1} m/s (23.335(b))",
            result.vc_min_eas_ms, result.vd_min_eas_ms
        );
    }
    for d in &result.diagrams {
        println!(
            "\n[{}] {:.0} kg, Vs1 {:.1} m/s",
            d.condition, d.mass_kg, d.vs1_eas_ms
        );
        println!("  label  V_EAS m/s       n  governs  clause");
        for p in &d.points {
            println!(
                "  {:<5} {:>8.1} {:>7.3}  {:<7}  {}",
                p.label,
                p.v_eas_ms,
                p.n,
                if p.governs { "yes" } else { "no" },
                p.clause
            );
        }
    }
    if let Some(dir) = svg_dir {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            error_line!("Error: cannot create '{dir}': {e}. Choose a writable directory.");
            return 1;
        }
        for (k, d) in result.diagrams.iter().enumerate() {
            let file = format!("{dir}/vn-{}-{}.svg", k + 1, d.condition.replace(' ', "-"));
            let svg =
                alder_core::plot::vn_svg(d, &format!("V-n diagram: {}", contract.aircraft.name));
            if let Err(e) = std::fs::write(&file, svg) {
                error_line!("Error: cannot write '{file}': {e}.");
                return 1;
            }
            println!("wrote {file}");
        }
    }
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::vn::to_json(&result)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    i32::from(errors > 0)
}

/// `alder import avides ...`: optional adapter. Writes a draft contract (or a complete one when the
/// supplement closes every gap), lists the gaps, and never invents a value.
fn import_cmd(args: &[String]) -> i32 {
    use alder_core::import::{self, avides};
    match args.first().map(String::as_str) {
        Some("avides") => {}
        Some("orion") => return import_orion(&args[1..], "orion"),
        Some("modes") => return import_modes(&args[1..]),
        Some("mass") => return wb::import_mass(&args[1..]),
        Some("stokesfoam") => {
            eprintln!("Note: `alder import stokesfoam` is a deprecated alias of `alder import orion` (StokesFOAM was renamed ORION).");
            return import_orion(&args[1..], "stokesfoam");
        }
        _ => usage_error("import needs a source: avides or orion"),
    }
    let mut pos: Vec<&String> = Vec::new();
    let (mut out, mut project, mut solution, mut vn) = (None, None, None, None);
    let (mut category, mut ver, mut supp) = (None, None, None);
    let mut opts = avides::Options::default();
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let mut val = |name: &str| -> String {
            it.next()
                .cloned()
                .unwrap_or_else(|| usage_error(&format!("{name} needs a value")))
        };
        match a.as_str() {
            "-o" | "--out" => out = Some(val("-o")),
            "--project" => project = Some(val("--project")),
            "--solution" => solution = Some(val("--solution")),
            "--vn" => vn = Some(val("--vn")),
            "--category" => category = Some(val("--category")),
            "--avides-version" => ver = Some(val("--avides-version")),
            "--supplement" => supp = Some(val("--supplement")),
            "--cert-basis" => opts.cert_basis = Some(val("--cert-basis")),
            "--cert-amendment" => opts.cert_amendment = Some(val("--cert-amendment")),
            x if x.starts_with('-') => usage_error(&format!("unknown argument '{x}'")),
            _ => pos.push(a),
        }
    }
    let Some(out) = out else {
        usage_error("import needs -o <contract.toml>")
    };
    if project.is_none() && solution.is_none() {
        if let Some(extra) = pos.get(1) {
            usage_error(&format!("unknown argument '{extra}'"));
        }
        if vn.is_some() || category.is_some() || ver.is_some() {
            usage_error("--vn, --category and --avides-version apply with --project and --solution only: an export file carries its own");
        }
    }
    let read = |p: &str| -> Result<(Vec<u8>, String), String> {
        let b = alder_core::input::read(p)
            .map_err(|e| format!("cannot read '{p}': {e}. Check the path and permissions."))?;
        let t = alder_core::input::text(&b)
            .map_err(|e| format!("cannot read '{p}': {e}"))?
            .to_string();
        Ok((b, t))
    };
    let run = || -> Result<(), String> {
        let export = match (&project, &solution, pos.first()) {
            (Some(p), Some(s), None) => {
                let (pb, pt) = read(p)?;
                let (_, st) = read(s)?;
                let vnt = match &vn {
                    Some(v) => Some(read(v)?.1),
                    None => None,
                };
                avides::from_native(
                    &pt,
                    &alder_core::manifest::sha256_hex(&pb),
                    &st,
                    vnt.as_deref(),
                    category.as_deref(),
                    ver.as_deref(),
                )
                .map_err(|e| e.to_string())?
            }
            (None, None, Some(f)) => {
                let (_, t) = read(f)?;
                let r = if f.ends_with(".json") {
                    avides::Export::from_json_str(&t)
                } else {
                    avides::Export::from_toml_str(&t)
                };
                r.map_err(|e| e.to_string())?
            }
            _ => return Err("give either an export file, or both --project and --solution".into()),
        };
        let mut draft = avides::import(&export, &opts).map_err(|e| e.to_string())?;
        if let Some(sp) = &supp {
            let (sb, st) = read(sp)?;
            let label = std::path::Path::new(sp)
                .file_name()
                .map_or(sp.clone(), |f| f.to_string_lossy().into_owned());
            import::apply_supplement(&mut draft, &st, sp.ends_with(".json"), &label, &sb)
                .map_err(|e| format!("supplement '{sp}': {e}"))?;
        }
        let header = "# Draft contract written by `alder import avides`. Review every value; fill the gaps listed by\n# the importer in a supplement file and import again, then run `alder validate`.\n";
        let (text, complete) = match import::into_contract(&draft.table) {
            Ok(c) if draft.gaps.is_empty() => (c.to_toml_string(), Some(c)),
            _ => (draft.to_toml_string(), None),
        };
        save(&out, format!("{header}{text}"))
            .map_err(|e| format!("cannot write '{out}': {e}. Choose a writable path."))?;
        for n in &draft.notes {
            println!("note: {n}");
        }
        for g in &draft.gaps {
            println!("gap: {} ({})", g.path, g.hint);
        }
        match complete {
            Some(c) => {
                let issues = alder_core::contract::validate(&c);
                let errs = issues.iter().filter(|i| i.severity == Severity::Error).count();
                for i in issues.iter().filter(|i| i.severity == Severity::Error) {
                    println!("error: {}: {} -> {}", i.path, i.message, i.action);
                }
                println!("wrote {out}: complete, {errs} validation error(s). Run `alder validate {out}`.");
            }
            None => println!("wrote {out}: DRAFT with {} gap(s) to fill in a supplement (--supplement). It does not validate yet.", draft.gaps.len()),
        }
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            error_line!("Error: {e}");
            1
        }
    }
}

fn print_issues_to_stderr(issues: &[alder_core::contract::Issue]) {
    for i in issues {
        eprintln!("  {}: {} -> {}", i.path, i.message, i.action);
    }
}

fn report_cmd(args: &[String]) -> i32 {
    let (args, user_limits, mil) = output_limits(args);
    let args = &args[..];
    let Some(path) = args.first() else {
        usage_error("report needs a contract file")
    };
    let (mut out, mut results, mut formats) = (None, None, String::from("all"));
    let mut opts = alder_report::Options::default();
    let mut fea: Option<String> = None;
    let mut fea_level = alder_fea::Level::Limit;
    let mut fea_level_given = false;
    let mut analyses_file: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        let val = |i: usize| -> &String {
            args.get(i + 1)
                .unwrap_or_else(|| usage_error(&format!("{} needs a value", args[i])))
        };
        match args[i].as_str() {
            "--out" => out = Some(val(i).clone()),
            "--results" => results = Some(val(i).clone()),
            "--analyses" => analyses_file = Some(val(i).clone()),
            "--format" => formats = val(i).clone(),
            "--author" => opts.author = Some(val(i).clone()),
            "--date" => opts.date = Some(val(i).clone()),
            "--title" => opts.title = Some(val(i).clone()),
            "--fea" => fea = Some(val(i).clone()),
            "--fea-level" => {
                fea_level_given = true;
                fea_level = alder_fea::Level::parse(val(i))
                    .unwrap_or_else(|| usage_error("--fea-level is limit or ultimate"))
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
    }
    let Some(out) = out else {
        usage_error("report needs --out <dir>")
    };
    if fea_level_given && fea.is_none() {
        usage_error("--fea-level applies with --fea only");
    }
    let fmts: Vec<alder_report::Format> = if formats == "all" {
        alder_report::Format::ALL.to_vec()
    } else {
        formats
            .split(',')
            .map(|f| {
                alder_report::Format::parse(f)
                    .unwrap_or_else(|| usage_error(&format!("unknown format '{f}'")))
            })
            .collect()
    };
    let bytes = match alder_core::input::read(path) {
        Ok(b) => b,
        Err(e) => {
            error_line!("Error: cannot read '{path}': {e}. Check the path and permissions.");
            return 1;
        }
    };
    let text = match alder_core::input::text(&bytes) {
        Ok(t) => t,
        Err(e) => {
            error_line!("Error: cannot read '{path}': {e}");
            return 1;
        }
    };
    let parsed = if path.ends_with(".json") {
        Contract::from_json_str(text)
    } else {
        Contract::from_toml_str(text)
    };
    let contract = match parsed {
        Ok(c) => c,
        Err(e) => {
            error_line!("Error: {e}. Fix the file and run 'alder report' again.");
            return 1;
        }
    };
    let loads = match results {
        None => None,
        Some(rp) => match std::fs::read_to_string(&rp)
            .map_err(|e| format!("cannot read '{rp}': {e}"))
            .and_then(|s| {
                serde_json::from_str::<alder_report::LoadsResults>(&s)
                    .map_err(|e| format!("'{rp}' is not a valid results file: {e}"))
            }) {
            Ok(r) => Some(r),
            Err(e) => {
                error_line!("Error: {e}.");
                return 1;
            }
        },
    };
    let (requests, requests_input) = match &analyses_file {
        None => (Vec::new(), None),
        Some(f) => match collect::read_requests(f) {
            Ok((r, input)) => (r, Some(input)),
            Err(e) => {
                error_line!("Error: {e}.");
                return 1;
            }
        },
    };
    let mut manifest = RunManifest::new(&bytes, SCHEMA_VERSION);
    let mut contract = contract;
    print_issues_to_stderr(&alder_plugin::runtime::apply_factors(
        &mut contract,
        std::path::Path::new(path),
    ));
    let mut loads = loads.unwrap_or_default();
    let none = contract.aircraft.cert_basis == alder_core::contract::CertBasis::None;
    if user_limits.is_some() && !none {
        eprintln!("Note: the limit flags apply to cert_basis = \"none\" only; they are not used.");
    } else if user_limits.is_some() && !(loads.vn.is_empty() && loads.cases.is_empty()) {
        eprintln!(
            "Note: the results file already holds V-n results; the limit flags are not used."
        );
    }
    // The FEA files are made from the run's own wing loads, which a results file replaces.
    if fea.is_some() && !(loads.vn.is_empty() && loads.cases.is_empty()) {
        eprintln!(
            "Note: the results file already holds V-n results; --fea is not used and no FEA files are written. Run 'alder fea' for them."
        );
    }
    // Without V-n results of its own, the report computes the V-n envelope (alder vn). As every
    // load command does, it computes nothing from a contract with validation errors; the report
    // lists the errors.
    let errors: Vec<_> = validate(&contract)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    let computes = loads.vn.is_empty() && loads.cases.is_empty();
    if computes && !errors.is_empty() {
        eprintln!("Note: V-n and loads not included in the report:");
        print_issues_to_stderr(&errors);
        if fea.is_some() {
            eprintln!("Note: no FEA files are written. Correct the contract and run again.");
        }
    }
    if computes && errors.is_empty() {
        let vn = if contract.aircraft.cert_basis == alder_core::contract::CertBasis::Plugin {
            alder_plugin::runtime::compute_vn_with_use(&contract, std::path::Path::new(path)).map(
                |(r, used)| {
                    manifest.plugins.push(used.record());
                    r
                },
            )
        } else {
            compute_vn(&contract, &user_limits, path)
        };
        match vn {
            Ok(r) => {
                if let (true, Some(l)) = (none, &user_limits) {
                    let used = alder_report::limits_used(&contract, l, mil);
                    manifest
                        .extra_inputs
                        .push(alder_core::manifest::ExtraInput {
                            name: "limit load factors (not in the contract)".into(),
                            sha256: alder_core::manifest::sha256_hex(used.statement.as_bytes()),
                        });
                    loads.limits = Some(used);
                }
                let est = contract.provenance.iter().any(|p| {
                    matches!(
                        p.basis,
                        alder_core::contract::Basis::Estimated
                            | alder_core::contract::Basis::Digitised
                    )
                });
                manifest
                    .results
                    .extend(alder_report::vn_manifest_records(&r, est));
                alder_report::merge_missing(&mut loads, alder_report::from_vn(&r));
                match alder_core::wing::compute(&contract, &r) {
                    Ok(w) => {
                        manifest
                            .results
                            .extend(alder_report::wing_manifest_records(&w, est));
                        alder_report::add_wing(&mut loads, &w);
                        if contract.wing_box.is_some() {
                            match alder_core::wingbox::compute(&contract, &w) {
                                Ok(bx) => {
                                    manifest
                                        .results
                                        .extend(alder_report::wing_box_manifest_records(est));
                                    alder_report::add_wing_box(&mut loads, &bx);
                                }
                                Err(issues) => {
                                    eprintln!("Note: wing box margins not included in the report:");
                                    print_issues_to_stderr(&issues);
                                }
                            }
                        }
                        if !contract.flexible.is_empty() && contract.aircraft.cert_basis.is_part25()
                        {
                            match alder_core::gust25::compute(&contract) {
                                Ok(g) => {
                                    manifest
                                        .results
                                        .extend(alder_report::gust_dynamic_manifest_records(est));
                                    alder_report::add_gust_dynamic(&mut loads, &g);
                                }
                                Err(issues) => {
                                    eprintln!("Note: dynamic gust not included in the report:");
                                    print_issues_to_stderr(&issues);
                                }
                            }
                        }
                        if !contract.tail_boxes.is_empty() {
                            match alder_core::tail::compute(&contract, &r, &w).and_then(|t| {
                                alder_core::tailbox::compute_all(&contract, &t, w.ultimate_factor)
                            }) {
                                Ok(boxes) => {
                                    for bx in &boxes {
                                        alder_report::add_tail_box(&mut loads, bx);
                                    }
                                    if contract.wing_box.is_none() {
                                        manifest
                                            .results
                                            .extend(alder_report::wing_box_manifest_records(est));
                                    }
                                }
                                Err(issues) => {
                                    eprintln!("Note: tail box margins not included in the report:");
                                    print_issues_to_stderr(&issues);
                                }
                            }
                        }
                        if contract.fuselage.is_some() {
                            let tail = alder_core::tail::compute(&contract, &r, &w).ok();
                            match alder_core::fuselage::compute(&contract, &w, tail.as_ref()) {
                                Ok(fl) => {
                                    if let Some(b) = &contract.fuselage_box {
                                        match alder_core::fusebox::compute(&contract, b, &fl) {
                                            Ok(bx) => {
                                                alder_report::add_fuselage_box(&mut loads, &bx)
                                            }
                                            Err(issues) => {
                                                eprintln!(
                                                    "Note: fuselage margins not included in the report:"
                                                );
                                                print_issues_to_stderr(&issues);
                                            }
                                        }
                                    }
                                    manifest
                                        .results
                                        .extend(alder_report::fuselage_manifest_records(&fl, est));
                                    alder_report::add_fuselage(&mut loads, &fl);
                                }
                                Err(issues) => {
                                    eprintln!("Note: fuselage loads not included in the report:");
                                    print_issues_to_stderr(&issues);
                                }
                            }
                        }
                        if let Some(f) = &fea {
                            match write_fea_for_report(&w, f, fea_level, &out) {
                                Ok((exports, recs)) => {
                                    loads.fea_exports.extend(exports);
                                    manifest.results.extend(recs);
                                }
                                Err(e) => {
                                    error_line!("Error: {e}");
                                    return 1;
                                }
                            }
                        }
                    }
                    Err(issues) => {
                        eprintln!("Note: wing loads not included in the report:");
                        print_issues_to_stderr(&issues);
                    }
                }
            }
            // limits that were asked for and cannot be used are not quietly left out
            Err(issues) if none && user_limits.is_some() => {
                print_issues_to_stderr(&issues);
                return 1;
            }
            Err(issues) => {
                eprintln!("Note: V-n not included in the report:");
                print_issues_to_stderr(&issues);
            }
        }
    }
    // The other load commands. A results file that already holds them wins, unless asked for more.
    if loads.analyses.is_empty() && loads.coverage.is_empty() || analyses_file.is_some() {
        let base = analyses_file
            .as_deref()
            .and_then(|f| std::path::Path::new(f).parent())
            .unwrap_or_else(|| std::path::Path::new(""));
        let got = collect::collect(&contract, path, &requests, base);
        loads.analyses = got.analyses;
        loads.coverage = got.coverage;
        manifest.extra_inputs.extend(requests_input);
        manifest.extra_inputs.extend(got.extra_inputs);
    }
    let estimated_inputs = contract.provenance.iter().any(|p| {
        matches!(
            p.basis,
            alder_core::contract::Basis::Estimated | alder_core::contract::Basis::Digitised
        )
    });
    manifest
        .results
        .extend(alder_report::analysis_manifest_records(
            &loads.analyses,
            estimated_inputs,
        ));
    let report = alder_report::build(
        &alder_report::Input {
            contract: &contract,
            manifest: &manifest,
            results: Some(&loads),
        },
        &opts,
    );
    // the manifest and the results file cite the project's basis, as the report does
    if contract.aircraft.cert_basis.is_easa() {
        alder_core::basis::Cite::cite(&mut manifest.results);
        alder_core::basis::Cite::cite(&mut loads);
    }
    match alder_report::write_all(&report, std::path::Path::new(&out), &fmts) {
        Ok(mut files) => {
            // the run manifest travels with the report, so the numbers stay traceable
            let mpath = std::path::Path::new(&out).join("alder_report_manifest.json");
            if let Err(e) = std::fs::write(&mpath, manifest.to_json_string()) {
                error_line!("Error: cannot write '{}': {e}.", mpath.display());
                return 1;
            }
            files.push(mpath);
            let rpath = std::path::Path::new(&out).join("alder_report_results.json");
            match serde_json::to_string_pretty(&loads) {
                Ok(s) => {
                    if let Err(e) = std::fs::write(&rpath, s) {
                        error_line!("Error: cannot write '{}': {e}.", rpath.display());
                        return 1;
                    }
                    files.push(rpath);
                }
                Err(e) => {
                    error_line!("Error: cannot serialise results: {e}.");
                    return 1;
                }
            }
            for f in files {
                println!("{}", f.display());
            }
            0
        }
        Err(e) => {
            error_line!("Error: {e}. Choose a writable output folder.");
            1
        }
    }
}

/// `alder import orion <export> --into <contract> -o <out>`: adds sectional loads to a contract.
/// `name` is the subcommand word the user typed, for messages.
fn import_modes(args: &[String]) -> i32 {
    use alder_core::import::modes;
    let (mut file, mut nodes, mut into, mut out) = (None, None, None, None);
    let mut gen_mass: Option<f64> = None;
    let (mut twist, mut length_unit) = (None, None);
    let mut o = modes::Options::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = |n: &str| -> String {
            it.next()
                .cloned()
                .unwrap_or_else(|| usage_error(&format!("{n} needs a value")))
        };
        let num = |n: &str, v: String| -> f64 {
            v.parse()
                .unwrap_or_else(|_| usage_error(&format!("{n} needs a number, got '{v}'")))
        };
        match a.as_str() {
            "--nodes" => nodes = Some(val("--nodes")),
            "--into" => into = Some(val("--into")),
            "-o" | "--out" => out = Some(val("-o")),
            "--condition" => o.condition = Some(val("--condition")),
            "--surface" => o.surface = Some(val("--surface")),
            "--antisymmetric" => o.antisymmetric = true,
            "--component" => {
                o.component = modes::Component::parse(&val("--component"))
                    .unwrap_or_else(|| usage_error("--component is T1, T2 or T3"))
            }
            "--twist" => {
                twist = Some(
                    modes::Twist::parse_axis(&val("--twist"))
                        .unwrap_or_else(|| usage_error("--twist is R1, R2, R3, -R1, -R2 or -R3")),
                )
            }
            "--length-unit" => {
                length_unit = Some(
                    modes::Twist::parse_length_unit(&val("--length-unit"))
                        .unwrap_or_else(|| usage_error("--length-unit is m, cm, mm, in or ft")),
                )
            }
            "--generalised-mass" => {
                gen_mass = Some(num("--generalised-mass", val("--generalised-mass")))
            }
            "--mass-scale" => o.mass_scale = num("--mass-scale", val("--mass-scale")),
            "--max-modes" => o.max_modes = num("--max-modes", val("--max-modes")) as usize,
            "--fmin" => o.fmin_hz = num("--fmin", val("--fmin")),
            "--fmax" => o.fmax_hz = Some(num("--fmax", val("--fmax"))),
            "--damping" => o.damping = Some(num("--damping", val("--damping"))),
            x if x.starts_with('-') => usage_error(&format!("unknown argument '{x}'")),
            _ if file.is_none() => file = Some(a.clone()),
            x => usage_error(&format!("unknown argument '{x}'")),
        }
    }
    o.twist = match (twist, length_unit) {
        (Some((axis, sign)), Some(length_unit_m)) => Some(modes::Twist {
            axis,
            sign,
            length_unit_m,
        }),
        (None, None) => None,
        _ => usage_error(
            "--twist and --length-unit go together: the twist in rad per model length must be converted to rad per metre",
        ),
    };
    let (Some(file), Some(nodes), Some(into), Some(out)) = (file, nodes, into, out) else {
        usage_error(
            "import modes needs <run.f06> --nodes <nodes.txt> --into <contract.toml> -o <out.toml>",
        )
    };
    let lower = file.to_ascii_lowercase();
    if gen_mass.is_some()
        && ![".op2", ".pch", ".punch"]
            .iter()
            .any(|e| lower.ends_with(e))
    {
        usage_error(
            "--generalised-mass applies to punch and OP2 files only: an F06 file prints its own",
        );
    }
    let mut run = || -> Result<(), String> {
        let rd = |p: &str| {
            std::fs::read_to_string(p)
                .map_err(|e| format!("cannot read '{p}': {e}. Check the path and permissions."))
        };
        let fname = std::path::Path::new(&file)
            .file_name()
            .map_or(file.clone(), |f| f.to_string_lossy().into_owned());
        let bytes = std::fs::read(&file)
            .map_err(|e| format!("cannot read '{file}': {e}. Check the path and permissions."))?;
        let read = modes::parse_file(&fname, &bytes, gen_mass).map_err(|e| e.to_string())?;
        if let Some(n) = &read.note {
            println!("note: {n}");
        }
        o.source = read.source;
        let ms = read.modes;
        let node_text = rd(&nodes)?;
        let map = modes::parse_node_map(&node_text).map_err(|e| e.to_string())?;
        o.mirror = modes::parse_mirror_pairs(&node_text).map_err(|e| e.to_string())?;
        let (entry, notes) = modes::flexible_table(&ms, &map, &o).map_err(|e| e.to_string())?;
        let mut base = alder_core::import::read_table(&rd(&into)?, into.ends_with(".json"))
            .map_err(|e| format!("'{into}': {e}"))?;
        modes::add_to_contract(&mut base, entry);
        let c = alder_core::import::into_contract(&base)
            .map_err(|e| format!("result is not a contract: {e}"))?;
        save(&out, c.to_toml_string())
            .map_err(|e| format!("cannot write '{out}': {e}. Choose a writable path."))?;
        for n in &notes {
            println!("note: {n}");
        }
        println!("wrote {out}: [[flexible]] updated. Run `alder validate {out}`, then `alder gust {out}`.");
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            error_line!("Error: {e}");
            1
        }
    }
}

fn import_orion(args: &[String], name: &str) -> i32 {
    use alder_core::import::orion;
    let (mut file, mut into, mut out) = (None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--into" => into = it.next().cloned(),
            "-o" | "--out" => out = it.next().cloned(),
            x if x.starts_with('-') => usage_error(&format!("unknown argument '{x}'")),
            _ if file.is_none() => file = Some(a.clone()),
            x => usage_error(&format!("unknown argument '{x}'")),
        }
    }
    let (Some(file), Some(into), Some(out)) = (file, into, out) else {
        usage_error(&format!(
            "import {name} needs <export> --into <contract.toml> -o <out.toml>"
        ))
    };
    let run = || -> Result<(), String> {
        let rd = |p: &str| {
            std::fs::read_to_string(p)
                .map_err(|e| format!("cannot read '{p}': {e}. Check the path and permissions."))
        };
        let t = rd(&file)?;
        let ex = if file.ends_with(".json") {
            orion::Export::from_json_str(&t)
        } else {
            orion::Export::from_toml_str(&t)
        }
        .map_err(|e| e.to_string())?;
        let base = alder_core::import::read_table(&rd(&into)?, into.ends_with(".json"))
            .map_err(|e| format!("'{into}': {e}"))?;
        let draft = orion::import(&ex, &base).map_err(|e| e.to_string())?;
        let c = alder_core::import::into_contract(&draft.table)
            .map_err(|e| format!("result is not a contract: {e}"))?;
        save(&out, c.to_toml_string())
            .map_err(|e| format!("cannot write '{out}': {e}. Choose a writable path."))?;
        for n in &draft.notes {
            println!("note: {n}");
        }
        println!("wrote {out}: aero.sectional updated. Run `alder validate {out}`.");
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            error_line!("Error: {e}");
            1
        }
    }
}

fn flaps_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("flaps needs a contract file")
    };
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let r = match alder_core::flaps::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        let far25 = contract.aircraft.cert_basis.is_part25();
        for a in alder_report::analyses::flaps(&r, far25) {
            collect::push(a);
        }
        return 0;
    }
    let errors = print_issues(&r.issues);
    if contract.aircraft.cert_basis.is_part25() {
        println!("Flaps-extended conditions, 25.345 (VF is the given value; see the 25.335(e) checks above)");
    } else {
        println!(
            "Flaps-extended conditions, 23.345: minimum VF {:.1} m/s (1.4 VS or 1.8 VSF, 23.345(b))",
            r.vf_min_eas_ms
        );
    }
    for d in &r.diagrams {
        println!(
            "\n[{}] {:.0} kg, VS {:.1} m/s, VSF {:.1} m/s",
            d.condition, d.mass_kg, d.vs_eas_ms, d.vsf_eas_ms
        );
        println!("  label  V_EAS m/s       n  clause");
        for p in &d.points {
            println!(
                "  {:<5} {:>8.1} {:>7.3}  {}",
                p.label, p.v_eas_ms, p.n, p.clause
            );
        }
    }
    if !r.slipstream.is_empty() {
        println!("\nPropeller slipstream at the extended flaps, 23.345(d):");
        for p in &r.slipstream {
            println!(
                "  {:<14} {:<54} V {:>6.1} m/s  T {:>8.0} N  V_slip {:>6.1} m/s  q {:>7.0} Pa ({:.2} x flight)",
                p.engine, p.case, p.v_flight_ms, p.thrust_n, p.v_slip_ms, p.q_slip_pa, p.q_slip_pa / p.q_flight_pa
            );
            if let Some(f) = p.flap_force_n {
                println!("  {:<14} local flap normal force {:.0} N", "", f);
            }
        }
    }
    if let Some(out) = json_out {
        if let Err(err) = save(&out, alder_core::flaps::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

/// "CS " before a paragraph number on an EASA basis.
fn cs_prefix(c: &alder_core::contract::Contract) -> &'static str {
    if c.aircraft.cert_basis.is_easa() {
        "CS "
    } else {
        ""
    }
}

/// "14 CFR Part 23" or "CS-23".
fn part_name(c: &alder_core::contract::Contract, part: &str) -> String {
    if c.aircraft.cert_basis.is_easa() {
        format!("CS-{part}")
    } else {
        format!("14 CFR Part {part}")
    }
}

fn highlift_cmd(args: &[String]) -> i32 {
    let (contract, json_out) = match contract_and_json("highlift", args) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let r = match alder_core::highlift::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::highlift(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "High-lift and speed-control devices, {} (limit loads)",
        part_name(&contract, r.part)
    );
    if !r.speed_checks.is_empty() {
        println!("\nDesign speeds (EAS, m/s):");
        for s in &r.speed_checks {
            println!(
                "  {:<22} {:<14} design {:>6.1}  required {:>6.1}  {}  ({})",
                s.item,
                s.clause,
                s.design_eas_ms,
                s.required_eas_ms,
                if s.passes { "ok" } else { "SHORT" },
                s.requirement
            );
        }
    }
    let mut item = String::new();
    for k in &r.cases {
        if k.item != item {
            println!("\n[{}] airplane cases (right wing root)", k.item);
            println!("  condition            point  V_EAS      n   tail N   shear N  bending Nm  torsion Nm  fus. bending Nm  clause");
            item = k.item.clone();
        }
        println!(
            "  {:<20} {:<5} {:>6.1} {:>6.2} {:>8.0} {:>9.0} {:>11.0} {:>11.0} {:>16}  {}",
            k.condition,
            k.point,
            k.v_eas_ms,
            k.n,
            k.tail_load_n,
            k.root_shear_n,
            k.root_bending_nm,
            k.root_torsion_nm,
            k.fuselage_bending_nm
                .map_or_else(|| "-".to_string(), |x| format!("{x:.0}")),
            k.clause
        );
    }
    if !r.flap_loads.is_empty() {
        println!("\nFlap loads, one side (normal force, hinge moment, actuator, supports):");
        let opt = |x: Option<f64>| x.map_or_else(|| "-".to_string(), |x| format!("{x:.0}"));
        for f in &r.flap_loads {
            println!(
                "  {:<22} {:<46} V {:>6.1}  F {:>8.0} N  M {:>7} Nm  act {:>8} N  R {:>8} / {:>8} N  {}",
                f.item,
                f.case,
                f.v_eas_ms,
                f.normal_force_n,
                opt(f.hinge_moment_nm),
                opt(f.actuator_n),
                opt(f.support_inboard_n),
                opt(f.support_outboard_n),
                f.clause
            );
        }
    }
    if !r.fin_cases.is_empty() {
        println!("\nFin side load with a speed-control device extended, limit (+ toward +y):");
        println!("  case                                                                              V_EAS    force N  clause");
        for k in &r.fin_cases {
            println!(
                "  {:<80} {:>6.1} {:>10.0}  {}",
                k.label, k.v_eas_ms, k.total_n, k.clause
            );
        }
    }
    if !r.not_computed.is_empty() {
        println!("\nNot computed:");
        for n in &r.not_computed {
            println!("  {n}");
        }
    }
    println!("\nAssumptions:");
    for a in &r.assumptions {
        println!("  {a}");
    }
    let written = write_json(json_out, || alder_core::highlift::to_json(&r));
    written.max(i32::from(errors > 0))
}

fn fuel_cmd(args: &[String]) -> i32 {
    let (contract, json_out) = match contract_and_json("fuel", args) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let r = match alder_core::fuel::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::reserve_fuel(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    let cs = cs_prefix(&contract);
    println!(
        "Zero fuel in the wing, {cs}{} (limit loads)",
        if r.part == "25" {
            "25.343(b)(1)"
        } else {
            "23.343(c)(1)"
        }
    );
    println!(
        "reserve fuel {:.0} kg ({:.0} min); wing fuel removed: {:.0} kg ({})",
        r.reserve_mass_kg,
        r.minutes,
        r.wing_fuel_kg,
        r.wing_fuel_items.join(", ")
    );
    println!(
        "  condition            point  V_EAS      n   shear N  bending Nm  torsion Nm  clause"
    );
    for k in &r.wing.cases {
        println!(
            "  {:<20} {:<5} {:>6.1} {:>6.2} {:>9.0} {:>11.0} {:>11.0}  {}",
            k.condition,
            k.point,
            k.v_eas_ms,
            k.n,
            k.root.shear_n,
            k.root.bending_nm,
            k.root.torsion_nm,
            k.clause
        );
    }
    if !r.increments.is_empty() {
        println!(
            "\n{cs}25.341 increments over 1 g with zero wing fuel, at 85 % ({cs}25.343(b)(1)(ii)), limit"
        );
        println!("  method                          condition            point  V_EAS  quantity                       increment  unit");
        for k in &r.increments {
            println!(
                "  {:<31} {:<20} {:<5} {:>6.1}  {:<28} {:>11.3}  {}",
                k.method, k.condition, k.point, k.v_eas_ms, k.quantity, k.increment, k.unit
            );
        }
    }
    if let Some(t) = &r.tail {
        println!("\nTail loads with zero wing fuel, limit (N; horizontal positive up, vertical toward +y):");
        println!("  case                                                                              V_EAS      n    total N  clause");
        for k in &t.cases {
            println!(
                "  {:<80} {:>6.1} {:>6.2} {:>10.0}  {}",
                k.label, k.v_eas_ms, k.n, k.total_n, k.clause
            );
        }
        for k in &t.empennage {
            println!(
                "  {:<80} {:>6.1}      - left {:>8.0} right {:>8.0} fin {:>8.0}  {}",
                k.label, k.v_eas_ms, k.left_n, k.right_n, k.fin_n, k.clause
            );
        }
    }
    if !r.fuselage.is_empty() {
        println!("\nFuselage flight cases with zero wing fuel, limit:");
        println!("  case                                                                              plane        n   max shear N  max bending N m  torsion N m");
        for k in &r.fuselage {
            println!(
                "  {:<80} {:<8} {:>5.2} {:>13.0} {:>16.0} {:>12.0}",
                k.label, k.plane, k.n, k.max_shear_n, k.max_bending_nm, k.max_torsion_nm
            );
        }
    }
    println!("\nNot computed:");
    for n in &r.not_computed {
        println!("  {n}");
    }
    println!("\nAssumptions:");
    for a in &r.assumptions {
        println!("  {a}");
    }
    let written = write_json(json_out, || alder_core::fuel::to_json(&r));
    written.max(i32::from(errors > 0))
}

/// One load of a run with a speed-control device extended (25.373(a)), for printing.
struct DeviceLoad<'a> {
    device: &'a str,
    condition: &'a str,
    point: &'a str,
    v_eas_ms: f64,
    quantity: &'a str,
    unit: &'a str,
    increment: f64,
    one_g: Option<f64>,
}

fn print_device_loads<'a>(title: &str, rows: impl Iterator<Item = DeviceLoad<'a>>) {
    let mut last = (String::new(), String::new());
    for r in rows {
        if last.0.is_empty() {
            println!("\n{title} with a speed-control device extended, 25.373(a) (limit loads; DD = the device's maximum speed):");
        }
        if (r.device, r.condition) != (last.0.as_str(), last.1.as_str()) {
            println!("\n[{}, {}]", r.device, r.condition);
            println!(
                "  pt  V_EAS  quantity        increment    1 g          1 g + incr.   1 g - incr."
            );
            last = (r.device.to_string(), r.condition.to_string());
        }
        let (p, up, down) = match r.one_g {
            Some(p) => (
                format!("{p:.4e}"),
                format!("{:.4e}", p + r.increment),
                format!("{:.4e}", p - r.increment),
            ),
            None => ("-".into(), "-".into(), "-".into()),
        };
        println!(
            "  {:<3} {:>5.1}  {:<15} {:<12.4e} {:<12} {:<13} {:<13} {}",
            r.point, r.v_eas_ms, r.quantity, r.increment, p, up, down, r.unit
        );
    }
}

fn turbulence_lateral_cmd(
    contract: &alder_core::contract::Contract,
    quasi_steady: bool,
    json_out: Option<String>,
) -> i32 {
    let r = match alder_core::gustlat::compute_turbulence(contract, !quasi_steady) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::turbulence_lateral(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!("{}", r.clause_set);
    println!("Lateral continuous turbulence, 25.341(b): von Karman spectrum, sway, yaw and roll model ({}); P = P_1g +/- U_sigma A_bar", if r.unsteady { "indicial unsteady lift, gust delay" } else { "quasi-steady lift" });
    let mut last = String::new();
    for d in &r.turbulence {
        if d.condition != last {
            println!("\n[{}] {:.0} kg (increments over level flight; the opposite sign is the mirror image)", d.condition, d.mass_kg);
            println!("  pt  V_EAS  quantity        alt m  Fg     U_sigma ft/s  A_bar per ft/s   limit increment");
            last = d.condition.clone();
        }
        for ch in &d.channels {
            println!(
                "  {:<3} {:>5.1}  {:<14} {:>6.0} {:>6.3} {:>9.2} {:>16.4e} {:>16.4e} {}",
                d.label,
                d.v_eas_ms,
                ch.name,
                ch.altitude_m,
                ch.fg,
                ch.u_sigma_fps,
                ch.a_bar,
                ch.limit_increment,
                ch.unit
            );
        }
    }
    print_device_loads(
        "Lateral continuous turbulence",
        r.turbulence_devices.iter().flat_map(|d| {
            d.row.channels.iter().map(move |ch| DeviceLoad {
                device: &d.device,
                condition: &d.row.condition,
                point: &d.row.label,
                v_eas_ms: d.row.v_eas_ms,
                quantity: ch.name,
                unit: ch.unit,
                increment: ch.limit_increment,
                one_g: d.one_g.of(ch.name),
            })
        }),
    );
    println!();
    for a in &r.assumptions {
        println!("note: {a}");
    }
    if let Some(out) = json_out {
        if let Err(err) = save(&out, alder_core::gustlat::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn turbulence_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("turbulence needs a contract file")
    };
    let mut json_out = None;
    let mut discrete = false;
    let mut quasi_steady = false;
    let mut correlated = false;
    let mut lateral = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                );
                i += 1;
            }
            "--lateral" => lateral = true,
            "--discrete" => discrete = true,
            "--quasi-steady" => quasi_steady = true,
            "--correlated" => correlated = true,
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 1;
    }
    if lateral && (discrete || correlated) {
        usage_error("--discrete and --correlated apply to vertical turbulence only: --lateral computes neither. Drop them, or drop --lateral");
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
    if !contract.aircraft.cert_basis.is_part25() {
        error_line!("{}", cited("Error: alder turbulence applies to cert_basis = \"far25\" or \"cs25\" (14 CFR 25.341(b)). Set cert_basis = \"far25\" or \"cs25\" in the contract.".into()));
        return 1;
    }
    if lateral {
        return turbulence_lateral_cmd(&contract, quasi_steady, json_out);
    }
    let r = match alder_core::turbulence::compute(&contract, discrete, !quasi_steady) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::turbulence(
            &r,
            !quasi_steady,
            correlated,
        ));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!("{}", r.clause_set);
    println!(
        "Fg at sea level {:.4}; U_sigma_ref 90 ft/s TAS at sea level to 79 ft/s at 24,000 ft",
        r.fg_sea_level
    );
    let mut last = String::new();
    for w in &r.rows {
        if w.condition != last {
            println!(
                "\n[{}] {:.0} kg, modes: {}",
                w.condition, w.mass_kg, w.source
            );
            println!("  pt  V_EAS   quantity       alt m   Fg     U_sigma  A_bar/fps    limit increment   rigid        ratio   discrete     governs");
            last = w.condition.clone();
        }
        for (ch, d) in w.channels.iter().zip(w.discrete_limit_increment.iter()) {
            let (dtxt, gov) = match d {
                Some(x) => (
                    format!("{x:>11.4e}"),
                    if *x >= ch.limit_increment {
                        "discrete"
                    } else {
                        "turbulence"
                    },
                ),
                None => ("          -".to_string(), "-"),
            };
            println!(
                "  {:<3} {:>5.1}  {:<12} {:>7.0} {:>6.3} {:>7.1} {:>10.3e} {:>12.4e} {:<7} {:>10.4e} {:>7.3} {} {}",
                w.label,
                w.v_eas_ms,
                ch.name,
                ch.altitude_m,
                ch.fg,
                ch.u_sigma_fps,
                ch.a_bar,
                ch.limit_increment,
                ch.unit,
                ch.rigid_limit_increment,
                ch.a_bar / ch.rigid_a_bar,
                dtxt,
                gov
            );
        }
    }
    if correlated {
        println!("\nCorrelated (equiprobable) load sets, AC 25.341-1 para 6.3.2.3: loads that go with each quantity at its limit");
        for w in &r.rows {
            for ch in &w.channels {
                let set: Vec<String> = w
                    .channels
                    .iter()
                    .zip(ch.correlated.iter())
                    .map(|(c, v)| format!("{} {:.4e} {}", c.name, v, c.unit))
                    .collect();
                println!(
                    "  [{}] {:<3} {:<12} at limit -> {}",
                    w.condition,
                    w.label,
                    ch.name,
                    set.join(", ")
                );
            }
        }
    }
    print_device_loads(
        "Continuous turbulence",
        r.devices.iter().flat_map(|d| {
            d.row.channels.iter().map(move |ch| DeviceLoad {
                device: &d.device,
                condition: &d.row.condition,
                point: &d.row.label,
                v_eas_ms: d.row.v_eas_ms,
                quantity: ch.name,
                unit: ch.unit,
                increment: ch.limit_increment,
                one_g: d.one_g.of(ch.name),
            })
        }),
    );
    println!();
    for a in &r.assumptions {
        println!("note: {a}");
    }
    if let Some(out) = json_out {
        if let Err(err) = save(&out, alder_core::turbulence::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn gust_lateral_cmd(
    contract: &alder_core::contract::Contract,
    quasi_steady: bool,
    multi_axis: bool,
    round_clock: bool,
    json_out: Option<String>,
) -> i32 {
    if !contract.aircraft.cert_basis.is_part25() {
        error_line!("{}", cited("Error: alder gust --lateral applies to cert_basis = \"far25\" or \"cs25\" (14 CFR 25.341(a)). Set cert_basis = \"far25\" or \"cs25\" in the contract.".into()));
        return 1;
    }
    let r = match if round_clock {
        alder_core::gustlat::compute_round_clock(contract, !quasi_steady)
    } else if multi_axis {
        alder_core::gustlat::compute_multi_axis(contract, !quasi_steady)
    } else if quasi_steady {
        alder_core::gustlat::compute_quasi_steady(contract)
    } else {
        alder_core::gustlat::compute(contract)
    } {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::gust_lateral(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!("{}", r.clause_set);
    println!(
        "Fg at sea level {:.4} (Zmo {:.0} m); lateral gust on the vertical tail and wing, sway, yaw and roll model ({})",
        r.fg_sea_level,
        r.zmo_m,
        if r.unsteady {
            "indicial unsteady lift, gust delay"
        } else {
            "quasi-steady lift, simultaneous gust"
        }
    );
    let mut last = String::new();
    for d in &r.rows {
        if d.condition != last {
            println!(
                "\n[{}] {:.0} kg, Izz {:.0} kg m2 (increments over level flight; the opposite gust is the mirror image)",
                d.condition, d.mass_kg, d.izz_kgm2
            );
            println!("  pt  V_EAS  quantity        alt m   H ft   Uds ft/s  limit increment        quasi-steady H ft  quasi-steady    ratio");
            last = d.condition.clone();
        }
        for ch in &d.channels {
            println!(
                "  {:<3} {:>5.1}  {:<12} {:>6.0} {:>6.1} {:>9.2} {:>10.4e} {:<7} {:>6.1} {:>16.4e} {:>8.3}",
                d.label,
                d.v_eas_ms,
                ch.result.name,
                ch.altitude_m,
                ch.result.h_ft,
                ch.result.uds_fps,
                ch.result.peak(),
                ch.result.unit,
                ch.quasi_steady.h_ft,
                ch.quasi_steady.peak(),
                ch.result.peak() / ch.quasi_steady.peak()
            );
        }
    }
    if !r.round_clock.is_empty() {
        println!("\nRound-the-clock gust, 25.341(a): one gust at any angle, limit increment = max over time of sqrt(P_V^2 + P_L^2)");
        println!("  condition        pt  V_EAS  quantity            alt m   H ft  vertical        lateral         combined      angle deg");
        for m in &r.round_clock {
            println!(
                "  {:<16} {:<3} {:>5.1}  {:<17} {:>7.0} {:>6.1} {:>10.4e} {:>14.4e} {:>14.4e} {:>8.1} {}",
                m.condition, m.label, m.v_eas_ms, m.quantity, m.altitude_m, m.h_ft, m.vertical, m.lateral, m.combined, m.angle_deg, m.unit
            );
        }
    }
    if !r.multi_axis.is_empty() {
        println!("\nMulti-axis gust, 25.341(c): P_I = 0.85 sqrt(L_V^2 + L_L^2) of the separately tuned vertical and lateral wing root increments");
        println!("  condition        pt  V_EAS  quantity            vertical         lateral        combined");
        for m in &r.multi_axis {
            println!(
                "  {:<16} {:<3} {:>5.1}  {:<17} {:>10.4e} {:>14.4e} {:>14.4e} {}",
                m.condition,
                m.label,
                m.v_eas_ms,
                m.quantity,
                m.vertical,
                m.lateral,
                m.combined,
                m.unit
            );
        }
    }
    print_device_loads(
        "Lateral discrete gust",
        r.devices.iter().flat_map(|d| {
            d.row.channels.iter().map(move |ch| DeviceLoad {
                device: &d.device,
                condition: &d.row.condition,
                point: &d.row.label,
                v_eas_ms: d.row.v_eas_ms,
                quantity: ch.result.name,
                unit: ch.result.unit,
                increment: ch.result.peak(),
                one_g: d.one_g.of(ch.result.name),
            })
        }),
    );
    println!();
    for a in &r.assumptions {
        println!("note: {a}");
    }
    if let Some(out) = json_out {
        if let Err(err) = save(&out, alder_core::gustlat::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn gust_nacelle_cmd(
    contract: &alder_core::contract::Contract,
    quasi_steady: bool,
    json_out: Option<String>,
) -> i32 {
    if !contract.aircraft.cert_basis.is_part25() {
        error_line!("{}", cited("Error: alder gust --nacelle applies to cert_basis = \"far25\" or \"cs25\" (14 CFR 25.341(c)). Set cert_basis = \"far25\" or \"cs25\" in the contract.".into()));
        return 1;
    }
    let r = match alder_core::gustlat::compute_nacelle(contract, !quasi_steady) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::gust_nacelle(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!("{}", r.clause_set);
    println!(
        "Nacelle loads at the engine CG (x aft, y right, z up), {}; limit load = 1 g +/- increment",
        if r.unsteady {
            "indicial unsteady lift, gust delay"
        } else {
            "quasi-steady lift, simultaneous gust"
        }
    );
    let value = |p: &Option<alder_core::gustnacelle::Peak>| {
        p.as_ref()
            .map_or_else(|| "-".to_string(), |p| format!("{:.4e}", p.value))
    };
    let mut last = (String::new(), String::new());
    for n in &r.nacelle {
        if (n.condition.as_str(), n.engines.as_str()) != (last.0.as_str(), last.1.as_str()) {
            println!("\n[{}] {} ({:.0} kg)", n.condition, n.engines, n.mass_kg);
            println!("  dof  unit  1 g          vertical(a)  lateral(a)   any angle(c1) pair(c2)     turb vert(b) turb lat(b)  governing");
            last = (n.condition.clone(), n.engines.clone());
        }
        if !n.computed {
            println!(
                "  {:<4} {:<5} not computed: give propulsion.inertia_kgm2",
                n.quantity, n.unit
            );
            continue;
        }
        let governing = n.governing().map_or_else(String::new, |(name, p)| {
            if p.value > 0.0 {
                format!("{:.4e} {} at V{}", p.value, name, p.point)
            } else {
                "no response in this model".to_string()
            }
        });
        println!(
            "  {:<4} {:<5} {:>11.4e} {:>12} {:>11} {:>13} {:>12} {:>12} {:>11}  {}",
            n.quantity,
            n.unit,
            n.one_g,
            value(&n.vertical),
            value(&n.lateral),
            value(&n.round_clock),
            value(&n.pair),
            value(&n.turbulence_vertical),
            value(&n.turbulence_lateral),
            governing
        );
    }
    println!();
    for a in &r.assumptions {
        println!("note: {a}");
    }
    if let Some(out) = json_out {
        if let Err(err) = save(&out, alder_core::gustlat::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn gust_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("gust needs a contract file")
    };
    let mut json_out = None;
    let mut quasi_steady = false;
    let mut lateral = false;
    let mut multi_axis = false;
    let mut round_clock = false;
    let mut correlated = false;
    let mut nacelle = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                );
                i += 1;
            }
            "--quasi-steady" => quasi_steady = true,
            "--lateral" => lateral = true,
            "--multi-axis" => multi_axis = true,
            "--round-clock" => round_clock = true,
            "--nacelle" => nacelle = true,
            "--correlated" => correlated = true,
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 1;
    }
    if multi_axis && !lateral {
        usage_error("--multi-axis goes with --lateral");
    }
    if round_clock && !lateral {
        usage_error("--round-clock goes with --lateral");
    }
    if multi_axis && round_clock {
        usage_error("give --multi-axis or --round-clock, not both: each is its own run");
    }
    if nacelle && (lateral || correlated) {
        usage_error("--nacelle runs on its own: it computes the vertical and lateral gusts");
    }
    if lateral && correlated {
        usage_error("--correlated applies to the vertical gust only: --lateral gives no correlated loads. Drop one of the two");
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
    if nacelle {
        return gust_nacelle_cmd(&contract, quasi_steady, json_out);
    }
    if lateral {
        return gust_lateral_cmd(&contract, quasi_steady, multi_axis, round_clock, json_out);
    }
    if !contract.aircraft.cert_basis.is_part25() {
        error_line!("{}", cited("Error: alder gust applies to cert_basis = \"far25\" or \"cs25\" (14 CFR 25.341(a)). Set cert_basis = \"far25\" or \"cs25\" in the contract.".into()));
        return 1;
    }
    let r = match if quasi_steady {
        alder_core::gust25::compute_quasi_steady(&contract)
    } else {
        alder_core::gust25::compute(&contract)
    } {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::gust(&r, quasi_steady, correlated));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!("{}", r.clause_set);
    println!(
        "Fg at sea level {:.4} (Zmo {:.0} m); Fg rises linearly to 1.0 at Zmo",
        r.fg_sea_level, r.zmo_m
    );
    let mut last = String::new();
    for w in &r.rows {
        if w.condition != last {
            println!("\n[{}] {:.0} kg", w.condition, w.mass_kg);
            println!("  pt  V_EAS m/s  alt m   Uref  Fg     H ft   Uds ft/s  dn quasi-static  dn rigid   n up    n down  n prelim (vn)");
            last = w.condition.clone();
        }
        println!(
            "  {:<3} {:>8.1} {:>6.0} {:>6.1} {:>6.3} {:>6.1} {:>9.2} {:>15.3} {:>10.3} {:>7.3} {:>8.3} {:>10.3}",
            w.label,
            w.v_eas_ms,
            w.altitude_m,
            w.uref_fps,
            w.fg,
            w.response.h_ft,
            w.response.uds_fps,
            w.response.dn_quasi_static,
            w.response.dn,
            w.n_up,
            w.n_down,
            w.n_up_preliminary
        );
    }
    if !r.dynamic.is_empty() {
        println!("\nDynamic response, modal strip model (increments over 1 g; the down gust is the mirror image):");
        let mut last = String::new();
        for d in &r.dynamic {
            if d.condition != last {
                println!(
                    "\n[{}] {:.0} kg, modes: {}",
                    d.condition, d.mass_kg, d.source
                );
                println!("  pt  V_EAS  quantity        alt m   H ft   Uds ft/s  flexible        rigid H ft   rigid           ratio");
                last = d.condition.clone();
            }
            for ch in &d.channels {
                println!(
                    "  {:<3} {:>5.1}  {:<12} {:>6.0} {:>6.1} {:>9.2} {:>10.4e} {} {:>6.1} {:>12.4e} {:>8.3}",
                    d.label,
                    d.v_eas_ms,
                    ch.flexible.name,
                    ch.altitude_m,
                    ch.flexible.h_ft,
                    ch.flexible.uds_fps,
                    ch.flexible.peak(),
                    ch.flexible.unit,
                    ch.rigid.h_ft,
                    ch.rigid.peak(),
                    ch.flexible.peak() / ch.rigid.peak()
                );
            }
        }
    }
    if correlated {
        println!("\nTime-correlated loads (AC 25.341-1 para 6.3.2.3): every quantity at the instant the named one peaks (up gust, increments over 1 g; the down gust changes every sign):");
        for d in &r.dynamic {
            for ch in &d.channels {
                let set: Vec<String> = ch
                    .flexible
                    .correlated
                    .iter()
                    .map(|(n, v)| format!("{n} {v:.4e}"))
                    .collect();
                println!(
                    "  [{}] {} {:<12} H {:>5.1} ft: {}",
                    d.condition,
                    d.label,
                    ch.flexible.name,
                    ch.flexible.h_ft,
                    set.join(", ")
                );
            }
        }
        if r.dynamic.is_empty() {
            println!(
                "  none: the contract has no [[flexible]] modes, so there is no dynamic model."
            );
        }
    }
    print_device_loads(
        "Discrete gust, dynamic model",
        r.devices.iter().flat_map(|d| {
            d.row.channels.iter().map(move |ch| DeviceLoad {
                device: &d.device,
                condition: &d.row.condition,
                point: &d.row.label,
                v_eas_ms: d.row.v_eas_ms,
                quantity: ch.flexible.name,
                unit: ch.flexible.unit,
                increment: ch.flexible.peak(),
                one_g: d.one_g.of(ch.flexible.name),
            })
        }),
    );
    println!();
    for a in &r.assumptions {
        println!("note: {a}");
    }
    if let Some(out) = json_out {
        if let Err(err) = save(&out, alder_core::gust25::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn roll_cmd(args: &[String]) -> i32 {
    let (args, user_limits) = extract_limits(args);
    let args = &args[..];
    let Some(path) = args.first() else {
        usage_error("roll needs a contract file")
    };
    let mut json_out = None;
    let mut aileron: Option<(f64, f64, f64)> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            "--aileron" => {
                let v: Vec<f64> = args
                    .get(i + 1)
                    .unwrap_or_else(|| usage_error("--aileron needs eta0:eta1:deg"))
                    .split(':')
                    .map(|t| {
                        t.parse().unwrap_or_else(|_| {
                            usage_error("--aileron needs numbers eta0:eta1:deg")
                        })
                    })
                    .collect();
                if v.len() != 3 {
                    usage_error("--aileron needs eta0:eta1:deg");
                }
                aileron = Some((v[0], v[1], v[2]));
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    refuse_unused_limits(&contract, &user_limits);
    let vn = match compute_vn(&contract, &user_limits, path) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let class = MIL_CLASS.get();
    let mil_only = alder_core::rolling::mil_only(&contract, class);
    let r = if mil_only {
        alder_core::rolling::RollingLoads {
            cases: Vec::new(),
            assumptions: Vec::new(),
            issues: Vec::new(),
        }
    } else {
        match alder_core::rolling::compute(&contract, &w) {
            Ok(r) => r,
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        }
    };
    let far25_roll = contract.aircraft.cert_basis.is_part25();
    let manoeuvres = alder_core::rolling::steady_roll_cases(&contract, &w, class);
    // 3.3.1 rolling acceleration and check of the roll (MIL only).
    let transients = match class {
        Some(k) if mil_only && contract.aileron.is_some() => {
            match alder_core::rolling::mil_roll_transients(
                &contract,
                &w,
                alder_core::rolling::MilRoll::for_class(k),
            ) {
                Ok(t) => Some((t, alder_core::rolling::roll_inertia_warnings(&contract))),
                Err(issues) => {
                    print_issues(&issues);
                    return 1;
                }
            }
        }
        _ => None,
    };
    let torsion =
        aileron.map(|(e0, e1, d)| alder_core::rolling::aileron_increment(&contract, &w, e0, e1, d));
    if collect::active() {
        let mut found = Vec::new();
        if !mil_only {
            found.push(alder_report::analyses::rolling(&r, far25_roll));
        }
        match &manoeuvres {
            Some(Ok(m)) => found.push(alder_report::analyses::roll_manoeuvres(m, !far25_roll)),
            Some(Err(issues)) => {
                print_issues(issues);
                return 1;
            }
            None => {}
        }
        if let Some((t, warnings)) = &transients {
            let notes = alder_core::rolling::mil_roll_notes(&contract);
            found.push(alder_report::analyses::mil_roll_transients(
                t, &notes, warnings,
            ));
        }
        if far25_roll && matches!(manoeuvres, Some(Ok(_))) {
            match alder_core::rolling::roll_accelerations(&contract, &w) {
                Ok(a) if a.is_empty() => {}
                Ok(a) => found.push(alder_report::analyses::roll_accelerations(&a, &r.issues)),
                Err(issues) => {
                    print_issues(&issues);
                    return 1;
                }
            }
        }
        match (&torsion, aileron) {
            (Some(Ok(a)), Some((e0, e1, d))) => {
                found.push(alder_report::analyses::aileron_torsion(a, e0, e1, d))
            }
            (Some(Err(issues)), _) => {
                print_issues(issues);
                return 1;
            }
            _ => {}
        }
        if found.is_empty() {
            found.push(alder_report::analyses::not_computed(
                alder_report::AnalysisGroup::Military,
                "MIL rolling manoeuvres",
                "MIL-A-8861B(AS) 3.3.1",
                "The contract has no [aileron] data.",
            ));
        }
        for mut x in found {
            // set only on a "none" certification basis (`refuse_unused_limits`)
            if let Some(mc) = MIL_CLASS.get() {
                let class = format!("{mc:?}").to_uppercase();
                x.inputs.push(("--mil-class".into(), class));
            }
            if let Some(kg) = MIL_BASIC_KG.get() {
                x.inputs.push(("--mil-basic-kg".into(), format!("{kg} kg")));
            }
            collect::push(x);
        }
        return 0;
    }
    let errors = print_issues(&r.issues);
    if !mil_only {
        println!(
            "Unsymmetrical (rolling) wing loads, limit, {}",
            if contract.aircraft.cert_basis.is_part25() {
                "25.349(b) unsymmetrical gust"
            } else {
                "23.349(a)"
            }
        );
    }
    if !mil_only {
        println!("\n  case                         side fraction   loaded root Mx kNm   other root Mx kNm   net roll kNm   net shear kN");
        for k in &r.cases {
            println!(
                "  {:<28}{:>13.2}{:>21.1}{:>20.1}{:>15.1}{:>15.1}",
                k.label,
                k.other_side_fraction,
                k.loaded_side.mx_nm / 1000.0,
                k.other_side.mx_nm / 1000.0,
                k.net_rolling_moment_nm / 1000.0,
                k.net_shear_n / 1000.0
            );
        }
        if r.cases.iter().any(|k| k.roll_accel_rad_s2.is_some()) {
            println!("\n  23.347(a) / 25.349: unbalanced moment reacted by the roll inertia of the principal masses");
            println!("  case                         roll accel rad/s2   loaded root kN / kNm   other root kN / kNm");
            for k in &r.cases {
                let (Some(a), Some(l), Some(o)) = (
                    k.roll_accel_rad_s2,
                    k.balanced_loaded_side,
                    k.balanced_other_side,
                ) else {
                    continue;
                };
                println!(
                    "  {:<28}{:>18.2}{:>14.1} /{:>7.1}{:>14.1} /{:>7.1}",
                    k.label,
                    a,
                    l.0 / 1000.0,
                    l.1 / 1000.0,
                    o.0 / 1000.0,
                    o.1 / 1000.0
                );
            }
        }
    }
    let mut man_json = None;
    let mut accel_json = None;
    if let Some(res) = manoeuvres {
        match res {
            Ok(m) => {
                if far25_roll {
                    println!("\n25.349(a) steady rolling manoeuvres, limit (ESTIMATE: strip-theory loads, symmetric part scaled linearly from point A)");
                } else {
                    println!("\nMIL-A-8861B(AS) 3.3.1 rolling manoeuvres, limit (ESTIMATE: strip-theory steady roll, 270 deg/s cap, symmetric part scaled linearly from point A; rolling acceleration and check of the roll in the next table, yaw not modelled; 3.3.2 landing approach at VF uses the clean-wing strips, flap airloads not modelled)");
                }
                println!("  case                                   V m/s   n    aileron deg  p deg/s  shear incr kN   bend incr kNm  down-wing root kN / kNm   other-wing root kN / kNm");
                for k in &m {
                    println!(
                        "  {:<38}{:>6.1}{:>6.2}{:>11.2}{:>9.2}{:>14.2}{:>15.1}{:>14.1} /{:>8.1}{:>13.1} /{:>8.1}",
                        k.label,
                        k.v_eas_ms,
                        k.n,
                        k.aileron_deg,
                        k.roll_rate_rad_s.to_degrees(),
                        k.root_shear_increment_n / 1000.0,
                        k.bending_increment_at_aileron_nm / 1000.0,
                        k.down_aileron_wing.0 / 1000.0,
                        k.down_aileron_wing.1 / 1000.0,
                        k.other_wing.0 / 1000.0,
                        k.other_wing.1 / 1000.0
                    );
                }
                man_json = Some(alder_core::rolling::manoeuvres_json(&m));
                if m.iter().any(|k| k.torsion_increment_nm.is_some()) {
                    println!("\n  wing torsion increment, down-going aileron's wing (the other wing takes the opposite), root, N m");
                    for k in &m {
                        if let Some(t) = k.torsion_increment_nm {
                            println!("  {:<38}{t:>12.0}", k.label);
                        }
                    }
                } else {
                    println!("\n  wing torsion of the aileron deflections not computed: give aileron.section_cm_delta_per_rad");
                }
            }
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        }
        if far25_roll {
            match alder_core::rolling::roll_accelerations(&contract, &w) {
                Ok(a) => {
                    println!("\n25.349(a)(1) maximum angular acceleration (zero roll velocity), limit (ESTIMATE: strip-theory aileron load)");
                    println!("  case                                                      aileron deg  roll accel rad/s2  down-wing root kN / kNm  other-wing root kN / kNm  torsion Nm");
                    for k in &a {
                        println!(
                            "  {:<58}{:>11.2}{:>19.3}{:>13.1} /{:>8.1}{:>13.1} /{:>8.1}  {}",
                            k.label,
                            k.aileron_deg,
                            k.roll_accel_rad_s2,
                            k.down_aileron_wing.0 / 1000.0,
                            k.down_aileron_wing.1 / 1000.0,
                            k.other_wing.0 / 1000.0,
                            k.other_wing.1 / 1000.0,
                            k.torsion_increment_nm
                                .map_or("not computed".into(), |t| format!("{t:.0}"))
                        );
                    }
                    let worst = alder_core::rolling::worst_outboard(&a);
                    if worst.is_empty() {
                        println!("  no engine or point mass off the centreline: (a)(1) applies to airplanes with outboard concentrations");
                    }
                    for (name, y, dn) in worst {
                        println!("  outboard mass '{name}' at y = {y:.2} m: vertical load factor increment +/- {dn:.3}");
                    }
                    accel_json = Some(alder_core::rolling::roll_accelerations_json(&a));
                }
                Err(issues) => {
                    print_issues(&issues);
                    return 1;
                }
            }
        }
    }
    let mut transient_json = None;
    if let Some((t, warnings)) = &transients {
        print_issues(warnings);
        print_mil_roll_transients(t, &alder_core::rolling::mil_roll_notes(&contract));
        transient_json = Some(alder_core::rolling::mil_roll_transients_json(t));
    }
    let mut ail_json = None;
    if let (Some((e0, e1, d)), Some(res)) = (aileron, torsion) {
        match res {
            Ok(a) => {
                println!("\n  23.349(b) aileron torsion increment (dCm = -0.01 delta, delta = {d} deg, span {e0}..{e1} of the semi-span)");
                for k in &a {
                    println!(
                        "  {:<28} V {:>6.1} m/s  n {:>5.2}  increment {:>10.0} N m  root torsion {:>10.0} N m",
                        k.label, k.v_eas_ms, k.n, k.torsion_increment_nm, k.root_torsion_nm
                    );
                }
                ail_json = Some(alder_core::rolling::aileron_json(&a));
            }
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        }
    }
    if let Some(out) = json_out {
        let mut text = alder_core::rolling::to_json(&r);
        if ail_json.is_some() || man_json.is_some() || accel_json.is_some() {
            let mut v: serde_json::Value = serde_json::from_str(&text).expect("json");
            if let Some(a) = ail_json {
                v["aileron_23_349_b"] = a;
            }
            if let Some(m) = man_json {
                v["manoeuvres_25_349_a"] = m;
            }
            if let Some(t) = transient_json {
                v["mil_roll_transients_3_3_1"] = t;
                v["mil_roll_notes"] = alder_core::rolling::mil_roll_notes(&contract).into();
            }
            if let Some(a) = accel_json {
                v["roll_accelerations_25_349_a_1"] = a;
            }
            text = serde_json::to_string_pretty(&v).expect("json");
        }
        if let Err(err) = save(&out, text) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

/// The MIL-A-8861B(AS) 3.3.1 rolling-acceleration and check cases of `alder roll --mil-class`.
fn print_mil_roll_transients(t: &[alder_core::rolling::MilRollTransient], notes: &[String]) {
    println!("\nMIL-A-8861B(AS) 3.3.1 rolling acceleration (initiation) and check of the roll, limit (ESTIMATE: lateral control taken as a step, rigid-wing strip loads, roll inertia relief)");
    println!("  case                                                                  V m/s   n    aileron deg  p deg/s  accel rad/s2  shear incr kN  aileron-station bend airload kNm  down-wing root kN / kNm  other-wing root kN / kNm  torsion Nm");
    for k in t {
        println!(
            "  {:<68}{:>7.1}{:>6.2}{:>11.2}{:>9.2}{:>14}{:>15.2}{:>20.1}{:>14.1} /{:>8.1}{:>13.1} /{:>8.1}  {}",
            k.label,
            k.v_eas_ms,
            k.n,
            k.aileron_deg,
            k.roll_rate_rad_s.to_degrees(),
            k.roll_accel_rad_s2
                .map_or("no inertia".into(), |a| format!("{a:.3}")),
            k.root_shear_increment_n / 1000.0,
            k.bending_airload_at_aileron_nm / 1000.0,
            k.down_aileron_wing.0 / 1000.0,
            k.down_aileron_wing.1 / 1000.0,
            k.other_wing.0 / 1000.0,
            k.other_wing.1 / 1000.0,
            k.torsion_increment_nm
                .map_or("not computed".into(), |t| format!("{t:.0}"))
        );
    }
    for (name, y, dn) in alder_core::rolling::worst_outboard_mil(t) {
        println!(
            "  outboard mass '{name}' at y = {y:.2} m: vertical load factor increment +/- {dn:.3}"
        );
    }
    for n in notes {
        println!("  note: {n}");
    }
}

fn refuse_unused_cylinders(c: &Contract, cylinders: Option<u32>) {
    use alder_core::contract::PropulsorKind;
    if cylinders.is_some() && !c.propulsion.iter().any(|p| p.kind == PropulsorKind::Piston) {
        usage_error(
            "--cylinders applies to piston engines only, and this contract has none: remove it",
        );
    }
}

fn engine_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("engine needs a contract file")
    };
    let mut json_out = None;
    let mut cylinders = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            "--cylinders" => {
                cylinders = Some(
                    args.get(i + 1)
                        .and_then(|v| v.parse::<u32>().ok())
                        .unwrap_or_else(|| usage_error("--cylinders needs a whole number")),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    refuse_unused_cylinders(&contract, cylinders);
    let vn = match alder_core::vn::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let e = match alder_core::engine::compute(&contract, &vn, cylinders) {
        Ok(e) => e,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        let far25 = contract.aircraft.cert_basis.is_part25();
        for a in alder_report::analyses::engine(&e, far25, cylinders) {
            collect::push(a);
        }
        return 0;
    }
    let errors = print_issues(&e.issues);
    println!(
        "Engine mount loads, limit unless the case says ULTIMATE (condition A n = {:.3})",
        e.n_a
    );
    println!("\n  engine           case                                          torque N m  vertical N    side N  clause");
    for k in &e.cases {
        println!(
            "  {:<16} {:<45}{:>10.0}{:>12.0}{:>10.0}  {}",
            k.engine, k.label, k.torque_nm, k.vertical_n, k.side_n, k.clause
        );
    }
    if !e.gyro.is_empty() {
        println!(
            "\n  Gyroscopic loads (23.371 / 25.371), moments on the engine mount at the maximum rotating speed"
        );
        println!("  engine           case                                          q rad/s  r rad/s   n   H kg m2/s  pitch Nm   yaw Nm  resultant  clause");
        for g in &e.gyro {
            println!(
                "  {:<16} {:<45}{:>8.3}{:>9.3}{:>6.2}{:>11.1}{:>10.0}{:>9.0}{:>11.0}  {}",
                g.engine,
                g.label,
                g.pitch_rate_rad_s,
                g.yaw_rate_rad_s,
                g.load_factor,
                g.angular_momentum_nms,
                g.pitching_moment_signed_nm.unwrap_or(g.pitching_moment_nm),
                g.yawing_moment_signed_nm.unwrap_or(g.yawing_moment_nm),
                g.resultant_nm,
                g.clause
            );
        }
        println!("  Moments are signed (nose-up pitch rate, nose-right yaw rate positive; reversing a rate reverses its moment) when the propulsor has rotation_sense, magnitudes otherwise.");
        for g in e
            .gyro
            .iter()
            .filter(|g| g.thrust_n.is_some() || g.prop_normal_force_n.is_some())
        {
            let f = |x: Option<f64>| x.map_or("not given".to_string(), |x| format!("{x:.0} N"));
            println!(
                "  with {} {}: thrust {}, propeller normal force {}",
                g.engine,
                g.clause,
                f(g.thrust_n),
                f(g.prop_normal_force_n)
            );
        }
    }
    if !e.support.is_empty() {
        println!(
            "\n  Supporting structure (23.361(a), 23.363, 25.361(a)(1), 25.363(a)): inertia force and moment about the reference point, torque about x either sign"
        );
        println!("  engine           carried by   ref x, y m       Fy N      Fz N    Mx Nm    My Nm    Mz Nm  torque Nm  case");
        for s in &e.support {
            println!(
                "  {:<16} {:<10} {:>7.2} {:>6.2} {:>9.0} {:>9.0} {:>8.0} {:>8.0} {:>8.0} {:>10.0}  {} ({})",
                s.engine,
                s.carried_by,
                s.ref_m[0],
                s.ref_m[1],
                s.force_n[1],
                s.force_n[2],
                s.moment_nm[0],
                s.moment_nm[1],
                s.moment_nm[2],
                s.torque_nm,
                s.label,
                s.clause
            );
        }
    }
    if !e.transient.is_empty() {
        println!("\n  Engine failure transient loads, ULTIMATE, with 1 g (25.362), at the engine CG (x aft, y right, z up)");
        println!("  engine           case                                             Fx N      Fy N      Fz N    Mx Nm    My Nm    Mz Nm  clause");
        for t in &e.transient {
            println!(
                "  {:<16} {:<45}{:>10.0}{:>10.0}{:>10.0}{:>9.0}{:>9.0}{:>9.0}  {}",
                t.engine,
                t.name,
                t.force_n[0],
                t.force_n[1],
                t.force_n[2],
                t.moment_nm[0],
                t.moment_nm[1],
                t.moment_nm[2],
                t.clause
            );
        }
    }
    if let Some(out) = json_out {
        if let Err(err) = save(&out, alder_core::engine::to_json(&e)) {
            error_line!("Error: cannot write '{out}': {err}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn ground_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("ground needs a contract file")
    };
    let mut json_out = None;
    let mut n_inertia = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            "--n-inertia" => {
                n_inertia = Some(
                    args.get(i + 1)
                        .and_then(|v| v.parse::<f64>().ok())
                        .unwrap_or_else(|| usage_error("--n-inertia needs a number")),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let g = match alder_core::ground::compute(&contract, n_inertia) {
        Ok(g) => g,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::ground(
            &g,
            contract.aircraft.cert_basis.is_part25(),
            n_inertia,
        ));
        return 0;
    }
    let errors = print_issues(&g.issues);
    let (part, k_text) = if contract.aircraft.cert_basis.is_part25() {
        ("25.473", "aft drag 25 % of vertical".to_string())
    } else {
        ("23.473(d)", format!("K = {:.3}", g.k))
    };
    println!(
        "Ground loads, limit: W = {:.0} N, descent {:.2} m/s ({part}), n inertia {:.2} ({}), {k_text}",
        g.weight_n, g.descent_velocity_ms, g.n_inertia, g.n_inertia_basis
    );
    println!("\n  case                                           leg           vertical N   drag N (aft)   side N  clause");
    for k in &g.cases {
        for l in &k.legs {
            println!(
                "  {:<46} {:<12}{:>12.0}{:>15.0}{:>9.0}  {}",
                k.label, l.leg, l.vertical_n, l.drag_n, l.side_n, k.clause
            );
        }
    }
    println!("\n  balance about the CG (23.471, 25.471): x aft, y right, z up; load factors are external loads over weight; positive angular acceleration is right wing up, nose up, nose left\n  {:<60} {:>11} {:>11} {:>11} {:>6} {:>6} {:>6} {:>8} {:>8} {:>8}", "case", "Mx N m", "My N m", "Mz N m", "nx", "ny", "nz", "ax", "ay", "az rad/s2");
    for (k, b) in g.cases.iter().zip(&g.balance) {
        let (n, a) = (b.load_factor, b.angular_accel_rad_s2);
        println!(
            "  {:<60} {:>11.0} {:>11.0} {:>11.0} {:>6.2} {:>6.2} {:>6.2} {:>8.2} {:>8.2} {:>8.2}",
            k.label,
            b.moment_nm[0],
            b.moment_nm[1],
            b.moment_nm[2],
            n[0],
            n[1],
            n[2],
            a[0],
            a[1],
            a[2]
        );
        for (leg, t) in &b.leg_torques_nm {
            println!(
                "  {:<60} torque on {leg}: {t:.0} N m about the vertical",
                ""
            );
        }
    }
    if !g.tie_down.is_empty() {
        println!(
            "\n  tie-down in a {} wind, 23.415(c)\n  {:<20} {:<52} {:>6} {:>14} {:>14} {:>7}",
            if contract.aircraft.cert_basis == alder_core::contract::CertBasis::Cs23 {
                "120 km/h"
            } else {
                "65 knot"
            },
            "surface",
            "position",
            "K",
            "hinge N m",
            "system N m",
            "pieces"
        );
        for t in &g.tie_down {
            println!(
                "  {:<20} {:<52} {:>6.2} {:>14.1} {:>14.1} {:>7}",
                t.surface, t.position, t.k, t.hinge_moment_nm, t.system_moment_nm, t.pieces
            );
        }
    }
    if let Some(t) = &g.tie_points {
        println!(
            "\n  tie-down point loads in a {} wind, {} (rope tension, and its force on the fitting: aft, right, up)\n  {:<24} {:>11} {:>10} {:>10} {:>10} {:>9}  condition",
            t.wind, t.clause, "point", "tension N", "x N", "y N", "z N", "azimuth"
        );
        for p in &t.points {
            println!(
                "  {:<24} {:>11.0} {:>10.0} {:>10.0} {:>10.0} {:>9.0}  {}",
                p.name,
                p.tension_n,
                p.force_n[0],
                p.force_n[1],
                p.force_n[2],
                p.azimuth_deg,
                p.condition
            );
        }
        for a in &t.assumptions {
            println!("  - {a}");
        }
    }
    if let Some(a) = &g.airframe {
        print_ground_airframe(a);
    }
    print_gear_dynamics(&g.dynamics);
    println!("\n  assumptions:");
    for a in &g.assumptions {
        println!("  - {a}");
    }
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::ground::to_json(&g)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

/// Envelope of the ground cases carried into the wing and the fuselage (25.471(a)(2), 23.471).
fn print_ground_airframe(a: &alder_core::ground_airframe::AirframeLoads) {
    println!(
        "\n  ground loads with the balancing inertia loads in the airframe, {} complete cases (limit; 23.471, 25.471(a)(2))",
        a.cases.len()
    );
    println!("  wing (each side as a right wing; moments about the elastic axis; largest over all span stations)");
    println!(
        "  {:<14} {:>6} {:>13} {:<58} {:>13} case",
        "quantity", "eta", "max", "case", "min"
    );
    for r in a.wing_extremes() {
        println!(
            "  {:<14} {:>6.2} {:>13.0} {:<58} {:>13.0} {}",
            r.quantity, r.station, r.max, r.max_case, r.min, r.min_case
        );
    }
    if a.fuselage_included {
        println!("  fuselage (loads forward of the station; axial compression positive)");
        println!(
            "  {:<14} {:>6} {:>13} {:<58} {:>13} case",
            "quantity", "x m", "max", "case", "min"
        );
        for r in a.fuselage_extremes() {
            println!(
                "  {:<14} {:>6.2} {:>13.0} {:<58} {:>13.0} {}",
                r.quantity, r.station, r.max, r.max_case, r.min, r.min_case
            );
        }
    }
    println!(
        "  local conditions not carried into the airframe: {}",
        a.local_only.join("; ")
    );
    for t in &a.assumptions {
        println!("  - {t}");
    }
}

/// The gear dynamic results of `alder ground`; sections without data print nothing (the warnings say
/// what was not computed).
fn print_gear_dynamics(d: &alder_core::gear_dyn::DynamicsResults) {
    if let Some(s) = &d.speeds {
        println!(
            "\n  landing contact speeds, true airspeed: level {:.2} m/s",
            s.level_ms
        );
        if let (Some(vl2), Some(td)) = (s.vl2_ms, s.tail_down_ms) {
            println!(
                "  25.479(a): VL1 {:.2} m/s, VL2 {vl2:.2} m/s, tail-down {td:.2} m/s, downwind added {:.2} m/s",
                s.vl1_ms, s.tailwind_added_ms
            );
        }
    }
    if !d.spin_up.is_empty() {
        println!(
            "\n  wheel spin-up (23 App. D), loads per leg\n  {:<52} {:<12} {:>9} {:>9} {:>11} {:>11} {:>11} {:>9}",
            "case", "leg", "V_H m/s", "t s", "vertical N", "App. D N", "design N", "friction"
        );
        for r in &d.spin_up {
            let case = if r.condition == "full load" {
                r.case.clone()
            } else {
                format!("{}, {}", r.case, r.condition)
            };
            println!(
                "  {case:<52} {:<12} {:>9.2} {:>9.4} {:>11.0} {:>11.0} {:>11.0} {:>9}",
                r.leg,
                r.contact_speed_ms,
                r.time_s,
                r.vertical_spin_up_n,
                r.drag_appendix_d_n,
                r.drag_design_n,
                if r.capped { "limit" } else { "-" }
            );
        }
    }
    if !d.roll.is_empty() {
        println!(
            "\n  rough-ground roll, 25.491 (ALDER quarter-car estimate), worst speed per leg\n  {:<12} {:<24} {:>9} {:>11} {:>11} {:>15} {:>15}",
            "leg", "condition", "speed m/s", "static N", "peak N", "static stroke m", "beyond static m"
        );
        for r in &d.roll {
            println!(
                "  {:<12} {:<24} {:>9.2} {:>11.0} {:>11.0} {:>15.3} {:>15.3}{}{}",
                r.leg,
                r.condition,
                r.speed_ms,
                r.static_n,
                r.peak_n,
                r.static_stroke_m,
                r.peak_stroke_m,
                if r.over_stroke {
                    " past the stroke"
                } else {
                    ""
                },
                if r.liftoff {
                    " wheel leaves the ground"
                } else {
                    ""
                }
            );
        }
    }
    if !d.wheel_loads.is_empty() {
        println!(
            "\n  wheel loads, 25.511(b), tires inflated: heaviest wheel of each leg over all cases (all cases in --json)\n  {:<12} {:<52} {:>11} {:>11} {:>11}",
            "leg", "case", "unit N", "heavy N", "light N"
        );
        let mut legs: Vec<&str> = d.wheel_loads.iter().map(|w| w.leg.as_str()).collect();
        legs.dedup();
        for leg in legs {
            if let Some(w) = d
                .wheel_loads
                .iter()
                .filter(|w| w.leg == leg)
                .max_by(|a, b| a.heavy_wheel_n.total_cmp(&b.heavy_wheel_n))
            {
                println!(
                    "  {:<12} {:<52} {:>11.0} {:>11.0} {:>11.0}",
                    w.leg, w.case, w.unit_vertical_n, w.heavy_wheel_n, w.light_wheel_n
                );
            }
        }
    }
    if !d.deflated_wheel_loads.is_empty() {
        println!(
            "\n  wheel loads with deflated tires, 25.511(c): largest inflated wheel of each leg (all cases in --json)\n  {:<12} {:<52} {:>8} {:>11} {:>11} {:>11}",
            "leg", "case", "deflated", "unit N", "inflated N", "deflated N"
        );
        let mut legs: Vec<&str> = d
            .deflated_wheel_loads
            .iter()
            .map(|w| w.leg.as_str())
            .collect();
        legs.sort_unstable();
        legs.dedup();
        for leg in legs {
            if let Some(w) = d
                .deflated_wheel_loads
                .iter()
                .filter(|w| w.leg == leg)
                .max_by(|a, b| a.inflated_wheel_n.total_cmp(&b.inflated_wheel_n))
            {
                println!(
                    "  {:<12} {:<52} {:>8} {:>11.0} {:>11.0} {:>11.0}",
                    w.leg,
                    w.case,
                    w.deflated,
                    w.unit_vertical_n,
                    w.inflated_wheel_n,
                    w.deflated_wheel_n
                );
            }
        }
    }
    if !d.drop.rows.is_empty() {
        println!(
            "\n  dynamic landing with your gear curves, 25.473(c) (ALDER heave and pitch model): governing condition (all in --json)\n  {:<20} {:<17} {:<12} {:>8} {:>11} {:>8} {:>9} {:>9} {:>6}",
            "condition", "touchdown", "leg", "sink m/s", "peak N", "t s", "stroke m", "tire m", "n CG"
        );
        for r in d.drop.governing() {
            println!(
                "  {:<20} {:<17} {:<12} {:>8.2} {:>11.0} {:>8.3} {:>9.3} {:>9.3} {:>6.2}{}",
                r.condition,
                r.touchdown,
                r.leg,
                r.sink_ms,
                r.peak_n,
                r.time_s,
                r.stroke_m,
                r.tire_deflection_m,
                r.n_cg,
                if r.over_stroke {
                    " past the stroke"
                } else {
                    ""
                }
            );
        }
    }
    if !d.drop.modes.is_empty() {
        println!(
            "\n  transient response of structural modes, 25.305(c) (ALDER single-mode estimate)\n  {:<24} {:>8} {:>8}  load history",
            "mode", "Hz", "DAF"
        );
        for m in &d.drop.modes {
            println!(
                "  {:<24} {:>8.2} {:>8.3}  {}",
                m.name, m.frequency_hz, m.amplification, m.load
            );
        }
    }
    if !d.overhung.is_empty() {
        println!(
            "\n  overhung masses in the level landing (ALDER single-mode estimate)\n  {:<16} {:<13} {:>8} {:>8} {:>8} {:>12}",
            "mass", "clause", "ground", "DAF", "n total", "vertical N"
        );
        for o in &d.overhung {
            println!(
                "  {:<16} {:<13} {:>8.3} {:>8.3} {:>8.3} {:>12.0}",
                o.name, o.clause, o.ground_factor, o.amplification, o.load_factor, o.vertical_n
            );
        }
    }
}

fn water_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("water needs a contract file")
    };
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let r = match alder_core::water::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::water(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "Water loads, 14 CFR Part {} (limit; ultimate = limit x {})",
        r.part,
        alder_core::contract::factor_of_safety(&contract)
    );
    println!(
        "Design landing mass {:.0} kg, take-off {:.0} kg, VS0 {:.2} m/s, pitch radius of gyration {:.3} m, wing lift {:.3} W ({}.525(d))",
        r.design_landing_mass_kg,
        r.takeoff_mass_kg,
        r.vs0_eas_ms,
        r.pitch_radius_m,
        r.lift_fraction,
        r.part
    );
    println!("\nHull or main float landing, {0}.527 and {0}.529 (up = perpendicular to the keel; M nose up about the CG; side loads inboard)", r.part);
    println!("  condition                     case                                         n_w     x m       up N     side N      M N m  clause");
    for l in &r.landing {
        println!(
            "  {:<30}{:<42}{:>6.3} {:>7.3} {:>10.0} {:>10.0} {:>10.0}  {}",
            l.condition, l.label, l.n_w, l.x_m, l.up_n, l.side_n, l.pitch_moment_nm, l.clause
        );
        if let (Some(a), Some(fx), Some(fz)) = (l.keel_angle_deg, l.fx_aft_n, l.fz_up_n) {
            println!("      keel angle {a:.2} deg: aft {fx:.0} N, up {fz:.0} N");
        }
        if let Some([y, z]) = l.side_point_yz_m {
            println!("      side load at y {y:.3} m from the hull centreline, z {z:.3} m");
        }
        if let Some(f) = l.reduced_up_n {
            println!("      carry-through and seaplane structure only, K1 x 0.8: up {f:.0} N ({}.527(c))", r.part);
        }
    }
    let t = &r.takeoff;
    println!(
        "\nTake-off, {}: wing lift zero, downward inertia load factor n = {:.3} at {:.0} kg (VS1 {:.2} m/s, dead rise {:.1} deg)",
        t.clause, t.n, t.mass_kg, t.vs1_eas_ms, t.deadrise_deg
    );
    println!("\nBottom pressures, {}.533, kPa (keel to chine; unsymmetrical distributed = this on one side, half on the other)", r.part);
    println!("  body               x m     K2   beta  beta_k     keel  flare start    chine  distributed");
    for p in &r.pressures {
        let flare = p
            .flare_start_pa
            .map_or("-".to_string(), |v| format!("{:.1}", v / 1000.0));
        println!(
            "  {:<16}{:>6.3} {:>6.3} {:>6.1} {:>7.1} {:>8.1} {:>12} {:>8.1} {:>12.1}",
            p.body,
            p.x_m,
            p.k2,
            p.deadrise_deg,
            p.keel_deadrise_deg,
            p.keel_pa / 1000.0,
            flare,
            p.chine_pa / 1000.0,
            p.distributed_pa / 1000.0
        );
    }
    if let Some(f) = &r.aux_float {
        println!(
            "\nAuxiliary float at y = {:.3} m (each of the pair), {}.535: ry {:.3}, beta_s {:.1} deg, L {:.0} N (formula {:.0} N, three displacements {:.0} N)",
            f.y_m, r.part, f.ry, f.beta_s_deg, f.load_n, f.formula_load_n, f.limit_load_n
        );
        println!(
            "  case                              x m       up N     side N      aft N  clause"
        );
        for k in &f.cases {
            println!(
                "  {:<30}{:>7.3} {:>10.0} {:>10.0} {:>10.0}  {}",
                k.label, k.x_m, k.up_n, k.side_n, k.aft_n, k.clause
            );
        }
        println!(
            "  {} would give a side load of {:.0} N",
            r.printed_d_source(),
            f.printed_d_side_n
        );
    }
    for s in &r.seawing {
        println!(
            "\nSeawing {} ({}.537, test data: {}): force {:?} N at {:?} m",
            s.name, r.part, s.source, s.force_n, s.point_m
        );
    }
    println!("\nNot computed:");
    for n in &r.not_computed {
        println!("  {n}");
    }
    println!("Assumptions:");
    for a in &r.assumptions {
        println!("  {a}");
    }
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::water::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn tail_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("tail needs a contract file")
    };
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let vn = match alder_core::vn::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let t = match alder_core::tail::compute(&contract, &vn, &w) {
        Ok(t) => t,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::tail(
            &t,
            contract.aircraft.cert_basis.is_part25(),
        ));
        return 0;
    }
    let errors = print_issues(&t.issues);
    let factor_clause = if contract.aircraft.cert_basis.is_part25() {
        "25.303"
    } else {
        "23.303"
    };
    println!("Tail loads, limit (ultimate = limit x factor, {factor_clause})");
    println!("\n  case                                         V m/s      n  balancing N  increment N     total N  clause");
    for k in &t.cases {
        println!(
            "  {:<44} {:>6.1} {:>6.2} {:>12.0} {:>12.0} {:>11.0}  {}",
            format!("{} {}", k.surface, k.label),
            k.v_eas_ms,
            k.n,
            k.balancing_n,
            k.increment_n,
            k.total_n,
            k.clause
        );
    }
    if !t.empennage.is_empty() {
        println!("\nCombined, induced and unsymmetrical empennage loads, limit (ESTIMATE; halves normal to the surface, + up; fin + toward +y)");
        println!("\n  case                                                                              V m/s     left N    right N      fin N  roll N m  clause");
        for k in &t.empennage {
            println!(
                "  {:<80} {:>6.1} {:>10.0} {:>10.0} {:>10.0} {:>9.0}  {}",
                k.label, k.v_eas_ms, k.left_n, k.right_n, k.fin_n, k.rolling_moment_nm, k.clause
            );
        }
    }
    if !t.pitch_rates.is_empty() {
        println!("\nPitch rates of the pull-up and steady-turn manoeuvres, 25.337(a), 25.331(a)(2), sea level");
        println!("\n  condition            point manoeuvre     V m/s      n  q rad/s  r rad/s  tail alpha deg  elevator incr deg");
        for k in &t.pitch_rates {
            println!(
                "  {:<20} {:<5} {:<12} {:>6.1} {:>6.2} {:>8.3} {:>8.3} {:>15.2}  {}",
                k.condition,
                k.point,
                k.manoeuvre,
                k.v_eas_ms,
                k.n,
                k.pitch_rate_rad_s,
                k.yaw_rate_rad_s,
                k.tail_alpha_deg,
                k.elevator_deg
                    .map_or("not computed (no [pitch_control])".into(), |d| format!(
                        "{d:.2}{}",
                        k.elevator_mistrim_deg
                            .map_or(String::new(), |(u, n)| format!(
                                "  (out of trim {u:.2} / {n:.2})"
                            ))
                    ))
            );
        }
    }
    for a in &t.assumptions {
        println!("\nAssumption: {a}");
    }
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::tail::to_json(&t)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

fn appendix_a_cmd(args: &[String]) -> i32 {
    let mut rest = args.to_vec();
    let mut cylinders = None;
    if let Some(i) = rest.iter().position(|a| a == "--cylinders") {
        cylinders = Some(
            rest.get(i + 1)
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or_else(|| usage_error("--cylinders needs a whole number")),
        );
        rest.drain(i..i + 2);
    }
    let (contract, json_out) = match contract_and_json("appendix-a", &rest) {
        Ok(x) => x,
        Err(code) => return code,
    };
    refuse_unused_cylinders(&contract, cylinders);
    let r = match alder_core::appendix_a::compute(&contract, cylinders) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::appendix_a(&r, cylinders));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "Appendix A to {}, simplified design load criteria (limit; ultimate = limit x 1.5)",
        part_name(&contract, "23")
    );
    println!(
        "Table 1: n1 = {:.2}, n2 = {:.2}, flaps down {:.2} and {:.2}; CNA {:+.2} / {:+.2}",
        r.n1, r.n2, r.n_flap[0], r.n_flap[1], r.cna[0], r.cna[1]
    );
    println!("\nMinimum design speeds (Figure A3) and gust factors (Figures A1, A2, DIGITISED)");
    let f = |x: Option<f64>| x.map_or("not computed".to_string(), |v| format!("{v:.2}"));
    for w in &r.weights {
        let m = w.min_speeds;
        println!(
            "  {} ({:.0} kg, n1 W/S {:.1} lb/ft2, K {:.2}): VA {:.1}, VC {:.1}, VD {:.1}, VF {:.1} m/s EAS; n3 = {}, n4 = {}",
            w.name,
            w.mass_kg,
            w.n1_ws_psf,
            w.k,
            m.va_ms,
            m.vc_ms,
            m.vd_ms,
            m.vf_ms,
            f(w.n3),
            f(w.n4)
        );
    }
    println!("\nFlight conditions at design weight (Figure A4; wing load normal to the wind)");
    println!("  condition        V m/s     n   wing load N   chordwise N  clause");
    for k in &r.conditions {
        println!(
            "  {:<14} {:>7.1} {:>5.2} {:>13.0} {:>13}  [{}]",
            k.label,
            k.v_eas_ms,
            k.n,
            k.wing_airload_n,
            k.chordwise_n.map_or("-".to_string(), |v| format!("{v:.0}")),
            k.clause
        );
    }
    let u = &r.unsymmetrical;
    println!(
        "\nUnsymmetrical wing (A23.9(c)(2)): {:.0} N on one side, {:.0} N on the other ({:.0} percent), rolling moment about {:.0} N m",
        u.loaded_side_n,
        u.other_side_n,
        100.0 * u.other_fraction,
        u.rolling_moment_nm
    );
    if let Some(a) = &r.aileron {
        println!(
            "Aileron torsion (A23.9(c)(3), (4)): {:.0} N per side; deflections at VA {:.1} deg total, at VC {:.1}, at VD {:.1}; K = {:.3}, critical {} {:.1} m/s, delta {:.1} deg; torsion about the aerodynamic centre per semi-wing: up-aileron side {:.0} N m, down-aileron side {:.0} N m",
            a.per_side_n,
            a.delta_p_deg,
            a.delta_a_deg,
            a.delta_b_deg,
            a.k,
            a.critical_speed,
            a.v_eas_ms,
            a.delta_deg,
            a.torsion_up_side_nm,
            a.torsion_down_side_nm
        );
    }
    println!(
        "\nTail surface loads (A23.11(c)(1), Figure A5; speed factor {:.3})",
        r.speed_factor
    );
    for t in &r.tail {
        let un = t.unsymmetrical_n.map_or(String::new(), |[a, b]| {
            format!(", unsymmetrical {a:.0} N one side and {b:.0} N the other")
        });
        println!(
            "  {:<12} w = {:>6.0} Pa, load {:>7.0} N ({}){un}",
            t.surface,
            t.w_pa,
            t.load_n,
            if t.vertical {
                "right or left"
            } else {
                "up or down"
            }
        );
    }
    for k in &r.chordwise {
        println!(
            "  {:<12} Figure A7, d' = {:.2}, E = {:.2}: P1 = {:.0} Pa, P2 = {:.0} Pa",
            k.surface, k.d, k.e, k.p1_pa, k.p2_pa
        );
    }
    for k in &r.leading_edge {
        println!(
            "  {:<12} leading 10 percent +50 percent: {:.0} Pa at the leading edge, {:.0} Pa at 10 percent chord, pressures aft x {:.3}",
            k.surface, k.p_le_pa, k.p_10_pa, k.aft_factor
        );
    }
    if let Some(v) = r.aft_attachment_side_n {
        println!("Aft fuselage-to-wing attachment (A23.9(c)(1)): vertical surface load {v:.0} N");
    }
    for e in &r.engines {
        println!(
            "Engine mount '{}' (A23.9(d)(2), (3)): {:.0} N vertical with torque {}; side load {:.0} N (factor {})",
            e.engine,
            e.vertical_n,
            e.torque_nm
                .map_or("not computed".to_string(), |t| format!("{t:.0} N m")),
            e.side_n,
            e.side_factor
        );
    }
    println!("\nAssumptions:");
    for a in &r.assumptions {
        println!("  - {a}");
    }
    println!("\nNot computed here:");
    for n in &r.not_computed {
        println!("  - {n}");
    }
    let code = write_json(json_out, || alder_core::appendix_a::to_json(&r));
    if errors > 0 {
        1
    } else {
        code
    }
}

fn special_cmd(args: &[String]) -> i32 {
    let (contract, json_out) = match contract_and_json("special", args) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let vn = if contract.forward_surface.is_some() {
        match alder_core::vn::compute(&contract) {
            Ok(v) => Some(v),
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        }
    } else {
        None
    };
    let r = match alder_core::special::compute(&contract, vn.as_ref()) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::special(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "Special configurations, {} (limit; ultimate = limit x 1.5)",
        part_name(&contract, "23")
    );
    let cs = cs_prefix(&contract);
    // AMC 23.341(b) replaces the alleviation factor of 23.341(c) on CS-23.
    let formula_c = if cs.is_empty() {
        "23.341(c) n"
    } else {
        "CS 23.341(c) with AMC 23.341(b) Kg, n"
    };
    if let Some(f) = &r.forward {
        println!(
            "\nForward surface '{}' with aft wing '{}': largest up {:.0} N, down {:.0} N (mean-chord station {:.2} m)",
            f.surface, f.aft_surface, f.max_up_n, f.max_down_n, f.y_mean_m
        );
        println!("  condition / case                                  V m/s      n  forward N      aft N  qdot rad/s2  clause");
        let row = |p: &alder_core::special::SurfacePair| {
            println!(
                "  {:<48} {:>6.1} {:>6.2} {:>10.0} {:>10.0} {:>12.2}  [{}]",
                format!("{} / {}", p.condition, p.case),
                p.v_eas_ms,
                p.n,
                p.forward_n,
                p.aft_n,
                p.pitch_accel,
                p.clause
            )
        };
        f.balance.iter().for_each(row);
        f.gusts.iter().for_each(|g| row(&g.pair));
        f.manoeuvres.iter().for_each(row);
        for g in f.gusts.iter().filter(|g| g.pair.n > 1.0) {
            println!(
                "  {} / {}: rational n {:.2}, {formula_c} {:.2}, {:.0} ft; forward surface alone {:.2} rad/s2",
                g.pair.condition,
                g.pair.case,
                g.n_rational,
                g.n_formula_c,
                alder_core::units::m_to_ft(g.altitude_m),
                g.pitch_accel_forward_alone
            );
        }
        for u in &f.unsymmetrical {
            println!(
                "  {} / unsymmetrical at {} ({cs}23.302(a), {cs}23.349(a)): {:.0} N on one half, {:.0} N on the other",
                u.condition, u.point, u.loaded_side_n, u.other_side_n
            );
        }
    }
    if !r.flick.is_empty() {
        println!("\nFlick manoeuvre loads ({cs}23.347(b))");
        for k in &r.flick {
            println!(
                "  {}: n {:.2} at {:.1} m/s; wing {:.0} N, tail {:.0} N, rolling moment {:.0} N m, roll acceleration {:.2} rad/s2, unbalanced force {:.0} N ({})",
                k.name,
                k.n,
                k.v_eas_ms,
                k.wing_total_n,
                k.htail_total_n,
                k.rolling_moment_nm,
                k.roll_accel,
                k.unbalanced_force_n,
                k.source
            );
        }
    }
    if r.forward.is_none() && r.flick.is_empty() {
        println!("Nothing computed.");
    }
    if !r.assumptions.is_empty() {
        println!("\nAssumptions:");
        for a in &r.assumptions {
            println!("  - {a}");
        }
    }
    if !r.not_computed.is_empty() {
        println!("\nNot computed:");
        for n in &r.not_computed {
            println!("  - {n}");
        }
    }
    let code = write_json(json_out, || alder_core::special::to_json(&r));
    if errors > 0 {
        1
    } else {
        code
    }
}

fn controls_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("controls needs a contract file")
    };
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let r = match alder_core::controls::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::controls(&r));
        return 0;
    }
    let errors = print_issues(&r.issues);
    println!(
        "Control surface and system loads, 14 CFR Part {} (limit; ultimate = limit x {})",
        r.part,
        alder_core::contract::factor_of_safety(&contract)
    );
    if !r.ground_gust.is_empty() {
        println!(
            "\nGround gust hinge moments of one piece, {}.415 (system = 1.25 x hinge moment{})",
            r.part,
            if r.part == "25" {
                ", dynamic = a further 1.6 or your gust_dynamic_factor (25.415(e))"
            } else {
                ""
            }
        );
        println!("  surface        K      V m/s    q Pa   hinge N m  system N m  position");
        for g in &r.ground_gust {
            let dynamic = g
                .system_dynamic_moment_nm
                .map_or(String::new(), |d| format!("  dynamic {d:.1}"));
            println!(
                "  {:<12} {:>+6.2} {:>8.1} {:>7.0} {:>10.1} {:>11.1}  {}{}{}",
                g.surface,
                g.k,
                g.v_ms,
                g.q_pa,
                g.hinge_moment_nm,
                g.system_moment_nm,
                g.position,
                if g.either_sign {
                    " (either direction)"
                } else {
                    ""
                },
                dynamic
            );
        }
    }
    if !r.hinge_parallel.is_empty() {
        println!(
            "\nInertia loads parallel to the hinge line of one piece, {}.393(b)",
            r.part
        );
        for h in &r.hinge_parallel {
            println!(
                "  {:<12} K = {:>4.0}  W = {:>7.2} kg  force {:>9.0} N  (x{} pieces)",
                h.surface, h.k, h.mass_kg, h.force_n, h.pieces
            );
        }
    }
    println!(
        "\nLimit pilot forces, {}.397 (maximum factor {:.3} for {:.0} kg design mass); wheel rows are couple forces: torque = force x wheel diameter D (m)",
        r.part, r.pilot_weight_factor, r.design_mass_kg
    );
    println!("  control                           max N    min N  dual max N");
    for p in &r.pilot_forces {
        let f = |x: Option<f64>| x.map_or("      -".to_string(), |v| format!("{v:>7.0}"));
        println!(
            "  {:<30} {:>8} {:>8} {:>10}",
            p.control,
            f(p.max_n),
            f(p.min_n),
            f(p.dual_max_n)
        );
    }
    if let Some(note) = &r.appendix_a_note {
        println!("\n{note}");
    }
    if let Some(a) = &r.appendix_a {
        println!(
            "\nAppendix A to Part 23, A23.11 surface loadings of one piece (w = average loading)"
        );
        println!("  surface        w Pa     force N   hinge N m  case");
        for k in &a.cases {
            let h = k
                .hinge_moment_nm
                .map_or("        -".to_string(), |h| format!("{h:>9.1}"));
            println!(
                "  {:<12} {:>7.0} {:>10.0} {} {}  [{}]",
                k.surface, k.w_bar_pa, k.force_n, h, k.case, k.clause
            );
        }
    }
    print_flight_controls(&r);
    println!("\nNot computed or not modelled:");
    for n in &r.not_modelled {
        println!("  - {n}");
    }
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::controls::to_json(&r)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

/// Flight-condition loads, control systems, tabs and secondary controls of `alder controls`.
fn print_flight_controls(r: &alder_core::controls::ControlLoads) {
    let f = &r.flight;
    let p = r.part;
    let opt = |x: Option<f64>, d: usize| x.map_or("-".to_string(), |v| format!("{v:.d$}"));
    for w in r.pilot_forces.iter().filter(|w| w.wheel_couple) {
        println!(
            "Aileron critical parts: also a single tangential force of 1.25 x the couple force, maximum {} N, minimum {} N ({p}.397)",
            opt(w.single_tangential_max_n, 0),
            opt(w.single_tangential_min_n, 0)
        );
    }
    if !f.aileron_deflections.is_empty() {
        println!("\nAileron deflections in unsymmetrical flight (each aileron)");
        println!("  speed  V m/s  delta deg  roll rate deg/s  clause");
        for d in &f.aileron_deflections {
            println!(
                "  {:<5} {:>6.1} {:>10.2} {:>16.1}  {}",
                d.speed,
                d.v_eas_ms,
                d.delta_deg,
                d.roll_rate_rad_s.to_degrees(),
                d.clause
            );
        }
    }
    if !f.cases.is_empty() {
        println!("\nFlight-condition hinge moments and normal forces of one piece, {p}.391");
        println!("  surface      V m/s  alpha  delta   hinge N m  force N  condition");
        for k in &f.cases {
            println!(
                "  {:<11} {:>6.1} {:>6.1} {:>6.1} {:>11.1} {:>8}  {} (x{}) [{}]",
                k.surface,
                k.v_eas_ms,
                k.alpha_deg,
                k.delta_deg,
                k.hinge_moment_nm,
                opt(k.normal_force_n, 0),
                k.condition,
                k.pieces,
                k.clause
            );
            if let Some(l) = &k.limited {
                println!(
                    "               pilot-limited: delta {:.1} deg, tab {:.1} deg, hinge {:.1} N m, force {} N",
                    l.delta_deg,
                    l.tab_deg,
                    l.hinge_moment_nm,
                    opt(l.normal_force_n, 0)
                );
            }
            if let Some(n) = &k.limit_note {
                println!("               note: {n}");
            }
        }
    }
    for s in &f.systems {
        println!("\nControl system '{}' ({:?}), {}", s.name, s.kind, s.clause);
        println!(
            "  computed hinge moment {} N m{}",
            opt(s.computed_nm, 1),
            s.condition
                .as_ref()
                .map_or(String::new(), |c| format!(" ({c})"))
        );
        println!(
            "  factor {:.2}; minimum-force floor {} N m; cap {} N m",
            s.factor,
            opt(s.floor_nm, 1),
            opt(s.cap_nm, 1)
        );
        println!(
            "  limit load {} N m ({}); pilot force {} N; horn force {} N",
            opt(s.design_nm, 1),
            s.governed_by,
            opt(s.pilot_force_n, 0),
            opt(s.horn_force_n, 0)
        );
        if let Some(d) = &s.dual {
            println!(
                "  dual controls: opposed {:.0} N each; same direction {:.0} N each, {:.1} N m at the surfaces",
                d.opposed_each_n, d.same_direction_each_n, d.same_direction_moment_nm
            );
        }
        if let Some(g) = &s.ground {
            println!(
                "  ground gust (25.415(e)-(g), {}): 1.25 H {:.1} N m x dynamic {:.2}{}; surfaces to {} {:.1} N m; stops to flight deck {} N m",
                if g.gust_lock { "gust lock" } else { "no gust lock" },
                g.static_nm,
                g.dynamic_factor,
                g.stop_impact_factor
                    .map_or(String::new(), |x| format!(" x stop impact {x:.2}")),
                if g.gust_lock { "locks" } else { "stops" },
                g.surface_side_nm,
                opt(g.cockpit_side_nm, 1)
            );
        }
    }
    if !f.tabs.is_empty() {
        println!("\nTab loads of one piece, {p}.409");
        println!("  tab          V m/s  deg   force N  hinge N m  condition");
        for t in &f.tabs {
            println!(
                "  {:<11} {:>6.1} {:>4.1} {:>9.0} {:>10}  {} (x{}, {:?})",
                t.tab,
                t.v_eas_ms,
                t.tab_deg,
                t.normal_force_n,
                opt(t.hinge_moment_nm, 1),
                t.condition,
                t.pieces,
                t.function
            );
        }
    }
    if !f.secondary.is_empty() {
        println!("\nSecondary controls, {p}.405");
        for x in &f.secondary {
            println!(
                "  {:<16} force {} N  torque {} N m  ({})",
                x.name,
                opt(x.force_n, 0),
                opt(x.torque_nm, 2),
                x.basis
            );
        }
    }
    if !f.special.is_empty() {
        println!("\nSpecial devices from test data, {p}.459");
        for d in &f.special {
            println!(
                "  {:<16} force {:.0} N  hinge {} N m  {} (source: {})",
                d.name,
                d.force_n,
                opt(d.hinge_moment_nm, 1),
                d.condition,
                d.source
            );
        }
    }
}

fn fuselage_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("fuselage needs a contract file")
    };
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    let vn = match alder_core::vn::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    // Vertical-tail cases exist for Part 23 only; other bases get the flight cases without them.
    let t = alder_core::tail::compute(&contract, &vn, &w).ok();
    let f = match alder_core::fuselage::compute(&contract, &w, t.as_ref()) {
        Ok(f) => f,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::cabin(&f));
        return 0;
    }
    let errors = print_issues(&f.issues);
    println!(
        "Fuselage loads, limit (ultimate = limit x factor, {}); x from {:.2} to {:.2} m",
        f.ultimate_factor, f.x_nose_m, f.x_tail_m
    );
    println!("\n  case                                         plane     n   max shear N  at x m  max bending N m  at x m  closure F/M %");
    for k in &f.cases {
        println!(
            "  {:<44} {:<8} {:>5.2} {:>12.0} {:>7.2} {:>16.0} {:>7.2}  {:>5.1}/{:<5.1}",
            k.label,
            k.plane,
            k.n,
            k.max_shear_n,
            k.max_shear_x_m,
            k.max_bending_nm,
            k.max_bending_x_m,
            100.0 * k.closure_force,
            100.0 * k.closure_moment
        );
    }
    if let Some(p) = f
        .pressure
        .iter()
        .max_by(|a, b| a.axial_n.partial_cmp(&b.axial_n).unwrap())
    {
        println!(
            "\n  {} pressure ({} x relief): axial {:.0} N, hoop {:.0} N/m at x = {:.2} m",
            f.pressure_clause, f.pressure_factor, p.axial_n, p.hoop_n_per_m, p.x_m
        );
        if let Some(ho) = f.decompression_opening_m2 {
            println!("  25.365(e)(2) sudden-release opening Ho = {ho:.2} m2");
        }
    }
    if !f.crash_items.is_empty() {
        println!("\n  emergency landing (23.561 / 25.561), ultimate inertia loads");
        for it in &f.crash_items {
            println!(
                "  {:<32} {:<12} up {:>8.0} N  forward {:>8.0} N  side {:>8.0} N  down {:>8.0} N  rear {:>8.0} N  {}",
                it.name, it.group, it.up_n, it.forward_n, it.side_n, it.down_n, it.rear_n, it.clause
            );
        }
    }
    print_cabin(&f.cabin);
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::fuselage::to_json(&f)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    if errors > 0 {
        1
    } else {
        0
    }
}

/// The pressure combinations and airplane-level emergency-landing cases of `alder fuselage`.
fn print_cabin(c: &alder_core::cabin::CabinLoads) {
    if !c.combined.is_empty() {
        println!("\n  Flight loads with pressure 0 to relief setting (23.365(a), (b) / 25.365(a), (b)), limit");
        println!("     x m   |shear| N  bending max Nm  bending min Nm  lateral Nm    axial N  hoop max N/m  hoop min N/m");
        for p in &c.combined {
            println!(
                "  {:>6.2}{:>12.0}{:>16.0}{:>16.0}{:>12.0}{:>11.0}{:>14.0}{:>14.0}",
                p.x_m,
                p.shear_n,
                p.bending_max_nm,
                p.bending_min_nm,
                p.lateral_bending_nm,
                p.axial_max_n,
                p.hoop_max_n_per_m,
                p.hoop_min_n_per_m
            );
        }
    }
    if let Some(p) = c
        .landing
        .iter()
        .max_by(|a, b| a.axial_n.total_cmp(&b.axial_n))
    {
        println!(
            "\n  Landing pressure to combine with the ground cases (23.365(c) / 25.365(c)): axial {:.0} N, hoop {:.0} N/m at x = {:.2} m",
            p.axial_n, p.hoop_n_per_m, p.x_m
        );
    }
    for p in &c.partitions {
        println!(
            "  {} {}: {:.0} N at {:.0} Pa ({}), {}",
            p.clause,
            p.name,
            p.force_n,
            p.delta_p_pa,
            if p.given {
                "your venting analysis"
            } else {
                "no venting relief"
            },
            if p.ultimate { "ultimate" } else { "limit" }
        );
    }
    if !c.crash_cases.is_empty() {
        println!("\n  Emergency landing, airplane conditions (23.561(c)-(e)), ultimate");
        for k in &c.crash_cases {
            println!(
                "  {:<14} {:<12} longitudinal {:>9.0} N  normal {:>9.0} N  {}",
                k.clause, k.condition, k.longitudinal_n, k.normal_n, k.label
            );
        }
    }
    if c.stall_speed_factor > 1.0 {
        println!(
            "  23.562(d)(1): the 23.561(b) factors above include x {:.3}",
            c.stall_speed_factor
        );
    }
}

/// `alder truss <contract>`: rear lift truss reversed-flow loads (23.369).
fn truss_cmd(args: &[String]) -> i32 {
    let (contract, json_out) = match contract_and_json("truss", args) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let t = match alder_core::truss::compute(&contract) {
        Ok(t) => t,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::truss(&t));
        return 0;
    }
    print_issues(&t.issues);
    println!("Rear lift truss, reversed airflow (23.369), limit, air load only");
    println!(
        "  W/S {:.2} lb/ft2, V = {:.1} kt ({:.1} m/s), q = {:.0} Pa, CL = -0.8",
        t.wing_loading_lb_ft2, t.v_kt, t.v_eas_ms, t.q_pa
    );
    println!(
        "  total {:.0} N; one wing root: shear {:.0} N, bending {:.0} N m, torsion {:.0} N m",
        t.total_n, t.root_shear_n, t.root_bending_nm, t.root_torsion_nm
    );
    if let Some(s) = &t.strut {
        println!(
            "  strut: rear spar share {:.3}, vertical {:.0} N, axial {:.0} N (tension positive) at {:.1} deg",
            s.rear_spar_share, s.vertical_n, s.axial_n, s.angle_deg
        );
    }
    for a in &t.assumptions {
        println!("  note: {a}");
    }
    write_json(json_out, || alder_core::truss::to_json(&t))
}

/// `alder residual <contract>`: residual-strength load sets (23.571-23.573, 25.571) and 25.302 factors.
fn residual_cmd(args: &[String]) -> i32 {
    let (contract, json_out) = match contract_and_json("residual", args) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let vn = match alder_core::vn::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let t = alder_core::tail::compute(&contract, &vn, &w).ok();
    let r = match alder_core::residual::compute(&contract, &w, t.as_ref()) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    if collect::active() {
        collect::push(alder_report::analyses::residual(&r));
        return 0;
    }
    print_issues(&r.issues);
    println!(
        "Residual-strength load sets (loads only; the strength showing is your analysis or test)"
    );
    let mut last = "";
    for k in &r.rows {
        if k.clause != last {
            println!("\n  {}: {}", k.clause, k.description);
            last = &k.clause;
        }
        println!(
            "    {:<26} x{:<5.3} max {:>12.0}  {:<28} min {:>12.0}  {}",
            k.quantity, k.factor, k.max, k.max_case, k.min, k.min_case
        );
    }
    if !r.pressure.is_empty() {
        println!("\n  Pressure loads");
        for p in &r.pressure {
            println!(
                "    {:<26} x = {:>6.2} m  axial {:>10.0} N  hoop {:>9.0} N/m  {}",
                p.clause, p.x_m, p.axial_n, p.hoop_n_per_m, p.description
            );
        }
    }
    if !r.operative_loads.is_empty() {
        println!("\n  Systems fully operative (25.302(b))");
        for l in &r.operative_loads {
            println!(
                "    {:<28} limit {:>12.0}  x{:.3} ultimate {:>12.0} {}",
                l.name, l.limit, l.factor_of_safety, l.ultimate, l.unit
            );
        }
    }
    if !r.failures.is_empty() {
        println!("\n  System failure conditions (25.302)");
        for f in &r.failures {
            let n = |x: Option<f64>| x.map_or("-".to_string(), |x| format!("{x:.3}"));
            println!(
                "    {:<28} {}FS occurrence {}  Qj {}  FS continuation {}{}",
                f.condition,
                if f.applies {
                    ""
                } else {
                    "not required (extremely improbable); "
                },
                n(f.fs_occurrence),
                f.qj.map_or("-".to_string(), |q| format!("{q:.2e}")),
                n(f.fs_continuation),
                match f.indication_required {
                    Some(true) => "  must be indicated to the flight crew (25.302(d)(2))",
                    Some(false) => "  factor left 1.25 or more: no indication required",
                    None => "",
                }
            );
        }
        for l in &r.failure_loads {
            println!(
                "    {:<28} {:<12} {:<20} limit {:>12.0}  x{:.3} ultimate {:>12.0}  residual {:>12.0} {}",
                l.condition, l.phase, l.name, l.limit, l.factor_of_safety, l.ultimate, l.residual, l.unit
            );
        }
    }
    println!();
    for a in &r.assumptions {
        println!("  note: {a}");
    }
    write_json(json_out, || alder_core::residual::to_json(&r))
}

/// The `<contract> [--json <out>]` arguments, with the contract loaded and validated.
fn contract_and_json(
    name: &str,
    args: &[String],
) -> Result<(alder_core::contract::Contract, Option<String>), i32> {
    let Some(path) = args.first() else {
        usage_error(&format!("{name} needs a contract file"))
    };
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
    }
    let contract = load_contract(path).map_err(|e| {
        error_line!("Error: {e}");
        1
    })?;
    if print_issues(&validate(&contract)) > 0 {
        return Err(1);
    }
    Ok((contract, json_out))
}

/// `alder pitch` and `alder yaw`: with `--mil-class` they run the MIL-A-8861B(AS) cases only, so there is
/// no civil result to add ultimate values to. The command reads the flag itself, after this point.
fn civil_or_mil_cmd(args: &[String], run: fn(&[String]) -> i32) -> i32 {
    if args.iter().any(|a| a == "--mil-class") {
        run(args)
    } else {
        limit_load_cmd(args, run)
    }
}

/// Runs a command that reports limit loads of a civil regulation, states the factor of safety of
/// x.303 and lists the ultimate values of those loads; `--json` carries both.
fn limit_load_cmd(args: &[String], run: fn(&[String]) -> i32) -> i32 {
    use alder_core::contract::CertBasis;
    let civil = args
        .first()
        // the MIL commands of `pitch`, `roll` and `yaw` take no `--json` and no civil factor
        .filter(|_| MIL_CLASS.get().is_none() && !args.iter().any(|a| a == "--mil-class"))
        .and_then(|p| load_contract(p).ok())
        .and_then(|c| match c.aircraft.cert_basis {
            CertBasis::Far23 => Some((c, "Part 23", "23.303")),
            CertBasis::Cs23 => Some((c, "CS-23", "CS 23.303")),
            CertBasis::Far25 => Some((c, "Part 25", "25.303")),
            CertBasis::Cs25 => Some((c, "CS-25", "CS 25.303")),
            _ => None,
        });
    let Some((contract, basis, rule)) = civil else {
        return run(args);
    };
    let out = args
        .iter()
        .position(|a| a == "--json")
        .and_then(|i| args.get(i + 1))
        .cloned();
    // Without --json the command's result is still needed for the ultimate values.
    let code = match &out {
        Some(_) => run(args),
        None => {
            let mut with_json = args.to_vec();
            with_json.extend(["--json".to_string(), CAPTURE.to_string()]);
            run(&with_json)
        }
    };
    let captured = CAPTURED.with(|c| c.borrow_mut().take());
    if code != 0 {
        return code;
    }
    let factor = alder_core::contract::factor_of_safety(&contract);
    let result = captured
        .or_else(|| out.as_ref().and_then(|o| std::fs::read_to_string(o).ok()))
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let rows = result.as_ref().map(ultimate::extremes).unwrap_or_default();
    ultimate::print(&rows, factor, rule);
    println!("\nFactor of safety ({rule}, {basis}): ultimate = limit x {factor} for the limit loads above; values marked ultimate already include their factor.");
    let (Some(out), Some(mut v)) = (out, result) else {
        return code;
    };
    if let Some(map) = v.as_object_mut() {
        map.insert(
            "factor_of_safety".to_string(),
            serde_json::json!({"factor": factor, "clause": cited(rule.to_string()),
                "applies_to": "limit loads; values named ultimate already include their factor"}),
        );
        map.insert(
            "ultimate_loads".to_string(),
            ultimate::to_json(&rows, factor),
        );
    }
    if let Ok(text) = serde_json::to_string_pretty(&v) {
        if let Err(e) = save(&out, text) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
    }
    code
}

/// The `--json` path that keeps a command's result in memory.
const CAPTURE: &str = "\0ultimate";

thread_local! {
    static CAPTURED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// `std::fs::write`, except to [`CAPTURE`].
fn save(out: &str, text: impl AsRef<str>) -> std::io::Result<()> {
    if out == CAPTURE {
        CAPTURED.with(|c| *c.borrow_mut() = Some(text.as_ref().to_string()));
        return Ok(());
    }
    std::fs::write(out, text.as_ref())
}

/// Says which file a command wrote.
fn wrote(out: &str) {
    if out != CAPTURE {
        println!("wrote {out}");
    }
}

fn write_json(out: Option<String>, json: impl Fn() -> String) -> i32 {
    if let Some(out) = out {
        if let Err(e) = save(&out, json()) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    0
}

/// `alder box <contract>`: preliminary wing box section stresses and margins of safety.
fn box_cmd(args: &[String]) -> i32 {
    let (args, user_limits) = extract_limits(args);
    let args = &args[..];
    let Some(path) = args.first() else {
        usage_error("box needs a contract file")
    };
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    refuse_unused_limits(&contract, &user_limits);
    let mut contract = contract;
    print_issues(&alder_plugin::runtime::apply_factors(
        &mut contract,
        std::path::Path::new(path),
    ));
    let vn = match compute_vn(&contract, &user_limits, path) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    // The wing box, unless the contract only has tail boxes.
    let wing = if contract.wing_box.is_some()
        || (contract.tail_boxes.is_empty() && contract.fuselage_box.is_none())
    {
        match alder_core::wingbox::compute(&contract, &w) {
            Ok(r) => Some(r),
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        }
    } else {
        None
    };
    let mut errors = print_issues(&vn.issues) + print_issues(&w.issues);
    let mut tails = Vec::new();
    let mut tail_cases = 0;
    let tail = if contract.tail_boxes.is_empty() && contract.fuselage_box.is_none() {
        None
    } else {
        match alder_core::tail::compute(&contract, &vn, &w) {
            Ok(t) => Some(t),
            // The fuselage can be loaded without tail cases (no lateral cases then).
            Err(issues) => {
                print_issues(&issues);
                if !contract.tail_boxes.is_empty() {
                    return 1;
                }
                None
            }
        }
    };
    if let (Some(t), false) = (&tail, contract.tail_boxes.is_empty()) {
        tail_cases = t.cases.len();
        tails = match alder_core::tailbox::compute_all(&contract, t, w.ultimate_factor) {
            Ok(r) => r,
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        };
    }
    let mut fus_box = None;
    if let Some(b) = &contract.fuselage_box {
        fus_box = match alder_core::fuselage::compute(&contract, &w, tail.as_ref())
            .and_then(|f| alder_core::fusebox::compute(&contract, b, &f))
        {
            Ok(r) => Some(r),
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        };
    }
    if let Some(r) = &wing {
        errors += print_issues(&r.issues);
        println!(
            "Wing box margins of safety, {} ({} critical cases; ultimate = {} x limit)",
            r.surface,
            w.cases.len(),
            r.ultimate_factor
        );
        print_box(r, TWO_SPAR, false);
    }
    for r in &tails {
        errors += print_issues(&r.issues);
        println!(
            "\nTail box margins of safety, {} (from {tail_cases} tail load cases; ultimate = {} x limit)",
            r.surface, r.ultimate_factor
        );
        print_box(r, TWO_SPAR, false);
    }
    if let Some(r) = &fus_box {
        errors += print_issues(&r.issues);
        println!(
            "\nFuselage margins of safety (ultimate = {} x limit)",
            r.ultimate_factor
        );
        print_box(r, "stiffened shell", true);
    }
    if let Some(out) = json_out {
        if let Err(e) = std::fs::write(
            &out,
            alder_core::wingbox::to_json_all(wing.as_ref(), &tails, fus_box.as_ref()),
        ) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        println!("\nWrote {out}");
    }
    i32::from(errors > 0)
}

const TWO_SPAR: &str = "two-spar box";

fn print_box(r: &alder_core::wingbox::BoxResult, model: &str, fuselage: bool) {
    println!("PRELIMINARY SIZING: idealised {model}, textbook methods, user allowables. Not a stress substantiation.");
    let at = |s: &alder_core::wingbox::SectionMargins| {
        if fuselage {
            format!("x = {:.2} m", s.y_m)
        } else {
            format!("eta {:.2} (y {:.2} m)", s.eta, s.y_m)
        }
    };
    for s in &r.sections {
        println!(
            "\nSection {}: lowest margin {}",
            at(s),
            fmt_ms(s.min_margin)
        );
        println!(
            "  {:<15} {:<32} {:>9} {:>10} {:>10}  governing case",
            "element", "check", "MS", "applied", "allowable"
        );
        for k in &s.checks {
            println!(
                "  {:<15} {:<32} {:>9} {:>8.1} MPa {:>6.1} MPa  {}",
                k.element,
                k.check,
                fmt_ms(k.margin),
                k.applied_pa / 1e6,
                k.allowable_pa / 1e6,
                k.case
            );
        }
    }
    if let Some((s, k)) = r.critical_check() {
        println!(
            "\nCritical: {} {} at {}, MS {} ({})",
            k.element,
            k.check,
            at(s),
            fmt_ms(k.margin),
            k.case
        );
    }
    println!("\nAssumptions:");
    for a in &r.assumptions {
        println!("  - {a}");
    }
}

fn fmt_ms(x: f64) -> String {
    if x.is_finite() {
        format!("{x:+.2}")
    } else {
        "-".to_string()
    }
}

fn loads_cmd(args: &[String]) -> i32 {
    let (args, user_limits) = extract_limits(args);
    let args = &args[..];
    let Some(path) = args.first() else {
        usage_error("loads needs a contract file")
    };
    let mut svg_dir = None;
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--svg" => {
                svg_dir = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--svg needs a directory"))
                        .clone(),
                )
            }
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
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
    refuse_unused_limits(&contract, &user_limits);
    let mut contract = contract;
    print_issues(&alder_plugin::runtime::apply_factors(
        &mut contract,
        std::path::Path::new(path),
    ));
    let vn = match compute_vn(&contract, &user_limits, path) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let errors = print_issues(&vn.issues) + print_issues(&w.issues);
    println!(
        "Wing root loads, {} ({} critical cases, limit loads; ultimate = {} x limit{})",
        w.surface,
        w.cases.len(),
        w.ultimate_factor,
        if vn.part == "user" {
            String::new()
        } else {
            format!(", {}.303", vn.part)
        }
    );
    println!("section cm_ac {:.3} ({})", w.cm_ac, w.cm_ac_basis);
    println!(
        "\n  case                              V m/s      n   shear kN  bending kNm  torsion kNm"
    );
    // The left wing has its own row where the point masses make its loads differ.
    for c in &w.cases {
        for (label, stations) in c.sides() {
            let root = &stations[0];
            println!(
                "  {:<32} {:>6.1} {:>6.2} {:>9.2} {:>12.2} {:>12.2}",
                label,
                c.v_eas_ms,
                c.n,
                root.shear_n / 1e3,
                root.bending_nm / 1e3,
                root.torsion_nm / 1e3
            );
        }
    }
    println!("\nCritical root loads (limit):");
    for e in &w.extremes {
        println!("  {:<30} {:>12.1}  {}", e.quantity, e.value, e.case);
    }
    // The critical bending case and side: the left wing governs it when the point masses say so.
    let (top_label, top_stations, top_components, top_side) = w
        .cases
        .iter()
        .flat_map(|c| {
            let asymmetric = c.stations_left != c.stations;
            c.sides().zip(c.side_components()).enumerate().map(
                move |(i, ((_, stations), components))| {
                    let side = match (asymmetric, i) {
                        (false, _) => "",
                        (true, 0) => ", right wing",
                        (true, _) => ", left wing",
                    };
                    (c.label.as_str(), stations, components, side)
                },
            )
        })
        .max_by(|a, b| a.1[0].bending_nm.total_cmp(&b.1[0].bending_nm))
        .expect("at least one case");
    println!(
        "\nComponent breakdown at the root for the critical bending case [{top_label}]{top_side}:"
    );
    for k in top_components {
        println!(
            "  {:<34} shear {:>9.1} N  bending {:>10.1} N m  torsion {:>9.1} N m",
            k.name, k.root.shear_n, k.root.bending_nm, k.root.torsion_nm
        );
    }
    if let Some(dir) = svg_dir {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            error_line!("Error: cannot create '{dir}': {e}. Choose a writable directory.");
            return 1;
        }
        let line_label = format!("{top_label}{top_side}");
        let sub = format!(
            "{}: envelope of {} critical limit cases; line = {line_label}",
            contract.aircraft.name,
            w.cases.len(),
        );
        type Pick = fn(&alder_core::wing::Resultant) -> f64;
        let plots: [(&str, &str, Pick, f64); 3] = [
            (
                "wing-shear",
                "Wing shear force (kN, limit)",
                |r| r.shear_n,
                1e3,
            ),
            (
                "wing-bending",
                "Wing bending moment (kN m, limit)",
                |r| r.bending_nm,
                1e3,
            ),
            (
                "wing-torsion",
                "Wing torsion about the elastic axis (kN m, limit)",
                |r| r.torsion_nm,
                1e3,
            ),
        ];
        for (name, label, f, k) in plots {
            let lo: Vec<f64> = w.envelope_min.iter().map(|r| f(r) / k).collect();
            let hi: Vec<f64> = w.envelope_max.iter().map(|r| f(r) / k).collect();
            let line: Vec<f64> = top_stations.iter().map(|r| f(r) / k).collect();
            let svg = alder_core::plot::span_loads_svg(
                label,
                &sub,
                label,
                &w.y_m,
                &lo,
                &hi,
                &[(line_label.as_str(), line)],
            );
            let file = format!("{dir}/{name}.svg");
            if let Err(e) = std::fs::write(&file, svg) {
                error_line!("Error: cannot write '{file}': {e}.");
                return 1;
            }
            println!("wrote {file}");
        }
    }
    if let Some(out) = json_out {
        if let Err(e) = save(&out, alder_core::wing::to_json(&w)) {
            error_line!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        wrote(&out);
    }
    i32::from(errors > 0)
}

/// The `alder` program: dispatch on the process arguments.
pub fn run_cli() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = flags::check(&args) {
        usage_error(&e)
    }
    if let Some((command, rest)) = args.split_first() {
        if let Err(e) = flags::repeated(command, rest) {
            usage_error(&e)
        }
    }
    match args.first().map(String::as_str) {
        Some("--version") | Some("-V") => {
            no_more(&args, 1);
            println!("alder v{}", alder_core::VERSION)
        }
        Some("--check-update") => {
            no_more(&args, 2);
            // Reads the GitHub latest-release JSON from stdin; the network fetch belongs to the shell.
            // Usage: curl -s <LATEST_RELEASE_URL> | alder --check-update <target>
            let target = args
                .get(1)
                .map(String::as_str)
                .unwrap_or(env!("ALDER_TARGET"));
            let mut body = String::new();
            if std::io::Read::read_to_string(&mut std::io::stdin(), &mut body).is_err() {
                error_line!("Error: could not read release JSON from stdin.");
                std::process::exit(1);
            }
            match alder_core::update::check(alder_core::VERSION, &body, target) {
                Ok(Some(u)) => println!(
                    "Update available: v{}\n{}\n{}",
                    fmt(&u.version),
                    u.page_url,
                    u.notes
                ),
                Ok(None) => println!("alder v{} is up to date", alder_core::VERSION),
                Err(e) => {
                    error_line!("Error: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("schema") => {
            no_more(&args, 1);
            println!("{}", alder_core::contract::Contract::json_schema_string())
        }
        Some("new") => std::process::exit(new_cmd(&args[1..])),
        // Double-clicked on Windows: usage would flash in a window that closes at once.
        None if cfg!(feature = "server") && alder_console::own_console() => {
            eprintln!("Opening ALDER in your browser. Close this window to stop it.");
            std::process::exit(ui_cmd(&["--open".to_string()]))
        }
        None | Some("--help") | Some("-h") => println!("alder v{}\n\n{USAGE}", alder_core::VERSION),
        Some("flaps") => std::process::exit(limit_load_cmd(&args[1..], flaps_cmd)),
        Some("highlift") => std::process::exit(limit_load_cmd(&args[1..], highlift_cmd)),
        Some("fuel") => std::process::exit(limit_load_cmd(&args[1..], fuel_cmd)),
        Some("gust") => std::process::exit(limit_load_cmd(&args[1..], gust_cmd)),
        Some("turbulence") => std::process::exit(limit_load_cmd(&args[1..], turbulence_cmd)),
        Some("roll") => std::process::exit(limit_load_cmd(&args[1..], roll_cmd)),
        Some("engine") => std::process::exit(limit_load_cmd(&args[1..], engine_cmd)),
        Some("ground") => std::process::exit(limit_load_cmd(&args[1..], ground_cmd)),
        Some("water") => std::process::exit(limit_load_cmd(&args[1..], water_cmd)),
        Some("pitch") => std::process::exit(civil_or_mil_cmd(&args[1..], pitch_cmd)),
        Some("oei") => std::process::exit(oei_cmd(&args[1..])),
        Some("spin") => std::process::exit(spin_cmd(&args[1..])),
        Some("yaw") => std::process::exit(civil_or_mil_cmd(&args[1..], yaw_cmd)),
        Some("mil-check") => std::process::exit(mil_check_cmd(&args[1..])),
        Some("mil-crack") => std::process::exit(mil_crack::run(&args[1..])),
        Some("mil-translate") => std::process::exit(mil_translate::run(&args[1..])),
        Some("mil-misc") => std::process::exit(mil8865::run(&args[1..])),
        Some("mil-general") => std::process::exit(mil8860::run(&args[1..])),
        Some("mil-test") => std::process::exit(mil_test::run(&args[1..])),
        Some("mil-field") => std::process::exit(mil_field_cmd(&args[1..])),
        Some("mil-supplement") => std::process::exit(mil_supplement_cmd(&args[1..])),
        Some("mil-gear") => std::process::exit(mil_gear_cmd(&args[1..])),
        Some("mil-deck") => std::process::exit(mil8863::deck(&args[1..])),
        Some("mil-ski") => std::process::exit(mil8863::ski(&args[1..])),
        Some("mil-barricade") => std::process::exit(mil8863::barricade(&args[1..])),
        Some("mil-drop") => std::process::exit(mil8863::drop_test(&args[1..])),
        Some("mil-retract") => std::process::exit(mil8863::retract(&args[1..])),
        Some("mil-hook") => std::process::exit(mil8863::hook(&args[1..])),
        Some("mil-bumper") => std::process::exit(mil8863::bumper(&args[1..])),
        Some("mil-spectrum") => std::process::exit(mil_spectrum_cmd(&args[1..])),
        Some("mil-flutter") => std::process::exit(mil_flutter_cmd(&args[1..])),
        Some("mil-balance") => std::process::exit(mil_balance_cmd(&args[1..])),
        Some("mil-exposure") => std::process::exit(mil8870::exposure_cmd(&args[1..])),
        Some("mil-sonic") => std::process::exit(mil8870::sonic_cmd(&args[1..])),
        Some("mil-divergence") => std::process::exit(mil8870::divergence_cmd(&args[1..])),
        Some("mil-stores") => std::process::exit(mil8870::stores_cmd(&args[1..])),
        Some("jssg") => std::process::exit(jssg_cmd(&args[1..])),
        Some("mil-ground") => std::process::exit(mil_ground_cmd(&args[1..])),
        Some("mil-hoist") => std::process::exit(mil_hoist::run(&args[1..])),
        Some("mil-gust") => std::process::exit(mil_gust::run(&args[1..])),
        Some("mil-cg") => std::process::exit(mil_cg::run(&args[1..])),
        Some("mil-flight") => std::process::exit(mil_flight::run(&args[1..])),
        Some("mil-landing") => std::process::exit(mil_landing_cmd(&args[1..])),
        Some("mil-multivariate") => std::process::exit(mil_multivariate::run(&args[1..])),
        Some("tail") => std::process::exit(limit_load_cmd(&args[1..], tail_cmd)),
        Some("appendix-a") => std::process::exit(limit_load_cmd(&args[1..], appendix_a_cmd)),
        Some("special") => std::process::exit(limit_load_cmd(&args[1..], special_cmd)),
        Some("controls") => std::process::exit(limit_load_cmd(&args[1..], controls_cmd)),
        Some("fuselage") => std::process::exit(limit_load_cmd(&args[1..], fuselage_cmd)),
        Some("residual") => std::process::exit(residual_cmd(&args[1..])),
        Some("truss") => std::process::exit(limit_load_cmd(&args[1..], truss_cmd)),
        Some("loads") => std::process::exit(limit_load_cmd(&args[1..], loads_cmd)),
        Some("wb") => std::process::exit(wb::run(&args[1..])),
        Some("box") => std::process::exit(box_cmd(&args[1..])),
        Some("vn") => std::process::exit(vn_cmd(&args[1..])),
        Some("validate") => std::process::exit(validate_cmd(&args[1..])),
        Some("plugin") => std::process::exit(plugin_cmd(&args[1..])),
        Some("ui") => std::process::exit(ui_cmd(&args[1..])),
        Some("import") => std::process::exit(import_cmd(&args[1..])),
        Some("report") => std::process::exit(report_cmd(&args[1..])),
        Some("fea") => std::process::exit(fea_cmd(&args[1..])),
        Some(other) => usage_error(&format!("unknown argument '{other}'")),
    }
}

/// `alder ui [contract.toml] [--port N] [--open]`: the local web interface (plugin manager).
#[cfg(not(feature = "server"))]
fn ui_cmd(_: &[String]) -> i32 {
    error_line!("Error: this build has no local server.");
    1
}

#[cfg(feature = "server")]
fn ui_cmd(args: &[String]) -> i32 {
    let mut contract: Option<std::path::PathBuf> = None;
    let mut port = 0u16;
    let mut open = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                i += 1;
                port = args
                    .get(i)
                    .and_then(|p| p.parse().ok())
                    .unwrap_or_else(|| usage_error("--port needs a number from 0 to 65535"));
            }
            "--open" => open = true,
            x if x.starts_with("--") => usage_error(&format!("unknown argument '{x}'")),
            x if contract.is_none() => contract = Some(x.into()),
            x => usage_error(&format!("unexpected argument '{x}'")),
        }
        i += 1;
    }
    if let Some(c) = &contract {
        if !c.is_file() {
            error_line!(
                "Error: cannot read '{}'. Check the path to the contract file.",
                c.display()
            );
            return 1;
        }
    }
    // After an update from 0.1.0 on Windows a clean copy has to take over (see `hand_over`).
    if alder_ui::server::hand_over(contract.as_deref(), port) {
        return 0;
    }
    let (mut app, server) =
        match alder_ui::server::App::bind(alder_ui::service::Ctx::from_env(contract), port) {
            Ok(x) => x,
            Err(e) => {
                error_line!("Error: {e}");
                return 1;
            }
        };
    app.engine = Some(collect::engine);
    let url = format!("http://127.0.0.1:{}/", app.port);
    println!("{url}");
    eprintln!("ALDER interface running at {url} (press Ctrl+C to stop).");
    if open {
        let r = if cfg!(target_os = "windows") {
            std::process::Command::new("cmd")
                .args(["/c", "start", "", &url])
                .status()
        } else if cfg!(target_os = "macos") {
            std::process::Command::new("open").arg(&url).status()
        } else {
            std::process::Command::new("xdg-open").arg(&url).status()
        };
        if r.is_err() {
            eprintln!("Could not open a browser. Open {url} yourself.");
        }
    }
    app.restart_after_update
        .store(true, std::sync::atomic::Ordering::Relaxed);
    app.serve(server);
    0
}

/// `alder plugin new|validate|test|pack|install`.
fn plugin_cmd(args: &[String]) -> i32 {
    use alder_plugin::{load_dir, scaffold::scaffold, validate, Severity};
    match args.first().map(String::as_str) {
        Some("new") => {
            let Some(id) = args.get(1) else {
                usage_error("plugin new needs an id such as com.mycompany.str-001")
            };
            let dir = match args.get(2).map(String::as_str) {
                Some("--dir") => args
                    .get(3)
                    .unwrap_or_else(|| usage_error("--dir needs a folder"))
                    .clone(),
                Some(x) => usage_error(&format!("unknown argument '{x}'")),
                None => id.clone(),
            };
            no_more(args, 4);
            match scaffold(std::path::Path::new(&dir), id) {
                Ok(()) => {
                    eprintln!("Created plugin folder '{dir}'. Run 'alder plugin validate {dir}'.");
                    0
                }
                Err(e) => {
                    error_line!("Error: {e}");
                    1
                }
            }
        }
        Some("validate") => {
            let Some(dir) = args.get(1) else {
                usage_error("plugin validate needs a plugin folder")
            };
            no_more(args, 2);
            let pl = load_dir(std::path::Path::new(dir));
            let issues = validate(&pl);
            let mut errors = 0;
            for i in &issues {
                let tag = if i.severity == Severity::Error {
                    errors += 1;
                    "error"
                } else {
                    "warning"
                };
                eprintln!("{tag}: {}: {}. {}", i.path, i.message, i.action);
            }
            if errors > 0 {
                eprintln!(
                    "Plugin has {errors} error(s). Fix them and run 'alder plugin validate' again."
                );
                return 1;
            }
            if let Some(m) = &pl.manifest {
                println!("{} {} sha256 {}", m.plugin.id, m.plugin.version, pl.sha256);
                match alder_plugin::sign::load_store() {
                    Ok(store) => {
                        eprintln!("Trust: {}", alder_plugin::sign::trust(&pl, &store).label())
                    }
                    Err(e) => eprintln!("warning: {e}"),
                }
            }
            0
        }
        Some("keygen") => {
            let Some(name) = args.get(1) else {
                usage_error("plugin keygen needs a name for the key files")
            };
            no_more(args, 2);
            let (sk, pk) = alder_plugin::sign::keygen();
            let (kf, pf) = (format!("{name}.key"), format!("{name}.pub"));
            if std::path::Path::new(&kf).exists() || std::path::Path::new(&pf).exists() {
                error_line!("Error: '{kf}' or '{pf}' already exists. Choose another name.");
                return 1;
            }
            let write = |f: &str, t: &str| std::fs::write(f, format!("{t}\n"));
            if let Err(e) = write(&kf, &sk).and_then(|_| write(&pf, &pk)) {
                error_line!("Error: cannot write the key files: {e}. Choose a writable folder.");
                return 1;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&kf, std::fs::Permissions::from_mode(0o600));
            }
            eprintln!("Wrote {kf} (SECRET: keep it private, never share or commit it) and {pf} (public: give it to colleagues).");
            eprintln!("Colleagues trust your plugins by adding to ~/.alder/trusted_keys.toml:\n[[key]]\nname = \"{name}\"\npublic_key = \"{pk}\"");
            0
        }
        Some("test") => {
            let Some(dir) = args.get(1) else {
                usage_error("plugin test needs a plugin folder")
            };
            no_more(args, 2);
            let pl = load_dir(std::path::Path::new(dir));
            if let Some((p, m, a)) = pl.read_errors.first() {
                error_line!("Error: {p}: {m}. {a}");
                return 1;
            }
            let results = alder_plugin::validate::test_results(&pl);
            if results.is_empty() {
                error_line!(
                    "Error: the plugin has no golden tests. Add [[test]] entries in tests/."
                );
                return 1;
            }
            let mut failed = 0;
            for r in &results {
                let ok = r.passed();
                failed += usize::from(!ok);
                let got = match &r.got {
                    Ok(true) => "pass".to_string(),
                    Ok(false) => "fail".to_string(),
                    Err(e) => format!("error: {e}"),
                };
                println!(
                    "{} check {} expects {}, got {got}",
                    if ok { "ok  " } else { "FAIL" },
                    r.check,
                    r.expect
                );
            }
            println!(
                "{} of {} golden tests passed",
                results.len() - failed,
                results.len()
            );
            i32::from(failed > 0)
        }
        Some("pack") => {
            let Some(dir) = args.get(1) else {
                usage_error("plugin pack needs a plugin folder")
            };
            let (mut out, mut key, mut signer) = (".".to_string(), None, None);
            let mut k = 2;
            while k < args.len() {
                let v = args
                    .get(k + 1)
                    .unwrap_or_else(|| usage_error(&format!("{} needs a value", args[k])))
                    .clone();
                match args[k].as_str() {
                    "--out" => out = v,
                    "--key" => key = Some(v),
                    "--signer" => signer = Some(v),
                    x => usage_error(&format!("unknown argument '{x}'")),
                }
                k += 2;
            }
            let secret = match &key {
                Some(f) => match std::fs::read_to_string(f) {
                    Ok(t) => Some(t),
                    Err(e) => {
                        error_line!("Error: cannot read key '{f}': {e}. Create one with 'alder plugin keygen'.");
                        return 1;
                    }
                },
                None => None,
            };
            if secret.is_some() != signer.is_some() {
                usage_error("signing needs both --key <secret key file> and --signer <your name>")
            }
            let signing = secret.as_deref().zip(signer.as_deref());
            match alder_plugin::package::pack(
                std::path::Path::new(dir),
                std::path::Path::new(&out),
                signing,
            ) {
                Ok((file, info)) => {
                    println!("{}", file.display());
                    eprintln!(
                        "Packed {} {} ({} files). Content sha256 {} (pin it as 'sha256' in [[plugins]]).",
                        info.id,
                        info.version,
                        info.files.len(),
                        info.sha256
                    );
                    0
                }
                Err(e) => {
                    error_line!("Error: {e}");
                    1
                }
            }
        }
        Some("install") => {
            let Some(file) = args.get(1) else {
                usage_error("plugin install needs a .alderplugin file")
            };
            if args.get(2).is_some_and(|a| a == "--to") {
                no_more(args, 4);
            }
            let to = match args.get(2).map(String::as_str) {
                Some("--to") => args
                    .get(3)
                    .unwrap_or_else(|| usage_error("--to needs a folder"))
                    .clone(),
                Some(x) => usage_error(&format!("unknown argument '{x}'")),
                None => {
                    match std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
                        Some(h) => std::path::Path::new(&h)
                            .join(".alder")
                            .join("plugins")
                            .display()
                            .to_string(),
                        None => usage_error("cannot find your home folder; pass --to <folder>"),
                    }
                }
            };
            match alder_plugin::package::install(
                std::path::Path::new(file),
                std::path::Path::new(&to),
            ) {
                Ok((dest, info)) => {
                    println!("{}", dest.display());
                    eprintln!(
                        "Installed {} {} (content sha256 {}).",
                        info.id, info.version, info.sha256
                    );
                    0
                }
                Err(e) => {
                    error_line!("Error: {e}");
                    1
                }
            }
        }
        Some(cmd @ ("approve" | "revoke")) => {
            let Some(dir) = args.get(1) else {
                usage_error(&format!("plugin {cmd} needs a plugin folder"))
            };
            if let Some(x) = args[2..]
                .iter()
                .find(|a| !(cmd == "approve" && *a == "--yes"))
            {
                usage_error(&format!("unknown argument '{x}'"));
            }
            let pl = load_dir(std::path::Path::new(dir));
            if let Some((p, m, a)) = pl.read_errors.first() {
                error_line!("Error: {p}: {m}. {a}");
                return 1;
            }
            let Some(m) = pl.manifest.as_ref().map(|m| m.plugin.clone()) else {
                error_line!("Error: no manifest. Point at the plugin folder.");
                return 1;
            };
            let mut store = alder_plugin::approve::Approvals::load();
            if cmd == "revoke" {
                return match store.revoke(&m.id, &m.version) {
                    Ok(()) => {
                        eprintln!("Withdrew approval of {} {}.", m.id, m.version);
                        0
                    }
                    Err(e) => {
                        error_line!("Error: {e}");
                        1
                    }
                };
            }
            if pl.compute.is_empty() {
                eprintln!(
                    "{} {} has no compute modules, so nothing needs approval.",
                    m.id, m.version
                );
                return 0;
            }
            let errs: Vec<_> = alder_plugin::validate(&pl)
                .into_iter()
                .filter(|i| i.severity == alder_plugin::Severity::Error)
                .collect();
            if let Some(i) = errs.first() {
                error_line!("Error: {}: {}. {}", i.path, i.message, i.action);
                return 1;
            }
            eprintln!(
                "{} {} (content {}) wants to run sandboxed WebAssembly:",
                m.id, m.version, pl.sha256
            );
            for (d, w) in &pl.compute {
                eprintln!(
                    "  {}: {} ({} bytes), source {}, reads {}, answers {}; limits {} fuel, {} KiB memory; no file, network or clock access",
                    d.id,
                    d.module,
                    w.len(),
                    d.source.as_deref().unwrap_or("not provided"),
                    d.inputs.join(", "),
                    d.outputs.iter().map(|o| o.id.as_str()).collect::<Vec<_>>().join(", "),
                    alder_plugin::compute::fuel_of(d),
                    alder_plugin::compute::memory_kib_of(d)
                );
            }
            if !args.iter().any(|a| a == "--yes") {
                eprintln!("Review the module source, then run again with --yes to approve this exact version and content.");
                return 2;
            }
            match store.approve(&m.id, &m.version, &pl.sha256) {
                Ok(()) => {
                    eprintln!(
                        "Approved {} {}. Any change to the plugin needs a new approval.",
                        m.id, m.version
                    );
                    0
                }
                Err(e) => {
                    error_line!("Error: {e}");
                    1
                }
            }
        }
        Some(x) => usage_error(&format!("unknown plugin command '{x}'")),
        None => usage_error(
            "plugin needs a command: new, validate, test, approve, revoke, pack, install or keygen",
        ),
    }
}

/// `alder fea`: nodal loads for finite-element solvers, one load set per critical case.
fn fea_cmd(args: &[String]) -> i32 {
    let (args, user_limits, _) = output_limits(args);
    let args = &args[..];
    let Some(path) = args.first() else {
        usage_error("fea needs a contract file")
    };
    let mut out = None;
    let mut formats = "all".to_string();
    let mut opts = alder_fea::Options::default();
    let mut check = false;
    let mut segments_given = false;
    let mut part = "wing".to_string();
    let mut i = 1;
    while i < args.len() {
        let val = |i: usize| -> &String {
            args.get(i + 1)
                .unwrap_or_else(|| usage_error(&format!("{} needs a value", args[i])))
        };
        match args[i].as_str() {
            "--out" => out = Some(val(i).clone()),
            "--part" => {
                part = val(i).clone();
                if !["wing", "fuselage", "htail"].contains(&part.as_str()) {
                    usage_error("--part is wing, fuselage or htail")
                }
            }
            "--format" => formats = val(i).clone(),
            "--level" => {
                opts.level = alder_fea::Level::parse(val(i))
                    .unwrap_or_else(|| usage_error("--level is limit or ultimate"))
            }
            "--segments" => {
                segments_given = true;
                opts.segments = val(i)
                    .parse()
                    .unwrap_or_else(|_| usage_error("--segments needs a whole number"))
            }
            "--first-node-id" => {
                opts.first_node_id = val(i)
                    .parse()
                    .unwrap_or_else(|_| usage_error("--first-node-id needs a whole number"))
            }
            "--first-set-id" => {
                opts.first_set_id = val(i)
                    .parse()
                    .unwrap_or_else(|_| usage_error("--first-set-id needs a whole number"))
            }
            "--check-model" => {
                check = true;
                i += 1;
                continue;
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
    }
    let Some(out) = out else {
        usage_error("fea needs --out <dir>")
    };
    let fmts: Vec<alder_fea::Format> = if formats == "all" {
        alder_fea::Format::ALL.to_vec()
    } else {
        formats
            .split(',')
            .map(|f| {
                alder_fea::Format::parse(f.trim())
                    .unwrap_or_else(|| usage_error(&format!("unknown FEA format '{f}'")))
            })
            .collect()
    };
    if segments_given && part == "fuselage" {
        usage_error(
            "--segments does not apply to --part fuselage: its nodes are the load stations",
        );
    }
    if check && fmts.iter().all(|f| *f == alder_fea::Format::Csv) {
        usage_error("--check-model does not apply to --format csv: a table has no model to solve");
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
    refuse_unused_limits(&contract, &user_limits);
    // A plugin's ultimate factor, as `alder loads` and `alder report` take it.
    let mut contract = contract;
    print_issues_to_stderr(&alder_plugin::runtime::apply_factors(
        &mut contract,
        std::path::Path::new(path),
    ));
    let vn = match compute_vn(&contract, &user_limits, path) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let w = match alder_core::wing::compute(&contract, &vn) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let model = if part == "htail" {
        match alder_core::tail::compute(&contract, &vn, &w) {
            Ok(t) => alder_fea::from_tail(&contract, &t, w.ultimate_factor, &opts),
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        }
    } else if part == "fuselage" {
        let t = alder_core::tail::compute(&contract, &vn, &w).ok();
        match alder_core::fuselage::compute(&contract, &w, t.as_ref()) {
            Ok(f) => alder_fea::from_fuselage(&f, &opts),
            Err(issues) => {
                print_issues(&issues);
                return 1;
            }
        }
    } else {
        alder_fea::from_wing(&w, &opts)
    };
    let model = match model {
        Ok(m) => m,
        Err(e) => {
            error_line!("Error: {e}");
            return 1;
        }
    };
    match alder_fea::write_files(&model, &fmts, std::path::Path::new(&out), check) {
        Ok(files) => {
            for f in files {
                println!("{}\t{}\t{}", f.format.id(), f.path.display(), f.sha256);
            }
            0
        }
        Err(e) => {
            error_line!("Error: {e}");
            1
        }
    }
}

/// Write the FEA files next to the report and describe them for the report and the manifest.
fn write_fea_for_report(
    w: &alder_core::wing::WingLoads,
    formats: &str,
    level: alder_fea::Level,
    out: &str,
) -> Result<
    (
        Vec<alder_report::FeaExport>,
        Vec<alder_core::manifest::ResultRecord>,
    ),
    String,
> {
    let fmts: Vec<alder_fea::Format> = if formats == "all" {
        alder_fea::Format::ALL.to_vec()
    } else {
        formats
            .split(',')
            .map(|f| {
                alder_fea::Format::parse(f.trim()).ok_or_else(|| {
                    format!(
                        "unknown FEA format '{f}'. Use nastran, calculix, abaqus, ansys or all."
                    )
                })
            })
            .collect::<Result<_, _>>()?
    };
    let model = alder_fea::from_wing(
        w,
        &alder_fea::Options {
            level,
            ..Default::default()
        },
    )?;
    let files = alder_fea::write_files(&model, &fmts, std::path::Path::new(out), false)?;
    let mut exports = Vec::new();
    let mut recs = Vec::new();
    for f in files {
        let name = f
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let verification = match f.format {
            alder_fea::Format::CalculixInp => "statically equivalent to the wing loads (tested); the --check-model deck was run in CalculiX 2.21 (tip deflection within 1 % of the closed form) and Code_Aster 18.1.8 (linear); this file itself was not run",
            alder_fea::Format::NastranBdf => "statically equivalent to the wing loads (tested); the --check-model deck was run in MYSTRAN 18.0.0 and its root reactions matched alder loads; not run in MSC or NX Nastran",
            alder_fea::Format::Csv => "the nodal loads of the wing loads model as a table (tested to round-trip and to sum to the wing root loads); no solver reads it",
            alder_fea::Format::OptiStructFem => "statically equivalent to the wing loads (tested); the same Nastran cards as the Nastran file, whose --check-model deck was run in MYSTRAN 18.0.0; not run in Altair OptiStruct",
            _ => "statically equivalent to the wing loads (tested); Abaqus keywords read without error by CalculiX only; not run in Abaqus or ANSYS",
        };
        recs.push(alder_core::manifest::ResultRecord {
            id: format!("fea.{}", f.format.id()),
            source: "ALDER nodal-load model on the elastic axis (alder-fea)".into(),
            uses_estimated_inputs: false,
            verification: verification.into(),
        });
        exports.push(alder_report::FeaExport {
            format: f.format.id().into(),
            file: name,
            sha256: f.sha256,
        });
    }
    Ok((exports, recs))
}

fn fmt(v: &alder_core::update::Version) -> String {
    let base = format!("{}.{}.{}", v.major, v.minor, v.patch);
    match &v.pre {
        Some(p) => format!("{base}-{p}"),
        None => base,
    }
}

/// `alder new <file>`: write the commented starter contract, never overwriting an existing file.
fn new_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("new needs an output path")
    };
    no_more(args, 1);
    if std::path::Path::new(path).exists() {
        error_line!("Error: '{path}' already exists. Choose a new path or delete the file first.");
        return 1;
    }
    if let Err(e) = std::fs::write(path, alder_core::contract::TEMPLATE) {
        error_line!("Error: cannot write '{path}': {e}. Choose a writable path.");
        return 1;
    }
    println!("Wrote {path}. Edit it, then run: alder validate {path}");
    0
}

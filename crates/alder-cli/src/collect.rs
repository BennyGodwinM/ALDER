//! `alder report` runs the other load commands to put their results in the report. A command runs
//! with its own argument parser; where it would print, it hands its result to this collector.

use alder_core::contract::{
    validate, CertBasis, Contract, Issue, PropulsorKind, Severity, SurfaceKind,
};
use alder_core::manifest::{sha256_hex, ExtraInput};
use alder_core::massprops;
use alder_report::{analyses, Analysis, AnalysisGroup, Coverage};
use alder_ui::analyses::{Collected, EngineInput};
use std::cell::RefCell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

#[derive(Default)]
struct Sink {
    pushed: Vec<Analysis>,
    messages: Vec<String>,
}

thread_local! {
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
}

/// True while `alder report` is collecting: a command then pushes its result and prints nothing.
pub fn active() -> bool {
    SINK.with(|s| s.borrow().is_some())
}

/// Hand a result to the report.
pub fn push(a: Analysis) {
    SINK.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            s.pushed.push(a);
        }
    });
}

/// Keep the issues a command printed, to say in the report why it has no result.
pub fn issues(issues: &[Issue]) {
    SINK.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            // only errors explain a missing result; warnings stay on stderr
            s.messages.extend(
                issues
                    .iter()
                    .filter(|i| i.severity == Severity::Error)
                    .map(|i| format!("{}: {}", i.path, i.message)),
            );
        }
    });
}

/// Keep an error a command printed, to say in the report why it has no result.
pub fn message(m: &str) {
    SINK.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            // Some commands hand over a message themselves and again through `error_line!`.
            if !s.messages.iter().any(|x| x == m) {
                s.messages.push(m.to_string());
            }
        }
    });
}

/// How a command takes its input.
#[derive(Clone, Copy, PartialEq)]
enum Takes {
    /// The report's contract is the first argument.
    Contract,
    /// The first argument is a file of its own.
    File,
    /// Flags only.
    Flags,
}

struct Command {
    name: &'static str,
    run: fn(&[String]) -> i32,
    takes: Takes,
    group: AnalysisGroup,
    title: &'static str,
    basis: &'static str,
}

fn commands() -> Vec<Command> {
    use AnalysisGroup::{Load, Military};
    let c = |name, run, takes, group, title, basis| Command {
        name,
        run,
        takes,
        group,
        title,
        basis,
    };
    use Takes::{Contract as C, File, Flags};
    vec![
        c(
            "tail",
            crate::tail_cmd as fn(&[String]) -> i32,
            C,
            Load,
            "Horizontal and vertical tail loads",
            "14 CFR Part 23 or 25 tail conditions",
        ),
        c(
            "flaps",
            crate::flaps_cmd,
            C,
            Load,
            "Flaps-extended envelope",
            "14 CFR 23.345 or 25.345",
        ),
        c(
            "controls",
            crate::controls_cmd,
            C,
            Load,
            "Control surface and system loads",
            "14 CFR 23.391 to 23.415 or 25.391 to 25.415",
        ),
        c(
            "ground",
            crate::ground_cmd,
            C,
            Load,
            "Ground loads",
            "14 CFR 23.471 to 23.511 or 25.471 to 25.519",
        ),
        c(
            "fuselage",
            crate::fuselage_cmd,
            C,
            Load,
            "Cabin pressure and emergency-landing cases",
            "14 CFR 23.365 and 23.561 or 25.365 and 25.561",
        ),
        c(
            "truss",
            crate::truss_cmd,
            C,
            Load,
            "Rear lift truss, reversed airflow",
            "14 CFR 23.369",
        ),
        c(
            "residual",
            crate::residual_cmd,
            C,
            Load,
            "Residual-strength load sets",
            "14 CFR 23.571 to 23.573, 25.571 and 25.302",
        ),
        c(
            "water",
            crate::water_cmd,
            C,
            Load,
            "Water loads",
            "14 CFR 23.521 to 23.537 or 25.521 to 25.537",
        ),
        c(
            "engine",
            crate::engine_cmd,
            C,
            Load,
            "Engine mount loads",
            "14 CFR 23.361 to 23.371 or 25.361 to 25.371",
        ),
        c(
            "roll",
            crate::roll_cmd,
            C,
            Load,
            "Rolling and unsymmetrical loads",
            "14 CFR 23.349 or 25.349",
        ),
        c(
            "highlift",
            crate::highlift_cmd,
            C,
            Load,
            "High-lift and speed-control devices",
            "14 CFR 23.345 and 23.373 or 25.335, 25.345, 25.373 and 25.457",
        ),
        c(
            "fuel",
            crate::fuel_cmd,
            C,
            Load,
            "Zero fuel in the wing (structural reserve fuel)",
            "14 CFR 23.343(c) or 25.343(b)(1)",
        ),
        c(
            "appendix-a",
            crate::appendix_a_cmd,
            C,
            Load,
            "Simplified design load criteria (Appendix A)",
            "14 CFR Part 23, Appendix A",
        ),
        c(
            "special",
            crate::special_cmd,
            C,
            Load,
            "Special configurations (canard, tandem wing, flick manoeuvre)",
            "14 CFR 23.302, 23.341(b), 23.347(b) and 23.423",
        ),
        c(
            "gust",
            crate::gust_cmd,
            C,
            Load,
            "Discrete gust",
            "14 CFR 25.341(a)",
        ),
        c(
            "turbulence",
            crate::turbulence_cmd,
            C,
            Load,
            "Continuous turbulence",
            "14 CFR 25.341(b)",
        ),
        c(
            "yaw",
            crate::yaw_cmd,
            C,
            Military,
            "Sideslip and rudder kick",
            "MIL-A-8861B(AS) 3.3.3",
        ),
        c(
            "pitch",
            crate::pitch_cmd,
            C,
            Military,
            "Accelerated pitch",
            "MIL-A-8861B(AS) 3.2.2",
        ),
        c(
            "oei",
            crate::oei_cmd,
            C,
            Military,
            "Engine-out fin loads",
            "MIL-A-8861B(AS) 3.3.3.5 and 3.3.3.6",
        ),
        c(
            "spin",
            crate::spin_cmd,
            C,
            Military,
            "Spin inertia loads",
            "MIL-A-8861B(AS) 3.4",
        ),
        c(
            "mil-translate",
            crate::mil_translate::run,
            C,
            Military,
            "Vertical translation manoeuvre",
            "MIL-A-8861B(AS) 3.2.2.2",
        ),
        c(
            "mil-general",
            crate::mil8860::run,
            File,
            Military,
            "Design gross weights and general strength rules",
            "MIL-A-8860B(AS)",
        ),
        c(
            "mil-misc",
            crate::mil8865::run,
            File,
            Military,
            "Miscellaneous loads",
            "MIL-A-8865B(AS)",
        ),
        c(
            "mil-test",
            crate::mil_test::run,
            File,
            Military,
            "Ground test programme",
            "MIL-A-8867C(AS)",
        ),
        c(
            "mil-crack",
            crate::mil_crack::run,
            File,
            Military,
            "Damage tolerance crack growth",
            "MIL-A-8866C(AS) 3.4",
        ),
        c(
            "mil-exposure",
            crate::mil8870::exposure_cmd,
            Flags,
            Military,
            "Vibroacoustic exposure time",
            "MIL-A-8870C(AS) 3.1.2.1",
        ),
        c(
            "mil-sonic",
            crate::mil8870::sonic_cmd,
            File,
            Military,
            "Sonic fatigue",
            "MIL-A-8870C(AS) 4.2.2.4",
        ),
        c(
            "mil-divergence",
            crate::mil8870::divergence_cmd,
            File,
            Military,
            "Torsional divergence",
            "MIL-A-8870C(AS) 3.1.1a and 4.2.1.2",
        ),
        c(
            "mil-stores",
            crate::mil8870::stores_cmd,
            File,
            Military,
            "Store carriage configurations",
            "MIL-A-8870C(AS) 3.2.1.2",
        ),
        c(
            "mil-ground",
            crate::mil_ground_cmd,
            C,
            Military,
            "Ground maneuvering and handling",
            "MIL-A-8863C(AS) 3.12 and 3.13",
        ),
        c(
            "mil-gear",
            crate::mil_gear_cmd,
            C,
            Military,
            "Supplemental gear, arresting and catapult loads",
            "MIL-A-8863C(AS)",
        ),
        c(
            "mil-field",
            crate::mil_field_cmd,
            C,
            Military,
            "Field roughness",
            "MIL-A-8863C(AS) 3.9, 3.10.2, 3.11.3.7 and 3.11.3.8",
        ),
        c(
            "mil-supplement",
            crate::mil_supplement_cmd,
            Flags,
            Military,
            "Supplemental conditions",
            "MIL-A-8863C(AS) 3.8, 3.11.3.3, 3.11.3.10, 3.14.5.1 and 3.14.6",
        ),
        c(
            "mil-landing",
            crate::mil_landing_cmd,
            Flags,
            Military,
            "Design sinking speed",
            "MIL-A-8863C(AS) Table I",
        ),
        c(
            "mil-spectrum",
            crate::mil_spectrum_cmd,
            Flags,
            Military,
            "Fatigue usage spectrum",
            "MIL-A-8866C(AS)",
        ),
        c(
            "mil-flutter",
            crate::mil_flutter_cmd,
            File,
            Military,
            "Flutter margin envelope",
            "MIL-A-8870C(AS) 3.1",
        ),
        c(
            "mil-balance",
            crate::mil_balance_cmd,
            Flags,
            Military,
            "Balance-weight design loads",
            "MIL-A-8870C(AS) 3.2.1.1.1",
        ),
        c(
            "mil-check",
            crate::mil_check_cmd,
            Flags,
            Military,
            "Flutter, freeplay and fatigue checks",
            "MIL-A-8870C(AS) and MIL-A-8866C(AS)",
        ),
        c(
            "mil-deck",
            crate::mil8863::deck,
            Flags,
            Military,
            "Allowable deck reactions",
            "MIL-A-8863C(AS) 3.10.1.1 and 3.11.3.6",
        ),
        c(
            "mil-ski",
            crate::mil8863::ski,
            Flags,
            Military,
            "Ski load distribution",
            "MIL-A-8863C(AS) 3.14.4",
        ),
        c(
            "mil-barricade",
            crate::mil8863::barricade,
            Flags,
            Military,
            "Barricade strap loads",
            "MIL-A-8863C(AS) 3.11.3.10",
        ),
        c(
            "mil-drop",
            crate::mil8863::drop_test,
            C,
            Military,
            "Drop test conditions",
            "MIL-A-8863C(AS) 3.11.3.2",
        ),
        c(
            "mil-retract",
            crate::mil8863::retract,
            Flags,
            Military,
            "Retraction and braking in air",
            "MIL-A-8863C(AS) 3.14.1.2 and 3.14.1.3",
        ),
        c(
            "mil-hook",
            crate::mil8863::hook,
            Flags,
            Military,
            "Arresting hook sudden extension",
            "MIL-A-8863C(AS) 3.14.2",
        ),
        c(
            "mil-bumper",
            crate::mil8863::bumper,
            C,
            Military,
            "Tail bumper over-rotation",
            "MIL-A-8863C(AS) 3.14.5.2",
        ),
        c(
            "mil-cg",
            crate::mil_cg::run,
            C,
            Military,
            "Design centre of gravity positions",
            "MIL-A-8861B(AS) 3.1.2 and MIL-A-8863C(AS) 3.2",
        ),
        c(
            "mil-flight",
            crate::mil_flight::run,
            C,
            Military,
            "General flight clauses",
            "MIL-A-8861B(AS) 3.1.7, 3.1.12, 3.1.13 and 3.3.3.8",
        ),
        c(
            "mil-gust",
            crate::mil_gust::run,
            C,
            Military,
            "Gust loads",
            "MIL-A-8861B(AS) 3.5",
        ),
        c(
            "mil-hoist",
            crate::mil_hoist::run,
            C,
            Military,
            "Emergency hoisting",
            "MIL-A-8863C(AS) 3.13.3.2",
        ),
        c(
            "mil-multivariate",
            crate::mil_multivariate::run,
            Flags,
            Military,
            "Multivariate landing impact conditions",
            "MIL-A-8863C(AS) 3.11.3.1",
        ),
        c(
            "jssg",
            crate::jssg_cmd,
            File,
            Military,
            "JSSG-2006 program record",
            "JSSG-2006, 3.2",
        ),
    ]
}

/// The commands an analyses file (and the interface) can run.
pub fn command_names() -> Vec<&'static str> {
    commands().iter().map(|c| c.name).collect()
}

/// One command of an analyses file.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct File_ {
    #[serde(default)]
    analysis: Vec<Request>,
}

/// A wrong argument inside a collecting run.
struct BadArgument(String);

static BAIL: OnceLock<fn(&str)> = OnceLock::new();

/// Where the process cannot unwind (the browser build), `hook` answers with the message and ends
/// the process.
pub fn set_bail(hook: fn(&str)) {
    let _ = BAIL.set(hook);
}

/// Abandon the command being collected because of a wrong argument.
pub fn bail(msg: &str) -> ! {
    if let Some(hook) = BAIL.get() {
        hook(msg);
    }
    // `resume_unwind` skips the panic hook, so nothing is printed.
    resume_unwind(Box::new(BadArgument(msg.to_string())))
}

/// The commands keep `--mil-class` in process-wide settings, so one runs at a time.
static RUNNING: Mutex<()> = Mutex::new(());

/// Run one command in collecting mode. Returns its results, or why there are none.
fn run(cmd: &Command, args: &[String]) -> Result<Vec<Analysis>, String> {
    crate::flags::check(args)?;
    crate::flags::repeated(cmd.name, args)?;
    let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    crate::reset_mil_class();
    SINK.with(|s| *s.borrow_mut() = Some(Sink::default()));
    let ran = catch_unwind(AssertUnwindSafe(|| (cmd.run)(args)));
    let sink = SINK.with(|s| s.borrow_mut().take()).unwrap_or_default();
    crate::reset_mil_class();
    let code = match ran {
        Ok(code) => code,
        Err(p) => match p.downcast::<BadArgument>() {
            Ok(bad) => return Err(bad.0),
            // a cancelled run (or a bug) carries on to whoever can handle it
            Err(p) => resume_unwind(p),
        },
    };
    if sink.pushed.is_empty() {
        Err(if sink.messages.is_empty() {
            format!("alder {} returned exit code {code}", cmd.name)
        } else {
            sink.messages.join("; ")
        })
    } else {
        Ok(sink.pushed)
    }
}

/// The commands that need nothing but the contract, with why each is or is not run.
fn automatic(c: &Contract) -> Vec<(&'static str, Vec<&'static str>, Result<(), &'static str>)> {
    let need = |ok: bool, why: &'static str| if ok { Ok(()) } else { Err(why) };
    let part = c.aircraft.cert_basis.is_part23() || c.aircraft.cert_basis.is_part25();
    let far25 = c.aircraft.cert_basis.is_part25();
    // CS-25 has no water load requirements.
    let has_water_rules = part && c.aircraft.cert_basis != CertBasis::Cs25;
    let tail = c
        .surfaces
        .iter()
        .any(|s| matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Vtail));
    let directional = c.directional.is_some();
    let part23 = c.aircraft.cert_basis.is_part23();
    let flexible = !c.flexible.is_empty();
    vec![
        (
            "tail",
            vec![],
            need(
                part && tail,
                "needs a tail surface and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "pitch",
            vec![],
            need(
                part && c.pitch_control.is_some(),
                "needs [pitch_control] and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "flaps",
            vec![],
            need(part, "needs cert_basis far23, far25, cs23 or cs25"),
        ),
        (
            "controls",
            vec![],
            need(
                part && !c.control_surfaces.is_empty(),
                "needs [[control_surfaces]] and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "ground",
            vec![],
            need(
                part && c.gear.is_some(),
                "needs [gear] and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "fuselage",
            vec![],
            need(
                part && c.fuselage.is_some(),
                "needs [fuselage] and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "truss",
            vec![],
            need(
                c.aircraft.cert_basis.is_part23() && alder_core::truss::applies(c),
                "needs a rear lift truss and cert_basis far23 or cs23",
            ),
        ),
        (
            "residual",
            vec![],
            need(part, "needs cert_basis far23, far25, cs23 or cs25"),
        ),
        (
            "water",
            vec![],
            need(
                has_water_rules && c.water.is_some(),
                "needs [water] and cert_basis far23, far25 or cs23",
            ),
        ),
        (
            "engine",
            vec![],
            need(
                part && !c.propulsion.is_empty(),
                "needs [[propulsion]] and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "roll",
            vec![],
            need(
                part && c.aileron.is_some(),
                "needs [aileron] and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "highlift",
            vec![],
            need(
                part && c.high_lift.is_some(),
                "needs [high_lift] and cert_basis far23, far25, cs23 or cs25",
            ),
        ),
        (
            "fuel",
            vec![],
            need(
                part && c.structural_reserve_fuel.is_some(),
                "needs [structural_reserve_fuel] and cert_basis far23 or cs23 (commuter), far25 or cs25",
            ),
        ),
        (
            "appendix-a",
            vec![],
            need(part23, "Appendix A belongs to cert_basis far23 or cs23"),
        ),
        (
            "special",
            vec![],
            need(
                part23 && (c.forward_surface.is_some() || !c.flick_manoeuvres.is_empty()),
                "needs [forward_surface] or [[flick_manoeuvres]] and cert_basis far23 or cs23",
            ),
        ),
        (
            "yaw",
            vec![],
            need(
                part && c.rudder.is_some()
                    && (far25
                        || c.propulsion.iter().any(|p| {
                            p.kind == PropulsorKind::Turboprop && p.position_m[1].abs() > 1e-6
                        })),
                "25.351, 25.353 and 23.367 need [rudder], and cert_basis far25 or cs25, or a turbopropeller off the centreline (list yaw --mil-class in an analyses file for the MIL cases)",
            ),
        ),
        (
            "gust",
            vec![],
            need(far25, "25.341 applies to cert_basis far25 or cs25"),
        ),
        (
            "gust",
            vec!["--lateral"],
            need(
                far25 && directional,
                "needs [directional] and cert_basis far25 or cs25",
            ),
        ),
        (
            "gust",
            vec!["--nacelle"],
            need(
                far25 && directional && !alder_core::gustnacelle::wing_engines(c).is_empty(),
                "needs [directional], a wing-mounted engine and cert_basis far25 or cs25",
            ),
        ),
        (
            "turbulence",
            vec![],
            need(
                far25 && flexible,
                "needs [[flexible]] and cert_basis far25 or cs25",
            ),
        ),
        (
            "turbulence",
            vec!["--lateral"],
            need(
                far25 && directional,
                "needs [directional] and cert_basis far25 or cs25",
            ),
        ),
    ]
}

/// Read an analyses file.
pub fn read_requests(path: &str) -> Result<(Vec<Request>, ExtraInput), String> {
    let bytes = alder_core::input::read(path).map_err(|e| format!("cannot read '{path}': {e}"))?;
    let text = alder_core::input::text(&bytes).map_err(|e| format!("cannot read '{path}': {e}"))?;
    let f: File_ =
        toml::from_str(text).map_err(|e| format!("'{path}' is not a valid analyses file: {e}"))?;
    let known = commands();
    for r in &f.analysis {
        let Some(cmd) = known.iter().find(|c| c.name == r.command) else {
            return Err(format!(
                "'{path}': unknown command '{}'. Use one of: {}",
                r.command,
                known.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")
            ));
        };
        if let Some(a) = r
            .args
            .iter()
            .find(|a| matches!(a.as_str(), "--json" | "--svg" | "--sequence-csv" | "--csv"))
        {
            return Err(format!(
                "'{path}': {a} writes a file, so leave it out of {}; the report writes its own results",
                cmd.name
            ));
        }
    }
    let name = Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    Ok((
        f.analysis,
        ExtraInput {
            name,
            sha256: sha256_hex(&bytes),
        },
    ))
}

/// The input files an entry names, resolved against the analyses file's folder. Returns the
/// arguments to run with and (name as written, SHA-256) of each file.
fn resolve_files(
    cmd: &Command,
    args: &[String],
    base: &Path,
) -> (Vec<String>, Vec<(String, String)>) {
    let mut out = args.to_vec();
    let mut files = Vec::new();
    // mil-crack takes two files (case and spectrum) and every one of its flags takes a value
    let crack = cmd.name == "mil-crack";
    for i in 0..out.len() {
        let after = |flag: &str| i > 0 && args[i - 1] == flag;
        let positional = if crack {
            !args[i].starts_with("--") && !(i > 0 && args[i - 1].starts_with("--"))
        } else {
            i == 0 && cmd.takes == Takes::File
        };
        let is_file = positional
            || ["--exceedance", "--sequence", "--results", "--stores"]
                .iter()
                .any(|f| after(f));
        if !is_file {
            continue;
        }
        let written = out[i].clone();
        let full = base.join(&written);
        if let Ok(b) = std::fs::read(&full) {
            files.push((written, sha256_hex(&b)));
        }
        out[i] = full.to_string_lossy().into_owned();
    }
    (out, files)
}

/// Commands that are not load analyses, or whose results have their own report section.
const NOT_LOAD_ANALYSES: &[&str] = &[
    "box", "fea", "import", "loads", "new", "plugin", "report", "schema", "ui", "validate", "vn",
    "wb",
];

/// The command names of the usage text, in order, without repeats.
fn usage_commands(usage: &str) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for line in usage.lines() {
        if let Some(rest) = line.strip_prefix("  alder ") {
            let name = rest.split_whitespace().next().unwrap_or_default();
            if !name.starts_with('-') && !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// Run the automatic commands and the requested ones.
/// Run one command of an analyses file (or of the interface).
fn run_request(
    r: &Request,
    contract_path: Option<&str>,
    base: &Path,
    extra_inputs: &mut Vec<ExtraInput>,
) -> (Vec<Analysis>, Coverage) {
    let known = commands();
    let cmd = known
        .iter()
        .find(|c| c.name == r.command)
        .expect("known command");
    let (mut args, files) = resolve_files(cmd, &r.args, base);
    if cmd.takes == Takes::Contract {
        args.insert(0, contract_path.unwrap_or_default().to_string());
    }
    let shown = std::iter::once(r.command.clone())
        .chain(r.args.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ");
    eprintln!("Running requested analysis: alder {shown}");
    let mut list = run(cmd, &args).unwrap_or_else(|why| {
        eprintln!("Note: alder {shown} has no result: {why}");
        // `pitch` and `yaw` are civil load analyses without --mil-class.
        let civil = !args.iter().any(|a| a == "--mil-class");
        let (group, title, basis) = match cmd.name {
            "pitch" if civil => (
                AnalysisGroup::Load,
                "Pitch manoeuvres, horizontal tail loads",
                "14 CFR 23.423(a) or 25.331(c)",
            ),
            "yaw" if civil => (
                AnalysisGroup::Load,
                "Yaw: rudder control reversal, fuselage side force and engine failure",
                "14 CFR 25.351, 25.353, 23.367 or 25.367",
            ),
            _ => (cmd.group, cmd.title, cmd.basis),
        };
        vec![analyses::not_computed(group, title, basis, &why)]
    });
    let ok = list.iter().all(|a| a.not_computed.is_none());
    for a in &mut list {
        a.id = cmd.name.to_string();
        a.command = shown.clone();
        for (n, h) in &files {
            a.inputs.push((format!("file {n}"), format!("SHA-256 {h}")));
            extra_inputs.push(ExtraInput {
                name: n.clone(),
                sha256: h.clone(),
            });
        }
    }
    let status = if ok { "included" } else { "not computed" }.into();
    (
        list,
        Coverage {
            command: shown,
            status,
        },
    )
}

/// Whether the project the interface runs commands on has an EASA basis.
fn easa(input: &EngineInput) -> bool {
    match input.contract {
        Some(c) => c.aircraft.cert_basis.is_easa(),
        None => std::fs::read_to_string(input.contract_path)
            .ok()
            .and_then(|t| {
                if input.contract_path.ends_with(".json") {
                    Contract::from_json_str(&t).ok()
                } else {
                    Contract::from_toml_str(&t).ok()
                }
            })
            .is_some_and(|c| c.aircraft.cert_basis.is_easa()),
    }
}

/// The analyses for the desktop and browser interface: the same code as `alder report`.
pub fn engine(input: &EngineInput) -> Collected {
    let mut out = engine_us(input);
    if easa(input) {
        alder_core::basis::Cite::cite(&mut out.analyses);
    }
    out
}

/// [`engine`] with each command's title and basis as written, for the US rule.
fn engine_us(input: &EngineInput) -> Collected {
    let requests: Vec<Request> = input
        .requests
        .iter()
        .map(|(command, args)| Request {
            command: command.clone(),
            args: args.clone(),
        })
        .collect();
    let known = commands();
    if let Some(r) = requests
        .iter()
        .find(|r| !known.iter().any(|c| c.name == r.command))
    {
        let mut out = Collected::default();
        out.analyses.push(analyses::not_computed(
            AnalysisGroup::Load,
            &r.command,
            "",
            "unknown command",
        ));
        return out;
    }
    match (input.contract, input.automatic) {
        (Some(c), true) => collect(c, input.contract_path, &requests, input.base),
        _ => {
            let mut out = Collected::default();
            let path = (!input.contract_path.is_empty()).then_some(input.contract_path);
            for r in &requests {
                let (list, coverage) = run_request(r, path, input.base, &mut out.extra_inputs);
                out.analyses.extend(list);
                out.coverage.push(coverage);
            }
            out
        }
    }
}

pub fn collect(
    contract: &Contract,
    contract_path: &str,
    requests: &[Request],
    base: &Path,
) -> Collected {
    let known = commands();
    let find = |n: &str| known.iter().find(|c| c.name == n).expect("known command");
    let mut out = Collected::default();
    let mut cover = |command: String, status: String| {
        out.coverage.push(Coverage { command, status });
    };
    let mut found: Vec<Analysis> = Vec::new();
    // weight and balance is built from the contract in section 4, not by running `alder wb`
    let errors: Vec<_> = validate(contract)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    let mass = if errors.is_empty() {
        massprops::compute(contract)
    } else {
        Err(errors)
    };
    cover(
        "wb".into(),
        match mass {
            Ok(_) => "included (Section 4)".into(),
            Err(e) => format!(
                "not run: {}",
                e.iter()
                    .map(|i| format!("{}: {}", i.path, i.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        },
    );
    for (name, flags, applies) in automatic(contract) {
        let cmd = find(name);
        let shown = std::iter::once(name)
            .chain(flags.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        if let Err(why) = applies {
            cover(shown, format!("not run: {why}"));
            continue;
        }
        let mut args = vec![contract_path.to_string()];
        args.extend(flags.iter().map(|f| (*f).to_string()));
        match run(cmd, &args) {
            Ok(list) => {
                for mut a in list {
                    a.command = shown.clone();
                    if !flags.is_empty() {
                        a.title = format!("{} ({})", a.title, flags.join(" ").replace("--", ""));
                    }
                    a.id = name.to_string();
                    found.push(a);
                }
                cover(shown, "included".into());
            }
            Err(why) => cover(shown, format!("not run: {why}")),
        }
    }
    for r in requests {
        let (list, coverage) = run_request(r, Some(contract_path), base, &mut out.extra_inputs);
        found.extend(list);
        out.coverage.push(coverage);
    }
    for cmd in &known {
        if !out
            .coverage
            .iter()
            .any(|x| x.command.split(' ').next() == Some(cmd.name))
        {
            out.coverage.push(Coverage {
                command: cmd.name.into(),
                status: "not run: list it in an analyses file (--analyses)".into(),
            });
        }
    }
    // a command in the usage text that has no adapter yet is said so, not silently left out
    for name in usage_commands(crate::USAGE) {
        if !known.iter().any(|c| c.name == name) && !NOT_LOAD_ANALYSES.contains(&name) {
            out.coverage.push(Coverage {
                command: name.into(),
                status: "not included: this report has no adapter for the command yet".into(),
            });
        }
    }
    // number repeated commands, so ids stay unique
    for i in 0..found.len() {
        let n = found[..i]
            .iter()
            .filter(|a| a.id.split('#').next() == Some(found[i].id.as_str()))
            .count();
        if n > 0 {
            found[i].id = format!("{}#{}", found[i].id, n + 1);
        }
    }
    out.analyses = found;
    out
}

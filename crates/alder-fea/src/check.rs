//! Structural verification of the exported files, without running any solver.
//!
//! Each checker reads the text a writer produced and reports problems as `line N: message`. It checks
//! only what ALDER can know from the card or keyword definitions it writes: column layout, field
//! types, unique and referenced ids, keyword order and nesting. It then parses the loads back out and
//! compares them with the [`NodalLoadModel`] (round trip). It does **not** prove that Nastran,
//! Abaqus or ANSYS accept the file: the card tables here are ALDER's reading of the cards it emits,
//! not a copy of any solver's input parser.

use crate::{Format, LoadSet, NodalLoadModel};
use std::collections::{BTreeMap, BTreeSet};

/// Loads read back from a file: set key -> (node id, dof 3/4/5) -> summed value.
type Loads = BTreeMap<u32, BTreeMap<(u32, u8), f64>>;

#[derive(Default)]
struct Parsed {
    problems: Vec<String>,
    nodes: BTreeMap<u32, [f64; 3]>,
    loads: Loads,
}

impl Parsed {
    fn bad(&mut self, line: usize, msg: impl Into<String>) {
        self.problems.push(format!("line {line}: {}", msg.into()));
    }
}

/// Check `text`, written for `format` from `m` (with or without `--check-model`). Empty means no problem found.
pub fn check(m: &NodalLoadModel, format: Format, check_model: bool, text: &str) -> Vec<String> {
    let mut p = match format {
        Format::NastranBdf | Format::OptiStructFem => nastran(m, check_model, text),
        Format::CalculixInp => keyword_inp(m, check_model, text, false),
        Format::AbaqusInp => keyword_inp(m, check_model, text, true),
        Format::AnsysApdl => apdl(m, check_model, text),
        Format::Csv => csv_file(m, text),
    };
    round_trip(m, format, &mut p);
    p.problems
}

/// Render and check in one step.
pub fn verify(m: &NodalLoadModel, format: Format, check_model: bool) -> Vec<String> {
    check(
        m,
        format,
        check_model,
        &crate::render(m, format, check_model),
    )
}

fn expected(m: &NodalLoadModel, s: &LoadSet) -> BTreeMap<(u32, u8), f64> {
    let mut out = BTreeMap::new();
    for l in &s.loads {
        for (dof, v) in [(3u8, l.fz_n), (4, l.mx_nm), (5, l.my_nm)] {
            if v != 0.0 {
                *out.entry((m.nodes[l.node].id, dof)).or_insert(0.0) += v;
            }
        }
    }
    out
}

/// Key of set `i` in the parsed loads: the Nastran SID, or the step / load-step number.
fn set_key(format: Format, i: usize, s: &LoadSet) -> u32 {
    if matches!(
        format,
        Format::NastranBdf | Format::OptiStructFem | Format::Csv
    ) {
        s.id
    } else {
        i as u32 + 1
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-8 * a.abs().max(b.abs()).max(1e-30)
}

fn round_trip(m: &NodalLoadModel, format: Format, p: &mut Parsed) {
    if !p.problems.is_empty() {
        return; // parse errors make the comparison meaningless
    }
    let mut msgs = Vec::new();
    if p.loads.len() != m.sets.len() {
        msgs.push(format!(
            "round trip: the file has {} load sets, the model {}",
            p.loads.len(),
            m.sets.len()
        ));
    }
    for (i, s) in m.sets.iter().enumerate() {
        let key = set_key(format, i, s);
        let want = expected(m, s);
        // A written zero is no load: the Nastran deck carries one so that an unloaded set exists.
        let mut got = p.loads.get(&key).cloned().unwrap_or_default();
        got.retain(|_, v| *v != 0.0);
        let got = &got;
        if want.len() != got.len() || want.keys().ne(got.keys()) {
            msgs.push(format!(
                "round trip: set {} ({}) has {} loads in the file, {} in the model, or different nodes or dofs",
                s.id,
                s.label,
                got.len(),
                want.len()
            ));
            continue;
        }
        for (k, v) in &want {
            if !close(*v, got[k]) {
                msgs.push(format!(
                    "round trip: set {} node {} dof {}: file {:e}, model {:e}",
                    s.id, k.0, k.1, got[k], v
                ));
            }
        }
        // Resultant about the root recomputed from the coordinates and loads read from the file.
        if !p.nodes.is_empty() {
            let r = p.nodes[&m.nodes[0].id];
            let (mut f, mut mx, mut my) = (0.0, 0.0, 0.0);
            // Sums of magnitudes: a balanced set has resultants near zero, and the file rounding of
            // its large loads does not cancel.
            let (mut gf, mut gmx, mut gmy) = (0.0f64, 0.0f64, 0.0f64);
            for ((id, dof), v) in got {
                let n = p.nodes.get(id).copied().unwrap_or(r);
                match dof {
                    3 => {
                        f += v;
                        mx += v * (n[1] - r[1]);
                        my -= v * (n[0] - r[0]);
                        gf += v.abs();
                        gmx += (v * (n[1] - r[1])).abs();
                        gmy += (v * (n[0] - r[0])).abs();
                    }
                    4 => {
                        mx += v;
                        gmx += v.abs();
                    }
                    _ => {
                        my += v;
                        gmy += v.abs();
                    }
                }
            }
            let (ef, emx, emy) = s.sum_about_root(&m.nodes);
            let scale = ef.abs().max(emx.abs()).max(emy.abs()).max(1.0);
            for (name, a, b, gross) in [
                ("shear", f, ef, gf),
                ("Mx", mx, emx, gmx),
                ("My", my, emy, gmy),
            ] {
                if (a - b).abs() > (1e-6 * scale).max(1e-8 * gross) {
                    msgs.push(format!(
                        "round trip: set {} root {name} from the file is {a:e}, from the model {b:e}",
                        s.id
                    ));
                }
            }
        }
    }
    p.problems.extend(msgs);
}

// ---------------------------------------------------------------- Nastran

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Int,
    Real,
    Comp,
    Blank,
}

struct Card {
    name: &'static str,
    large: bool,
    fields: &'static [Kind],
    /// Kind of any further fields (SPC1 node list).
    rest: Option<Kind>,
}

use Kind::{Blank, Comp, Int, Real};
const CARDS: &[Card] = &[
    Card {
        name: "GRID",
        large: true,
        fields: &[Int, Int, Real, Real, Real, Int, Blank, Blank],
        rest: None,
    },
    Card {
        name: "FORCE",
        large: true,
        fields: &[Int, Int, Int, Real, Real, Real, Real],
        rest: None,
    },
    Card {
        name: "MOMENT",
        large: true,
        fields: &[Int, Int, Int, Real, Real, Real, Real],
        rest: None,
    },
    Card {
        name: "CBAR",
        large: false,
        fields: &[Int, Int, Int, Int, Real, Real, Real],
        rest: None,
    },
    Card {
        name: "PBAR",
        large: false,
        fields: &[Int, Int, Real, Real, Real, Real],
        rest: None,
    },
    Card {
        name: "MAT1",
        large: false,
        fields: &[Int, Real, Blank, Real, Real],
        rest: None,
    },
    Card {
        name: "SPC1",
        large: false,
        fields: &[Int, Comp],
        rest: Some(Int),
    },
];

fn valid(kind: Kind, s: &str) -> bool {
    match kind {
        Blank => s.is_empty(),
        Int => s.parse::<i64>().is_ok() && !s.contains('.'),
        Comp => !s.is_empty() && s.bytes().all(|b| (b'1'..=b'6').contains(&b)),
        Real => {
            let t = s.replace("E+", "E");
            (s.contains('.') || s.contains('E')) && t.parse::<f64>().is_ok_and(f64::is_finite)
        }
    }
}

fn nastran(m: &NodalLoadModel, check_model: bool, text: &str) -> Parsed {
    let mut p = Parsed::default();
    let lines: Vec<&str> = text.lines().collect();
    let mut bulk = !check_model;
    let (mut saw_id, mut saw_sol, mut saw_cend, mut saw_end) = (false, false, false, false);
    let mut subcases = Vec::new();
    let mut case_loads = Vec::new();
    let mut case_spcs = Vec::new();
    // Cards in file order: (line, name, fields as text).
    let mut cards: Vec<(usize, &'static str, Vec<String>)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let ln = i + 1;
        let l = lines[i];
        i += 1;
        if !l.is_ascii() || l.contains('\t') {
            p.bad(
                ln,
                "non-ASCII character or tab (Nastran input is ASCII, columns are fixed)",
            );
            continue;
        }
        if l.starts_with('$') || l.trim().is_empty() {
            continue; // comments are ignored by Nastran, so their length does not matter
        }
        if l.len() > 80 {
            p.bad(
                ln,
                format!("{} columns; a Nastran line is at most 80", l.len()),
            );
        }
        if saw_end {
            p.bad(ln, "text after ENDDATA");
            continue;
        }
        if !bulk {
            let up = l.trim().to_ascii_uppercase();
            if up == "BEGIN BULK" {
                if !saw_cend {
                    p.bad(ln, "BEGIN BULK before CEND");
                }
                bulk = true;
            } else if up.starts_with("ID ") {
                saw_id = true;
            } else if up.starts_with("SOL ") {
                saw_sol = saw_id;
                if !saw_id {
                    p.bad(ln, "SOL before ID");
                }
            } else if up == "CEND" {
                saw_cend = saw_sol;
                if !saw_sol {
                    p.bad(ln, "CEND before SOL");
                }
            } else if let Some(rest) = up.strip_prefix("SUBCASE ") {
                subcases.push(rest.trim().parse::<u32>().unwrap_or(0));
            } else if let Some((k, v)) = up.split_once('=') {
                let (k, v) = (k.trim(), v.trim());
                match k {
                    "LOAD" => case_loads.push((ln, v.parse::<u32>().unwrap_or(0))),
                    "SPC" => case_spcs.push((ln, v.parse::<u32>().unwrap_or(0))),
                    "TITLE" | "LABEL" | "SPCFORCE" | "SPCFORCES" => {}
                    _ => p.bad(ln, format!("unknown case control command '{k}'")),
                }
            } else {
                p.bad(
                    ln,
                    format!("unrecognised executive or case control line '{}'", l.trim()),
                );
            }
            continue;
        }
        if l.trim() == "ENDDATA" {
            if !check_model {
                p.bad(ln, "ENDDATA in an include file would end the parent deck; it is only for --check-model");
            }
            saw_end = true;
            continue;
        }
        let name_field = &l[..l.len().min(8)];
        if name_field.starts_with('*') || name_field.starts_with('+') {
            p.bad(ln, "continuation line without a card before it");
            continue;
        }
        let raw = name_field.trim_end();
        let (base, large) = match raw.strip_suffix('*') {
            Some(b) => (b, true),
            None => (raw, false),
        };
        let Some(card) = CARDS.iter().find(|c| c.name == base) else {
            p.bad(ln, format!("unknown card '{raw}'"));
            continue;
        };
        if card.large != large {
            p.bad(
                ln,
                format!(
                    "{base} is written {} here but ALDER writes it {}",
                    if large { "large-field" } else { "fixed-field" },
                    if card.large {
                        "large-field (name ending in '*')"
                    } else {
                        "fixed-field"
                    }
                ),
            );
            continue;
        }
        let w = if large { 16 } else { 8 };
        let slots = if large { 4 } else { 8 };
        // Fields of the first line, then of the continuation line for large field.
        let mut texts: Vec<String> = Vec::new();
        let mut take = |line: &str, ln: usize, p: &mut Parsed| {
            let start = 8;
            let body = if line.len() > start {
                &line[start..]
            } else {
                ""
            };
            let width = w * slots;
            if body.len() > width && !body[width..].trim().is_empty() {
                p.bad(
                    ln,
                    format!(
                        "text beyond column {} (the continuation field must be blank)",
                        start + width
                    ),
                );
            }
            for k in 0..slots {
                let a = (k * w).min(body.len());
                let b = ((k + 1) * w).min(body.len());
                let f = body[a..b].trim();
                if f.contains(' ') {
                    p.bad(ln, format!("field {} ('{f}') has a space inside: it is not aligned to columns {}-{}", k + 2, start + a + 1, start + a + w));
                }
                texts.push(f.to_string());
            }
        };
        take(l, ln, &mut p);
        if large {
            match lines.get(i) {
                Some(c) if c.starts_with('*') && c.is_ascii() => {
                    let c = *c;
                    if !c[1..c.len().min(8)].trim().is_empty() {
                        p.bad(i + 1, "columns 2-8 of a continuation line must be blank");
                    }
                    if c.len() > 80 {
                        p.bad(
                            i + 1,
                            format!("{} columns; a Nastran line is at most 80", c.len()),
                        );
                    }
                    take(c, i + 1, &mut p);
                    i += 1;
                }
                _ => p.bad(
                    ln,
                    format!("{raw} needs a continuation line starting with '*' in column 1"),
                ),
            }
        }
        texts.resize(8, String::new()); // a missing continuation line reads as blank fields
                                        // Types.
        for (k, f) in texts.iter().enumerate() {
            let kind = card.fields.get(k).copied().or(card.rest).unwrap_or(Blank);
            let blank_rest = k >= card.fields.len() && f.is_empty();
            if !blank_rest && !valid(kind, f) {
                let want = match kind {
                    Int => "an integer",
                    Real => "a real number (with a decimal point or exponent)",
                    Comp => "a component list of digits 1-6",
                    Blank => "blank",
                };
                p.bad(
                    ln,
                    format!("{base} field {} is '{f}', expected {want}", k + 2),
                );
            }
        }
        cards.push((ln, card.name, texts));
    }
    if check_model {
        if !(saw_id && saw_sol && saw_cend) {
            p.bad(1, "check model needs ID, SOL and CEND before BEGIN BULK");
        }
        if !bulk {
            p.bad(lines.len().max(1), "BEGIN BULK is missing");
        }
        if !saw_end {
            p.bad(lines.len().max(1), "ENDDATA is missing");
        }
        if subcases.len() != m.sets.len()
            || subcases.iter().enumerate().any(|(k, s)| *s != k as u32 + 1)
        {
            p.bad(1, "SUBCASE numbers must be 1..n, one per load set");
        }
    }
    // Referential integrity.
    let int = |f: &String| f.parse::<i64>().unwrap_or(-1);
    let mut grids = BTreeSet::new();
    let mut eids = BTreeSet::new();
    let mut pids = BTreeSet::new();
    let mut mids = BTreeSet::new();
    let mut spcs = BTreeSet::new();
    let mut sids = BTreeSet::new();
    for (ln, name, f) in &cards {
        match *name {
            "GRID" => {
                if !grids.insert(int(&f[0])) {
                    p.bad(*ln, format!("duplicate GRID id {}", f[0]));
                }
                if int(&f[1]) != 0 || int(&f[5]) != 0 {
                    p.bad(
                        *ln,
                        "GRID coordinate systems other than basic (0) are not written by ALDER",
                    );
                }
                let v = |s: &String| s.replace("E+", "E").parse::<f64>().unwrap_or(0.0);
                p.nodes
                    .insert(int(&f[0]) as u32, [v(&f[2]), v(&f[3]), v(&f[4])]);
            }
            "CBAR" => {
                if !eids.insert(int(&f[0])) {
                    p.bad(*ln, format!("duplicate element id {}", f[0]));
                }
            }
            "PBAR" => {
                pids.insert(int(&f[0]));
            }
            "MAT1" => {
                mids.insert(int(&f[0]));
            }
            "SPC1" => {
                spcs.insert(int(&f[0]));
            }
            "FORCE" | "MOMENT" => {
                sids.insert(int(&f[0]));
            }
            _ => {}
        }
    }
    let model_sids: BTreeSet<i64> = m.sets.iter().map(|s| i64::from(s.id)).collect();
    if sids != model_sids && !m.sets.iter().all(|s| s.loads.is_empty()) {
        let extra: Vec<_> = sids.difference(&model_sids).collect();
        let missing: Vec<_> = model_sids.difference(&sids).collect();
        p.bad(1, format!("load set ids in the file differ from the model (not in model: {extra:?}; missing: {missing:?})"));
    }
    for (ln, name, f) in &cards {
        match *name {
            "FORCE" | "MOMENT" => {
                if !grids.contains(&int(&f[1])) {
                    p.bad(
                        *ln,
                        format!("{name} refers to GRID {} which is not defined", f[1]),
                    );
                }
                if int(&f[2]) != 0 {
                    p.bad(*ln, format!("{name} coordinate system {} is not 0", f[2]));
                }
                let v = |s: &String| s.replace("E+", "E").parse::<f64>().unwrap_or(0.0);
                let (mag, dir) = (v(&f[3]), [v(&f[4]), v(&f[5]), v(&f[6])]);
                let dof = match (*name, dir) {
                    ("FORCE", [a, b, c]) if a == 0.0 && b == 0.0 && c == 1.0 => Some(3u8),
                    ("MOMENT", [a, b, c]) if a == 1.0 && b == 0.0 && c == 0.0 => Some(4),
                    ("MOMENT", [a, b, c]) if a == 0.0 && b == 1.0 && c == 0.0 => Some(5),
                    _ => None,
                };
                match dof {
                    Some(d) => *p
                        .loads
                        .entry(int(&f[0]) as u32)
                        .or_default()
                        .entry((int(&f[1]) as u32, d))
                        .or_insert(0.0) += mag,
                    None => p.bad(*ln, format!("{name} direction {dir:?} is not one of the axes ALDER writes (z for FORCE, x or y for MOMENT)")),
                }
            }
            "CBAR" => {
                for g in [&f[2], &f[3]] {
                    if !grids.contains(&int(g)) {
                        p.bad(*ln, format!("CBAR refers to GRID {g} which is not defined"));
                    }
                }
                if !pids.contains(&int(&f[1])) {
                    p.bad(
                        *ln,
                        format!("CBAR refers to property {} which has no PBAR", f[1]),
                    );
                }
            }
            "PBAR" => {
                if !mids.contains(&int(&f[1])) {
                    p.bad(
                        *ln,
                        format!("PBAR refers to material {} which has no MAT1", f[1]),
                    );
                }
            }
            "SPC1" => {
                for g in f.iter().skip(2).filter(|g| !g.is_empty()) {
                    if !grids.contains(&int(g)) {
                        p.bad(*ln, format!("SPC1 refers to GRID {g} which is not defined"));
                    }
                }
            }
            _ => {}
        }
    }
    for (ln, id) in case_loads {
        if !sids.contains(&i64::from(id)) {
            p.bad(ln, format!("LOAD = {id} has no FORCE or MOMENT card"));
        }
    }
    for (ln, id) in case_spcs {
        if !spcs.contains(&i64::from(id)) {
            p.bad(ln, format!("SPC = {id} has no SPC1 card"));
        }
    }
    p
}

// ---------------------------------------------------------------- CalculiX / Abaqus

fn split_args(s: &str) -> Vec<&str> {
    s.split(',').map(str::trim).collect()
}

fn keyword_inp(m: &NodalLoadModel, check_model: bool, text: &str, abaqus: bool) -> Parsed {
    let mut p = Parsed::default();
    let known: &[&str] = &[
        "HEADING",
        "NODE",
        "ELEMENT",
        "MATERIAL",
        "ELASTIC",
        "DENSITY",
        "BEAM SECTION",
        "BOUNDARY",
        "NSET",
        "STEP",
        "STATIC",
        "CLOAD",
        "END STEP",
    ];
    let model_ids: BTreeSet<u32> = m.nodes.iter().map(|n| n.id).collect();
    let mut file_nodes: BTreeSet<u32> = BTreeSet::new();
    let mut elements = BTreeSet::new();
    let mut elsets = BTreeSet::new();
    let mut nsets = BTreeSet::new();
    let mut materials = BTreeSet::new();
    let mut step_names = BTreeSet::new();
    let mut in_step = false;
    let mut steps = 0u32;
    let mut cloads_in_step = 0usize;
    let mut kw = String::new();
    let mut params: BTreeMap<String, String> = BTreeMap::new();
    let mut data_lines = 0usize;
    let mut pending_sections: Vec<(usize, String, String)> = Vec::new();
    let mut saw_nodes = false;
    let max_len = if abaqus { 256 } else { 132 };
    for (i, l) in text.lines().enumerate() {
        let ln = i + 1;
        // Comment lines may be long (the header notes are); only a limit that the solver documents for
        // any line is applied to them.
        let limit = if l.starts_with("**") { 256 } else { max_len };
        if l.len() > limit || !l.is_ascii() {
            p.bad(
                ln,
                format!("line longer than {limit} characters or not ASCII"),
            );
        }
        if l.trim().is_empty() || l.starts_with("**") {
            continue;
        }
        if let Some(rest) = l.strip_prefix('*') {
            let mut parts = rest.split(',');
            let name = parts.next().unwrap_or("").trim().to_ascii_uppercase();
            params.clear();
            for a in parts {
                let (k, v) = a
                    .split_once('=')
                    .map_or((a.trim(), ""), |(k, v)| (k.trim(), v.trim()));
                params.insert(k.to_ascii_uppercase(), v.to_string());
            }
            let ok_name = known.contains(&name.as_str())
                || name == "NODE PRINT"
                || (abaqus && (name == "OUTPUT" || name == "NODE OUTPUT"));
            if !ok_name {
                p.bad(
                    ln,
                    format!(
                        "keyword '*{name}' is not one ALDER writes for {}",
                        if abaqus { "Abaqus" } else { "CalculiX" }
                    ),
                );
            }
            kw = name.clone();
            data_lines = 0;
            let need = |key: &str, p: &mut Parsed| {
                if !params.contains_key(key) {
                    p.bad(ln, format!("*{name} needs the parameter {key}"));
                }
            };
            match name.as_str() {
                "ELEMENT" => {
                    need("TYPE", &mut p);
                    need("ELSET", &mut p);
                    elsets.insert(
                        params
                            .get("ELSET")
                            .cloned()
                            .unwrap_or_default()
                            .to_ascii_uppercase(),
                    );
                }
                "MATERIAL" => {
                    need("NAME", &mut p);
                    if !materials.insert(
                        params
                            .get("NAME")
                            .cloned()
                            .unwrap_or_default()
                            .to_ascii_uppercase(),
                    ) {
                        p.bad(ln, "duplicate material name");
                    }
                }
                "NSET" => {
                    need("NSET", &mut p);
                    nsets.insert(
                        params
                            .get("NSET")
                            .cloned()
                            .unwrap_or_default()
                            .to_ascii_uppercase(),
                    );
                }
                "BEAM SECTION" => {
                    for k in ["ELSET", "MATERIAL", "SECTION"] {
                        need(k, &mut p);
                    }
                    pending_sections.push((
                        ln,
                        params
                            .get("ELSET")
                            .cloned()
                            .unwrap_or_default()
                            .to_ascii_uppercase(),
                        params
                            .get("MATERIAL")
                            .cloned()
                            .unwrap_or_default()
                            .to_ascii_uppercase(),
                    ));
                }
                "STEP" => {
                    if in_step {
                        p.bad(
                            ln,
                            "*STEP inside a step: the previous step has no *END STEP",
                        );
                    }
                    in_step = true;
                    steps += 1;
                    cloads_in_step = 0;
                    if abaqus {
                        let n = params.get("NAME").cloned().unwrap_or_default();
                        if n.is_empty()
                            || n.len() > 80
                            || !n.starts_with(|c: char| c.is_ascii_alphabetic())
                            || !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                        {
                            p.bad(ln, format!("step name '{n}' must be 1-80 letters, digits or underscores, starting with a letter"));
                        }
                        if !step_names.insert(n.to_ascii_uppercase()) {
                            p.bad(ln, format!("duplicate step name '{n}'"));
                        }
                    }
                }
                "END STEP" => {
                    if !in_step {
                        p.bad(ln, "*END STEP without a *STEP");
                    } else if let Some(s) = m.sets.get(steps as usize - 1) {
                        let want = expected(m, s).len();
                        if cloads_in_step != want {
                            p.bad(ln, format!("step {steps} has {cloads_in_step} *CLOAD lines, the model set has {want} nonzero loads"));
                        }
                    }
                    in_step = false;
                }
                "CLOAD" => {
                    if !in_step {
                        p.bad(ln, "*CLOAD outside a step");
                    }
                    if params.get("OP").map(|v| v.to_ascii_uppercase()) != Some("NEW".into()) {
                        p.bad(
                            ln,
                            "*CLOAD must carry OP=NEW so each step replaces the previous loads",
                        );
                    }
                }
                "STATIC" => {
                    if !in_step {
                        p.bad(ln, "*STATIC outside a step");
                    }
                }
                "NODE PRINT" | "NODE OUTPUT" | "OUTPUT" => {
                    if !in_step {
                        p.bad(ln, format!("*{name} outside a step"));
                    }
                    if name != "OUTPUT" {
                        let set = params
                            .get("NSET")
                            .cloned()
                            .unwrap_or_default()
                            .to_ascii_uppercase();
                        if !nsets.contains(&set) {
                            p.bad(ln, format!("node set '{set}' is not defined before use"));
                        }
                    }
                }
                "NODE" | "HEADING" | "ELASTIC" | "DENSITY" if in_step => {
                    p.bad(
                        ln,
                        format!("*{name} is model data and cannot appear inside a step"),
                    );
                }
                _ => {}
            }
            continue;
        }
        // A data line of the current keyword.
        data_lines += 1;
        let a = split_args(l);
        let is_int = |s: &str| s.parse::<u32>().is_ok();
        let is_real = |s: &str| s.parse::<f64>().is_ok_and(f64::is_finite);
        match kw.as_str() {
            "NODE" => {
                saw_nodes = true;
                if a.len() != 4 || !is_int(a[0]) || !a[1..].iter().all(|x| is_real(x)) {
                    p.bad(ln, "*NODE data is 'id, x, y, z'");
                } else {
                    let id: u32 = a[0].parse().unwrap();
                    if !file_nodes.insert(id) {
                        p.bad(ln, format!("duplicate node id {id}"));
                    }
                    p.nodes.insert(
                        id,
                        [
                            a[1].parse().unwrap(),
                            a[2].parse().unwrap(),
                            a[3].parse().unwrap(),
                        ],
                    );
                }
            }
            "ELEMENT" => {
                if a.len() != 3 || !a.iter().all(|x| is_int(x)) {
                    p.bad(ln, "*ELEMENT data for B31 is 'id, node, node'");
                } else {
                    if !elements.insert(a[0].to_string()) {
                        p.bad(ln, format!("duplicate element id {}", a[0]));
                    }
                    for n in &a[1..] {
                        if !file_nodes.contains(&n.parse().unwrap()) {
                            p.bad(
                                ln,
                                format!("element refers to node {n} which is not defined"),
                            );
                        }
                    }
                }
            }
            "ELASTIC" => {
                if a.len() != 2 || !a.iter().all(|x| is_real(x)) {
                    p.bad(ln, "*ELASTIC data is 'E, nu'");
                }
            }
            "DENSITY" => {
                if a.len() != 1 || !is_real(a[0]) {
                    p.bad(ln, "*DENSITY data is one number");
                }
            }
            "BEAM SECTION" => {
                let ok = match data_lines {
                    1 => a.len() == 2 && a.iter().all(|x| is_real(x)),
                    2 => a.len() == 3 && a.iter().all(|x| is_real(x)),
                    _ => false,
                };
                if !ok {
                    p.bad(ln, "*BEAM SECTION, SECTION=RECT takes 'a, b' then the beam direction 'n1, n2, n3'");
                }
            }
            "BOUNDARY" => {
                let ok = a.len() == 3 && a.iter().all(|x| is_int(x)) && {
                    let (f, t): (u32, u32) = (a[1].parse().unwrap(), a[2].parse().unwrap());
                    (1..=6).contains(&f) && (f..=6).contains(&t)
                };
                if !ok {
                    p.bad(ln, "*BOUNDARY data is 'node, first dof, last dof' with 1 <= first <= last <= 6");
                } else if !model_ids.contains(&a[0].parse().unwrap()) {
                    p.bad(ln, format!("*BOUNDARY node {} is not in the model", a[0]));
                }
            }
            "NSET" => {
                for x in a.iter().filter(|x| !x.is_empty()) {
                    match x.parse::<u32>() {
                        Ok(id) if model_ids.contains(&id) => {}
                        _ => p.bad(ln, format!("*NSET member '{x}' is not a node of the model")),
                    }
                }
            }
            "CLOAD" => {
                let ok = a.len() == 3 && is_int(a[0]) && is_int(a[1]) && is_real(a[2]);
                if !ok {
                    p.bad(ln, "*CLOAD data is 'node, dof, value'");
                    continue;
                }
                let (n, d, v): (u32, u8, f64) = (
                    a[0].parse().unwrap(),
                    a[1].parse().unwrap(),
                    a[2].parse().unwrap(),
                );
                if !model_ids.contains(&n) {
                    p.bad(ln, format!("*CLOAD node {n} is not in the model"));
                }
                if !(3..=5).contains(&d) {
                    p.bad(
                        ln,
                        format!("*CLOAD dof {d} is not one ALDER writes (3 = Fz, 4 = Mx, 5 = My)"),
                    );
                }
                cloads_in_step += 1;
                *p.loads
                    .entry(steps)
                    .or_default()
                    .entry((n, d))
                    .or_insert(0.0) += v;
            }
            "NODE PRINT" => {
                let ids: &[&str] = if abaqus { &["RF", "RM"] } else { &["RF"] };
                if !a
                    .iter()
                    .all(|x| ids.contains(&x.to_ascii_uppercase().as_str()))
                {
                    p.bad(ln, format!("*NODE PRINT requests {ids:?} only"));
                }
            }
            "HEADING" | "NODE OUTPUT" | "OUTPUT" | "STATIC" => {}
            k => p.bad(ln, format!("unexpected data line after *{k}")),
        }
    }
    if in_step {
        p.bad(
            text.lines().count().max(1),
            "the last *STEP has no *END STEP",
        );
    }
    for (ln, set, mat) in pending_sections {
        if !elsets.contains(&set) {
            p.bad(
                ln,
                format!("*BEAM SECTION refers to element set '{set}' which no *ELEMENT defines"),
            );
        }
        if !materials.contains(&mat) {
            p.bad(
                ln,
                format!("*BEAM SECTION refers to material '{mat}' which is not defined"),
            );
        }
    }
    if steps as usize != m.sets.len() {
        p.bad(
            1,
            format!(
                "the file has {steps} steps, the model {} load sets",
                m.sets.len()
            ),
        );
    }
    if check_model {
        if !saw_nodes || file_nodes != model_ids {
            p.bad(
                1,
                "the check model's *NODE list differs from the model's node ids",
            );
        }
    } else if saw_nodes {
        p.bad(
            1,
            "a load-only file must not define nodes (it is included after your model)",
        );
    }
    p
}

// ---------------------------------------------------------------- ANSYS APDL

fn apdl(m: &NodalLoadModel, check_model: bool, text: &str) -> Parsed {
    let mut p = Parsed::default();
    let model_ids: BTreeSet<u32> = m.nodes.iter().map(|n| n.id).collect();
    let mut file_nodes = BTreeSet::new();
    let mut have_et = false;
    let mut have_mp = BTreeSet::new();
    let mut have_sec = false;
    let mut in_prep = false;
    let mut in_solu = false;
    let mut finished_prep = false;
    let mut pending: BTreeMap<(u32, u8), f64> = BTreeMap::new();
    let mut lswrites = 0u32;
    let mut elems = 0usize;
    let mut lssolve: Option<(usize, u32, u32)> = None;
    let mut antype = false;
    let mut step_keys: Vec<(usize, BTreeSet<(u32, u8)>)> = Vec::new();
    // The check model's reaction output: (line of /POST1, *GET labels read, format line seen).
    let mut post: Option<(usize, BTreeSet<String>, bool)> = None;
    let mut want_format = false;
    let mut loop_open = false;
    for (i, l) in text.lines().enumerate() {
        let ln = i + 1;
        let t = l.trim();
        // Header comments are longer than 132 characters; only command lines are length-checked.
        if (l.len() > 132 && !t.starts_with('!')) || !l.is_ascii() {
            p.bad(ln, "line longer than 132 characters or not ASCII");
        }
        if t.is_empty() || t.starts_with('!') {
            continue;
        }
        if want_format {
            want_format = false;
            if t != "(F8.0,',',E18.10,',',E18.10,',',E18.10)" {
                p.bad(ln, "*VWRITE needs its format line next");
            } else if let Some(x) = post.as_mut() {
                x.2 = true;
            }
            continue;
        }
        let a = split_args(t);
        let cmd = a[0].to_ascii_uppercase();
        let n = a.len() - 1;
        let int = |s: &str| s.parse::<u32>().ok();
        let real = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite());
        let argc = |want: usize, p: &mut Parsed| {
            if n != want {
                p.bad(ln, format!("{cmd} takes {want} arguments, found {n}"));
                false
            } else {
                true
            }
        };
        match cmd.as_str() {
            "/PREP7" => {
                in_prep = true;
                in_solu = false;
            }
            "FINISH" => {
                if in_prep {
                    finished_prep = true;
                }
                in_prep = false;
                in_solu = false;
            }
            "/SOLU" => {
                if check_model && !finished_prep {
                    p.bad(ln, "/SOLU before FINISH of the preprocessor");
                }
                in_solu = true;
            }
            "ANTYPE" => {
                if !in_solu {
                    p.bad(ln, "ANTYPE outside /SOLU");
                }
                if argc(1, &mut p) && !a[1].eq_ignore_ascii_case("STATIC") {
                    p.bad(ln, "ANTYPE must be STATIC");
                }
                antype = true;
            }
            "ET" => {
                if !in_prep {
                    p.bad(ln, "ET outside /PREP7");
                }
                if argc(2, &mut p) && (int(a[1]).is_none() || !a[2].eq_ignore_ascii_case("BEAM188"))
                {
                    p.bad(ln, "ET is 'ET,1,BEAM188'");
                }
                have_et = true;
            }
            "MP" => {
                if !in_prep {
                    p.bad(ln, "MP outside /PREP7");
                }
                if argc(3, &mut p) {
                    if !["EX", "PRXY", "DENS"].contains(&a[1].to_ascii_uppercase().as_str())
                        || int(a[2]).is_none()
                        || real(a[3]).is_none()
                    {
                        p.bad(ln, "MP is 'MP,EX|PRXY|DENS,material,value'");
                    }
                    have_mp.insert(a[1].to_ascii_uppercase());
                }
            }
            "SECTYPE" => {
                if argc(3, &mut p)
                    && (int(a[1]).is_none()
                        || !a[2].eq_ignore_ascii_case("BEAM")
                        || !a[3].eq_ignore_ascii_case("RECT"))
                {
                    p.bad(ln, "SECTYPE is 'SECTYPE,1,BEAM,RECT'");
                }
                have_sec = true;
            }
            "SECDATA" => {
                if !have_sec {
                    p.bad(ln, "SECDATA before SECTYPE");
                }
                if argc(2, &mut p) && !a[1..].iter().all(|x| real(x).is_some()) {
                    p.bad(ln, "SECDATA takes two numbers");
                }
            }
            "N" => {
                if !in_prep {
                    p.bad(ln, "N outside /PREP7");
                }
                if argc(4, &mut p) {
                    match (int(a[1]), real(a[2]), real(a[3]), real(a[4])) {
                        (Some(id), Some(x), Some(y), Some(z)) => {
                            if !file_nodes.insert(id) {
                                p.bad(ln, format!("duplicate node id {id}"));
                            }
                            p.nodes.insert(id, [x, y, z]);
                        }
                        _ => p.bad(ln, "N is 'N,id,x,y,z'"),
                    }
                }
            }
            "E" => {
                if !have_et {
                    p.bad(ln, "E before ET");
                }
                if !have_sec {
                    p.bad(ln, "E before SECTYPE");
                }
                if !["EX", "PRXY", "DENS"].iter().all(|k| have_mp.contains(*k)) {
                    p.bad(ln, "E before the material (MP EX, PRXY, DENS)");
                }
                elems += 1;
                if argc(2, &mut p) {
                    for x in &a[1..] {
                        match int(x) {
                            Some(id) if file_nodes.contains(&id) => {}
                            _ => p.bad(
                                ln,
                                format!("E refers to node '{x}' which is not defined by N"),
                            ),
                        }
                    }
                }
            }
            "D" => {
                if argc(2, &mut p) {
                    match int(a[1]) {
                        Some(id) if file_nodes.contains(&id) => {}
                        _ => p.bad(
                            ln,
                            format!("D refers to node '{}' which is not defined by N", a[1]),
                        ),
                    }
                    if !a[2].eq_ignore_ascii_case("ALL") {
                        p.bad(ln, "D must constrain ALL");
                    }
                }
            }
            "FDELE" => {
                if argc(2, &mut p)
                    && !(a[1].eq_ignore_ascii_case("ALL") && a[2].eq_ignore_ascii_case("ALL"))
                {
                    p.bad(ln, "FDELE is 'FDELE,ALL,ALL'");
                }
            }
            "F" => {
                if !in_solu {
                    p.bad(ln, "F outside /SOLU");
                }
                if argc(3, &mut p) {
                    let dof = match a[2].to_ascii_uppercase().as_str() {
                        "FZ" => Some(3u8),
                        "MX" => Some(4),
                        "MY" => Some(5),
                        _ => None,
                    };
                    match (int(a[1]), dof, real(a[3])) {
                        (Some(id), Some(d), Some(v)) => {
                            if !model_ids.contains(&id) {
                                p.bad(
                                    ln,
                                    format!("F refers to node {id} which is not in the model"),
                                );
                            }
                            // MAPDL replaces a repeated F (FCUM,REPL), it does not add.
                            if pending.insert((id, d), v).is_some() {
                                p.bad(ln, format!("F repeats node {id} {} in one load step; MAPDL keeps only the last", a[2]));
                            }
                        }
                        _ => p.bad(ln, "F is 'F,node,FZ|MX|MY,value'"),
                    }
                }
            }
            "LSWRITE" => {
                if !antype {
                    p.bad(ln, "LSWRITE before ANTYPE");
                }
                if argc(1, &mut p) {
                    lswrites += 1;
                    if int(a[1]) != Some(lswrites) {
                        p.bad(ln, format!("LSWRITE number '{}' must be {lswrites} (load steps are numbered in order)", a[1]));
                    }
                    let mut step = std::mem::take(&mut pending);
                    step_keys.push((ln, step.keys().copied().collect()));
                    step.retain(|_, v| *v != 0.0);
                    p.loads.insert(lswrites, step);
                }
            }
            "LSSOLVE" => {
                if argc(2, &mut p) {
                    match (int(a[1]), int(a[2])) {
                        (Some(f), Some(l2)) => lssolve = Some((ln, f, l2)),
                        _ => p.bad(ln, "LSSOLVE is 'LSSOLVE,first,last'"),
                    }
                }
            }
            "/POST1" => {
                if !check_model || lssolve.is_none() {
                    p.bad(ln, "/POST1 belongs after LSSOLVE in a check model");
                }
                in_solu = false;
                post = Some((ln, BTreeSet::new(), false));
            }
            "*CFOPEN" | "*CFCLOS" | "*DO" | "*ENDDO" | "SET" | "*GET" | "*VWRITE"
                if post.is_none() =>
            {
                p.bad(ln, format!("{cmd} before /POST1"));
            }
            "*CFOPEN" => {
                if argc(2, &mut p) && (a[1] != "alder_reactions" || a[2] != "csv") {
                    p.bad(ln, "*CFOPEN writes alder_reactions.csv");
                }
            }
            "*CFCLOS" => {
                argc(0, &mut p);
            }
            "*DO" => {
                loop_open = true;
                if argc(3, &mut p) && (int(a[2]) != Some(1) || int(a[3]) != Some(lswrites)) {
                    p.bad(ln, "*DO must run over every load step");
                }
            }
            "*ENDDO" => {
                if !loop_open {
                    p.bad(ln, "*ENDDO without *DO");
                }
                loop_open = false;
                argc(0, &mut p);
            }
            "SET" => {
                argc(1, &mut p);
            }
            "*GET" => {
                let root = m.nodes.first().map(|n| n.id);
                if argc(5, &mut p) {
                    if !a[2].eq_ignore_ascii_case("NODE")
                        || int(a[3]) != root
                        || !a[4].eq_ignore_ascii_case("RF")
                    {
                        p.bad(ln, "*GET reads the RF of the root node");
                    } else if let Some(x) = post.as_mut() {
                        x.1.insert(a[5].to_ascii_uppercase());
                    }
                }
            }
            "*VWRITE" => {
                argc(4, &mut p);
                want_format = true;
            }
            _ => p.bad(ln, format!("command '{cmd}' is not one ALDER writes")),
        }
    }
    if loop_open {
        p.bad(text.lines().count().max(1), "*DO has no *ENDDO");
    }
    if check_model {
        match &post {
            Some((_, got, true)) if ["FZ", "MX", "MY"].iter().all(|k| got.contains(*k)) => {}
            _ => p.bad(
                1,
                "the check model must write the root FZ, MX and MY reactions",
            ),
        }
    }
    let all: BTreeSet<(u32, u8)> = step_keys.iter().flat_map(|(_, k)| k.clone()).collect();
    for (ln, keys) in &step_keys {
        if keys != &all {
            p.bad(
                *ln,
                "this load step does not state every node and label the other steps load",
            );
        }
    }
    if !pending.is_empty() {
        p.bad(
            text.lines().count().max(1),
            "F commands after the last LSWRITE are never written to a load step",
        );
    }
    if lswrites as usize != m.sets.len() {
        p.bad(
            1,
            format!(
                "the file has {lswrites} LSWRITE steps, the model {} load sets",
                m.sets.len()
            ),
        );
    }
    if check_model {
        if file_nodes != model_ids {
            p.bad(
                1,
                "the check model's N list differs from the model's node ids",
            );
        }
        if elems + 1 != m.nodes.len() {
            p.bad(
                1,
                format!("{elems} elements for {} nodes of a stick", m.nodes.len()),
            );
        }
        match lssolve {
            Some((_, 1, l)) if l == lswrites => {}
            _ => p.bad(1, "LSSOLVE,1,n must solve every load step written"),
        }
    } else if !file_nodes.is_empty() {
        p.bad(
            1,
            "a load-only file must not define nodes (it is run after your model)",
        );
    }
    p
}

/// CSV: header, 12 fields per row, numbers that parse, a known set id, node ids and coordinates
/// that agree with the model, one row per node per set. Loads and nodes are read back for the round trip.
fn csv_file(m: &NodalLoadModel, text: &str) -> Parsed {
    use crate::csv::{split, HEADER};
    let mut p = Parsed::default();
    let mut lines = text.lines().enumerate();
    match lines.next() {
        Some((_, h)) if h == HEADER => {}
        _ => {
            p.bad(1, format!("the header must be exactly '{HEADER}'"));
            return p;
        }
    }
    let set_ids: BTreeSet<u32> = m.sets.iter().map(|s| s.id).collect();
    let node_ids: BTreeMap<u32, &crate::Node> = m.nodes.iter().map(|n| (n.id, n)).collect();
    let mut seen = BTreeSet::new();
    for (i, l) in lines {
        let ln = i + 1;
        if l.trim().is_empty() {
            continue;
        }
        let Some(f) = split(l) else {
            p.bad(ln, "unbalanced quote");
            continue;
        };
        if f.len() != 12 {
            p.bad(ln, format!("{} fields; a row has 12", f.len()));
            continue;
        }
        let (Ok(set), Ok(node)) = (f[0].parse::<u32>(), f[5].parse::<u32>()) else {
            p.bad(ln, "set_id and node_id must be whole numbers");
            continue;
        };
        let mut v = [0.0f64; 6];
        let mut ok = true;
        for (k, slot) in v.iter_mut().enumerate() {
            match f[6 + k].parse::<f64>() {
                Ok(x) if x.is_finite() => *slot = x,
                _ => {
                    p.bad(ln, format!("'{}' is not a finite number", f[6 + k]));
                    ok = false;
                }
            }
        }
        if !ok {
            continue;
        }
        if !set_ids.contains(&set) {
            p.bad(ln, format!("set {set} is not in the model"));
            continue;
        }
        if f[4] != m.level.name() {
            p.bad(
                ln,
                format!(
                    "level '{}' differs from the model's '{}'",
                    f[4],
                    m.level.name()
                ),
            );
        }
        let Some(n) = node_ids.get(&node) else {
            p.bad(ln, format!("node {node} is not in the model"));
            continue;
        };
        if !(close(v[0], n.x) && close(v[1], n.y) && close(v[2], n.z)) {
            p.bad(ln, format!("node {node} coordinates differ from the model"));
        }
        if !seen.insert((set, node)) {
            p.bad(ln, format!("set {set} node {node} appears twice"));
            continue;
        }
        p.nodes.insert(node, [v[0], v[1], v[2]]);
        for (dof, val) in [(3u8, v[3]), (4, v[4]), (5, v[5])] {
            if val != 0.0 {
                p.loads.entry(set).or_default().insert((node, dof), val);
            }
        }
    }
    if seen.len() != m.sets.len() * m.nodes.len() && p.problems.is_empty() {
        p.bad(
            1,
            format!(
                "{} rows; every node in every set needs one ({} expected)",
                seen.len(),
                m.sets.len() * m.nodes.len()
            ),
        );
    }
    p
}

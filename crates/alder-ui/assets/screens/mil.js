"use strict";
// MIL screen (mockup ui-mockups-avides/22-mil): the MIL-A-886x and JSSG-2006 tools, one sub-tool
// per route #/mil/<tool>. Data: /api/mil/* (src/api/mil.rs), the same numbers as `alder mil-*` and
// `alder jssg`. Field keys are the command's flags without "--".
(() => {
const { el } = ALDER;
const CSS = `
.mil-side a i{font-style:normal;color:var(--acc);font-size:11px}
.mil-side a{display:flex;justify-content:space-between;gap:8px;padding:7px 10px;border-radius:6px;color:var(--dim);text-decoration:none}
.mil-side a:hover{background:var(--hover);color:var(--text)}
.mil-side a[aria-current=page]{background:var(--hover);color:var(--text)}
.mil-form{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:12px 16px;align-items:start}
.mil-form .wide{grid-column:1/-1}
.mil-f label,.mil-f .mil-l{display:block;font-size:12.5px;color:var(--dim);margin-bottom:4px}
.mil-f input[type=text],.mil-f select,.mil-f textarea{width:100%;background:var(--bg);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:8px 10px;font:inherit}
.mil-f textarea{font:12px/1.45 "JetBrains Mono","Cascadia Mono",ui-monospace,monospace;resize:vertical}
.mil-f [aria-invalid=true]{border-color:var(--bad)}
.mil-f .mil-check{display:flex;gap:8px;align-items:center;color:var(--text);padding:8px 0;margin:0}
.mil-e{color:var(--bad);font-size:12px;margin-top:3px;white-space:pre-wrap}
.mil-go{align-self:end}.mil-go button{width:100%;padding:8px 14px}
.mil-go.mil-two{display:flex;gap:8px}
.mil-file{display:flex;gap:10px;flex-wrap:wrap;align-items:center;margin-bottom:6px}
.mil-file input{color:var(--dim);font:inherit;max-width:100%}
.mil-out{display:flex;flex-direction:column;gap:14px}
.mil-tw{overflow-x:auto}
.mil-tw tbody tr{cursor:default}
.mil-r{text-align:right}
.mil-note{color:var(--dim);font-size:12px;min-width:220px}
.mil-out ul{margin:6px 0 0 18px}
.mil-dl{display:flex;gap:8px;flex-wrap:wrap}
@media (max-width:1200px){
 #side:has(.mil-side){order:-1;border-top:0;border-bottom:1px solid var(--border);padding:8px 14px}
 .mil-side .mil-g{display:flex;flex-wrap:wrap;gap:2px;align-items:center}
 .mil-side .sec-t{margin:0 8px 0 0;min-width:130px}
}
`;

const num = (k, label, ph, extra) => Object.assign({k, label, type: "num", ph: ph === undefined ? "optional" : ph}, extra);
const pick = (k, label, options) => ({k, label, type: "select", options});
const tick = (k, label) => ({k, label, type: "check"});
const file = (k, label, example, accept, ph, extra) => Object.assign({k, label, type: "file", example, accept, ph}, extra);
const lines = (k, label, ph) => ({k, label, type: "lines", ph});
const LANDING = [["cb-a", "cb-a: carrier, 3.11.2(a)"], ["cb-bc", "cb-bc: carrier, 3.11.2(b)(c)"], ["cb-d", "cb-d: carrier, 3.11.2(d)"],
  ["flared", "flared field landing"], ["lbt", "lbt: land-based trainer"], ["stol", "stol"]];
const SKID = [["", "Wheel (no drag)"], [true, "Skid or pad (drag 0.4)"]];
const CSV = ".csv,.txt,text/csv", TOML = ".toml,text/plain";

const TOOLS = {
  ground: {name: "Ground handling", title: "Ground handling loads", project: true,
    sub: "MIL-A-8863C(AS), Navy version. Braked and reverse rolls, turning, pivoting, taxiing, towing, jacking and hoisting. Limit loads.",
    fields: [num("landing-kg", "Landing design mass, kg", "from the project"),
      lines("jack-point", "Other jack points (one per line: name=static load in N)", "tail=4000")]},
  gear: {name: "Gear & carrier", title: "Gear & carrier loads", project: true,
    sub: "MIL-A-8863C(AS), Navy version. Taxi-in, drift landing, arrested runs, catapult holdback, flat tire. Limit loads.",
    fields: [num("n-ground", "Ground load factor n"), num("steering-torque-nm", "Steering torque, N·m"),
      num("hook-n", "Arresting hook force, N"), pick("carrier", "Carrier based", [["", "No"], [true, "Yes"]]),
      num("thrust-n", "Thrust, N"), num("holdback-deg", "Holdback angle, deg"), num("tow-n", "Tow force, N"),
      num("primary-mission-kg", "Primary mission mass, kg"), num("hook-radius-m", "Hook radius, m"),
      num("thrust-cold-n", "Thrust per engine at −60 F, N"), num("hook-z-m", "Hook height z, m"),
      num("bumper-x-m", "Tail bumper x (aft), m"), num("bumper-z-m", "Tail bumper z (up), m"), pick("bumper-skid", "Tail bumper type", SKID)]},
  field: {name: "Field roughness", title: "Field roughness", project: true,
    sub: "MIL-A-8863C(AS), Navy version. Figure 1 bump heights; with your stiffness values, an estimate of the gear response on take-off, roll-out and obstructions.",
    fields: [pick("type", "Airplane type (3.9)", [["", "Not given: all field classes"], ["cb", "cb"], ["lb", "lb"], ["lbt", "lbt"], ["stol", "stol"], ["ski", "ski"]]),
      num("max-speed-ms", "Maximum ground speed, m/s"), num("tire-k-npm", "Tire stiffness, N/m"), num("strut-k-npm", "Strut stiffness, N/m"),
      num("strut-c-nspm", "Strut damping, N·s/m"), num("stroke-time-s", "Compression stroke time, s"),
      num("skew-deg", "Skew angles, deg (comma separated)", "0, 45")]},
  landing: {name: "Sink speed", title: "Design sinking speed",
    sub: "MIL-A-8863C(AS) Table I, Navy version, clause 3.11.3.1.",
    fields: [pick("type", "Landing type", [["", "Choose…"], ...LANDING]), num("vpa-kn", "Power approach speed VPA, kn", "required")]},
  supplement: {name: "Supplementary", title: "Supplementary cases",
    sub: "MIL-A-8863C(AS), Navy version. Servicing variations, free-flight and barricade engagement, tail bumper landing, occupant load factor. All values are yours.",
    fields: [num("strut-pa", "Strut pressure, fully extended, Pa"), num("oil", "Oil volume, any unit"), num("tire-pa", "Tire pressure, Pa"),
      num("vpa-kn", "Power approach speed VPA, kn"), num("barricade-drag-n", "Barricade drag, N"),
      num("bumper-landing-n", "Tail bumper vertical load, N"), pick("bumper-skid", "Tail bumper type", SKID),
      num("seat-g", "Seat peak vertical load factor, g")]},
  spectrum: {name: "Fatigue spectrum", title: "Fatigue usage spectrum",
    sub: "MIL-A-8866C(AS), Navy version. Cycles per service life from your usage counts and maneuver exceedances. A usage spectrum, not a fatigue life.",
    fields: [num("landings", "Landings per service life", "0"), pick("kind", "Landing kind", [["", "Non-flared"], ["flared", "Flared"]]),
      num("vv-fps", "Mean sinking speed, ft/s"), num("sigma-fps", "Sinking speed sigma, ft/s"),
      pick("type", "Landing type (sinking speed from Table I)", [["", "Not used"], ...LANDING]), num("vpa-kn", "Power approach speed VPA, kn"),
      num("taxi-runs", "Taxi runs", "0"), num("catapults", "Catapult take-offs", "0"), num("arrestments", "Arrestments", "0"),
      num("touch-and-go", "Touch-and-go landings", "0"), num("gag-cycles", "Ground-air-ground cycles", "0"),
      num("vh-fraction", "Fraction of life at VH, sea level (0 to 1)"), tick("transport", "Large transport (3.8 pressurization)"),
      file("exceedance", "Maneuver exceedance table (CSV: nz, exceedances per 1000 flight hours)", "exceedance", ".csv,.txt,text/csv", "1.5, 100000"),
      num("life-hours", "Service life, flight hours", "needed with a table"), tick("sequence-csv", "Build the flight sequence CSV"),
      num("flight-hours", "Mean flight length, hours", "needed for the sequence"), num("seed", "Random seed", "1")]},
  flutter: {name: "Flutter boundary", title: "Flutter margin boundary",
    sub: "MIL-A-8870C(AS), Navy version. The required boundary from your VL/ML envelope, checked against flutter results you add. ALDER computes no flutter.",
    fields: [file("envelope", "Envelope (CSV: label, altitude_m, mach, then optional flutter_eas_mps, flutter_mach, damping_g)", "flutter", ".csv,.txt,text/csv", "SL, 0, 0.80"),
      num("aeroacoustic-pa", "Aeroacoustic pressure, Pa"), num("vibro-hours", "Vibroacoustic exposure, h")]},
  balance: {name: "Balance weights", title: "Balance-weight design loads",
    sub: "MIL-A-8870C(AS), Navy version, clause 3.2.1.1.1.",
    fields: [num("mass-kg", "Balance-weight mass, kg", "required"), num("mode-hz", "Highest flutter-mode frequency, Hz")]},
  check: {name: "Record checks", title: "Record checks",
    sub: "Compares flutter, freeplay and fatigue numbers you computed elsewhere with the MIL-A-8870C(AS) and MIL-A-8866C(AS) limits.",
    fields: [num("vl", "Limit speed VL, m/s EAS"), num("vflutter", "Flutter speed, m/s EAS"), num("g", "Damping coefficient g"),
      num("gain-db", "Gain margin, dB"), num("phase-deg", "Phase margin, deg"),
      pick("surface", "Control surface (freeplay)", [["", "Not checked"], ["te-outboard", "Trailing edge, outboard"], ["te-mid", "Trailing edge, mid span"],
        ["te-inboard", "Trailing edge, inboard"], ["all-movable", "All-movable surface"], ["tab-short", "Tab, short span"], ["tab-long", "Tab, long span"],
        ["le-flap", "Leading edge flap"], ["wing-fold", "Wing fold"]]),
      num("freeplay-deg", "Total freeplay, deg"), num("service-life", "Service life, h"), num("analysis-life", "Analysis life, h"), num("test-life", "Full-scale test life, h")]},
  translate: {name: "Vertical translation", title: "Vertical translation", project: true,
    sub: "MIL-A-8861B(AS), Navy version, clause 3.2.2.2. Direct lift control or thrust vectoring at VS1, VA and VH for every loading condition. ESTIMATE.",
    fields: [pick("mil-class", "Airplane class (Table I)", [["", "Choose…"], ["VF", "VF / VA: fighter, attack"], ["VT", "VT: trainer"], ["VO", "VO: observation"],
        ["VU", "VU: utility"], ["VS", "VS: antisubmarine"], ["VP", "VW / VR / VP: patrol"]]),
      num("mil-basic-kg", "Basic flight design gross weight, kg", "not given: no n·W rule"),
      num("dlc-dcl", "Upward DLC ΔCL"), num("dlc-dcl-down", "Downward DLC ΔCL (negative)"), num("dlc-x-m", "DLC station x, m", "needed with DLC"),
      num("tvc-n", "Upward TVC thrust, N"), num("tvc-down-n", "Downward TVC thrust (negative), N"), num("tvc-x-m", "TVC station x, m", "needed with TVC"),
      num("ramp-s", "Application time, s", "0.5")]},
  crack: {name: "Crack growth", title: "Crack growth (damage tolerance)",
    sub: "MIL-A-8866C(AS), Navy version, clause 3.4, metals. Linear elastic crack growth from your material data. Give a stress spectrum, or a maneuver sequence with a stress per g. ESTIMATE.",
    fields: [file("case", "Crack case (TOML: material, initial flaw, residual strength stress)", "crack-case", TOML, "[material]"),
      file("spectrum", "Stress spectrum of one lifetime (CSV: min_mpa, max_mpa, cycles)", "crack-spectrum", CSV, "min_mpa,max_mpa,cycles"),
      file("sequence", "Maneuver sequence instead of a spectrum (CSV: flight, event, nz)", "crack-sequence", CSV, "flight,event,nz", {max: 16}),
      num("stress-per-g-mpa", "Stress per g in MPa", "with a sequence"), num("stress-per-g-ksi", "Stress per g in ksi", "or in ksi"),
      num("ground-stress-mpa", "Ground stress in MPa", "with a sequence"), num("ground-stress-ksi", "Ground stress in ksi", "or in ksi"),
      num("max-lifetimes", "Lifetimes to run", "20")]},
  divergence: {name: "Divergence", title: "Torsional divergence",
    sub: "MIL-A-8870C(AS), Navy version, clauses 3.1.1a and 4.2.1.2. Strip theory for an unswept or aft-swept wing against 1.15 VL. ESTIMATE.",
    fields: [file("wing", "Wing (TOML: lift slope, VL, spanwise stations)", "divergence", TOML, "name = \"My wing\"")]},
  stores: {name: "Store carriage", title: "Store carriage configurations",
    sub: "MIL-A-8870C(AS), Navy version, clause 3.2.1.2. Lists the carriage configurations and checks the flutter speed and damping you computed for each.",
    fields: [file("stores", "Stores (TOML: stores, loadouts, stations)", "stores", TOML, "limit_speed_with_stores_eas_mps = 270", {max: 4}),
      file("results", "Your flutter results, optional (CSV: config_id, flutter_eas_mps, damping_g)", "stores-results", CSV, "config_id,flutter_eas_mps,damping_g", {max: 8}),
      num("max", "Most configurations to list", "5000")]},
  exposure: {name: "Exposure times", title: "Vibroacoustic exposure times",
    sub: "MIL-A-8870C(AS), Navy version, clause 3.1.2.1, with the scatter factor 2 of 3.1.2.2b.",
    fields: [num("flight-hours", "Service life, flight hours", "required"), num("catapults", "Catapult launches", "required, 0 if none"),
      num("jbd", "Waits behind a raised JBD", "one per catapult launch"),
      lines("condition", "Flight conditions (one per line: name=hours)", "low level=600")]},
  sonic: {name: "Sonic fatigue", title: "Sonic fatigue of a panel",
    sub: "MIL-A-8870C(AS), Navy version: the 3.1.2.1 exposure and 3.1.2.2 factors on one panel mode. The response and damage method is ALDER's. ESTIMATE.",
    fields: [file("panel", "Panel (TOML: panel, S-N curve, levels per condition)", "sonic", TOML, "flight_hours = 6000")]},
  jssg: {name: "JSSG-2006", title: "JSSG-2006 program record",
    sub: "Records the blanks you filled from your program specification and the landing attitude combinations. ALDER holds no JSSG values.",
    fields: [file("program", "Program file (TOML)", "jssg", ".toml,text/plain", "program = \"My program\"")]},
};

// Values typed so far, per tool, kept while the app runs.
const saved = {};

const NUMERIC = new Set(["kn", "f0", "f1", "f2", "f3", "f4", "exp", "sci", "pct", "row"]);
function fmt(kind, v, row) {
  if (v === null || v === undefined) return "-";
  if (kind === "row") return fmt(row.kind, v, row);
  if (kind === "pass") return v === true ? el("span", {class: "pill g"}, "PASS") : v === false ? el("span", {class: "pill b"}, "FAIL") : String(v);
  if (typeof v !== "number") return String(v);
  if (kind === "exp") return v.toExponential(0);
  if (kind === "sci") return v.toExponential(4);
  if (kind === "pct") return (v * 100).toFixed(1) + " %";
  const d = kind === "kn" ? 1 : +(kind[1] || 0);
  return (kind === "kn" ? v / 1000 : v).toFixed(d).replace(/^-(?=0(\.0+)?$)/, "");
}
const unit = c => c.kind === "kn" ? " kN" : "";

function csv(t) {
  const cell = v => {
    let s = v === null || v === undefined ? "" : String(v);
    if (typeof v === "string" && /^[=@]/.test(s)) s = "'" + s;
    return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s;
  };
  // The file keeps the raw values: newtons where the screen shows kN, fractions where it shows %.
  const head = t.columns.map(c => cell(c.label + (c.kind === "kn" ? " N" : c.kind === "pct" ? " (fraction)" : "")));
  const rows = t.rows.map(r => t.columns.map(c => cell(c.kind === "pass" && typeof r[c.key] === "boolean" ? (r[c.key] ? "PASS" : "FAIL") : r[c.key])).join(","));
  return [head.join(","), ...rows].join("\n") + "\n";
}
function save(name, type, text) {
  const url = URL.createObjectURL(new Blob([text], {type}));
  const a = el("a", {href: url, download: name});
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function tableCard(tool, t, say) {
  const right = c => NUMERIC.has(c.kind) ? "mil-r" : "";
  return el("section", {class: "card", "aria-label": t.title},
    el("h3", {}, el("span", {}, t.title),
      el("button", {type: "button", "aria-label": "Download CSV: " + t.title, onclick: () => save(`mil-${tool}-${t.id}.csv`, "text/csv", csv(t))}, "Download CSV")),
    el("div", {class: "mil-tw", tabindex: "0", role: "region", "aria-label": t.title + " table"}, el("table", {},
      el("thead", {}, el("tr", {}, t.columns.map(c => el("th", {class: right(c), scope: "col"}, c.label + unit(c))))),
      el("tbody", {}, t.rows.map(r => el("tr", {}, t.columns.map(c =>
        el("td", {class: c.kind === "note" ? "mil-note" : right(c) ? "mono mil-r" : ""},
          c.kind === "note" ? say(r[c.key] || "") : fmt(c.kind, r[c.key], r)))))))));
}

function box(kind, title, text, extra) {
  return el("div", {class: "card", role: kind === "error" ? "alert" : "status"}, el("b", {}, title), el("div", {class: "sub"}, text), extra);
}
function issues(list, say) {
  const items = list.map(i => el("div", {class: "banner " + (i.severity === "error" ? "e" : "w"), role: i.severity === "error" ? "alert" : "note"},
    el("b", {}, (i.severity === "error" ? "Error" : "Warning") + (i.path ? " · " + i.path : "") + ": "), say(`${i.message} ${i.action || ""}`)));
  if (list.length > 2 && list.every(i => i.severity !== "error")) return [el("details", {class: "card"}, el("summary", {}, `${list.length} warnings`), ...items)];
  return items;
}

function results(tool, d, say) {
  const out = [];
  if (d.summary.length) out.push(el("div", {role: "status"}, d.summary.map(s => el("div", {}, say(s)))));
  if (d.downloads.length) out.push(el("div", {class: "mil-dl"}, d.downloads.map(f =>
    el("button", {type: "button", onclick: () => save(f.name, f.type, f.text)}, f.label))));
  out.push(...d.tables.map(t => tableCard(tool, t, say)));
  if (d.skipped.length) out.push(el("div", {class: "banner w mil-skipped", role: "note"}, el("b", {}, "Not computed or assumed because a box is blank:"),
    el("ul", {}, d.skipped.map(s => el("li", {}, say(s))))));
  out.push(...issues(d.warnings, say));
  if (d.notes.length) out.push(el("details", {class: "card", open: d.notes.length <= 4}, el("summary", {}, `Assumptions and notes (${d.notes.length})`),
    el("ul", {}, d.notes.map(n => el("li", {}, say(n))))));
  return out;
}

// One labelled control. `values` holds what was typed, by key.
function control(ctx, f, values) {
  const id = "mil-" + f.k, eid = id + "-e";
  const error = el("div", {id: eid, class: "mil-e"});
  let input, node;
  if (f.type === "check") {
    input = el("input", {id, type: "checkbox", "aria-describedby": eid, onchange: () => { values[f.k] = input.checked; }});
    input.checked = !!values[f.k];
    node = el("div", {class: "mil-f mil-go"}, el("label", {class: "mil-check", for: id}, input, f.label), error);
  } else if (f.type === "select") {
    input = el("select", {id, "aria-describedby": eid, onchange: () => { values[f.k] = input.value; }},
      f.options.map(([v, label]) => el("option", {value: String(v)}, label)));
    input.value = values[f.k] || "";
    node = el("div", {class: "mil-f"}, el("label", {for: id}, f.label), input, error);
  } else if (f.type === "file") {
    const hint = "Paste the file here, e.g. " + f.ph, max = f.max || 1;
    input = el("textarea", {id, rows: "8", spellcheck: "false", placeholder: hint, "aria-describedby": eid,
      oninput: () => { values[f.k] = input.value; delete values[f.k + "-name"]; }});
    // A large file is kept but not put in the text box, which would make the page crawl.
    const show = () => {
      const text = values[f.k] || "", big = text.length > 200000;
      input.value = big ? "" : text;
      input.placeholder = big ? `“${values[f.k + "-name"]}” is loaded (${text.trimEnd().split("\n").length} lines, too long to show). Type or paste here to replace it.` : hint;
    };
    show();
    const put = (text, name) => { values[f.k] = text; values[f.k + "-name"] = name; show(); input.removeAttribute("aria-invalid"); error.textContent = ""; };
    const chooser = el("input", {type: "file", accept: f.accept, "aria-label": "Choose a file for: " + f.label, onchange: async () => {
      const x = chooser.files[0];
      if (!x) return;
      if (x.size > max * 1024 * 1024) { error.textContent = `That file is larger than ${max} MB. Choose a smaller one, or use the command line.`; return; }
      try { put(await x.text(), x.name); } catch (e) { error.textContent = "Could not read the file. Choose it again, or paste its text."; }
    }});
    const example = el("button", {type: "button", id: id + "-example", onclick: async () => {
      try { const x = await ctx.get("api/mil/example/" + f.example); put(x.text, x.name); }
      catch (e) { error.textContent = "Could not load the example: " + e.message; }
    }}, "Load example");
    node = el("div", {class: "mil-f wide"}, el("label", {for: id}, f.label), el("div", {class: "mil-file"}, chooser, example,
      el("span", {class: "sub"}, "Examples are SYNTHETIC: made-up numbers.")), input, error);
  } else if (f.type === "lines") {
    input = el("textarea", {id, rows: "4", spellcheck: "false", placeholder: "e.g. " + f.ph, "aria-describedby": eid,
      oninput: () => { values[f.k] = input.value; }});
    input.value = values[f.k] || "";
    node = el("div", {class: "mil-f wide"}, el("label", {for: id}, f.label), input, error);
  } else {
    input = el("input", {id, type: "text", inputmode: f.k === "skew-deg" ? "text" : "decimal", autocomplete: "off", placeholder: f.ph, "aria-describedby": eid,
      oninput: () => { values[f.k] = input.value; }});
    input.value = values[f.k] || "";
    node = el("div", {class: "mil-f"}, el("label", {for: id}, f.label), input, error);
  }
  return {f, node, input, error};
}

// What the form holds, as the Analyses screen (and the report) takes it.
function reportRequest(analysis, values) {
  const v = {}, files = {};
  for (const f of analysis.fields) {
    const x = values[f.key];
    if (f.type === "file") { if (x && x.trim()) files[f.key] = {name: values[f.key + "-name"] || "", text: x}; }
    else if (f.type === "switch") { if (x === true || x === "true") v[f.key] = true; }
    else if (x && String(x).trim()) v[f.key] = f.key === "skew-deg" ? String(x).split(/[,;\s]+/).filter(Boolean).join("\n") : String(x).trim();
  }
  return {command: analysis.command, values: v, files};
}

function form(ctx, id, tool, values, out, analysis, side) {
  const controls = tool.fields.map(f => control(ctx, f, values));
  const names = Object.fromEntries(tool.fields.map(f => [f.k, f.label.split(/,| \(/)[0]]));
  // alder-core messages name command-line flags; show the box labels instead.
  const say = s => String(s).replace(/\b([Pp])ass (?=--)/g, (m, p) => p === "P" ? "Fill in " : "fill in ")
    .replace(/--condition <name>=<hours>/g, "a line name=hours under Flight conditions")
    .replace(/alder mil-spectrum --sequence-csv/g, "the Fatigue spectrum tool")
    .replace(/--([a-z][a-z-]*)( <[^>]*>)?/g, (m, k) => names[k] ? "“" + names[k] + "”" : m)
    .replace(/`?alder mil-([a-z]+)`?/g, (m, k) => TOOLS[k] ? "the " + TOOLS[k].name + " tool" : m).replace(/`/g, "");
  const go = el("button", {type: "submit", class: "primary", id: "mil-run"}, "Compute");
  const optional = tool.fields.some(f => f.ph === "optional");
  const added = el("div", {class: "sub", role: "status", style: "margin-top:8px"});
  const mark = c => { if (c) { c.input.setAttribute("aria-invalid", "true"); c.input.focus(); } return c; };
  const add = analysis ? el("button", {type: "button", id: "mil-add", onclick: async () => {
    for (const c of controls) { c.input.removeAttribute("aria-invalid"); c.error.textContent = ""; }
    add.disabled = true;
    added.textContent = "Computing…";
    try {
      const {d, added: ok} = await ALDER.analyses.addToReport(ctx, analysis, reportRequest(analysis, values));
      if (ok) { added.textContent = "Added to the report. Manage the list on the Report & FEA screen."; side(); }
      else if (d.state === "bad_input") {
        const c = mark(controls.find(x => x.f.k === d.field));
        if (c) c.error.textContent = say(d.error);
        added.textContent = "Not added: " + say(d.error);
      } else if (d.state === "empty") added.textContent = "Not added: open a project first.";
      else added.textContent = "Not added: " + say((d.analyses.find(a => a.not_computed) || {}).not_computed || "it did not compute.");
    } catch (e) { added.textContent = "Not added: " + say(e.message); }
    add.disabled = false;
  }}, "Add to report") : null;
  return el("form", {class: "card", novalidate: true, onsubmit: async e => {
    e.preventDefault();
    for (const c of controls) { c.input.removeAttribute("aria-invalid"); c.error.textContent = ""; }
    const body = {};
    for (const c of controls) {
      const v = values[c.f.k];
      if (c.f.type === "check") { if (v) body[c.f.k] = true; }
      else if (c.f.type === "select") { if (v) body[c.f.k] = v === "true" ? true : v; }
      else if (v && v.trim()) body[c.f.k] = v;
      if (c.f.type === "file" && values[c.f.k + "-name"]) body[c.f.k + "-name"] = values[c.f.k + "-name"];
    }
    go.disabled = true;
    out.replaceChildren(box("loading", "Computing…", "Running the calculation."));
    let d;
    try { d = await ctx.post("api/mil/" + id, body); }
    catch (err) { return out.replaceChildren(box("error", "This did not compute.", say(err.message))); }
    finally { go.disabled = false; }
    if (!out.isConnected) return;
    if (d.state === "bad_input") {
      const c = controls.find(x => x.f.k === d.field);
      if (!c) return out.replaceChildren(el("div", {class: "banner e", role: "alert"}, say(d.error)));
      c.input.setAttribute("aria-invalid", "true");
      c.error.textContent = say(d.error);
      out.replaceChildren(el("div", {class: "banner e", role: "alert"}, "Nothing was computed. Check “" + names[c.f.k] + "”: " + say(d.error)));
      return c.input.focus();
    }
    if (d.state === "empty") return out.replaceChildren(noProject());
    if (d.state === "invalid") return out.replaceChildren(box("error", "The project cannot be used for this tool.", "Fix these on the Project screen or in the contract file, then compute again."), ...issues(d.issues, say));
    out.replaceChildren(...results(id, d, say));
  }}, el("div", {class: "mil-form"}, controls.map(c => c.node), el("div", {class: "mil-go mil-two"}, go, add)), added,
    optional ? el("div", {class: "sub", style: "margin-top:10px"}, "A blank optional box skips the cases that need it, and the note below says which.") : null);
}

function noProject() {
  return box("empty", "No project is open.", "This tool reads the open project. Open one from the Welcome screen, then come back here.",
    el("a", {href: "#/welcome"}, "Go to Welcome"));
}

// Every MIL, JSSG and record command of the Analyses list. Its page here is the command without
// "mil-"; the ones in TOOLS have their own form, the rest use the Analyses form.
const isMil = t => t.group.startsWith("MIL ") || t.group === "Records";
const slug = command => command.replace(/^mil-/, "");

function nav(ctx, list, id) {
  const inReport = new Set(ALDER.reportList.get().map(r => r.command));
  const groups = [...new Set(list.map(t => t.group))];
  const top = ctx.side.scrollTop;
  ctx.side.replaceChildren(el("nav", {class: "mil-side", "aria-label": "MIL tools"}, groups.map(g => {
    const title = g.replace(/^MIL /, "");
    return el("div", {class: "mil-g"}, el("div", {class: "sec-t"}, title[0].toUpperCase() + title.slice(1)),
      list.filter(t => t.group === g).map(t => {
        const s = slug(t.command);
        return el("a", {href: "#/mil/" + s, "aria-current": s === id ? "page" : false}, (TOOLS[s] || t).name,
          inReport.has(t.command) ? el("i", {title: "In the report"}, "report") : null);
      }));
  })));
  ctx.side.scrollTop = top;
}

function bespoke(ctx, id, analysis, side) {
  const tool = TOOLS[id], values = saved[id] || (saved[id] = {});
  document.title = "ALDER · " + tool.title;
  const out = el("div", {class: "mil-out", "aria-live": "polite"});
  const body = el("div", {class: "mil-out"});
  ctx.main.replaceChildren(el("div", {}, el("h1", {tabindex: "-1", id: "h"}, tool.title), el("div", {class: "sub"}, tool.sub)), body, out);
  const ready = () => {
    body.replaceChildren(form(ctx, id, tool, values, out, analysis, side));
    out.replaceChildren(box("empty", "No results yet.", "Fill in the inputs and press Compute."));
  };
  if (!tool.project) return ready();
  body.replaceChildren(box("loading", "Reading the project…", "Checking the contract."));
  ctx.get("api/mil/project").then(d => {
    if (!body.isConnected) return;
    if (d.state === "empty") return body.replaceChildren(noProject());
    if (d.state === "invalid") return body.replaceChildren(box("error", "The project has errors, so this tool cannot run.", "Fix these on the Project screen or in the contract file."), ...issues(d.issues, s => s));
    ready();
  }, e => body.replaceChildren(box("error", "Could not read the project.", e.message)));
}

ALDER.register("mil", {
  title: "MIL",
  async render(ctx) {
    if (!document.getElementById("mil-css")) document.head.append(el("style", {id: "mil-css"}, CSS));
    ALDER.analyses.style();
    const hash = location.hash;
    let list;
    try { list = (await ALDER.analyses.load(ctx)).filter(isMil); }
    catch (e) { return ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "MIL"), box("error", "Could not load the MIL tools.", e.message)); }
    // The list takes a moment the first time: a newer page may have been asked for since.
    if (ALDER.route() !== "mil" || location.hash !== hash) return;
    const asked = (hash.match(/^#\/mil\/([^?]+)/) || [])[1];
    const found = list.find(t => slug(t.command) === (asked || "ground"));
    const id = found ? slug(found.command) : "";
    const side = () => nav(ctx, list, id);
    side();
    const current = ctx.side.querySelector("[aria-current=page]");
    if (current) current.scrollIntoView({block: "nearest"});
    if (!found) {
      document.title = "ALDER · MIL";
      ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "MIL"),
        box("error", `There is no MIL tool “${asked}”.`, "Choose one from the list."));
    } else if (Object.hasOwn(TOOLS, id)) bespoke(ctx, id, found, side);
    else {
      document.title = "ALDER · " + found.name;
      ALDER.analyses.screen(ctx, found, side);
    }
    const h = document.getElementById("h"); if (h) h.focus({preventScroll: true});
  },
});
})();

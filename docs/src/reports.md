# Technical report export

*Status: available. V-n is included automatically; component loads fill in as they land.*

`alder report` writes a full technical report for one run, laid out like a NASA technical report
and in the same style AVIDES uses for its design-review packages (cover, report documentation page,
contents, numbered sections, appendices).

```console
$ alder report examples/light_twin_far23.toml --out report
$ alder report my_aircraft.toml --results results.json --out report --format pdf,html --author "A. Name" --date "2026-12-13"
```

`--format` takes `md`, `html`, `pdf`, `xlsx`, `csv`, `json`, `tex` or `all` (the default). Files written:

| File | Contents |
|---|---|
| `alder_report.pdf` | The full report, A4, vector charts, contents with page numbers |
| `alder_report.html` | The same, one self-contained page with inline SVG charts |
| `alder_report.md` and `figures/*.svg` | Markdown with linked figures |
| `alder_report.xlsx` | A Cover sheet, one sheet per table, and a Figures sheet with the chart data |
| `alder_report_tables.csv` | Every table in long form: `table_id, caption, row, column, value` |
| `alder_report.json` | The whole report as data |
| `alder_report.tex` | LaTeX `article` source. Figures are the `figures/*.svg` files (written alongside), included with the `svg` package, which needs Inkscape: compile with `pdflatex --shell-escape`. The source is generated and tested for balance and escaping, but was not compiled in CI |
| `alder_report_results.json` | The load results the report used (V-n, cases, every station of every case, root breakdown, further analyses, methods). Feed it back with `--results` to rebuild the same report |
| `alder_report_manifest.json` | The run manifest (inputs SHA-256, versions, one record per result with its source) |

The report has no timestamp. Identical inputs give byte-identical output in every format. The date
and author are blank placeholders unless you pass `--date` and `--author`.

![Cover and report documentation page of the example report](images/report-cover.png)

*Cover and report documentation page (example aircraft, estimated inputs).*

![A V-n page of the example report](images/report-vn.png)

*A V-n page: figure, points and clauses.*

## Contracts without a certification basis

With `cert_basis = "none"` no regulation supplies the limit load factors. Give them with the flags of `alder vn`, either your own or MIL-A-8861B(AS) Table I:

```console
$ alder report my_aircraft.toml --out report --n-pos 3.8 --n-neg -1.5 --ude-vc 50 --ude-vd 25
$ alder report my_aircraft.toml --out report --mil-class VU --mil-basic-kg 1800
```

`--n-pos` and `--n-neg` go together; `--n-vd-neg`, `--ude-vc` and `--ude-vd` are optional. `--mil-basic-kg` is the basic flight design gross weight (default MTOW). The two sets cannot be mixed. The report states the limits and their source on the cover, in Section 3 and in Section 5, records them in the manifest, and cites "user-defined" or the MIL-A-8861B(AS) clause on each case. The MIL choice is the Navy (AS) version, with Table I speeds VH = VC and VL = VD. Without either set, nothing is assumed: the V-n and load sections say "Pending. Not computed". `alder fea` takes the same flags. Component loads that exist for civil bases only (the tail, for one) are left out.

## Sections

1. **Introduction**: background, purpose, scope, how the report is organised.
2. **Governing equations and methods**: each equation with its source and verification status.
3. **Assumptions and limitations**: the report's own, plus those each load method reported, plus
   those that follow from this aircraft's inputs.
4. **Aircraft description and input data**: aircraft, surfaces, mass, propulsion, gear, materials, and the [weight and balance](weight-balance.md) results of `alder wb`: every loading condition with mass, zero fuel mass, CG, percent MAC, inertias and the envelope check, the envelope limits and chart, the CG travel as fuel burns, the critical mass cases, the variable items carried, and the wing and fuselage mass distributions.
5. **Certification basis and design speeds**, with the validation findings.
6. **Load cases and clause citations**.
7. **V-n diagram**.
8. **Component loads**: shear, bending moment and torque along each component, per case. The wing and, when the contract has a `[fuselage]` section, the fuselage (station axis: x from the nose; `eta` is the fraction of the length) are included automatically. With more than six cases the wing has a table of root loads by case; the fuselage, which has no root, has the largest loads along its length by case, each with the x where it acts.
9. **Critical-case tables**: the largest magnitude per component and quantity, limit and ultimate.
10. **Wing box margins of safety (preliminary sizing)**: when the contract has a `[wing_box]` section ([Wing box margins](box.md)), the lowest margin at each box section, every margin check with its stress, allowable and governing case, negative margins, warnings and the method's assumptions. Tail boxes add their own tables to the same section. Without a wing box the section says "Pending. Not computed". It is labelled preliminary sizing, not a stress substantiation, and its equations E-B1 to E-B11 carry their verification status: plate buckling, shear buckling, the compression-shear interaction, Gerard's stringer crippling, the Johnson parabola, the stringer column, the joint stresses and the beam-theory equations are compared with printed pages of NACA TN 2661, TN 3781 and TN 3784, NASA TM X-73305 and X-73306 and 14 CFR; the joint shear-out form is noted as not verified.
11. **Dynamic gust response**: the flexible discrete gust of 25.341(a) when the contract has `[[flexible]]` modes; otherwise the section says it is pending.
12. **Other load analyses**: the Part 23 and 25 commands (`tail`, `flaps`, `controls`, `pitch`, `ground`, the cabin results of `fuselage`, `truss`, `residual`, `water`, `engine`, `roll`, `highlift`, `fuel`, `appendix-a`, `special`, `yaw`, `gust`, `turbulence`), run automatically when the contract has what each needs. `yaw` here is the 25.353 rudder reversal, whose loads are **ultimate** and are labelled so; its MIL cases need `--mil-class` in an analyses file. `appendix-a` is an alternative to the rational Part 23 loads (23.301(d)), not an addition to them. A table at the start lists every command and whether it is in the report, with the reason when it is not; `wb` is in Section 4.
13. **Military specification and JSSG-2006 analyses**: the commands you list in an analyses file ([below](#adding-mil-and-other-analyses)).
14. **FEA export references**: file, format and SHA-256 of each finite-element load file written.
15. **Traceability and verification**: inputs hash, versions, tools, one record per result.
16. **Open items**, then Appendix A (complete input listing), B (sources), C (nomenclature).

## Adding MIL and other analyses

The MIL and JSSG-2006 commands need flags or files that are not in the contract, so list them in an
analyses file and pass it to the report:

```toml
[[analysis]]
command = "mil-ground"
args = ["--landing-kg", "17000"]

[[analysis]]
command = "yaw"
args = ["--mil-class", "VS"]
```

```console
$ alder report my_aircraft.toml --analyses analyses.toml --out report
```

`command` is any of `yaw`, `pitch`, `oei`, `spin`, `mil-translate`, `mil-crack`, `mil-exposure`, `mil-sonic`, `mil-divergence`, `mil-stores`, `mil-ground`, `mil-gear`, `mil-field`,
`mil-supplement`, `mil-landing`, `mil-spectrum`, `mil-flutter`, `mil-balance`, `mil-check`, `jssg`,
`mil-general`, `mil-misc`, `mil-test`, `mil-deck`, `mil-ski`, `mil-barricade`, `mil-drop`, `mil-retract`, `mil-hook`,
`mil-bumper`, `mil-cg`, `mil-flight`, `mil-gust`, `mil-hoist`, `mil-multivariate`,
or one of the Part 23 and 25 commands with other flags. `args` are the command's own flags; leave out
the contract path. A file named in `args` (the `jssg` program, the `mil-flutter` envelope, the
`mil-crack` case and spectrum, the other input files, the `--exceedance`, `--sequence` and `--results` tables) is found relative to the
analyses file (so is the `mil-cg --stores` file). A `mil-multivariate` set of more than 200 cases is
summarised, not listed. Flags that write files (`--json`, `--svg`, `--sequence-csv`, `--csv`)
are refused. A command that cannot compute appears as "Not computed" with
its reason and is listed under Open items. `examples/mil/report_analyses_SYNTHETIC.toml` exercises
most of them.

## What the report will not do

- **Part 23 and Part 25 follow the engine.** The V-n equations and clauses in the report are those of the CFR part the V-n engine used. For Part 25 the gust lines are the engine's preliminary rigid estimate and the report says they are not a 25.341 means of compliance.
- **Dynamic gust (Section 11).** When the contract has `[[flexible]]` modes and `cert_basis = "far25"`, `alder report` runs `alder gust` and lists the critical flexible and rigid responses per condition, speed point and quantity. Without modes the section says it is not computed. It is not a compliance method and is not independently verified. A second table (T11-C1) gives the time-correlated loads: every quantity at the instant each critical quantity peaks (AC 25.341-1 para 6.3.2.3).
- **Wing loads come from `alder loads`.** For a `far23` contract the report also computes the wing root and spanwise shear, bending moment and torsion for every governing V-n point. With more than six cases the figures show the envelope; the report lists each case's root load and, for the critical cases, the root load of each aerodynamic and inertia contributor. Station tables show 21 stations (first and last included); `alder_report_results.json` has all of them. The Schrenk and inertia-relief equations are compared with printed pages of NACA TM 948 and 14 CFR 23.301(b) / 25.301(b); [Schrenk is an approximation](validation/wing_aero.md).
- **V-n comes from `alder vn`.** For a `far23` contract the report computes the V-n envelope itself (one diagram per loading condition) unless `--results` supplies its own. Its equations carry the recorded page check of their regulation sections, and its engine warnings (for example the Amdt 23-64 note) are carried into the limitations.
- **It computes nothing from a contract with validation errors.** The report is still written and lists the errors in Section 5; V-n, loads, FEA files and the weight and balance are left out.
- **It invents nothing.** Sections 6 to 10 say "Pending. Not computed" until the run has results.
  Load-method equations appear only if the load engine reported them.
- **Equations carry their verification status.** An equation is listed as *verified against* a named
  source page, or as *NOT verified against the source page*. An unverified equation is also listed
  under Open items. Not verified means no check is recorded, not that the equation is wrong.
- **Estimated and digitised inputs are labelled** wherever they appear.
- **It does not compute loads.** The load engine does; the report presents its results and derives
  only the critical-case table (the largest magnitude at the supplied stations).

## Results file

`--results` reads a JSON file with `cases`, `vn`, `components`, `root_breakdown`, `fea_exports`, `analyses`, `coverage` and `methods`, all in
SI and limit loads. `examples/light_twin_far23_results_SYNTHETIC.json` shows the shape. **Its numbers
are an illustration made for layout, not an ALDER result**, and every clause in it says so.

Each method lists its equations (`expression`, `source`, and `verified_against` only if the check
was made), its assumptions and its limitations. The report prints them as given.

## Appearance

The HTML and PDF report use the same palette as the AVIDES user interface (Paper scheme): near-black ink, one blue accent for headings, hairline grey rules and the AVIDES chart series colours. Colours are fixed in the report crate, so reports stay reproducible.

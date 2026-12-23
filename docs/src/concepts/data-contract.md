# Data contract

*Status: in design (M0, issues #1 to #5).*

Which structural components exist depends on the aircraft configuration, so ALDER does not guess.
Input is a versioned **contract file** in TOML or JSON, validated before anything runs. Validation
errors name the field and say how to fix it.

## Entering inputs directly (main path)

You write or edit the contract file yourself (the app will offer forms for it). It holds the
configuration, mass and centre of gravity, geometry, and aerodynamic loading. Nothing else is needed.
A sample, `light_twin_far23`, ships with ALDER as a worked example.

### Values that are refused

Besides the rules of each field, a contract is refused when a number cannot mean anything, with the
field named:

- `nan`, `inf`, or a magnitude above 1e15, anywhere in the file.
- A point (`position_m`, `root_le_m`, `cg_m`, `x_m`) more than 1000 m from the frame origin: it is
  usually in millimetres or inches.
- A size out of scale: span above 200 m, wing or tail area above 5000 m², an aspect ratio
  (span²/area) outside 0.1 to 100, take-off mass above 2 000 t.
- A wrong sign or form: `aero.cl_max_neg` is the size of the negative maximum lift coefficient, so
  it is positive; `thickness_ratio` is a fraction (0.12, not 12); a mass list cannot be all zero.

Input files (contracts, imports, `mil-*` input files) must be UTF-8 and at most 50 MB. The `mil-*`
input files and CSVs refuse `nan` and `inf` too.

Flags are checked the same way: a value such as `--n-inertia nan`, `--span-m 1e30` or
`--azimuth-step-deg 1e-30` ends with a usage error (exit code 2) before anything is computed.

## Importing from other tools (optional)

See [Importing from AVIDES and ORION](../importers.md). Imports only produce a contract file;
after that, ALDER treats it exactly like one you wrote by hand.

Basic weight and balance stays in AVIDES; detailed mass breakdown lives in ALDER.

#!/usr/bin/env python3
"""Checks against pyNastran (BSD), an independent reader of MSC/NX Nastran input and output. No solver.

usage: verify_pynastran.py decks <deck.bdf|.fem> ...
         Read each deck of `alder fea --format nastran,optistruct` with pyNastran (MSC and NX rules),
         cross-reference every id, and let pyNastran sum the forces and moments of every load set about
         the root. They must equal the resultant stated in the deck.
       verify_pynastran.py modes <pyNastran/models> --alder <alder> --contract <contract.toml>
         Run `alder import modes` on the solver output files that come with pyNastran's source and compare
         frequencies, generalised masses and shapes with pyNastran's own reading of the OP2.

pip install pyNastran==1.4.1 (Python 3.12: it needs numpy < 2). Not part of the default CI.
pyNastran reads the card layout the way MSC and NX document it; it is not MSC, NX or OptiStruct.
"""
import argparse, os, re, subprocess, sys, tempfile, tomllib

import numpy as np
from cpylog import SimpleLogger
from pyNastran.bdf.bdf import BDF
from pyNastran.bdf.mesh_utils.loads import sum_forces_moments
from pyNastran.op2.op2 import OP2

# Solver outputs in pyNastran's models/: OP2 of real normal modes, and the F06 printed by the same run.
OP2_FILES = [
    "sol_101_elements/mode_solid_shell_bar.op2",
    "beam_modes/beam_modes_m1.op2",
    "beam_modes/beam_modes_m2.op2",
    "aero/fmondsp.op2",
    "elements/modes_elements.op2",
    "femap_exhaust/modal_example.op2",
]
F06_PAIRS = [
    ("sol_101_elements/mode_solid_shell_bar.f06", "sol_101_elements/mode_solid_shell_bar.op2"),
    ("aero/fmondsp.f06", "aero/fmondsp.op2"),
]
F06_ONLY = [("beam_modes/beam_modes.f06", 10, 456.6603, 8.801022e-3)]


def check_deck(path):
    text = open(path).read()
    stated = re.findall(r"\$ Root resultant.*?shear (\S+) N, Mx (\S+) N m, My (\S+) N m", text)
    punch = "BEGIN BULK" not in text
    problems = []
    for mode in ("msc", "nx"):
        model = BDF(log=SimpleLogger("error"), mode=mode)
        model.read_bdf(path, punch=punch, xref=True)
        # the root is the first node; the moment centre of the deck comments
        root = min(model.nodes)
        sids = sorted(model.loads)
        if len(sids) != len(stated) or not sids:
            return [f"{mode}: {len(sids)} load sets, {len(stated)} resultants stated"]
        if not punch:
            subcases = [c for i, c in sorted(model.case_control_deck.subcases.items()) if i > 0]
            if [c.get_parameter("LOAD")[0] for c in subcases] != sids:
                problems.append(f"{mode}: the subcases do not select the load sets")
        for sid, want in zip(sids, stated):
            force, moment = sum_forces_moments(model, root, sid, include_grav=False)
            got = np.array([force[2], moment[0], moment[1]])
            want = np.array([float(x) for x in want])
            tol = 1e-6 * max(1.0, np.abs(want).max())
            if np.abs(got - want).max() > tol or np.abs(force[:2]).max() > tol or abs(moment[2]) > tol:
                problems.append(f"{mode}: set {sid}: pyNastran sums Fz, Mx, My = {got}, deck states {want}")
    if not problems:
        print(f"OK   {path}: {len(stated)} load sets, MSC and NX rules")
    return problems


def read_op2(path):
    """mode -> (cycles, generalised mass or None, {grid: six components}) as pyNastran reads them."""
    op2 = OP2(debug=False, log=SimpleLogger("error"))
    op2.read_op2(path, combine=False)
    (vectors,) = op2.eigenvectors.values()
    masses = {}
    for table in op2.eigenvalues.values():
        for mode, gm in zip(table.mode, table.generalized_mass):
            masses[int(mode)] = float(gm)
    grid = vectors.node_gridtype[:, 1] == 1
    ids = vectors.node_gridtype[grid, 0]
    out = {}
    for i, mode in enumerate(vectors.modes):
        hz = np.sqrt(max(float(vectors.eigns[i]), 0.0)) / (2 * np.pi)
        out[int(mode)] = (hz, masses.get(int(mode)), dict(zip(map(int, ids), vectors.data[i, grid, :])))
    return out


def alder_modes(a, path, grids):
    """Run `alder import modes` for T1, T2 and T3; return mode -> component -> (hz, gm, phi)."""
    out = {}
    with tempfile.TemporaryDirectory() as d:
        nodes = os.path.join(d, "nodes.txt")
        with open(nodes, "w") as f:
            f.writelines(f"{g} {i / (len(grids) - 1):.12f}\n" for i, g in enumerate(grids))
        for k, comp in enumerate(("T1", "T2", "T3")):
            toml = os.path.join(d, f"{comp}.toml")
            run = subprocess.run(
                [a.alder, "import", "modes", path, "--nodes", nodes, "--into", a.contract, "-o", toml,
                 "--component", comp, "--fmin", "-1", "--max-modes", "100000"],
                capture_output=True, text=True)
            if run.returncode:
                if "no mode is left" in run.stderr:
                    continue
                raise SystemExit(f"alder import modes {path}: {run.stderr.strip()}")
            with open(toml, "rb") as f:
                flexible = tomllib.load(f)["flexible"][-1]
            for m in flexible["modes"]:
                number = int(m["name"].split()[1])
                out.setdefault(number, {})[k] = (m["frequency_hz"], m["generalised_mass_kg"], m["phi"])
    return out


def compare(a, path, ref):
    grids = sorted(next(iter(ref.values()))[2])
    grids = grids[:: max(1, len(grids) // 200)]
    got = alder_modes(a, path, grids)
    problems, values = [], 0
    for mode, (hz, gm, vec) in ref.items():
        largest = max(np.abs(np.array(list(vec.values()))[:, :3]).max(), 1e-30)
        for k in range(3):
            want = np.array([vec[g][k] for g in grids], dtype=float)
            if k not in got.get(mode, {}):
                # ALDER leaves out a shape that does not move the mapped grids
                if np.abs(want).max() > 2e-6 * largest:
                    problems.append(f"mode {mode} T{k + 1} is missing")
                continue
            ahz, agm, phi = got[mode][k]
            if abs(ahz - hz) > 2e-5 * max(hz, 1.0):
                problems.append(f"mode {mode}: {ahz} Hz, pyNastran {hz} Hz")
            want_gm = 1.0 if gm is None else gm
            if not path.lower().endswith(".f06") and abs(agm - want_gm) > 1e-4 * abs(want_gm):
                problems.append(f"mode {mode}: generalised mass {agm}, pyNastran {want_gm}")
            if np.abs(np.array(phi) - want).max() > 2e-6 * largest:
                problems.append(f"mode {mode} T{k + 1}: shapes differ by {np.abs(np.array(phi) - want).max():.3g}")
            values += len(phi)
    extra = set(got) - set(ref)
    if extra:
        problems.append(f"modes {sorted(extra)} are not in the OP2")
    if not problems:
        print(f"OK   {path}: {len(ref)} modes, {len(grids)} grids, {values} shape values")
    return [f"{path}: {p}" for p in problems[:5]]


def check_modes(a):
    problems = []
    for rel in OP2_FILES:
        path = os.path.join(a.models, rel)
        problems += compare(a, path, read_op2(path))
    for f06, op2 in F06_PAIRS:
        problems += compare(a, os.path.join(a.models, f06), read_op2(os.path.join(a.models, op2)))
    for rel, count, hz, gm in F06_ONLY:
        path = os.path.join(a.models, rel)
        got = alder_modes(a, path, list(range(1, 13)))
        first = got.get(1, {})
        value = next(iter(first.values()), (0, 0, []))
        if len(got) != count or abs(value[0] - hz) > 1e-4 or abs(value[1] - gm) > 1e-8:
            problems.append(f"{path}: {len(got)} modes, mode 1 {value[:2]}; expected {count}, {hz}, {gm}")
        else:
            print(f"OK   {path}: {count} modes")
    return problems


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="what", required=True)
    d = sub.add_parser("decks")
    d.add_argument("files", nargs="+")
    m = sub.add_parser("modes")
    m.add_argument("models")
    m.add_argument("--alder", required=True)
    m.add_argument("--contract", required=True)
    a = ap.parse_args()
    if a.what == "decks":
        problems = [f"{f}: {p}" for f in a.files for p in check_deck(f)]
    else:
        problems = check_modes(a)
    for p in problems:
        print("FAIL", p)
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()

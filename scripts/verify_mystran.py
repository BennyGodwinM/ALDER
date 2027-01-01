#!/usr/bin/env python3
"""Run the ALDER Nastran deck through MYSTRAN and compare the SPC reaction at the root with the
root loads that `alder loads --json` prints for the same case (shear, Mx, My).

usage: verify_mystran.py <alder_fea_nastran.bdf> [<loads.json>] [--mystran mystran] [--tol 0.005]
MYSTRAN is the open-source Nastran-compatible solver (pip download mystran; unzip the wheel).
Not part of the default CI. Exits 1 if any case differs by more than --tol of the case peak.
"""
import argparse, json, os, re, shutil, subprocess, sys, tempfile

ap = argparse.ArgumentParser()
ap.add_argument("bdf"); ap.add_argument("loads", nargs="?", help="wing only: `alder loads --json` output, an independent reference. Without it the resultants stated in the deck comments are used.")
ap.add_argument("--mystran", default="mystran"); ap.add_argument("--tol", type=float, default=0.005)
a = ap.parse_args()

work = tempfile.mkdtemp()
shutil.copy(a.bdf, os.path.join(work, "w.bdf"))
subprocess.run([a.mystran, "w.bdf"], cwd=work, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
f06 = open(os.path.join(work, "w.F06")).read()
bad_msgs = [l for l in f06.splitlines() if "*ERROR" in l or "*WARNING" in l]
for l in bad_msgs[:10]: print("MYSTRAN:", l.strip())

rows = []
for blk in re.split(r"OUTPUT FOR SUBCASE\s+\d+", f06)[1:]:
    m = re.search(r"S P C   F O R C E S.*?\n\s+\d+\s+\d+\s+((?:\S+\s+){6})", blk, re.S)
    # a set that carries no load (a zero tail load) has a reaction table with no rows
    if m: rows.append([float(v) for v in m.group(1).split()])
    elif "S P C   F O R C E S" in blk: rows.append([0.0] * 6)
if a.loads:
    cases = [{"label": c["label"], "root_limit": c["root_limit"]} for c in json.load(open(a.loads))["cases"]]
else:  # any part: the resultant each load set states in its comment line (shear, Mx, My, as written by alder)
    st = re.findall(r"\$ Root resultant.*?shear (\S+) N, Mx (\S+) N m, My (\S+) N m", open(a.bdf).read())
    labs = re.findall(r"LABEL = (.*)", open(a.bdf).read())
    cases = [{"label": l, "root_limit": {"shear_n": float(x), "mx_nm": float(y), "my_nm": float(z)}} for l, (x, y, z) in zip(labs, st)]
if len(rows) != len(cases):
    sys.exit(f"MYSTRAN produced {len(rows)} reaction sets but ALDER has {len(cases)} cases")
# A balanced (fuselage) set states zero resultants; its solved reaction is then only the solver's round-off,
# larger on a stick with nodes a fraction of a millimetre apart. It is allowed 1e-4 of the largest nodal load.
largest = max((abs(float(v)) for v in re.findall(r"^FORCE\*.{50}(.{16})", open(a.bdf).read(), re.M)), default=0.0)
bad = 0
for c, r in zip(cases, rows):
    ref = c["root_limit"]
    got = {"shear_n": -r[2], "mx_nm": -r[3], "my_nm": -r[4]}
    # relative to the signed value; tiny components compared with the largest of the same unit. The 1 N
    # and 1 N m floors: a balanced fuselage set states resultants of zero, which must solve to zero.
    floor = max(1.0, 1e-4 * largest / a.tol) if max(abs(ref["shear_n"]), abs(ref["mx_nm"])) < 1.0 else 1.0
    err = max(abs(got["shear_n"] - ref["shear_n"]) / max(abs(ref["shear_n"]), floor),
              abs(got["mx_nm"] - ref["mx_nm"]) / max(abs(ref["mx_nm"]), floor),
              abs(got["my_nm"] - ref["my_nm"]) / max(abs(ref["my_nm"]), 0.05 * abs(ref["mx_nm"]), floor))
    print(f"{c['label']:<22} shear {got['shear_n']:11.2f}/{ref['shear_n']:11.2f}  Mx {got['mx_nm']:11.2f}/{ref['mx_nm']:11.2f}  My {got['my_nm']:10.2f}/{ref['my_nm']:10.2f}  err {100*err:.3f} %")
    bad += err > a.tol
shutil.rmtree(work)
print("FAIL" if bad else "OK", f"({len(cases)} cases, tol {100*a.tol:.2f} %)")
sys.exit(1 if bad else 0)

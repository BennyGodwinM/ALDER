#!/usr/bin/env python3
"""Run the ALDER CalculiX check deck through ccx and compare tip deflections with the closed-form
cantilever solution for the same nodal loads (Euler-Bernoulli, constant EI).

usage: verify_calculix.py <alder_fea_calculix.inp or alder_fea_abaqus.inp made with --check-model> [--nlgeom]  (ccx on the PATH)
An Abaqus deck is detected by its `*Step, name=` lines; its keywords are upper-cased and its Abaqus output
request replaced by the CalculiX tip displacement print, then it is run in ccx. That checks the loads and
keywords of the Abaqus file against the closed form; it does not show that Abaqus itself accepts the file.
--nlgeom reruns every step with geometric nonlinearity (*STEP, NLGEOM, 20 increments): the tip result must stay within
the tolerance of the linear closed form (stiffening of a few percent at most for these loads).
Needs CalculiX (`ccx`) on the PATH. Not part of CI. Exits 1 on a mismatch above 5 %.
For a swept stick the beam axis is not y, so use a case with negligible sweep or accept the
reported difference.
"""
import re, subprocess, sys, shutil, tempfile, os

E, I = 7.0e10, 0.1**4 / 12.0  # as written by `--check-model`

def main(path, nlgeom=False):
    text = open(path).read()
    if re.search(r"^\*Step,", text, re.M):
        # Abaqus dialect: keywords are case-insensitive in ccx, but the parsing below is not.
        text = text.replace("*Output, field\n*Node Output, nset=ALDERROOT\nRF\n", "*NODE PRINT, NSET=ALDERROOT\nRF\n")
        text = "\n".join(l.upper() if l.startswith("*") else l for l in text.splitlines()) + "\n"
        nlgeom = False
    if nlgeom:
        text = text.replace("\n*STEP\n*STATIC\n", "\n*STEP, NLGEOM, INC=100\n*STATIC\n0.05, 1.0\n")
    nodes = {}
    sec = None
    for line in text.splitlines():
        if line.startswith("*NODE") and "PRINT" not in line: sec = "n"; continue
        if line.startswith("*"): sec = None
        if sec == "n":
            i, x, y, z = [float(v) for v in line.split(",")]
            nodes[int(i)] = (x, y, z)
    ids = sorted(nodes, key=lambda i: nodes[i][1])
    root, tip = ids[0], ids[-1]
    L = nodes[tip][1] - nodes[root][1]
    steps = re.split(r"\n\*STEP[^\n]*\n", text)[1:]
    # add node displacement output
    work = tempfile.mkdtemp()
    deck = text.replace("*NODE PRINT, NSET=ALDERROOT\nRF\n", "*NODE PRINT, NSET=ALDERTIP\nU\n")
    deck = deck.replace("*NSET, NSET=ALDERROOT\n", f"*NSET, NSET=ALDERTIP\n{tip}\n*NSET, NSET=ALDERROOT\n")
    open(os.path.join(work, "job.inp"), "w").write(deck)
    subprocess.run(["ccx", "job"], cwd=work, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    dat = open(os.path.join(work, "job.dat")).read()
    blocks = re.split(r"displacements \(vx,vy,vz\) for set ALDERTIP and time\s+(\S+)", dat)
    last = {}  # step number -> tip uz at the last increment of that step (time is cumulative: step k ends at k)
    for t, body in zip(blocks[1::2], blocks[2::2]):
        m = re.search(rf"^\s*{tip}\s+\S+\s+\S+\s+(\S+)\s*$", body, re.M)
        if m: last[min(int(float(t) - 1e-9), len(steps) - 1)] = float(m.group(1))
    uz = [last[k] for k in sorted(last)]
    bad = 0
    for s, got in zip(steps, uz):
        want = 0.0
        for g, dof, v in re.findall(r"^(\d+), (\d), (\S+)$", s, re.M):
            a = nodes[int(g)][1] - nodes[root][1]
            v = float(v)
            if dof == "3": want += v * a * a * (3 * L - a) / (6 * E * I)
            elif dof == "4": want += v * a * (2 * L - a) / (2 * E * I)
        err = abs(got - want) / max(abs(want), 1e-30)
        print(f"step: ccx tip uz {got:.6e}  closed form {want:.6e}  diff {100*err:.2f} %")
        bad += err > 0.05
    shutil.rmtree(work)
    sys.exit(1 if bad else 0)

main(sys.argv[1], '--nlgeom' in sys.argv)

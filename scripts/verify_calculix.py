#!/usr/bin/env python3
"""Run an ALDER check deck through CalculiX (ccx) and compare, for every load step, the root Fz reaction with
the resultant the deck states and the tip deflection with the closed-form cantilever solution for the same
nodal loads (Euler-Bernoulli, constant EI).

usage: verify_calculix.py <alder_fea_calculix.inp or alder_fea_abaqus.inp made with --check-model>
                          [--nlgeom] [--reactions-only]   (ccx on the PATH)
An Abaqus deck is detected by its `*Step, name=` lines; its keywords are upper-cased and its Abaqus output
requests replaced by CalculiX prints, then it is run in ccx. That checks that a second solver reads the Abaqus
keywords and gets the expected response; it does not show that Abaqus itself accepts the file.
--nlgeom reruns every step with geometric nonlinearity (CalculiX deck only).
--reactions-only skips the deflection, whose closed form assumes a stick along y (use it for the swept tail and
the fuselage, which lies along x). ccx leaves a load on the restrained node out of its reaction, and prints no
moment reactions for beams, so Mx and My are not compared here.
Exits 1 on a reaction off by more than 0.1 %, a deflection off by more than 5 %, or a card ccx did not understand.
"""
import re, subprocess, sys, shutil, tempfile, os

E, I = 7.0e10, 0.1**4 / 12.0  # as written by `--check-model`
ABAQUS_OUTPUT = "*Output, field\n*Node Output, nset=ALDERROOT\nRF\n*Node Print, nset=ALDERROOT\nRF, RM\n"

def main(path, nlgeom=False, reactions_only=False):
    text = open(path).read()
    if re.search(r"^\*Step,", text, re.M):
        # Abaqus dialect: keywords are case-insensitive in ccx, but the parsing below is not.
        if ABAQUS_OUTPUT not in text:
            sys.exit("the Abaqus deck's output requests are not the ones this script knows")
        text = text.replace(ABAQUS_OUTPUT, "*NODE PRINT, NSET=ALDERROOT\nRF\n")
        text = "\n".join(l.upper() if l.startswith("*") else l for l in text.splitlines()) + "\n"
        text = re.sub(r"(?m)^\*STEP, NAME=\S+$", "*STEP", text)  # ccx has no step names and warns about them
        nlgeom = False
    if nlgeom:
        text = text.replace("\n*STEP\n*STATIC\n", "\n*STEP, NLGEOM, INC=100\n*STATIC\n0.05, 1.0, 1e-5\n")
    nodes = {}
    sec = None
    for line in text.splitlines():
        if line.startswith("*NODE") and "PRINT" not in line: sec = "n"; continue
        if line.startswith("*"): sec = None
        if sec == "n":
            i, x, y, z = [float(v) for v in line.split(",")]
            nodes[int(i)] = (x, y, z)
    root = int(re.search(r"^\*BOUNDARY\n(\d+),", text, re.M).group(1))
    tip = max(nodes, key=lambda i: nodes[i][1])
    L = nodes[tip][1] - nodes[root][1]
    steps = re.split(r"\n\*STEP[^\n]*\n", text)[1:]
    stated = [float(v) for v in re.findall(r"(?i)Root resultant: shear (\S+) N,", text)]
    # add node displacement output
    work = tempfile.mkdtemp()
    deck = text
    if not reactions_only:
        deck = deck.replace("*NODE PRINT, NSET=ALDERROOT\nRF\n", "*NODE PRINT, NSET=ALDERROOT\nRF\n*NODE PRINT, NSET=ALDERTIP\nU\n")
        deck = deck.replace("*NSET, NSET=ALDERROOT\n", f"*NSET, NSET=ALDERTIP\n{tip}\n*NSET, NSET=ALDERROOT\n")
    open(os.path.join(work, "job.inp"), "w").write(deck)
    log = subprocess.run(["ccx", "job"], cwd=work, check=True, capture_output=True, text=True).stdout
    unread = [l.strip() for l in log.splitlines() if "*ERROR" in l or "*WARNING reading" in l]
    if unread:
        sys.exit("ccx did not understand the deck: " + "; ".join(unread[:5]))
    dat = open(os.path.join(work, "job.dat")).read()

    def last_value(title, node):
        """step number -> third component (z) at the last increment of that step (step k ends at time k)."""
        blocks = re.split(title + r" and time\s+(\S+)", dat)
        out = {}
        for t, body in zip(blocks[1::2], blocks[2::2]):
            m = re.search(rf"^\s*{node}\s+\S+\s+\S+\s+(\S+)\s*$", body, re.M)
            if m: out[min(int(float(t) - 1e-9), len(steps) - 1)] = float(m.group(1))
        if len(out) != len(steps):
            sys.exit(f"ccx printed {len(out)} of {len(steps)} steps for node {node}")
        return [out[k] for k in sorted(out)]

    fz = last_value(r"forces \(fx,fy,fz\) for set ALDERROOT", root)
    uz = [None] * len(steps) if reactions_only else last_value(r"displacements \(vx,vy,vz\) for set ALDERTIP", tip)
    bad = 0
    for k, (s, got_fz, got) in enumerate(zip(steps, fz, uz), 1):
        loads = [(int(g), dof, float(v)) for g, dof, v in re.findall(r"^(\d+), (\d), (\S+)$", s, re.M)]
        want_fz = -(stated[k - 1] - sum(v for g, dof, v in loads if g == root and dof == "3"))
        size = sum(abs(v) for _, dof, v in loads if dof == "3")
        err = abs(got_fz - want_fz) / max(abs(want_fz), 0.1 * size, 1e-9)
        bad += err > 0.001
        line = f"step {k}: ccx root Fz {got_fz:.6e}  expected {want_fz:.6e}  diff {100*err:.3f} %"
        if got is not None:
            want = 0.0
            for g, dof, v in loads:
                a = nodes[g][1] - nodes[root][1]
                if dof == "3": want += v * a * a * (3 * L - a) / (6 * E * I)
                elif dof == "4": want += v * a * (2 * L - a) / (2 * E * I)
            err = abs(got - want) / max(abs(want), 1e-30)
            bad += err > 0.05
            line += f"   tip uz {got:.6e}  closed form {want:.6e}  diff {100*err:.2f} %"
        print(line)
    shutil.rmtree(work)
    print("FAIL" if bad else "OK", f"({len(steps)} steps)")
    sys.exit(1 if bad else 0)

main(sys.argv[1], '--nlgeom' in sys.argv, '--reactions-only' in sys.argv)

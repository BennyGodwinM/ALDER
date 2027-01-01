#!/usr/bin/env python3
"""Run an ALDER check deck through CalculiX (ccx) and compare, for every load step, the root reaction FZ, MX
and MY with the resultant the deck states and, for the wing, the tip deflection with the closed-form cantilever
solution for the same nodal loads (Euler-Bernoulli, constant EI).

usage: verify_calculix.py <alder_fea_calculix.inp or alder_fea_abaqus.inp made with --check-model>
                          [--nlgeom] [--reactions-only]   (ccx on the PATH)
An Abaqus deck is detected by its `*Step, name=` lines; its keywords are upper-cased and its Abaqus output
requests replaced by CalculiX prints, then it is run in ccx. That checks that a second solver reads the Abaqus
keywords and gets the expected response; it does not show that Abaqus itself accepts the file.

Reactions: ccx prints no reaction moments for beams and leaves a load on a restrained node out of its
reaction. So the fixed root is replaced by three short arms (along +x, -y, +z) whose ends are pinned: FZ, MX
and MY then follow by statics from forces alone, root-node loads included.
ccx 2.21 applies a couple on a beam that is inclined to the global axes with a spurious cross component
(about the tangent of the inclination). A deck with couples on such a stick (the swept wing) is therefore
solved with the stick straightened (every x set to the root's), and MY is compared with the value for that
geometry, computed from the deck's own loads. The tip deflection is solved on the straightened stick too, except with --nlgeom (the deck as written).
--nlgeom runs the deflection with geometric nonlinearity (CalculiX deck only).
--reactions-only skips the deflection, whose closed form assumes a stick along y (use it for the swept tail and
the fuselage, which lies along x).
Exits 1 on a reaction off by more than 0.1 %, a deflection off by more than 5 %, or a card ccx did not understand.
"""
import os, re, shutil, subprocess, sys, tempfile

E, I = 7.0e10, 0.1**4 / 12.0  # as written by `--check-model`
ABAQUS_OUTPUT = "*Output, field\n*Node Output, nset=ALDERROOT\nRF\n*Node Print, nset=ALDERROOT\nRF, RM\n"
# arm ends from the root (m) and the section axis of each arm beam
ARMS = {999991: ((1.0, 0.0, 0.0), "0.,0.,1."), 999992: ((0.0, -1.0, 0.0), "0.,0.,1."),
        999993: ((0.0, 0.0, 1.0), "1.,0.,0.")}


def nodes_of(text):
    nodes, sec = {}, False
    for line in text.splitlines():
        if line.startswith("*"):
            sec = line.rstrip() == "*NODE"
        elif sec and line.strip():
            i, x, y, z = [float(v) for v in line.split(",")]
            nodes[int(i)] = (x, y, z)
    return nodes


def run(deck):
    """Solve in ccx; return the .dat print. Exits if ccx did not understand a card."""
    work = tempfile.mkdtemp()
    with open(os.path.join(work, "job.inp"), "w") as f:
        f.write(deck)
    log = subprocess.run(["ccx", "job"], cwd=work, check=True, capture_output=True, text=True).stdout
    unread = [l.strip() for l in log.splitlines() if "*ERROR" in l or "*WARNING reading" in l]
    if unread:
        sys.exit("ccx did not understand the deck: " + "; ".join(unread[:5]))
    with open(os.path.join(work, "job.dat")) as f:
        dat = f.read()
    shutil.rmtree(work)
    return dat


def per_step(dat, title, node, steps):
    """The three components printed for `node` at the last increment of every step (step k ends at time k)."""
    blocks = re.split(title + r" and time\s+(\S+)", dat)
    out = {}
    for t, body in zip(blocks[1::2], blocks[2::2]):
        m = re.search(rf"^\s*{node}\s+(\S+)\s+(\S+)\s+(\S+)\s*$", body, re.M)
        if m:
            out[min(int(float(t) - 1e-9), steps - 1)] = tuple(float(v) for v in m.groups())
    if len(out) != steps:
        sys.exit(f"ccx printed {len(out)} of {steps} steps for node {node}")
    return [out[k] for k in sorted(out)]


def straightened(text, nodes, origin):
    """The deck with every x set to the root's: a stick along y."""
    return re.sub(r"(?m)^(\d+), [^,\s]+, ([^,\s]+), ([^,\s]+)$",
                  lambda m: f"{m.group(1)}, {origin[0]:.9e}, {m.group(2)}, {m.group(3)}"
                  if int(m.group(1)) in nodes else m.group(0), text)


def reactions(text, nodes, root, stated, loads):
    """Compare FZ, MX and MY at the root of every step, on three pinned arms. Returns the number of bad steps."""
    origin = nodes[root]
    rel = {i: tuple(a - b for a, b in zip(p, origin)) for i, p in nodes.items()}
    couples = any(dof != 3 and v for step in loads for _, dof, v in step)
    inclined = sum(max(abs(p[k]) for p in rel.values()) > 1e-9 for k in range(3)) > 1
    straight = couples and inclined
    if straight:
        print("couples on an inclined stick: reactions solved with the stick straightened (x = root x)")
        text = straightened(text, nodes, origin)
    arms = "".join(f"*ELEMENT, TYPE=B31, ELSET=ARM{i}\n{i}, {root}, {i}\n"
                   f"*BEAM SECTION, ELSET=ARM{i}, MATERIAL=ALDERMAT, SECTION=RECT\n0.1, 0.1\n{axis}\n"
                   for i, (_, axis) in ARMS.items())
    ends = "".join(f"{i}, " + ", ".join(f"{c + d:.9e}" for c, d in zip(origin, offset)) + "\n"
                   for i, (offset, _) in ARMS.items())
    fixed = "".join(f"{i}, 1, 3\n" for i in ARMS)
    nset = "*NSET, NSET=ALDERARMS\n" + "".join(f"{i}\n" for i in ARMS)
    deck = text.replace("*ELEMENT", f"*NODE\n{ends}*ELEMENT", 1)
    deck = deck.replace(f"*BOUNDARY\n{root}, 1, 6\n", arms + nset + "*BOUNDARY\n" + fixed)
    deck = deck.replace("*NODE PRINT, NSET=ALDERROOT\nRF\n", "*NODE PRINT, NSET=ALDERARMS\nRF\n")
    dat = run(deck)
    ends_rf = [per_step(dat, r"forces \(fx,fy,fz\) for set ALDERARMS", i, len(stated)) for i in ARMS]
    bad = 0
    for k, (want, step) in enumerate(zip(stated, loads)):
        forces = [rf[k] for rf in ends_rf]
        fz = -sum(f[2] for f in forces)
        mx = -sum(o[1] * f[2] - o[2] * f[1] for (o, _), f in zip(ARMS.values(), forces))
        my = -sum(o[2] * f[0] - o[0] * f[2] for (o, _), f in zip(ARMS.values(), forces))
        want = list(want)
        if straight:
            want[2] += sum(rel[g][0] * v for g, dof, v in step if dof == 3)
        # gross load and moment of the step: the floor for resultants that are (near) zero
        force = sum(abs(v) for _, dof, v in step if dof == 3)
        moment = sum(abs(v) * (abs(rel[g][0]) + abs(rel[g][1])) if dof == 3 else abs(v) for g, dof, v in step)
        errs = [abs(got - w) / max(abs(w), 1e-4 * gross, 1e-9)
                for got, w, gross in zip((fz, mx, my), want, (force, moment, moment))]
        bad += max(errs) > 0.001
        print(f"step {k + 1}: FZ {fz:13.6e}/{want[0]:13.6e}  MX {mx:13.6e}/{want[1]:13.6e}  "
              f"MY {my:13.6e}/{want[2]:13.6e}  worst diff {100 * max(errs):.4f} %")
    return bad


def deflections(text, nodes, root, loads):
    """Compare the tip deflection of every step with the closed form. Returns the number of bad steps."""
    tip = max(nodes, key=lambda i: nodes[i][1])
    span = nodes[tip][1] - nodes[root][1]
    # the closed form is for a stick along y, and ccx 2.21 mis-applies couples on an inclined one. With NLGEOM
    # the deck is left as written: ccx diverges on the straightened one.
    if "NLGEOM" not in text:
        text = straightened(text, nodes, nodes[root])
    deck = text.replace("*NODE PRINT, NSET=ALDERROOT\nRF\n",
                        "*NODE PRINT, NSET=ALDERROOT\nRF\n*NODE PRINT, NSET=ALDERTIP\nU\n")
    deck = deck.replace("*NSET, NSET=ALDERROOT\n", f"*NSET, NSET=ALDERTIP\n{tip}\n*NSET, NSET=ALDERROOT\n")
    got = per_step(run(deck), r"displacements \(vx,vy,vz\) for set ALDERTIP", tip, len(loads))
    bad = 0
    for k, (u, step) in enumerate(zip(got, loads), 1):
        want = 0.0
        for g, dof, v in step:
            a = nodes[g][1] - nodes[root][1]
            if dof == 3:
                want += v * a * a * (3 * span - a) / (6 * E * I)
            elif dof == 4:
                want += v * a * (2 * span - a) / (2 * E * I)
        err = abs(u[2] - want) / max(abs(want), 1e-30)
        bad += err > 0.05
        print(f"step {k}: tip uz {u[2]:.6e}  closed form {want:.6e}  diff {100 * err:.2f} %")
    return bad


def main(path, nlgeom=False, reactions_only=False):
    with open(path) as f:
        text = f.read()
    if re.search(r"^\*Step,", text, re.M):
        # Abaqus dialect: keywords are case-insensitive in ccx, but the parsing here is not.
        if ABAQUS_OUTPUT not in text:
            sys.exit("the Abaqus deck's output requests are not the ones this script knows")
        text = text.replace(ABAQUS_OUTPUT, "*NODE PRINT, NSET=ALDERROOT\nRF\n")
        text = "\n".join(l.upper() if l.startswith("*") else l for l in text.splitlines()) + "\n"
        text = re.sub(r"(?m)^\*STEP, NAME=\S+$", "*STEP", text)  # ccx has no step names and warns about them
        nlgeom = False
    nodes = nodes_of(text)
    root = int(re.search(r"^\*BOUNDARY\n(\d+),", text, re.M).group(1))
    steps = re.split(r"\n\*STEP[^\n]*\n", text)[1:]
    loads = [[(int(g), int(dof), float(v)) for g, dof, v in re.findall(r"^(\d+), (\d), (\S+)$", s, re.M)]
             for s in steps]
    stated = [tuple(float(v) for v in m) for m in
              re.findall(r"(?i)Root resultant.*?shear (\S+) N, Mx (\S+) N m, My (\S+) N m", text)]
    if len(stated) != len(steps) or not steps:
        sys.exit(f"{len(steps)} steps but {len(stated)} stated resultants")
    bad = reactions(text, nodes, root, stated, loads)
    if not reactions_only:
        if nlgeom:
            text = text.replace("\n*STEP\n*STATIC\n", "\n*STEP, NLGEOM, INC=100\n*STATIC\n0.05, 1.0, 1e-5\n")
        bad += deflections(text, nodes, root, loads)
    print("FAIL" if bad else "OK", f"({len(steps)} steps)")
    sys.exit(1 if bad else 0)


main(sys.argv[1], "--nlgeom" in sys.argv, "--reactions-only" in sys.argv)

#!/usr/bin/env python3
"""Compare the root reactions a licensed solver computed from an ALDER `--check-model` deck with the deck.

usage: check_reactions.py <alder_fea_abaqus.inp> <job.dat>
       check_reactions.py <alder_fea_ansys.mac> <alder_reactions.csv>
       check_reactions.py <deck> --selftest
Python 3.8 or later, no packages. Exits 1 on a mismatch.

Expected per load step: reaction = minus the resultant about the root that the deck states (FZ, MX, MY).
Some solvers leave a load applied on the restrained node out of its reaction (CalculiX does); that is
accepted and reported. --selftest runs the comparison on SYNTHETIC results written by this script, to test
the script itself. It says nothing about Abaqus or ANSYS. The Abaqus .dat reader follows the documented
*NODE PRINT table and has never seen output from a real Abaqus run: if it cannot read yours, keep the file.
"""
import argparse, re, sys

COMPONENTS = ("FZ", "MX", "MY")


class Bad(Exception):
    pass


def read_deck(text):
    """(root node id, nodes {id: (x, y)}, steps [{resultant, loads {(node, comp): value}}])."""
    abaqus = re.search(r"(?mi)^\*step", text) is not None
    nodes, steps, root, keyword = {}, [], None, ""
    stated = [tuple(map(float, m)) for m in re.findall(r"Root resultant: shear (\S+) N, Mx (\S+) N m, My (\S+) N m", text)]
    step = {}
    for line in text.splitlines():
        if abaqus:
            if line.startswith("**") or not line.strip():
                continue
            if line.startswith("*"):
                keyword = line.split(",")[0].strip().upper()
                if keyword == "*STEP":
                    step = {}
                    steps.append(step)
                continue
            f = [x.strip() for x in line.split(",")]
            if keyword == "*NODE":
                nodes[int(f[0])] = (float(f[1]), float(f[2]))
            elif keyword == "*BOUNDARY":
                root = int(f[0])
            elif keyword == "*CLOAD":
                step[(int(f[0]), {"3": "FZ", "4": "MX", "5": "MY"}[f[1]])] = float(f[2])
        else:
            f = line.strip().split(",")
            if f[0] == "N":
                nodes[int(f[1])] = (float(f[2]), float(f[3]))
            elif f[0] == "D":
                root = int(f[1])
            elif f[0] == "F":
                step[(int(f[1]), f[2])] = float(f[3])
            elif f[0] == "LSWRITE":
                steps.append(step)
                step = {}
    if root is None or root not in nodes or not steps or len(steps) != len(stated):
        raise Bad("this is not a complete ALDER --check-model deck for Abaqus or ANSYS")
    return root, nodes, [{"resultant": r, "loads": s} for r, s in zip(stated, steps)]


def read_ansys_csv(text):
    out = []
    for i, line in enumerate((l for l in text.splitlines() if l.strip()), 1):
        f = [float(x) for x in line.split(",")]
        if len(f) != 4 or int(f[0]) != i:
            raise Bad(f"row {i} of the reaction file is not 'step, FZ, MX, MY'")
        out.append(tuple(f[1:]))
    return out


def read_abaqus_dat(text, root):
    """RF3, RM1, RM2 of the root node from each step's *NODE PRINT table."""
    parts = re.split(r"(?m)^\s*S T E P\s+(\d+)\b.*$", text)
    steps = {}
    for number, body in zip(parts[1::2], parts[2::2]):
        steps[int(number)] = steps.get(int(number), "") + body
    out = []
    for i in range(1, len(steps) + 1):
        if i not in steps:
            raise Bad(f"the .dat file has no step {i}")
        found, columns = {}, []
        for line in steps[i].splitlines():
            tokens = line.split()
            if "FOOT-" in tokens:
                columns = tokens[tokens.index("FOOT-") + 1:]
            elif columns and tokens and tokens[0] == str(root):
                values = []
                for t in tokens[1:]:
                    try:
                        values.append(float(t))
                    except ValueError:
                        pass  # footnote marker
                if len(values) != len(columns):
                    raise Bad(f"step {i}: {len(values)} values under {len(columns)} columns")
                for name, v in zip(columns, values):
                    found.setdefault(name, v)
                columns = []
        missing = [c for c in ("RF3", "RM1", "RM2") if c not in found]
        if missing:
            raise Bad(f"step {i}: no {', '.join(missing)} for node {root}. Did the job complete?")
        out.append((found["RF3"], found["RM1"], found["RM2"]))
    return out


def compare(deck, reactions, tol):
    root, nodes, steps = deck
    if len(reactions) != len(steps):
        raise Bad(f"{len(reactions)} load steps in the results, {len(steps)} in the deck")
    without_root = 0
    for i, (step, got) in enumerate(zip(steps, reactions), 1):
        scale = [0.0, 0.0, 0.0]
        for (node, comp), v in step["loads"].items():
            if comp == "FZ":
                x, y = (nodes[node][k] - nodes[root][k] for k in (0, 1))
                scale[0] += abs(v)
                scale[1] += abs(v * y)
                scale[2] += abs(v * x)
            else:
                scale[COMPONENTS.index(comp)] += abs(v)

        def fits(want):
            return all(abs(g - w) <= tol * max(abs(w), 0.1 * s, 1e-9) for g, w, s in zip(got, want, scale))

        full = [-v for v in step["resultant"]]
        partial = [f + step["loads"].get((root, c), 0.0) for f, c in zip(full, COMPONENTS)]
        if fits(full):
            continue
        if fits(partial):
            without_root += 1
            continue
        raise Bad(f"load step {i}: reaction FZ, MX, MY = {', '.join(f'{v:.6e}' for v in got)}; "
                  f"expected {', '.join(f'{v:.6e}' for v in full)}")
    return without_root


def synthetic(deck, abaqus, exclude_root):
    """SYNTHETIC solver output in the layout each reader expects, from the deck's own numbers."""
    root, _, steps = deck
    out = []
    for i, s in enumerate(steps, 1):
        r = [-v + (s["loads"].get((root, c), 0.0) if exclude_root else 0.0) for v, c in zip(s["resultant"], COMPONENTS)]
        if abaqus:
            out.append(f"                        S T E P       {i}     S T A T I C   A N A L Y S I S\n\n"
                       "           NODE FOOT-   RF1          RF2          RF3          RM1          RM2          RM3\n"
                       "                NOTE\n\n"
                       f"      {root}       0.000       0.000      {r[0]:.4E}  {r[1]:.4E}  {r[2]:.4E}   0.000\n")
        else:
            out.append(f"{i:7d}.,{r[0]:18.10E},{r[1]:18.10E},{r[2]:18.10E}")
    return "\n".join(out) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("deck")
    ap.add_argument("results", nargs="?")
    ap.add_argument("--tol", type=float, default=0.001)
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest == bool(a.results):
        ap.error("give either a results file or --selftest")
    text = open(a.deck).read()
    abaqus = not a.deck.lower().endswith(".mac")
    try:
        deck = read_deck(text)

        def run(results):
            rows = read_abaqus_dat(results, deck[0]) if abaqus else read_ansys_csv(results)
            return compare(deck, rows, a.tol)

        if a.selftest:
            for exclude_root in (False, True):
                run(synthetic(deck, abaqus, exclude_root))
            root, nodes, steps = deck
            wrong = [dict(s) for s in steps]
            r = wrong[-1]["resultant"]
            wrong[-1]["resultant"] = (r[0] * 1.01 + 100.0, r[1], r[2])
            try:
                run(synthetic((root, nodes, wrong), abaqus, False))
            except Bad:
                print(f"OK self-test on SYNTHETIC results: {len(steps)} steps read, a wrong reaction is rejected")
                return
            raise Bad("self-test: a wrong reaction was accepted")
        n = run(open(a.results, errors="replace").read())
        note = f" ({n} of them without the load on the restrained node)" if n else ""
        print(f"OK: {len(deck[2])} load steps, root reactions equal the deck within {100 * a.tol:g} %{note}")
    except (Bad, ValueError, KeyError, IndexError) as e:
        sys.exit(f"FAIL: {e}")


main()

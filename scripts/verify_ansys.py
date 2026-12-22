#!/usr/bin/env python3
"""Read the ALDER ANSYS APDL deck with Ansys's own open-source library (PyMAPDL, MIT licence) and compare
what it reads with the CSV export and, for the wing, with `alder loads --json`.

usage: verify_ansys.py <alder_fea_ansys.mac> <alder_fea_loads.csv> [--loads loads.json] [--selftest]
needs: pip install ansys-mapdl-core==0.74.1   (no ANSYS installation or licence)

PyMAPDL's script converter parses every command; each call is then bound to the signature of the
matching PyMAPDL method, which Ansys generates from its command reference. Unknown commands, extra
arguments and dropped lines fail. The loads are then replayed with MAPDL's documented defaults (a repeated
F replaces, FDELE deletes, LSWRITE snapshots what is in the database).

This checks syntax and meaning as Ansys documents them. It does NOT run the MAPDL solver: ANSYS itself has
never read these files. See docs/src/fea.md.
"""
import argparse, ast, csv, inspect, json, sys

from ansys.mapdl.core import Mapdl
from ansys.mapdl.core.convert import convert_apdl_block

LABELS = {"FZ": "fz_n", "MX": "mx_nm", "MY": "my_nm"}
# Commands PyMAPDL passes through `run` (they only work inside a macro file). `None`: a loop keyword
# with no PyMAPDL method, so there is no signature to check.
STAR = {"*CFOPEN": "cfopen", "*CFCLOS": "cfclos", "*GET": "get", "*VWRITE": "vwrite", "*DO": None, "*ENDDO": None}


class Bad(Exception):
    pass


def calls(deck_lines):
    """Every command of the deck as (PyMAPDL method name, {parameter: value})."""
    python = "\n".join(convert_apdl_block(deck_lines, only_commands=True, print_com=False))
    found = []

    def walk(body):
        for node in body:
            if isinstance(node, ast.With):
                walk(node.body)
                continue
            call = node.value if isinstance(node, ast.Expr) else None
            if not (isinstance(call, ast.Call) and isinstance(call.func, ast.Attribute)) or call.keywords:
                raise Bad(f"PyMAPDL turned a line into something unexpected: {ast.unparse(node)}")
            found.append((call.func.attr, [ast.literal_eval(a) for a in call.args]))

    walk(ast.parse(python).body)
    out = []
    for name, args in found:
        if name == "run":
            text = args[0]
            if text == "/GOPR":  # added by the converter, not in the deck
                continue
            if text.startswith("("):
                out.append(("format", {"text": text}))
                continue
            head, *args = text.split(",")
            if head.upper() not in STAR:
                raise Bad(f"PyMAPDL has no command '{head}' (line '{text}')")
            name = STAR[head.upper()]
            if name is None:
                out.append((head.upper(), {}))
                continue
        method = getattr(Mapdl, name, None)
        if method is None:
            raise Bad(f"PyMAPDL has no method '{name}'")
        params = [p for p in inspect.signature(method).parameters.values()
                  if p.name != "self" and p.kind == p.POSITIONAL_OR_KEYWORD]
        if len(args) > len(params):
            raise Bad(f"{name}: {len(args)} arguments, the Ansys command takes at most {len(params)}")
        out.append((name, {p.name: a for p, a in zip(params, args)}))
    written = sum(1 for l in deck_lines if l.strip() and not l.lstrip().startswith("!"))
    if written != len(out):
        raise Bad(f"the deck has {written} command lines, PyMAPDL read {len(out)}")
    return out


def replay(cmds):
    """Nodes and the loads each LSWRITE captured."""
    nodes, current, steps = {}, {}, []
    for name, a in cmds:
        if name == "n":
            nodes[int(a["node"])] = (float(a["x"]), float(a["y"]), float(a["z"]))
        elif name == "et" and str(a["ename"]).upper() != "BEAM188":
            raise Bad(f"element type {a['ename']}, expected BEAM188")
        elif name == "f":
            lab = str(a["lab"]).upper()
            if lab not in LABELS:
                raise Bad(f"force label {lab}, ALDER writes {sorted(LABELS)}")
            current[(int(a["node"]), lab)] = float(a["value"])
        elif name == "fdele":
            if (str(a["node"]).upper(), str(a["lab"]).upper()) != ("ALL", "ALL"):
                raise Bad("FDELE must delete ALL,ALL")
            current = {}
        elif name == "lswrite":
            if int(a["lsnum"]) != len(steps) + 1:
                raise Bad(f"LSWRITE,{a['lsnum']} out of order")
            steps.append(dict(current))
    if not steps:
        raise Bad("the deck writes no load step")
    if any(s.keys() != steps[0].keys() for s in steps):
        raise Bad("load steps state different nodes or labels, so loads could carry over between steps")
    return nodes, steps


def close(a, b, rel, floor):
    return abs(a - b) <= rel * max(abs(a), abs(b), floor)


def verify(deck_lines, rows, loads_json):
    nodes, steps = replay(calls(deck_lines))
    sets = {}
    for r in rows:
        sets.setdefault(int(r["set_id"]), []).append(r)
    if len(sets) != len(steps):
        raise Bad(f"{len(steps)} load steps in the deck, {len(sets)} load sets in the CSV")
    xyz = {int(r["node_id"]): tuple(float(r[k]) for k in ("x_m", "y_m", "z_m")) for r in rows}
    if nodes:  # a --check-model deck carries the nodes
        if nodes.keys() != xyz.keys() or any(
            not close(a, b, 1e-8, 1e-9) for n in nodes for a, b in zip(nodes[n], xyz[n])
        ):
            raise Bad("the nodes PyMAPDL reads differ from the CSV")
    for i, (step, group) in enumerate(zip(steps, sets.values()), 1):
        want = {(int(r["node_id"]), lab): float(r[col]) for r in group for lab, col in LABELS.items() if float(r[col])}
        got = {k: v for k, v in step.items() if v}
        if got.keys() != want.keys() or any(not close(got[k], want[k], 1e-8, 1e-30) for k in want):
            raise Bad(f"load step {i}: the loads PyMAPDL reads differ from the CSV")
    if loads_json:  # wing: root resultant against `alder loads`, which does not use the FEA crate
        cases = json.load(open(loads_json))["cases"]
        if len(cases) != len(steps):
            raise Bad(f"{len(steps)} load steps, {len(cases)} cases in {loads_json}")
        root = xyz[min(xyz)]
        for i, (step, case) in enumerate(zip(steps, cases), 1):
            shear = mx = my = 0.0
            for (n, lab), v in step.items():
                if lab == "FZ":
                    shear += v
                    mx += v * (xyz[n][1] - root[1])
                    my -= v * (xyz[n][0] - root[0])
                elif lab == "MX":
                    mx += v
                else:
                    my += v
            ref = case["root_limit"]
            scale = max(abs(ref["shear_n"]), abs(ref["mx_nm"]), abs(ref["my_nm"]))
            for label, got, want in (("shear", shear, ref["shear_n"]), ("Mx", mx, ref["mx_nm"]), ("My", my, ref["my_nm"])):
                if not close(got, want, 1e-6, scale):
                    raise Bad(f"load step {i}: root {label} {got:.6e}, 'alder loads' says {want:.6e}")
    return len(steps), sum(1 for _ in deck_lines)


def selftest(deck_lines, rows, loads_json):
    """Each deliberate fault in the deck must be reported."""
    first = next(i for i, l in enumerate(deck_lines) if l.startswith("F,") and float(l.split(",")[3]) != 0)
    node, lab, value = deck_lines[first].split(",")[1:]

    def put(*new):
        return deck_lines[:first] + list(new) + deck_lines[first + 1:]

    faults = {
        "changed value": put(f"F,{node},{lab},{float(value) * 1.001:.9e}"),
        "lost load": put(),
        "wrong label": put(f"F,{node},FX,{value}"),
        "extra arguments": put(f"F,{node},{lab},{value},1,2,3,4,5,6"),
        "unknown command": put(deck_lines[first], "BOGUS,1,2"),
        "lost load step": [l for l in deck_lines if l != f"LSWRITE,{sum(x.startswith('LSWRITE') for x in deck_lines)}"],
    }
    for name, lines in faults.items():
        try:
            verify(lines, rows, loads_json)
        except (Bad, ValueError, KeyError) as e:
            print(f"  self-test '{name}' caught: {e}")
        else:
            raise Bad(f"self-test: the fault '{name}' was not caught")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("deck")
    ap.add_argument("csv")
    ap.add_argument("--loads", help="wing only, limit level: `alder loads --json` output")
    ap.add_argument("--selftest", action="store_true", help="also check that deliberate faults are caught")
    a = ap.parse_args()
    lines = open(a.deck).read().splitlines()
    rows = list(csv.DictReader(open(a.csv, newline="")))
    try:
        n, total = verify(lines, rows, a.loads)
        print(f"OK {a.deck}: PyMAPDL reads {total} lines, {n} load steps equal the CSV"
              + (" and 'alder loads'" if a.loads else ""))
        if a.selftest:
            selftest(lines, rows, a.loads)
    except Bad as e:
        sys.exit(f"FAIL {a.deck}: {e}")


main()

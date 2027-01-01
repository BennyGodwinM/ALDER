#!/usr/bin/env python3
"""Run the ALDER CalculiX/Abaqus check deck through Code_Aster (linear beam model, POU_D_T) and compare
the tip displacement with the closed-form Euler-Bernoulli cantilever for the same nodal loads.

usage: verify_aster.py <alder_fea_calculix.inp made with --check-model> [--run-aster run_aster] [--tol 0.05]
Code_Aster 18.x from conda-forge: micromamba create -n aster -c conda-forge code-aster; pass
--run-aster "micromamba run -n aster run_aster". Not part of CI. Exits 1 above the tolerance.
Code_Aster geometric nonlinearity (POU_D_T_GD) is NOT covered: the tangent matrix was singular on this model.
"""
import argparse, json, os, re, shlex, subprocess, sys, tempfile

ap = argparse.ArgumentParser()
ap.add_argument("inp"); ap.add_argument("--run-aster", default="run_aster"); ap.add_argument("--tol", type=float, default=0.05)
a = ap.parse_args()
E_, I_, J_, A_ = 7.0e10, 0.1**4 / 12.0, 0.1406 * 0.1**4, 0.01  # as written by `--check-model` (0.1 m square)

text = open(a.inp).read()
nodes, sec = {}, None
for l in text.splitlines():
    if l.startswith("*NODE") and "PRINT" not in l: sec = "n"; continue
    if l.startswith("*"): sec = None
    if sec == "n":
        i, x, y, z = l.split(","); nodes[int(i)] = (float(x), float(y), float(z))
ids = sorted(nodes, key=lambda i: nodes[i][1])
root, tip = ids[0], ids[-1]
# the wing stick is swept: distances are measured along the beam, and a couple bends it by its part normal to it
dx, dy = nodes[tip][0] - nodes[root][0], nodes[tip][1] - nodes[root][1]
L = (dx * dx + dy * dy) ** 0.5
tx, ty = dx / L, dy / L
steps = [{(int(g), int(d)): float(v) for g, d, v in re.findall(r"^(\d+), (\d), (\S+)$", s, re.M)}
         for s in re.split(r"\n\*STEP\n", text)[1:]]

work = tempfile.mkdtemp()
mail = "TITRE\nalder\nFINSF\nCOOR_3D\n" + "".join(f"N{i} {nodes[i][0]!r} {nodes[i][1]!r} {nodes[i][2]!r}\n" for i in ids) + "FINSF\nSEG2\n"
mail += "".join(f"M{k+1} N{ids[k]} N{ids[k+1]}\n" for k in range(len(ids) - 1)) + "FINSF\n"
mail += "GROUP_MA NOM=BEAM\n" + " ".join(f"M{k+1}" for k in range(len(ids) - 1)) + "\nFINSF\n"
mail += "".join(f"GROUP_NO NOM=G{i}\nN{i}\nFINSF\n" for i in ids) + "FIN\n"
open(os.path.join(work, "m.mail"), "w").write(mail)
json.dump({"root": f"G{root}", "tip": f"G{tip}", "n": len(ids),
           "loads": [{f"{g},{d}": v for (g, d), v in s.items()} for s in steps]}, open(os.path.join(work, "in.json"), "w"))
comm = f"""
DEBUT(LANG='EN')
import json
d=json.load(open('{work}/in.json'))
mesh=LIRE_MAILLAGE(FORMAT='ASTER',UNITE=20)
mat=DEFI_MATERIAU(ELAS=_F(E={E_},NU=0.3,RHO=2700.))
chm=AFFE_MATERIAU(MAILLAGE=mesh,AFFE=_F(TOUT='OUI',MATER=mat))
mo=AFFE_MODELE(MAILLAGE=mesh,AFFE=_F(TOUT='OUI',PHENOMENE='MECANIQUE',MODELISATION='POU_D_T'))
car=AFFE_CARA_ELEM(MODELE=mo,POUTRE=_F(GROUP_MA='BEAM',SECTION='GENERALE',CARA=('A','IY','IZ','JX','AY','AZ'),VALE=({A_},{I_},{I_},{J_},1.2,1.2)),
    ORIENTATION=_F(GROUP_MA='BEAM',CARA='VECT_Y',VALE=(0.,0.,1.)))
cl=AFFE_CHAR_MECA(MODELE=mo,DDL_IMPO=_F(GROUP_NO=d['root'],DX=0,DY=0,DZ=0,DRX=0,DRY=0,DRZ=0))
out=[]
names={{3:'FZ',4:'MX',5:'MY'}}
for L in d['loads']:
    if not L:  # a case with no load on the wing: nothing to solve, and Aster refuses an empty load
        out.append(0.0)
        continue
    fl=[]
    for key,v in L.items():
        g,k=key.split(',')
        fl.append(_F(GROUP_NO='G'+g,**{{names[int(k)]:v}}))
    ch=AFFE_CHAR_MECA(MODELE=mo,FORCE_NODALE=fl)
    r=MECA_STATIQUE(MODELE=mo,CHAM_MATER=chm,CARA_ELEM=car,EXCIT=(_F(CHARGE=cl),_F(CHARGE=ch)))
    sf=r.getField('DEPL',r.getLastIndex()).toSimpleFieldOnNodes()
    vals,_=sf.toNumpy()
    out.append(float(vals[d['n']-1][list(sf.getComponents()).index('DZ')]))
json.dump(out,open('{work}/out.json','w'))
FIN()
"""
open(os.path.join(work, "c.comm"), "w").write(comm)
open(os.path.join(work, "c.export"), "w").write(f"P actions make_etude\nP version stable\nP ncpus 1\nP memory_limit 2000\nP time_limit 600\n"
    f"F comm {work}/c.comm D 1\nF mail {work}/m.mail D 20\nR repe {work}/out R 0\n")
p = subprocess.run(shlex.split(a.run_aster) + [os.path.join(work, "c.export")], cwd=work, capture_output=True, text=True)
if not os.path.exists(os.path.join(work, "out.json")):
    sys.exit("Code_Aster failed; last output:\n" + p.stdout[-1500:] + p.stderr[-500:])
uz = json.load(open(os.path.join(work, "out.json")))

bad = 0
for k, (s, got) in enumerate(zip(steps, uz), 1):
    want = 0.0
    for (g, dof), v in s.items():
        al = (nodes[g][0] - nodes[root][0]) * tx + (nodes[g][1] - nodes[root][1]) * ty
        if dof == 3: want += v * al * al * (3 * L - al) / (6 * E_ * I_)
        elif dof == 4: want += v * ty * al * (2 * L - al) / (2 * E_ * I_)
        elif dof == 5: want -= v * tx * al * (2 * L - al) / (2 * E_ * I_)
    err = abs(got - want) / max(abs(want), 1e-30)
    print(f"case {k:2d}: aster tip uz {got:.6e}  closed form {want:.6e}  diff {100*err:.2f} %")
    bad += err > a.tol
print("FAIL" if bad else "OK", f"({len(steps)} cases, tol {100*a.tol:.1f} %)")
sys.exit(1 if bad else 0)

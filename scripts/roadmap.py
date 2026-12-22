#!/usr/bin/env python3
"""Build the Gantt roadmap page and the README status image from GitHub milestones and issues.

Usage: roadmap.py OUTPUT.html [--repo OWNER/NAME]
Also writes status.svg next to OUTPUT.html; the README shows it from the Pages site.
Needs the `gh` CLI (or GH_TOKEN) for live data. Planned windows live in docs/roadmap.toml.
"""
import datetime as dt, html, json, re, subprocess, sys, tomllib, pathlib

root = pathlib.Path(__file__).resolve().parent.parent
out = pathlib.Path(sys.argv[1])
repo = sys.argv[sys.argv.index("--repo") + 1] if "--repo" in sys.argv else "BennyGodwinM/ALDER"

def gh(path):
    r = subprocess.run(["gh", "api", "--paginate", f"repos/{repo}/{path}"], capture_output=True, text=True, check=True)
    # --paginate concatenates JSON arrays: "[..][..]"
    dec, s, items = json.JSONDecoder(), r.stdout.strip(), []
    while s:
        v, i = dec.raw_decode(s); items += v; s = s[i:].lstrip()
    return items

def day(s):
    return dt.date.fromisoformat(s[:10]) if s else None

plan = {m["number"]: m for m in tomllib.loads((root / "docs/roadmap.toml").read_text())["milestone"]}
miles = gh("milestones?state=all&per_page=100")
issues = [i for i in gh("issues?state=all&per_page=100") if "pull_request" not in i]
today = dt.datetime.now(dt.timezone.utc).date()

def order(m):
    n = re.match(r"M(\d+)", m["title"])
    return (int(n[1]) if n else m["number"], m["number"])

def shipped(i):
    """Dates from a "Shipped: YYYY-MM-DD to YYYY-MM-DD" line, for issues filed after the work."""
    d = re.search(r"^Shipped: (\d{4}-\d\d-\d\d) to (\d{4}-\d\d-\d\d)\s*$", i.get("body") or "", re.M)
    return (day(d[1]), day(d[2])) if d else None

rows = []  # (kind, label, start, end, done_fraction, state, url)
for m in sorted(miles, key=order):
    p = plan.get(m["number"])
    if not p: continue
    start, end = p["start"], day(m["due_on"]) or p["end"]
    mi = [i for i in issues if i.get("milestone") and i["milestone"]["number"] == m["number"]]
    closed = sum(i["state"] == "closed" for i in mi)
    rows.append(("m", m["title"], start, end, closed / len(mi) if mi else 0, f"{closed}/{len(mi)} issues closed", m["html_url"]))
    for i in sorted(mi, key=lambda i: i["number"]):
        if i["state"] == "closed" and shipped(i):
            s, e = shipped(i)
        elif i["state"] == "closed":
            s = max(start, day(i["created_at"])); e = max(s, day(i["closed_at"]))
        else:
            s, e = start, end
        rows.append(("i", f"#{i['number']} {i['title']}", s, e, 1.0 if i["state"] == "closed" else 0.0, i["state"], i["html_url"]))

lo = min(r[2] for r in rows); hi = max(r[3] for r in rows)
lo = lo - dt.timedelta(days=lo.weekday())  # start on Monday
span = (hi - lo).days + 7
LW, DW, RH, TOP = 430, 9, 26, 54
W, H = LW + span * DW + 20, TOP + len(rows) * RH + 16
X = lambda d: LW + (d - lo).days * DW
e = html.escape
svg = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" role="img" aria-label="ALDER roadmap Gantt chart">']
d = lo
while d <= lo + dt.timedelta(days=span):
    if d.day <= 7:
        svg.append(f'<line class="grid month" x1="{X(d)}" x2="{X(d)}" y1="8" y2="{H-8}"/><text class="axis" x="{X(d)+4}" y="22">{d.strftime("%b %Y")}</text>')
    else:
        svg.append(f'<line class="grid" x1="{X(d)}" x2="{X(d)}" y1="30" y2="{H-8}"/>')
    svg.append(f'<text class="axis small" x="{X(d)+2}" y="44">{d.day}</text>')
    d += dt.timedelta(days=7)
for n, (kind, label, s, en, frac, st, url) in enumerate(rows):
    y = TOP + n * RH
    if kind == "m": svg.append(f'<rect class="band" x="0" y="{y}" width="{W}" height="{RH}"/>')
    x0, x1 = X(s), max(X(en) + DW, X(s) + 6)
    cls = "ms" if kind == "m" else ("done" if st == "closed" else "open")
    tip = f"{label} ({s} to {en}; {st})"
    svg.append(f'<a href="{e(url)}"><title>{e(tip)}</title>'
               f'<text class="lbl {"mlbl" if kind=="m" else ""}" x="{8 if kind=="m" else 22}" y="{y+17}">{e(label if len(label)<62 else label[:60]+"…")}</text>'
               f'<rect class="bar {cls}" x="{x0}" y="{y+(5 if kind=="m" else 7)}" width="{x1-x0}" height="{RH-(10 if kind=="m" else 14)}" rx="3"/>')
    if kind == "m" and frac:
        svg.append(f'<rect class="bar prog" x="{x0}" y="{y+5}" width="{(x1-x0)*frac:.1f}" height="{RH-10}" rx="3"/>')
    svg.append('</a>')
tx = X(today)
svg.append(f'<line class="today" x1="{tx}" x2="{tx}" y1="30" y2="{H-8}"/><text class="todaylbl" x="{tx+3}" y="{H-1}">today</text></svg>')

total = [r for r in rows if r[0] == "i"]; done = [r for r in total if r[5] == "closed"]
page = f'''<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>ALDER roadmap</title><link rel="icon" href="../favicon.svg"><meta http-equiv="refresh" content="3600">
<style>
:root{{--bg:#f3f5f8;--fg:#11151b;--mut:#56606e;--grid:#d8dee7;--band:#eef3fc;--blue:#1f5fd6;--green:#12804f;--open:#c9d6e8;--card:#fff}}
@media(prefers-color-scheme:dark){{:root{{--bg:#000;--fg:#ececec;--mut:#8c8c8c;--grid:#262626;--band:#0a0a0a;--blue:#5a9cf8;--green:#4ac28a;--open:#1f3a66;--card:#121212}}}}
body{{margin:0;font:14px/1.5 Inter,system-ui,sans-serif;background:var(--bg);color:var(--fg)}}
header,main{{max-width:1200px;margin:auto;padding:0 20px}} header{{display:flex;align-items:center;gap:16px;padding-top:20px}}
header img{{height:34px}} nav{{margin-left:auto}} nav a{{margin-left:16px}} a{{color:var(--blue)}}
h1{{font-size:26px;margin:20px 0 4px}} .sub{{color:var(--mut);margin:0 0 16px}}
.stats{{display:flex;gap:12px;flex-wrap:wrap;margin-bottom:16px}} .stat{{background:var(--card);border:1px solid var(--grid);border-radius:8px;padding:8px 14px}}
.stat b{{font-size:20px;display:block}} .scroll{{overflow-x:auto;border:1px solid var(--grid);border-radius:8px}}
svg{{display:block;font:12px Inter,system-ui,sans-serif}} .grid{{stroke:var(--grid)}} .grid.month{{stroke:var(--mut)}}
.axis{{fill:var(--mut)}} .axis.small{{font-size:10px}} .band{{fill:var(--band)}} .lbl{{fill:var(--fg)}} .mlbl{{font-weight:700}}
.bar.ms{{fill:var(--open)}} .bar.prog{{fill:var(--blue)}} .bar.done{{fill:var(--green)}} .bar.open{{fill:var(--open)}}
.today{{stroke:#e76624;stroke-width:2;stroke-dasharray:4 3}} .todaylbl{{fill:#e76624;font-size:11px}}
.legend{{display:flex;gap:18px;color:var(--mut);font-size:13px;margin:12px 0}} .legend i{{display:inline-block;width:12px;height:12px;border-radius:3px;margin-right:6px;vertical-align:-1px}}
footer{{color:var(--mut);font-size:13px;padding:8px 0 40px}}
</style></head><body>
<header><a href="../"><img src="../brand/alder-wordmark-light.svg" alt="ALDER"></a><nav><a href="../">User guide</a><a href="https://github.com/{repo}">GitHub</a></nav></header>
<main><h1>Roadmap</h1>
<p class="sub">Milestones and issues for ALDER, rebuilt from GitHub every hour. Planned windows are estimates in <a href="https://github.com/{repo}/blob/main/docs/roadmap.toml">docs/roadmap.toml</a>.</p>
<div class="stats"><div class="stat"><b>{len(done)}/{len(total)}</b>issues closed</div><div class="stat"><b>{sum(r[0]=="m" for r in rows)}</b>milestones</div><div class="stat"><b>{today.isoformat()}</b>data as of (UTC)</div></div>
<div class="scroll">{"".join(svg)}</div>
<div class="legend"><span><i style="background:var(--open)"></i>planned window</span><span><i style="background:var(--blue)"></i>milestone progress</span><span><i style="background:var(--green)"></i>closed issue</span><span><i style="background:#e76624"></i>today</span></div>
<footer>Generated {dt.datetime.now(dt.timezone.utc):%Y-%m-%d %H:%M} UTC by scripts/roadmap.py. Click a bar for its GitHub page.</footer></main></body></html>'''
out.parent.mkdir(parents=True, exist_ok=True)
out.write_text(page)

# Status image for the README: one line per milestone. main requires checks on every commit, so the
# README cannot be rewritten by a bot; it embeds this file from the Pages site instead.
rel = subprocess.run(["gh", "api", f"repos/{repo}/releases/latest", "--jq", ".tag_name"], capture_output=True, text=True)
release = rel.stdout.strip() if rel.returncode == 0 else "none yet"
ms = [r for r in rows if r[0] == "m"]
SW, SRH, STOP = 840, 24, 92

def meter(x, y, width, frac):
    fill = f'<rect class="fill" x="{x}" y="{y}" width="{width*frac:.1f}" height="10" rx="3"/>' if frac else ""
    return f'<rect class="track" x="{x}" y="{y}" width="{width}" height="10" rx="3"/>{fill}'

share = len(done) / len(total) if total else 0
s = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SW} {STOP+len(ms)*SRH+28}" width="{SW}" role="img" aria-label="ALDER milestone progress">',
     "<style>svg{font:13px system-ui,sans-serif}.bg{fill:#fff;stroke:#d8dee7}text{fill:#11151b}.mut{fill:#56606e}.track{fill:#c9d6e8}.fill{fill:#1f5fd6}"
     "@media(prefers-color-scheme:dark){.bg{fill:#0d1117;stroke:#30363d}text{fill:#ececec}.mut{fill:#8c8c8c}.track{fill:#1f3a66}.fill{fill:#5a9cf8}}</style>",
     f'<rect class="bg" x="0.5" y="0.5" width="{SW-1}" height="{STOP+len(ms)*SRH+27}" rx="8"/>',
     f'<text x="16" y="28" font-weight="700">{len(done)} of {len(total)} planned issues closed ({round(100*share)}%)</text>',
     f'<text class="mut" x="{SW-16}" y="28" text-anchor="end">Latest release {e(release)} · updated {today:%d %b %Y} (UTC)</text>',
     meter(16, 40, SW - 32, share),
     '<text class="mut" x="16" y="76">Milestone</text><text class="mut" x="430" y="76">State</text>'
     '<text class="mut" x="520" y="76">Planned end</text><text class="mut" x="640" y="76">Progress</text>']
for n, (_, label, start, end, frac, count, _url) in enumerate(ms):
    y = STOP + n * SRH + 8
    state = "Done" if frac == 1 else "In progress" if start <= today else "Planned"
    s.append(f'<text x="16" y="{y}">{e(label)}</text><text x="430" y="{y}">{state}</text>'
             f'<text x="520" y="{y}">{end:%d %b %Y}</text>{meter(640, y-9, 120, frac)}'
             f'<text class="mut" x="{SW-16}" y="{y}" text-anchor="end">{count.split()[0]}</text>')
s.append(f'<text class="mut" x="16" y="{STOP+len(ms)*SRH+16}">Planned windows are estimates, not commitments.</text></svg>')
(out.parent / "status.svg").write_text("".join(s))
print(f"wrote {out}: {len(rows)} rows")

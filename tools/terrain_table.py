#!/usr/bin/env python3 -I
"""Regenerate the families and catalogue tables in TERRAIN.md (working documents) from crates/pixbots_sim/src/recipes.rs."""
import re
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import workdocs
doc = open(workdocs.path("TERRAIN.md")).read()
src = open("crates/pixbots_sim/src/recipes.rs").read()
ids = dict(re.findall(r"pub const (\w+): u16 = (\d+);", src))
rows = re.findall(r'a!\(art::(\w+), "([^"]+)", Class::(\w+), \[([\d.]+), ([\d.]+), ([\d.]+)\], ([\d.]+)\)', src)
fam = {}
for m in re.finditer(r"Family::(\w+) => Palette \{ centre: &\[([^\]]*)\], blockers: &\[([^\]]*)\], cover: &\[([^\]]*)\], area: &\[([^\]]*)\], destructibles: &\[([^\]]*)\], nests: &\[([^\]]*)\] \}", src):
    names = set()
    for g in m.groups()[1:]:
        names |= {x.strip() for x in g.split(",") if x.strip()}
    fam[m.group(1)] = names
nm = {n: t for n, t, *_ in rows}
gm = dict(re.findall(r'Family::(\w+) => "([^"]+)",\n', src[src.index("pub fn g_maps"):]))
t1 = ["| Family | G maps | Pieces |", "|---|---|---|"]
for f in gm:
    t1.append(f"| {f.lower()} | {gm[f]} | {', '.join(sorted(nm.get(n, n) for n in fam.get(f, []))) or 'the original pillars'} |")
t2 = ["| Id | Piece | Class | Size (half x, y, z m) | Parameter |", "|---|---|---|---|---|"]
for n, t, c, x, y, z, p in rows:
    par = {"Rough": f"speed x{p}", "Hazard": f"{p} damage/s", "Spawner": f"{p} hit points", "Destructible": f"{p} hit points"}.get(c, "-")
    t2.append(f"| {ids[n]} | {t} | {c.lower()} | {x}, {y}, {z} | {par} |")
a = doc.index("| Family | G maps | Pieces |"); b = doc.index("## Catalogue")
doc = doc[:a] + "\n".join(t1) + "\n\n" + doc[b:]
a = doc.index("| Id | Piece |"); b = doc.index("## How a table is made")
doc = doc[:a] + "\n".join(t2) + "\n\n" + doc[b:]
open(workdocs.path("TERRAIN.md"), "w").write(doc)
print("terrain tables regenerated:", len(rows), "pieces,", len(gm), "families")

"""Joins the results of the jobs."""
import glob, json, os, statistics, sys


def noise(a, b):
    """How far the medians of two sets of runs can be apart by chance, like tools/arena in Loom."""
    worst = 0
    for values in (a, b):
        middle = statistics.median(values)
        spread = statistics.median([abs(v - middle) for v in values])
        worst = max(worst, 3 * 1.2533 * 1.4826 * spread * (2 / len(values)) ** .5 / middle)
    return worst


rows = []
for path in sorted(glob.glob(f"{sys.argv[1]}/out-*/*.json")):
    if path.endswith(".maps.json") or "shots" in path:
        continue
    place = os.path.basename(os.path.dirname(path)).split("-")
    got = json.load(open(path))
    kinds = list(got)
    if any(not got[k] for k in kinds):
        print("MISSING", path, {k: len(v) for k, v in got.items()})
        continue
    base = list(zip(*got[kinds[0]]))
    for kind in kinds[1:]:
        head = list(zip(*got[kind]))
        cells = []
        for a, b in zip(base, head):
            m, n = statistics.median(a), statistics.median(b)
            cells.append((m, n, n / m - 1, noise(a, b)))
        rows.append((place[1], place[2], place[3], kind, os.path.basename(path)[:-5], cells))
rows.sort()
print(f"{'system':6} {'display':8} {'set':6} {'library':8} {'scene':23} {'cpu ms':>15} {'change':>7} {'noise':>6} {'memory MB':>15} {'change':>7} {'noise':>6} {'p95 ms':>13} {'change':>7}")
for system, display, part, kind, scene, ((c0, c1, c, cn), (m0, m1, m, mn), (p0, p1, p, pn)) in rows:
    marks = ""
    if c > max(.03, cn): marks += " TIME"
    if m > max(.03, mn): marks += " MEMORY"
    if p > max(.05, pn) and c > -.03: marks += " P95"
    if c <= -max(.03, cn): marks += " +time"
    if m <= -max(.03, mn): marks += " +memory"
    print(f"{system:6} {display:8} {part:6} {kind:8} {scene:23} {c0:7.2f}{c1:8.2f} {c * 100:+6.1f}% {cn * 100:5.1f}% {m0:7.1f}{m1:8.1f} {m * 100:+6.1f}% {mn * 100:5.1f}% {p0:6.2f}{p1:7.2f} {p * 100:+6.1f}%{marks}")

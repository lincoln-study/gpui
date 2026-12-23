"""Time, cycles and memory of scenes, every build in turns. Lines of the plan: turns | scenes | builds."""
import statistics
from common import *

rows = {}


def middle(runs, value):
    return statistics.median([value(run) for run in runs])


def measure(turns, scenes, names):
    print(f"\n{'scene':22}{'build':10}{'ms/frame':>9}{'vs first':>9}{'Mcycles':>9}{'peak MB':>9}{'settled':>9}{'frame p50':>10}{'p95':>8}{'wall s':>8}   runs", flush=True)
    for scene in scenes:
        for turn in range(turns):
            for name in names if turn % 2 == 0 else reversed(names):
                report = bench(name, scene)
                if report:
                    rows.setdefault((scene, name), []).append(report)
        base = None
        for name in names:
            runs = rows.get((scene, name), [])
            if not runs:
                continue
            time = [r["processMs"] / r["frames"] for r in runs]
            cycles = [(r.get("megaCycles") or 0) / r["frames"] for r in runs]
            memory = [r["peakMegabytes"] for r in runs]
            best = statistics.median(cycles) or statistics.median(time)
            base = base or best
            print(f"{scene:22}{name:10}{statistics.median(time):9.2f}{100 * (best / base - 1):8.1f}%{statistics.median(cycles):9.1f}{statistics.median(memory):9.1f}{middle(runs, lambda r: (r.get('settled') or {}).get('peakMegabytes', 0)):9.1f}"
                  f"{middle(runs, lambda r: percentile(r['frameMs'], .5)):10.2f}{middle(runs, lambda r: percentile(r['frameMs'], .95)):8.2f}{middle(runs, lambda r: r['wallMs']) / 1000:8.1f}"
                  f"   {' '.join(f'{t:.1f}/{c:.0f}/{m:.1f}' for t, c, m in zip(time, cycles, memory))}", flush=True)
        same = rows.get((scene, names[0]), [])
        if len(same) > 3:
            halves = [statistics.median((r.get("megaCycles") or 0) / r["frames"] for r in same[at::2]) for at in (0, 1)]
            print(f"      noise: {names[0]} against itself, every other run, {100 * (halves[1] / halves[0] - 1):+.1f}% cycles" if halves[0] else "      no cycles", flush=True)
        for name in names:
            runs = [r for r in rows.get((scene, name), []) if r["lab"]]
            if runs:
                print(f"      {name:10}" + " ".join(key + "=" + "/".join(f"{middle(runs, lambda r: r['lab'][key][i]):.2f}" for i in range(len(runs[0]["lab"][key]))) for key in runs[0]["lab"]), flush=True)


for line in pathlib.Path(sys.argv[1]).read_text().split("\n"):
    if line.strip() and not line.startswith("#"):
        turns, scenes, names = (part.split() for part in line.split("|"))
        measure(int(turns[0]), scenes if scenes != ["all"] else SCENES, names if names != ["all"] else variants())
(RESULT / f"{pathlib.Path(sys.argv[1]).stem}.json").write_text(json.dumps([{"scene": s, "build": n, "runs": r} for (s, n), r in rows.items()]))

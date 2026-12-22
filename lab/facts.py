"""Time, cycles and memory of the scenes, three runs each."""
import statistics
from common import *

names = variants()
print(f"{'scene':22}{'build':10}{'ms/frame':>9}{'Mcycles':>9}{'peak MB':>9}{'frame p50':>10}{'p95':>8}{'wall s':>8}   runs", flush=True)
rows = {}
for scene in SCENES:
    for turn in range(3):
        for name in names if turn % 2 == 0 else reversed(names):
            report = bench(name, scene)
            if report:
                rows.setdefault((scene, name), []).append(report)
    for name in names:
        runs = rows.get((scene, name), [])
        if not runs:
            continue
        time = [r["processMs"] / r["frames"] for r in runs]
        cycles = [r.get("megaCycles") or 0 for r in runs]
        memory = [r["peakMegabytes"] for r in runs]
        print(f"{scene:22}{name:10}{statistics.median(time):9.2f}{statistics.median(cycles):9.0f}{statistics.median(memory):9.1f}"
              f"{statistics.median([percentile(r['frameMs'], .5) for r in runs]):10.2f}{statistics.median([percentile(r['frameMs'], .95) for r in runs]):8.2f}{statistics.median([r['wallMs'] for r in runs]) / 1000:8.1f}"
              f"   {' '.join(f'{t:.1f}/{c:.0f}/{m:.1f}' for t, c, m in zip(time, cycles, memory))}", flush=True)
(RESULT / "facts.json").write_text(json.dumps([{"scene": s, "build": n, "runs": r} for (s, n), r in rows.items()]))

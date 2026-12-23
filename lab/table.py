"""Markdown tables from the numbers that lab/facts.py saved: table.py plan-1.json [base] [fix]"""
import json, statistics, sys
rows = {(row["scene"], row["build"]): row["runs"] for row in json.load(open(sys.argv[1], encoding="utf-8"))}
base, fix = (sys.argv[2:4] + ["base", "fix"][len(sys.argv[2:4]):])[:2]
scenes = list(dict.fromkeys(scene for scene, _ in rows))
p95 = lambda run: sorted(run["frameMs"])[-(-len(run["frameMs"]) * 95 // 100) - 1]
values = {"cycles": lambda r: r["megaCycles"] / r["frames"], "time": lambda r: r["processMs"] / r["frames"], "p95": p95, "memory": lambda r: r["peakMegabytes"], "settled": lambda r: (r.get("settled") or {}).get("peakMegabytes", 0), "wall": lambda r: r["wallMs"] / r["frames"]}
data = {(s, b, k): [f(r) for r in rows[s, b]] for s, b in rows for k, f in values.items()}
middle = lambda s, b, k: statistics.median(data[s, b, k])
change = lambda s, k: f"{100 * (middle(s, fix, k) / middle(s, base, k) - 1):+.1f}%".replace("-", "−") if middle(s, base, k) else "?"
scenes.sort(key=lambda s: middle(s, fix, "cycles") / middle(s, base, "cycles"))
print("| Scene | Megacycles before | After | Change | CPU time before, ms | After | Change |\n|---|---:|---:|---:|---:|---:|---:|")
for s in scenes:
    print(f"| `{s}` | {middle(s, base, 'cycles'):.1f} | {middle(s, fix, 'cycles'):.1f} | {change(s, 'cycles')} | {middle(s, base, 'time'):.2f} | {middle(s, fix, 'time'):.2f} | {change(s, 'time')} |")
print("\n| Scene | Peak memory before, MB | After | Change | Settled memory before, MB | After | Change | p95 before, ms | After |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
for s in scenes:
    print(f"| `{s}` | {middle(s, base, 'memory'):.1f} | {middle(s, fix, 'memory'):.1f} | {change(s, 'memory')} | {middle(s, base, 'settled'):.1f} | {middle(s, fix, 'settled'):.1f} | {change(s, 'settled')} | {middle(s, base, 'p95'):.2f} | {middle(s, fix, 'p95'):.2f} |")
print("\nFor me, not for the text: every run, and whether the two builds overlap")
for s in scenes:
    for k in values:
        one, two = data[s, base, k], data[s, fix, k]
        print(f"{s:22}{k:8}{len(one)}+{len(two)} runs  {base} {min(one):.2f}..{max(one):.2f}  {fix} {min(two):.2f}..{max(two):.2f}  {'apart' if max(two) < min(one) or max(one) < min(two) else 'overlap'}")

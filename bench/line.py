"""Prints how the memory of the process grows while a scene runs."""
import json, os, subprocess, sys, time

scene = sys.argv[1]
os.makedirs("out", exist_ok=True)
app, out = os.path.abspath("LoomDesktop"), os.path.abspath("out/line.json")
for tuned in ({}, {"MALLOC_ARENA_MAX": "1"}, {"MALLOC_TRIM_THRESHOLD_": "131072", "MALLOC_MMAP_THRESHOLD_": "131072"}):
    process = subprocess.Popen([f"{app}/LoomDesktop", "--bench", scene, "--json", out], cwd=app, stderr=subprocess.DEVNULL, env={**os.environ, **tuned})
    began, rows = time.time(), []
    while process.poll() is None:
        try:
            got = dict(line.split(":", 1) for line in open(f"/proc/{process.pid}/status"))
            rows.append((time.time() - began, *(int(got[k].split()[0]) >> 10 for k in ("RssAnon", "RssFile", "RssShmem", "VmHWM"))))
        except (OSError, KeyError):
            pass
        time.sleep(0.02)
    print(scene, tuned or "as it is", "peak", json.load(open(out))["peakMegabytes"], "samples", len(rows))
    step = max(1, len(rows) // 28)
    print("  time s  " + " ".join(f"{r[0]:5.1f}" for r in rows[::step]))
    for i, name in enumerate(("anon", "file", "shmem", "peak"), 1):
        print(f"  {name:7} " + " ".join(f"{r[i]:5}" for r in rows[::step]))

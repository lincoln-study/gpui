"""Compares allocator settings in turns: tune.py REPEATS SCENE..."""
import json, os, statistics, subprocess, sys

KINDS = {
    "asis": {},
    "arena1": {"MALLOC_ARENA_MAX": "1"},
    "limits": {"MALLOC_TRIM_THRESHOLD_": "131072", "MALLOC_MMAP_THRESHOLD_": "131072"},
    "both": {"MALLOC_ARENA_MAX": "1", "MALLOC_TRIM_THRESHOLD_": "131072", "MALLOC_MMAP_THRESHOLD_": "131072"},
}
repeats, scenes = int(sys.argv[1]), sys.argv[2:]
app = os.path.abspath("LoomDesktop")
os.makedirs("out", exist_ok=True)


def run(kind, scene):
    out = f"/tmp/{kind}.json"
    if os.path.exists(out):
        os.remove(out)
    process = subprocess.Popen([f"{app}/LoomDesktop", "--bench", scene, "--json", out], cwd=app, stderr=subprocess.DEVNULL, env={**os.environ, **KINDS[kind]})
    try:
        process.wait(120)
    except subprocess.TimeoutExpired:
        process.kill()
    if not os.path.exists(out):
        return None
    r = json.load(open(out))
    frames = sorted(r["frameMs"])
    return r["processMs"] / r["frames"], r["peakMegabytes"], frames[-(-len(frames) * 95 // 100) - 1]


names = list(KINDS)
for scene in scenes:
    got = {k: [] for k in names}
    for n in range(repeats):
        shift = n % len(names)
        for kind in names[shift:] + names[:shift]:
            r = run(kind, scene)
            if r:
                got[kind].append(r)
    base = [statistics.median(c) for c in zip(*got["asis"])]
    for kind in names:
        m = [statistics.median(c) for c in zip(*got[kind])]
        print(f"TUNE {scene:20} {kind:7}" + "".join(f" {name}={a:.2f} {(a / b - 1) * 100:+.1f}%" for name, a, b in zip(("cpu", "mem", "p95"), m, base)), f"runs={len(got[kind])}", flush=True)

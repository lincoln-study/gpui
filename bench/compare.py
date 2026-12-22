"""Measures the libraries in turns: compare.py REPEATS NAME,NAME... SCENE..."""
import json, os, statistics, subprocess, sys

repeats, kinds, scenes = int(sys.argv[1]), sys.argv[2].split(","), sys.argv[3:]


def run(kind, scene):
    out, app = f"/tmp/{kind}-{scene}.json", os.path.abspath(f"apps/{kind}")
    if os.path.exists(out):
        os.remove(out)
    process = subprocess.Popen([f"{app}/LoomDesktop", "--bench", scene, "--json", out], cwd=app, stderr=subprocess.DEVNULL)
    try:
        process.wait(120)
    except subprocess.TimeoutExpired:
        process.kill()
    if not os.path.exists(out):
        return None
    r = json.load(open(out))
    frames = sorted(r["frameMs"])
    return r["processMs"] / r["frames"], r["peakMegabytes"], frames[-(-len(frames) * 95 // 100) - 1]


for scene in scenes:
    got = {k: [] for k in kinds}
    for n in range(repeats):
        # Every library runs equally often at every place in the order.
        shift = n % len(kinds)
        order = kinds[shift:] + kinds[:shift]
        for kind in order if n // len(kinds) % 2 == 0 else order[::-1]:
            r = run(kind, scene)
            if r:
                got[kind].append(r)
    json.dump(got, open(f"out/{scene}.json", "w"))
    base = [statistics.median(c) for c in zip(*got[kinds[0]])]
    for kind in kinds:
        m = [statistics.median(c) for c in zip(*got[kind])]
        print(f"{scene:22} {kind:8}" + "".join(f" {name}={a:.2f} {(a / b - 1) * 100:+.1f}%" for name, a, b in zip(("cpu", "mem", "p95"), m, base)), f"runs={len(got[kind])}", flush=True)

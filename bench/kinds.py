"""Shows what each kind of shape costs: kinds.py REPEATS SCENE..."""
import json, os, statistics, subprocess, sys

repeats, scenes = int(sys.argv[1]), sys.argv[2:]
ALL = ["opaque", "quads", "shadows", "paths", "mono", "subpixel", "poly", "underlines"]
KINDS = ["", *ALL, ",".join(ALL)]


def run(skip, scene):
    out, app = "/tmp/run.json", os.path.abspath("apps/kinds")
    if os.path.exists(out):
        os.remove(out)
    process = subprocess.Popen([f"{app}/LoomDesktop", "--bench", scene, "--json", out], cwd=app, env=dict(os.environ, LAB_SKIP=skip), stderr=subprocess.DEVNULL)
    try:
        process.wait(90)
    except subprocess.TimeoutExpired:
        process.kill()
    if not os.path.exists(out):
        return None
    r = json.load(open(out))
    return r["processMs"] / r["frames"]


result = {}
for scene in scenes:
    got = {k: [] for k in KINDS}
    for n in range(repeats):
        for kind in KINDS if n % 2 == 0 else KINDS[::-1]:
            value = run(kind, scene)
            if value is not None:
                got[kind].append(value)
    whole = statistics.median(got[""]) if got[""] else 0
    parts = [f"{'nothing' if ',' in k else k}={statistics.median(v) - whole:+.2f}" for k, v in got.items() if v and k]
    print(f"SUMMARY {scene:22} whole={whole:.2f}", *parts, flush=True)
    result[scene] = got
os.makedirs("out", exist_ok=True)
json.dump(result, open("out/kinds.json", "w"))

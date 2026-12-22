"""Shows what a frame costs without parts of the software renderer: parts.py REPEATS SCENE..."""
import json, os, statistics, subprocess, sys

repeats, scenes = int(sys.argv[1]), sys.argv[2:]
MODES = ["", "no_shade", "no_linear", "no_tex", "no_blend"]


def run(library, mode, scene):
    out, app = "/tmp/run.json", os.path.abspath(f"apps/{library}")
    if os.path.exists(out):
        os.remove(out)
    environment = dict(os.environ, **({"LP_PERF": mode} if mode else {}))
    process = subprocess.Popen([f"{app}/LoomDesktop", "--bench", scene, "--json", out], cwd=app, env=environment, stderr=subprocess.DEVNULL)
    try:
        process.wait(90)
    except subprocess.TimeoutExpired:
        process.kill()
    if not os.path.exists(out):
        return None
    r = json.load(open(out))
    return r["processMs"] / r["frames"]


kinds = [("base", "")] + [("final", mode) for mode in MODES]
result = {}
for scene in scenes:
    got = {k: [] for k in kinds}
    for n in range(repeats):
        for kind in kinds if n % 2 == 0 else kinds[::-1]:
            value = run(*kind, scene)
            if value is not None:
                got[kind].append(value)
    whole = statistics.median(got[("final", "")]) if got[("final", "")] else 0
    print(f"{scene:22}", *(f"{'/'.join(filter(None, k))}={statistics.median(v):.2f}" + (f"({(statistics.median(v) / whole - 1) * 100:+.0f}%)" if whole else "") for k, v in got.items() if v), flush=True)
    result[scene] = {"/".join(k): v for k, v in got.items()}
os.makedirs("out", exist_ok=True)
json.dump(result, open("out/parts.json", "w"))

"""The peak memory and the CPU time of a frame, for every build in turn: targets.py ROUNDS SCENE ..."""
import json, os, pathlib, statistics, subprocess, sys

display = "wayland" if os.environ.get("WAYLAND_DISPLAY") else "x11"
kinds = sorted((name for name in ("base", "drivers", "all", "gl", "emoji") if os.path.isdir(name)), key=lambda name: name != "base")
rounds, scenes = int(sys.argv[1]), sys.argv[2:]
rows = {}
for n in range(rounds):
    for scene in scenes:
        for kind in kinds[n % len(kinds):] + kinds[:n % len(kinds)]:
            folder = os.path.abspath(f"{kind}/LoomDesktop")
            subprocess.run([folder + "/LoomDesktop", "--bench", scene, "--json", "/tmp/out.json"], cwd=folder, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=180, check=True)
            report = json.load(open("/tmp/out.json"))
            rows.setdefault((scene, kind), []).append((report["peakMegabytes"], report["processMs"] / report["frames"], report["frames"]))
pathlib.Path("result").mkdir(exist_ok=True)
json.dump([[*key, value] for key, value in rows.items()], open(f"result/targets-{display}.json", "w"))
for scene in scenes:
    print(f"TARGET {display} {scene}: " + "; ".join(f"{kind} {statistics.median(m for m, _, _ in rows[scene, kind]):.1f} MB ({min(m for m, _, _ in rows[scene, kind]):.1f} to {max(m for m, _, _ in rows[scene, kind]):.1f}), {statistics.median(c for _, c, _ in rows[scene, kind]):.2f} ms" for kind in kinds), flush=True)

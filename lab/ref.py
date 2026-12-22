"""Which libraries does a machine with these memory records load: ref.py SCENE..."""
import json, os, statistics, subprocess, sys

display = "wayland" if os.environ.get("WAYLAND_DISPLAY") else "x11"
folder = os.path.abspath("app/LoomDesktop")
KNOWN = json.load(open("lab/known.json"))[display]
SOFTWARE, NO_EGL = {"VK_LOADER_DRIVERS_SELECT": "*lvp*"}, {"__EGL_VENDOR_LIBRARY_DIRS": "/nonexistent"}
SETTINGS = {"all": {}, "no EGL": NO_EGL, "only lavapipe": SOFTWARE, "neither": {**SOFTWARE, **NO_EGL}, "8 threads": {"LP_NUM_THREADS": "8"}}
print(os.cpu_count(), "processors", sorted(os.listdir("/usr/share/vulkan/icd.d")))
rows = {name: {} for name in SETTINGS}
for n in range(3):
    for scene in sys.argv[1:]:
        for name, env in list(SETTINGS.items())[:: 1 if n % 2 else -1]:
            subprocess.run([folder + "/LoomDesktop", "--bench", scene, "--json", "/tmp/out.json"], cwd=folder, env={**os.environ, **env}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=300)
            rows[name].setdefault(scene, []).append(json.load(open("/tmp/out.json"))["peakMegabytes"])
print(f"{display} scene | known | " + " | ".join(SETTINGS))
for scene in sys.argv[1:]:
    print(f"{display} {scene} | {KNOWN.get(scene)} | " + " | ".join(f"{statistics.median(rows[name][scene]):.1f}" for name in SETTINGS), flush=True)
for name in SETTINGS:
    gaps = [KNOWN[scene] - statistics.median(rows[name][scene]) for scene in sys.argv[1:] if scene in KNOWN]
    print(f"{display} known minus {name}: median {statistics.median(gaps):+.1f} MB, {min(gaps):+.1f} to {max(gaps):+.1f}")

"""Does a window still open, through GL, when lavapipe isn't installed? Both builds, with and without the EGL libraries."""
import json, os, pathlib, re, subprocess, time

wayland = bool(os.environ.get("WAYLAND_DISPLAY"))
display = "wayland" if wayland else "x11"
result = pathlib.Path("result")
result.mkdir(exist_ok=True)
print(display, "manifests:", sorted(os.listdir("/usr/share/vulkan/icd.d")), flush=True)
for forced, kind in ((f, k) for f in ("", "1") for k in ("base", "drivers")):
    if forced:
        os.environ["LIBGL_ALWAYS_SOFTWARE"] = forced
    folder = os.path.abspath(f"{kind}/LoomDesktop")
    log = result / f"nolvp-{display}-{kind}{forced}.log"
    with open(log, "w") as out:
        app = subprocess.Popen([folder + "/LoomDesktop", "demo/welcome.loom"], cwd=folder, env={**os.environ, "RUST_LOG": "info,wgpu=debug", "RUST_BACKTRACE": "1"}, stdout=out, stderr=out)
        time.sleep(8)
        alive = app.poll() is None
        names = sorted(set(re.findall(r"/(lib(?:vulkan|EGL|GL|gallium)[^/\s]*)", open(f"/proc/{app.pid}/maps").read()))) if alive else []
        shot = str(result / f"nolvp-{display}-{kind}{forced}.png")
        subprocess.run(["grim", shot] if wayland else ["import", "-window", "root", shot])
        colours = subprocess.run(["identify", "-format", "%k", shot], capture_output=True, text=True).stdout
        if alive:
            app.terminate()
        code = app.wait()
    try:
        bench = subprocess.run([folder + "/LoomDesktop", "--bench", "voice-playback", "--frames", "5", "--json", "/tmp/out.json"], cwd=folder, capture_output=True, text=True, timeout=30)
        bench = f"status {bench.returncode}, peak {json.load(open('/tmp/out.json'))['peakMegabytes']:.1f} MB" if bench.returncode == 0 else f"status {bench.returncode}: {bench.stderr[-800:]}"
    except subprocess.TimeoutExpired:
        bench = "no window after 30 s"
    print(f"=== {display} {kind} LIBGL_ALWAYS_SOFTWARE={forced or 0}: alive {alive}, exit {code}, colours on the screen {colours}, libraries {names}")
    print("    log:", log.read_text(errors="replace")[-1500:].replace("\n", "\n         "))
    print("    bench:", bench, flush=True)

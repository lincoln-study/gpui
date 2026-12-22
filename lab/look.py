"""Which drivers each build maps, how long it takes to the first frames, and whether the window looks the same."""
import json, os, pathlib, statistics, subprocess, time

KINDS = ("base", "head")
WORDS = ("EGL", "GL", "gallium", "LLVM", "vulkan")
wayland = bool(os.environ.get("WAYLAND_DISPLAY"))
display = "wayland" if wayland else "x11"
result = pathlib.Path("result")
result.mkdir(exist_ok=True)


def start(kind, *arguments, **options):
    folder = os.path.abspath(f"{kind}/LoomDesktop")
    return subprocess.Popen([folder + "/LoomDesktop", *arguments], cwd=folder, **options)


def mapped(pid):
    sizes, name = {}, ""
    for line in open(f"/proc/{pid}/smaps"):
        head = line.split()
        if "-" in head[0] and not head[0].endswith(":"):
            name = os.path.basename(" ".join(head[5:]))
        elif head[0] == "Rss:":
            sizes[name] = sizes.get(name, 0) + int(head[1])
    return {k: f"{v / 1024:.1f} MB" for k, v in sorted(sizes.items()) if any(word in k for word in WORDS)}


def shot(path):
    subprocess.run(["grim", path] if wayland else ["import", "-window", "root", path], check=True)


for kind in KINDS:
    with open(result / f"{display}-{kind}.log", "w") as log:
        app = start(kind, "demo/welcome.loom", stderr=log, stdout=log)
        time.sleep(6)
        print(display, kind, mapped(app.pid), flush=True)
        for n in range(8):
            shot(str(result / f"{display}-{kind}-{n}.png"))
            time.sleep(0.15)
        app.terminate()
        app.wait()

# The caret blinks, so the closest pair of pictures counts.
least = min(int(float(subprocess.run(["compare", "-metric", "AE", f"result/{display}-base-{a}.png", f"result/{display}-head-{b}.png", "null:"], capture_output=True, text=True).stderr.split()[0])) for a in range(8) for b in range(8))
print(display, "pixels that differ:", least)

for scene in ("voice-playback", "chat-fling-live"):
    rows = {kind: [] for kind in KINDS}
    for n in range(24):
        for kind in KINDS[n % 2:] + KINDS[:n % 2]:
            began, used = time.monotonic(), os.times()
            start(kind, "--bench", scene, "--frames", "1", "--json", "/tmp/out.json", stderr=subprocess.DEVNULL).wait(60)
            now = os.times()
            rows[kind].append((time.monotonic() - began, now.children_user + now.children_system - used.children_user - used.children_system, json.load(open("/tmp/out.json"))["peakMegabytes"]))
    for kind in KINDS:
        wall, cpu, memory = (statistics.median(c) for c in zip(*rows[kind]))
        spread = " ".join(f"{min(c):.2f}-{max(c):.2f}" for c in zip(*rows[kind]))
        print(f"{display} START {scene} {kind}: wall {wall:.3f} s, cpu {cpu:.3f} s, peak {memory:.1f} MB ({spread})", flush=True)

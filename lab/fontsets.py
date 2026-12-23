"""What the installed fonts cost: fontsets.py ROUNDS SCENE ... Runs one build with all fonts, with a few and with those that draw something."""
import json, os, pathlib, re, statistics, subprocess, sys, time

display = "wayland" if os.environ.get("WAYLAND_DISPLAY") else "x11"
build = os.environ.get("BUILD", "all")
rounds, scenes = int(sys.argv[1]), sys.argv[2:]
folder = os.path.abspath(f"{build}/LoomDesktop")
everything = pathlib.Path("/usr/share/fonts-all")
if not everything.exists():
    subprocess.run(["sudo", "mv", "/usr/share/fonts", str(everything)], check=True)
files = sorted(p for p in everything.rglob("*") if p.suffix.lower() in (".ttf", ".otf", ".ttc", ".pfb"))
print(f"{len(files)} font files, {sum(p.stat().st_size for p in files) / 1e6:.1f} MB:", ", ".join(p.name for p in files))
core = {"DejaVuSans.ttf", "DejaVuSans-Bold.ttf", "DejaVuSansMono.ttf", "DejaVuSansMono-Bold.ttf", "DejaVuSerif.ttf", "DejaVuSerif-Bold.ttf", "NotoColorEmoji.ttf"}
SETS = {"all": [p.name for p in files], "core": sorted(core), "drawing": ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf", "NotoColorEmoji.ttf"]}
for name, wanted in SETS.items():
    if name != "all" and not pathlib.Path(f"/usr/share/fonts-{name}").exists():
        subprocess.run(["sudo", "mkdir", f"/usr/share/fonts-{name}"], check=True)
        subprocess.run(["sudo", "cp", "-p", *[str(p) for p in files if p.name in wanted], f"/usr/share/fonts-{name}/"], check=True)


def run(scene, name, look):
    subprocess.run(["sudo", "ln", "-sfn", f"fonts-{name}", "/usr/share/fonts"], check=True)
    app = subprocess.Popen([folder + "/LoomDesktop", "--bench", scene, "--json", "/tmp/out.json"], cwd=folder, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    fonts = {}
    while look and app.poll() is None:
        try:
            current = None
            for line in open(f"/proc/{app.pid}/smaps"):
                head = line.split()
                if not head[0].endswith(":"):
                    current = os.path.basename(head[-1]) if re.search(r"\.(ttf|otf|ttc|pfb)$", head[-1]) else None
                elif current and head[0] == "Rss:":
                    fonts[current] = max(fonts.get(current, 0), int(head[1]))
        except (FileNotFoundError, ProcessLookupError):
            break
        time.sleep(0.05)
    if app.wait():
        raise SystemExit(f"{scene} failed")
    report = json.load(open("/tmp/out.json"))
    return report["peakMegabytes"], report["processMs"] / report["frames"], fonts


for scene in scenes:
    rows = {name: [] for name in SETS}
    for n in range(rounds):
        names = list(SETS)
        for name in names[n % 3:] + names[: n % 3]:
            rows[name].append(run(scene, name, False))
    for name in SETS:
        fonts = run(scene, name, True)[2]
        text = {k: v for k, v in fonts.items() if "Emoji" not in k}
        print(f"FONTS {display} {build} {scene} {name}: peak {statistics.median(r[0] for r in rows[name]):.1f} MB ({min(r[0] for r in rows[name]):.1f} to {max(r[0] for r in rows[name]):.1f}), {statistics.median(r[1] for r in rows[name]):.2f} ms per frame; {len(text)} text fonts stay mapped, {sum(text.values()) / 1024:.1f} MB resident: {', '.join(sorted(text)[:4])}", flush=True)
subprocess.run(["sudo", "ln", "-sfn", "fonts-all", "/usr/share/fonts"], check=True)

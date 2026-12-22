"""Starts LoomDesktop with one of the built libraries and reads its counters."""
import ctypes, ctypes.wintypes as w, json, os, pathlib, re, shutil, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RESULT = ROOT / "result"
RESULT.mkdir(exist_ok=True)
SCENES = ["chat-fling-live", "voice-playback", "everything-window", "media-grid-fling", "sticker-grid-fling", "chatlist-live", "search-typing", "chat-stream-burst"]
BUILDS = {}
for line in (ROOT / "app/dll/variants.txt").read_text().split("\n"):
    words = line.split()
    if len(words) > 1:
        BUILDS[words[0]] = (words[1], dict(word.split("=", 1) for word in words[2:]))


def variants():
    return list(BUILDS)


def folder(name):
    """A folder with the program and the library of `name`."""
    library = BUILDS[name][0]
    place = ROOT / "run" / library / "LoomDesktop"
    if not place.exists():
        shutil.copytree(ROOT / "app/LoomDesktop", place, copy_function=os.link)
        for file in (ROOT / "app/dll" / library).iterdir():
            os.link(file, place / file.name)
    return place


def start(name, *arguments, **options):
    place = folder(name)
    environment = {**(options.pop("env", None) or os.environ), **BUILDS[name][1]}
    return subprocess.Popen([str(place / "LoomDesktop.exe"), *arguments], cwd=place, env=environment, **options)


def sums(text):
    """What the library counted between its first and last line, per frame."""
    rows = []
    for line in text.decode("utf-8", "replace").split("\n"):
        if line.startswith("LAB "):
            rows.append({key: [float(part) for part in value.split("/")] for key, value in re.findall(r"(\S+)=(\S+)", line)})
    rows = [row for row in rows if row["frame"][0] >= 30] if len(rows) > 6 else rows
    if len(rows) < 2:
        return {}
    first, last = rows[0], rows[-1]
    frames = max(1, last["frame"][0] - first["frame"][0])
    return {key: [(b - a) / frames for a, b in zip(first[key], last[key])] for key in last} | {"frame": [frames]}


def bench(name, scene, *more, timeout=300):
    with tempfile.TemporaryDirectory() as spot:
        out = pathlib.Path(spot, "out.json")
        app = start(name, "--bench", scene, "--json", str(out), *more, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        try:
            text, _ = app.communicate(timeout=timeout)
        except subprocess.TimeoutExpired:
            app.kill()
            text, _ = app.communicate()
            text = b"timeout " + text
        if not out.exists():
            print("FAILED", name, scene, app.returncode, text[-600:], flush=True)
            return None
        return {**json.loads(out.read_text()), "lab": sums(text)}


def percentile(values, rank):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, max(0, int(-(-len(ordered) * rank // 1)) - 1))]

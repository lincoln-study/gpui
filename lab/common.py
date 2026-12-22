"""Starts LoomDesktop with one of the built libraries and reads its counters."""
import ctypes, ctypes.wintypes as w, json, os, pathlib, shutil, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
RESULT = ROOT / "result"
RESULT.mkdir(exist_ok=True)
SCENES = ["chat-fling-live", "voice-playback", "everything-window", "media-grid-fling", "sticker-grid-fling", "chatlist-live", "search-typing", "chat-stream-burst"]


def variants():
    names = []
    for line in (ROOT / "app/dll/variants.txt").read_text().split("\n"):
        name = line.split(" ")[0].strip()
        if name and name not in names:
            names.append(name)
    return names


def folder(name):
    """A folder with the program and the library of `name`."""
    place = ROOT / "run" / name / "LoomDesktop"
    if not place.exists():
        shutil.copytree(ROOT / "app/LoomDesktop", place, copy_function=os.link)
        for file in (ROOT / "app/dll" / name).iterdir():
            os.link(file, place / file.name)
    return place


def start(name, *arguments, **options):
    place = folder(name)
    return subprocess.Popen([str(place / "LoomDesktop.exe"), *arguments], cwd=place, **options)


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
        return json.loads(out.read_text())


def percentile(values, rank):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, max(0, int(-(-len(ordered) * rank // 1)) - 1))]

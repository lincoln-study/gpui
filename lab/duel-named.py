"""Runs Loom's own comparison (tools/arena) of the two builds on the named benches."""
import json, os, pathlib, shutil, subprocess, sys

LOOM = os.environ["LOOM"]
result = pathlib.Path("result")
result.mkdir(exist_ok=True)


def git(*arguments):
    subprocess.run(["git", "-C", str(root), *arguments], check=True)


for kind in ("base", "head"):
    root = pathlib.Path("loom-" + kind).resolve()
    root.mkdir()
    git("init", "-q")
    git("sparse-checkout", "set", "tools/arena")
    git("remote", "add", "origin", "https://github.com/TelegramMessenger/Loom.git")
    git("fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", LOOM)
    git("checkout", "-q", "FETCH_HEAD")
    shutil.copytree(f"{kind}/LoomDesktop", root / "Devkit/desktop/dist/LoomDesktop")

arena = str(root / "tools/arena/arena")
names = sys.argv[1:]
display = "wayland" if os.environ.get("WAYLAND_DISPLAY") else "x11"
bad = 0
for name in names:
    out = result / f"{display}-{name}.json"
    keep = result / f"{display}-{name}"
    done = subprocess.run([sys.executable, arena, "duel", "--base", "loom-base", "--head", "loom-head", "--backend", "desktop", "--json", str(out), "--keep", str(keep), name], text=True, capture_output=True)
    print(done.stdout + done.stderr, flush=True)
    bad |= done.returncode
sys.exit(bad)

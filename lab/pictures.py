"""Draws the same emoji with both builds and compares the pictures."""
import os, pathlib, subprocess, sys

result = pathlib.Path("result").resolve()
result.mkdir(exist_ok=True)
page = os.path.abspath("lab/emoji.loom")
bad = 0
for theme in ("Day", "Night"):
    for kind in ("base", "head"):
        folder = os.path.abspath(f"{kind}/LoomDesktop")
        subprocess.run([folder + "/LoomDesktop", page, "--theme", theme, "--shot", str(result / f"emoji-{theme}-{kind}.png")], cwd=folder, check=True, timeout=120)
    done = subprocess.run(["compare", "-metric", "AE", str(result / f"emoji-{theme}-base.png"), str(result / f"emoji-{theme}-head.png"), "null:"], capture_output=True, text=True)
    colors = subprocess.run(["identify", "-format", "%k", str(result / f"emoji-{theme}-head.png")], capture_output=True, text=True).stdout
    print(theme, "pixels that differ:", done.stderr.strip(), "colors:", colors)
    bad |= done.stderr.split()[0] != "0"
sys.exit(bad)

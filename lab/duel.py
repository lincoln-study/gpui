"""Runs Loom's own comparison (tools/arena) of two builds: duel.py part/parts, with lab/duel.txt naming base, head and scenes."""
from common import *

LOOM = (ROOT / "lab/loom.txt").read_text().split()[0]
part, parts = (int(n) for n in sys.argv[1].split("/"))
first, second, *names = (ROOT / "lab/duel.txt").read_text().split()
arena = None
for kind, name in (("base", first), ("head", second)):
    root = ROOT / f"loom-{kind}"
    if not root.exists():
        root.mkdir()
        for arguments in (["init", "-q"], ["sparse-checkout", "set", "tools/arena"], ["remote", "add", "origin", "https://github.com/TelegramMessenger/Loom.git"],
                          ["fetch", "-q", "--depth", "1", "--filter=blob:none", "origin", LOOM], ["checkout", "-q", "FETCH_HEAD"]):
            subprocess.run(["git", "-C", str(root), *arguments], check=True)
        shutil.copytree(folder(name), root / "Devkit/desktop/dist/LoomDesktop", copy_function=os.link)
    arena = root / "tools/arena"
if names == ["all"]:
    names = sorted(json.loads((arena / "benches.json").read_text())["benches"])
names = names[part - 1::parts]
print(part, "of", parts, first, "against", second, names, flush=True)
bad = 0
for name in names:
    done = subprocess.run([sys.executable, "-X", "utf8", str(arena / "arena"), "duel", "--base", str(ROOT / "loom-base"), "--head", str(ROOT / "loom-head"), "--backend", "desktop",
                           "--json", str(RESULT / f"duel-{name}.json"), "--keep", str(RESULT / f"duel-{name}"), name], text=True, capture_output=True, encoding="utf-8", errors="replace")
    print(f"\n######## {name} (exit {done.returncode})\n{done.stdout}{done.stderr}", flush=True)
    bad |= done.returncode
sys.exit(bad)

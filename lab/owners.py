"""Which calls into the Vulkan driver keep heap memory: owners.py SCENE, with debug symbols installed."""
import collections, os, re, subprocess, sys

scene = sys.argv[1]
folder = os.path.abspath("app/LoomDesktop")
os.makedirs("result", exist_ok=True)
env = {**os.environ, "MESA_SHADER_CACHE_DIR": "/tmp/shaders"}
run = [folder + "/LoomDesktop", "--bench", scene, "--json", "/tmp/out.json", "--frames", "2"]
quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
subprocess.run(run, cwd=folder, env=env, timeout=300, **quiet)
subprocess.run(["heaptrack", "--record-only", "-o", "/tmp/trace", *run], cwd=folder, env=env, timeout=900, **quiet)
file = next(f"/tmp/{name}" for name in os.listdir("/tmp") if name.startswith("trace"))
stacks = f"result/{scene}.stacks"
subprocess.run(["heaptrack_print", "-f", file, "-p", "0", "-a", "0", "-T", "0", "--print-flamegraph", stacks, "--flamegraph-cost-type", "peak"], **quiet)


def short(frame):
    frame = re.sub(r" \(.*\)$", "", frame)
    match = re.findall(r"\d+([A-Za-z_][A-Za-z_0-9]*)", frame) if frame.startswith("_R") else None
    return "::".join(match[-2:])[-70:] if match else frame[:70]


calls, paths, leaves = collections.Counter(), collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
labels = collections.Counter()
for row in open(stacks, errors="replace"):
    path, _, cost = row.rstrip().rpartition(" ")
    if not cost.isdigit() or cost == "0": continue
    cost, frames = int(cost), [short(frame) for frame in path.split(";") if frame]
    at = next((n for n, frame in enumerate(frames) if re.match(r"vk[A-Z]", frame)), None)
    name = frames[at] if at is not None else "no Vulkan call"
    calls[name] += cost
    if at is not None:
        paths[name][" > ".join(frames[at + 1 : at + 6])] += cost
        leaves[name][" < ".join(frames[-1:-7:-1])] += cost
print(f"### {scene}: heap at its largest {sum(calls.values()) / 1e6:.1f} MB")
for name, cost in calls.most_common(14):
    print(f"{cost / 1e6:7.2f} MB {name}")
for name, _ in calls.most_common(6):
    if name in paths:
        print(f"--- {name}: first calls inside")
        for path, cost in paths[name].most_common(12): print(f"  {cost / 1e6:6.2f} MB {path}")
        print(f"--- {name}: who allocates")
        for path, cost in leaves[name].most_common(12): print(f"  {cost / 1e6:6.2f} MB {path}")

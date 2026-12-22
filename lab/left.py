"""Whose memory is resident when it peaks: left.py SCENE ... (every build folder in turn, the median of 3 runs)"""
import collections, json, os, re, statistics, subprocess, sys, time

display = "wayland" if os.environ.get("WAYLAND_DISPLAY") else "x11"
kinds = [name for name in ("base", "drivers", "all") if os.path.isdir(name)]
OWNERS = [
    ("LLVM's library", r"^libLLVM"), ("lavapipe's library", r"^libvulkan_lvp"), ("Vulkan drivers for GPUs", r"^libvulkan_"), ("GL and EGL", r"^lib(EGL|GL|gallium|gbm|glapi)|_dri\.so"),
    ("libloom_gpui.so", r"^libloom_gpui"), ("LoomDesktop, the program", r"^LoomDesktop$"), ("Swift's libraries", r"^lib(swift|Foundation|_Foundation|dispatch|Blocks)"),
    ("emoji font", r"Emoji"), ("other fonts", r"\.(ttf|otf|ttc|pfb|pcf)"), ("font cache", r"cache-"), ("C and C++ libraries", r"^(libc|libstdc|libm|libgcc_s|ld-linux|libpthread)[-.+]"),
    ("window images and buffers", r"SYSV|memfd|^llvmpipe|^lavapipe|allocator"),
]


def mappings(pid):
    rows, row = [], None
    for line in open(f"/proc/{pid}/smaps"):
        head = line.split()
        if not head[0].endswith(":"):
            low, high = (int(n, 16) for n in head[0].split("-"))
            row = {"low": low, "size": (high - low) // 1024, "perms": head[1], "name": " ".join(head[5:]), "rss": 0, "dirty": 0}
            rows.append(row)
        elif head[0] == "Rss:":
            row["rss"] = int(head[1])
        elif head[0] in ("Private_Dirty:", "Shared_Dirty:"):
            row["dirty"] += int(head[1])
    return rows


def owner(row, before):
    name = row["name"]
    if name == "[heap]":
        return "heap"
    if name and not name.startswith("[anon"):
        short = os.path.basename(name.replace(" (deleted)", "")) or name
        return next((label for label, words in OWNERS if re.search(words, short)), "other files")
    if before is not None and before["low"] + before["size"] * 1024 == row["low"]:
        if before["low"] % (64 << 20) == 0 and before["perms"] == "rw-p" and row["perms"] == "---p":
            return "heap of threads"
        if before["perms"] == "---p":
            return "thread stacks" if row["size"] < 8300 else "other anonymous"
        if before["name"].startswith("/"):
            return next((label for label, words in OWNERS if re.search(words, os.path.basename(before["name"]))), "other files")
    if row["low"] % (64 << 20) == 0:
        return "heap of threads"
    if "x" in row["perms"]:
        return "compiled shaders"
    return "large blocks" if row["size"] >= 128 else "other anonymous"


def sample(kind, scene):
    folder = os.path.abspath(f"{kind}/LoomDesktop")
    app = subprocess.Popen([folder + "/LoomDesktop", "--bench", scene, "--json", "/tmp/out.json"], cwd=folder, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    best, most = [], 0
    while app.poll() is None:
        try:
            rows = mappings(app.pid)
        except (FileNotFoundError, ProcessLookupError):
            break
        total = sum(row["rss"] for row in rows)
        if total > most:
            best, most = rows, total
        time.sleep(0.02)
    app.wait()
    groups, before = collections.Counter(), None
    for row in best:
        groups[owner(row, before)] += row["rss"] / 1024
        before = row
    big = [(row["rss"] / 1024, row["size"] / 1024, row["perms"], row["name"][:70]) for row in best]
    return json.load(open("/tmp/out.json"))["peakMegabytes"], groups, sorted(big, reverse=True)


for scene in sys.argv[1:]:
    runs = {kind: [] for kind in kinds}
    for n in range(4):
        for kind in kinds:
            result = sample(kind, scene)
            if n:  # the first run fills the shader cache
                runs[kind].append(result)
    names = sorted({name for kind in kinds for _, groups, _ in runs[kind] for name in groups}, key=lambda name: -statistics.median(groups[name] for _, groups, _ in runs[kinds[-1]]))
    print(f"### {display} {scene}: peak " + ", ".join(f"{kind} {statistics.median(peak for peak, _, _ in runs[kind]):.1f} MB" for kind in kinds))
    print(f"{'owner':28}" + "".join(f"{kind:>10}" for kind in kinds))
    for name in names:
        print(f"{name:28}" + "".join(f"{statistics.median(groups[name] for _, groups, _ in runs[kind]):10.1f}" for kind in kinds))
    print(f"{'sum':28}" + "".join(f"{statistics.median(sum(groups.values()) for _, groups, _ in runs[kind]):10.1f}" for kind in kinds))
    print("largest mappings of the last build:")
    for rss, size, perms, name in runs[kinds[-1]][-1][2][:26]:
        print(f"   {rss:7.2f} of {size:8.2f} MB {perms} {name}")
    sys.stdout.flush()

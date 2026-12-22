"""Who allocated the heap that is in use at its largest: heap.py SCENE."""
import collections, os, re, subprocess, sys

scene = sys.argv[1]
folder = os.path.abspath("app/LoomDesktop")
os.makedirs("result", exist_ok=True)
OWNERS = [("LLVM", r"LLVM|llvm::|gallivm|lp_build|lp_jit"), ("lavapipe", r"^(lvp_|lp_|llvmpipe|vk_|nir_|spirv|vtn_|glsl_|ralloc|wsi_|x11_|util_|disk_cache|draw_|os_|cso_|u_|slab_)"), ("naga", r"naga::"), ("wgpu", r"wgpu|gpu_allocator|ash::"), ("fonts", r"cosmic_text|fontdb|swash|skrifa|ttf_parser|harfrust|rustybuzz|read_fonts|^Fc[A-Z]|^FT_|fontconfig"), ("gpui renderer", r"gpui_renderer_wgpu"), ("gpui platform", r"gpui_platform|x11rb|wayland|xkb|zbus|calloop"), ("gpui", r"gpui::|taffy|image::|resvg|usvg|tiny_skia"), ("Devkit", r"loom_gpui"), ("Swift", r"^\$s|swift|LoomDesktop|Foundation|^icu|ucnv|udata")]
for cache in ("cold", "warm"):
    trace = f"/tmp/{scene}-{cache}"
    env = {**os.environ, "MESA_SHADER_CACHE_DIR": f"/tmp/shaders-{scene}"}
    subprocess.run(["heaptrack", "--record-only", "-o", trace, folder + "/LoomDesktop", "--bench", scene, "--json", "/tmp/out.json"], cwd=folder, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=900)
    file = next(f"/tmp/{name}" for name in os.listdir("/tmp") if name.startswith(os.path.basename(trace)))
    stacks = f"result/{scene}-{cache}.stacks"
    done = subprocess.run(["heaptrack_print", "-f", file, "-p", "0", "-a", "0", "-T", "0", "--print-flamegraph", stacks, "--flamegraph-cost-type", "peak"], capture_output=True, text=True)
    print("\n".join(done.stdout.splitlines()[-6:]), done.stderr[-300:])
    total, owners, leaves = 0, collections.Counter(), collections.Counter()
    for row in open(stacks, errors="replace"):
        path, _, cost = row.rstrip().rpartition(" ")
        frames, cost = path.split(";"), int(cost)
        total += cost
        owner = next((name for frame in reversed(frames) for name, words in OWNERS if re.search(words, frame)), "other")
        owners[owner] += cost
        named = [frame for frame in reversed(frames) if not re.search(r"^(alloc::|core::|std::|__rust|<alloc|<core|<std|malloc|calloc|realloc|operator new|hashbrown|<hashbrown)", frame)]
        leaves[(owner, " < ".join(frame[:90] for frame in named[:4]))] += cost
    print(f"### {scene}, {cache} shader cache: heap in use at its largest {total / 1e6:.1f} MB")
    for name, cost in owners.most_common():
        print(f"  {name:16} {cost / 1e6:7.1f} MB")
    for (owner, path), cost in leaves.most_common(40):
        print(f"  {cost / 1e6:6.2f} MB {owner}: {path}")

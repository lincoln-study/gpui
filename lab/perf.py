"""Samples each scene and prints where the processor time goes: perf.py LIBRARY SCENE..."""
import collections, os, re, subprocess, sys

library, scenes = sys.argv[1], sys.argv[2:]
app = os.path.abspath(f"apps/{library}")
os.makedirs("out", exist_ok=True)


def sh(command, **named):
    return subprocess.run(command, shell=True, capture_output=True, text=True, errors="replace", **named).stdout


for scene in scenes:
    data = f"/tmp/{scene}.data"
    done = subprocess.run(["perf", "record", "-q", "-e", "cpu-clock", "-F", "997", "-o", data, f"{app}/LoomDesktop", "--bench", scene, "--json", f"/tmp/{scene}.json"], cwd=app, capture_output=True, text=True, timeout=200)
    print(f"== {scene} status {done.returncode} {done.stderr[-300:] if done.returncode else ''}")
    libraries, symbols, threads, jit = (collections.Counter() for _ in range(4))
    total = 0
    for line in sh(f"perf script -i {data} -F comm,ip,sym,dso 2>/dev/null").splitlines():
        m = re.match(r"\s*(.+?)\s+([0-9a-f]+)\s+(.*?)\s+\((.*)\)\s*$", line)
        if not m:
            continue
        comm, address, symbol, dso = m.groups()
        total += 1
        dso = os.path.basename(dso)
        libraries[dso] += 1
        threads[re.sub(r"[-:]?\d+$", "", comm)] += 1
        if symbol == "[unknown]" and dso in ("[unknown]", "[anon]", "anon", "//anon"):
            jit[int(address, 16) >> 12] += 1
        else:
            symbols[f"{symbol.split('+0x')[0][:90]}  ({dso})"] += 1
    if not total:
        continue
    print("samples", total)
    print("threads:", ", ".join(f"{k} {v * 100 / total:.1f}%" for k, v in threads.most_common(8)))
    print("libraries:", ", ".join(f"{k} {v * 100 / total:.1f}%" for k, v in libraries.most_common(12)))
    for name, count in symbols.most_common(28):
        print(f"  {count * 100 / total:5.1f}%  {name}")
    # Generated code has no names. Neighbouring pages belong to one shader.
    groups, last = [], None
    for page in sorted(jit):
        if last is None or page - last > 1:
            groups.append([page, 0, 0])
        groups[-1][1] += jit[page]
        groups[-1][2] = page - groups[-1][0] + 1
        last = page
    for page, count, pages in sorted(groups, key=lambda g: -g[1])[:12]:
        print(f"  {count * 100 / total:5.1f}%  generated code at {page << 12:x}, {pages} pages")
    sys.stdout.flush()

"""Lists which code brings the font files into memory: faults.py SCENE"""
import collections, json, os, re, subprocess, sys, time

scene = sys.argv[1]
app = os.path.abspath("LoomDesktop")
os.makedirs("out", exist_ok=True)

# What the kernel says about the mappings of a finished scene.
process = subprocess.Popen([f"{app}/LoomDesktop", "--bench", scene, "--json", "/tmp/a.json"], cwd=app, stderr=subprocess.DEVNULL)
last = ""
while process.poll() is None:
    try:
        now = open(f"/proc/{process.pid}/smaps").read()
        last = now or last
    except OSError:
        pass
    time.sleep(0.5)
block, seen = None, {}
for line in last.splitlines():
    head = re.match(r"^[0-9a-f]+-[0-9a-f]+ (\S+) \S+ \S+ \S+\s*(.*)$", line)
    if head:
        block = (head[2] or "[anon]", head[1])
        seen.setdefault(block, collections.Counter())
    elif block and (field := re.match(r"^(\w+):\s+(\d+) kB$", line)):
        seen[block][field[1]] += int(field[2])
print("MAPS of", scene, "peak", json.load(open("/tmp/a.json"))["peakMegabytes"])
for (name, mode), f in sorted(seen.items(), key=lambda x: -x[1]["Rss"])[:28]:
    print(f"MAP {f['Rss']/1024:6.1f} of {f['Size']/1024:7.1f} MB huge={f['FilePmdMapped']/1024:.1f} ref={f['Referenced']/1024:.1f} dirty={f['Private_Dirty']/1024:.1f} {mode} {name}")
fonts = [(f, n) for (n, m), f in seen.items() if n.lower().endswith((".ttf", ".otf", ".ttc", ".pfb", ".t1"))]
print("FONTS mapped", len(fonts), f"{sum(f['Rss'] for f, _ in fonts)/1024:.1f} MB")

subprocess.run(["sudo", "perf", "trace", "-F", "all", "--no-syscalls", "-o", "/tmp/faults.txt", "--", "sudo", "-u", os.environ["USER"], "env", *(f"{k}={v}" for k, v in os.environ.items() if k in ("DISPLAY", "XAUTHORITY", "HOME", "XDG_RUNTIME_DIR")), f"{app}/LoomDesktop", "--bench", scene, "--json", "/tmp/b.json"], cwd=app, stderr=subprocess.DEVNULL)
subprocess.run(["sudo", "chmod", "a+r", "/tmp/faults.txt"])
lines = open("/tmp/faults.txt", errors="replace").read().splitlines()
print("FAULT lines", len(lines))
print("\n".join(lines[:4]))
by_font, by_code, order = collections.defaultdict(list), collections.Counter(), []
for line in lines:
    m = re.search(r"(\d+\.\d+) .*?fault \[(.*?)\] => (\S+?\.(?:ttf|otf|ttc))@(0x[0-9a-f]+)", line)
    if m:
        when, code, font, at = float(m[1]), re.sub(r"\+0x[0-9a-f]+$", "", m[2]), os.path.basename(m[3]), int(m[4], 16)
        by_font[font].append((when, code, at))
        by_code[(font == "NotoColorEmoji.ttf", code)] += 1
for font, rows in sorted(by_font.items(), key=lambda x: -len(x[1]))[:12]:
    print(f"FONT {font} faults={len(rows)} first={rows[0][0]:.1f} last={rows[-1][0]:.1f}")
    for when, code, at in rows[:14]:
        print(f"    {when:10.2f} {at:#10x} {code[:150]}")
for (emoji, code), n in by_code.most_common(40):
    print(f"CODE {'emoji' if emoji else 'other'} {n:5} {code[:200]}")
json.dump({k: v for k, v in by_font.items()}, open("out/font_faults.json", "w"))

"""Runs every scene once with the library that prints what changed, and keeps the largest memory map."""
import gzip, json, os, subprocess, sys, time

app = os.path.abspath("apps/trace")


def mapped(pid):
    rows, row = [], None
    try:
        for line in open(f"/proc/{pid}/smaps"):
            head = line.split()
            if "-" in head[0] and not head[0].endswith(":"):
                start, end = (int(x, 16) for x in head[0].split("-"))
                row = [(end - start) >> 10, 0, head[1], " ".join(head[5:]) or "[anon]"]
                rows.append(row)
            elif head[0] == "Rss:":
                row[1] = int(head[1])
    except (OSError, IndexError):
        return []
    return rows


for scene in sys.argv[1:]:
    out, err = f"/tmp/{scene}.json", f"/tmp/{scene}.err"
    process = subprocess.Popen([f"{app}/LoomDesktop", "--bench", scene, "--json", out], cwd=app, stderr=open(err, "w"))
    best, most = [], 0
    while process.poll() is None:
        rows = mapped(process.pid)
        total = sum(r[1] for r in rows)
        if total > most:
            best, most = rows, total
        time.sleep(0.4)
    with gzip.open(f"out/{scene}.trace.gz", "wt") as f:
        f.write(open(err).read())
    json.dump(best, open(f"out/{scene}.maps.json", "w"))
    r = json.load(open(out)) if os.path.exists(out) else {}
    print(scene, "peak", r.get("peakMegabytes"), "cpu", r and round(r["processMs"] / r["frames"], 2), "mapped", most >> 10, flush=True)

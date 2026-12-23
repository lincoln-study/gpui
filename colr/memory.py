"""memory.py BEFORE AFTER: runs both programs in turns and compares the medians."""
import statistics, subprocess, sys

programs = dict(zip(("before", "after"), sys.argv[1:]))
for count in ("0", "1", "10"):
    rows = {name: [] for name in programs}
    for _ in range(25):
        for name, path in programs.items():
            output = subprocess.run([path, count], capture_output=True, text=True, check=True).stdout
            rows[name].append([int(value) for value in output.split()])
    for name, values in rows.items():
        start, total, peak, anonymous, drawn = (statistics.median(column) for column in zip(*values))
        lowest = min(value[2] for value in values)
        print(
            f"SUMMARY {count} emoji, {name}: start {start / 1000:.2f} ms, all {total / 1000:.2f} ms, "
            f"peak {peak} kB (lowest {lowest}), anonymous {anonymous} kB, {drawn} bytes of images"
        )

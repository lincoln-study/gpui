"""measure.py ROUNDS LABEL SCENE ...: processor time, start and peak memory of both builds in turns."""
import json, os, statistics, subprocess, sys, time

rounds, label, scenes = int(sys.argv[1]), sys.argv[2], sys.argv[3:]
kinds = ("before", "after")


def play(kind, scene, frames):
    folder = os.path.abspath(kind + "/LoomDesktop")
    began = time.monotonic()
    command = [folder + "/LoomDesktop", "--bench", scene, "--frames", str(frames), "--json", "/tmp/out.json"]
    done = subprocess.run(command, cwd=folder, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, timeout=240)
    if done.returncode:
        sys.exit(f"{kind} {scene} failed: {done.stderr[-2000:]}")
    report = json.load(open("/tmp/out.json"))
    return report["processMs"] / report["frames"], report["peakMegabytes"], time.monotonic() - began


for frames in (240, 1):
    rows = {}
    for n in range(rounds if frames > 1 else 2 * rounds):
        for scene in scenes:
            for kind in kinds[:: 1 if n % 2 else -1]:
                rows.setdefault((scene, kind), []).append(play(kind, scene, frames))
    for scene in scenes:
        for kind in kinds:
            columns = list(zip(*rows[scene, kind]))
            times, memory, wall = columns
            print(
                f"SUMMARY {label} {scene} {frames} frames, {kind}: {statistics.median(times):.3f} ms of processor time per frame "
                f"({min(times):.3f} to {max(times):.3f}), peak {statistics.median(memory):.2f} MB ({min(memory):.2f} to {max(memory):.2f}), "
                f"{statistics.median(wall):.2f} s in all",
                flush=True,
            )

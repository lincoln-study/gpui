"""Lists the frames that create a render pipeline: first_use.py NAME SCENE..."""
import json, os, statistics, subprocess, sys

app = os.path.abspath(f"apps/{sys.argv[1]}")
for scene in sys.argv[2:]:
    out, err = f"/tmp/{scene}.json", f"out/{scene}.txt"
    subprocess.run([f"{app}/LoomDesktop", "--bench", scene, "--json", out], cwd=app, stderr=open(err, "w"), timeout=120)
    frames, waiting = [], []
    for line in open(err, errors="replace"):
        word = line.split()
        if word[:1] == ["PIPELINE"]:
            waiting.append(int(word[1]))
        elif word[:1] == ["FRAME"]:
            frames.append((int(word[1]), waiting))
            waiting = []
    plain = [t for t, made in frames if not made]
    print(f"{scene:23} frames {len(frames):3} median {statistics.median(plain) / 1000:.2f} ms, longest without creation {max(plain) / 1000:.2f} ms; with creation: "
          + "; ".join(f"frame {n + 1}: {t / 1000:.2f} ms ({' + '.join(f'{m / 1000:.2f}' for m in made)})" for n, (t, made) in enumerate(frames) if made), flush=True)
    json.dump(frames, open(f"out/{scene}.json", "w"))

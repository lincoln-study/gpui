"""Compares pictures of a window while it is used on X11: window.py BASE,CHANGED"""
import os, re, subprocess, sys, time

shots = "out/shots"
os.makedirs(shots, exist_ok=True)


def sh(*command, check=False):
    return subprocess.run(command, capture_output=True, text=True, check=check).stdout.strip()


def grab(kind, stage, times=6):
    names = []
    for i in range(times):
        name = f"{shots}/{kind}-{stage}-{i}.png"
        sh("import", "-window", "root", name)
        names.append(name)
        time.sleep(0.13)
    return names


def differ(a, b):
    out = subprocess.run(["compare", "-metric", "AE", a, b, "null:"], capture_output=True, text=True).stderr
    found = re.match(r"[\d.e+]+", out.strip())
    return int(float(found[0])) if found else -1


def session(kind, folder):
    folder = os.path.abspath(folder)
    app = subprocess.Popen([f"{folder}/LoomDesktop", "demo/welcome.loom", "--size", "520x760"], cwd=folder, stderr=open(f"/tmp/{kind}.err", "w"))
    win = ""
    for _ in range(60):
        win = sh("xdotool", "search", "--onlyvisible", "--pid", str(app.pid)).split("\n")[0]
        if win:
            break
        time.sleep(0.25)
    win = win or sh("xdotool", "search", "--onlyvisible", "--name", "Loom").split("\n")[0]
    print(kind, "window", win, sh("xdotool", "getwindowgeometry", win).replace("\n", " "))
    at = lambda x, y: sh("xdotool", "mousemove", "--window", win, str(x), str(y))
    sh("xdotool", "windowmove", win, "40", "40")
    time.sleep(1.5)
    out = {}

    def stage(name, wait=0.8):
        at(500, 12)
        time.sleep(wait)
        out[name] = grab(kind, name)

    stage("start", 1.5)
    for _ in range(3):
        at(64, 202)
        sh("xdotool", "click", "1")
        time.sleep(0.2)
    stage("clicks")
    at(200, 500)
    sh("xdotool", "click", "--repeat", "6", "--delay", "60", "5")
    stage("scroll", 1.5)
    for i in range(40):
        at(60 + i * 8, 200 + i * 10)
    stage("hover")
    cover = subprocess.Popen(["xmessage", "-geometry", "700x800+0+0", "cover"])
    time.sleep(1)
    out["covered"] = grab(kind, "covered", 1)
    cover.kill()
    cover.wait()
    stage("uncovered")
    sh("xdotool", "windowminimize", win)
    time.sleep(0.7)
    sh("xdotool", "windowmap", win)
    sh("xdotool", "windowactivate", win)
    stage("restored")
    sh("xdotool", "windowsize", win, "600", "700")
    stage("resized", 1.2)
    at(220, 202)
    sh("xdotool", "click", "1")
    time.sleep(0.3)
    sh("xdotool", "type", "--delay", "40", "abc")
    stage("typed")
    print(kind, "alive", app.poll() is None)
    app.kill()
    app.wait()
    time.sleep(0.5)
    return out


subprocess.Popen(["openbox"], stderr=subprocess.DEVNULL)
time.sleep(1)
BASE, CHANGED = sys.argv[1].split(",")
a, again, b = session("base", f"apps/{BASE}"), session("again", f"apps/{BASE}"), session("changed", f"apps/{CHANGED}")
bad, previous = 0, None
for name in a:
    best = lambda x, y: min(differ(p, q) for p in x[name] for q in y[name])
    noise, change = best(a, again), best(a, b)
    moved = differ(previous, a[name][0]) if previous else 0
    previous = a[name][0]
    bad += change > noise
    print(f"WINDOW {name}: base-vs-base={noise} base-vs-changed={change} changed-since-last-stage={moved}")
print("WINDOW RESULT", "DIFFERENT" if bad else "IDENTICAL")
sys.exit(bool(bad))

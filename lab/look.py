"""Uses two builds the same way, with a real pointer and keyboard, and compares what the screen shows after every step: look.py base fix."""
import time
from common import *
import desk

PLACE = RESULT / "look"
PLACE.mkdir(exist_ok=True)
SCREENS = [("welcome", "Day"), ("welcome", "Night"), ("input", "Night"), ("home", "Day")]


def steps(window):
    """Yields the name of every step after doing it."""
    at = lambda x, y: desk.move(desk.client(window)[0] + x, desk.client(window)[1] + y)
    yield "start"
    for y in (165, 180, 195, 210, 225):
        at(60, y), time.sleep(.1), desk.click(), time.sleep(.1)
    yield "button pressed"
    at(300, 195), time.sleep(.1), desk.click(), time.sleep(.2), desk.type_text("Loom draws")
    yield "text typed"
    at(300, 450), time.sleep(.1)
    for _ in range(3):
        desk.wheel(-2), time.sleep(.15)
    yield "list scrolled"
    for x, y in ((40, 330), (200, 380), (420, 440), (60, 500), (620, 60)):
        at(x, y), time.sleep(.12)
    yield "pointer moved"
    shade = desk.cover()
    time.sleep(.8)
    desk.uncover(shade)
    yield "covered and shown"
    desk.show(window, "minimize"), time.sleep(.8), desk.show(window, "restore")
    yield "minimized and restored"
    desk.place(window, 10, 10, 560, 480)
    yield "made smaller"
    desk.place(window, 10, 10, 760, 640)
    yield "made larger"
    at(300, 450), desk.wheel(3)
    yield "scrolled back"


def play(name, screen, theme):
    app = start(name, f"demo/{screen}.loom", "--theme", theme, "--size", "700x600", stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    shots = {}
    try:
        window = desk.window_of(app)
        time.sleep(2)
        desk.user.SetForegroundWindow(window)
        desk.place(window, 10, 10, 720, 620)
        time.sleep(.5)
        for label in steps(window):
            time.sleep(1)
            # A caret blinks, so look a few times.
            shots[label] = []
            for _ in range(4):
                shots[label].append(desk.capture(*desk.client(window)))
                time.sleep(.27)
    finally:
        app.kill()
        app.wait()
    return shots


first, second = sys.argv[1:3]
good = bad = 0
for screen, theme in SCREENS:
    one, two = play(first, screen, theme), play(second, screen, theme)
    print(f"\n{screen} {theme}: {first} against {second}")
    previous = None
    for index, label in enumerate(one):
        same = any(a == b for a in one[label] for b in two[label])
        verdict = "same picture" if same else "DIFFERENT " + desk.compare(one[label][0], two[label][0])
        good, bad = good + same, bad + (not same)
        moved = "" if previous is None else f"(the step changed: {desk.compare(previous, two[label][0])[:60]})"
        previous = two[label][0]
        print(f"   {label:24} {two[label][0][0]}x{two[label][0][1]} {verdict} {moved}", flush=True)
        desk.save(PLACE / f"{screen}-{theme}-{index}-{second}.png", two[label][0])
        if not same or index in (0, 4):
            desk.save(PLACE / f"{screen}-{theme}-{index}-{first}.png", one[label][0])
print(f"\nALL look: {good} steps show the same picture, {bad} differ")

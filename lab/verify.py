"""Compares each partly redrawn frame with a full redraw of the same buffer, in all scenes and while the window is resized, hidden, covered and moved."""
import re, threading, time
from common import *
import desk

ALL = """chat-albums-loading chat-context-menu chat-emoji-wall chat-fling-live chat-glass-chrome chat-history-prepend chat-rich-text chat-selection chat-stream-burst chatlist-animated-rows
chatlist-folders chatlist-hover-sweep chatlist-live chatlist-reorder emoji-picker-fling emoji-search-morph everything-window gift-grid-live media-grid-fling media-grid-zoom media-viewer-morph
modal-over-list nested-cards player-morph-glass profile-parallax push-while-streaming search-results-fling search-typing sidebar-drag-reflow sticker-grid-fling stories-collapse theme-switch
voice-playback window-resize""".split()
total = [0, 0, 0, 0]


def follow(app):
    lines = []

    def read():
        for line in app.stdout:
            lines.append(line.decode("utf-8", "replace").strip())
    thread = threading.Thread(target=read)
    thread.start()
    return lines, thread


def last(lines):
    found = [line for line in lines if line.startswith("VERIFY")]
    return dict(re.findall(r"(\S+)=(\S+)", found[-1])) if found else {}


def scene(name, bench, *more, extra="", act=None):
    with tempfile.TemporaryDirectory() as spot:
        out = pathlib.Path(spot, "out.json")
        environment = {**os.environ, "LAB": extra}
        app = subprocess.Popen([str(folder(name) / "LoomDesktop.exe"), "--bench", bench, "--json", str(out), *more], cwd=folder(name), env=environment, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        lines, thread = follow(app)
        if act:
            act(app, lines)
        try:
            app.wait(timeout=240)
        except subprocess.TimeoutExpired:
            app.kill()
            print("timeout", bench)
        thread.join(10)
    numbers = last(lines)
    presents = {}
    for line in lines:
        if line.startswith("PRESENT"):
            presents[line] = presents.get(line, 0) + 1
    print(f"{bench:24}{extra:13}exit {app.returncode} frames {numbers.get('frames', '-'):>5} partial {numbers.get('partial', '-'):>5} unchanged {numbers.get('unchanged', '-'):>4} DIFFERENT {numbers.get('different', '-'):>4}"
          f" worst {numbers.get('worst', '-'):>3} redrawn {numbers.get('share', '-'):>5} % size {numbers.get('size', '-')} buffers {numbers.get('buffers', '-')} {presents or ''}", flush=True)
    for line in [line for line in lines if line.startswith("DIFFERENT")][:4]:
        print("       ", line)
    causes = [line for line in lines if line.startswith("CAUSE")]
    if causes:
        print("        ", {cause: causes.count(cause) for cause in sorted(set(causes))})
    other = [line for line in lines if not line.startswith(("VERIFY", "DIFFERENT", "PRESENT", "CAUSE"))]
    if other or not numbers:
        print("        output:", other[-6:])
    if extra != "miss":
        for index, key in enumerate(("frames", "partial", "unchanged", "different")):
            total[index] += int(numbers.get(key, 0))
    return lines


def events(app, lines):
    window = desk.window_of(app)
    x, y, width, height = desk.frame(window)
    print(f"        window at {x},{y} size {width}x{height}")
    shade = []

    def phase(label, action, wait=.8):
        before = last(lines)
        action()
        time.sleep(wait)
        after = last(lines)
        number = lambda key: int(after.get(key, 0)) - int(before.get(key, 0))
        print(f"        {label:26} frames {number('frames'):4} partial {number('partial'):4} different {number('different'):3} size {after.get('size')}", flush=True)
    time.sleep(1.5)
    phase("nothing", lambda: None)
    for turn in range(1 if mode == "few" else 2):
        phase("covered", lambda: shade.append(desk.cover()), 1.5)
        phase("uncovered", lambda: desk.uncover(shade.pop()))
        phase("half covered", lambda: shade.append(desk.cover(0, 0, 400, 400)))
        phase("uncovered", lambda: desk.uncover(shade.pop()))
        phase("minimized", lambda: desk.show(window, "minimize"), 1.2)
        phase("restored", lambda: desk.show(window, "restore"), 1.2)
        for w_, h_ in ((700, 500), (900, 640), (420, 660), (901, 641)):
            phase(f"resized to {w_}x{h_}", lambda: desk.place(window, 10, 10, w_, h_))
        phase("moved half out", lambda: desk.place(window, 600, 300, 900, 640))
        phase("moved back", lambda: desk.place(window, 5, 5, 900, 640))
        phase("maximized", lambda: desk.show(window, "maximize"))
        phase("normal", lambda: desk.show(window, "restore"))
        phase("hidden", lambda: desk.show(window, "hide"))
        phase("shown", lambda: desk.show(window, "show"))

        def drag():
            for step in range(25):
                desk.place(window, 5, 5, 700 + step * 8, 500 + step * 5)
                time.sleep(.03)
        phase("dragged edge", drag)
    print(f"        still running after the events: {app.poll() is None}", flush=True)
    app.kill()


def switch(app, lines):
    """Takes the display driver away while the program draws, and gives it back."""
    desk.window_of(app)
    time.sleep(2)
    for verb in ("Disable", "Enable"):
        before = last(lines)
        done = subprocess.run(["powershell", "-NoProfile", "-Command", f"Get-PnpDevice -Class Display | Where-Object {{$_.FriendlyName -match 'Hyper-V'}} | {verb}-PnpDevice -Confirm:$false"], capture_output=True, text=True)
        time.sleep(4)
        after = last(lines)
        print(f"        {verb} display: {done.returncode} {done.stderr.strip()[:200]} frames {before.get('frames')} -> {after.get('frames')} different {before.get('different')} -> {after.get('different')} alive {app.poll() is None}", flush=True)


mode = sys.argv[1]
if mode == "few":
    short = ("--frames", "60")  # 600 more frames follow the measured ones.
    for bench in ("voice-playback", "chatlist-live", "search-typing", "sticker-grid-fling", "media-grid-fling", "chat-fling-live", "window-resize"):
        scene("verify", bench, *short)
    scene("verify", "voice-playback", *short, extra="transparent")
    scene("verify", "voice-playback", "--frames", "100000", act=events)
    print("\nControl: the damage of one buffer is left out on purpose, so frames must differ")
    scene("verify", "voice-playback", *short, extra="miss")
elif mode == "scenes":
    for bench in ALL:
        scene("verify", bench)
    for bench in ("voice-playback", "chatlist-live", "search-typing", "chat-context-menu"):
        scene("verify", bench, extra="transparent")
    print("\nControl: the damage of one buffer is left out on purpose, so frames must differ")
    for bench in ("voice-playback", "chatlist-live", "search-typing"):
        scene("verify", bench, extra="miss")
else:
    for bench in ("voice-playback", "chatlist-live", "chat-stream-burst"):
        scene("verify", bench, "--frames", "100000", act=events)
    scene("verify", "voice-playback", "--frames", "1200", act=switch)
    subprocess.run(["powershell", "-NoProfile", "-Command", "Get-PnpDevice -Class Display | Format-Table Status,FriendlyName -AutoSize"])
print(f"\nALL {mode}: frames {total[0]} partial {total[1]} unchanged {total[2]} DIFFERENT {total[3]}")

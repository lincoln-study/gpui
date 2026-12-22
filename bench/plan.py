"""Prints the jobs of the workflow."""
import json

SCENES = """chat-albums-loading chat-context-menu chat-emoji-wall chat-fling-live chat-glass-chrome chat-history-prepend
chat-rich-text chat-selection chat-stream-burst chatlist-animated-rows chatlist-folders chatlist-hover-sweep chatlist-live
chatlist-reorder emoji-picker-fling emoji-search-morph everything-window gift-grid-live media-grid-fling media-grid-zoom
media-viewer-morph modal-over-list nested-cards player-morph-glass profile-parallax push-while-streaming search-results-fling
search-typing sidebar-drag-reflow sticker-grid-fling stories-collapse theme-switch voice-playback window-resize""".split()
assert len(SCENES) == 34

settings = json.load(open("bench/plan.json"))
systems = settings["systems"]
libs = [{"system": s, "name": n, "commit": c} for s in systems for n, c in settings["libs"].items()]
jobs = []
for job in settings["jobs"]:
    scenes = SCENES if job["scenes"] == "all" else job["scenes"].split() or [""]
    for system in systems:
        if system not in job.get("systems", systems):
            continue
        for display in job["displays"]:
            for i in range(job["split"]):
                part = scenes[i::job["split"]]
                if part:
                    jobs.append({"system": system, "display": display, "id": f"{job.get('name', job['script'])}-{i}", "script": job["script"], "args": " ".join([*job.get("args", []), *part])})
print("libs=" + json.dumps(libs))
print("jobs=" + json.dumps(jobs))
print("systems=" + json.dumps(systems))

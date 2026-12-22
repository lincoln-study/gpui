"""Who owns the working set of a scene near its peak: modules, mapped files, shared sections, heaps, big blocks, stacks."""
import collections, struct, time
from common import *

kernel, psapi, ntdll = ctypes.WinDLL("kernel32", use_last_error=True), ctypes.WinDLL("psapi"), ctypes.WinDLL("ntdll")
kernel.OpenProcess.restype = w.HANDLE
kernel.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
size_t, ptr = ctypes.c_size_t, ctypes.c_void_p


class Region(ctypes.Structure):
    _fields_ = [("base", ptr), ("allocation", ptr), ("allocation_protect", w.DWORD), ("partition", w.WORD), ("size", size_t), ("state", w.DWORD), ("protect", w.DWORD), ("type", w.DWORD)]


class Page(ctypes.Structure):
    _fields_ = [("address", ptr), ("attributes", size_t)]


class Counters(ctypes.Structure):
    _fields_ = [("cb", w.DWORD), ("faults", w.DWORD)] + [(n, size_t) for n in ("peak_ws", "ws", "peak_paged", "paged", "peak_nonpaged", "nonpaged", "pagefile", "peak_pagefile", "private")]


kernel.VirtualQueryEx.argtypes = [w.HANDLE, ptr, ctypes.POINTER(Region), size_t]
kernel.VirtualQueryEx.restype = size_t
kernel.K32QueryWorkingSetEx.argtypes = [w.HANDLE, ptr, w.DWORD]
kernel.K32GetMappedFileNameW.argtypes = [w.HANDLE, ptr, w.LPWSTR, w.DWORD]
kernel.K32GetProcessMemoryInfo.argtypes = [w.HANDLE, ptr, w.DWORD]
kernel.ReadProcessMemory.argtypes = [w.HANDLE, ptr, ptr, size_t, ptr]
ntdll.NtSuspendProcess.argtypes = ntdll.NtResumeProcess.argtypes = [w.HANDLE]


def counters(handle):
    c = Counters(cb=ctypes.sizeof(Counters))
    return c if kernel.K32GetProcessMemoryInfo(handle, ctypes.byref(c), c.cb) else None


def read(handle, address, size):
    buffer, got = ctypes.create_string_buffer(size), size_t()
    kernel.ReadProcessMemory(handle, address, buffer, size, ctypes.byref(got))
    return buffer.raw[:got.value]


def walk(handle):
    address, region = 0, Region()
    while kernel.VirtualQueryEx(handle, address, ctypes.byref(region), ctypes.sizeof(region)):
        if region.state == 0x1000:
            pages = region.size // 4096
            info = (Page * pages)()
            for i in range(pages):
                info[i].address = region.base + i * 4096 if region.base else i * 4096
            kernel.K32QueryWorkingSetEx(handle, info, ctypes.sizeof(info))
            valid = sum(p.attributes & 1 for p in info)
            shared = sum(1 for p in info if p.attributes & 1 and p.attributes >> 15 & 1)
            yield dict(base=region.base or 0, allocation=region.allocation or 0, size=region.size, protect=region.protect, type=region.type, resident=valid * 4096, shared=shared * 4096)
        address = (region.base or 0) + region.size


def snapshot(pid, label):
    handle = kernel.OpenProcess(0x1F0FFF, False, pid)
    ntdll.NtSuspendProcess(handle)
    now = counters(handle)
    regions = list(walk(handle))
    MB = 1 << 20
    print(f"\n#### {label}: working set {now.ws / MB:.1f} MB, peak {now.peak_ws / MB:.1f}, private bytes {now.private / MB:.1f}, page faults {now.faults}", flush=True)
    kinds, names, blocks = collections.Counter(), collections.defaultdict(lambda: [0, 0, 0]), {}
    heads = {}
    for r in regions:
        name = ctypes.create_unicode_buffer(600)
        if r["type"] in (0x1000000, 0x40000):
            kernel.K32GetMappedFileNameW(handle, r["base"], name, 600)
        file = name.value.rsplit("\\", 1)[-1]
        if r["type"] == 0x1000000:
            kind, owner = "image", file
        elif r["type"] == 0x40000:
            kind, owner = ("mapped file", file) if file else ("shared section", f"section {r['size'] // 1024} KB")
        else:
            if r["allocation"] not in heads:
                heads[r["allocation"]] = read(handle, r["allocation"], 64)
            head = heads[r["allocation"]]
            signature = struct.unpack_from("<I", head, 16)[0] if len(head) >= 20 else 0
            kind = {0xFFEEFFEE: "heap (nt)", 0xDDEEDDEE: "heap (segment)"}.get(signature, "private")
            if r["protect"] & 0xF0:
                kind = "private executable"
            owner = None
        kinds[kind] += r["resident"]
        if owner is not None:
            entry = names[(kind, owner)]
            entry[0] += r["resident"]; entry[1] += r["resident"] - r["shared"]; entry[2] += r["size"]
        else:
            block = blocks.setdefault(r["allocation"], [kind, 0, 0, False, 0])
            block[1] += r["resident"]; block[2] += r["size"]; block[3] |= bool(r["protect"] & 0x100); block[4] = max(block[4], r["protect"] & 0xFF)
            if r["protect"] & 0xF0:
                block[0] = kind
    stack = sum(b[1] for b in blocks.values() if b[3])
    print("  by kind: " + ", ".join(f"{k} {v / MB:.1f}" for k, v in kinds.most_common()) + f" (stacks with a guard page {stack / MB:.1f})")
    for kind in ("image", "mapped file", "shared section"):
        rows = sorted(((v, n) for (k, n), v in names.items() if k == kind), reverse=True)
        print(f"  {kind}: {len(rows)} names")
        for (resident, own, size), n in rows[:28]:
            if resident >= 150 * 1024:
                print(f"    {resident / MB:7.2f} MB resident, {own / MB:6.2f} not shared, {size / MB:7.2f} mapped  {n}")
    print("  private blocks by size (count x committed KB = resident MB)")
    sizes = collections.defaultdict(lambda: [0, 0])
    for kind, resident, size, guard, protect in blocks.values():
        entry = sizes[(kind + (" stack" if guard else ""), size // 1024 if size >= 256 * 1024 else 0, protect)]
        entry[0] += 1; entry[1] += resident
    for (kind, size, protect), (count, resident) in sorted(sizes.items(), key=lambda kv: -kv[1][1])[:45]:
        if resident >= 200 * 1024:
            print(f"    {count:5} x {size or '<256':>7} KB = {resident / MB:7.2f} MB  {kind} {protect:#x}")
    ntdll.NtResumeProcess(handle)
    kernel.CloseHandle(handle)


if __name__ == "__main__":
    facts = json.loads((RESULT / "facts.json").read_text()) if (RESULT / "facts.json").exists() else []
    peaks = {(f["scene"], f["build"]): max(r["peakMegabytes"] for r in f["runs"]) for f in facts}
    name = variants()[0]
    for scene in ["still-spinner", "sticker-grid-fling", "voice-playback", "media-grid-fling", "everything-window", "chat-fling-live"]:
        spot = tempfile.mkdtemp()
        app = start(name, "--bench", scene, "--json", spot + "/out.json", "--frames", "4000", stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        handle, began, best = kernel.OpenProcess(0x1F0FFF, False, app.pid), time.time(), 0
        goal = peaks.get((scene, name), 0) * 0.985
        while app.poll() is None and time.time() - began < 45:
            now = counters(handle)
            if now and (goal and now.ws / 1048576 >= goal or not goal and time.time() - began > 8):
                break
            time.sleep(0.02)
        if app.poll() is None:
            snapshot(app.pid, f"{scene} {name} after {time.time() - began:.1f} s, goal {goal:.1f}")
            app.kill()
        else:
            print(scene, "ended early", app.returncode, flush=True)

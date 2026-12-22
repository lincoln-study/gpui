"""Samples the processor during a scene with ETW and sums the samples by thread, module and function."""
import collections, glob, re, sys, time, urllib.request
from common import *

WORK = ROOT / "etw"
WORK.mkdir(exist_ok=True)
PROFILE = """<?xml version="1.0" encoding="utf-8"?>
<WindowsPerformanceRecorder Version="1.0" Author="lab">
  <Profiles>
    <SystemCollector Id="Collector" Name="NT Kernel Logger"><BufferSize Value="1024"/><Buffers Value="512"/></SystemCollector>
    <SystemProvider Id="CpuProvider">
      <Keywords><Keyword Value="ProcessThread"/><Keyword Value="Loader"/><Keyword Value="SampledProfile"/></Keywords>
      <Stacks><Stack Value="SampledProfile"/></Stacks>
    </SystemProvider>
    <SystemProvider Id="AllocProvider">
      <Keywords><Keyword Value="ProcessThread"/><Keyword Value="Loader"/><Keyword Value="VirtualAllocation"/></Keywords>
      <Stacks><Stack Value="VirtualAllocation"/></Stacks>
    </SystemProvider>
    <Profile Id="Cpu.Verbose.File" Name="Cpu" Description="cpu" LoggingMode="File" DetailLevel="Verbose">
      <Collectors><SystemCollectorId Value="Collector"><SystemProviderId Value="CpuProvider"/></SystemCollectorId></Collectors>
    </Profile>
    <Profile Id="Alloc.Verbose.File" Name="Alloc" Description="alloc" LoggingMode="File" DetailLevel="Verbose">
      <Collectors><SystemCollectorId Value="Collector"><SystemProviderId Value="AllocProvider"/></SystemCollectorId></Collectors>
    </Profile>
  </Profiles>
</WindowsPerformanceRecorder>
"""


def call(*arguments, limit=900, quiet=False):
    print("$", " ".join(map(str, arguments))[:200], flush=True)
    try:
        done = subprocess.run(list(map(str, arguments)), capture_output=True, text=True, errors="replace", timeout=limit)
    except subprocess.TimeoutExpired:
        print("  timeout", flush=True)
        return None
    if done.returncode or not quiet:
        print("  exit", done.returncode, (done.stdout + done.stderr).strip()[-700:], flush=True)
    return done


def toolkit():
    for place in glob.glob(r"C:\Program Files*\Windows Kits\10\Windows Performance Toolkit\xperf.exe"):
        return place
    setup = str(WORK / "adksetup.exe")
    for url in ("https://go.microsoft.com/fwlink/?linkid=2289980", "https://go.microsoft.com/fwlink/?linkid=2271337"):
        try:
            urllib.request.urlretrieve(url, setup)
        except Exception as error:
            print("download", url, error, flush=True)
            continue
        call(setup, "/quiet", "/norestart", "/ceip", "off", "/features", "OptionId.WindowsPerformanceToolkit", limit=900)
        for place in glob.glob(r"C:\Program Files*\Windows Kits\10\Windows Performance Toolkit\xperf.exe"):
            return place
    return None


xperf = toolkit()
print("xperf:", xperf, flush=True)
wpr = r"C:\Windows\System32\wpr.exe"
(WORK / "lab.wprp").write_text(PROFILE)
name = variants()[0]
environment = {**os.environ, "_NT_SYMBOL_PATH": f"{folder(name)};srv*C:\\symbols*https://msdl.microsoft.com/download/symbols", "_NT_SYMCACHE_PATH": "C:\\symcache"}
os.environ.update(environment)


def record(kind, scene, *more):
    trace = WORK / f"{kind}-{scene}.etl"
    call(wpr, "-cancel", quiet=True)
    if (call(wpr, "-start", f"{WORK / 'lab.wprp'}!{kind}", "-filemode") or 1) == 1:
        return None
    report = bench(name, scene, *more)
    call(wpr, "-stop", trace, limit=600)
    print(scene, report and f"{report['processMs'] / report['frames']:.2f} ms per frame", flush=True)
    return trace if trace.exists() else None


def dump(trace):
    text = trace.with_suffix(".txt")
    call(xperf, "-i", trace, "-o", text, "-target", "human", "-symbols", "-a", "dumper", limit=1200)
    return text if text.exists() else None


def fields(line):
    return [part.strip() for part in line.split(",")]


def cpu(text, scene):
    threads, modules, functions, inside = collections.Counter(), collections.Counter(), collections.Counter(), collections.Counter()
    per_thread = collections.defaultdict(collections.Counter)
    others, total, waiting = collections.Counter(), 0, None
    stack = []

    def close():
        for frame in set(stack):
            inside[frame] += 1

    heads = []
    with open(text, errors="replace") as lines:
        for line in lines:
            kind = line.split(",", 1)[0].strip()
            if kind == "SampledProfile":
                f = fields(line)
                if len(heads) < 3:
                    heads.append(line.rstrip())
                if len(f) < 8 or f[1] == "TimeStamp":
                    continue
                if not f[2].lower().startswith("loomdesktop"):
                    others[re.sub(r"\s*\(.*", "", f[2])] += 1
                    continue
                total += 1
                thread, function = f[6], f[7]
                module = function.split("!")[0]
                threads[thread] += 1; modules[module] += 1; functions[function] += 1
                per_thread[thread][function] += 1
                close(); stack = []
                waiting = (f[1], f[3])
            elif kind == "Stack" and waiting:
                f = fields(line)
                if len(f) >= 6 and (f[1], f[2]) == waiting:
                    stack.append(f[5])
    close()
    print("\n".join(heads))
    print(f"\n#### processor, {scene}: {total} samples in LoomDesktop; other processes: {', '.join(f'{n} {c}' for n, c in others.most_common(8))}")
    share = lambda c: f"{100 * c / max(1, total):5.1f}%"
    print("  by thread start"); [print("   ", share(c), n) for n, c in threads.most_common(12)]
    print("  by module"); [print("   ", share(c), n) for n, c in modules.most_common(22)]
    print("  by function"); [print("   ", share(c), n) for n, c in functions.most_common(70)]
    print("  with callers"); [print("   ", share(c), n) for n, c in inside.most_common(140)]
    for thread, counter in sorted(per_thread.items(), key=lambda kv: -sum(kv[1].values()))[:4]:
        print(f"  in thread {thread}"); [print("   ", share(c), n) for n, c in counter.most_common(25)]
    sys.stdout.flush()


if __name__ == "__main__":
    if not xperf:
        sys.exit("no Windows Performance Toolkit")
    scenes = sys.argv[1:] or ["voice-playback", "chat-fling-live", "media-grid-fling"]
    for scene in scenes:
        trace = record("Cpu", scene)
        if trace:
            print("trace", trace.stat().st_size >> 20, "MB", flush=True)
            text = dump(trace)
            if text:
                print("text", text.stat().st_size >> 20, "MB", flush=True)
                cpu(text, scene)
                text.unlink()
            trace.unlink()

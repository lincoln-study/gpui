"""Lists what holds the memory at the peak of a scene."""
import glob, os, re, subprocess, sys

scene = sys.argv[1]
os.makedirs("out", exist_ok=True)
app = os.path.abspath("LoomDesktop")
subprocess.run(["heaptrack", "-o", os.path.abspath("out/heap"), f"{app}/LoomDesktop", "--bench", scene, "--json", "/tmp/heap.json"], cwd=app, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=900)
file = sorted(glob.glob("out/heap*"))[0]
text = subprocess.run(["heaptrack_print", "-f", file, "-p", "1", "-a", "0", "-T", "0", "-l", "0", "-n", "40", "-s", "4"], capture_output=True, text=True, timeout=600).stdout
text = subprocess.run(["/tmp/swift-demangle", "-compact", "-simplified"], input=re.sub(r"\$s", "$s", text), capture_output=True, text=True).stdout or text
open("out/heap.txt", "w").write(text)
os.remove(file)
print(text[:24000])
print("....")
print(text[-900:])

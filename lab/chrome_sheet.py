"""chrome_sheet.py FONT LIST PIXELS_PER_EM OUT.png: the same sheet drawn by headless Chrome."""
import http.server, os, shutil, subprocess, sys, tempfile, threading

font, lines, size, out = sys.argv[1:]
folder = tempfile.mkdtemp()
shutil.copy(font, folder + "/font.ttf")
shutil.copy(lines, folder + "/list.txt")
shutil.copy(os.path.dirname(os.path.abspath(__file__)) + "/page.html", folder)
done = threading.Event()


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args):
        super().__init__(*args, directory=folder)

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        if self.path == "/error.txt":
            print("SUMMARY page failed:", body.decode())
        else:
            open(out, "wb").write(body)
        self.send_response(200)
        self.end_headers()
        done.set()

    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
url = f"http://127.0.0.1:{server.server_port}/page.html?font=font.ttf&list=list.txt&size={size}&out=sheet.png"
chrome = subprocess.Popen(
    ["google-chrome", "--headless=new", "--no-sandbox", "--disable-gpu", f"--user-data-dir={folder}/profile", url],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
)
ok = done.wait(120)
chrome.terminate()
sys.exit(0 if ok and os.path.exists(out) else 1)

"""Small helpers for real windows: find, move, cover and capture them, and press keys."""
import ctypes, ctypes.wintypes as w, struct, time, zlib

user, gdi = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("gdi32")
ptr = ctypes.c_void_p
user.SetProcessDpiAwarenessContext.argtypes = [ptr]
user.SetProcessDpiAwarenessContext(ptr(-4))
for library, name, result, arguments in (
        (user, "GetDC", ptr, [ptr]), (user, "ReleaseDC", ctypes.c_int, [ptr, ptr]), (user, "GetWindowThreadProcessId", w.DWORD, [ptr, ptr]), (user, "IsWindowVisible", w.BOOL, [ptr]),
        (user, "GetWindowRect", w.BOOL, [ptr, ptr]), (user, "GetClientRect", w.BOOL, [ptr, ptr]), (user, "ClientToScreen", w.BOOL, [ptr, ptr]), (user, "ShowWindow", w.BOOL, [ptr, ctypes.c_int]),
        (user, "SetWindowPos", w.BOOL, [ptr, ptr, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, w.UINT]), (user, "SetForegroundWindow", w.BOOL, [ptr]), (user, "DestroyWindow", w.BOOL, [ptr]),
        (user, "CreateWindowExW", ptr, [w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ptr, ptr, ptr, ptr]),
        (gdi, "CreateCompatibleDC", ptr, [ptr]), (gdi, "CreateCompatibleBitmap", ptr, [ptr, ctypes.c_int, ctypes.c_int]), (gdi, "SelectObject", ptr, [ptr, ptr]), (gdi, "DeleteObject", w.BOOL, [ptr]), (gdi, "DeleteDC", w.BOOL, [ptr]),
        (gdi, "BitBlt", w.BOOL, [ptr, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ptr, ctypes.c_int, ctypes.c_int, w.DWORD]),
        (gdi, "GetDIBits", ctypes.c_int, [ptr, ptr, w.UINT, w.UINT, ptr, ptr, w.UINT])):
    function = getattr(library, name)
    function.restype, function.argtypes = result, arguments
EnumProc = ctypes.WINFUNCTYPE(w.BOOL, ptr, ptr)
user.EnumWindows.argtypes = [EnumProc, ptr]


def window_of(process, patience=15):
    end = time.time() + patience
    while time.time() < end and process.poll() is None:
        found = []

        def look(handle, _):
            owner = w.DWORD()
            user.GetWindowThreadProcessId(handle, ctypes.byref(owner))
            if owner.value == process.pid and user.IsWindowVisible(handle):
                box = w.RECT()
                user.GetWindowRect(handle, ctypes.byref(box))
                found.append(((box.right - box.left) * (box.bottom - box.top), handle))
            return True
        user.EnumWindows(EnumProc(look), None)
        if found and max(found)[0] > 10000:
            return max(found)[1]
        time.sleep(.05)


def frame(window):
    box = w.RECT()
    user.GetWindowRect(window, ctypes.byref(box))
    return box.left, box.top, box.right - box.left, box.bottom - box.top


def client(window):
    box, spot = w.RECT(), w.POINT(0, 0)
    user.GetClientRect(window, ctypes.byref(box))
    user.ClientToScreen(window, ctypes.byref(spot))
    return spot.x, spot.y, box.right, box.bottom


def place(window, x, y, width, height):
    return user.SetWindowPos(window, None, x, y, width, height, 0x14)  # no z-order, no activation


def show(window, how):
    return user.ShowWindow(window, {"hide": 0, "normal": 1, "maximize": 3, "show": 5, "minimize": 6, "restore": 9}[how])


def cover(x=0, y=0, width=0, height=0):
    """A black window above everything; close it with `uncover`."""
    width, height = width or user.GetSystemMetrics(0), height or user.GetSystemMetrics(1)
    return user.CreateWindowExW(0x08000088, "Static", "cover", 0x90000004, x, y, width, height, None, None, None, None)


def uncover(window):
    user.DestroyWindow(window)
    message = w.MSG()
    while user.PeekMessageW(ctypes.byref(message), None, 0, 0, 1):
        user.DispatchMessageW(ctypes.byref(message))


def capture(x, y, width, height):
    """The pixels of the screen, as rows of BGRX."""
    screen = user.GetDC(None)
    memory = gdi.CreateCompatibleDC(screen)
    bitmap = gdi.CreateCompatibleBitmap(screen, width, height)
    before = gdi.SelectObject(memory, bitmap)
    good = gdi.BitBlt(memory, 0, 0, width, height, screen, x, y, 0x40CC0020)
    gdi.SelectObject(memory, before)
    header = ctypes.create_string_buffer(struct.pack("<IiiHHIIiiII", 40, width, -height, 1, 32, 0, 0, 0, 0, 0, 0) + bytes(16))
    pixels = ctypes.create_string_buffer(width * height * 4)
    rows = gdi.GetDIBits(memory, bitmap, 0, height, pixels, header, 0)
    gdi.DeleteObject(bitmap), gdi.DeleteDC(memory), user.ReleaseDC(None, screen)
    return width, height, pixels.raw if good and rows else b""


def save(path, picture):
    width, height, pixels = picture
    rows = bytearray()
    for y in range(height):
        row = pixels[y * width * 4:(y + 1) * width * 4]
        line = bytearray(width * 3)
        line[0::3], line[1::3], line[2::3] = row[2::4], row[1::4], row[0::4]
        rows += b"\0" + line
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b""))


def compare(one, two):
    """How many pixels differ, by how much, and in which box."""
    if one[:2] != two[:2]:
        return f"sizes {one[:2]} and {two[:2]}"
    if one[2] == two[2]:
        return "same"
    width, count, worst, xs, ys = one[0], 0, 0, [], []
    for index in range(0, len(one[2]), 4):
        a, b = one[2][index:index + 3], two[2][index:index + 3]
        if a != b:
            count += 1
            worst = max(worst, *(abs(p - q) for p, q in zip(a, b)))
            xs.append(index // 4 % width), ys.append(index // 4 // width)
    return f"{count} pixels differ by up to {worst} in {min(xs)},{min(ys)}..{max(xs)},{max(ys)}" if count else "same"


class MouseInput(ctypes.Structure):
    _fields_ = [("dx", w.LONG), ("dy", w.LONG), ("data", w.DWORD), ("flags", w.DWORD), ("time", w.DWORD), ("extra", ptr)]


class KeyInput(ctypes.Structure):
    _fields_ = [("key", w.WORD), ("scan", w.WORD), ("flags", w.DWORD), ("time", w.DWORD), ("extra", ptr)]


class Both(ctypes.Union):
    _fields_ = [("mouse", MouseInput), ("key", KeyInput)]


class Input(ctypes.Structure):
    _fields_ = [("kind", w.DWORD), ("both", Both)]


def send(*inputs):
    return user.SendInput(len(inputs), (Input * len(inputs))(*inputs), ctypes.sizeof(Input))


def mouse(flags, data=0):
    return send(Input(0, Both(mouse=MouseInput(0, 0, data & 0xFFFFFFFF, flags, 0, None))))


def move(x, y):
    user.SetCursorPos(x, y)
    mouse(1)


def click():
    mouse(2), time.sleep(.03), mouse(4)


def wheel(notches):
    mouse(0x800, notches * 120)


def type_text(text):
    for character in text:
        for flags in (4, 6):
            send(Input(1, Both(key=KeyInput(0, ord(character), flags, 0, None))))
        time.sleep(.03)

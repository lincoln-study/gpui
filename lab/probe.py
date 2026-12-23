"""What DXGI, Direct3D 11, DXCore and the kernel say about every display adapter."""
import ctypes, ctypes.wintypes as w, struct, uuid

ptr, ulong = ctypes.c_void_p, ctypes.c_ulong


def guid(text):
    return ctypes.create_string_buffer(uuid.UUID(text).bytes_le, 16)


def call(this, index, *arguments, types=None):
    """Calls entry `index` of the vtable of a COM object."""
    table = ctypes.cast(ctypes.cast(this, ctypes.POINTER(ptr))[0], ctypes.POINTER(ptr))
    kind = ctypes.WINFUNCTYPE(ctypes.c_long, ptr, *(types or [type(a) if not isinstance(a, ctypes.Array) else ptr for a in arguments]))
    return kind(table[index])(this, *[ctypes.cast(a, ptr) if isinstance(a, ctypes.Array) else a for a in arguments]) & 0xFFFFFFFF


class Luid(ctypes.Structure):
    _fields_ = [("low", ulong), ("high", ctypes.c_long)]


class Desc(ctypes.Structure):
    _fields_ = [("name", ctypes.c_wchar * 128), ("vendor", ctypes.c_uint), ("device", ctypes.c_uint), ("subsystem", ctypes.c_uint), ("revision", ctypes.c_uint),
                ("video", ctypes.c_size_t), ("system", ctypes.c_size_t), ("shared", ctypes.c_size_t), ("luid", Luid), ("flags", ctypes.c_uint)]


dxgi, d3d11, gdi = ctypes.WinDLL("dxgi"), ctypes.WinDLL("d3d11"), ctypes.WinDLL("gdi32")
FACTORY1, DXGI_DEVICE, ADAPTER1 = guid("770aae78-f26f-4dba-a829-253c83d1b387"), guid("54ec77fa-1377-44e6-8c32-88fd5f44c84c"), guid("29038f61-3839-4626-91fd-086879011a05")
ADAPTER3 = guid("645967A4-1392-4310-A798-8053CE3E93FD")


def describe(adapter, label):
    desc = Desc()
    result = call(adapter, 10, ctypes.byref(desc), types=[ptr])
    outputs, output = 0, ptr()
    while call(adapter, 7, ctypes.c_uint(outputs), ctypes.byref(output), types=[ctypes.c_uint, ptr]) == 0:
        outputs += 1
    version = ctypes.c_longlong()
    support = call(adapter, 9, DXGI_DEVICE, ctypes.byref(version), types=[ptr, ptr])
    print(f"  {label}: {result:#x} '{desc.name}' vendor {desc.vendor:#x} device {desc.device:#x} subsystem {desc.subsystem:#x} revision {desc.revision} "
          f"video {desc.video >> 20} MB system {desc.system >> 20} MB shared {desc.shared >> 20} MB luid {desc.luid.high:x}:{desc.luid.low:x} FLAGS {desc.flags:#x} outputs {outputs} "
          f"driver {support:#x} {version.value >> 48 & 65535}.{version.value >> 32 & 65535}.{version.value >> 16 & 65535}.{version.value & 65535}")
    three = ptr()
    if call(adapter, 0, ADAPTER3, ctypes.byref(three), types=[ptr, ptr]) == 0:
        for segment in (0, 1):
            memory = (ctypes.c_uint64 * 4)()
            got = call(three, 14, ctypes.c_uint(0), ctypes.c_int(segment), memory, types=[ctypes.c_uint, ctypes.c_int, ptr])
            print(f"    memory segment {segment}: {got:#x} budget {memory[0] >> 20} MB usage {memory[1] >> 20} MB")
    return desc


class OpenLuid(ctypes.Structure):
    _fields_ = [("luid", Luid), ("adapter", ctypes.c_uint)]


class Query(ctypes.Structure):
    _fields_ = [("adapter", ctypes.c_uint), ("type", ctypes.c_uint), ("data", ptr), ("size", ctypes.c_uint)]


def kernel(luid):
    opened = OpenLuid(luid=luid)
    status = gdi.D3DKMTOpenAdapterFromLuid(ctypes.byref(opened))
    names = ["RenderSupported", "DisplaySupported", "SoftwareDevice", "PostDevice", "HybridDiscrete", "HybridIntegrated", "IndirectDisplayDevice", "Paravirtualized", "ACGSupported",
             "SupportSetTimingsFromVidPn", "Detachable", "ComputeOnly", "Prototype", "RuntimePowerManagement"]
    for kind, label in ((15, "adapter type"), (57, "adapter type render")):
        value = ctypes.c_uint()
        query = Query(opened.adapter, kind, ctypes.addressof(value), 4)
        got = gdi.D3DKMTQueryAdapterInfo(ctypes.byref(query)) & 0xFFFFFFFF
        print(f"    kernel {label}: open {status & 0xFFFFFFFF:#x} query {got:#x} value {value.value:#x} {[n for i, n in enumerate(names) if value.value >> i & 1]}")


def core(luid):
    try:
        library = ctypes.WinDLL("dxcore")
    except OSError as error:
        return print("    no dxcore", error)
    factory, adapter = ptr(), ptr()
    print(f"    dxcore factory {library.DXCoreCreateAdapterFactory(guid('78ee5945-c36e-4b13-a669-005dd11c0f06'), ctypes.byref(factory)) & 0xFFFFFFFF:#x}", end="")
    found = call(factory, 4, ctypes.byref(luid), guid("f0db4c7f-fe5a-42a2-bd62-f2a6cf6fc83e"), ctypes.byref(adapter), types=[ptr, ptr, ptr])
    print(f" adapter {found:#x}", end="")
    if found == 0:
        for number, label in ((11, "IsHardware"), (12, "IsIntegrated")):
            value = ctypes.c_ubyte(99)
            got = call(adapter, 6, ctypes.c_uint(number), ctypes.c_size_t(1), ctypes.byref(value), types=[ctypes.c_uint, ctypes.c_size_t, ptr])
            print(f" {label} {got:#x} {value.value}", end="")
        text = ctypes.create_string_buffer(300)
        call(adapter, 6, ctypes.c_uint(2), ctypes.c_size_t(300), text, types=[ctypes.c_uint, ctypes.c_size_t, ptr])
        print("", text.value, end="")
    print()


def device(adapter, kind, label):
    made, level, context = ptr(), ctypes.c_uint(), ptr()
    d3d11.D3D11CreateDevice.argtypes = [ptr, ctypes.c_uint, ptr, ctypes.c_uint, ptr, ctypes.c_uint, ctypes.c_uint, ptr, ptr, ptr]
    result = d3d11.D3D11CreateDevice(adapter, kind, None, 0x20, None, 0, 7, ctypes.byref(made), ctypes.byref(level), ctypes.byref(context)) & 0xFFFFFFFF
    print(f"  {label}: create {result:#x} level {level.value:#x}")
    if result:
        return
    own, parent = ptr(), ptr()
    call(made, 0, DXGI_DEVICE, ctypes.byref(own), types=[ptr, ptr])
    call(own, 7, ctypes.byref(parent), types=[ptr])
    one = ptr()
    call(parent, 0, ADAPTER1, ctypes.byref(one), types=[ptr, ptr])
    desc = describe(one, "adapter of the device")
    for number, size, name in ((1, 8, "DOUBLES/precision"), (6, 4, "ARCHITECTURE tile based"), (0, 8, "THREADING"), (4, 4, "D3D10_X"), (5, 56, "D3D11_OPTIONS"), (9, 16, "D3D9_SIMPLE"), (12, 16, "OPTIONS1"), (14, 40, "OPTIONS2"), (13, 4, "MARKER"), (15, 4, "OPTIONS3"), (16, 8, "GPU_VA")):
        data = ctypes.create_string_buffer(size)
        got = call(made, 33, ctypes.c_uint(number), data, ctypes.c_uint(size), types=[ctypes.c_uint, ptr, ctypes.c_uint])
        print(f"    feature {number} {name}: {got:#x} {struct.unpack(f'<{size // 4}I', data.raw)}")
    names = []
    for module in ("d3d10warp", "d3d11", "Microsoft.Internal.WarpPal", "dxcore", "d3d12", "D3D12Core"):
        if ctypes.WinDLL("kernel32").GetModuleHandleW(module):
            names.append(module)
    print("    loaded:", names)


factory, number = ptr(), 0
print(f"factory {dxgi.CreateDXGIFactory1(FACTORY1, ctypes.byref(factory)) & 0xFFFFFFFF:#x}", flush=True)
while True:
    adapter = ptr()
    if call(factory, 12, ctypes.c_uint(number), ctypes.byref(adapter), types=[ctypes.c_uint, ptr]):
        break
    desc = describe(adapter, f"adapter {number}")
    kernel(desc.luid)
    core(desc.luid)
    device(adapter, 0, "device")
    number += 1
device(None, 5, "WARP device")

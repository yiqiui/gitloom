"""Capture GPUI window screenshots via PrintWindow -> BMP -> PNG (no external deps)."""
import ctypes
import ctypes.wintypes as w
import os
import struct
import subprocess
import sys
import time
import zlib

OUT_DIR = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "docs", "screenshots", "audit-all")
os.makedirs(OUT_DIR, exist_ok=True)
EXE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "target", "debug", "gitloom-gpui.exe")
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def bmp_to_png(src_path, dst_path, scale=2):
    src = open(src_path, "rb").read()
    off = struct.unpack_from("<I", src, 10)[0]
    width, height = struct.unpack_from("<ii", src, 18)
    height = abs(height)
    raw = src[off:]
    nw, nh = width // scale, height // scale
    out = bytearray()
    for y in range(nh):
        out.append(0)
        row = y * scale * width * 4
        for x in range(nw):
            i = row + x * scale * 4
            out += bytes((raw[i + 2], raw[i + 1], raw[i]))

    def chunk(t, d):
        return struct.pack(">I", len(d) & 0xFFFFFFFF) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", nw, nh, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(out), 6))
        + chunk(b"IEND", b"")
    )
    open(dst_path, "wb").write(png)


def capture(name, extra_env=None, wait=3.5):
    env = dict(os.environ, GITLOOM_REPOS=REPO, **(extra_env or {}))
    proc = subprocess.Popen([EXE], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        time.sleep(wait)
        u32 = ctypes.windll.user32
        found = []

        @ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
        def cb(h, l):
            pid = w.DWORD()
            u32.GetWindowThreadProcessId(h, ctypes.byref(pid))
            if pid.value == proc.pid and u32.IsWindowVisible(h):
                found.append(h)
            return True

        try:
            ctypes.windll.shcore.SetProcessDpiAwareness(2)
        except Exception:
            u32.SetProcessDPIAware()
        u32.EnumWindows(cb, 0)
        if not found or proc.poll() is not None:
            print(f"{name}: NO WINDOW / EXITED {proc.poll()}")
            return False
        r = w.RECT()
        u32.GetWindowRect(found[0], ctypes.byref(r))
        ww, hh = r.right - r.left, r.bottom - r.top
        cr = w.RECT()
        u32.GetClientRect(found[0], ctypes.byref(cr))
        print(f"{name}: window={ww}x{hh} client={cr.right}x{cr.bottom}", flush=True)
        hdc = u32.GetDC(0)
        gdi = ctypes.windll.gdi32
        mem = gdi.CreateCompatibleDC(hdc)
        bmp = gdi.CreateCompatibleBitmap(hdc, ww, hh)
        gdi.SelectObject(mem, bmp)
        u32.PrintWindow(found[0], mem, 2)

        class BIH(ctypes.Structure):
            _fields_ = [
                ("biSize", w.DWORD), ("biWidth", w.LONG), ("biHeight", w.LONG),
                ("biPlanes", w.WORD), ("biBitCount", w.WORD), ("biCompression", w.DWORD),
                ("biSizeImage", w.DWORD), ("biXPelsPerMeter", w.LONG), ("biYPelsPerMeter", w.LONG),
                ("biClrUsed", w.DWORD), ("biClrImportant", w.DWORD),
            ]

        bi = BIH()
        bi.biSize = ctypes.sizeof(BIH)
        bi.biWidth = ww
        bi.biHeight = -hh
        bi.biPlanes = 1
        bi.biBitCount = 32
        buf = ctypes.create_string_buffer(ww * hh * 4)
        gdi.GetDIBits(mem, bmp, 0, hh, buf, ctypes.byref(bi), 0)
        hdr = b"BM" + struct.pack("<IHHI", 54 + len(buf), 0, 0, 54) + struct.pack("<IiiHHIIiiII", 40, ww, -hh, 1, 32, 0, len(buf), 0, 0, 0, 0)
        bmp_path = os.path.join(OUT_DIR, f"{name}.bmp")
        png_path = os.path.join(OUT_DIR, f"{name}.png")
        open(bmp_path, "wb").write(hdr + buf.raw)
        bmp_to_png(bmp_path, png_path)
        os.remove(bmp_path)
        gdi.DeleteObject(bmp)
        gdi.DeleteDC(mem)
        u32.ReleaseDC(0, hdc)
        print(f"{name}: OK ({ww}x{hh})")
        return True
    finally:
        proc.terminate()


if __name__ == "__main__":
    targets = sys.argv[1:] or ["commit", "diff", "log", "branches", "settings", "settings-lang", "settings-appearance"]
    envs = {
        "commit": {},
        "diff": {"GITLOOM_SELECT_FIRST": "1"},
        "log": {"GITLOOM_TAB": "log"},
        "branches": {"GITLOOM_TAB": "branches"},
        "worktree": {"GITLOOM_TAB": "worktree"},
        "stashes": {"GITLOOM_TAB": "stashes"},
        "tags": {"GITLOOM_TAB": "tags"},
        "remotes": {"GITLOOM_TAB": "remotes"},
        "submodules": {"GITLOOM_TAB": "submodules"},
        "console": {"GITLOOM_TAB": "console"},
        "settings": {"GITLOOM_TAB": "settings"},
        "settings-lang": {"GITLOOM_TAB": "settings", "GITLOOM_SETTINGS_TAB": "languages"},
        "settings-appearance": {"GITLOOM_TAB": "settings", "GITLOOM_SETTINGS_TAB": "appearance"},
    }
    for t in targets:
        capture(f"gpui-{t}", envs.get(t, {}))

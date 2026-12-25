"""What Windows itself says about the screen: which program is in front and where its window is, also
after keys were pressed, the mouse was clicked or the Start menu was opened without a key. For
windows.mjs: `look`, `press win+r tab`, `click 100 200`, `drag 100 200 50 80`, `swipe`, `menu`, `close`
the app's window, and `programs`, which lists what runs from the folder of the app."""

import ctypes as c
import json
import sys
import time
from ctypes import wintypes as w

user, kernel = c.WinDLL("user32"), c.WinDLL("kernel32")
user.SetProcessDpiAwarenessContext(c.c_void_p(-4))
user.GetForegroundWindow.restype = w.HWND
user.GetWindowLongW.argtypes = [w.HWND, c.c_int]
kernel.OpenProcess.restype = w.HANDLE
KEYS = {"win": 0x5B, "alt": 0x12, "ctrl": 0x11, "shift": 0x10, "tab": 0x09, "esc": 0x1B, "f4": 0x73, "space": 0x20}
EXSTYLE, TOPMOST, KEYUP = -20, 0x8, 0x2


def path_of(process):
    path, size = c.create_unicode_buffer(500), w.DWORD(500)
    handle = kernel.OpenProcess(0x1000, False, process)
    if handle:
        kernel.QueryFullProcessImageNameW(w.HANDLE(handle), 0, path, c.byref(size))
        kernel.CloseHandle(w.HANDLE(handle))
    return path.value


def programs():
    ids, used = (w.DWORD * 8192)(), w.DWORD()
    kernel.K32EnumProcesses(ids, c.sizeof(ids), c.byref(used))
    paths = {i: path_of(i) for i in ids[: used.value // 4]}
    return [{"id": i, "path": p} for i, p in paths.items() if "\\PC Bang\\" in p]


def about(window):
    process, title, kind, rect = w.DWORD(), c.create_unicode_buffer(200), c.create_unicode_buffer(200), w.RECT()
    user.GetWindowThreadProcessId(w.HWND(window), c.byref(process))
    user.GetWindowTextW(w.HWND(window), title, 200)
    user.GetClassNameW(w.HWND(window), kind, 200)
    user.GetWindowRect(w.HWND(window), c.byref(rect))
    return {
        "program": path_of(process.value).rsplit("\\", 1)[-1].lower(),
        "title": title.value,
        "kind": kind.value,
        "at": [rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top],
        "on_top": bool(user.GetWindowLongW(window, EXSTYLE) & TOPMOST),
    }


def look():
    windows = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def each(window, _):
        if user.IsWindowVisible(w.HWND(window)):
            windows.append(about(window))
        return True

    user.EnumWindows(each, 0)
    return {
        "front": about(user.GetForegroundWindow()),
        "screen": [user.GetSystemMetrics(0), user.GetSystemMetrics(1)],
        "windows": [x for x in windows if x["at"][2] > 1 and x["at"][3] > 1],
    }


def press(combination):
    keys = [KEYS.get(k) or ord(k.upper()) for k in combination.split("+")]
    for flags, order in ((0, keys), (KEYUP, reversed(keys))):
        for key in order:
            user.keybd_event(key, 0, flags, 0)
            time.sleep(0.02)


class Touch(c.Structure):
    _fields_ = [
        ("pointerType", w.DWORD), ("pointerId", w.UINT), ("frameId", w.UINT), ("pointerFlags", w.DWORD),
        ("sourceDevice", w.HANDLE), ("hwndTarget", w.HWND), ("ptPixelLocation", w.POINT), ("ptHimetricLocation", w.POINT),
        ("ptPixelLocationRaw", w.POINT), ("ptHimetricLocationRaw", w.POINT), ("dwTime", w.DWORD), ("historyCount", w.UINT),
        ("InputData", w.INT), ("dwKeyStates", w.DWORD), ("PerformanceCount", c.c_uint64), ("ButtonChangeType", w.INT),
        ("touchFlags", w.DWORD), ("touchMask", w.DWORD), ("rcContact", w.RECT), ("rcContactRaw", w.RECT),
        ("orientation", w.UINT), ("pressure", w.UINT),
    ]


def swipe(fingers):
    """Fingers on a touch screen, from the lower part up. Three of them open the overview of all windows."""
    assert user.InitializeTouchInjection(10, 3), c.GetLastError()
    x, y = user.GetSystemMetrics(0) // 2, user.GetSystemMetrics(1) * 3 // 4
    contacts = (Touch * fingers)()
    for move in range(30):
        for i, finger in enumerate(contacts):
            finger.pointerType, finger.pointerId = 2, i
            finger.ptPixelLocation = w.POINT(x + (i - 1) * 90, y - min(move, 28) * y // 40)
            finger.pointerFlags = 0x10006 if move == 0 else 0x40000 if move == 29 else 0x20006  # down, up, still there
        if not user.InjectTouchInput(fingers, contacts):
            print("touch failed", kernel.GetLastError(), file=sys.stderr)
        time.sleep(0.012)


command, words = sys.argv[1], sys.argv[2:]
if command == "press":
    for combination in words:
        press(combination)
        time.sleep(0.1)
elif command == "click":
    user.SetCursorPos(*map(int, words))
    for flags in (0x2, 0x4):  # left button down, up
        user.mouse_event(flags, 0, 0, 0, 0)
elif command == "drag":
    x, y, to_x, to_y = map(int, words)
    user.SetCursorPos(x, y)
    user.mouse_event(0x2, 0, 0, 0, 0)
    for part in range(21):
        time.sleep(0.03 if part else 0.4)
        user.SetCursorPos(x + (to_x - x) * part // 20, y + (to_y - y) * part // 20)
        user.mouse_event(0x1, 0, 0, 0, 0)  # no way further, but Windows takes note of the new place
    user.mouse_event(0x4, 0, 0, 0, 0)
elif command == "swipe":
    swipe(3)
elif command == "menu":
    user.FindWindowW.restype = w.HWND
    user.PostMessageW(w.HWND(user.FindWindowW("Shell_TrayWnd", None)), 0x112, 0xF130, 0)  # what the Start button does
elif command == "close":
    user.FindWindowW.restype = w.HWND
    user.PostMessageW(w.HWND(user.FindWindowW("Tauri Window", "PC Bang")), 0x112, 0xF060, 0)  # what the X in its corner does
if command not in ("look", "programs"):
    time.sleep(0.8)
print(json.dumps(programs() if command == "programs" else look()))

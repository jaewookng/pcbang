"""What Windows itself says about the screen: which program is in front and where its window is, also
after keys were pressed, the mouse was used or the app was told something. For pc.mjs: `look`,
`press win+r tab`, `click 100 200`, `drag 100 200 50 80`, `tell minimize`, `tell close`, `tell sleep`,
`tell off`, `icon left`, `icon right`, `place 40 30 900 600`, `front "Character Map"`, and `programs`,
which lists what runs from the folder of the app."""

import ctypes as c
import json
import sys
import time
from ctypes import wintypes as w

user, kernel = c.WinDLL("user32"), c.WinDLL("kernel32")
user.SetProcessDpiAwarenessContext(c.c_void_p(-4))
user.GetForegroundWindow.restype = user.FindWindowW.restype = w.HWND
user.GetWindowLongW.argtypes = [w.HWND, c.c_int]
kernel.OpenProcess.restype = w.HANDLE
KEYS = {"win": 0x5B, "alt": 0x12, "ctrl": 0x11, "shift": 0x10, "tab": 0x09, "esc": 0x1B, "f4": 0x73}
EXSTYLE, TOPMOST, KEYUP = -20, 0x8, 0x2
# What Windows tells a program: which button in the corner of its window somebody has clicked, that the PC falls
# asleep or turns off, and that somebody has clicked on its icon next to the clock.
MESSAGES = {"minimize": (0x112, 0xF020), "close": (0x112, 0xF060), "sleep": (0x218, 4), "off": (0x16, 1)}
ICON, CLICKS = 6002, {"left": 0x202, "right": 0x205}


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
    process, title, kind = w.DWORD(), c.create_unicode_buffer(300), c.create_unicode_buffer(200)
    rect, corner, inner = w.RECT(), w.POINT(), w.RECT()
    user.GetWindowThreadProcessId(w.HWND(window), c.byref(process))
    user.GetWindowTextW(w.HWND(window), title, 300)
    user.GetClassNameW(w.HWND(window), kind, 200)
    user.GetWindowRect(w.HWND(window), c.byref(rect))
    user.ClientToScreen(w.HWND(window), c.byref(corner))
    user.GetClientRect(w.HWND(window), c.byref(inner))
    return {
        "program": path_of(process.value).rsplit("\\", 1)[-1].lower(),
        "title": title.value,
        "kind": kind.value,
        "at": [rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top],
        "inside": [corner.x, corner.y, inner.right, inner.bottom],  # without the title bar and the borders
        "on_top": bool(user.GetWindowLongW(window, EXSTYLE) & TOPMOST),
        "maximized": bool(user.IsZoomed(w.HWND(window))),
        "minimized": bool(user.IsIconic(w.HWND(window))),
    }


def look():
    windows = []

    @c.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def each(window, _):
        if user.IsWindowVisible(w.HWND(window)):
            windows.append(about(window))
        return True

    user.EnumWindows(each, 0)
    free = w.RECT()
    user.SystemParametersInfoW(0x30, 0, c.byref(free), 0)
    return {
        "front": about(user.GetForegroundWindow()),
        "screen": [user.GetSystemMetrics(0), user.GetSystemMetrics(1)],
        "free": [free.left, free.top, free.right, free.bottom],  # what the taskbar leaves of it
        "windows": [x for x in windows if x["at"][2] > 1 and x["at"][3] > 1],
    }


def press(combination):
    keys = [KEYS.get(k) or ord(k.upper()) for k in combination.split("+")]
    for flags, order in ((0, keys), (KEYUP, reversed(keys))):
        for key in order:
            user.keybd_event(key, 0, flags, 0)
            time.sleep(0.02)


command, words = sys.argv[1], sys.argv[2:]
app = w.HWND(user.FindWindowW("Tauri Window", "PC Bang"))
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
elif command == "tell":
    # The library behind the app's window has another one, never seen, which listens for the end.
    to = w.HWND(user.FindWindowW("Tao Thread Event Target", None)) if words[0] == "off" else app
    user.PostMessageW(to, *MESSAGES[words[0]], 0)
elif command == "icon":
    user.PostMessageW(w.HWND(user.FindWindowW("tray_icon_app", None)), ICON, 0, CLICKS[words[0]])
elif command == "place":
    user.ShowWindow(app, 9)  # restore
    user.MoveWindow(app, *map(int, words), True)
elif command == "front":
    user.keybd_event(KEYS["alt"], 0, 0, 0)  # Windows lets a program do this only while this key is down
    user.SetForegroundWindow(w.HWND(user.FindWindowW(None, words[0])))
    user.keybd_event(KEYS["alt"], 0, KEYUP, 0)
if command not in ("look", "programs"):
    time.sleep(0.8)
print(json.dumps(programs() if command == "programs" else look()))

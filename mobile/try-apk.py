#!/usr/bin/env python3
"""Use the app as a person would, on a connected phone or emulator: open a vault, search, read a
note, go back, then do it again with no connection. Screenshots go in shots/.

    python3 try-apk.py lorewright.apk
"""
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

APP = "io.github.abostrom.lorewright"
# A public vault, and a search in it: what to type, the note to tap, words on that note's page.
VAULT, QUERY, NOTE, SAYS = "ABostrom/Renascitur", "lions rest", "Lion's Rest", "Description"


class ServicesDied(Exception):
    """Android closed the app because Google Play services, which web views get fonts from, stopped."""


def adb(*args, check=True):
    return subprocess.run(["adb", *args], check=check, capture_output=True, timeout=120).stdout


def screen():
    """Everything on screen: (words, kind of control, middle x, middle y)."""
    adb("shell", "uiautomator", "dump", "/sdcard/ui.xml", check=False)
    try:
        root = ET.fromstring(adb("exec-out", "cat", "/sdcard/ui.xml", check=False))
    except ET.ParseError:
        return []
    out = []
    for n in root.iter("node"):
        a, b, c, d = map(int, re.findall(r"-?\d+", n.get("bounds")))
        words = " ".join(filter(None, (n.get("text"), n.get("content-desc"), n.get("hint"))))
        out.append((words, n.get("class"), (a + c) // 2, (b + d) // 2))
    return out


def shot(name):
    os.makedirs("shots", exist_ok=True)
    with open(f"shots/{name}.png", "wb") as f:
        f.write(adb("exec-out", "screencap", "-p"))


def wait(what, match, seconds=60):
    end = time.time() + seconds
    while time.time() < end:
        now = screen()
        if clear_away(now):
            continue
        for item in now:
            if match(item):
                print("ok:", what, flush=True)
                return item
        time.sleep(1)
    ended = adb("shell", "dumpsys", "activity", "exit-info", APP, check=False).decode(errors="replace")
    # The newest end of the app itself, not of the web view's helper processes.
    newest = next((e for e in ended.split("ApplicationExitInfo #") if f"process={APP} " in e), "")
    gone = not adb("shell", "pidof", APP, check=False).strip()
    if gone and "(DEPENDENCY DIED)" in newest and "com.google.android.gms" in newest:
        raise ServicesDied
    shot("failed")
    print("on screen:", [w for w, *_ in screen() if w])
    print("how it ended:", ended)
    print("crashes:", adb("logcat", "-d", "-b", "crash").decode(errors="replace"))
    log = adb("logcat", "-d").decode(errors="replace").splitlines()
    print(*[line for line in log if APP in line][-60:], *log[-200:], sep="\n")
    sys.exit(f"FAILED: never saw {what}")


def clear_away(now):
    """A slow emulator's own apps sometimes stop responding, and Android's box about it covers ours:
    tap Wait. When it is Lorewright that isn't responding, that is a failure."""
    stuck = [w for w, *_ in now if "isn't responding" in w.replace("\u2019", "'")]
    if not stuck:
        return False
    if any("Lorewright" in w for w in stuck):
        shot("failed")
        sys.exit(f"FAILED: {stuck[0]}")
    print("past:", stuck[0], flush=True)
    for item in now:
        if item[0].strip() == "Wait":
            tap(item)
    time.sleep(1)
    return True


def words(text):
    return lambda item: item[0].strip() == text


def field(item):
    return item[1].endswith("EditText")


def tap(item):
    adb("shell", "input", "tap", str(item[2]), str(item[3]))


def type_in(text):
    adb("shell", "input", "text", text.replace(" ", "%s"))


def search_and_read(tag):
    tap(wait("the search box", field))
    time.sleep(1)
    type_in(QUERY)
    found = wait(f"{NOTE} in the results", lambda i: i[0].startswith(NOTE) and not field(i))
    shot(f"{tag}-search")
    adb("shell", "input", "keyevent", "KEYCODE_ENTER")  # puts the keyboard away
    time.sleep(1)
    tap(found)
    wait("the note's text", words(SAYS))
    time.sleep(3)  # its picture
    shot(f"{tag}-note")


adb("wait-for-device")
adb("install", "-r", sys.argv[1])
adb("shell", "cmd", "uimode", "night", "no")  # the phone in light mode; the app stays dark
start = ("shell", "am", "start", "-W", "-n", f"{APP}/.MainActivity")


def try_it():
    adb(*start)
    tap(wait("the first screen", field, 120))
    time.sleep(1)
    type_in(VAULT)
    shot("1-first-screen")
    adb("shell", "input", "keyevent", "KEYCODE_ENTER")
    wait("the vault open", words("Everything"), 180)
    shot("2-home")
    search_and_read("3")
    adb("shell", "input", "keyevent", "KEYCODE_BACK")
    wait("Back returning to the search", lambda i: field(i) and QUERY in i[0])
    adb("shell", "input", "keyevent", "KEYCODE_BACK")
    wait("Back returning to the first screen", words("Everything"))
    adb("shell", "input", "keyevent", "KEYCODE_BACK")
    wait("Back leaving the app", words("Phone Phone"))  # on the phone's home screen

    adb("shell", "cmd", "connectivity", "airplane-mode", "enable")
    adb("shell", "am", "force-stop", APP)
    time.sleep(3)  # Android is still closing its window: one opened too soon is closed with it
    print(adb(*start).decode(errors="replace"), flush=True)
    wait("the vault open with no connection", words("Everything"))
    search_and_read("4-offline")


for attempt in range(3):
    try:
        try_it()
        break
    except ServicesDied:
        print("past: Google Play services stopped and took the app with it; starting over", flush=True)
        adb("shell", "cmd", "connectivity", "airplane-mode", "disable")
        adb("shell", "pm", "clear", APP)
else:
    sys.exit("FAILED: Google Play services kept stopping")
print("All of it worked.")

#!/usr/bin/env python3
"""Use the app as a person would, on a connected phone or emulator: open a vault, search, read a
note, go back, then do it again with no connection. Screenshots go in shots/.

    python3 try-apk.py lorewright.apk
"""
import os
import re
import socket
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

APP = "io.github.abostrom.lorewright"
# A public vault (this repository, for its docs/ folder), and a search in it: what to type, the note to tap, words on that note's page.
VAULT, QUERY, NOTE, SAYS = "ABostrom/lorewright", "timeline", "Timeline", "What goes on it"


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
        if any("GitHub is asking for a pause" in w for w, *_ in now):
            shot("failed")
            sys.exit(f"FAILED: GitHub is limiting this machine's address, before {what}. Not the app: run the job again")
        for item in now:
            if match(item):
                print("ok:", what, flush=True)
                return item
        time.sleep(1)
    shot("failed")
    print("on screen:", [w for w, *_ in screen() if w])
    print("how it ended:", adb("shell", "dumpsys", "activity", "exit-info", APP, check=False).decode(errors="replace"))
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


def reaches(host, port=443):
    """Whether the phone gets an answer from there."""
    look = ["adb", "shell", f"nc -w 3 {host} {port} < /dev/null"]
    return subprocess.run(look, capture_output=True, timeout=120).returncode == 0


def addresses():
    """Where this machine and the phone each find GitHub, for the log."""
    here = sorted({a[4][0] for a in socket.getaddrinfo("api.github.com", 443, socket.AF_INET)})
    phone = adb("shell", "ping -c 1 -W 2 api.github.com 2>&1 | head -1", check=False).decode(errors="replace").strip()
    print(f"api.github.com is {', '.join(here)} here; the phone says: {phone}", flush=True)


def online():
    """A phone that has only just started may not have its connection yet, and now and then an
    emulator starts with one that leads nowhere: then switch it off and on."""
    for again in range(3):
        for _ in range(7):
            if reaches("api.github.com"):
                return print("ok: the phone's connection", flush=True)
            time.sleep(3)
        print("the phone has no way to GitHub: its connection off and on", flush=True)
        for state in ("enable", "disable"):
            adb("shell", "cmd", "connectivity", "airplane-mode", state)
            time.sleep(5)
    print("not sure the phone has a connection; carrying on", flush=True)


def who_reaches_what():
    """For the log, when GitHub couldn't be reached: is it this machine, the phone, or the app?"""
    for host in ("api.github.com", "raw.githubusercontent.com", "example.com", "1.1.1.1"):
        try:
            socket.create_connection((host, 443), 5).close()
            here = "yes"
        except OSError as e:
            here = f"no ({e})"
        print(f"{host}: this machine {here}, the phone {'yes' if reaches(host) else 'no'}")


def open_vault():
    """As the app asks of a person, try again when GitHub couldn't be reached."""
    unreached = lambda i: i[0].startswith("Can't reach GitHub")
    opened = words("Everything")
    for tries_left in (2, 1, 0):
        if not unreached(wait("an answer from GitHub", lambda i: opened(i) or unreached(i), 180)):
            return
        if tries_left:
            time.sleep(20)
            tap(wait("the button to try again", words("Open vault")))
            time.sleep(3)  # the last answer is still on screen
    log = adb("logcat", "-d", "-s", "RustStdoutStderr").decode(errors="replace").splitlines()
    print("Why:", *[line for line in log if "https://" in line], sep="\n")
    addresses()
    who_reaches_what()
    shot("failed")
    at_fault = "The phone does, so look at the app" if reaches("api.github.com") else "Nor can the phone: run the job again"
    sys.exit(f"FAILED: the app couldn't reach GitHub in three tries. {at_fault}")


def leaving():
    """Back on the first screen shows the phone's home screen, with the app still open behind it."""
    for _ in range(30):
        front = [w for w in adb("shell", "dumpsys", "window").decode(errors="replace").splitlines() if "mCurrentFocus" in w]
        if front and not any(APP in w or "null" in w for w in front):
            break
        time.sleep(1)
    else:
        sys.exit(f"FAILED: Back didn't leave the app: {front}")
    if not adb("shell", "pidof", APP, check=False).strip():
        sys.exit("FAILED: Back ended the app instead of leaving it open")
    print("ok: Back leaving the app", flush=True)


adb("wait-for-device")
adb("install", "-r", sys.argv[1])
adb("shell", "cmd", "uimode", "night", "no")  # the phone in light mode; the app stays dark
online()
start = ("shell", "am", "start", "-W", "-n", f"{APP}/.MainActivity")
adb(*start)
tap(wait("the first screen", field, 120))
time.sleep(1)
type_in(VAULT)
shot("1-first-screen")
adb("shell", "input", "keyevent", "KEYCODE_ENTER")
addresses()
open_vault()
shot("2-home")
search_and_read("3")
adb("shell", "input", "keyevent", "KEYCODE_BACK")
wait("Back returning to the search", lambda i: field(i) and QUERY in i[0])
adb("shell", "input", "keyevent", "KEYCODE_BACK")
wait("Back returning to the first screen", words("Everything"))
adb("shell", "input", "keyevent", "KEYCODE_BACK")
leaving()

adb("shell", "cmd", "connectivity", "airplane-mode", "enable")
adb("shell", "am", "force-stop", APP)
time.sleep(3)  # Android is still closing its window: one opened too soon is closed with it
print(adb(*start).decode(errors="replace"), flush=True)
wait("the vault open with no connection", words("Everything"))
search_and_read("4-offline")
print("All of it worked.")

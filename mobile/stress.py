"""TEMPORARY, not to be merged: how often Back closes the app, and a reopening fails. APKs as arguments."""
import importlib.util, re, subprocess, sys, time
src = open("try-apk.py").read().split('adb("wait-for-device")')[0]
exec(src)
start = ("shell", "am", "start", "-W", "-n", f"{APP}/.MainActivity")
front = lambda: f"{APP}/" in next((l for l in adb("shell", "dumpsys", "window").decode(errors="replace").splitlines() if "mCurrentFocus" in l), "")
adb("wait-for-device")
for apk in sys.argv[1:]:
    print("=====", apk, flush=True)
    adb("uninstall", APP, check=False)
    adb("install", apk)
    adb(*start)
    tap(wait("first screen", field, 120)); time.sleep(1); type_in(VAULT)
    adb("shell", "input", "keyevent", "KEYCODE_ENTER")
    wait("vault", words("Everything"), 180)
    box = wait("box", field)
    tap(box); time.sleep(1); type_in("lions")
    hit = wait("hit", lambda i: i[0].startswith(NOTE) and not field(i))
    closed, tries, end = [], 0, time.time() + 240
    while time.time() < end:
        adb("shell", "am", "force-stop", APP); time.sleep(2); adb(*start); time.sleep(2.5)
        for pause in (0.3, 1.0, 2.5):
            if not front():
                adb(*start); time.sleep(2)
            tap(box); time.sleep(0.8); type_in("lions"); time.sleep(1.2)
            adb("shell", "input", "keyevent", "KEYCODE_ENTER"); time.sleep(0.5)
            tap(hit); time.sleep(pause)
            adb("shell", "input", "keyevent", "KEYCODE_BACK"); time.sleep(1)
            tries += 1
            if not front():
                closed.append(pause)
                print("closed by Back after", pause, flush=True)
                break
            adb("shell", "input", "keyevent", "KEYCODE_BACK"); time.sleep(1)
    print(f"RESULT {apk}: Back closed the app {len(closed)} of {tries}", flush=True)
    for how in ("at once", "after 3 s"):
        lost = 0
        for i in range(12):
            adb("shell", "am", "force-stop", APP)
            if how != "at once":
                time.sleep(3)
            adb(*start); time.sleep(4)
            lost += not front()
        print(f"RESULT {apk}: reopening {how} failed {lost} of 12", flush=True)
    print(adb("logcat", "-d", "-b", "crash").decode(errors="replace")[-3000:], flush=True)
    print(adb("shell", "dumpsys", "activity", "exit-info", APP, check=False).decode(errors="replace")[:4000], flush=True)

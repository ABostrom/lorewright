"""TEMPORARY, not to be merged: how often Back closes the app on a fresh install. One APK as argument."""
import sys, time
src = open("try-apk.py").read().split('adb("wait-for-device")')[0]
exec(src)
start = ("shell", "am", "start", "-W", "-n", f"{APP}/.MainActivity")
front = lambda: f"{APP}/" in next((l for l in adb("shell", "dumpsys", "window").decode(errors="replace").splitlines() if "mCurrentFocus" in l), "")
adb("wait-for-device")
adb("install", sys.argv[1])
adb("shell", "cmd", "uimode", "night", "no")
closed = tries = 0
end = time.time() + 13 * 60
while time.time() < end and tries < 20:
    adb("shell", "pm", "clear", APP); time.sleep(2)
    adb(*start)
    tap(wait("the first screen", field, 120)); time.sleep(1); type_in(VAULT)
    adb("shell", "input", "keyevent", "KEYCODE_ENTER")
    wait("the vault open", words("Everything"), 180)
    search_and_read("stress")
    adb("shell", "input", "keyevent", "KEYCODE_BACK"); time.sleep(3)
    tries += 1
    if not front():
        closed += 1
        print("CLOSED on try", tries, flush=True)
        if closed == 1:
            print(adb("shell", "dumpsys", "activity", "exit-info", APP, check=False).decode(errors="replace")[:1500], flush=True)
print(f"RESULT {sys.argv[1]}: Back closed the app {closed} of {tries}", flush=True)

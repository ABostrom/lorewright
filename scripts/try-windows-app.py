"""Use the installed Windows app as a person would, on a desktop nobody else is using: real keys, a real
mouse, Windows' own file windows and Explorer. What is on screen is found by reading it, so nothing here
knows where a button is.

    python scripts/try-windows-app.py <part>... [--shots <folder>]

It takes over the mouse and the keyboard, and starts from no settings, so it is for a build machine
(.github/workflows/windows-app.yml). Needs Lorewright installed, Tesseract, and `pip install pyautogui
pywinauto pillow python-docx`.
"""

import argparse
import base64
import ctypes
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import traceback
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ctypes.windll.shcore.SetProcessDpiAwareness(2)

import pyautogui  # noqa: E402
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageGrab, ImageOps  # noqa: E402
from pywinauto import Desktop  # noqa: E402

pyautogui.FAILSAFE = False
pyautogui.PAUSE = 0.05
# Each reading keeps to one core: several run at once, and more would only get in each other's way.
os.environ["OMP_THREAD_LIMIT"] = "1"

INSTALLED = Path(os.environ["LOCALAPPDATA"]) / "Lorewright"
APP = INSTALLED / "current" / "Lorewright.exe"
CLI = INSTALLED / "current" / "lorewright-cli.exe"
SETTINGS = Path(os.environ["APPDATA"]) / "Lorewright"
LOG = SETTINGS / "lorewright.log"
DOCUMENTS = Path.home() / "Documents"
WORK = Path(tempfile.gettempdir()) / "lorewright-try"
SHOTS = Path("shots")


# ---- Seeing -------------------------------------------------------------------------------------

def grab():
    return ImageGrab.grab()


taken = 0


def shot(name):
    """Keep a picture of the screen, in the log too for whoever can read logs but not download files."""
    global taken
    taken += 1
    img = grab().convert("RGB")
    SHOTS.mkdir(parents=True, exist_ok=True)
    img.save(SHOTS / f"{taken:02}-{name}.png")
    small = io.BytesIO()
    img.save(small, "JPEG", quality=55)
    text = base64.b64encode(small.getvalue()).decode()
    print(f"picture-begin:{taken:02}-{name}")
    for i in range(0, len(text), 4000):
        print("picture:" + text[i : i + 4000])
    print("picture-end", flush=True)


def tesseract():
    found = shutil.which("tesseract")
    return found or r"C:\Program Files\Tesseract-OCR\tesseract.exe"


def on_orange(img):
    """Only the words on orange buttons, black on white, which are lost in a reading of the whole screen."""
    red, _, blue = img.split()
    orange = ImageChops.subtract(red, blue).point(lambda v: 255 if v > 100 else 0)
    button = orange.filter(ImageFilter.MaxFilter(9)).filter(ImageFilter.MinFilter(9))
    return Image.composite(red, Image.new("L", img.size, 255), button)


def on_dark(img, cut):
    grey = ImageOps.grayscale(img)
    if grey.resize((1, 1)).getpixel((0, 0)) < 128:
        grey = ImageOps.invert(grey)
    return grey.point(lambda v: 255 if v > cut else 0) if cut else grey


def words(grey, scale):
    grey = grey.resize((grey.width * scale, grey.height * scale), Image.LANCZOS)
    with tempfile.TemporaryDirectory() as d:
        file = Path(d) / "read.png"
        grey.save(file, compress_level=1)
        tsv = subprocess.run(
            [tesseract(), str(file), "-", "--psm", "11", "tsv"], capture_output=True, text=True, encoding="utf-8"
        ).stdout
    out = []
    for line in tsv.splitlines()[1:]:
        c = line.split("\t")
        if len(c) >= 12 and c[11].strip():
            x, y, w, h = (int(v) / scale for v in c[6:10])
            out.append((x, y, w, h, c[11].strip()))
    return out


def plain(t):
    return re.sub(r"[^\w']", "", t.lower())


def one_off(a, b):
    """The same, or one letter misread."""
    if a == b:
        return True
    if len(b) < 6 or abs(len(a) - len(b)) > 1:
        return False
    if len(a) == len(b):
        return sum(x != y for x, y in zip(a, b)) <= 1
    a, b = sorted((a, b), key=len)
    return any(b[:i] + b[i + 1 :] == a for i in range(len(b)))


def find(phrase, box=None, last=False):
    """The middle of `phrase` on screen, or None. `box` is left, top, right, bottom to look within."""
    img = grab().convert("RGB")
    dx = dy = 0
    if box:
        dx, dy = box[0], box[1]
        img = img.crop((box[0], box[1], min(box[2], img.width), min(box[3], img.height)))
    want = plain(phrase)
    # Several ways at once, as each misses something; the first that finds it is believed.
    ways = [(on_dark(img, 0), 2), (on_dark(img, 0), 3), (on_orange(img), 3), (on_dark(img, 150), 2)]
    with ThreadPoolExecutor() as pool:
        readings = list(pool.map(lambda way: words(*way), ways))
    for reading in readings:
        found = []
        all_ = [w for w in reading if plain(w[4])]
        for i, first in enumerate(all_):
            text = ""
            for w in all_[i:]:
                if abs(w[1] - first[1]) > max(first[3], 8):
                    break
                text += plain(w[4])
                if one_off(text, want):
                    found.append((int((first[0] + w[0] + w[2]) / 2) + dx, int(first[1] + first[3] / 2) + dy))
                    break
                if len(text) > len(want):
                    break
        if found:
            return found[-1 if last else 0]
    return None


class Missing(Exception):
    pass


def see(phrase, seconds=20, **where):
    end = time.time() + seconds
    while True:
        at = find(phrase, **where)
        if at:
            return at
        if time.time() > end:
            raise Missing(f'"{phrase}" never showed on screen')
        time.sleep(0.4)


def until(what, ok, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        got = ok()
        if got:
            return got
        time.sleep(0.3)
    raise Missing(what)


# ---- Doing --------------------------------------------------------------------------------------

def press(phrase, seconds=20, **where):
    at = see(phrase, seconds, **where)
    pyautogui.moveTo(*at, duration=0.1)
    pyautogui.click()
    time.sleep(0.7)
    return at


def keys(*combo):
    pyautogui.hotkey(*combo)
    time.sleep(0.4)


def write(text):
    pyautogui.write(text, interval=0.02)
    time.sleep(0.4)


def drag(a, b, steps=30, hold=0.0):
    pyautogui.moveTo(*a, duration=0.2)
    pyautogui.mouseDown()
    time.sleep(0.2)
    for i in range(1, steps + 1):
        pyautogui.moveTo(a[0] + (b[0] - a[0]) * i / steps, a[1] + (b[1] - a[1]) * i / steps)
        time.sleep(0.015)
    time.sleep(0.3 + hold)
    pyautogui.mouseUp()
    time.sleep(0.8)


def command(name):
    """Run one of the app's commands from its palette."""
    keys("ctrl", "shift", "p")
    write(name)
    time.sleep(0.4)
    pyautogui.press("enter")
    time.sleep(0.8)


def view(name):
    at = press("Views", box=(0, 0, 1920, 120))
    press(name, box=(max(at[0] - 60, 0), at[1] + 8, at[0] + 340, 1080))
    time.sleep(1.2)


def go_to(note):
    keys("ctrl", "k")
    write(note)
    pyautogui.press("enter")
    time.sleep(1)


def app_window():
    # GPUI's own, not Windows' file window, which is the app's too.
    for w in Desktop(backend="win32").windows(title_re=".*Lorewright.*", visible_only=True):
        if w.class_name() != "#32770" and exe_of(w.process_id()) == "Lorewright.exe":
            return w
    return None


def to_front(w):
    """Windows lets a program bring a window forward only just after some input, so give it some."""
    pyautogui.press("altleft")
    w.set_focus()
    time.sleep(0.5)


def exe_of(pid):
    import psutil

    try:
        return psutil.Process(pid).name()
    except psutil.Error:
        return None


def file_window(path, picture=None):
    """Answer Windows' own window for choosing a file or a folder, by typing the path as a person might."""
    def there():
        found = Desktop(backend="win32").windows(class_name="#32770", visible_only=True)
        return next((d for d in found if exe_of(d.process_id()) == "Lorewright.exe"), None)

    dialog = until("Windows' file window never opened", there)
    time.sleep(1.5)
    print("file window:", dialog.window_text())
    if picture:
        shot(picture)
    paste(str(path))  # it opens with its name box ready
    if picture:
        shot(picture + "-typed")
    pyautogui.press("enter")
    time.sleep(1)
    if there():
        # A folder typed there was only gone into.
        shot("file-window-still-open")
        next(b for b in there().children(class_name="Button") if b.control_id() == 1).click_input()
    until("Windows' file window never closed", lambda: not there())
    time.sleep(1)


def paste(text):
    """Put text in through the clipboard: `write` has only the letters on an American keyboard."""
    subprocess.run(["powershell", "-NoProfile", "-Command", "Set-Clipboard -Value $env:LW_TEXT"],
                   env={**os.environ, "LW_TEXT": text}, check=True)
    keys("ctrl", "v")


def cli(vault, *args):
    r = subprocess.run([str(CLI), "--root", str(vault), *args], capture_output=True, text=True, encoding="utf-8")
    print("$ lorewright", *args, "->", r.returncode, (r.stdout + r.stderr).strip()[:1500], flush=True)
    return r


# ---- The app ------------------------------------------------------------------------------------

def stop():
    subprocess.run(["taskkill", "/IM", "Lorewright.exe", "/F"], capture_output=True)
    time.sleep(1)


def start(*args, fresh=True, app=APP):
    """Open the app and wait for its first window. `fresh`: as on a computer that never had it."""
    stop()
    if fresh:
        shutil.rmtree(SETTINGS, ignore_errors=True)
    elif LOG.exists():
        LOG.unlink()
    subprocess.Popen([str(app), *map(str, args)])
    until("the app drew nothing", drawn, 60)
    w = until("the app has no window", app_window)
    w.maximize()
    time.sleep(3)
    return w


def drawn():
    return LOG.exists() and "first drawn after" in LOG.read_text("utf-8", "replace")


def show_log():
    if LOG.exists():
        text = LOG.read_text("utf-8", "replace")
        print("---- the app's log\n" + text[-6000:] + "\n----", flush=True)
        return [l for l in text.splitlines() if re.search(r"\b(ERROR|PANIC|panicked)\b", l)]
    print("the app has no log")
    return []


def example():
    """The example world, made by the app itself."""
    at = DOCUMENTS / "Lorewright Example"
    shutil.rmtree(at, ignore_errors=True)
    start()
    press("Try the example world")
    until("no example world", lambda: (at / "Index.md").is_file())
    time.sleep(2)
    return at


# ---- Parts --------------------------------------------------------------------------------------

def part_first():
    """First start, then the example world."""
    start()
    shot("first-start")
    vault = example()
    print("example at", vault)
    time.sleep(4)
    shot("example-world")
    go_to("Carrow Top")
    shot("a-note")
    view("Map")
    time.sleep(2)
    shot("map")
    view("Timeline")
    shot("timeline")
    w = app_window()
    w.restore()
    time.sleep(1)
    shot("window-restored")
    w.minimize()
    time.sleep(1)
    w.maximize()  # from small to large while it was away: it must fill the window again
    time.sleep(1.5)
    shot("window-back-and-maximised")
    right = grab().convert("L").getpixel((1910, 600))
    if right > 90:
        raise Missing("the app doesn't fill its window after coming back maximised")
    keys("ctrl", ",")
    time.sleep(1)
    shot("settings")
    press("Parchment Atlas")
    time.sleep(1)
    shot("settings-light-theme")


def part_new_vault():
    """New vault, through Windows' folder window."""
    home = WORK / "My worlds" / "The Fens é"
    shutil.rmtree(home.parent, ignore_errors=True)
    home.mkdir(parents=True)
    start()
    press("New vault")
    file_window(home, "new-vault-picker")
    time.sleep(2)
    shot("new-vault-set-up")
    press("Set up the vault")
    time.sleep(2)
    shot("new-vault-first-note")
    print(sorted(str(p.relative_to(home)) for p in home.rglob("*")))
    if not (home / ".types").is_dir():
        raise Missing("the new vault has no traits")


def part_pictures():
    """A screenshot pasted, a picture copied in Explorer and pasted, and one dragged from Explorer."""
    vault = example()
    time.sleep(3)
    go_to("Greyfen")
    press("Markdown", box=(300, 30, 1700, 160))
    note = vault / "Places" / "Greyfen.md"
    before = set((vault / "images").rglob("*"))

    def came(n):
        return lambda: len(set((vault / "images").rglob("*")) - before) >= n

    pyautogui.click(900, 600)
    keys("ctrl", "end")
    pyautogui.press("enter")
    # Windows 11's own way: Print Screen, then draw a box round what to keep.
    pyautogui.press("printscreen")
    time.sleep(3)
    drag((300, 130), (1100, 520))
    time.sleep(2)
    formats = subprocess.run(
        ["powershell", "-NoProfile", "-STA", "-Command",
         "Add-Type -A System.Windows.Forms; [Windows.Forms.Clipboard]::GetDataObject().GetFormats() -join ', '"],
        capture_output=True, text=True)
    print("clipboard:", formats.stdout.strip(), formats.stderr.strip()[:300])
    shot("snipped")
    to_front(app_window())
    keys("ctrl", "v")
    try:
        until("the pasted screenshot never reached the vault", came(1))
    finally:
        time.sleep(1.5)
        shot("pasted-screenshot")
    keys("ctrl", "s")
    until("the screenshot isn't named after its note", lambda: "Greyfen picture" in note.read_text("utf-8"), 6)

    shelf = WORK / "Pictures to drag"
    shutil.rmtree(shelf, ignore_errors=True)
    shelf.mkdir(parents=True)
    for name, colour in (("Old bridge.png", "teal"), ("Eel boat.jpg", "brown")):
        img = Image.new("RGB", (600, 400), colour)
        ImageDraw.Draw(img).ellipse((150, 80, 450, 320), fill="gold")
        img.save(shelf / name)
    explorer = open_folder(shelf)
    app = app_window()
    app.restore()
    app.move_window(700, 0, 1220, 1030)
    explorer.move_window(0, 0, 700, 700)
    time.sleep(1.5)

    # Copied there, pasted here.
    item(explorer, "Old bridge").click_input()
    keys("ctrl", "c")
    to_front(app)
    time.sleep(0.5)
    keys("ctrl", "v")
    try:
        until("the copied file never reached the vault", came(2))
    finally:
        time.sleep(1.5)
        shot("pasted-file")

    r = item(explorer, "Eel boat").rectangle()
    a = ((r.left + r.right) // 2, r.top + 12)
    b = (1250, 500)
    pyautogui.moveTo(*a)
    pyautogui.mouseDown()
    for i in range(1, 41):
        pyautogui.moveTo(a[0] + (b[0] - a[0]) * i / 40, a[1] + (b[1] - a[1]) * i / 40)
        time.sleep(0.02)
    time.sleep(0.7)
    shot("dragging-from-explorer")
    pyautogui.mouseUp()
    try:
        until("the dragged file never reached the vault", came(3))
    finally:
        time.sleep(1.5)
        shot("dropped-from-explorer")
    to_front(app)
    keys("ctrl", "s")
    time.sleep(1)
    print(note.read_text("utf-8"))
    press("Preview", box=(700, 30, 1920, 200))
    time.sleep(1.5)
    shot("pictures-in-the-preview")
    cli(vault, "check", "--summary")


def open_folder(folder):
    subprocess.Popen(["explorer.exe", str(folder)])
    w = until(
        "Explorer never opened",
        lambda: next((w for w in Desktop(backend="uia").windows(class_name="CabinetWClass")
                      if folder.name in w.window_text()), None), 40)
    time.sleep(2)
    return Desktop(backend="win32").window(handle=w.handle).wrapper_object()


def item(explorer, name):
    top = Desktop(backend="uia").window(handle=explorer.handle)
    to_front(explorer)
    return top.child_window(title_re=f"{re.escape(name)}.*", control_type="ListItem").wrapper_object()


def part_import():
    """The Import window, with a Word document and then a folder of notes from Windows' file window."""
    import docx

    vault = example()
    time.sleep(3)
    away = WORK / "To import"
    shutil.rmtree(away, ignore_errors=True)
    (away / "Harbours").mkdir(parents=True)
    (away / "Harbours" / "Saltmere.md").write_text("A quiet harbour, north of [[Greyfen]].\n", "utf-8")
    d = docx.Document()
    d.add_heading("The Lamp Road", 0)
    d.add_paragraph("A road of lamps along the wall.")
    d.save(away / "The Lamp Road.docx")

    command("Import from another")
    shot("import-window")
    press("Word")
    press("Choose a file")
    file_window(away / "The Lamp Road.docx", "import-file-picker")
    see("Lamp Road")
    shot("import-preview")
    press("Import 1 note")
    time.sleep(2.5)
    shot("imported-word")
    until("the Word document never came in", lambda: list(vault.rglob("The Lamp Road.md")))

    command("Import from another")
    press("Markdown files")
    press("Choose a folder", last=True)  # The line above the buttons starts the same way.
    file_window(away / "Harbours")
    see("Saltmere")
    shot("import-folder-preview")
    press("Import 1 note")
    until("the folder never came in", lambda: list(vault.rglob("Saltmere.md")))
    time.sleep(1.5)
    keys("ctrl", "alt", "z")
    until("Undo left the note there", lambda: not list(vault.rglob("Saltmere.md")))
    shot("import-undone")
    cli(vault, "check", "--summary")


def part_browse():
    """Install a plugin from the Plugins page's Browse tab, use it, and remove it."""
    vault = example()
    time.sleep(3)
    keys("ctrl", "shift", "x")
    time.sleep(2)
    shot("plugins-page")
    press("Browse", box=(250, 40, 1920, 300))
    time.sleep(4)
    shot("browse")
    press("Search by meaning", last=False, box=(250, 100, 1920, 1080))
    time.sleep(1)
    shot("browse-chosen")
    press("Install", last=True, box=(250, 100, 1920, 1080))
    time.sleep(1.5)
    shot("browse-asks")
    if find("Allow and install"):
        press("Allow and install")
    see("is installed", 180)
    time.sleep(2)
    shot("browse-installed")
    press("Turn on", box=(1200, 100, 1920, 700))
    time.sleep(3)
    view("Recall")
    time.sleep(4)
    shot("recall")
    write("who looks after the sea walls")
    pyautogui.press("enter")
    time.sleep(4)
    shot("recall-answers")
    keys("ctrl", "shift", "x")
    press("Remove", box=(1200, 100, 1920, 700))
    time.sleep(2)
    shot("browse-removed")
    cli(vault, "plugins")


def part_plugins():
    """The six plugins new on 23 December, one after another in the example world."""
    vault = example()
    stop()
    cli(vault, "plugins")
    for p in ("tasks", "tables", "diagrams", "system-map", "conversations", "whiteboard", "beliefs"):
        cli(vault, "plugins", "--on", p)
    cli(vault, "task", "add", "Draw the old pier", "--about", "Greyfen", "--priority", "high")
    cli(vault, "task", "add", "Colour the old pier", "--blocked-by", "Draw the old pier")
    cli(vault, "task", "add", "Name the ferryman", "--about", "Harrowmouth")
    cli(vault, "new", "system", "Tide engine")
    cli(vault, "new", "system", "Weather", "--set", "depends_on=Tide engine")
    cli(vault, "new", "system", "Sailing", "--set", "depends_on=Weather")
    cli(vault, "whiteboard", "new", "The next chapter")
    cli(vault, "whiteboard", "add", "The next chapter", "--note", "Tobias Quill")
    cli(vault, "whiteboard", "add", "The next chapter", "--text", "Who has the key?", "--colour", "yellow")
    cli(vault, "whiteboard", "join", "The next chapter", "Tobias Quill", "Who has the key?", "--label", "asks")
    (vault / "History" / "The Memorial Supper.md").write_text(SUPPER, "utf-8")
    (vault / "Places" / "Blocks.md").write_text(BLOCKS, "utf-8")
    cli(vault, "check")

    start(vault, fresh=False)
    failed = []

    def one(name, f):
        try:
            print("==", name, flush=True)
            f()
        except Exception as e:  # each is tried, whatever the others did
            traceback.print_exc()
            failed.append(f"{name}: {e}")
            shot(f"failed-{name}")

    def tasks():
        view("Tasks")
        shot("tasks")
        a = see("Name the ferryman")
        b = see("Doing", box=(a[0] + 60, 60, 1920, 400))
        drag(a, (b[0] + 40, b[1] + 90))
        let_go = time.time()
        until("the dragged card never reached Doing",
              lambda: "Doing" in next(vault.rglob("Name the ferryman.md")).read_text("utf-8"), 6)
        print(f"in the file {time.time() - let_go + 0.8:.1f} s after it was let go")
        shot("tasks-dragged")
        keys("ctrl", "z")
        until("Ctrl Z left it there",
              lambda: "Doing" not in next(vault.rglob("Name the ferryman.md")).read_text("utf-8"), 6)

    def tables():
        view("Table")
        press("Choose a type", box=(280, 90, 700, 125))
        press("character", box=(280, 90, 700, 700))
        shot("tables")
        # A field typed in the table reaches its note.
        born = see("174", box=(280, 90, 1600, 700))
        pyautogui.doubleClick(*born)
        time.sleep(0.6)
        keys("ctrl", "a")
        write("175")
        pyautogui.press("enter")
        time.sleep(1)
        shot("tables-typed")
        until("the new year never reached the note",
              lambda: "175" in (vault / "People" / "Bryn Marrin.md").read_text("utf-8"), 6)

    def systems():
        view("System map")
        shot("system-map")
        press("Weather", box=(300, 60, 1600, 1080))
        shot("system-map-chosen")

    def conversation():
        go_to("The Memorial Supper")
        view("Conversation")
        shot("conversation")
        press("Everyone", box=(280, 90, 1600, 120))
        press("Wren Marrin", box=(280, 110, 800, 500))
        time.sleep(0.8)
        shot("conversation-hear-as")
        press("Script", box=(280, 90, 1600, 120))
        shot("conversation-script")

    def whiteboard():
        view("Whiteboard")
        shot("whiteboard")
        pyautogui.doubleClick(900, 850)
        time.sleep(0.8)
        write("The tide turns at noon")
        shot("whiteboard-typed")
        pyautogui.click(1000, 200)
        time.sleep(1.5)
        board = next(vault.rglob("*.canvas"))
        until("the new card never reached the file", lambda: "tide turns at noon" in board.read_text("utf-8"), 6)
        a = see("Who has the key")
        drag(a, (a[0] + 120, a[1] + 160))
        shot("whiteboard-moved")
        pyautogui.scroll(-600)
        time.sleep(0.6)
        shot("whiteboard-zoomed")

    def blocks():
        go_to("Blocks")
        time.sleep(2)
        shot("blocks-1")
        pyautogui.moveTo(900, 700)
        for n in range(2, 6):
            pyautogui.scroll(-900)
            time.sleep(1)
            shot(f"blocks-{n}")

    one("tasks", tasks)
    one("tables", tables)
    one("system-map", systems)
    one("conversation", conversation)
    one("whiteboard", whiteboard)
    one("blocks", blocks)
    cli(vault, "check", "--summary")
    if failed:
        raise Missing("; ".join(failed))


def part_update():
    """2.0.0, as a newcomer has it now, finds the newest build and restarts into it."""
    vault = DOCUMENTS / "Old vault"
    shutil.rmtree(vault, ignore_errors=True)
    vault.mkdir(parents=True)
    cli(vault, "init")
    cli(vault, "new", "character", "Mira Vey")
    start(vault)
    shot("old-version")
    r = subprocess.run([str(CLI), "--version"], capture_output=True, text=True)
    print("version before:", r.stdout.strip())
    was = r.stdout
    at = press("Restart to update", 240)
    print("pressed at", at)

    def newer():
        try:
            v = subprocess.run([str(CLI), "--version"], capture_output=True, text=True).stdout
        except OSError:
            return None
        return v if v and v != was else None

    print("version after:", until("it never updated", newer, 180))
    until("the new version never opened", app_window, 60)
    time.sleep(6)
    app_window().maximize()
    to_front(app_window())
    time.sleep(2)
    shot("new-version")
    print(cli(vault, "check", "--summary").stdout)


def part_unzipped():
    """A copy from the zip never fetches an update; the same copy without the zip's mark does."""
    for mark in (False, True):
        copy = WORK / ("Unzipped" if mark else "Not unzipped")
        shutil.rmtree(copy, ignore_errors=True)
        shutil.copytree(INSTALLED, copy, ignore=lambda at, _: ["packages"] if Path(at) == INSTALLED else [])
        about = copy / "current" / "sq.version"
        old, n = re.subn(r"<version>.*?</version>", "<version>2.0.0</version>", about.read_text("utf-8"))
        assert n == 1, "sq.version has no version"
        about.write_text(old, "utf-8")
        if mark:
            (copy / ".portable").touch()
        start(app=copy / "current" / "Lorewright.exe")

        def fetched():
            return list((copy / "packages").glob("*"))

        if not mark:
            until("a copy without the mark fetched nothing, so this shows nothing", fetched, 60)
            continue
        time.sleep(25)
        shot("unzipped")
        if fetched():
            raise Missing(f"a copy from the zip fetched {fetched()}")
        stop()
        start(app=copy / "current" / "Lorewright.exe")  # it must open again too


SUPPER = """---
components: [conversation]
present: ["[[Tobias Quill]]", "[[Linnet Quill]]", "[[Wren Marrin]]"]
listening: [The travellers]
location: "[[Carrow Top]]"
publish: false
---
# The Memorial Supper

## The toast

**[[Tobias Quill]]:** To those the rotten oak took from us.

- [[#Press him about the books|Press him]]
- [[#Let it pass]]

## Press him about the books

**Tobias** (quietly to Linnet, overheard by the travellers): Have those books out by morning.
tells:: Tobias wants the gate books gone

- [[#After he has gone]]

## Let it pass

**Tobias:** Then we drink to him as well.

- [[#After he has gone]]

## After he has gone

leaves:: Tobias

**Linnet:** Nobody let that gate rot. Somebody opened it.
"""

BLOCKS = """---
components: [settlement]
---
# Blocks

```mermaid
flowchart LR
  A[Rain on the downs] --> B{Sluice shut?}
  B -->|yes| C[Dry fields]
  B -->|no| D[Flood]
```

```mermaid
sequenceDiagram
  Wren->>Tobias: Who has the key?
  Tobias-->>Wren: Nobody now
```

```table
title: People
from: character
```

```board
title: To do
```

```system-map
```

```conversation
note: The Memorial Supper
```

```whiteboard
board: The next chapter
```
"""


def main():
    global SHOTS
    parts = {n[5:].replace("_", "-"): f for n, f in globals().items() if n.startswith("part_")}
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("part", nargs="+", choices=sorted(parts))
    ap.add_argument("--shots", type=Path, default=SHOTS)
    a = ap.parse_args()
    SHOTS = a.shots
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    print("screen:", pyautogui.size())
    bad = []
    for name in a.part:
        print(f"======== {name}: {parts[name].__doc__}", flush=True)
        try:
            parts[name]()
        except Exception as e:
            traceback.print_exc()
            shot(f"failed-{name}")
            bad.append(f"{name}: {e}")
        errors = show_log()
        if errors:
            bad.append(f"{name}: the app logged {errors[:3]}")
        stop()
    for b in bad:
        print("FAILED", b)
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()

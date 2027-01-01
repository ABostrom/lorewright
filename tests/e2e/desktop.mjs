// End-to-end tests of the desktop app, run headless: a virtual X display (Xvfb), the app on a fresh
// copy of the test vault, keys and clicks from xdotool, and buttons found by their words on screen
// (tesseract), so the tests don't hard-code where things are.
// Run: node tests/e2e/desktop.mjs [--update]  (after cargo build -p lorewright-app -p lorewright).
// Needs: Xvfb, xdotool, ImageMagick, tesseract-ocr, and on a machine with no GPU mesa's lavapipe.
import { spawn, execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, existsSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { repo, out, cli, freshVault, sh, test, assert, shot, finish } from "./lib.mjs";

const app = process.env.LOREWRIGHT_APP || join(repo, "target", "debug", "lorewright-app");
const W = 1600, H = 1000;
const display = `:${90 + (process.pid % 9)}`;
const vault = freshVault("desktop-vault");
// Experimental plugins under test: the claim tools (right-click test), note history, and the gallery
// of widgets.
execFileSync(cli, ["--root", vault, "plugins", "--on", "claim-tools"], { stdio: "ignore" });
execFileSync(cli, ["--root", vault, "plugins", "--on", "history"], { stdio: "ignore" });
execFileSync(cli, ["--root", vault, "plugins", "--on", "widget-gallery"], { stdio: "ignore" });
// A fresh home each run: the app restores the last session's tabs and layout from it.
const home = join(out, "desktop-home");
rmSync(home, { recursive: true, force: true });
mkdirSync(join(home, ".config", "Lorewright"), { recursive: true });
// A second vault, opened on this computer before.
const second = join(out, "Team wiki");
rmSync(second, { recursive: true, force: true });
mkdirSync(join(second, "docs"), { recursive: true });
writeFileSync(join(second, "docs", "How we work.md"), "# How we work\n\nBy candlelight, mostly.\n");
writeFileSync(join(home, ".config", "Lorewright", "config.toml"), `vaults = ["${second}"]\n`);

const xvfb = spawn("Xvfb", [display, "-screen", "0", `${W}x${H}x24`, "-nolisten", "tcp"], { stdio: "ignore" });
const env = { ...process.env, DISPLAY: display, HOME: home, XDG_CONFIG_HOME: join(home, ".config"),
  XDG_DATA_HOME: join(home, ".local/share"), LOREWRIGHT_BROWSER: process.env.LOREWRIGHT_BROWSER || "" };
const lavapipe = "/usr/share/vulkan/icd.d/lvp_icd.json";
if (!env.VK_ICD_FILENAMES && existsSync(lavapipe)) env.VK_ICD_FILENAMES = lavapipe;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
await sleep(500);

const x = (...args) => execFileSync("xdotool", args, { env, stdio: ["ignore", "pipe", "pipe"], encoding: "utf8" });
const key = (...keys) => x("key", "--clearmodifiers", ...keys);
const type = (text) => x("type", "--delay", "15", text);
const click = (px, py) => { x("mousemove", String(px), String(py)); x("click", "1"); };
let n = 0;
function grab(name) {
  const p = join(out, `${name || "screen-" + n++}.png`);
  execFileSync("import", ["-window", "root", p], { env });
  return p;
}

/// Where a word or phrase is on screen, by reading it: the centre of the first match, or null.
function find(phrase, { from = grab(), below = 0, right = 0, before = Infinity } = {}) {
  // Light text on a dark theme reads best inverted, grey and doubled; white words on the accent
  // colour (a pressed or primary button) need the contrast pushed as well.
  const tries = [[2, []], [2, ["-level", "0%,60%"]], [3, ["-threshold", "35%"]], [3, []]];
  for (const [scale, extra] of tries) {
    const at = findIn(read(from, scale, extra), phrase, below, right, before);
    if (at) return at;
  }
  return null;
}

function read(from, scale, extra) {
  const big = join(out, "ocr.png");
  execFileSync("convert", [from, "-colorspace", "Gray", "-negate", "-resize", `${scale * 100}%`, ...extra, big]);
  const tsv = execFileSync("tesseract", [big, "-", "--psm", "11", "tsv"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  return tsv.split("\n").slice(1).map((l) => l.split("\t")).filter((c) => c.length >= 12 && c[11].trim())
    .map((c) => ({ x: +c[6] / scale, y: +c[7] / scale, w: +c[8] / scale, h: +c[9] / scale, t: c[11].trim() }));
}

/// The same word, allowing one misread letter in a longer word (OCR reads "Millford" as "Milford").
function close(a, b) {
  if (a === b) return true;
  if (b.length < 6 || Math.abs(a.length - b.length) > 1) return false;
  const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++)
    for (let j = 1; j <= b.length; j++)
      d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
  return d[a.length][b.length] <= 1;
}

function findIn(words, phrase, below, right, before) {
  // Compare with the spaces taken out: OCR sometimes runs two words together ("Editmap").
  const norm = (t) => t.toLowerCase().replace(/[^\w']/g, "");
  const want = norm(phrase);
  words = words.filter((w) => norm(w.t));
  for (let i = 0; i < words.length; i++) {
    const first = words[i];
    if (first.y < below || first.x < right || first.x >= before) continue;
    let text = "";
    for (let j = i; j < words.length && text.length < want.length; j++) {
      // Only words on the same line belong to one phrase.
      if (Math.abs(words[j].y - first.y) > first.h) break;
      text += norm(words[j].t);
      if (text.length >= want.length - 1 && close(text, want)) {
        const last = words[j];
        return { x: Math.round((first.x + last.x + last.w) / 2), y: Math.round(first.y + first.h / 2), left: Math.round(first.x) };
      }
    }
  }
  return null;
}

async function waitFor(phrase, ms = 15000, opts = {}) {
  const end = Date.now() + ms;
  while (Date.now() < end) {
    const at = find(phrase, opts);
    if (at) return at;
    await sleep(400);
  }
  const seen = grab(`missing-${phrase.replace(/\W+/g, "-")}`);
  const words = read(seen, 2, []).map((w) => w.t).join(" ");
  throw new Error(`"${phrase}" never showed on screen (${seen}), which reads: ${words}`);
}
async function clickText(phrase, opts) {
  const at = await waitFor(phrase, 15000, opts);
  click(at.x, at.y);
  await sleep(500);
}

/// Open a plugin's view from the top bar's Views menu.
async function openView(name) {
  const views = await waitFor("Views");
  click(views.x, views.y);
  await sleep(500);
  // From the menu's own left edge on: the Outliner beside it has a History folder too.
  await clickText(name, { below: views.y + 10, right: views.left - 30, before: views.x + 300 });
}

const appProc = spawn(app, [vault], { env, stdio: ["ignore", "ignore", "pipe"] });
let appLog = "";
appProc.stderr.on("data", (d) => (appLog += d));

await test("opens the vault", async () => {
  await waitFor("Outliner", 60000);
  await sleep(1000);
  // Make the window fill the screen, so screenshots are the same size every run.
  await sleep(800);
  shot(grab("desktop-open"), "desktop-open");
});

await test("search inside notes opens one from a misspelt description (Ctrl Shift F)", async () => {
  key("ctrl+shift+f");
  await sleep(400);
  type("three mils on a frod");
  await sleep(1500);
  shot(grab("desktop-search"), "desktop-search");
  key("Return");
  await waitFor("downriver of Greyvale");
});

await test("opens a note with Go to note (Ctrl K)", async () => {
  key("ctrl+k");
  await sleep(400);
  type("Greyvale");
  await sleep(300);
  key("Return");
  await waitFor("market town");
  await sleep(500);
  shot(grab("desktop-note"), "desktop-note");
});

await test("edits a note and saves it to disk (Ctrl S)", async () => {
  const file = join(vault, "docs", "Geography", "Greyvale.md");
  // Markdown view, so typing goes into the text.
  await clickText("Markdown");
  const at = await waitFor("market town");
  click(at.x, at.y);
  key("End");
  type(" Its bridge is new.");
  key("ctrl+s");
  const end = Date.now() + 5000;
  while (Date.now() < end && !readFileSync(file, "utf8").includes("Its bridge is new.")) await sleep(200);
  assert(readFileSync(file, "utf8").includes("Its bridge is new."), "the edit never reached the file");
});

await test("types into the formatted note in Live mode", async () => {
  const file = join(vault, "docs", "Geography", "Greyvale.md");
  await clickText("Live", { right: 340, before: 1180 });
  const at = await waitFor("market town", 15000, { right: 340 });
  click(at.x, at.y);
  await sleep(400);
  key("End");
  type(" Its walls are old.");
  key("ctrl+s");
  const end = Date.now() + 5000;
  while (Date.now() < end && !readFileSync(file, "utf8").includes("Its walls are old.")) await sleep(200);
  grab("desktop-live");
  assert(readFileSync(file, "utf8").includes("bridge is new. Its walls are old."), readFileSync(file, "utf8"));
  // Leaving Live is remembered too, so the notes opened after this one start in the preview.
  await clickText("Markdown", { right: 340 });
});

await test("checks in the background when files change outside the app", async () => {
  const file = join(vault, "docs", "Geography", "Greyvale.md");
  const text = readFileSync(file, "utf8");
  await waitFor("No problems");
  // As another program would: a link to a note that isn't there, then mended again.
  writeFileSync(file, `${text}\nSee [[Nowhere at all]].\n`);
  await waitFor("1 problem", 10000);
  writeFileSync(file, text);
  await waitFor("No problems", 10000);
});

await test("shows the timeline", async () => {
  await openView("Timeline");
  await waitFor("Long Frost");
  await sleep(600);
  shot(grab("desktop-timeline"), "desktop-timeline");
});

await test("shows the map", async () => {
  await openView("Map");
  await sleep(1500);
  shot(grab("desktop-map"), "desktop-map");
});

/// Drag Millford down and right on the map that is showing, and save.
async function moveMillford(picture) {
  const data = join(vault, "maps", "world.json");
  const before = JSON.parse(readFileSync(data, "utf8")).features.Millford.at;
  await clickText("Fit");
  const edit = await waitFor("Edit map");
  click(edit.x, edit.y);
  await sleep(1300);
  // A place's name moves with it: drag the name.
  // On the map, not the Outliner's or Details' entries of the same name (dragging the Outliner's
  // would move the file).
  const outliner = await waitFor("Outliner");
  const details = await waitFor("Details");
  const label = await waitFor("Millford", 15000, { below: 120, right: outliner.x + 250, before: details.x - 30 });
  const px = label.x, py = label.y;
  x("mousemove", String(px), String(py));
  x("mousedown", "1");
  for (let i = 1; i <= 8; i++) { x("mousemove", String(px + i * 8), String(py + i * 4)); await sleep(30); }
  x("mouseup", "1");
  await sleep(600);
  grab(picture);
  // The map's own, not the Content Browser's "Save view" further right.
  await clickText("Save", { before: outliner.x + 500 });
  const end = Date.now() + 6000;
  let after = before;
  while (Date.now() < end) {
    after = JSON.parse(readFileSync(data, "utf8")).features.Millford.at;
    if (after[0] !== before[0]) break;
    await sleep(300);
  }
  assert(after[0] > before[0] && after[1] > before[1], `Millford did not move right and down (${before} -> ${after})`);
  // The same button, which now says "Editing" on the accent colour: not every machine reads that.
  click(edit.left + 10, edit.y);
  await waitFor("Edit map");
}

await test("moves a place on the map and saves it", () => moveMillford("desktop-map-moved"));

await test("generates two villagers and locks them in", async () => {
  const before = readdirSync(join(vault, "docs", "Societies")).length;
  await openView("Generate");
  await clickText("household");
  // The button, not the words "lock it in" in the panel's first line.
  const top = (await waitFor("household")).y + 10;
  await waitFor("Create notes", 15000, { below: top });
  // No screenshot here: each run draws new names.
  await clickText("Create notes", { below: top });
  const end = Date.now() + 8000;
  let after = before;
  while (Date.now() < end && after === before) { await sleep(300); after = readdirSync(join(vault, "docs", "Societies")).length; }
  assert(after > before, `no new notes written (Societies: ${before} -> ${after})`);
  const check = sh(cli, ["--root", vault, "check", "--summary"]);
  assert(/ 0 findings/.test(check), `the vault has problems after locking in:\n${check}`);
});

// Last but one: it leaves the Content Browser open, which would cover what the others look for.
await test("the Content Browser selects on a click and opens on a double-click", async () => {
  const tab = await waitFor("Content Browser");
  click(tab.x, tab.y);
  await sleep(800);
  // The panel opens upwards: find its tab again.
  const top = await waitFor("Content Browser");
  // The table shows names in the panel's little height; narrow it to one note.
  const table = await waitFor("Table", 15000, { below: top.y, right: 340 });
  click(table.x, table.y);
  await sleep(400);
  const box = await waitFor("Search names", 15000, { below: top.y, right: 340 });
  click(box.x, box.y);
  type("Millf");
  await sleep(600);
  // Below the search box, so it's the result and not the box's text or the Outliner's row.
  const at = await waitFor("Millford", 15000, { below: box.y + 15, right: 340, before: 1220 });
  click(at.x, at.y);
  await sleep(800);
  // One click only selects: the note open in the editor (and so in Details) is still Greyvale.
  assert(!find("Geography/Millford.md", { right: 1230 }), "a single click opened the note");
  x("mousemove", String(at.x), String(at.y));
  x("click", "--repeat", "2", "--delay", "80", "1");
  await waitFor("Geography/Millford.md", 15000, { right: 1230 });
  grab("desktop-browser");
});

await test("the Content Browser picks several notes and sets a field on them from its menu", async () => {
  const box = await waitFor("Millf", 15000, { right: 340, before: 1220 });
  click(box.x, box.y);
  key("ctrl+a");
  type("Grey");
  await sleep(800);
  const a = await waitFor("Greyvale", 15000, { below: box.y + 15, right: 340, before: 1220 });
  click(a.x, a.y);
  await sleep(300);
  // Left of the Details column, which also says "Greywater".
  const b = await waitFor("Greywater", 15000, { below: box.y + 15, right: 340, before: 970 });
  x("mousemove", String(b.x), String(b.y));
  x("keydown", "Control_L");
  x("click", "1");
  x("keyup", "Control_L");
  await waitFor("2 notes selected", 15000, { right: 970 });
  // Ctrl A picks every result: Greyvale, Greywater and The Founding of Greyvale.
  key("ctrl+a");
  await waitFor("3 notes selected", 15000, { right: 970 });
  // The menu acts on all three, whichever of them is right-clicked.
  x("click", "3");
  await clickText("Set a field on 3");
  type("status: canon");
  key("Return");
  const files = ["Geography/Greyvale", "Geography/Greywater", "History/The Founding of Greyvale"].map((n) => join(vault, "docs", `${n}.md`));
  const end = Date.now() + 5000;
  while (Date.now() < end && !files.every((f) => readFileSync(f, "utf8").includes("status: canon"))) await sleep(200);
  for (const f of files) assert(readFileSync(f, "utf8").includes("status: canon"), `${f} wasn't changed`);
  grab("desktop-browser-menu");
});

await test("shows a note's saved versions and puts one back", async () => {
  // Make the vault a git repository with one commit, then change Greyvale after it.
  for (const args of [["init", "-q", "-b", "main"], ["config", "user.name", "e2e"],
    ["config", "user.email", "e2e@example.com"], ["add", "-A"], ["commit", "-qm", "First draft"]]) {
    execFileSync("git", ["-C", vault, ...args], { stdio: "ignore" });
  }
  const file = join(vault, "docs", "Geography", "Greyvale.md");
  writeFileSync(file, readFileSync(file, "utf8") + "\nA ferry runs at dusk.\n");
  await sleep(1500);
  // Open Greyvale from the Outliner, so the panel reads the vault's new history.
  const outliner = await waitFor("Outliner");
  await clickText("Greyvale", { before: outliner.x + 250 });
  await sleep(800);
  await openView("History");
  await clickText("This note");
  await clickText("First draft");
  await waitFor("Restore");
  await sleep(500);
  await clickText("Restore");
  const end = Date.now() + 5000;
  while (Date.now() < end && readFileSync(file, "utf8").includes("ferry")) await sleep(200);
  assert(!readFileSync(file, "utf8").includes("ferry"), "the old version was never put back");
});

await test("right-click on selected words makes them a claim", async () => {
  const file = join(vault, "docs", "Geography", "Greyvale.md");
  key("Escape");
  // Open it from the Outliner, then bring its tab to the front (another view may be on top).
  await clickText("Greyvale", { before: 330 });
  await sleep(500);
  await clickText("Greyvale", { right: 340, before: 1180, below: 55 });
  await clickText("Markdown", { right: 340 });
  const at = await waitFor("market town", 15000, { right: 340 });
  // Select the line with the keyboard; the right-click menu offers the knowledge plugin's
  // actions first.
  click(at.left + 10, at.y);
  key("Home");
  key("shift+End");
  await sleep(300);
  x("click", "3");
  await clickText("Mark as false claim");
  const end = Date.now() + 5000;
  while (Date.now() < end && !readFileSync(file, "utf8").includes("> [!claim] A market town")) await sleep(200);
  const text = readFileSync(file, "utf8");
  assert(text.includes("> [!claim] A market town") && text.includes("> truth:: false"), text);
  grab("desktop-claim-from-selection");
});

await test("shortcuts still work after a view covers the note being typed in", async () => {
  // The keyboard is in the note's text, then the Calendar takes the note's place on screen.
  await clickText("Greyvale", { before: 330 });
  await sleep(500);
  await clickText("Greyvale", { right: 340, before: 1180, below: 55 });
  await clickText("Markdown", { right: 340 });
  const at = await waitFor("market town", 15000, { right: 340 });
  click(at.x, at.y);
  await openView("Calendar");
  await sleep(500);
  key("ctrl+k");
  await sleep(400);
  type("Millford");
  await sleep(300);
  key("Return");
  await waitFor("Three mills", 15000, { right: 340 });
});

await test("a plugin's panel goes when it is switched off and comes back in its place", async () => {
  // The tabs along the top of the middle, so the Plugins page's own words don't count.
  const inTabs = (phrase) => {
    const strip = join(out, "tab-strip.png");
    execFileSync("convert", [grab(), "-crop", `${W}x50+0+30`, "+repage", strip]);
    return find(phrase, { from: strip });
  };
  const until = async (what, ok, ms = 15000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const got = ok();
      if (got) return got;
      await sleep(400);
    }
    throw new Error(what);
  };
  // The Family panel, with the Plugins page's tab after it.
  await openView("Family");
  const before = await until("no Family tab", () => inTabs("Family"));
  // The ☰ menu, at the left end of the top bar.
  const outliner = await waitFor("Filter notes");
  const views = await waitFor("Views");
  click(outliner.left + 3, views.y);
  await sleep(500);
  await clickText("Plugins", { below: views.y + 10, before: 340 });
  // Its card by name, then the button in the side that switches it.
  await clickText("Search plugins", { below: views.y + 10 });
  type("Lineage");
  await waitFor("built in");
  const flip = (to) => clickText(to, { below: views.y + 30, right: 340 });
  await flip("Turn off");
  await until("the Family tab stayed after its plugin went off", () => !inTabs("Family") && inTabs("Plugins"));
  assert(/lineage = false/.test(readFileSync(join(vault, ".lorewright", "plugins.toml"), "utf8")), "the switch wasn't saved");
  grab("desktop-family-off");
  await flip("Turn on");
  const after = await until("the Family tab never came back", () => inTabs("Family"));
  assert(Math.abs(after.x - before.x) <= 3, `the Family tab moved (${before.x} -> ${after.x})`);
  // It's a working panel, not just a tab.
  click(after.x, after.y + 30);
  await waitFor("Succession");
  grab("desktop-family-on");
});

await test("the widget gallery draws every widget", async () => {
  await openView("Widget gallery");
  await clickText("Controls", { right: 340, below: 80 });
  await waitFor("Heard", 15000, { right: 340 });
  await sleep(500);
  // The panel alone: the Outliner has the villagers' names, which are new each run.
  const panel = grab("desktop-gallery");
  execFileSync("convert", [panel, "-crop", "890x570+340+85", "+repage", panel]);
  shot(panel, "desktop-gallery");
});

await test("notes from another program are shown, brought in and taken back", async () => {
  const old = join(out, "import-me");
  rmSync(old, { recursive: true, force: true });
  mkdirSync(join(old, "Harbours"), { recursive: true });
  writeFileSync(join(old, "Harbours", "Saltmere.md"), "A quiet harbour.\n");
  const made = join(vault, "docs", "Harbours", "Saltmere.md");
  key("ctrl+shift+p");
  await sleep(400);
  type("Import from another");
  await sleep(300);
  key("Return");
  await clickText("Markdown files");
  await clickText("exported");
  type(old);
  key("Return");
  await waitFor("Saltmere");
  grab("desktop-import");
  assert(!existsSync(made), "it was written before Import was pressed");
  await clickText("Import 1 note");
  await sleep(1500);
  assert(readFileSync(made, "utf8").includes("A quiet harbour."), "the note never came in");
  key("ctrl+alt+z");
  await sleep(1500);
  assert(!existsSync(made), "undo left the note there");
});

await test("the History and Publish panels read git through the app", async () => {
  const file = join(vault, "docs", "Geography", "Greyvale.md");
  writeFileSync(file, readFileSync(file, "utf8") + "\nThe ferry sank.\n");
  await sleep(1500);
  await clickText("Greyvale", { before: 330 });
  await openView("History");
  // In the panel at the right: the view in the middle has words of its own.
  await clickText("First draft", { right: 1220 });
  await waitFor("Restore", 15000, { right: 1220 });
  await sleep(500);
  grab("desktop-new-history");
  await clickText("Restore", { right: 1220 });
  const end = Date.now() + 5000;
  while (Date.now() < end && readFileSync(file, "utf8").includes("sank")) await sleep(200);
  assert(!readFileSync(file, "utf8").includes("sank"), "the old version was never put back");
  // The app looks at git by itself, and the button in the bottom bar opens the panel.
  await clickText("Publish", { right: 1180, below: 900 });
  await waitFor("ticked to publish", 15000, { right: 340 });
  grab("desktop-new-publish");
});

await test("swaps to another vault and back, each with its own tabs", async () => {
  const swapTo = async (name) => {
    const views = await waitFor("Views");
    // The open vault's name is just left of Views.
    click(views.left - 45, views.y);
    await sleep(600);
    grab("desktop-vaults");
    await clickText(name, { below: views.y + 10, before: 500 });
  };
  const file = join(vault, "docs", "Geography", "Greyvale.md");
  key("ctrl+k");
  await sleep(400);
  type("Greyvale");
  await sleep(300);
  key("Return");
  await waitFor("market town");
  key("ctrl+t");
  await sleep(500);
  // Typed and not saved: swapping saves it.
  await clickText("Markdown", { right: 340 });
  const at = await waitFor("market town", 15000, { right: 340, before: 1220 });
  click(at.x, at.y);
  key("End");
  type(" It has a well.");
  await swapTo("Team wiki");
  await waitFor("candlelight");
  assert(readFileSync(file, "utf8").includes("It has a well."), "what was typed didn't reach its vault");
  assert(!find("Greyvale"), "a tab of the first vault is still there");
  await swapTo("desktop-vault");
  await waitFor("market town", 15000, { right: 340 });
  assert(!find("candlelight"), "the second vault's note is still there");
});

await test("the app logged no errors", async () => {
  const errs = appLog.split("\n").filter((l) => /\b(ERROR|panicked)\b/.test(l));
  assert(errs.length === 0, errs.slice(0, 5).join("\n"));
});

appProc.kill();
xvfb.kill();
finish("desktop");

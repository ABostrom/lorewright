// End-to-end tests of the web build: `lorewright site` on the test vault, served locally, driven
// by a headless Chromium. Run: node tests/e2e/web.mjs [--update]  (after cargo build -p lorewright
// and scripts/build-web.sh).
import { createServer } from "node:http";
import { readFileSync, existsSync, statSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, extname } from "node:path";
import { createRequire } from "node:module";
// Playwright from wherever node finds it (a global install, or `npm i playwright` here).
const { chromium } = createRequire(import.meta.url)("playwright");
import { cli, freshVault, out, sh, test, assert, shot, finish } from "./lib.mjs";

const vault = freshVault("web-vault");
const site = join(out, "web-site");
const pub = join(out, "web-public");
sh(cli, ["--root", vault, "site", "--out", site]);
sh(cli, ["--root", vault, "site", "--out", pub, "--public"]);

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json",
  ".wasm": "application/wasm", ".png": "image/png", ".jpg": "image/jpeg", ".woff2": "font/woff2", ".webmanifest": "application/manifest+json" };
function serve(dir) {
  const server = createServer((req, res) => {
    let p = join(dir, decodeURIComponent(new URL(req.url, "http://x").pathname));
    if (existsSync(p) && statSync(p).isDirectory()) p = join(p, "index.html");
    if (!existsSync(p)) { res.writeHead(404); res.end(); return; }
    res.writeHead(200, { "content-type": types[extname(p)] || "application/octet-stream" });
    res.end(readFileSync(p));
  });
  return new Promise((ok) => server.listen(0, "127.0.0.1", () => ok(server)));
}

const servers = [await serve(site), await serve(pub)];
const [base, pubBase] = servers.map((s) => `http://127.0.0.1:${s.address().port}/`);
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 1 });
const errors = [];
page.on("pageerror", (e) => errors.push(e.message));
const settle = () => page.waitForTimeout(400);

await test("opens a note from Go to note (Ctrl K)", async () => {
  await page.goto(base);
  await page.waitForSelector("#tree");
  await page.keyboard.press("Control+k");
  await page.keyboard.type("Greyv");
  await page.keyboard.press("Enter");
  await page.waitForFunction(() => location.hash === "#/n/Greyvale");
  await page.waitForSelector("#main :text('A market town')");
  await settle();
  await page.screenshot({ path: join(out, "web-note.png") });
  shot(join(out, "web-note.png"), "web-note");
});

await test("follows a wikilink", async () => {
  await page.click("#main a:text('The Reeves')");
  await page.waitForFunction(() => location.hash === "#/n/The%20Reeves");
  await page.waitForSelector("#main :text('elected keepers')");
});

await test("the content browser: a click selects and shows details, a double-click opens", async () => {
  await page.goto(base + "#/browse");
  await page.waitForSelector("#bres .tile");
  await page.click('#bres .tile:has-text("Millford")');
  await page.waitForSelector("#right h3:text('Millford')");
  assert((await page.evaluate(() => location.hash)).startsWith("#/browse"), "a single click left the browser");
  await page.dblclick('#bres .tile:has-text("Millford")');
  await page.waitForFunction(() => location.hash === "#/n/Millford");
  await page.goBack();
  await page.click("#bmode");
  await page.dblclick('#bres tr:has-text("Greyvale") td:nth-child(2)');
  await page.waitForFunction(() => location.hash === "#/n/Greyvale");
});

await test("the content browser picks several notes and its right-click menu acts on them", async () => {
  // Tiles: the test before left the table showing, and the browser remembers it.
  await page.evaluate(() => localStorage.setItem("lw.tiles", "1"));
  await page.goto(base + "#/browse");
  await page.reload();
  await page.waitForSelector("#bres .tile");
  await page.click('#bres .tile:has-text("Millford")');
  await page.click('#bres .tile:has-text("Greyvale")', { modifiers: ["Control"] });
  await page.waitForSelector("#right .picked:text('2 notes selected')");
  assert((await page.locator("#bres .tile.sel").count()) === 2, "two tiles should show as picked");
  await page.click('#bres .tile:has-text("Greyvale")', { button: "right" });
  await page.waitForSelector("#ctxmenu button:text('Show 2 on timeline')");
  await page.click("#ctxmenu button:text('Show 2 on timeline')");
  await page.waitForFunction(() => location.hash.startsWith("#/timeline?q="));
  const q = decodeURIComponent(await page.evaluate(() => location.hash.split("q=")[1]));
  assert(q.includes('name == "Millford"') && q.includes('name == "Greyvale"'), `timeline query was ${q}`);
  await page.goto(base + "#/browse");
  await page.waitForSelector("#bres .tile");
  await page.click("#bres .tile >> nth=0");
  await page.keyboard.press("Control+a");
  const all = await page.locator("#bres .tile").count();
  assert((await page.locator("#bres .tile.sel").count()) === all, "Ctrl A should pick every result");
  await page.keyboard.press("Escape");
  assert((await page.locator("#bres .tile.sel").count()) === 1, "Escape should leave one picked");
});

await test("shows the world map with its places", async () => {
  await page.goto(base + "#/map");
  await settle();
  await page.waitForSelector("#mapin img");
  const pins = await page.locator("#mapin .pin").count();
  assert(pins === 5, `expected 5 places on the map, found ${pins}`);
  await page.click("#zfit");
  await settle();
  await page.screenshot({ path: join(out, "web-map.png") });
  shot(join(out, "web-map.png"), "web-map");
});

await test("opens a note from its map pin", async () => {
  await page.click('#mapin .pin[title="Greyvale"]');
  await page.waitForFunction(() => location.hash.includes("Greyvale"));
});

await test("draws the timeline and pans it by dragging", async () => {
  await page.goto(base + "#/timeline");
  await page.waitForSelector("#main :text('The Long Frost')");
  await settle();
  await page.screenshot({ path: join(out, "web-timeline.png") });
  shot(join(out, "web-timeline.png"), "web-timeline");
  const box = await page.locator("#main").boundingBox();
  const frost = page.locator("#main :text('The Long Frost')").first();
  const before = (await frost.boundingBox()).x;
  await page.mouse.move(box.x + box.width / 2, box.y + 200);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 - 200, box.y + 200, { steps: 8 });
  await page.mouse.up();
  await settle();
  const after = (await frost.boundingBox()).x;
  assert(Math.abs(after - before) > 50, `dragging did not pan (x ${before} -> ${after})`);
});

await test("the public build keeps the wiki's hiding rules", async () => {
  await page.goto(pubBase + "#/n/Greyvale");
  await page.waitForSelector("#main :text('A market town')");
  const text = await page.locator("#main").innerText();
  assert(!text.includes("skims the tolls"), "a Behind the Screen section leaked");
  const vaultJson = readFileSync(join(pub, "vault.json"), "utf8");
  assert(!vaultJson.includes("A Letter from Edda"), "a Story/ note leaked into vault.json");
});

await test("exports a handout for the players, without the GM's parts", async () => {
  const html = join(out, "letter.html");
  sh(cli, ["--root", vault, "handout", "A Letter from Edda", "--out", html]);
  const page = readFileSync(html, "utf8");
  assert(page.includes("granaries"), "the letter's text is missing");
  assert(!page.includes("grey wax"), "the GM's note on the prop was printed");
  const png = join(out, "letter.png");
  sh(cli, ["--root", vault, "handout", "A Letter from Edda", "--out", png],
    { env: { ...process.env, LOREWRIGHT_BROWSER: process.env.LOREWRIGHT_BROWSER || chromium.executablePath() } });
  // A quarter size is plenty to see the page drift, and keeps the baseline small.
  const small = join(out, "letter-small.png");
  sh("convert", [png, "-resize", "25%", small]);
  shot(small, "handout-letter");
});

await test("notes that share a name each have a page, and the plain address stays with the first", async () => {
  const at = join(out, "web-twins");
  rmSync(at, { recursive: true, force: true });
  for (const [rel, text] of [
    ["README.md", "Start here, or see the [mill](Mill/README.md)."],
    ["Mill/README.md", "---\nnear: \"[[Hill/README]]\"\n---\nThe wheel turns."],
    ["Hill/README.md", "The oak stands."],
  ]) {
    mkdirSync(join(at, "docs", rel, ".."), { recursive: true });
    writeFileSync(join(at, "docs", rel), text);
  }
  sh(cli, ["--root", at, "site", "--out", join(at, "site")]);
  const server = await serve(join(at, "site"));
  servers.push(server);
  const there = `http://127.0.0.1:${server.address().port}/`;
  await page.goto(there + "#/n/README");
  await page.click("#main a:text('mill')");
  await page.waitForSelector("#main :text('The wheel turns')");
  assert(page.url().endsWith("#/n/Mill%2FREADME"), page.url());
  await page.click("#right .fields a:text('Hill/README')");
  await page.waitForSelector("#main :text('The oak stands')");
  await page.keyboard.press("Control+k");
  await page.keyboard.type("readme");
  const found = await page.locator("#found a").allInnerTexts();
  assert(found.length === 3 && new Set(found).size === 3, found.join(" | "));
  await page.keyboard.press("Escape");
});

await test("no script errors on any page", async () => {
  assert(errors.length === 0, errors.join("; "));
});

await browser.close();
servers.forEach((s) => s.close());
finish("web");

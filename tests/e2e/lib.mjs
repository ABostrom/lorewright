// Shared pieces for the end-to-end tests: a tiny test runner, screenshot checks and paths.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, copyFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const here = dirname(fileURLToPath(import.meta.url));
export const repo = join(here, "..", "..");
export const update = process.argv.includes("--update");
export const out = process.env.E2E_OUT || "/tmp/lorewright-e2e";
mkdirSync(out, { recursive: true });

/// The CLI, built by the caller (`cargo build -p lorewright`).
export const cli = process.env.LOREWRIGHT_CLI || join(repo, "target", "debug", "lorewright");

export function sh(cmd, args, opts = {}) {
  return execFileSync(cmd, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], ...opts });
}

/// A fresh copy of the test vault.
export function freshVault(name) {
  const dir = join(out, name);
  sh("python3", [join(here, "make-vault.py"), dir]);
  return dir;
}

/// Compare a screenshot with its baseline in tests/e2e/baselines. Small differences (font
/// smoothing, a caret) pass; `--update` takes the new picture as the baseline.
/// `tolerance` is the share of pixels that may differ by more than `fuzz`.
export function matchesBaseline(png, name, { tolerance = 0.01, fuzz = "12%" } = {}) {
  const base = join(here, "baselines", `${name}.png`);
  if (update || !existsSync(base)) {
    mkdirSync(dirname(base), { recursive: true });
    copyFileSync(png, base);
    return { ok: true, note: update ? "baseline updated" : "baseline written (first run)" };
  }
  const diff = join(out, `${name}.diff.png`);
  let differing;
  try {
    // `compare` exits 1 when the pictures differ; the count is on stderr either way.
    execFileSync("compare", ["-metric", "AE", "-fuzz", fuzz, png, base, diff], { stdio: ["ignore", "pipe", "pipe"] });
    differing = 0;
  } catch (e) {
    const text = String(e.stderr || "").trim();
    differing = parseFloat(text);
    if (Number.isNaN(differing)) return { ok: false, note: `compare failed: ${text}` };
  }
  const [w, h] = sh("identify", ["-format", "%w %h", base]).split(" ").map(Number);
  const share = differing / (w * h);
  if (share > tolerance) for (const b of ["0x1", "0x2"]) { // TEMPORARY: how much is only text edges
    const [p, q] = [png, base].map((f, i) => { const o = join(out, `soft-${i}.png`); execFileSync("convert", [f, "-blur", b, o]); return o; });
    try { execFileSync("compare", ["-metric", "AE", "-fuzz", fuzz, p, q, "null:"], { stdio: ["ignore", "pipe", "pipe"] }); console.log("soft 0"); } catch (e) { console.log(`soft ${b}: ${e.stderr}`); }
  }
  return { ok: share <= tolerance, note: `${(share * 100).toFixed(2)}% of pixels differ (diff: ${diff})` };
}

const results = [];
/// Run one named test; failures are collected, not thrown, so one bad flow doesn't hide the rest.
export async function test(name, fn) {
  const t = Date.now();
  try {
    await fn();
    results.push([name, true, ""]);
    console.log(`ok    ${name} (${Date.now() - t} ms)`);
  } catch (e) {
    results.push([name, false, e.message]);
    console.log(`FAIL  ${name}: ${e.message}`);
  }
}

export function assert(cond, msg) {
  if (!cond) throw new Error(msg);
}

/// Check a screenshot, failing the test when it drifts.
export function shot(png, name, opts) {
  const r = matchesBaseline(png, name, opts);
  if (!r.ok) throw new Error(`screenshot ${name}: ${r.note}`);
  if (r.note.startsWith("baseline")) console.log(`      ${name}: ${r.note}`);
}

/// Print the tally; the exit code says whether everything passed.
export function finish(suite) {
  const failed = results.filter((r) => !r[1]);
  console.log(`\n${suite}: ${results.length - failed.length} passed, ${failed.length} failed`);
  process.exitCode = failed.length ? 1 : 0;
}

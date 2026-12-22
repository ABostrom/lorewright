// The phone app's screens. Everything they show comes from the engine (crates/mobile): inside the
// app through Tauri, and in a browser through the preview server.

const tauri = window.__TAURI__;

async function call(name, args = {}) {
  if (tauri) return tauri.core.invoke("call", { name, args });
  const res = await post("/call", { name, args });
  return res.json();
}
async function picture(name) {
  if (tauri) return tauri.core.invoke("image", { name });
  return (await post("/image", { name })).arrayBuffer();
}
async function post(url, body) {
  const res = await fetch(url, { method: "POST", body: JSON.stringify(body) });
  if (!res.ok) throw await res.text();
  return res;
}

const $ = (id) => document.getElementById(id);
const page = $("page");

/** An element: `el("a", { href }, "words", child)`. Words are always text, never HTML. */
function el(tag, props = {}, ...children) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k in e) e[k] = v;
    else e.setAttribute(k, v);
  }
  e.append(...children.filter((c) => c !== null && c !== undefined));
  return e;
}
const toNote = (name) => `#/n/${encodeURIComponent(name)}`;
const toKind = (kind) => `#/k/${encodeURIComponent(kind)}`;
const words = (kind) => kind.replaceAll("-", " ").replaceAll("_", " ");
const title = (kind) => words(kind).replace(/^./, (c) => c.toUpperCase());

function toast(text) {
  $("toast").textContent = text;
  $("toast").hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => ($("toast").hidden = true), 5000);
}

// ---- the notes read lately, kept on this phone for this vault

let status = null;
const recentKey = () => `recent:${status.repo}`;
const recent = () => JSON.parse(localStorage.getItem(recentKey()) || "[]");
function remember(note) {
  const rest = recent().filter((r) => r.name !== note.name);
  localStorage.setItem(recentKey(), JSON.stringify([{ name: note.name, kinds: note.kinds }, ...rest].slice(0, 8)));
}

// ---- pieces

function rows(notes, { kinds = true, mark = [] } = {}) {
  return el("ul", { className: "rows" }, ...notes.map((n) =>
    el("li", {}, el("a", { href: toNote(n.name) },
      el("span", { className: "name" }, ...marked(n.name, mark),
        n.line ? el("span", { className: "line" }, ...marked(n.line, mark)) : null),
      kinds && n.kinds.length ? el("span", { className: "side" }, n.kinds.map(words).join(", ")) : null))));
}

/** The text with the words searched for picked out. */
function marked(text, terms) {
  if (!terms.length) return [text];
  // Search ignores apostrophes, so "lions" picks out "Lion's" too.
  const any = terms.map((t) => [...t.replace(/['’]/g, "")].map((c) => c.replace(/[.*+?^${}()|[\]\\]/, "\\$&")).join("['’]?"))
    .filter(Boolean).join("|");
  if (!any) return [text];
  return text.split(new RegExp(`(${any})`, "gi")).map((part, i) => (i % 2 ? el("mark", {}, part) : part));
}

function ago(seconds) {
  const mins = Math.max(0, Math.round((Date.now() / 1000 - seconds) / 60));
  const f = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  if (mins < 1) return "just now";
  if (mins < 60) return f.format(-mins, "minute");
  if (mins < 60 * 24) return f.format(-Math.round(mins / 60), "hour");
  return f.format(-Math.round(mins / 60 / 24), "day");
}

/** Run a download while showing how far it has got. */
async function download(work, bar) {
  const timer = setInterval(async () => {
    const p = await call("progress").catch(() => null);
    if (p?.total) {
      bar.max = p.total;
      bar.value = p.done;
    }
  }, 200);
  try {
    return await work;
  } finally {
    clearInterval(timer);
  }
}

// ---- screens. Each returns what to show; `route` puts it on the page.

function setup() {
  const input = el("input", {
    id: "repo", placeholder: "owner/name", autocapitalize: "off", autocomplete: "off", spellcheck: false, enterKeyHint: "go",
    value: status?.repo ?? "",
  });
  const go = el("button", {}, "Open vault");
  const cancel = status ? el("button", { className: "quiet", type: "button", onclick: () => history.back() }, "Cancel") : null;
  const problem = el("p", { className: "problem", role: "alert" });
  const bar = el("progress", { hidden: true });
  const form = el("form", { className: "setup" },
    el("h1", {}, "Lorewright"),
    el("p", { className: "muted" }, "Read and search your world on your phone, with or without a connection."),
    el("label", { htmlFor: "repo" }, "Your vault on GitHub"),
    input, go, cancel, bar, problem,
    el("p", { className: "muted small" }, "It has to be a public repository for now. Nothing you do here changes it."));
  form.onsubmit = async (e) => {
    e.preventDefault();
    input.blur();
    problem.textContent = "";
    go.disabled = true;
    go.textContent = "Downloading…";
    bar.hidden = false;
    bar.removeAttribute("value");
    try {
      await download(call("connect", { repo: input.value }), bar);
      await start();
      if (location.hash && location.hash !== "#/") location.replace("#/");
      else route();
    } catch (err) {
      problem.textContent = String(err);
      go.disabled = false;
      go.textContent = "Open vault";
      bar.hidden = true;
    }
  };
  return [form];
}

async function home() {
  const kinds = await call("kinds");
  const seen = recent();
  const bar = el("progress", { hidden: true });
  const update = el("button", { className: "quiet" }, "Get the latest");
  update.onclick = async () => {
    update.disabled = true;
    update.textContent = "Getting the latest…";
    bar.hidden = false;
    try {
      const r = await download(call("update"), bar);
      const n = r.changed + r.removed;
      await start();
      toast(n ? `Up to date. ${n} ${n === 1 ? "note" : "notes"} changed.` : "Already up to date.");
      if (location.hash === "" || location.hash === "#/") route();
    } catch (err) {
      toast(String(err));
      update.disabled = false;
      update.textContent = "Get the latest";
      bar.hidden = true;
    }
  };
  return [
    ...(seen.length ? [el("h2", { style: "margin-top:0" }, "Read lately"), rows(seen)] : []),
    el("h2", seen.length ? {} : { style: "margin-top:0" }, "Everything"),
    el("ul", { className: "rows" }, ...kinds.map((k) =>
      el("li", {}, el("a", { href: toKind(k.kind) }, el("span", { className: "name" }, title(k.kind)), el("span", { className: "side" }, String(k.notes)))))),
    el("div", { className: "foot" },
      el("p", { className: "muted small" }, `${status.repo}, ${status.notes} notes. Last new version ${ago(status.updated)}.`),
      update, bar,
      el("button", { className: "quiet", onclick: () => (location.hash = "#/vault") }, "Open another vault")),
  ];
}

async function list(kind) {
  return [el("h1", {}, title(kind)), rows(await call("list", { kind }), { kinds: false })];
}

async function results(query) {
  const found = await call("search", { query });
  const terms = query.replaceAll('"', " ").split(/\s+/).filter(Boolean);
  if (!found.length) return [el("p", { className: "muted" }, `Nothing in your world mentions “${query}”.`)];
  return [rows(found, { mark: terms })];
}

async function note(name) {
  const n = await call("note", { name });
  remember(n);
  const body = el("article", { className: "note" });
  body.innerHTML = n.html; // From the engine; the page's security policy lets no script in it run.
  for (const img of body.querySelectorAll("img[data-picture]")) show(img);
  return [
    el("h1", {}, n.name),
    n.aliases.length ? el("p", { className: "muted small", style: "margin:0" }, `Also called ${n.aliases.join(", ")}`) : null,
    el("p", { className: "kinds" }, ...n.kinds.map((k) => el("a", { href: toKind(k) }, title(k)))),
    body,
    ...(n.fields.length ? [el("h2", {}, "Details"), el("dl", { className: "fields" }, ...n.fields.flatMap((f) => [
      el("dt", {}, f.label),
      el("dd", {}, ...f.values.map((v) => (v.to ? el("a", { href: toNote(v.to) }, v.text) : el("span", {}, v.text)))),
    ]))] : []),
    ...(n.from.length ? [el("h2", {}, "Mentioned in"), rows(n.from)] : []),
  ];
}

const types = { svg: "image/svg+xml", png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", webp: "image/webp", gif: "image/gif" };
let urls = [];
async function show(img) {
  const name = decodeURIComponent(img.dataset.picture);
  try {
    const type = types[name.split(".").pop().toLowerCase()];
    const url = URL.createObjectURL(new Blob([await picture(name)], { type }));
    if (!img.isConnected) return URL.revokeObjectURL(url);
    urls.push(url);
    img.src = url;
    delete img.dataset.picture;
  } catch {
    img.replaceWith(el("span", { className: "pic-problem" }, "This picture needs a connection the first time you see it."));
  }
}

// ---- moving about. Each screen has an address, so the phone's back button works by itself.

let turn = 0;
const scrolls = new Map(); // how far down each screen was, to come back to
let at = null;

async function route() {
  const mine = ++turn;
  // A place already in the phone's history is being come back to; a new one opens at its top.
  const returning = history.state?.seen;
  if (!returning) history.replaceState({ seen: true }, "");
  const [, what, arg] = location.hash.match(/^#\/(\w*)\/?(.*)$/) ?? [];
  const value = decodeURIComponent(arg ?? "");
  let shown;
  try {
    if (!status || what === "vault") shown = setup();
    else if (what === "n") shown = await note(value);
    else if (what === "k") shown = await list(value);
    else if (what === "s") shown = await results(value);
    else shown = await home();
  } catch (err) {
    shown = [el("p", { className: "muted" }, String(err))];
  }
  if (mine !== turn) return; // A later tap got there first.
  const old = urls;
  urls = [];
  page.replaceChildren(...shown.filter(Boolean));
  old.forEach((u) => URL.revokeObjectURL(u));
  const plain = !what;
  $("top").hidden = !status || what === "vault";
  $("back").hidden = $("home").hidden = plain;
  if (what !== "s") $("search").value = "";
  else if (document.activeElement !== $("search")) $("search").value = value;
  at = location.hash;
  window.scrollTo(0, returning ? (scrolls.get(at) ?? 0) : 0);
}

window.addEventListener("scroll", () => at !== null && at === location.hash && scrolls.set(at, scrollY), { passive: true });
window.addEventListener("hashchange", route);
history.scrollRestoration = "manual";

document.addEventListener("click", (e) => {
  const a = e.target.closest("a[href]");
  if (!a) return;
  const href = a.getAttribute("href");
  if (href.startsWith("#/")) return;
  e.preventDefault();
  if (/^https?:/i.test(href)) tauri ? tauri.opener.openUrl(href) : window.open(href, "_blank", "noopener");
});

$("back").onclick = () => history.back();
// The phone's own Back. Left to itself, Tauri asks the web view whether it can go back only when its
// history changes, and an answer that comes too early closes the app from the middle of a note.
// `phone` is what MainActivity.kt adds to the page.
tauri?.app.onBackButtonPress(() => {
  if (/^(#\/?)?$/.test(location.hash)) window.phone?.leave();
  else history.back();
});
$("home").onclick = () => (location.hash = "#/");
let typing;
$("search").oninput = (e) => {
  clearTimeout(typing);
  typing = setTimeout(() => {
    const q = e.target.value.trim();
    const to = q ? `#/s/${encodeURIComponent(q)}` : "#/";
    // One step back leaves the search, however much was typed.
    if (location.hash.startsWith("#/s/")) {
      history.replaceState(null, "", to);
      route();
    } else if (q) location.hash = to;
  }, 150);
};
$("search").onkeydown = (e) => {
  if (e.key === "Enter") e.target.blur(); // Puts the keyboard away.
};

async function start() {
  status = await call("status");
  $("look").textContent = await call("look");
}
await start().catch((err) => toast(String(err)));
route();

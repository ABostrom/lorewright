// Lorewright in the browser: reads vault.json (written by `lorewright site`), shows notes, the
// content browser, the map and the timeline, and edits notes on GitHub with the reader's token.

const $ = (s, el = document) => el.querySelector(s);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const href = (name) => "#/n/" + encodeURIComponent(name);
// A note's address is its name or, where that leads to another note of the same name, its path.
const address = (i) => notes[i].a ?? notes[i].n;
const hrefOf = (i) => href(address(i));

let site, notes, byName, byAddress, twins, backlinks, wasm = null;

// ---------- frontmatter ----------
function parseFm(fm) {
  const out = [];
  for (const line of fm.split("\n")) {
    const m = /^([A-Za-z0-9_\-]+):\s*(.*)$/.exec(line);
    if (m) out.push([m[1], m[2]]);
    else if (out.length && line.trim()) out[out.length - 1][1] += "\n" + line;
  }
  return out;
}
function items(v) {
  v = v.trim();
  if (!v || v === "''" || v === '""' || v === "[]") return [];
  if (v.startsWith("[") && v.endsWith("]") && !v.startsWith("[[")) return v.slice(1, -1).split(",").map(unq).filter(Boolean);
  if (v.includes("\n") || v.startsWith("- ")) return v.split("\n").map((l) => l.trim().replace(/^-\s*/, "")).map(unq).filter(Boolean);
  return [unq(v)];
}
function unq(s) {
  s = s.trim();
  return (s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'")) ? s.slice(1, -1) : s;
}
function field(n, key) {
  n._f ??= parseFm(n.fm);
  const f = n._f.find(([k]) => k === key);
  return f ? f[1] : null;
}
function linkify(text, from) {
  return esc(text).replace(/\[\[([^\]]+?)\]\]/g, (_, inner) => {
    const [t0, shown] = inner.split("|");
    const t = t0.replace(/\\$/, "");
    const i = resolve(t.split("#")[0], from);
    const label = esc(shown ?? t);
    return i == null ? `<span class="wl-missing">${label}</span>` : `<a href="${hrefOf(i)}">${label}</a>`;
  });
}
// The note a name, an alias or a path leads to. Where notes share the name, a link in the note `from`
// means the one that note is known to link to.
function resolve(name, from) {
  name = String(name).trim();
  const low = name.toLowerCase().replace(/^(\.\.?\/)+/, ""), last = low.slice(low.lastIndexOf("/") + 1);
  const same = twins.get(last);
  if (same && from != null) {
    const linked = same.filter((i) => notes[from].o.includes(i));
    if (linked.length === 1) return linked[0];
  }
  if (byAddress.has(name)) return byAddress.get(name);
  if (byName.has(low) || low === last) return byName.get(low);
  const ends = (i) => ("/" + notes[i].p.toLowerCase()).endsWith("/" + low + ".md");
  const i = same ? same.find(ends) : byName.get(last);
  return i != null && ends(i) ? i : undefined;
}
// Where a note is, for telling it from others of its name.
const where = (i) => (twins.has(notes[i].n.toLowerCase()) ? notes[i].p.split("/").slice(0, -1).join(" › ") || "at the top" : "");
const about = (i) => [notes[i].t.join(", "), where(i)].filter(Boolean).join(" · ");

// ---------- colours ----------
function colour(t) {
  const fixed = { settlement: 120, region: 120, continent: 120, landmark: 120, character: 210, deity: 210, faction: 280, house: 280, organisation: 280, range: 160, waterway: 160, feature: 160, event: 30, era: 30, chronicle: 30 };
  let h = fixed[t];
  if (h == null) { h = 7; for (const c of t || "") h = (h * 31 + c.charCodeAt(0)) >>> 0; h %= 360; }
  return `hsl(${h} 55% 68%)`;
}

// ---------- layout pieces ----------
function tree(filter) {
  const root = { dirs: {}, notes: [] };
  notes.forEach((n, i) => {
    if (filter && !n.n.toLowerCase().includes(filter)) return;
    const parts = n.p.split("/");
    let d = root;
    for (const p of parts.slice(0, -1)) d = d.dirs[p] ??= { dirs: {}, notes: [] };
    d.notes.push(i);
  });
  const draw = (d, depth) =>
    Object.keys(d.dirs).sort().map((k) => `<details${filter || depth < 1 ? " open" : ""}><summary>${esc(k)}</summary>${draw(d.dirs[k], depth + 1)}</details>`).join("") +
    d.notes.sort((a, b) => notes[a].n.localeCompare(notes[b].n)).map((i) => `<a data-i="${i}" href="${hrefOf(i)}">${esc(notes[i].n)}</a>`).join("");
  $("#tree").innerHTML = `<div class="tree">${draw(root, 0)}</div>`;
}

function savedViews() {
  const views = JSON.parse(localStorage.getItem("lw.views") || "[]");
  $("#views").innerHTML = views.length
    ? `<div class="side"><h4>SAVED VIEWS</h4>${views.map((v, k) => `<div class="row"><a href="${v.state ? "#/browse?v=" + encodeURIComponent(JSON.stringify(v.state)) : "#/browse?q=" + encodeURIComponent(v.query || v.q || "")}">${esc(v.name)}</a><span class="muted" data-del="${k}" style="cursor:pointer;margin-left:auto">×</span></div>`).join("")}</div>`
    : "";
  $("#views").querySelectorAll("[data-del]").forEach((x) => (x.onclick = () => {
    views.splice(+x.dataset.del, 1);
    localStorage.setItem("lw.views", JSON.stringify(views));
    savedViews();
  }));
}

// ---------- go to note ----------
function search(q) {
  q = q.trim().toLowerCase();
  let want = null;
  const m = /^([a-z\-]+):\s*(.*)$/.exec(q);
  if (m) { want = m[1]; q = m[2]; }
  const hits = [];
  // Punctuation and spacing don't count, so "larks rest" finds Lark's Rest (as on the desktop).
  const squash = (s) => s.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");
  const sq = squash(q);
  notes.forEach((n, i) => {
    if (want && !n.t.some((t) => t.startsWith(want))) return;
    const name = n.n.toLowerCase(), sn = squash(n.n);
    let score = name.startsWith(q) ? 0 : name.includes(q) ? 1
      : sq && sn.startsWith(sq) ? 1 : sq && sn.includes(sq) ? 2
      : n.aliases.some((a) => a.toLowerCase().includes(q) || (sq && squash(a).includes(sq))) ? 3 : -1;
    if (score >= 0) hits.push([score, n.n.length, i]);
  });
  return hits.sort((a, b) => a[0] - b[0] || a[1] - b[1]).slice(0, 30).map((h) => h[2]);
}
function setupFind() {
  const input = $("#find"), box = $("#found");
  let sel = 0, list = [];
  const draw = () => {
    box.hidden = !list.length;
    box.innerHTML = list.map((i, k) => `<a class="${k === sel ? "on" : ""}" href="${hrefOf(i)}"><span>${esc(notes[i].n)}</span><span class="muted">${esc(about(i))}</span></a>`).join("");
  };
  input.oninput = () => { sel = 0; list = input.value.trim() ? search(input.value) : []; draw(); };
  input.onkeydown = (e) => {
    if (e.key === "ArrowDown") { sel = Math.min(sel + 1, list.length - 1); draw(); e.preventDefault(); }
    if (e.key === "ArrowUp") { sel = Math.max(sel - 1, 0); draw(); e.preventDefault(); }
    if (e.key === "Enter" && list.length) { location.hash = hrefOf(list[sel]); input.value = ""; list = []; draw(); input.blur(); }
    if (e.key === "Escape") { input.value = ""; list = []; draw(); input.blur(); }
  };
  input.onblur = () => setTimeout(() => (box.hidden = true), 150);
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); input.focus(); input.select(); }
  });
}

// ---------- note ----------
function showNote(i) {
  const n = notes[i];
  document.title = `${n.n} · ${site.title}`;
  const editable = !!(repo().repo);
  $("#main").innerHTML = `<div class="note">
    <div style="display:flex;align-items:center;gap:10px"><h1>${esc(n.n)}</h1>
      <span style="margin-left:auto"></span>
      ${noteLinks(i)}
      <a class="chip" href="#/g/${encodeURIComponent(address(i))}">Graph</a>
      ${editable ? `<a class="chip" href="#/e/${encodeURIComponent(address(i))}">Edit</a>` : ""}</div>
    <div class="traits">${n.t.map((t) => `<a class="chip" href="#/browse?t=${t}" style="border-color:${colour(t)}">${esc(t)}</a>`).join("")}</div>
    ${n.h}</div>`;
  const fields = parseFm(n.fm).filter(([k]) => k !== "components" && !k.startsWith("aat-") && k !== "timelines");
  const shown = fields.filter(([, v]) => items(v).length);
  $("#right").innerHTML = `<div class="side">
    <h4>DETAILS</h4><div class="fields">${shown.map(([k, v]) => `<span class="k">${esc(k)}</span><span>${items(v).map((x) => `<div>${linkify(x, i)}</div>`).join("")}</span>`).join("")}</div>
    ${familyHtml(n)}${claimsHtml(n)}
    <h4>LINKED FROM (${backlinks[i].length})</h4>${backlinks[i].map((j) => `<a href="${hrefOf(j)}">${esc(notes[j].n)}${where(j) ? ` <span class="muted">${esc(where(j))}</span>` : ""}</a>`).join("")}
    <h4>PATH</h4><span class="muted">${esc(n.p)}</span></div>`;
  document.querySelectorAll(".tree a.on").forEach((a) => a.classList.remove("on"));
  const a = document.querySelector(`.tree a[data-i="${i}"]`);
  if (a) { a.classList.add("on"); a.scrollIntoView({ block: "nearest" }); }
  $("#main").scrollTop = 0;
}

// What else there is to see of a note: its place on a map (or the place it stands at), its day
// on the calendar, and on a GM site its handout as the players get it.
function noteLinks(i) {
  const out = [];
  const at = mapPlace(i);
  if (at != null) out.push(`<a class="chip" href="#/map?n=${encodeURIComponent(address(i))}" title="${at === i ? "On the map" : "Shown at " + esc(notes[at].n)}">Map</a>`);
  const day = calendarDay(i);
  if (day) out.push(`<a class="chip" href="#/calendar?y=${day[0]}&m=${day[1]}" title="Its day on the calendar">Calendar</a>`);
  if (notes[i].x && notes[i].x.handout) out.push(`<a class="chip" href="${esc(notes[i].x.handout)}" target="_blank" rel="noopener" title="The handout as the players get it: print it from the page that opens">Print handout</a>`);
  return out.join("");
}
// Family: who they are to this note, nearest first, from the lineage plugin (built with the site).
function familyHtml(n) {
  const fam = n.x && n.x.fam;
  if (!fam || !fam.length) return "";
  return `<h4>FAMILY</h4><div class="fields">${fam.map(([j, word]) => `<span class="k">${esc(word)}</span><span><a href="${hrefOf(j)}">${esc(notes[j].n)}</a></span>`).join("")}</div>`;
}
// Claims, only on a GM site (the public one never carries them): each claim's truth and who
// lies about it, tells, believes or doubts it, in the Claims panel's words.
function claimsHtml(n) {
  const claims = n.x && n.x.claims;
  if (!claims || !claims.length) return "";
  const who = (name) => { const j = resolve(name); return j == null ? esc(name) : `<a href="${hrefOf(j)}">${esc(name)}</a>`; };
  const row = (c, h) => {
    if ((c.mixed || []).includes(h.holder)) return 7;
    if (/^tells/.test(h.stance)) {
      if (/knows false/.test(h.stance)) return 0;
      if (/doubts/.test(h.stance)) return 3;
      return /deceive/.test(h.stance) ? 1 : 2;
    }
    return { believes: 4, doubts: 5, "knows false": 6 }[h.stance] ?? 8;
  };
  const rows = ["Lie told by", "Told to mislead by", "Told by", "Told in doubt by", "Believed by", "Doubted by", "Known false by", "Conflicting", "Unaware"];
  const truths = { true: ["True", "success"], false: ["False", "danger"], partly: ["Partly true", "warning"] };
  return `<h4>CLAIMS (${claims.length})</h4>` + claims.map((c) => {
    const [truth, dot] = truths[c.truth] || ["Open", "muted"];
    const known = c.secret && c.truth === "true";
    const held = rows.map((label, i) => [i === 4 && known ? "Known by" : label, c.holders.filter((h) => row(c, h) === i)]).filter(([, hs]) => hs.length);
    const list = held.map(([label, hs]) => `<dt>${label}</dt><dd>${hs.map((h) => who(h.holder)).join(", ")}</dd>`).join("");
    return `<div class="claim callout callout-card"><div class="callout-title">${esc(c.title || c.claim)}<span class="callout-mark dot-${dot}">${truth}${c.secret ? ", secret" : ""}</span></div>
      ${list && `<dl class="callout-rows">${list}</dl>`}</div>`;
  }).join("");
}

// ---------- content browser ----------
// The same engine as the app (lorewright_core::browse, as WebAssembly): a filter state that clicks
// build; the sentence, the chips and the table's filter row all edit it.
// bsel: the note in the details column (clicked last, where a Shift click's run starts);
// bpick: every note picked (Ctrl click, Shift click, Ctrl A), which the right-click menu acts on.
let bstate = null, bopen = null, bsel = null, bpick = new Set(), bout = null;
const label = (f) => { const s = f.replace(/[_-]/g, " "); return s.charAt(0).toUpperCase() + s.slice(1); };
const mono = (s) => s.split(/\s+/).map((w) => w[0]).filter((c) => /\w/.test(c || "")).slice(0, 2).join("");
function bvalues(field) { return bstate.filters.filter((f) => f.field === field).flatMap((f) => f.values); }
function bset(field, text) {
  bstate.filters = bstate.filters.filter((f) => f.field !== field);
  if (text.trim()) bstate.filters.push({ field, values: [text.trim()] });
}
function badd(field, v) {
  const f = bstate.filters.find((f) => f.field === field);
  if (!f) bstate.filters.push({ field, values: [v] });
  else if (!f.values.some((x) => x.toLowerCase() === v.toLowerCase())) f.values.push(v);
}
function bremove(field, v) {
  bstate.filters.forEach((f) => { if (f.field === field) f.values = v == null ? [] : f.values.filter((x) => x.toLowerCase() !== v.toLowerCase()); });
  bstate.filters = bstate.filters.filter((f) => f.values.length);
}
function webViews() { return JSON.parse(localStorage.getItem("lw.views") || "[]"); }
function browse(params) {
  if (!wasm) return browseBasic(params);
  bstate = { traits: [], filters: [], search: "", query: "", mode: localStorage.getItem("lw.tiles") === "0" ? "table" : "grid" };
  try { if (params.get("v")) bstate = { ...bstate, ...JSON.parse(params.get("v")) }; } catch (e) { /* a bad link: start fresh */ }
  if (params.get("t")) bstate.traits = params.get("t").split(",").filter(Boolean);
  if (params.get("q")) bstate.query = params.get("q");
  if (params.get("s")) bstate.search = params.get("s");
  bopen = null; bsel = null; bpick = new Set();
  const traits = [...new Set(notes.flatMap((n) => n.t))].sort();
  $("#right").innerHTML = "";
  $("#main").innerHTML = `<div class="browse">
    <div class="facets"><h4 class="muted hd">WAYS IN</h4>
      <a class="f" data-way="">All notes</a>${traits.map((t) => `<a class="f" data-way="${esc(t)}">${esc(label(t))}</a>`).join("")}
      <h4 class="muted hd">SAVED VIEWS</h4><div id="bviews"></div></div>
    <div style="flex:1;min-width:0">
      <div class="tools"><input id="bname" placeholder="Search names…" value="${esc(bstate.search)}">
        <button class="ghost" id="bmode"></button><button class="ghost" id="bshowq">Show as query</button>
        <button class="ghost" id="bsave">Save view</button><button class="ghost" id="btl" title="Draw just these notes on the timeline">Show on timeline</button><span class="muted" id="bcount"></span></div>
      <div id="bq" hidden><code id="bqtext" class="muted"></code>
        <input id="bqin" placeholder="Add a query: character && age > 16" value="${esc(bstate.query)}" style="width:100%;margin-top:6px"><p id="bqerr" class="err"></p></div>
      <p id="bsent" class="sentence"></p><div id="bopts" class="chips"></div><div id="bchips" class="chips"></div>
      <div id="bres" class="bres"></div>
    </div></div>`;
  document.querySelectorAll("[data-way]").forEach((a) => (a.onclick = () => {
    bstate.traits = a.dataset.way ? [a.dataset.way] : []; bstate.filters = []; delete bstate.sort; bopen = null; brender();
  }));
  $("#bname").oninput = (e) => { bstate.search = e.target.value; brender(); };
  $("#bqin").oninput = (e) => { bstate.query = e.target.value; brender(); };
  $("#bmode").onclick = () => { bstate.mode = bstate.mode === "grid" ? "table" : "grid"; localStorage.setItem("lw.tiles", bstate.mode === "grid" ? "1" : "0"); brender(); };
  $("#bshowq").onclick = () => { $("#bq").hidden = !$("#bq").hidden; $("#bshowq").textContent = $("#bq").hidden ? "Show as query" : "Hide query"; };
  if (bstate.query) $("#bq").hidden = false;
  $("#btl").onclick = () => { const q = brun().query; location.hash = "#/timeline" + (q ? "?q=" + encodeURIComponent(q) : ""); };
  $("#bsave").onclick = () => {
    const text = [...$("#bsent").childNodes].map((n) => n.textContent).join("").replace(/^Showing /, "").replace(/\.$/, "").replace(/, by .*$/, "");
    // One click: saved under a name read off the sentence; Rename is beside it.
    const views = webViews();
    const name = freeName(views, (text.charAt(0).toUpperCase() + text.slice(1)).trim() || "My view");
    views.push({ name, query: brun().query, state: JSON.parse(JSON.stringify(bstate)) });
    localStorage.setItem("lw.views", JSON.stringify(views));
    savedViews(); brender();
    toast(`Saved “${name}”.`);
  };
  brender();
}
function brun() { return JSON.parse(wasm.browse(JSON.stringify(bstate))); }
function brender() {
  history.replaceState(null, "", "#/browse?v=" + encodeURIComponent(JSON.stringify(bstate)));
  const out = brun();
  document.querySelectorAll("[data-way]").forEach((a) => a.classList.toggle("on", (a.dataset.way === "" && !bstate.traits.length) || (bstate.traits.length === 1 && bstate.traits[0] === a.dataset.way)));
  $("#bmode").textContent = bstate.mode === "grid" ? "Table" : "Grid";
  $("#bcount").textContent = `${out.results.length} notes`;
  $("#bqtext").textContent = out.query || "(every note)";
  $("#bqerr").textContent = out.errors.query || "";
  // The sentence: each phrase opens its field's options.
  $("#bsent").innerHTML = out.sentence.map((p) => p.field && !["search", "query"].includes(p.field)
    ? `<a class="ph" data-open="${esc(p.field)}">${esc(p.text)}</a>` : esc(p.text)).join("") + ` <a class="ph muted" data-open="+fields">+ filter by…</a>`;
  $("#bsent").querySelectorAll("[data-open]").forEach((a) => (a.onclick = () => { bopen = bopen === a.dataset.open ? null : a.dataset.open; brender(); }));
  // The open field: chips to pick from, or a range / contains box.
  let opts = "";
  if (bopen === "+fields") opts = `<span class="muted">Filter by</span>` + out.columns.map((c) => `<a class="chip" data-field="${esc(c.field)}">${esc(c.label)}</a>`).join("");
  else if (bopen === "traits") opts = `<span class="muted">Showing</span>` + [...new Set(notes.flatMap((n) => n.t))].sort().map((t) => `<a class="chip ${bstate.traits.includes(t) ? "on" : ""}" data-trait="${esc(t)}">${esc(label(t))}</a>`).join("") + `<a class="chip" data-done>Done</a>`;
  else if (bopen) {
    const kind = JSON.parse(wasm.kind(JSON.stringify(bstate), bopen));
    if (kind === "number" || kind === "text") {
      opts = `<span class="muted">${esc(label(bopen))}</span><input id="bbox" class="${out.errors[bopen] ? "bad" : ""}" value="${esc(bvalues(bopen).join(", "))}" placeholder="${kind === "number" ? ">25, 20-30, <20, >60" : "contains…"}">
        <span class="muted">${kind === "number" ? ">25 · <25 · 20-30 · >20 <30 · commas mean any of" : "commas mean any of"}</span><a class="chip" data-done>Done</a><a class="chip" data-clear>Clear</a>`;
    } else {
      const have = bvalues(bopen).map((v) => v.toLowerCase());
      const list = JSON.parse(wasm.options(JSON.stringify(bstate), bopen));
      opts = `<span class="muted">${esc(label(bopen))}</span>` + list.slice(0, 60).map((v) => `<a class="chip ${have.includes(v.toLowerCase()) ? "on" : ""}" data-val="${esc(v)}">${esc(v)}</a>`).join("") + `<a class="chip" data-done>Done</a><a class="chip" data-clear>Clear</a>`;
    }
  }
  $("#bopts").innerHTML = opts;
  $("#bopts").querySelectorAll("[data-field]").forEach((a) => (a.onclick = () => { bopen = a.dataset.field; brender(); }));
  $("#bopts").querySelectorAll("[data-trait]").forEach((a) => (a.onclick = () => {
    const t = a.dataset.trait; bstate.traits = bstate.traits.includes(t) ? bstate.traits.filter((x) => x !== t) : [...bstate.traits, t]; brender();
  }));
  $("#bopts").querySelectorAll("[data-val]").forEach((a) => (a.onclick = () => { a.classList.contains("on") ? bremove(bopen, a.dataset.val) : badd(bopen, a.dataset.val); brender(); }));
  $("#bopts").querySelectorAll("[data-done]").forEach((a) => (a.onclick = () => { bopen = null; brender(); }));
  $("#bopts").querySelectorAll("[data-clear]").forEach((a) => (a.onclick = () => { bremove(bopen, null); brender(); }));
  const box = $("#bbox");
  if (box) { box.onchange = () => { bset(bopen, box.value); brender(); }; }
  // Chips: what's on (× removes), then values worth narrowing by.
  const on = bstate.filters.flatMap((f) => f.values.map((v) => [f.field, v]));
  $("#bchips").innerHTML = on.map(([f, v], k) => `<a class="chip on" data-off="${k}">${esc(label(f))}: ${esc(v)} ×</a>`).join("") +
    out.chips.map(([f, vals]) => `<span class="muted">${esc(label(f))}</span>` + vals.map((v) => `<a class="chip" data-add="${esc(f)}" data-v="${esc(v)}">${esc(v)}</a>`).join("")).join("");
  $("#bchips").querySelectorAll("[data-off]").forEach((a) => (a.onclick = () => { const [f, v] = on[+a.dataset.off]; bremove(f, v); brender(); }));
  $("#bchips").querySelectorAll("[data-add]").forEach((a) => (a.onclick = () => { badd(a.dataset.add, a.dataset.v); brender(); }));
  // Results.
  const shown = out.results.slice(0, bstate.mode === "grid" ? 600 : 2000);
  if (bstate.mode === "grid") {
    $("#bres").innerHTML = `<div class="tiles">${shown.map((i) => `<a class="tile ${bpick.has(i) ? "sel" : ""}" data-i="${i}" href="${hrefOf(i)}"><button class="peekb" data-peek="${i}" title="Details here, without opening" aria-label="Details">i</button><div class="pic" ${notes[i].img ? `style="background-image:url('${notes[i].th || notes[i].img}')"` : ""}>${notes[i].img ? "" : esc(mono(notes[i].n))}</div><div class="nm">${esc(notes[i].n)}</div></a>`).join("")}</div>`;
  } else {
    const arrow = (f) => (out.sort.field === f ? (out.sort.desc ? " ▾" : " ▴") : "");
    $("#bres").innerHTML = `<table class="btable"><thead><tr><th data-sort="name">Name${arrow("name")}</th>${out.columns.map((c) => `<th data-sort="${esc(c.field)}">${esc(c.label)}${arrow(c.field)}</th>`).join("")}</tr>
      <tr class="filt"><td></td>${out.columns.map((c) => c.kind === "number" || c.kind === "text"
        ? `<td><input data-box="${esc(c.field)}" class="${out.errors[c.field] ? "bad" : ""}" value="${esc(bvalues(c.field).join(", "))}" placeholder="${c.kind === "number" ? ">25, 20-30" : "contains…"}"></td>`
        : `<td><a class="chip" data-open="${esc(c.field)}">${bvalues(c.field).length === 0 ? "Any" : bvalues(c.field).length === 1 ? esc(bvalues(c.field)[0]) : bvalues(c.field).length + " chosen"} ▾</a></td>`).join("")}</tr></thead>
      <tbody>${shown.map((i, k) => `<tr data-i="${i}" class="${bpick.has(i) ? "sel" : ""}"><td><button class="peekb" data-peek="${i}" title="Details here, without opening" aria-label="Details">i</button><a href="${hrefOf(i)}">${esc(notes[i].n)}</a></td>${out.cells[k].map((v) => `<td>${esc(v)}</td>`).join("")}</tr>`).join("")}</tbody></table>`;
    $("#bres").querySelectorAll("[data-sort]").forEach((th) => (th.onclick = () => {
      const f = th.dataset.sort; bstate.sort = { field: f, desc: out.sort.field === f ? !out.sort.desc : false }; brender();
    }));
    $("#bres").querySelectorAll("[data-box]").forEach((inp) => (inp.onchange = () => { bset(inp.dataset.box, inp.value); brender(); }));
    $("#bres").querySelectorAll("[data-open]").forEach((a) => (a.onclick = () => { bopen = bopen === a.dataset.open ? null : a.dataset.open; brender(); }));
  }
  // With a mouse, a click selects (the details show beside the results) and a double-click
  // opens, as in an asset browser. Ctrl click picks more notes or lets one go, Shift click picks
  // the run from the one clicked last, Ctrl A picks every result; the right-click menu acts on
  // every picked note. Middle click opens a new tab. A tap on a touch screen opens, and the
  // small "i" shows the details there instead.
  bout = out;
  const touch = !window.matchMedia("(hover: hover)").matches;
  $("#bres").querySelectorAll("[data-peek]").forEach((b) => (b.onclick = (e) => {
    e.preventDefault(); e.stopPropagation();
    const i = +b.dataset.peek;
    bpick = bsel === i ? new Set() : new Set([i]);
    bselect(bsel === i ? null : i);
  }));
  $("#bres").querySelectorAll("[data-i]").forEach((el) => {
    const i = +el.dataset.i, to = hrefOf(i);
    el.onclick = (e) => {
      if (e.target.closest("button")) return;
      e.preventDefault();
      if (touch) { location.hash = to; return; }
      if (e.shiftKey) {
        const at = (x) => out.results.indexOf(x), a = bsel == null ? -1 : at(bsel), b = at(i);
        const run = a < 0 ? [i] : out.results.slice(Math.min(a, b), Math.max(a, b) + 1);
        if (!(e.ctrlKey || e.metaKey)) bpick = new Set();
        run.forEach((x) => bpick.add(x));
        bselect(bsel ?? i);
      } else if (e.ctrlKey || e.metaKey) {
        bpick.has(i) ? bpick.delete(i) : bpick.add(i);
        bselect(i);
      } else if (e.detail >= 2) location.hash = to;
      else { bpick = new Set([i]); bselect(i); }
    };
    el.onauxclick = (e) => { if (e.button === 1 && el.tagName === "TR") { e.preventDefault(); window.open(to, "_blank"); } };
    el.oncontextmenu = (e) => {
      if (touch) return;
      e.preventDefault();
      if (!bpick.has(i)) { bpick = new Set([i]); bselect(i); }
      bmenu(e.clientX, e.clientY);
    };
  });
  bdetails(out);
  bviews();
}
// Show note i in the details column and the picked notes as picked, without redrawing the
// results (a redraw between the two clicks of a double-click would split it across two notes).
function bselect(i) {
  bsel = i;
  $("#bres").querySelectorAll("[data-i]").forEach((el) => el.classList.toggle("sel", bpick.has(+el.dataset.i)));
  bdetails(bout);
  if (i != null && narrow.matches) sidebars.open("right");
}
// The picked notes, in the order shown.
function bpicked() { return (bout ? bout.results : []).filter((i) => bpick.has(i)); }
// The results' right-click menu. The website only reads, so it has the reading half of the
// app's menu: open, copy links, see them elsewhere, narrow.
function bmenu(x, y) {
  closeMenu();
  const ix = bpicked(), n = ix.length;
  if (!n) return;
  const one = n === 1 ? notes[ix[0]] : null;
  const q = ix.map((i) => `name == "${notes[i].n.replace(/"/g, '\\"')}"`).join(" || ");
  const items = [];
  if (one) {
    items.push(["Open", () => (location.hash = hrefOf(ix[0]))]);
    items.push(["Open in new tab", () => window.open(hrefOf(ix[0]), "_blank")]);
  }
  items.push([one ? "Copy link" : `Copy ${n} links`, () => {
    navigator.clipboard.writeText(ix.map((i) => `[[${address(i)}]]`).join("\n")).then(() => toast(n === 1 ? "Link copied." : `${n} links copied.`), () => toast("Couldn't copy: the browser said no."));
  }]);
  items.push(null);
  items.push([one ? "Show on timeline" : `Show ${n} on timeline`, () => (location.hash = "#/timeline?q=" + encodeURIComponent(q))]);
  if (one && one.t.length) items.push([`Show only ${label(one.t[0])} notes`, () => { bstate.traits = [one.t[0]]; bstate.filters = []; bopen = null; brender(); }]);
  if (!one) items.push([`Show only these ${n}`, () => { bstate = { ...bstate, traits: [], filters: [], search: "", query: q }; brender(); }]);
  const m = document.createElement("div");
  m.id = "ctxmenu"; m.setAttribute("role", "menu");
  items.forEach((it) => {
    if (!it) { m.append(Object.assign(document.createElement("hr"))); return; }
    const b = document.createElement("button");
    b.textContent = it[0]; b.setAttribute("role", "menuitem");
    b.onclick = () => { closeMenu(); it[1](); };
    m.append(b);
  });
  document.body.append(m);
  m.style.left = Math.min(x, innerWidth - m.offsetWidth - 8) + "px";
  m.style.top = Math.min(y, innerHeight - m.offsetHeight - 8) + "px";
  m.querySelector("button").focus();
}
function closeMenu() { const m = $("#ctxmenu"); if (m) m.remove(); }
addEventListener("mousedown", (e) => { if (!e.target.closest("#ctxmenu")) closeMenu(); });
addEventListener("hashchange", closeMenu);
addEventListener("blur", closeMenu);
document.addEventListener("keydown", (e) => {
  const m = $("#ctxmenu");
  if (m) {
    const bs = [...m.querySelectorAll("button")], k = bs.indexOf(document.activeElement);
    if (e.key === "Escape") { closeMenu(); e.preventDefault(); }
    else if (e.key === "ArrowDown") { bs[(k + 1) % bs.length].focus(); e.preventDefault(); }
    else if (e.key === "ArrowUp") { bs[(k - 1 + bs.length) % bs.length].focus(); e.preventDefault(); }
    return;
  }
  // Ctrl A and Escape in the browser, unless typing in a box.
  if (!location.hash.startsWith("#/browse") || !bout || e.target.closest("input, textarea")) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") { e.preventDefault(); bpick = new Set(bout.results); bselect(bsel ?? bout.results[0] ?? null); }
  else if (e.key === "Escape" && bpick.size > 1) { bpick = new Set(bsel == null ? [] : [bsel]); bselect(bsel); }
});
function bdetails(out) {
  // Nothing selected: a hint, so the column is already there and the first click doesn't shift
  // the results under the mouse (which would turn a double-click into two clicks on two notes).
  if (bsel == null) { $("#right").innerHTML = narrow.matches ? "" : `<div class="side muted"><p>Click a note to see it here. Double-click opens it.</p></div>`; return; }
  const n = notes[bsel];
  const fm = Object.fromEntries(parseFm(n.fm));
  const first = (/<p>([\s\S]*?)<\/p>/.exec(n.h) || [, ""])[1];
  const like = JSON.parse(wasm.more_like(bsel));
  const many = bpick.size > 1 ? `<p class="picked">${bpick.size} notes selected. Right-click for actions, Esc to clear.</p>` : "";
  $("#right").innerHTML = `<div class="side">${many}
    ${n.img ? `<div class="pic" style="height:140px;border-radius:6px;background:url('${n.img}') center/cover"></div>` : ""}
    <h3 style="margin:8px 0 2px">${esc(n.n)}</h3><div class="muted">${esc(n.t.map(label).join(", "))}</div>
    <div class="fields">${out.columns.filter((c) => fm[c.field] && items(fm[c.field]).length).map((c) => `<span class="k">${esc(c.label)}</span><span>${items(fm[c.field]).map((v) => {
      const shown = v.replace(/^\[\[|\]\]$/g, "").split("|").pop();
      return c.kind === "link" || c.kind === "enum" ? `<a class="ph" data-nf="${esc(c.field)}" data-nv="${esc(shown)}">${esc(shown)}</a>` : esc(shown);
    }).join(", ")}</span>`).join("")}</div>
    ${first ? `<p>${first}</p>` : ""}<p><a class="chip" href="${hrefOf(bsel)}">Open note</a></p>
    ${like.length ? `<h4>MORE LIKE THIS</h4>${like.map(([j, shared]) => `<a class="like" data-like="${j}">${esc(notes[j].n)}<br><span class="muted">${esc(shared.map((s) => "same " + label(s).toLowerCase()).join(", "))}</span></a>`).join("")}` : ""}</div>`;
  $("#right").querySelectorAll("[data-nf]").forEach((a) => (a.onclick = () => { badd(a.dataset.nf, a.dataset.nv); brender(); }));
  $("#right").querySelectorAll("[data-like]").forEach((a) => (a.onclick = () => { bsel = +a.dataset.like; bpick = new Set([bsel]); brender(); }));
}
// A view name not yet used: "name", else "name 2", "name 3"...
function freeName(views, name) {
  const used = new Set([...views, ...(site.views || [])].map((v) => v.name));
  if (!used.has(name)) return name;
  for (let k = 2; ; k++) if (!used.has(`${name} ${k}`)) return `${name} ${k}`;
}
// Saved views: the vault's own (read only here, Clone makes an editable copy) and the ones saved
// in this browser.
function bviews() {
  const el = $("#bviews");
  if (!el) return;
  const mine = webViews(), vault = site.views || [];
  el.innerHTML = (vault.length || mine.length) ? [
    ...vault.map((v, k) => `<div class="f"><a data-vv="${k}" title="${esc(v.query)}">${esc(v.name)}</a>
      <span class="acts"><a data-vcl="${k}" title="Copy into your own views to change it">Clone</a></span></div>`),
    ...mine.map((v, k) => `<div class="f"><a data-mv="${k}" title="${esc(v.query || v.q || "")}">${esc(v.name)}</a>
      <span class="acts"><a data-upd="${k}" title="Replace with the current view">Update</a> <a data-ren="${k}">Rename</a> <a data-cln="${k}">Clone</a> <a data-del="${k}">×</a></span></div>`),
  ].join("") : `<span class="muted">No saved views.</span>`;
  const load = (v) => { bstate = { traits: [], filters: [], search: "", query: "", mode: bstate.mode, ...(v.state || { query: v.query || v.q || "" }) }; $("#bname").value = bstate.search; $("#bqin").value = bstate.query; bopen = null; brender(); };
  el.querySelectorAll("[data-vv]").forEach((a) => (a.onclick = () => load(vault[+a.dataset.vv])));
  el.querySelectorAll("[data-mv]").forEach((a) => (a.onclick = () => load(mine[+a.dataset.mv])));
  const save = () => { localStorage.setItem("lw.views", JSON.stringify(mine)); savedViews(); bviews(); };
  el.querySelectorAll("[data-upd]").forEach((a) => (a.onclick = () => { const v = mine[+a.dataset.upd]; v.state = JSON.parse(JSON.stringify(bstate)); v.query = brun().query; save(); toast(`Updated “${v.name}”.`); }));
  el.querySelectorAll("[data-ren]").forEach((a) => (a.onclick = () => { const v = mine[+a.dataset.ren]; const n = prompt("Rename view", v.name); if (n && n.trim() && n.trim() !== v.name) { v.name = freeName(mine, n.trim()); save(); } }));
  el.querySelectorAll("[data-cln]").forEach((a) => (a.onclick = () => { const k = +a.dataset.cln; mine.splice(k + 1, 0, { ...JSON.parse(JSON.stringify(mine[k])), name: freeName(mine, mine[k].name + " copy") }); save(); }));
  el.querySelectorAll("[data-vcl]").forEach((a) => (a.onclick = () => { const v = vault[+a.dataset.vcl]; mine.push({ ...JSON.parse(JSON.stringify(v)), name: freeName(mine, v.name + " copy") }); save(); }));
  el.querySelectorAll("[data-del]").forEach((a) => (a.onclick = () => {
    const k = +a.dataset.del, gone = mine.splice(k, 1)[0]; save();
    toast(`Deleted “${gone.name}”.`, () => { mine.splice(k, 0, gone); save(); });
  }));
}
// Without WebAssembly: traits and a name search only.
function browseBasic(params) {
  $("#right").innerHTML = "";
  const picked = new Set((params.get("t") || "").split(",").filter(Boolean)), name = params.get("s") || "";
  const list = notes.map((n, i) => i).filter((i) => [...picked].every((t) => notes[i].t.includes(t)) && (!name || notes[i].n.toLowerCase().includes(name.toLowerCase())));
  const traits = [...new Set(notes.flatMap((n) => n.t))].sort();
  const url = (t2, s2) => "#/browse?" + new URLSearchParams(Object.entries({ t: [...t2].join(","), s: s2 }).filter(([, v]) => v)).toString();
  const toggle = (t) => { const s = new Set(picked); s.has(t) ? s.delete(t) : s.add(t); return url(s, name); };
  $("#main").innerHTML = `<div class="browse"><div class="facets">${traits.map((t) => `<a class="f ${picked.has(t) ? "on" : ""}" href="${toggle(t)}">${esc(label(t))}</a>`).join("")}</div>
    <div style="flex:1;min-width:0"><div class="tools"><input id="bname" placeholder="Search names…" value="${esc(name)}"><span class="muted">${list.length} notes</span></div>
    ${list.slice(0, 1000).map((i) => `<a class="row" href="${hrefOf(i)}"><span style="width:260px;flex-shrink:0">${esc(notes[i].n)}</span><span class="t">${esc(notes[i].t.join(", "))}</span></a>`).join("")}</div></div>`;
  $("#bname").onkeydown = (e) => { if (e.key === "Enter") location.hash = url(picked, e.target.value); };
}

// ---------- map ----------
let zoom = 0.25;
// The vault's maps: the world map first, then maps of single places (a city, a district), each
// sitting inside the map that has its place on it.
const allMaps = () => site.maps || (site.map ? [site.map] : []);
const mapOf = (name) => allMaps().findIndex((m) => m.of && m.of.toLowerCase() === String(name).toLowerCase());
const mapTrail = (k) => { const out = []; for (let at = k; at != null && !out.includes(at); at = allMaps()[at].parent) out.unshift(at); return out; };
const mapHref = (k, n) => `#/map?m=${k}${n != null ? "&n=" + encodeURIComponent(address(n)) : ""}`;
// Every note placed on some map.
let placedSet = null;
const placed = () => (placedSet ??= new Set(allMaps().flatMap((m) => Object.keys(m.features).map(resolve)).filter((i) => i != null)));
// Where a note shows on the map: itself when placed, else the first placed note one of the
// fields the types mark `place = true` names (a person at their town, an event at its city), as in the app.
function mapPlace(i) {
  if (placed().has(i)) return i;
  for (const f of site.place_fields) {
    const v = field(notes[i], f);
    if (!v) continue;
    for (const t of items(v)) { const j = resolve(t.replace(/^\[\[|\]\]$/g, "").split("|")[0].split("#")[0], i); if (j != null && placed().has(j)) return j; }
  }
  return null;
}
function showMap(focus, which) {
  $("#right").innerHTML = "";
  const maps = allMaps();
  if (!maps.length) { $("#main").innerHTML = `<p class="muted">This vault has no map.</p>`; return; }
  const asked = focus;
  if (focus != null) focus = mapPlace(focus) ?? focus;
  // Which map: the one asked for, else the most detailed one the note is on, else the world.
  let k = which != null && maps[which] ? which : 0;
  if (which == null && focus != null) {
    const on = maps.map((mm, j) => j).filter((j) => Object.keys(maps[j].features).some((nm) => resolve(nm) === focus));
    if (on.length) k = on.sort((a, b) => mapTrail(b).length - mapTrail(a).length)[0];
  }
  const m = maps[k];
  const [W, H] = m.size;
  const placeColour = { settlement: "#8a3b12", landmark: "#5b3a8a", region: "#2f6b2f", continent: "#1f4e79", range: "#6b5b45", waterway: "#1d6fa5", feature: "#3f7d3f" };
  const pins = Object.entries(m.features).map(([name, f]) => {
    const pts = f.kind === "point" ? [f.at] : f.parts.flat();
    const at = f.kind === "point" ? f.at : f.label ? f.label : [pts.reduce((s, p) => s + p[0], 0) / pts.length, pts.reduce((s, p) => s + p[1], 0) / pts.length];
    const i = resolve(name);
    const t = i == null ? [] : notes[i].t;
    const kind = i == null ? "unwritten" : t.find((x) => placeColour[x]) || "other";
    const inner = mapOf(name);
    return { name, at, i, kind, inner: inner > 0 && inner !== k ? inner : null, point: f.kind === "point", c: placeColour[kind] || "#5a5a5a", rank: f.kind === "point" ? 2 : f.kind === "line" ? 1 : 0 };
  }).sort((a, b) => a.rank - b.rank);
  // The key: each kind's pin and count; click one to show or hide it.
  const KINDS = [["settlement", "Settlements"], ["landmark", "Landmarks"], ["region", "Regions"], ["continent", "Continents"], ["feature", "Forests, deserts…"], ["range", "Mountains"], ["waterway", "Rivers and seas"], ["other", "Other"], ["unwritten", "No note yet"]];
  const hidden = new Set(JSON.parse(localStorage.getItem("lw.mapHidden") || "[]"));
  const counts = {}; for (const p of pins) counts[p.kind] = (counts[p.kind] || 0) + 1;
  const keyHtml = () => `<div class="maphead" title="Show or hide the key">Key ▾</div>` + KINDS.filter(([k]) => counts[k]).map(([k, label]) =>
    `<button class="keyrow ${hidden.has(k) ? "off" : ""}" data-kind="${k}" aria-pressed="${!hidden.has(k)}"><i style="background:${placeColour[k] || "#5a5a5a"};${["settlement", "landmark", "other", "unwritten"].includes(k) ? "" : "border-radius:2px"}"></i><span>${label}</span><b>${counts[k]}</b></button>`).join("");
  const draw = () => {
    const w = W * zoom, h = H * zoom;
    const label = (p) => p.i === focus || (p.point ? zoom >= 0.35 : zoom >= 0.6);
    $("#mapin").style.width = w + "px";
    $("#mapin").innerHTML = `<img src="${m.image}" width="${w}" height="${h}" alt="">` + pins.filter((p) => !hidden.has(p.kind) || (p.i === focus && p.i != null)).map((p) =>
      `<a class="pin ${p.i === focus && p.i != null ? "on" : ""} ${p.inner != null ? "ring" : ""}" ${p.inner != null ? `data-inner="${p.inner}"` : ""} style="left:${p.at[0] * w}px;top:${p.at[1] * h}px" ${p.i != null ? `href="${hrefOf(p.i)}"` : ""} title="${esc(p.name)}"><i style="background:${p.c};${p.point ? "" : "border-radius:2px"}"></i>${label(p) ? `<span>${esc(p.name)}</span>` : ""}</a>`).join("");
    $("#zoomv").textContent = Math.round(zoom * 100) + "%";
  };
  // Where this map sits (world › city › district), and the way into the open note's own map.
  const crumbs = maps.length > 1 ? mapTrail(k).map((j) => j === k ? `<b>${esc(maps[j].name)}</b>` : `<a href="${mapHref(j)}">${esc(maps[j].name)}</a>`).join(" › ") : "";
  const own = focus != null ? mapOf(notes[focus].n) : -1;
  const into = own > 0 && own !== k ? `<a class="chip on" href="${mapHref(own)}">Open ${esc(maps[own].name)}'s map</a>` : "";
  const here = maps.map((mm, j) => j).filter((j) => maps[j].parent === k);
  const inside = here.length ? `<span class="muted">Maps here:</span> ${here.map((j) => `<a href="${mapHref(j)}">${esc(maps[j].name)}</a>`).join(", ")}` : "";
  const standIn = asked != null && focus !== asked ? `<span class="muted">${esc(notes[asked].n)} isn't on the map: shown at</span> <a href="${hrefOf(focus)}">${esc(notes[focus].n)}</a>` : "";
  $("#main").innerHTML = `<div class="tools">${crumbs ? `<span class="crumbs">${crumbs}</span>` : ""}${into}${standIn}<button class="ghost" id="zout">−</button><button class="ghost" id="zin">+</button><button class="ghost" id="zfit">Fit</button><span class="muted" id="zoomv"></span><span class="muted">${pins.length} places</span>${inside}</div><div class="mapbox"><div class="mapwrap" id="mapwrap"><div class="map" id="mapin"></div></div><div class="mapkey" id="mapkey">${keyHtml()}</div></div>`;
  if (narrow.matches && localStorage.getItem("lw.mapKey") !== "open") $("#mapkey").classList.add("shut");
  $("#mapkey").onclick = (e) => {
    if (e.target.closest(".maphead")) {
      const shut = $("#mapkey").classList.toggle("shut");
      if (narrow.matches) localStorage.setItem("lw.mapKey", shut ? "shut" : "open");
      return;
    }
    const b = e.target.closest("[data-kind]"); if (!b) return;
    const k = b.dataset.kind; hidden.has(k) ? hidden.delete(k) : hidden.add(k);
    localStorage.setItem("lw.mapHidden", JSON.stringify([...hidden]));
    $("#mapkey").innerHTML = keyHtml(); draw();
  };
  const wrap = $("#mapwrap");
  // Zoom to z, keeping the map point under (ax, ay) — a position in the view — where it is.
  const rezoom = (z, ax = wrap.clientWidth / 2, ay = wrap.clientHeight / 2) => {
    const fx = (wrap.scrollLeft + ax) / (W * zoom), fy = (wrap.scrollTop + ay) / (H * zoom);
    zoom = Math.min(4, Math.max(0.05, z)); draw();
    wrap.scrollLeft = fx * W * zoom - ax; wrap.scrollTop = fy * H * zoom - ay;
  };
  const fit = () => { zoom = Math.min(wrap.clientWidth / W, wrap.clientHeight / H); draw(); wrap.scrollLeft = 0; wrap.scrollTop = 0; };
  const local = (e) => { const r = wrap.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
  $("#zin").onclick = () => rezoom(zoom * 1.4);
  $("#zout").onclick = () => rezoom(zoom / 1.4);
  $("#zfit").onclick = fit;
  // Wheel zooms about the cursor (pinch arrives as Ctrl + wheel); Shift + wheel scrolls sideways.
  wrap.addEventListener("wheel", (e) => {
    if (e.shiftKey) return;
    e.preventDefault();
    const d = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY;
    rezoom(zoom * Math.pow(e.ctrlKey ? 1.01 : 1.0015, -d), ...local(e));
  }, { passive: false });
  // Drag to pan (mouse or one finger); two fingers pinch to zoom. A drag that moved more than a few
  // pixels doesn't also follow a pin's link.
  let drag = null, moved = 0, pinch = null;
  const touches = new Map();
  const spread = () => { const [a, b] = [...touches.values()]; return [Math.hypot(a[0] - b[0], a[1] - b[1]), (a[0] + b[0]) / 2, (a[1] + b[1]) / 2]; };
  wrap.addEventListener("pointerdown", (e) => {
    // Left, middle or right button: drag to pan.
    if (e.button > 2) return;
    if (e.button === 1) e.preventDefault();
    if (e.pointerType === "touch") {
      touches.set(e.pointerId, local(e));
      if (touches.size === 2) { const [d, x, y] = spread(); pinch = { d, z: zoom, x, y }; drag = null; moved = 99; return; }
    }
    drag = [e.clientX, e.clientY]; moved = 0; wrap.classList.add("grabbing");
  });
  wrap.addEventListener("pointermove", (e) => {
    if (touches.has(e.pointerId)) touches.set(e.pointerId, local(e));
    if (pinch && touches.size === 2) {
      if (!wrap.hasPointerCapture(e.pointerId)) wrap.setPointerCapture(e.pointerId);
      const [d, x, y] = spread();
      // Zoom about the fingers' midpoint, and follow it as it moves.
      rezoom(pinch.z * (d / Math.max(pinch.d, 1)), pinch.x, pinch.y);
      wrap.scrollLeft -= x - pinch.x; wrap.scrollTop -= y - pinch.y;
      pinch.x = x; pinch.y = y; pinch.z = zoom; pinch.d = d;
      return;
    }
    if (!drag) return;
    const dx = e.clientX - drag[0], dy = e.clientY - drag[1];
    moved += Math.abs(dx) + Math.abs(dy); drag = [e.clientX, e.clientY];
    if (moved > 4) {
      if (!wrap.hasPointerCapture(e.pointerId)) wrap.setPointerCapture(e.pointerId);
      wrap.scrollLeft -= dx; wrap.scrollTop -= dy;
    }
  });
  const stop = (e) => {
    touches.delete(e.pointerId);
    if (touches.size < 2) pinch = null;
    drag = null; wrap.classList.remove("grabbing");
  };
  wrap.addEventListener("pointerup", stop);
  wrap.addEventListener("pointercancel", stop);
  wrap.addEventListener("click", (e) => { if (moved > 4) { e.preventDefault(); e.stopPropagation(); } }, true);
  wrap.addEventListener("dragstart", (e) => e.preventDefault());
  // Right-drag pans, so the browser's menu stays out of the map.
  wrap.addEventListener("contextmenu", (e) => e.preventDefault());
  // Double-click a ringed place to go into its own map; anywhere else zooms in.
  wrap.addEventListener("dblclick", (e) => {
    e.preventDefault();
    const pin = e.target.closest("[data-inner]");
    if (pin) { location.hash = mapHref(+pin.dataset.inner); return; }
    rezoom(zoom * 2, ...local(e));
  });
  // Keys: + and − zoom, 0 fits, arrows pan.
  wrap.tabIndex = 0;
  wrap.addEventListener("keydown", (e) => {
    const k = e.key, step = 120;
    if (k === "+" || k === "=") rezoom(zoom * 1.25);
    else if (k === "-" || k === "_") rezoom(zoom / 1.25);
    else if (k === "0") fit();
    else if (k === "ArrowLeft") wrap.scrollLeft -= step;
    else if (k === "ArrowRight") wrap.scrollLeft += step;
    else if (k === "ArrowUp") wrap.scrollTop -= step;
    else if (k === "ArrowDown") wrap.scrollTop += step;
    else return;
    e.preventDefault();
  });
  draw();
  const f = pins.find((p) => p.i === focus && focus != null);
  // On a phone the whole map is a better start than one corner of it.
  if (!f && narrow.matches && !showMap.seen) {
    // Fill the height and start in the middle: a tall phone shows a strip of the world to pan along.
    showMap.seen = true; zoom = Math.max(wrap.clientWidth / W, wrap.clientHeight / H); draw();
    wrap.scrollLeft = (W * zoom - wrap.clientWidth) / 2; wrap.scrollTop = 0;
  }
  // A map just switched to starts fitted to the view.
  if (showMap.last !== undefined && showMap.last !== k && !f) fit();
  showMap.last = k;
  if (f) { wrap.scrollLeft = f.at[0] * W * zoom - wrap.clientWidth / 2; wrap.scrollTop = f.at[1] * H * zoom - wrap.clientHeight / 2; }
}

// ---------- timeline ----------
function year(n, keys) {
  for (const k of keys) { const v = field(n, k); if (v != null && /^-?\d+$/.test(unq(v))) return +unq(v); }
  return null;
}
function showTimelineList(params) {
  $("#right").innerHTML = "";
  const only = new Set((params.get("tag") || "").split(",").filter(Boolean));
  const START = ["start", "date", "year", "aat-event-start-date"], END = ["end", "aat-event-end-date"];
  const eras = [], events = [];
  notes.forEach((n, i) => {
    const isEra = n.t.includes("era"), isEvent = n.t.includes("event"), s = year(n, START);
    if (!isEra && !isEvent && s == null) return;
    const e = { i, s, e: year(n, END), tags: items(field(n, "timelines") || "") };
    if (isEra) eras.push({ ...e, list: [] });
    else { const era = /\[\[([^\]|#]+)/.exec(field(n, "era") || ""); e.era = era ? resolve(era[1]) : null; events.push(e); }
  });
  const ord = (s) => { const k = ["first", "second", "third", "fourth", "fifth", "sixth"].findIndex((w) => s.toLowerCase().includes(w)); return k < 0 ? 99 : k; };
  eras.sort((a, b) => ord(notes[a.i].n) - ord(notes[b.i].n) || (a.s ?? 0) - (b.s ?? 0));
  const loose = [];
  for (const e of events) {
    let home = eras.find((x) => x.i === e.era) || (e.s != null && eras.find((x) => x.s != null && x.s <= e.s && (x.e == null || e.s <= x.e)));
    (home ? home.list : loose).push(e);
  }
  const key = (a, b) => (a.s == null) - (b.s == null) || (a.s ?? 0) - (b.s ?? 0) || notes[a.i].n.localeCompare(notes[b.i].n);
  const tags = {};
  events.forEach((e) => e.tags.forEach((t) => (tags[t] = (tags[t] || 0) + 1)));
  const keep = (e) => !only.size || e.tags.some((t) => only.has(t));
  const span = (e) => (e.s == null ? "—" : e.e != null && e.e !== e.s ? `${e.s}–${e.e}` : `${e.s}`);
  const link = (t) => { const s = new Set(only); s.has(t) ? s.delete(t) : s.add(t); return "#/timeline" + (s.size ? "?tag=" + [...s].join(",") : ""); };
  const row = (e) => `<a class="row" href="${hrefOf(e.i)}"><span class="y">${span(e)}</span><span style="flex:1">${esc(notes[e.i].n)}</span><span class="muted">${esc(e.tags.join(", "))}</span></a>`;
  let html = `<div class="tools">${Object.keys(tags).sort().map((t) => `<a class="chip ${only.has(t) ? "on" : ""}" href="${link(t)}">${esc(t)} ${tags[t]}</a>`).join("")}</div>`;
  for (const era of eras) {
    const list = era.list.filter(keep).sort(key);
    if (!list.length && only.size) continue;
    html += `<a class="era row" href="${hrefOf(era.i)}">${esc(notes[era.i].n)} <span class="muted">${era.s != null ? span(era) : "years not set"} · ${list.length} events</span></a>` + list.map(row).join("");
  }
  const rest = loose.filter(keep).sort(key);
  if (rest.length) html += `<div class="era muted">In no age yet</div>` + rest.map(row).join("");
  $("#main").innerHTML = html;
}

// The strip: ages as bands, dated notes in lanes, laid out by the core (WebAssembly). Wheel zooms,
// drag pans, click a mark to read the note. Read-only: dates are changed in the app or the CLI.
let tlView = null;
function showTimeline(params) {
  if (!wasm || !wasm.timeline) return showTimelineList(params);
  let tl;
  try { tl = JSON.parse(wasm.timeline(site.calendar || "")); } catch (e) { console.warn(e); return showTimelineList(params); }
  $("#right").innerHTML = "";
  // Narrowed by a query (the content browser's syntax), as the app's strip is: the browser's
  // "Show on timeline" hands its query here, and "Show in browser" hands it back.
  const q = (params.get("q") || "").trim();
  let qerr = "";
  if (q) {
    try { const keep = new Set(wasm.query(q)); tl.marks = tl.marks.filter((m) => keep.has(m.note)); }
    catch (e) { qerr = String(e.message || e); }
  }
  const mode = params.get("lanes") || "tag";
  const OTHER = "Other";
  const keysOf = (m) => {
    if (mode === "kind") return [m.kind === "event" ? "Events" : m.kind === "life" ? "People" : (m.trait || OTHER)];
    if (mode === "place") return [m.place || OTHER];
    if (mode === "group") return [m.group || OTHER];
    if (mode === "one") return ["Everything"];
    return m.tags.length ? m.tags : [OTHER];
  };
  const lanes = new Map();
  for (const m of tl.marks) for (const k of keysOf(m)) { if (!lanes.has(k)) lanes.set(k, []); lanes.get(k).push(m); }
  const names = [...lanes.keys()].sort((a, b) => (a === OTHER) - (b === OTHER) || lanes.get(b).length - lanes.get(a).length || a.localeCompare(b));
  const modes = [["tag", "Tag"], ["kind", "Kind"], ["place", "Place"], ["group", "Group"], ["one", "One lane"]];
  const loose = tl.loose.map((l) => `<a class="chip" href="${href(l.name)}" title="${esc(l.reason)}">${esc(l.name)}</a>`).join("");
  const qs = q ? "&q=" + encodeURIComponent(q) : "";
  $("#main").innerHTML = `<div class="tools">Lanes ${modes.map(([k, l]) => `<a class="chip ${k === mode ? "on" : ""}" href="#/timeline?lanes=${k}${qs}">${l}</a>`).join("")}
    <a class="chip" href="#/timeline?lanes=${mode}&list=1">As a list</a> <span class="muted">${tl.marks.length} on the strip · wheel zooms, drag pans</span></div>
    <div class="tools"><input id="tlq" placeholder="Narrow with a query: event && status == canon" value="${esc(q)}">${q ? `<a class="chip" href="#/browse?q=${encodeURIComponent(q)}">Show in browser</a><a class="chip" href="#/timeline?lanes=${mode}">Clear</a>` : ""}${qerr ? `<span class="err">${esc(qerr)}</span>` : ""}</div>
    <div id="tl" class="tl"><svg id="tl-svg"></svg><div id="tl-tip" class="tl-tip" hidden></div></div>
    ${loose ? `<div class="tools"><span class="muted">Undated:</span> ${loose}</div>` : ""}`;
  $("#tlq").onchange = (e) => { const v = e.target.value.trim(); location.hash = `#/timeline?lanes=${mode}${v ? "&q=" + encodeURIComponent(v) : ""}`; };
  if (params.get("list")) return showTimelineList(params);
  const wrap = $("#tl"), svg = $("#tl-svg"), tip = $("#tl-tip");
  const LEFT = 140, BAND = 28, SCALE = 20, ROW = 20, PAD = 6;
  const span = Math.max(tl.u1 - tl.u0, 1);
  if (!tlView || tlView.key !== span) tlView = { key: span, ppu: null, left: null };
  const fit = () => { const w = wrap.clientWidth - LEFT; tlView.ppu = (w * 0.94) / span; tlView.left = tl.u0 - span * 0.03; };
  if (tlView.ppu == null) fit();
  const world = (y) => {
    const a = tl.ages.find((a) => !a.vague && a.start != null && a.end != null && Math.floor(y) >= a.start && Math.floor(y) <= a.end);
    if (!a) return String(Math.round(y));
    const n = a.numbering === "age" ? Math.floor(y) - a.start + 1 : Math.floor(y);
    return a.tag ? `${a.tag} ${n}` : String(n);
  };
  const hue = [30, 210, 120, 280, 0, 160];
  const NS = "http://www.w3.org/2000/svg";
  const el = (tag, attrs, text) => { const e = document.createElementNS(NS, tag); for (const k in attrs) e.setAttribute(k, attrs[k]); if (text != null) e.textContent = text; return e; };
  function draw() {
    const W = wrap.clientWidth, w = W - LEFT, ppu = tlView.ppu, left = tlView.left;
    const x = (u) => LEFT + (u - left) * ppu;
    svg.innerHTML = "";
    const defs = el("defs", {});
    defs.innerHTML = `<pattern id="tl-hatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="8" height="8" fill="transparent"/><line x1="0" y1="0" x2="0" y2="8" stroke="currentColor" stroke-opacity="0.25" stroke-width="2"/></pattern>
      <linearGradient id="tl-soft"><stop offset="0" stop-color="#fff" stop-opacity="0.05"/><stop offset="0.5" stop-color="#fff" stop-opacity="0.6"/><stop offset="1" stop-color="#fff" stop-opacity="0.05"/></linearGradient>
      <mask id="tl-softmask" maskContentUnits="objectBoundingBox"><rect width="1" height="1" fill="url(#tl-soft)"/></mask>`;
    svg.appendChild(defs);
    // Lanes first, to know the height.
    let y = BAND + SCALE;
    tip.hidden = true;
    const body = el("g", {}), heads = el("g", {});
    const on = new Set(tl.marks.map((m) => m.note));
    for (const k of names) {
      const list = lanes.get(k);
      const rows = [];
      const items = [];
      for (const m of [...list].sort((a, b) => a.u0 - b.u0)) {
        const par = m.parent != null && list.find((p) => p.note === m.parent);
        if (par && (par.u1 - par.u0) * ppu < 140) continue;
        const x0 = x(m.u0), x1 = Math.max(x(m.u1), x0);
        const point = x1 - x0 < 6, lw = m.name.length * 6.4 + 10;
        const end = point ? x0 + 8 + lw : Math.max(x1, x0 + lw);
        if (end < LEFT - 20 || x0 > W + 20) continue;
        const start = point ? x0 - 6 : x0;
        let r = rows.findIndex((last) => last + 6 < start);
        if (r < 0) { rows.push(0); r = rows.length - 1; }
        rows[r] = end;
        items.push({ m, x0, x1, point, r });
      }
      const h = Math.max(rows.length, 1) * ROW + PAD * 2;
      heads.appendChild(el("rect", { x: 0, y, width: LEFT, height: h, class: "tl-lane-head" }));
      heads.appendChild(el("text", { x: 8, y: y + 15, class: "tl-lane-name" }, `${k}  ${list.length}`));
      body.appendChild(el("line", { x1: 0, x2: W, y1: y + h, y2: y + h, class: "tl-rule" }));
      for (const it of items) {
        const { m } = it, top = y + PAD + it.r * ROW, c = colour(m.trait);
        const a = el("a", { href: href(m.name), class: "tl-mark" });
        const soft = m.start.how === "around" || m.start.how === "age" || (m.end && (m.end.how === "around" || m.end.how === "age"));
        if (it.point) {
          a.appendChild(el("circle", { cx: it.x0, cy: top + 8, r: 5, fill: m.start.how === "order" ? "none" : c, stroke: c, "stroke-width": 2 }));
          a.appendChild(el("text", { x: it.x0 + 9, y: top + 12, class: "tl-label" }, m.name));
        } else {
          const bh = m.kind === "life" ? 3 : m.kind === "span" ? 4 : 6;
          a.appendChild(el("rect", { x: it.x0, y: top + 12, width: it.x1 - it.x0, height: bh, rx: bh / 2, fill: c, "fill-opacity": m.kind === "span" ? 0.4 : 1, mask: soft ? "url(#tl-softmask)" : "" }));
          a.appendChild(el("text", { x: Math.max(it.x0, LEFT + 2), y: top + 9, class: "tl-label" }, m.name));
        }
        for (const g of m.accounts || []) {
          const gx = x(g.start.u0), gw = Math.max(x(g.end ? g.end.u1 : g.start.u1) - gx, 10);
          a.appendChild(el("rect", { x: gx - (gw <= 10 ? 5 : 0), y: top + 3, width: gw, height: 10, rx: 5, class: "tl-ghost", stroke: c }));
        }
        const lines = [m.end ? `${m.start.text} – ${m.end.text}` : m.start.text];
        ({ around: "roughly", age: "somewhere in the age", order: "order only: this age keeps no years", relative: "placed from another note" })[m.start.how] && lines.push(({ around: "roughly", age: "somewhere in the age", order: "order only: this age keeps no years", relative: "placed from another note" })[m.start.how]);
        if (m.start.age != null) lines.push(tl.ages[m.start.age].name);
        for (const g of m.accounts || []) lines.push(`${g.teller} tells it: ${g.start.text}`);
        if (m.tags.length) lines.push(m.tags.join(", "));
        a.addEventListener("mousemove", (e) => { tip.hidden = false; tip.innerHTML = `<b>${esc(m.name)}</b>` + lines.map((l) => `<div class="muted">${esc(l)}</div>`).join(""); const r = wrap.getBoundingClientRect(); tip.style.left = e.clientX - r.left + 14 + "px"; tip.style.top = e.clientY - r.top + 14 + "px"; });
        a.addEventListener("mouseleave", () => (tip.hidden = true));
        body.appendChild(a);
      }
      y += h;
    }
    const H = Math.max(y + 10, 200);
    svg.setAttribute("width", W);
    svg.setAttribute("height", H);
    // Ages and the scale.
    const top = el("g", {});
    tl.ages.forEach((a, k) => {
      const x0 = x(a.u0), x1 = x(a.u1);
      if (x1 < LEFT || x0 > W) return;
      const fill = `hsl(${hue[k % hue.length]} 35% 32%)`;
      top.appendChild(el("rect", { x: x0, y: 0, width: Math.max(x1 - x0, 2), height: BAND - 2, fill }));
      if (a.vague) {
        top.appendChild(el("rect", { x: x0, y: 0, width: Math.max(x1 - x0, 2), height: BAND - 2, fill: "url(#tl-hatch)", style: "color:#fff" }));
        body.insertBefore(el("rect", { x: x0, y: BAND + SCALE, width: Math.max(x1 - x0, 2), height: H, fill: "url(#tl-hatch)", class: "tl-vague" }), body.firstChild);
      }
      const t = el("a", { href: a.note != null ? hrefOf(a.note) : "#/timeline" });
      const label = a.vague ? `${a.name} · order only` : a.name;
      const room = Math.floor((Math.min(x1, W) - Math.max(x0, LEFT) - 14) / 7.5);
      if (room >= 3) {
        t.appendChild(el("text", { x: Math.max(x0, LEFT) + 8, y: 19, class: "tl-age" }, label.length > room ? label.slice(0, room - 1) + "…" : label));
        top.appendChild(t);
      }
    });
    const raw = 90 / ppu, mag = 10 ** Math.floor(Math.log10(raw)), n = raw / mag;
    const step = (n < 1.5 ? 1 : n < 3.5 ? 2 : n < 7.5 ? 5 : 10) * mag;
    const loU = left, hiU = left + w / ppu;
    for (const s of tl.axis) {
      const y0 = s.y0 + (Math.max(loU, s.u0) - s.u0), y1 = s.y0 + (Math.min(hiU, s.u1) - s.u0);
      for (let yy = Math.ceil(y0 / step) * step, c = 0; yy <= y1 && c < 400; yy += step, c++) {
        const tx = x(s.u0 + (yy - s.y0));
        top.appendChild(el("line", { x1: tx, x2: tx, y1: BAND, y2: H, class: "tl-tick" }));
        top.appendChild(el("text", { x: tx + 3, y: BAND + 14, class: "tl-scale" }, world(yy)));
      }
    }
    for (const p of tl.present || []) {
      const px = x(p.pos.u0);
      top.appendChild(el("line", { x1: px, x2: px, y1: BAND, y2: H, class: "tl-now" }));
      top.appendChild(el("text", { x: px + 3, y: BAND + 14, class: "tl-now-label" }, `${p.label} · ${p.pos.text}`));
    }
    svg.appendChild(top);
    svg.appendChild(body);
    svg.appendChild(heads);
    svg.appendChild(el("rect", { x: 0, y: 0, width: LEFT, height: BAND + SCALE, class: "tl-corner" }));
  }
  draw();
  wrap.onwheel = (e) => {
    e.preventDefault();
    const r = wrap.getBoundingClientRect();
    const mx = e.clientX - r.left - LEFT;
    if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) { tlView.left += (e.deltaX || e.deltaY) / tlView.ppu; draw(); return; }
    const u = tlView.left + mx / tlView.ppu;
    tlView.ppu = Math.min(Math.max(tlView.ppu * Math.pow(1.0015, -e.deltaY), (w0() * 0.2) / span), 400);
    tlView.left = u - mx / tlView.ppu;
    draw();
  };
  const w0 = () => wrap.clientWidth - LEFT;
  let drag = null;
  wrap.onmousedown = (e) => { drag = { x: e.clientX, moved: 0 }; };
  window.onmousemove = (e) => { if (!drag) return; const dx = e.clientX - drag.x; drag.moved += Math.abs(dx); drag.x = e.clientX; tlView.left -= dx / tlView.ppu; draw(); };
  window.onmouseup = () => { const d = drag; drag = null; if (d && d.moved > 4) { const stop = (ev) => { ev.preventDefault(); ev.stopPropagation(); wrap.removeEventListener("click", stop, true); }; wrap.addEventListener("click", stop, true); } };
  window.onresize = () => $("#tl") && draw();
}

// ---------- calendar ----------
// The world's own calendar (the calendar plugin's model, as WebAssembly): a month of weekdays,
// festivals, moon phases and the notes dated to each day, or a year of months. Only when the
// vault's calendar file has months.
const hasCalendar = () => !!(wasm && wasm.calendar && /\[\[month\]\]/.test(site.calendar || ""));
function calendarDay(i) {
  if (!hasCalendar()) return null;
  try { return wasm.calendar_day_of(site.calendar, i) || null; } catch (e) { return null; }
}
function showCalendar(params) {
  $("#right").innerHTML = "";
  if (!hasCalendar()) {
    $("#main").innerHTML = `<div class="note"><h1>Calendar</h1><p class="muted">This world's calendar has no months yet.</p></div>`;
    return;
  }
  const year = params.get("y") != null ? +params.get("y") : undefined;
  const month = params.get("m") != null ? +params.get("m") : undefined;
  const whole = params.get("view") === "year";
  let c;
  try { c = JSON.parse(wasm.calendar(site.calendar, year, month, whole)); } catch (e) { $("#main").innerHTML = `<p class="err">The calendar file has a problem: ${esc(e.message || e)}</p>`; return; }
  const link = (y, m, view) => `#/calendar?y=${y}${m != null ? "&m=" + m : ""}${view ? "&view=" + view : ""}`;
  const today = `<a class="chip" href="${link(c.start[0], c.start[1])}">Start</a>`;
  if (whole) {
    $("#main").innerHTML = `<div class="tools"><a class="chip" href="${link(c.year - 1, null, "year")}" aria-label="The year before">‹</a><b class="cal-title">${esc(c.year_text)}</b><a class="chip" href="${link(c.year + 1, null, "year")}" aria-label="The year after">›</a>
      <span style="margin-left:auto"></span>${today}<a class="chip" href="${link(c.year, month ?? 0)}">Month</a><a class="chip on">Year</a></div>
      <p class="muted">${c.year_days} days in a year. Pick a month to open it.</p>
      <div class="cal-year">${c.months.map((m, k) => `<a class="cal-mo ${m.today ? "today" : ""}" href="${link(c.year, k)}"><div><b>${esc(m.name)}</b><span class="muted">${m.days} days</span></div>
        ${m.festivals.map((f) => `<div class="cal-fest">${f.day} ${esc(f.name)}</div>`).join("")}${m.dated ? `<div class="cal-dated">${m.dated} dated note${m.dated === 1 ? "" : "s"}</div>` : ""}</a>`).join("")}</div>`;
    return;
  }
  const n = c.months.length;
  const step = (by) => { const k = c.year * n + c.month + by; return link(Math.floor(k / n), ((k % n) + n) % n); };
  const cols = c.weekdays.length || 10;
  const one = c.days.length && c.days[0].moons.length === 1;
  const cells = Array(c.weekdays.length ? c.lead : 0).fill(`<div class="cal-day empty"></div>`).concat(c.days.map((d) => `<div class="cal-day ${d.today ? "today" : ""}">
      <div class="cal-num"><b>${d.day}</b><span class="cal-moons">${d.moons.filter((m) => one || m.phase === "new" || m.phase === "full").map((m) => `<span title="${esc(m.moon + ": " + m.phase)}">${esc(m.glyph)}</span>`).join("")}</span></div>
      ${d.festivals.map((f) => `<div class="cal-fest">${esc(f)}</div>`).join("")}
      ${d.notes.map((j) => `<a href="${hrefOf(j)}">${esc(notes[j].n)}</a>`).join("")}</div>`));
  $("#main").innerHTML = `<div class="tools"><a class="chip" href="${step(-1)}" aria-label="The month before">‹</a><b class="cal-title">${esc(c.name)} · ${esc(c.year_text)}</b><a class="chip" href="${step(1)}" aria-label="The month after">›</a>
    <span style="margin-left:auto"></span>${today}<a class="chip on">Month</a><a class="chip" href="${link(c.year, c.month, "year")}">Year</a></div>
    <div class="cal-grid" style="--cols:${cols}">${c.weekdays.map((w) => `<div class="cal-wd">${esc(w)}</div>`).join("")}${cells.join("")}</div>
    ${c.days[0] ? c.days[0].moons.map((m) => `<p class="muted">${esc(m.moon)}: ${esc(m.phase)} on the 1st</p>`).join("") : ""}`;
}

// ---------- graph ----------
function showGraph(c) {
  showNoteSide(c);
  const near = [...new Set([...notes[c].o, ...backlinks[c]])].filter((j) => j !== c);
  const first = (j) => notes[j].t[0] || "note";
  near.sort((a, b) => first(a).localeCompare(first(b)) || notes[a].n.localeCompare(notes[b].n));
  const W = 900, H = 640, r = Math.min(W, H) * 0.38;
  const groups = new Set(near.map(first)).size, gap = groups > 1 ? 0.35 : 0;
  const step = (Math.PI * 2 - gap * groups) / Math.max(near.length, 1);
  let a = -Math.PI / 2, last = null, svg = "";
  const nodes = near.map((j) => {
    if (last && last !== first(j)) a += gap;
    last = first(j); a += step / 2;
    const p = { j, x: W / 2 + r * Math.cos(a), y: H / 2 + r * Math.sin(a), left: Math.cos(a) < 0 };
    a += step / 2; return p;
  });
  for (const p of nodes) svg += `<line x1="${W / 2}" y1="${H / 2}" x2="${p.x}" y2="${p.y}" stroke="#55555f"/>`;
  for (const p of nodes) svg += `<a href="${hrefOf(p.j)}"><circle cx="${p.x}" cy="${p.y}" r="5" fill="${colour(first(p.j))}"/><text x="${p.x + (p.left ? -9 : 9)}" y="${p.y + 4}" text-anchor="${p.left ? "end" : "start"}">${esc(notes[p.j].n)}</text></a>`;
  svg += `<circle cx="${W / 2}" cy="${H / 2}" r="9" fill="${colour(first(c))}" stroke="#fff" stroke-width="2"/><text x="${W / 2 + 14}" y="${H / 2 + 5}" style="font-size:16px;font-weight:700">${esc(notes[c].n)}</text>`;
  $("#main").innerHTML = `<div class="tools"><a class="chip" href="${hrefOf(c)}">Back to the note</a><span class="muted">${near.length} linked</span></div><svg class="graph" viewBox="0 0 ${W} ${H}">${svg}</svg>` + groupedLinks(near);
}
// The graph's neighbours as a list by trait: readable however many there are, and on a phone.
function groupedLinks(near) {
  const groups = new Map();
  for (const j of near) { const t = notes[j].t[0] || "note"; if (!groups.has(t)) groups.set(t, []); groups.get(t).push(j); }
  return `<div class="glist">` + [...groups].map(([t, list]) => `<section><h4 style="color:${colour(t)}">${esc(label(t))} <span class="muted">${list.length}</span></h4>${list.map((j) => `<a href="${hrefOf(j)}">${esc(notes[j].n)}</a>`).join("")}</section>`).join("") + `</div>`;
}
function showNoteSide(i) {
  $("#right").innerHTML = `<div class="side"><h4>TRAITS</h4>${notes[i].t.map((t) => `<span style="color:${colour(t)}">${esc(t)}</span>`).join("<br>")}</div>`;
}

// ---------- editing on GitHub ----------
const repo = () => ({ repo: localStorage.getItem("lw.repo") || site.repo || "", branch: localStorage.getItem("lw.branch") || site.branch || "master", token: localStorage.getItem("lw.token") || "" });
const b64decode = (s) => new TextDecoder().decode(Uint8Array.from(atob(s.replace(/\n/g, "")), (c) => c.charCodeAt(0)));
const b64encode = (s) => { const b = new TextEncoder().encode(s); let out = ""; for (let i = 0; i < b.length; i += 0x8000) out += String.fromCharCode(...b.subarray(i, i + 0x8000)); return btoa(out); };
async function gh(path, opts = {}) {
  const { token } = repo();
  const r = await fetch("https://api.github.com/" + path, { ...opts, headers: { Accept: "application/vnd.github+json", ...(token ? { Authorization: "Bearer " + token } : {}), ...(opts.headers || {}) } });
  if (!r.ok) throw new Error(`${r.status} ${(await r.json().catch(() => ({}))).message || r.statusText}`);
  return r.json();
}
function setup() {
  const d = $("#setup"), f = d.querySelector("form"), cur = repo();
  f.repo.value = cur.repo; f.branch.value = cur.branch; f.token.value = cur.token;
  d.onclose = () => {
    if (d.returnValue === "forget") { localStorage.removeItem("lw.token"); toast("Token forgotten."); return; }
    if (d.returnValue !== "save") return;
    localStorage.setItem("lw.repo", f.repo.value.trim()); localStorage.setItem("lw.branch", f.branch.value.trim() || "master");
    if (f.token.value.trim()) localStorage.setItem("lw.token", f.token.value.trim());
    toast("Saved. Notes now have an Edit button."); route();
  };
  d.showModal();
}
async function edit(i) {
  const n = notes[i], cfg = repo();
  if (!cfg.token) { setup(); return; }
  const path = (site.folder ?? "docs/") + n.p;
  $("#right").innerHTML = "";
  $("#main").innerHTML = `<p class="muted">Loading ${esc(path)} from ${esc(cfg.repo)}…</p>`;
  let file;
  try { file = await gh(`repos/${cfg.repo}/contents/${path.split("/").map(encodeURIComponent).join("/")}?ref=${encodeURIComponent(cfg.branch)}`); }
  catch (e) { $("#main").innerHTML = `<p style="color:var(--missing)">Couldn't load the note: ${esc(e.message)}</p>`; return; }
  const text = b64decode(file.content);
  $("#main").innerHTML = `<div class="tools"><strong>${esc(n.n)}</strong><input id="msg" value="edit(${esc(n.n)}): from Lorewright web"><button id="save">Save to GitHub</button><a class="chip" href="${hrefOf(i)}">Cancel</a></div>
    <div class="editor"><div class="flip"><a class="chip on" data-flip="write">Write</a><a class="chip" data-flip="preview">Preview</a></div><textarea id="src" spellcheck="true"></textarea><div class="note" id="pv"></div></div>`;
  document.querySelectorAll("[data-flip]").forEach((a) => (a.onclick = () => {
    $(".editor").classList.toggle("preview", a.dataset.flip === "preview");
    document.querySelectorAll("[data-flip]").forEach((b) => b.classList.toggle("on", b === a));
  }));
  const src = $("#src"); src.value = text;
  const preview = () => {
    const body = src.value.replace(/^---\n[\s\S]*?\n---\n?/, "");
    $("#pv").innerHTML = wasm ? wasm.render(body) : `<pre>${esc(body)}</pre>`;
  };
  src.oninput = preview; preview();
  $("#save").onclick = async () => {
    $("#save").disabled = true;
    try {
      await gh(`repos/${cfg.repo}/contents/${path.split("/").map(encodeURIComponent).join("/")}`, { method: "PUT", body: JSON.stringify({ message: $("#msg").value, content: b64encode(src.value), sha: file.sha, branch: cfg.branch }) });
      const m = /^---\n([\s\S]*?)\n---\n?/.exec(src.value);
      n.fm = m ? m[1] : ""; n._f = null; n.h = $("#pv").innerHTML;
      toast("Saved to GitHub. The site picks it up on its next build.");
      location.hash = hrefOf(i);
    } catch (e) { toast("Not saved: " + e.message); $("#save").disabled = false; }
  };
}

function toast(msg, undo) {
  const t = $("#toast"); t.textContent = msg; t.hidden = false;
  if (undo) {
    const a = document.createElement("a"); a.textContent = " Undo"; a.style.cursor = "pointer";
    a.onclick = () => { t.hidden = true; undo(); }; t.append(a);
  }
  clearTimeout(toast.t); toast.t = setTimeout(() => (t.hidden = true), undo ? 8000 : 4000);
}

// ---------- sidebars ----------
// Wide screens: each sidebar sits beside the page and can be hidden (remembered). Narrow screens
// (phones, portrait, thin windows): they slide in over the page and close again when you pick
// something.
const narrow = window.matchMedia("(max-width: 900px)");
function sidebars() {
  const body = document.body, left = $("#tleft"), right = $("#tright"), scrim = $("#scrim");
  const hidden = (side) => localStorage.getItem("lw.hide." + side) === "1";
  const sync = () => {
    const wide = !narrow.matches, empty = !$("#right").childElementCount;
    if (empty) body.classList.remove("open-right");
    body.classList.toggle("hide-left", wide && hidden("left"));
    body.classList.toggle("hide-right", wide && hidden("right"));
    if (wide) body.classList.remove("open-left", "open-right");
    scrim.hidden = !(body.classList.contains("open-left") || body.classList.contains("open-right"));
    left.setAttribute("aria-pressed", String(wide ? !hidden("left") : body.classList.contains("open-left")));
    right.setAttribute("aria-pressed", String(!empty && (wide ? !hidden("right") : body.classList.contains("open-right"))));
    right.disabled = empty;
  };
  const toggle = (side) => {
    if (narrow.matches) {
      const open = !body.classList.contains("open-" + side);
      body.classList.remove("open-left", "open-right");
      body.classList.toggle("open-" + side, open);
    } else localStorage.setItem("lw.hide." + side, hidden(side) ? "0" : "1");
    sync();
  };
  sidebars.close = () => { body.classList.remove("open-left", "open-right"); sync(); };
  sidebars.open = (side) => { if (narrow.matches) { body.classList.remove("open-left", "open-right"); body.classList.add("open-" + side); } sync(); };
  left.onclick = () => toggle("left");
  right.onclick = () => toggle("right");
  scrim.onclick = sidebars.close;
  // Picking a note in a drawer closes it.
  $("#left").addEventListener("click", (e) => { if (narrow.matches && e.target.closest("a[href]")) sidebars.close(); });
  $("#right").addEventListener("click", (e) => { if (narrow.matches && e.target.closest("a[href]")) sidebars.close(); });
  new MutationObserver(sync).observe($("#right"), { childList: true });
  // Swipe in from a screen edge to open that side; swipe it back out to close it.
  let swipe = null;
  document.addEventListener("touchstart", (e) => {
    if (!narrow.matches || e.touches.length !== 1 || e.target.closest(".mapwrap, textarea, .bres, .facets")) { swipe = null; return; }
    const t = e.touches[0];
    swipe = { x: t.clientX, y: t.clientY, edge: t.clientX < 24 ? "left" : t.clientX > innerWidth - 24 ? "right" : null };
  }, { passive: true });
  document.addEventListener("touchend", (e) => {
    if (!swipe) return;
    const t = e.changedTouches[0], dx = t.clientX - swipe.x, dy = t.clientY - swipe.y;
    const across = Math.abs(dx) > 60 && Math.abs(dx) > 2 * Math.abs(dy);
    if (across && swipe.edge === "left" && dx > 0) sidebars.open("left");
    else if (across && swipe.edge === "right" && dx < 0 && $("#right").childElementCount) sidebars.open("right");
    else if (across && body.classList.contains("open-left") && dx < 0) sidebars.close();
    else if (across && body.classList.contains("open-right") && dx > 0) sidebars.close();
    swipe = null;
  }, { passive: true });
  narrow.addEventListener("change", sync);
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") { e.preventDefault(); toggle(e.altKey ? "right" : "left"); }
    else if (e.key === "Escape" && narrow.matches && !scrim.hidden) sidebars.close();
  });
  sync();
}

// ---------- link previews ----------
// Hover a link to a note (with a mouse) for a card: its kind, its folder and its opening lines,
// as in the app. Touch screens don't get it: a tap opens the note.
function setupPeek() {
  if (!window.matchMedia("(hover: hover) and (pointer: fine)").matches) return;
  const card = document.createElement("div"); card.id = "peek"; card.hidden = true; document.body.append(card);
  const text = (n) => {
    if (n._peek == null) { const d = document.createElement("div"); d.innerHTML = n.h; d.querySelectorAll("h1,h2,h3,h4,table,.callout-title").forEach((x) => x.remove()); const t = d.textContent.replace(/\s+/g, " ").trim(); n._peek = t.length > 240 ? t.slice(0, 240).replace(/\s\S*$/, "") + "…" : t; }
    return n._peek;
  };
  let timer = null, over = null;
  document.addEventListener("mouseover", (e) => {
    const a = e.target.closest('a[href^="#/n/"]');
    if (a === over) return;
    over = a; clearTimeout(timer); card.hidden = true;
    if (!a || !a.closest("#main .note, #right, .cal-grid, .glist, .bres")) return;
    const i = resolve(decodeURIComponent(a.getAttribute("href").slice(4)));
    if (i == null) return;
    timer = setTimeout(() => {
      const n = notes[i], folder = n.p.split("/").slice(0, -1).join(" › ");
      card.innerHTML = `<h4>${esc(n.n)}</h4><div class="muted">${esc(n.t.join(", ") || "note")}${folder ? " · " + esc(folder) : ""}</div>${text(n) ? `<p>${esc(text(n))}</p>` : ""}`;
      card.hidden = false;
      const r = a.getBoundingClientRect(), w = card.offsetWidth, h = card.offsetHeight;
      card.style.left = Math.max(8, Math.min(r.left, innerWidth - w - 8)) + "px";
      card.style.top = (r.bottom + h + 12 < innerHeight ? r.bottom + 6 : Math.max(8, r.top - h - 6)) + "px";
    }, 350);
  });
  window.addEventListener("hashchange", () => { clearTimeout(timer); card.hidden = true; over = null; });
}

// ---------- routing ----------
// A link to a note that isn't there (renamed, hidden from the public site, or not written yet).
function showMissing(name) {
  document.title = `${name} · ${site.title}`;
  let close = search(name);
  // Nothing for the whole name: try its longer words, longest first ("Larks Rst" -> "Larks").
  for (const w of name.split(/\s+/).filter((w) => w.length > 3).sort((a, b) => b.length - a.length)) {
    if (close.length) break;
    close = search(w);
  }
  close = close.slice(0, 8);
  $("#main").innerHTML = `<div class="note missing-page"><h1>${esc(name)}</h1>
    <p class="muted">There is no page called “${esc(name)}” on this site. It may not be written yet, or it may have been renamed.</p>
    ${close.length ? `<h3>Did you mean</h3><ul>${close.map((i) => `<li><a href="${hrefOf(i)}">${esc(notes[i].n)}</a> <span class="muted">${esc(notes[i].t.join(", "))}</span></li>`).join("")}</ul>` : ""}
    <p><a href="#/">Home</a> · <a href="#/browse">Browse everything</a></p></div>`;
  $("#right").innerHTML = "";
}

function route() {
  const raw = location.hash.slice(1) || "/";
  const cut = raw.indexOf("?");
  const path = decodeURIComponent(cut < 0 ? raw : raw.slice(0, cut));
  const qs = cut < 0 ? "" : raw.slice(cut + 1);
  const params = new URLSearchParams(qs || "");
  const named = (prefix) => resolve(path.slice(prefix.length));
  if (narrow.matches) sidebars.close();
  // The map and the editor fill the page; everything else scrolls.
  $("#main").classList.toggle("fill", ["/map", "/e/"].some((p) => path === p || (p.endsWith("/") && path.startsWith(p))));
  if (path.startsWith("/n/") && named("/n/") != null) return showNote(named("/n/"));
  if (path.startsWith("/e/") && named("/e/") != null) return edit(named("/e/"));
  if (path.startsWith("/g/") && named("/g/") != null) return showGraph(named("/g/"));
  if (path === "/browse") return browse(params);
  if (path === "/map") return showMap(params.get("n") ? resolve(params.get("n")) : null, params.get("m") != null ? +params.get("m") : null);
  if (path === "/timeline") return showTimeline(params);
  if (path === "/calendar") return showCalendar(params);
  for (const p of ["/n/", "/e/", "/g/"]) if (path.startsWith(p) && path.length > p.length) return showMissing(path.slice(p.length));
  const home = resolve("index") ?? resolve("home") ?? resolve(site.title);
  if (home != null) return showNote(home);
  browse(params);
}

async function main() {
  site = await (await fetch("vault.json")).json();
  notes = site.notes;
  byName = new Map(); byAddress = new Map(); twins = new Map();
  backlinks = notes.map(() => []);
  notes.forEach((n, i) => {
    const name = n.n.toLowerCase();
    if (n.a == null || !byName.has(name)) byName.set(name, i);
    byAddress.set(address(i), i);
    twins.set(name, [...(twins.get(name) ?? []), i]);
    n.o.forEach((j) => backlinks[j].push(i));
  });
  for (const [name, same] of twins) if (same.length < 2) twins.delete(name);
  notes.forEach((n, i) => n.aliases.forEach((a) => { if (!byName.has(a.toLowerCase())) byName.set(a.toLowerCase(), i); }));
  try {
    const mod = await import("./lorewright_web.js");
    await mod.default();
    mod.load(JSON.stringify(notes.map((n) => [n.p, n.fm])), JSON.stringify(Object.fromEntries([...byName].map(([k, i]) => [k, address(i)]))));
    if (mod.setup) mod.setup(JSON.stringify(site.browse || {}), JSON.stringify(site.types || []));
    wasm = mod;
  } catch (e) { console.info("Lorewright: running without WebAssembly", e); }
  tree("");
  savedViews();
  $("#navcal").hidden = !hasCalendar();
  $("#filter").oninput = (e) => tree(e.target.value.trim().toLowerCase());
  $("#settings").onclick = setup;
  sidebars();
  const hint = () => ($("#find").placeholder = narrow.matches ? "Go to note…" : "Go to note…  (Ctrl K)");
  narrow.addEventListener("change", hint); hint();
  setupFind();
  setupPeek();
  // A footnote's number goes down to it, and its arrow back up, rather than to a page of that name.
  document.addEventListener("click", (e) => {
    const a = e.target.closest?.(".footnote-reference a, .footnote-back");
    if (!a) return;
    e.preventDefault();
    document.getElementById(a.getAttribute("href").slice(1))?.scrollIntoView({ block: "center", behavior: "smooth" });
  });
  window.addEventListener("hashchange", route);
  route();
}
main();

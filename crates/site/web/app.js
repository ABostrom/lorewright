// Lorewright in the browser: reads vault.json (written by `lorewright site`), shows notes, the
// content browser, the map and the timeline, and edits notes on GitHub with the reader's token.

const $ = (s, el = document) => el.querySelector(s);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const href = (name) => "#/n/" + encodeURIComponent(name);

let site, notes, byName, backlinks, wasm = null;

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
  if (v.includes("\n")) return v.split("\n").map((l) => l.trim().replace(/^-\s*/, "")).map(unq).filter(Boolean);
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
function linkify(text) {
  return esc(text).replace(/\[\[([^\]]+?)\]\]/g, (_, inner) => {
    const [t, shown] = inner.split("|");
    const i = resolve(t.split("#")[0]);
    const label = esc(shown ?? t);
    return i == null ? `<span class="wl-missing">${label}</span>` : `<a href="${href(notes[i].n)}">${label}</a>`;
  });
}
const resolve = (name) => byName.get(String(name).trim().toLowerCase());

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
    d.notes.sort((a, b) => notes[a].n.localeCompare(notes[b].n)).map((i) => `<a data-i="${i}" href="${href(notes[i].n)}">${esc(notes[i].n)}</a>`).join("");
  $("#tree").innerHTML = `<div class="tree">${draw(root, 0)}</div>`;
}

function savedViews() {
  const views = JSON.parse(localStorage.getItem("lw.views") || "[]");
  $("#views").innerHTML = views.length
    ? `<div class="side"><h4>SAVED VIEWS</h4>${views.map((v, k) => `<div class="row"><a href="#/browse?q=${encodeURIComponent(v.q)}">${esc(v.name)}</a><span class="muted" data-del="${k}" style="cursor:pointer;margin-left:auto">×</span></div>`).join("")}</div>`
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
  notes.forEach((n, i) => {
    if (want && !n.t.includes(want)) return;
    const name = n.n.toLowerCase();
    let score = name.startsWith(q) ? 0 : name.includes(q) ? 1 : n.aliases.some((a) => a.toLowerCase().includes(q)) ? 2 : -1;
    if (score >= 0) hits.push([score, n.n.length, i]);
  });
  return hits.sort((a, b) => a[0] - b[0] || a[1] - b[1]).slice(0, 30).map((h) => h[2]);
}
function setupFind() {
  const input = $("#find"), box = $("#found");
  let sel = 0, list = [];
  const draw = () => {
    box.hidden = !list.length;
    box.innerHTML = list.map((i, k) => `<a class="${k === sel ? "on" : ""}" href="${href(notes[i].n)}">${esc(notes[i].n)}<span class="muted">${esc(notes[i].t.join(", "))}</span></a>`).join("");
  };
  input.oninput = () => { sel = 0; list = input.value.trim() ? search(input.value) : []; draw(); };
  input.onkeydown = (e) => {
    if (e.key === "ArrowDown") { sel = Math.min(sel + 1, list.length - 1); draw(); e.preventDefault(); }
    if (e.key === "ArrowUp") { sel = Math.max(sel - 1, 0); draw(); e.preventDefault(); }
    if (e.key === "Enter" && list.length) { location.hash = href(notes[list[sel]].n); input.value = ""; list = []; draw(); input.blur(); }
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
      <a class="chip" href="#/g/${encodeURIComponent(n.n)}">Graph</a>
      ${editable ? `<a class="chip" href="#/e/${encodeURIComponent(n.n)}">Edit</a>` : ""}</div>
    <div class="traits">${n.t.map((t) => `<a class="chip" href="#/browse?t=${t}" style="border-color:${colour(t)}">${esc(t)}</a>`).join("")}</div>
    ${n.h}</div>`;
  const fields = parseFm(n.fm).filter(([k]) => k !== "components" && !k.startsWith("aat-") && k !== "timelines");
  const shown = fields.filter(([, v]) => items(v).length);
  $("#right").innerHTML = `<div class="side">
    <h4>DETAILS</h4><div class="fields">${shown.map(([k, v]) => `<span class="k">${esc(k)}</span><span>${items(v).map(linkify).join("<br>")}</span>`).join("")}</div>
    <h4>LINKED FROM (${backlinks[i].length})</h4>${backlinks[i].map((j) => `<a href="${href(notes[j].n)}">${esc(notes[j].n)}</a>`).join("")}
    <h4>PATH</h4><span class="muted">${esc(n.p)}</span></div>`;
  document.querySelectorAll(".tree a.on").forEach((a) => a.classList.remove("on"));
  const a = document.querySelector(`.tree a[data-i="${i}"]`);
  if (a) { a.classList.add("on"); a.scrollIntoView({ block: "nearest" }); }
  $("#main").scrollTop = 0;
}

// ---------- content browser ----------
function browse(params) {
  $("#right").innerHTML = "";
  const q = params.get("q") || "", picked = new Set((params.get("t") || "").split(",").filter(Boolean)), name = params.get("s") || "";
  const tiles = localStorage.getItem("lw.tiles") === "1";
  let matched = null, err = "";
  if (q && wasm) { try { matched = new Set(wasm.query(q)); } catch (e) { err = String(e); } }
  else if (q) err = "Queries need the WebAssembly part of the app, which this build doesn't have.";
  const list = notes.map((n, i) => i).filter((i) =>
    (!matched || matched.has(i)) && [...picked].every((t) => notes[i].t.includes(t)) && (!name || notes[i].n.toLowerCase().includes(name.toLowerCase())));
  const counts = {};
  list.forEach((i) => notes[i].t.forEach((t) => (counts[t] = (counts[t] || 0) + 1)));
  picked.forEach((t) => (counts[t] ??= 0));
  const url = (q2, t2, s2) => "#/browse?" + new URLSearchParams(Object.entries({ q: q2, t: [...t2].join(","), s: s2 }).filter(([, v]) => v)).toString();
  const toggle = (t) => { const s = new Set(picked); s.has(t) ? s.delete(t) : s.add(t); return url(q, s, name); };
  const mono = (s) => s.split(/\s+/).map((w) => w[0]).filter((c) => /\w/.test(c || "")).slice(0, 2).join("");
  $("#main").innerHTML = `<div class="browse">
    <div class="facets"><h4 class="muted" style="margin:0 0 6px;font-size:12px">TRAITS</h4>
      ${Object.keys(counts).sort().map((t) => `<a class="f ${picked.has(t) ? "on" : ""}" href="${toggle(t)}"><span style="color:${colour(t)}">${esc(t)}</span><span class="muted">${counts[t]}</span></a>`).join("")}</div>
    <div style="flex:1;min-width:0">
      <div class="tools"><input id="bname" placeholder="Search names…" value="${esc(name)}">
        <input id="bq" placeholder="Query: character && house == [[House Orien]]" value="${esc(q)}">
        <button class="ghost" id="btiles">${tiles ? "List" : "Tiles"}</button><button class="ghost" id="bsave">Save view</button>
        <span class="muted">${list.length} notes</span></div>
      ${err ? `<p style="color:var(--missing)">${esc(err)}</p>` : ""}
      ${tiles
        ? `<div class="tiles">${list.slice(0, 600).map((i) => `<a class="tile" href="${href(notes[i].n)}"><div class="pic" ${notes[i].img ? `style="background-image:url('${notes[i].img}')"` : ""}>${notes[i].img ? "" : esc(mono(notes[i].n))}</div><div class="nm">${esc(notes[i].n)}</div><div class="tt">${esc(notes[i].t.join(", "))}</div></a>`).join("")}</div>`
        : list.slice(0, 1000).map((i) => `<a class="row" href="${href(notes[i].n)}"><span style="width:260px;flex-shrink:0">${esc(notes[i].n)}</span><span class="t">${esc(notes[i].t.join(", "))}</span><span class="muted">${esc(notes[i].p.split("/").slice(0, -1).join("/"))}</span></a>`).join("")}
    </div></div>`;
  $("#bq").onkeydown = (e) => { if (e.key === "Enter") location.hash = url(e.target.value, picked, name); };
  $("#bname").onkeydown = (e) => { if (e.key === "Enter") location.hash = url(q, picked, e.target.value); };
  $("#btiles").onclick = () => { localStorage.setItem("lw.tiles", tiles ? "0" : "1"); browse(params); };
  $("#bsave").onclick = () => {
    const full = [q, ...[...picked]].filter(Boolean).join(" && ");
    if (!full) return toast("Pick traits or type a query first.");
    const label = prompt("Name this view", full);
    if (!label) return;
    const views = JSON.parse(localStorage.getItem("lw.views") || "[]");
    views.push({ name: label, q: full });
    localStorage.setItem("lw.views", JSON.stringify(views));
    savedViews();
  };
}

// ---------- map ----------
let zoom = 0.25;
function showMap(focus) {
  $("#right").innerHTML = "";
  const m = site.map;
  if (!m) { $("#main").innerHTML = `<p class="muted">This vault has no map.</p>`; return; }
  const [W, H] = m.size;
  const placeColour = { settlement: "#8a3b12", landmark: "#5b3a8a", region: "#2f6b2f", continent: "#1f4e79", range: "#6b5b45", waterway: "#1d6fa5", feature: "#3f7d3f" };
  const pins = Object.entries(m.features).map(([name, f]) => {
    const pts = f.kind === "point" ? [f.at] : f.parts.flat();
    const at = f.kind === "point" ? f.at : [pts.reduce((s, p) => s + p[0], 0) / pts.length, pts.reduce((s, p) => s + p[1], 0) / pts.length];
    const i = resolve(name);
    const t = i == null ? [] : notes[i].t;
    return { name, at, i, point: f.kind === "point", c: placeColour[t.find((x) => placeColour[x])] || "#666", rank: f.kind === "point" ? 2 : f.kind === "line" ? 1 : 0 };
  }).sort((a, b) => a.rank - b.rank);
  const draw = () => {
    const w = W * zoom, h = H * zoom;
    const label = (p) => p.i === focus || (p.point ? zoom >= 0.35 : zoom >= 0.6);
    $("#mapin").style.width = w + "px";
    $("#mapin").innerHTML = `<img src="${m.image}" width="${w}" height="${h}" alt="">` + pins.map((p) =>
      `<a class="pin ${p.i === focus && p.i != null ? "on" : ""}" style="left:${p.at[0] * w}px;top:${p.at[1] * h}px" ${p.i != null ? `href="${href(notes[p.i].n)}"` : ""} title="${esc(p.name)}"><i style="background:${p.c};${p.point ? "" : "border-radius:2px"}"></i>${label(p) ? `<span>${esc(p.name)}</span>` : ""}</a>`).join("");
    $("#zoomv").textContent = Math.round(zoom * 100) + "%";
  };
  $("#main").innerHTML = `<div class="tools"><button class="ghost" id="zout">−</button><button class="ghost" id="zin">+</button><button class="ghost" id="zfit">Fit</button><span class="muted" id="zoomv"></span><span class="muted">${pins.length} places</span></div><div class="mapwrap" id="mapwrap"><div class="map" id="mapin"></div></div>`;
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
  // Drag to pan. A drag that moved more than a few pixels doesn't also follow a pin's link.
  let drag = null, moved = 0;
  wrap.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    drag = [e.clientX, e.clientY]; moved = 0; wrap.classList.add("grabbing");
  });
  wrap.addEventListener("pointermove", (e) => {
    if (!drag) return;
    const dx = e.clientX - drag[0], dy = e.clientY - drag[1];
    moved += Math.abs(dx) + Math.abs(dy); drag = [e.clientX, e.clientY];
    if (moved > 4) {
      if (!wrap.hasPointerCapture(e.pointerId)) wrap.setPointerCapture(e.pointerId);
      wrap.scrollLeft -= dx; wrap.scrollTop -= dy;
    }
  });
  const stop = () => { drag = null; wrap.classList.remove("grabbing"); };
  wrap.addEventListener("pointerup", stop);
  wrap.addEventListener("pointercancel", stop);
  wrap.addEventListener("click", (e) => { if (moved > 4) { e.preventDefault(); e.stopPropagation(); } }, true);
  wrap.addEventListener("dragstart", (e) => e.preventDefault());
  wrap.addEventListener("dblclick", (e) => { e.preventDefault(); rezoom(zoom * 2, ...local(e)); });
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
  if (f) { wrap.scrollLeft = f.at[0] * W * zoom - wrap.clientWidth / 2; wrap.scrollTop = f.at[1] * H * zoom - wrap.clientHeight / 2; }
}

// ---------- timeline ----------
function year(n, keys) {
  for (const k of keys) { const v = field(n, k); if (v != null && /^-?\d+$/.test(unq(v))) return +unq(v); }
  return null;
}
function showTimeline(params) {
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
  const row = (e) => `<a class="row" href="${href(notes[e.i].n)}"><span class="y">${span(e)}</span><span style="flex:1">${esc(notes[e.i].n)}</span><span class="muted">${esc(e.tags.join(", "))}</span></a>`;
  let html = `<div class="tools">${Object.keys(tags).sort().map((t) => `<a class="chip ${only.has(t) ? "on" : ""}" href="${link(t)}">${esc(t)} ${tags[t]}</a>`).join("")}</div>`;
  for (const era of eras) {
    const list = era.list.filter(keep).sort(key);
    if (!list.length && only.size) continue;
    html += `<a class="era row" href="${href(notes[era.i].n)}">${esc(notes[era.i].n)} <span class="muted">${era.s != null ? span(era) : "years not set"} · ${list.length} events</span></a>` + list.map(row).join("");
  }
  const rest = loose.filter(keep).sort(key);
  if (rest.length) html += `<div class="era muted">In no age yet</div>` + rest.map(row).join("");
  $("#main").innerHTML = html;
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
  for (const p of nodes) svg += `<a href="${href(notes[p.j].n)}"><circle cx="${p.x}" cy="${p.y}" r="5" fill="${colour(first(p.j))}"/><text x="${p.x + (p.left ? -9 : 9)}" y="${p.y + 4}" text-anchor="${p.left ? "end" : "start"}">${esc(notes[p.j].n)}</text></a>`;
  svg += `<circle cx="${W / 2}" cy="${H / 2}" r="9" fill="${colour(first(c))}" stroke="#fff" stroke-width="2"/><text x="${W / 2 + 14}" y="${H / 2 + 5}" style="font-size:16px;font-weight:700">${esc(notes[c].n)}</text>`;
  $("#main").innerHTML = `<div class="tools"><a class="chip" href="${href(notes[c].n)}">Back to the note</a><span class="muted">${near.length} linked</span></div><svg viewBox="0 0 ${W} ${H}" style="width:100%;max-height:calc(100vh - 150px)">${svg}</svg>`;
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
  const path = "docs/" + n.p;
  $("#right").innerHTML = "";
  $("#main").innerHTML = `<p class="muted">Loading ${esc(path)} from ${esc(cfg.repo)}…</p>`;
  let file;
  try { file = await gh(`repos/${cfg.repo}/contents/${path.split("/").map(encodeURIComponent).join("/")}?ref=${encodeURIComponent(cfg.branch)}`); }
  catch (e) { $("#main").innerHTML = `<p style="color:var(--missing)">Couldn't load the note: ${esc(e.message)}</p>`; return; }
  const text = b64decode(file.content);
  $("#main").innerHTML = `<div class="tools"><strong>${esc(n.n)}</strong><input id="msg" value="edit(${esc(n.n)}): from Lorewright web"><button id="save">Save to GitHub</button><a class="chip" href="${href(n.n)}">Cancel</a></div>
    <div class="editor"><textarea id="src" spellcheck="true"></textarea><div class="note" id="pv"></div></div>`;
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
      location.hash = href(n.n);
    } catch (e) { toast("Not saved: " + e.message); $("#save").disabled = false; }
  };
}

function toast(msg) {
  const t = $("#toast"); t.textContent = msg; t.hidden = false;
  clearTimeout(toast.t); toast.t = setTimeout(() => (t.hidden = true), 4000);
}

// ---------- routing ----------
function route() {
  const raw = location.hash.slice(1) || "/";
  const cut = raw.indexOf("?");
  const path = decodeURIComponent(cut < 0 ? raw : raw.slice(0, cut));
  const qs = cut < 0 ? "" : raw.slice(cut + 1);
  const params = new URLSearchParams(qs || "");
  const named = (prefix) => resolve(path.slice(prefix.length));
  if (path.startsWith("/n/") && named("/n/") != null) return showNote(named("/n/"));
  if (path.startsWith("/e/") && named("/e/") != null) return edit(named("/e/"));
  if (path.startsWith("/g/") && named("/g/") != null) return showGraph(named("/g/"));
  if (path === "/browse") return browse(params);
  if (path === "/map") return showMap(params.get("n") ? resolve(params.get("n")) : null);
  if (path === "/timeline") return showTimeline(params);
  const home = resolve("index") ?? resolve("home") ?? resolve(site.title);
  if (home != null) return showNote(home);
  browse(params);
}

async function main() {
  site = await (await fetch("vault.json")).json();
  notes = site.notes;
  byName = new Map();
  backlinks = notes.map(() => []);
  notes.forEach((n, i) => {
    if (!byName.has(n.n.toLowerCase())) byName.set(n.n.toLowerCase(), i);
    n.o.forEach((j) => backlinks[j].push(i));
  });
  notes.forEach((n, i) => n.aliases.forEach((a) => { if (!byName.has(a.toLowerCase())) byName.set(a.toLowerCase(), i); }));
  try {
    const mod = await import("./lorewright_web.js");
    await mod.default();
    mod.load(JSON.stringify(notes.map((n) => [n.p, n.fm])), JSON.stringify(Object.fromEntries([...byName].map(([k, i]) => [k, notes[i].n]))));
    wasm = mod;
  } catch (e) { console.info("Lorewright: running without WebAssembly", e); }
  tree("");
  savedViews();
  $("#filter").oninput = (e) => tree(e.target.value.trim().toLowerCase());
  $("#settings").onclick = setup;
  setupFind();
  window.addEventListener("hashchange", route);
  route();
}
main();

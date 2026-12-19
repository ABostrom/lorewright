// Lorewright export into Foundry VTT (v11 and later). Run as a Script macro, as the GM.
// Copy the export folder into Foundry's Data folder first, and set FOLDER to where it sits
// (the folder holding import.js and foundry/). Running it again updates the same entries.
const FOLDER = "lore";

const base = FOLDER.replace(/\/+$/, "") + "/foundry/";
const names = await (await fetch(base + "index.json")).json();
const folders = {};
for (const f of game.folders.filter((f) => f.type === "JournalEntry")) folders[f.name] = f.id;
const fresh = [];
let updated = 0;
for (const file of names) {
  const doc = await (await fetch(base + encodeURIComponent(file))).json();
  const name = doc.flags?.lorewright?.folder ?? "Lore";
  if (!folders[name]) folders[name] = (await Folder.create({ name, type: "JournalEntry" })).id;
  doc.folder = folders[name];
  const old = game.journal.get(doc._id);
  if (!old) {
    fresh.push(doc);
    continue;
  }
  await old.update({ name: doc.name, folder: doc.folder, flags: doc.flags });
  const pages = doc.pages.filter((p) => old.pages.has(p._id));
  const added = doc.pages.filter((p) => !old.pages.has(p._id));
  if (pages.length) await old.updateEmbeddedDocuments("JournalEntryPage", pages);
  if (added.length) await old.createEmbeddedDocuments("JournalEntryPage", added, { keepId: true });
  updated++;
}
if (fresh.length) await JournalEntry.createDocuments(fresh, { keepId: true });
ui.notifications.info(`Lorewright: ${fresh.length} new and ${updated} updated journal entries.`);

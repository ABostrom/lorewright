---
components: [guide]
status: done
summary: A new lorewright export format, from a plugin of your own
area: "[[Writing and using plugins]]"
audience: developer
uses:
  - "[[Exports]]"
  - "[[Packages]]"
  - "[[lorewright export]]"
---
# Write an exporter

## Before you start

Lorewright does the shared part: picks the notes, cuts what the audience mustn't see, and
builds a **bundle**. An exporter only turns the bundle into files.

## Steps

1. **Read the bundle's shape**:

   ```json
   {
     "format": "lorewright-export", "version": 1, "audience": "public",
     "traits": ["character", "settlement"],
     "notes": [
       {
         "name": "Greyvale", "path": "Places/Greyvale.md", "traits": ["settlement"],
         "fields": {"province": "Greyfen", "leadership": ["Reeve Aldric"]},
         "links": {"leadership": ["Reeve Aldric"]},
         "text": "A town under [[Reeve Aldric|the reeve]].",
         "html": "<p>A town under <a class=\"wl\" href=\"#/n/Reeve%20Aldric\">the reeve</a>.</p>"
       }
     ]
   }
   ```

   `text` keeps links only to other exported notes; `html` links them as
   `<a class="wl" href="#/n/<Name>">`, ready to rewrite into a platform's own link form.
2. **Return an exporter**: `Exporter::new(name, about, run)` from `Plugin::exporters()`. `run` gets an
   `ExportCx` (vault, schema, notes, audience, the `--opt key=value` settings and the bundle) and returns
   `OutFile`s. [[csv-export]] is the whole example, and [[Write a package]] says how to build one.
3. Paths are inside `--out`; one that tries to leave it is refused and nothing is written.
4. `lorewright export` with no format now lists yours.

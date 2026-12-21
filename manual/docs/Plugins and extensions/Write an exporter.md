---
components: [guide]
status: done
summary: A new lorewright export format, from an extension or a plugin
area: "[[Plugins and extensions]]"
audience: developer
uses:
  - "[[Exports]]"
  - "[[Extensions]]"
  - "[[lorewright export]]"
---
# Write an exporter

## Before you start

The export plugin does the shared part: picks the notes, cuts what the audience mustn't see, and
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
         "fields": {"province": "Vasir", "leadership": ["Reeve Ammon"]},
         "links": {"leadership": ["Reeve Ammon"]},
         "text": "A town under [[Reeve Ammon|the reeve]].",
         "html": "<p>A town under <a class=\"wl\" href=\"#/n/Reeve%20Ammon\">the reeve</a>.</p>"
       }
     ]
   }
   ```

   `text` keeps links only to other exported notes; `html` links them as
   `<a class="wl" href="#/n/<Name>">`, ready to rewrite into a platform's own link form.
2. **As an extension**: declare `[exporters.<name>]` in `extension.toml` and implement
   `run_export(exporter, bundle, options)`, returning `OutFile`s. `options` are the `--opt
   key=value` pairs. [[csv-export]] is the whole example.
3. **As a plugin in the repository**: return an `Exporter { name, about, run }` from
   `Plugin::exporters()`; `run` gets an `ExportCx` (vault, schema, notes, audience, options,
   bundle).
4. Paths are inside `--out`; one that tries to leave it is refused and nothing is written.
5. `lorewright export` with no format now lists yours.

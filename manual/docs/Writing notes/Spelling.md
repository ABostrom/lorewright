---
components: [concept]
status: done
summary: Misspelled words are underlined as you type; the vault's own names are known
area: "[[Writing notes]]"
see_also:
  - "[[Settings]]"
  - "[[Vault settings folder]]"
covers:
  - crates/app/src/spelling.rs
---
# Spelling

## In short

Markdown and Split mode underline misspelled words. **Right-click** one for corrections, or
**Add to this vault's words** to stop it being marked.

## Details

- **Your names are known.** Every word in a note's name or its `aliases` counts as spelled right,
  with its plural and possessive, and a mistyped name is offered the real one. So are common words of
  fantasy and tabletop writing (lich, tiefling, spellcaster).
- **What is checked** is the note's prose: not its fields, code, comments, link targets, addresses,
  tags, or words in capitals.
- **The dictionary** is chosen in [[Settings]], for this computer: British English, American English
  or Off. It starts as your system's English, and off if your system is in another language. British
  English accepts both *realise* and *realize*.
- **Words you add** are kept in the vault, in `.lorewright/words.txt`, one on each line, so everyone who
  opens it has them. Take a line out to have the word marked again.
- **Other languages**: put a Hunspell dictionary's two files, `<name>.aff` and `<name>.dic`, in a
  `dictionaries` folder in the [[App settings folder]], and `<name>` is offered in Settings.

The English dictionaries are SCOWL's; their notice is in `assets/dictionaries/LICENSE` and comes with
the app.

## Examples

```
# .lorewright/words.txt
skyglass
zorplight
```

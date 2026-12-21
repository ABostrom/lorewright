---
components: [command]
status: done
summary: "An extension's panel as text, or the list of panels"
area: "[[The command line]]"
usage: "lorewright panel [<panel>] [--note <note>]"
group: other
writes: "no"
---
# lorewright panel

An extension's panel as text, or the list of panels.

## Usage

%% help: start %%
`lorewright panel [<panel>] [--note <note>]`

| Argument | What |
|---|---|
| `<panel>` | the panel's id, or extension:panel when two share an id |
| `--note <note>` | the note it is drawn for (the panel's open note) |

With no panel, lists every panel the switched-on extensions declare. With one, prints its lines as the app draws them: headings, text, `[[note]]` links, field: value, and [action] buttons.
%% help: end %%

## Examples

```
lorewright panel
lorewright panel roster --note Millford
lorewright panel roster --json
```

## Notes

Global flags: [[Command line basics]].

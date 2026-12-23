# Wanted for 3.0

Lorewright 2.x only ever adds to the plugin interface ([Packages.md](Packages.md)). A change that would
break a plugin built for 2.x goes on this list instead, and the list is looked at when 3.0 is planned.
Each entry says what is wrong now, what it should be, and how plugins manage meanwhile.

| What | Now | Wanted | Meanwhile |
|---|---|---|---|
| Levels of trust | exactly three: `public`, `shared`, `full` | as many as a vault needs, such as one for each player | plugins name the three |
| Kinds of value | flag, whole number, number, text, texts | room for more kinds | a date is text, as it is in the note: `131, 3A`. A vault's calendar is its own, so a real-world date type wouldn't fit most of them, and neither Calendar nor Timeline needed one. `lorewright-calendar-model` reads the text by the vault's calendar |
| Old name for the callout snippet | `lorewright_plugin` has two functions that write it: `callout_css`, and an older name marked deprecated | `callout_css` alone | both work and give the same text |

---
components: [command]
status: done
summary: "The project's systems: what each belongs to and uses, how its page stands against its code, and how many tasks are open"
area: "[[The command line]]"
usage: "lorewright systems [<note>] [--needs-work] [--where <query>] [--mermaid]"
group: find
writes: "no"
plugin: "[[System map]]"
---
# lorewright systems

The project's systems: what each belongs to and uses, how its page stands against its code, and how many tasks are open.

## Usage

%% help: start %%
`lorewright systems [<note>] [--needs-work] [--where <query>] [--mermaid]`

| Argument | What |
|---|---|
| `<note>` | Only this system, with its pages, tasks and changed files |
| `--needs-work` | Only systems whose page is behind its code, or that have open tasks |
| `--where <query>` | Only systems this query matches |
| `--mermaid` | As a Mermaid chart, in a block to paste into a note |

With a note, all there is to know about that one
%% help: end %%

## Examples

```
lorewright plugins --on system-map
lorewright new system "Tide engine"
lorewright new system Weather --set depends_on="Tide engine"
lorewright systems
lorewright systems "Tide engine"
lorewright systems --needs-work --json
lorewright systems --where 'depends_on == [[Tide engine]]' --mermaid
```

## Notes

Part of the [[System map]] plugin, which is off until a vault switches it on. What is behind its code comes
from [[Code wiki]], and open tasks from [[Task board]], when those are on. Global flags: [[Command line basics]].

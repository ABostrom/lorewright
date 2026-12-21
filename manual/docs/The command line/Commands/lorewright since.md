---
components: [command]
status: done
summary: "The notes new, changed, moved or deleted since a day or a commit"
area: "[[The command line]]"
usage: "lorewright since <when>"
group: other
writes: "no"
plugin: "[[History plugin]]"
in_app: "[[Note history]]"
---
# lorewright since

The notes new, changed, moved or deleted since a day or a commit.

## Usage

%% help: start %%
`lorewright since <when>`

| Argument | What |
|---|---|
| `<when>` | a day (2026-12-01, "3 days ago", "last week") or a commit, tag or branch |

Compares with the last commit before that day; unsaved edits count. Good for "what did I change since last session": tag a session's commit (git tag session-4) and ask `since session-4`.
%% help: end %%

## Examples

```
lorewright since 2026-12-14
lorewright since "1 week ago" --json
lorewright since session-4
```

## Notes

Global flags: [[Command line basics]].

---
components: [command]
status: done
summary: "The agent skill for this vault: a SKILL.md (the Agent Skills format Claude Code, Codex, Gemini CLI, Cursor and others read) and a reference.md listing every command in full"
area: "[[The command line]]"
usage: "lorewright agents [--write] [--for <claude,codex,gemini>] [--out <path>] [--generic]"
group: other
writes: "yes"
see_also:
  - "[[Use Lorewright from scripts and agents]]"
---
# lorewright agents

The agent skill for this vault: a SKILL.md (the Agent Skills format Claude Code, Codex, Gemini CLI, Cursor and others read) and a reference.md listing every command in full.

## Usage

%% help: start %%
`lorewright agents [--write] [--for <claude,codex,gemini>] [--out <path>] [--generic]`

| Argument | What |
|---|---|
| `--write` | Write the files into the vault (see --for) |
| `--for <claude,codex,gemini>` | Which agents to write for: claude, codex, gemini (default: all three) |
| `--out <path>` | Instead, write SKILL.md and reference.md into this folder |
| `--generic` | Leave out what this vault's plugins and extensions add: only the built-in commands and the plugins switched on by default (for a skill that ships with Lorewright) |

Prints the SKILL.md; --write puts the files into the vault: .claude/skills/lorewright/ for Claude, .agents/skills/lorewright/ for Codex and Gemini, and a short pointer block in AGENTS.md and GEMINI.md (a rerun replaces it and leaves the rest of the file alone)

*It writes files outside the notes.*
%% help: end %%

## Examples

```
lorewright agents
lorewright agents --write
lorewright agents --write --for claude
lorewright agents --out skills/lorewright
```

## Notes

See [[Use Lorewright from scripts and agents]].

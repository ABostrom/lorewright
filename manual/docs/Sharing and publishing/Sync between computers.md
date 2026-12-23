---
components: [guide]
status: done
summary: Keep a desktop and a laptop (or you and a co-writer) in step through GitHub
area: "[[Sharing and publishing]]"
audience: everyone
uses:
  - "[[Publish and Pull]]"
  - "[[Sync]]"
  - "[[Resolve sync conflicts]]"
  - "[[lorewright sync]]"
---
# Sync between computers

## Before you start

The vault is a git repository with a GitHub remote, and `git` is signed in on both machines.

## Steps

1. On each machine, open the [[Publish and Pull]] panel and turn on **Sync automatically**: it pulls
   when the vault opens and syncs every few minutes.
2. Write. Every few minutes your saves are committed and pushed; the other machine pulls them.
3. If both changed the same words, the pull stops without changing anything, and the bottom bar says
   how many there are: "2 to resolve". Click it, choose what to keep in [[Resolve sync conflicts]], and press
   **Resolve and sync**.
4. A safety ref is kept before every pull: `lorewright sync --refs` lists them.

---
components: [guide]
status: done
summary: Write a secret, a lie and who believes it, then read the note as an NPC would
area: "[[Story tools]]"
audience: game-master
uses:
  - "[[Claims and truth]]"
  - "[[Claims panel]]"
  - "[[lorewright view-as]]"
---
# Record secrets and lies

## Steps

1. In the note it's about, write the truth as a `[!truth]` callout with a block id. It's a secret
   from now on: off the public site and player exports. Quicker, with the experimental Claim
   tools plugin switched on: select the words in the editor,
   right-click and pick **Mark as secret** (or **Mark as false claim**, **Mark as open
   question**); they become the callout, with an id.
2. Write what people say instead as a `[!claim]` with `truth:: false`, and list the holders:
   `told_by:: [[Tobias Quill]] (lie)`, `believed_by:: [[Salt Company]]`.
3. Open the [[Claims panel]]: Tobias Quill is under "Lie told by", the Salt Company under "Believed by".
4. **See as** the Salt Company: the note as they'd tell it, secrets gone, the claim told as fact.
5. Put shared beliefs on the group: everyone with that `affiliation`, `race` or `culture` inherits
   them.
6. To see everybody at once and change what they hold with a click, switch on [[Beliefs]]
   (experimental).

```
lorewright lies
lorewright view-as "Salt Company" "The Drowning"
```

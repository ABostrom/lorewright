# Lorewright after the repairs, 23 Dec 2026

Lorewright was repaired with the list of faults the hard set had found in hand (issue #285, PR #287). A check of the repair, not a fresh score. fresh.jsonl: 30 vaults made with seeds 4 to 6 after the repair, holding the same kinds of trap; lorewright-text-before is 2.0.10-pre.156 on them.

The first scores are in [2026-12-23](../2026-12-23/HARD.md) and stand.

# The 30 fresh vaults

## By kind of question

| family | questions | lorewright-text | lorewright-names | saved-script | saved-script-links | saved-script-full | one-off | one-off-revised | grep | lorewright-text-before |
|---|---|---|---|---|---|---|---|---|---|---|
| refs | 1260 | 100% | 100% | 69% | 93% | 95% | 69% | 69% | 69% | 88% |
| lookup | 390 | 100% | 100% | 73% | 81% | 100% | 77% | 100% | 100% | 92% |
| ancestors | 60 | 100% | 100% | 47% | 48% | 100% | 58% | 75% | 100% | 95% |
| path | 150 | 100% | 100% | 40% | 100% | 100% | 40% | 40% | 29% | 100% |
| unlinked | 510 | 100% | 100% | 86% | 86% | 98% | 86% | 86% | 76% | 71% |
| phrase | 150 | 100% | 100% | 40% | 40% | 100% | 40% | 40% | 40% | 40% |
| tagged | 30 | 100% | 100% | 0% | 100% | 100% | 100% | 100% | 100% | 0% |
| missing | 30 | 100% | 100% | 0% | 0% | 0% | 0% | 0% | 0% | 43% |
| neighbourhood | 60 | 100% | 100% | 0% | 0% | 100% | 0% | 0% | 0% | 78% |
| filter | 90 | 100% | 100% | 72% | 79% | 100% | 53% | 56% | 52% | 100% |
| chain | 90 | 100% | 100% | 48% | 50% | 100% | 63% | 83% | 99% | 96% |
| common | 60 | 100% | 100% | 75% | 100% | 100% | 75% | 75% | 75% | 100% |
| orphans | 30 | 100% | 100% | 0% | 77% | 77% | 0% | 0% | 0% | 100% |
| unset | 30 | 100% | 100% | 3% | 3% | 100% | 0% | 0% | 23% | 60% |
| all | 2940 | 100% | 100% | 64% | 81% | 96% | 66% | 70% | 69% | 83% |

Cells: the share of questions answered exactly right.
Wrong answers given with no sign of trouble: lorewright-text 0 of 0; lorewright-names 0 of 0; saved-script 1044 of 1044; saved-script-links 546 of 546; saved-script-full 112 of 112; one-off 996 of 996; one-off-revised 876 of 876; grep 895 of 911; lorewright-text-before 489 of 497.

## By trap

| trap | questions | lorewright-text | lorewright-names | saved-script | saved-script-links | saved-script-full | one-off | one-off-revised | grep | lorewright-text-before |
|---|---|---|---|---|---|---|---|---|---|---|
| link: other case | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| link: other words shown | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| link: to a heading | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| link: to a block | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| link: with its folder | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| link: with .md | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| link: embedded note | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| link: Markdown | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| link: Markdown, angle brackets | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| link: in a table | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| link: in a callout | 30 | 100% | 100% | 97% | 100% | 100% | 97% | 97% | 97% | 100% |
| link: in a heading | 30 | 100% | 100% | 93% | 100% | 100% | 93% | 93% | 93% | 100% |
| link: in a %% comment | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| link: other case, not English | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| not a link: inline code | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| not a link: fenced code | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| not a link: ~~~ code | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| not a link: indented code | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 0% |
| not a link: escaped | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| not a link: web address | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| not a link: YAML comment | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 0% |
| links to itself | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| two notes, one name | 60 | 100% | 100% | 0% | 0% | 0% | 0% | 0% | 0% | 0% |
| near-identical names | 150 | 100% | 100% | 92% | 93% | 100% | 92% | 92% | 92% | 93% |
| awkward name | 360 | 100% | 100% | 96% | 96% | 99% | 96% | 96% | 96% | 96% |
| no such note | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| field: contradicted by the text | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| field: looks repeated in the body | 60 | 100% | 100% | 100% | 100% | 100% | 0% | 100% | 100% | 100% |
| field: written another way | 240 | 100% | 100% | 64% | 67% | 100% | 70% | 83% | 82% | 99% |
| field: Windows line ends | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| field: byte order mark | 30 | 100% | 100% | 0% | 100% | 100% | 100% | 100% | 100% | 0% |
| field: empty | 30 | 100% | 100% | 50% | 50% | 100% | 100% | 100% | 100% | 100% |
| loop | 60 | 100% | 100% | 47% | 48% | 100% | 58% | 75% | 100% | 95% |
| no route | 30 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| route of mixed links | 60 | 100% | 100% | 0% | 100% | 100% | 0% | 0% | 0% | 100% |
| shorter through the text | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| mention: beside a link | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 97% | 100% |
| mention: inside a longer name | 60 | 100% | 100% | 85% | 83% | 83% | 85% | 85% | 0% | 100% |
| mention: by alias | 30 | 100% | 100% | 0% | 0% | 100% | 0% | 0% | 0% | 100% |
| mention: across a line end | 30 | 100% | 100% | 0% | 0% | 100% | 0% | 0% | 0% | 0% |
| mention: only as another link's words | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| mention: awkward name | 300 | 100% | 100% | 100% | 99% | 99% | 100% | 100% | 100% | 60% |
| nothing to find | 60 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| phrase: other case | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| phrase: across a line end | 30 | 100% | 100% | 0% | 0% | 100% | 0% | 0% | 0% | 0% |
| phrase: partly bold | 30 | 100% | 100% | 0% | 0% | 100% | 0% | 0% | 0% | 0% |
| phrase: partly a link | 30 | 100% | 100% | 0% | 0% | 100% | 0% | 0% | 0% | 0% |
| phrase: the words, apart | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| tag: nested, longer, in code | 30 | 100% | 100% | 0% | 100% | 100% | 100% | 100% | 100% | 0% |
| unwritten notes | 30 | 100% | 100% | 0% | 0% | 0% | 0% | 0% | 0% | 43% |
| far apart | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 47% | 100% |
| many steps | 60 | 100% | 100% | 0% | 0% | 100% | 0% | 0% | 0% | 78% |
| no match | 30 | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% | 100% |
| three fields in turn | 90 | 100% | 100% | 48% | 50% | 100% | 63% | 83% | 99% | 96% |
| both of two | 60 | 100% | 100% | 75% | 100% | 100% | 75% | 75% | 75% | 100% |
| nothing links here | 30 | 100% | 100% | 0% | 77% | 77% | 0% | 0% | 0% | 100% |
| empty in many ways | 30 | 100% | 100% | 3% | 3% | 100% | 0% | 0% | 23% | 60% |
| all | 2940 | 100% | 100% | 64% | 81% | 96% | 66% | 70% | 69% | 83% |

Cells: the share of questions answered exactly right.
Wrong answers given with no sign of trouble: lorewright-text 0 of 0; lorewright-names 0 of 0; saved-script 1044 of 1044; saved-script-links 546 of 546; saved-script-full 112 of 112; one-off 996 of 996; one-off-revised 876 of 876; grep 895 of 911; lorewright-text-before 489 of 497.

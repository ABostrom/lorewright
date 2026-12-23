# Lorewright's short forms, 23 Dec 2026

After the repairs the saved script still gave the shorter answers. Two of the gaps were Lorewright's own: a route could only be had written out whole, and following a field up several levels took a command a level. `chains A B --count` and `get A --fields f --follow n` close them. `lorewright-short` in `lwbench/arms.py` is `lorewright-names` with these two.

This was made with the [earlier results](../2026-12-23-repair) in hand, and is run on the same questions: a check, not a fresh score. Those results stand.

Median tokens on the standard set (1,833 questions; the command and its answer, o200k_base):

| family | lorewright-names | lorewright-short | saved script |
|---|---|---|---|
| path | 90 | 23 | 21 |
| ancestors | 50 | 33 | 28 |
| all | 45 | 33 | 28 |
| total, all questions | 178,914 | 159,226 | 150,307 |

The other families are unchanged. The script is still a little shorter in every family. What is left is a few tokens a command, mostly words like `--fields` that say what is asked.

On the hard set the total falls from 221,748 to 203,098. Every answer is exactly right on both sets, as before.

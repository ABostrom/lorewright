# Search by meaning

Finds the note you half remember, asked for in your own words. "The traitor who betrayed the king" finds
a note that only says "the regent whose treachery ended the old dynasty".

```
lorewright package get search-by-meaning
lorewright plugins --on search-by-meaning
lorewright recall "the traitor who betrayed the king"
```

Or in the app: Plugins page, Browse. To build it from here, `python3 fetch.py` makes the model first; then
`lorewright package install plugins/search-by-meaning` (needs `rustup target add wasm32-wasip2`, once).

In the app it is the **Recall** panel. With its box empty it lists the notes most like the open one.

The model is inside the package: nothing is downloaded, and no text leaves the computer. Its answers are
best guesses, nearest first, and there is nearly always one, even to nonsense. For every line with a word
in it, use `lorewright find`.

## How it works

1. A table (`model.bin`) gives 160 numbers for each of 63,000 pieces of words, made so that pieces
   used alike have like numbers. A text's meaning is the average of its pieces'.
2. Each note is cut into passages of about 80 words. Each has a meaning, with the note's name in it.
3. A question gets a meaning too. The notes whose passages point the same way come first, and words a
   passage shares with the question count as well, the rare ones most: no model knows the names of a
   made-up world.

There is no index on disk. It is made in memory in a fraction of a second, a little at a time in the
panel, and after an edit only the changed note is read again.

| 22 December 2026, 4 cores | 686 notes | 10,290 notes |
|---|---|---|
| `recall`, reading every note first | 0.3 s | 3.7 s |

## Why not a bigger model

47 questions were written for a real vault of 686 notes, in other words than the notes use, before
anything was tried on them. How often the right note came first, or in the first few:

| | first | first 3 | first 10 |
|---|---|---|---|
| `find`, the question as typed | 0 | 0 | 0 |
| ranked word search (BM25, endings cut) | 13 | 29 | 35 |
| this plugin | 19 | 31 | 40 |
| a neural network (bge-small-en-v1.5), alone | 19 | 32 | 34 |

The network took 48 seconds on four cores to read what the table reads in a fraction of one. The size of the table and
the weight of shared words were chosen on these same questions, so expect a little less elsewhere, and 47
questions can't tell close results apart.

It knows English only.

## The model

[potion-base-32M](https://huggingface.co/minishlab/potion-base-32M) by Minish Lab, under the MIT licence,
cut to 160 numbers a row and one byte a number. `fetch.py` makes the file, which is
too big to keep in git.

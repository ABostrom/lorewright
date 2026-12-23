# The Linked Notes Archive

Test vaults of linked Markdown notes, with questions whose answers are exact and known in advance,
for anyone building or checking a tool, a script or a model that has to find things in such notes.
Everything in it is invented, and all of it is under the [MIT licence](../../LICENSE), generated vaults
and questions included: use it, change it, train or test on it, publish it.

| Part | What it is | What it asks |
|---|---|---|
| Standard set | 45 vaults: 5 kinds of knowledge base x 200, 1,000 and 5,000 notes x 3 resamples | 1,833 questions of nine kinds, on notes written one tidy way: what does each kind of question cost? |
| Hard set | 30 vaults: the same 5 kinds x about 300 and 2,000 notes x 3 resamples | 2,940 questions of fourteen kinds, nearly all with a trap: who still gets the answer right? |
| Cases | small vaults written by hand in [cases/](cases/) | whatever their author wanted to break |

Each hard vault and case also has a few questions in `reader.jsonl` that no search can settle alone (a fact
a later note replaces, a denial, something no note says, a note that gives the reader orders). They
have exact answers too, and are scored apart, for runs with a model.

## Build it

```sh
cd bench
python3 -m lwbench archive --out data
```

Python 3.10 or later, nothing to install; it takes about three minutes and 700 MB. The files come out the same
byte for byte on every machine: [MANIFEST.tsv](MANIFEST.tsv) and [MANIFEST-hard.tsv](MANIFEST-hard.tsv) hold a
checksum of each vault, and `python3 -m lwbench archive --out data --check` compares your copy with them. For
part of it, add `--parts hard`, `--sizes 200,1000` or `--profiles code-docs`. The suite's own tests
(`python3 -m unittest discover -s tests -t .`) need PyYAML.
Every dataset folder has the vault (`vault/docs/`), and `questions.jsonl`, one question a line:

```json
{"id": "HardCodeDocs300_1/001", "family": "refs", "trap": "link: other words shown",
 "question": "Which notes link to 'X'?", "args": {"note": "X"}, "answer": ["Y", "Z"],
 "rule": "A link to a note is a link however it is written (https://obsidian.md/help/links)."}
```

## Run your own tool on it

Your command is run in the vault's folder once per question, gets the question as a line of JSON on
its standard input, and prints `{"answer": [...]}`:

```sh
python3 -m lwbench try --data data --only Hard --name mytool --cmd "python3 /path/to/mytool.py"
```

That prints the share of questions it got exactly right, by kind of question and by trap, and how many of its
wrong answers came with no sign of trouble. `--methods grep,one-off,saved-script,lorewright-text` runs the
methods we compared beside it (`talon` and `obsidiantools` too, once they are installed: `cargo install talon-cli
--version 0.4.6 --locked`, `pip install obsidiantools==0.11.0`). If the answers were made elsewhere, by a model for example, put them in a file
with a line `{"id": ..., "answer": ...}` for each and run `python3 -m lwbench score --data data --answers mine.jsonl`.

## Add a case

If you know a way of writing notes that breaks tools, add it. Make one file, `cases/<name>.json`:

```json
{"about": "What this is meant to break.",
 "notes": {"Folder/Some Note": "the whole text of the file", "Other": "See [[Some Note]]."},
 "questions": [{"family": "refs", "args": {"note": "Some Note"}, "trap": "a few words", "answer": ["Other"],
                "rule": "Why this is the right answer, with a link to the manual where that decides it."}]}
```

The kinds of question and their arguments are in `wording` in [hard.py](../lwbench/hard.py). A question with
`"question"` and no `"family"` needs a reader. The tests read each case with
[reference.py](../lwbench/reference.py), which knows the rules and shares no code with the generator, and it must
reach your answer. If it does not, one of the two is wrong, and that is worth a discussion in the pull request.

What we ask of a case: invented content only; an answer that follows from a stated rule, not from what some tool
prints; and nothing whose meaning is disputed. We left out links in HTML comments and maths, accents
stored two ways, and a bare `[[Name]]` when two notes share that name, because we could not find a rule that settles them.

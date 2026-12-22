# Example transcripts

One task per family per arm, on the smallest vault of the first seed: every command an arm ran and everything it read. Long outputs are cut at 1,500 characters here (the scores count all of it).

## fantasy-wiki / lookup / naive-grep

Task: `{"note": "Toundkom", "field": "leadership"}`. True answer: `["Woush Laemsim"]`
Arm's answer: `["Woush Laemsim"]`

```
$ find docs -name Toundkom.md
docs/Societies/Toundkom.md
```

```
$ grep -A20 -E '^leadership:' docs/Societies/Toundkom.md
leadership:
  - "[[Woush Laemsim]]"
created: 2026-01-01
updated: 2026-01-01
---
# Toundkom

Toundkom is one of the faction notes.

Its fortunes were tied to [[Byldbresh Curtol]] for a generation.

Few remember that [[Kethdrund Teste]] once held sway here.
```

## fantasy-wiki / refs / naive-grep

Task: `{"note": "Morounshoul Crowning"}`. True answer: `["Quenaerk Graendkhial"]`
Arm's answer: `["Quenaerk Graendkhial"]`

```
$ grep -rlF --include='*.md' '[[Morounshoul Crowning]]' docs
docs/People/Quenaerk Graendkhial.md
```

```
$ grep -rlF --include='*.md' '[[Morounshoul Crowning|' docs

```

## fantasy-wiki / path / naive-grep

Task: `{"a": "Sualdoux Accord", "b": "Drourkgraend Driasyrn"}`. True answer: `4`
Arm's answer: `4`

```
$ find docs -name 'Sualdoux Accord.md'
docs/History/Sualdoux Accord.md
```

```
$ cat 'docs/History/Sualdoux Accord.md'
---
components: [event]
status: draft
involved:
  - "[[Talos Riambril]]"
  - "[[Kialdsiath Thiarklox]]"
place: "[[Dendvale]]"
created: 2026-01-01
updated: 2026-01-01
---
# Sualdoux Accord

Sualdoux Accord is one of the event notes.

Travellers from [[moryldwa massacre]] still speak of it.

Few remember that [[Aldaefil Doutaloum]] once held sway here.

The road toward Kethdrund Teste is long.

Some say Verash Curtol was never what it claimed.

The details are in [[Gouryruth Accord]], which nobody has written.
```

```
$ grep -rliE --include='*.md' '\[\[Sualdoux\ Accord(\||#|\]\])' docs
docs/People/Lounzyrk Thiarklox.md
```

```
$ find docs -name Dendvale.md
docs/Geography/Places/Dendvale.md
```

```
$ cat docs/Geography/Places/Dendvale.md
---
components: [settlement]
status: draft
province: "[[Menshal]]"
created: 2026-01-01
updated: 2026-01-01
---
# Dendvale

Dendvale is one of the settlement notes.

The road toward Biar Horbron is long.

The road toward Pould Lyrntalias is long.
```

```
$ grep -rliE --include='*.md' '\[\[Dendvale(\||#|\]\])' docs
docs/History/Sualdoux Accord.md
docs/History/Myrgrom Massacre.md
docs/People/Foxgurk Sythostias.md
docs/People/Se Lyrntalias.md
docs/People/Shishgourn Wousshom.md
docs/Societies/Yredourn Compact.md
docs/Geography/Regions/Menshal.md
```

```
$ find docs -name 'Lounzyrk Thiarklox.md'
docs/People/Lounzyrk Thiarklox.md
```

```
$ cat 'docs/People/Lounzyrk Thiarklox.md'
---
components: [character]
status: draft
affiliation:
  - "[[Thernkald Order]]"
location: "[[Sialdford]]"
children:
  - "[[Kond Yroxgaer]]"
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Lounzyrk Thiarklox

Lounzyrk Thiarklox is one of the character notes.

Its fortunes were tied to [[sualdoux accord]] for a generation. Even now Sualdoux Accord comes up.
```

```
$ grep -rliE --include='*.md' '\[\[Lounzyrk\ Thiarklox(\||#|\]\])' docs
docs/People/Kond Yroxgaer.md
docs/Geography/Places/Quenousmoor.md
```

```
$ find docs -name 'Aldaefil Doutaloum.md'
docs/People/Aldaefil Doutaloum.md
```

```
$ cat 'docs/People/Aldaefil Doutaloum.md'
---
components: [character]
status: draft
affiliation:
  - "[[Toundkom]]"
location: "[[Draethmoor]]"
children:
  - "[[Bian Biarkbar]]"
parents:
  - "[[Yrirkziath Raeldyth]]"
created: 2026-01-01
updated: 2026-01-01
---
# Aldaefil Doutaloum

Aldaefil Doutaloum is one of the character notes.

Its fortunes were tied to [[Coush Ostorthian]] for a generation.

Travellers from [[wox yroxgaer]] still speak of it.

The road toward Saelddrynd Lyrntalias is long.

Travellers from [[Woush Laemsim|woush]] still speak of it.
```

```
$ grep -rliE --include='*.md' '\[\[Aldaefil\ Doutaloum(\||#|\]\])' docs
docs/History/Khymkes Flood.md
docs/History/Sualdoux Accord.md
docs/People/Yrirkziath Raeldyth.md
docs/People/Fundmorax Curtol.md
docs/People/Bian Biarkbar.md
```

... and 110 more commands.

## fantasy-wiki / neighbourhood / naive-grep

Task: `{"note": "Graeldshae", "kind": "character", "depth": 2}`. True answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`
Arm's answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`

```
$ find docs -name Graeldshae.md
docs/Societies/Graeldshae.md
```

```
$ cat docs/Societies/Graeldshae.md
---
components: [faction]
status: draft
seats_of_power: []
allied_factions: []
leadership:
  - "[[Ostagrar Gymvar]]"
created: 2026-01-01
updated: 2026-01-01
---
# Graeldshae

Graeldshae is one of the faction notes.

Travellers from [[Verark Tuldiath]] still speak of it.

The road toward Dilysh Riambril is long.

Its fortunes were tied to [[Kemwild Tesbas|kemwild]] for a generation.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Graeldshae(\||\]\])' docs
docs/People/Marnlin Tesbas.md
docs/People/Verae Delem.md
docs/People/Quenushond Ostorthian.md
docs/People/Col Khuxshoun.md
docs/People/Dir Dryrkmoum.md
docs/People/Kaezild Tiandaldy.md
docs/People/Putheth Cesresh.md
docs/People/Queneldkhum Doutaloum.md
docs/People/Taenmys Aldaerksym.md
docs/People/Ostagrar Gymvar.md
docs/People/Se Lyrntalias.md
docs/People/Aldirn Verythvox.md
docs/People/Taesh Lyrntalias.md
docs/Geography/Places/Briasvale.md
```

```
$ find docs -name 'Dir Dryrkmoum.md'
docs/People/Dir Dryrkmoum.md
```

```
$ cat 'docs/People/Dir Dryrkmoum.md'
---
components: [character]
status: draft
affiliation:
  - "[[Graeldshae]]"
  - "[[Ostuxaldos Compact]]"
location: "[[Sarmere]]"
children: []
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Dir Dryrkmoum

Dir Dryrkmoum is one of the character notes.

Its fortunes were tied to [[Wer Driasyrn]] for a generation.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Dir\ Dryrkmoum(\||\]\])' docs

```

```
$ find docs -name 'Se Lyrntalias.md'
docs/People/Se Lyrntalias.md
```

```
$ cat 'docs/People/Se Lyrntalias.md'
---
components: [character]
status: draft
affiliation:
  - "[[Moraduld League]]"
  - "[[Graeldshae]]"
location: "[[Dendvale]]"
children: []
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Se Lyrntalias

Se Lyrntalias is one of the character notes.

Its fortunes were tied to [[Kond Yroxgaer]] for a generation.

Few remember that [[Dilysh Riambril]] once held sway here.

Travellers from [[ostagrar gymvar]] still speak of it.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Se\ Lyrntalias(\||\]\])' docs

```

```
$ find docs -name 'Taenmys Aldaerksym.md'
docs/People/Taenmys Aldaerksym.md
```

```
$ cat 'docs/People/Taenmys Aldaerksym.md'
---
components: [character]
status: draft
affiliation:
  - "[[Graeldshae]]"
location: "[[Sarmere]]"
children: []
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Taenmys Aldaerksym

Taenmys Aldaerksym is one of the character notes.

Its fortunes were tied to [[aldouth curtol]] for a generation.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Taenmys\ Aldaerksym(\||\]\])' docs

```

... and 35 more commands.

## fantasy-wiki / filter / naive-grep

Task: `{"kind": "settlement", "f1": "province", "x": "Menshal", "f2": "controlled_by", "y": "Pundthush Compact"}`. True answer: `["Mothholt", "Ziamoor"]`
Arm's answer: `["Mothholt", "Ziamoor"]`

```
$ grep -rlE --include='*.md' '^province: "\[\[Menshal(\||\]\])' docs
docs/Geography/Places/Talunford.md
docs/Geography/Places/Faeshholt.md
docs/Geography/Places/Ziamoor.md
docs/Geography/Places/Dendvale.md
docs/Geography/Places/Bulvale.md
docs/Geography/Places/Kandholt.md
docs/Geography/Places/Graldgate.md
docs/Geography/Places/Sialdford.md
docs/Geography/Places/Mothholt.md
```

```
$ grep -rlE --include='*.md' '^province: "\[\[Menshal(\||\]\])' docs
docs/Geography/Places/Talunford.md
docs/Geography/Places/Faeshholt.md
docs/Geography/Places/Ziamoor.md
docs/Geography/Places/Dendvale.md
docs/Geography/Places/Bulvale.md
docs/Geography/Places/Kandholt.md
docs/Geography/Places/Graldgate.md
docs/Geography/Places/Sialdford.md
docs/Geography/Places/Mothholt.md
```

```
$ grep -H -A12 -E '^(components|controlled_by):' docs/Geography/Places/Talunford.md docs/Geography/Places/Faeshholt.md docs/Geography/Places/Ziamoor.md docs/Geography/Places/Dendvale.md docs/Geography/Places/Bulvale.md docs/Geography/Places/Kandholt.md docs/Geography/Places/Graldgate.md docs/Geography/Places/Sialdford.md docs/Geography/Places/Mothholt.md
docs/Geography/Places/Talunford.md:components: [settlement]
docs/Geography/Places/Talunford.md-status: draft
docs/Geography/Places/Talunford.md-province: "[[Menshal]]"
docs/Geography/Places/Talunford.md-created: 2026-01-01
docs/Geography/Places/Talunford.md-updated: 2026-01-01
docs/Geography/Places/Talunford.md----
docs/Geography/Places/Talunford.md-# Talunford
docs/Geography/Places/Talunford.md-
docs/Geography/Places/Talunford.md-Talunford is one of the settlement notes.
docs/Geography/Places/Talunford.md-
docs/Geography/Places/Talunford.md-Some say Remmorou was never what it claimed.
docs/Geography/Places/Talunford.md-
docs/Geography/Places/Talunford.md-Its fortunes were tied to [[Kaern Raeldyth]] for a generation. Even now Kaern Raeldyth comes up.
--
docs/Geography/Places/Faeshholt.md:components: [settlement]
docs/Geography/Places/Faeshholt.md-status: draft
docs/Geography/Places/Faeshholt.md-aliases:
docs/Geography/Places/Faeshholt.md-  - Zoaldaerk
docs/Geography/Places/Faeshholt.md-province: "[[Menshal]]"
docs/Geography/Places/Faeshholt.md:controlled_by: "[[Toundkom]]"
docs/Geography/Places/Faeshholt.md-created: 2026-01-01
docs/Geography/Places/Faeshholt.md-updated: 2026-01-01
docs/Geography/Places/Faeshholt.md----
docs/Geography/Places/Faeshholt.md-# Faeshholt
docs/Geography/Places/Faeshholt.md-
docs/Geography/Places/Faeshholt.md-Faeshholt is one of the settlement notes.
docs/Geography/Places/Faeshholt.md-
docs/Geography/Places/Faeshholt.md-Its fortunes were tied to [[Gr
... (7034 characters in all)
```

## fantasy-wiki / ancestors / naive-grep

Task: `{"note": "Nixfuld Biarkbar", "field": "parents", "depth": 2}`. True answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`
Arm's answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`

```
$ find docs -name 'Nixfuld Biarkbar.md'
docs/People/Nixfuld Biarkbar.md
```

```
$ cat 'docs/People/Nixfuld Biarkbar.md'
---
components: [character]
status: draft
aliases:
  - Wathlan
affiliation:
  - "[[Khozim League]]"
  - "[[Pundthush Compact]]"
location: "[[Thyldgate]]"
children: []
parents:
  - "[[Fundmorax Curtol]]"
  - "[[Quenourverix Teste]]"
created: 2026-01-01
updated: 2026-01-01
---
# Nixfuld Biarkbar

Nixfuld Biarkbar is one of the character notes.

The road toward Targour Sisoum is long.
```

```
$ find docs -name 'Fundmorax Curtol.md'
docs/People/Fundmorax Curtol.md
```

```
$ cat 'docs/People/Fundmorax Curtol.md'
---
components: [character]
status: draft
affiliation:
  - "[[Ostuxaldos Compact]]"
  - "[[Khozim League]]"
location: "[[Growick]]"
children:
  - "[[Nixfuld Biarkbar]]"
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Fundmorax Curtol

Fundmorax Curtol is one of the character notes.

Few remember that [[Wond Dryrkmoum]] once held sway here. Even now Wond Dryrkmoum comes up.

Few remember that [[Faethvial Lethour|Thiamdral]] once held sway here.

Travellers from [[Aldaefil Doutaloum]] still speak of it.

The road toward Brush Gymvar is long.
```

```
$ find docs -name 'Quenourverix Teste.md'
docs/People/Quenourverix Teste.md
```

```
$ cat 'docs/People/Quenourverix Teste.md'
---
components: [character]
status: draft
aliases:
  - Mankhark
affiliation: []
location: "[[Wyrkholt]]"
children:
  - "[[Nixfuld Biarkbar]]"
parents:
  - "[[Piamcen Cesresh]]"
created: 2026-01-01
updated: 2026-01-01
---
# Quenourverix Teste

Quenourverix Teste is one of the character notes.

Travellers from [[borhend crowning]] still speak of it.
```

## fantasy-wiki / missing / naive-grep

Task: `{}`. True answer: `["Dusvereld Spire", "Gorkkum Codex", "Gouryruth Accord", "Grestym Accord", "Hiarnond Spire", "Nonkae Tower", "Nyldtia Spire", "Quenaelgrax Accord", "Rournostax Codex", "Tialdlaeld Accord", "Tonkher Tower", "Veristou Accord", "Woulostin Codex", "Yrenverk Tower", "Zyfus Accord"]`
Arm's answer: `["Dusvereld Spire", "Gorkkum Codex", "Gouryruth Accord", "Grestym Accord", "Hiarnond Spire", "Nonkae Tower", "Nyldtia Spire", "Quenaelgrax Accord", "Rournostax Codex", "Tialdlaeld Accord", "Tonkher Tower", "Veristou Accord", "Woulostin Codex", "Yrenverk Tower", "Zyfus Accord", "aldirn verythvox", "aldouth curtol", "birn sythostias", "borhend crowning", "briagril zennand", "brush gymvar", "bulvale"`

```
$ comm -23 <(grep -rhoE --include='*.md' '\[\[[^]|#]+' docs | sed 's/\[\[//' | sort -u) <(find docs -name '*.md' -printf '%f\n' | sed 's/\.md$//' | sort -u)
Dusvereld Spire
Gorkkum Codex
Gouryruth Accord
Grestym Accord
Hiarnond Spire
Nonkae Tower
Nyldtia Spire
Quenaelgrax Accord
Rournostax Codex
Tialdlaeld Accord
Tonkher Tower
Veristou Accord
Woulostin Codex
Yrenverk Tower
Zyfus Accord
aldirn verythvox
aldouth curtol
birn sythostias
borhend crowning
briagril zennand
brush gymvar
bulvale
byldbresh curtol
bynnush ratirn
caethhae raeldyth
caethvale
celd fythyrol
cewick
dilysh riambril
faethvial lethour
fythfiark gymvar
griholt
grirnrournosteld
kaern raeldyth
kethdrund teste
khuxmim tuldiath
khymkes flood
kiandkith taluzoum
kon sisoum
kurkbraern curtol
loshyrk dryrkmoum
miam yreshoum
moraduld league
morundkhark aldagaerk
moryldwa massacre
moryqueniath sythostias
moshreld tesbas
nian raeldyth
ostagrar gymvar
pind driasyrn
queneldkhum doutaloum
quenousmoor
raeverum graendkhial
remmorou
romlum aldagaerk
rondaldia zennand
se lyrntalias
shisum lyrntalias
sualdoux accord
syx teste
taenmys aldaerksym
taesh lyrntalias
talurklon order
targour sisoum
timsil teste
tom laemsim
toundkom
virnmorend tiandaldy
vun ostypum
wix lungy
wonaldas tesbas
wox yroxgaer
wuyrend driasyrn
wyrkholt
yredourn compact
yrirkziath raeldyth
```

## fantasy-wiki / unlinked / naive-grep

Task: `{"note": "Se Lyrntalias"}`. True answer: `["Byldbresh Curtol"]`
Arm's answer: `["Byldbresh Curtol"]`

```
$ grep -rnwF --include='*.md' 'Se Lyrntalias' docs | grep -vF '[[Se Lyrntalias'
docs/People/Byldbresh Curtol.md:18:Old songs name Se Lyrntalias among the lost.
docs/People/Se Lyrntalias.md:13:# Se Lyrntalias
docs/People/Se Lyrntalias.md:15:Se Lyrntalias is one of the character notes.
```

## fantasy-wiki / phrase / naive-grep

Task: `{"phrase": "salt toll"}`. True answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`
Arm's answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`

```
$ grep -rliF --include='*.md' 'salt toll' docs
docs/People/Ostiamnia Thiarklox.md
docs/People/Miam Yreshoum.md
```

## fantasy-wiki / lookup / grep

Task: `{"note": "Toundkom", "field": "leadership"}`. True answer: `["Woush Laemsim"]`
Arm's answer: `["Woush Laemsim"]`

```
$ find docs -name Toundkom.md
docs/Societies/Toundkom.md
```

```
$ grep -A20 -E '^leadership:' docs/Societies/Toundkom.md
leadership:
  - "[[Woush Laemsim]]"
created: 2026-01-01
updated: 2026-01-01
---
# Toundkom

Toundkom is one of the faction notes.

Its fortunes were tied to [[Byldbresh Curtol]] for a generation.

Few remember that [[Kethdrund Teste]] once held sway here.
```

## fantasy-wiki / refs / grep

Task: `{"note": "Morounshoul Crowning"}`. True answer: `["Quenaerk Graendkhial"]`
Arm's answer: `["Quenaerk Graendkhial"]`

```
$ find docs -name 'Morounshoul Crowning.md'
docs/History/Morounshoul Crowning.md
```

```
$ grep -rliE --include='*.md' '\[\[Morounshoul\ Crowning(\||#|\]\])' docs
docs/People/Quenaerk Graendkhial.md
```

## fantasy-wiki / path / grep

Task: `{"a": "Sualdoux Accord", "b": "Drourkgraend Driasyrn"}`. True answer: `4`
Arm's answer: `4`

```
$ find docs -name 'Sualdoux Accord.md'
docs/History/Sualdoux Accord.md
```

```
$ cat 'docs/History/Sualdoux Accord.md'
---
components: [event]
status: draft
involved:
  - "[[Talos Riambril]]"
  - "[[Kialdsiath Thiarklox]]"
place: "[[Dendvale]]"
created: 2026-01-01
updated: 2026-01-01
---
# Sualdoux Accord

Sualdoux Accord is one of the event notes.

Travellers from [[moryldwa massacre]] still speak of it.

Few remember that [[Aldaefil Doutaloum]] once held sway here.

The road toward Kethdrund Teste is long.

Some say Verash Curtol was never what it claimed.

The details are in [[Gouryruth Accord]], which nobody has written.
```

```
$ grep -rliE --include='*.md' '\[\[Sualdoux\ Accord(\||#|\]\])' docs
docs/People/Lounzyrk Thiarklox.md
```

```
$ find docs -name Dendvale.md
docs/Geography/Places/Dendvale.md
```

```
$ cat docs/Geography/Places/Dendvale.md
---
components: [settlement]
status: draft
province: "[[Menshal]]"
created: 2026-01-01
updated: 2026-01-01
---
# Dendvale

Dendvale is one of the settlement notes.

The road toward Biar Horbron is long.

The road toward Pould Lyrntalias is long.
```

```
$ grep -rliE --include='*.md' '\[\[Dendvale(\||#|\]\])' docs
docs/History/Sualdoux Accord.md
docs/History/Myrgrom Massacre.md
docs/People/Foxgurk Sythostias.md
docs/People/Se Lyrntalias.md
docs/People/Shishgourn Wousshom.md
docs/Societies/Yredourn Compact.md
docs/Geography/Regions/Menshal.md
```

```
$ find docs -name 'Lounzyrk Thiarklox.md'
docs/People/Lounzyrk Thiarklox.md
```

```
$ cat 'docs/People/Lounzyrk Thiarklox.md'
---
components: [character]
status: draft
affiliation:
  - "[[Thernkald Order]]"
location: "[[Sialdford]]"
children:
  - "[[Kond Yroxgaer]]"
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Lounzyrk Thiarklox

Lounzyrk Thiarklox is one of the character notes.

Its fortunes were tied to [[sualdoux accord]] for a generation. Even now Sualdoux Accord comes up.
```

```
$ grep -rliE --include='*.md' '\[\[Lounzyrk\ Thiarklox(\||#|\]\])' docs
docs/People/Kond Yroxgaer.md
docs/Geography/Places/Quenousmoor.md
```

```
$ find docs -name 'Aldaefil Doutaloum.md'
docs/People/Aldaefil Doutaloum.md
```

```
$ cat 'docs/People/Aldaefil Doutaloum.md'
---
components: [character]
status: draft
affiliation:
  - "[[Toundkom]]"
location: "[[Draethmoor]]"
children:
  - "[[Bian Biarkbar]]"
parents:
  - "[[Yrirkziath Raeldyth]]"
created: 2026-01-01
updated: 2026-01-01
---
# Aldaefil Doutaloum

Aldaefil Doutaloum is one of the character notes.

Its fortunes were tied to [[Coush Ostorthian]] for a generation.

Travellers from [[wox yroxgaer]] still speak of it.

The road toward Saelddrynd Lyrntalias is long.

Travellers from [[Woush Laemsim|woush]] still speak of it.
```

```
$ grep -rliE --include='*.md' '\[\[Aldaefil\ Doutaloum(\||#|\]\])' docs
docs/History/Khymkes Flood.md
docs/History/Sualdoux Accord.md
docs/People/Yrirkziath Raeldyth.md
docs/People/Fundmorax Curtol.md
docs/People/Bian Biarkbar.md
```

... and 110 more commands.

## fantasy-wiki / neighbourhood / grep

Task: `{"note": "Graeldshae", "kind": "character", "depth": 2}`. True answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`
Arm's answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`

```
$ find docs -name Graeldshae.md
docs/Societies/Graeldshae.md
```

```
$ cat docs/Societies/Graeldshae.md
---
components: [faction]
status: draft
seats_of_power: []
allied_factions: []
leadership:
  - "[[Ostagrar Gymvar]]"
created: 2026-01-01
updated: 2026-01-01
---
# Graeldshae

Graeldshae is one of the faction notes.

Travellers from [[Verark Tuldiath]] still speak of it.

The road toward Dilysh Riambril is long.

Its fortunes were tied to [[Kemwild Tesbas|kemwild]] for a generation.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Graeldshae(\||\]\])' docs
docs/People/Marnlin Tesbas.md
docs/People/Verae Delem.md
docs/People/Quenushond Ostorthian.md
docs/People/Col Khuxshoun.md
docs/People/Dir Dryrkmoum.md
docs/People/Kaezild Tiandaldy.md
docs/People/Putheth Cesresh.md
docs/People/Queneldkhum Doutaloum.md
docs/People/Taenmys Aldaerksym.md
docs/People/Ostagrar Gymvar.md
docs/People/Se Lyrntalias.md
docs/People/Aldirn Verythvox.md
docs/People/Taesh Lyrntalias.md
docs/Geography/Places/Briasvale.md
```

```
$ find docs -name 'Dir Dryrkmoum.md'
docs/People/Dir Dryrkmoum.md
```

```
$ cat 'docs/People/Dir Dryrkmoum.md'
---
components: [character]
status: draft
affiliation:
  - "[[Graeldshae]]"
  - "[[Ostuxaldos Compact]]"
location: "[[Sarmere]]"
children: []
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Dir Dryrkmoum

Dir Dryrkmoum is one of the character notes.

Its fortunes were tied to [[Wer Driasyrn]] for a generation.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Dir\ Dryrkmoum(\||\]\])' docs

```

```
$ find docs -name 'Se Lyrntalias.md'
docs/People/Se Lyrntalias.md
```

```
$ cat 'docs/People/Se Lyrntalias.md'
---
components: [character]
status: draft
affiliation:
  - "[[Moraduld League]]"
  - "[[Graeldshae]]"
location: "[[Dendvale]]"
children: []
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Se Lyrntalias

Se Lyrntalias is one of the character notes.

Its fortunes were tied to [[Kond Yroxgaer]] for a generation.

Few remember that [[Dilysh Riambril]] once held sway here.

Travellers from [[ostagrar gymvar]] still speak of it.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Se\ Lyrntalias(\||\]\])' docs

```

```
$ find docs -name 'Taenmys Aldaerksym.md'
docs/People/Taenmys Aldaerksym.md
```

```
$ cat 'docs/People/Taenmys Aldaerksym.md'
---
components: [character]
status: draft
affiliation:
  - "[[Graeldshae]]"
location: "[[Sarmere]]"
children: []
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Taenmys Aldaerksym

Taenmys Aldaerksym is one of the character notes.

Its fortunes were tied to [[aldouth curtol]] for a generation.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Taenmys\ Aldaerksym(\||\]\])' docs

```

... and 35 more commands.

## fantasy-wiki / filter / grep

Task: `{"kind": "settlement", "f1": "province", "x": "Menshal", "f2": "controlled_by", "y": "Pundthush Compact"}`. True answer: `["Mothholt", "Ziamoor"]`
Arm's answer: `["Mothholt", "Ziamoor"]`

```
$ grep -rlE --include='*.md' '^province: "\[\[Menshal(\||\]\])' docs
docs/Geography/Places/Talunford.md
docs/Geography/Places/Faeshholt.md
docs/Geography/Places/Ziamoor.md
docs/Geography/Places/Dendvale.md
docs/Geography/Places/Bulvale.md
docs/Geography/Places/Kandholt.md
docs/Geography/Places/Graldgate.md
docs/Geography/Places/Sialdford.md
docs/Geography/Places/Mothholt.md
```

```
$ grep -rlE --include='*.md' '^province: "\[\[Menshal(\||\]\])' docs
docs/Geography/Places/Talunford.md
docs/Geography/Places/Faeshholt.md
docs/Geography/Places/Ziamoor.md
docs/Geography/Places/Dendvale.md
docs/Geography/Places/Bulvale.md
docs/Geography/Places/Kandholt.md
docs/Geography/Places/Graldgate.md
docs/Geography/Places/Sialdford.md
docs/Geography/Places/Mothholt.md
```

```
$ grep -H -A12 -E '^(components|controlled_by):' docs/Geography/Places/Talunford.md docs/Geography/Places/Faeshholt.md docs/Geography/Places/Ziamoor.md docs/Geography/Places/Dendvale.md docs/Geography/Places/Bulvale.md docs/Geography/Places/Kandholt.md docs/Geography/Places/Graldgate.md docs/Geography/Places/Sialdford.md docs/Geography/Places/Mothholt.md
docs/Geography/Places/Talunford.md:components: [settlement]
docs/Geography/Places/Talunford.md-status: draft
docs/Geography/Places/Talunford.md-province: "[[Menshal]]"
docs/Geography/Places/Talunford.md-created: 2026-01-01
docs/Geography/Places/Talunford.md-updated: 2026-01-01
docs/Geography/Places/Talunford.md----
docs/Geography/Places/Talunford.md-# Talunford
docs/Geography/Places/Talunford.md-
docs/Geography/Places/Talunford.md-Talunford is one of the settlement notes.
docs/Geography/Places/Talunford.md-
docs/Geography/Places/Talunford.md-Some say Remmorou was never what it claimed.
docs/Geography/Places/Talunford.md-
docs/Geography/Places/Talunford.md-Its fortunes were tied to [[Kaern Raeldyth]] for a generation. Even now Kaern Raeldyth comes up.
--
docs/Geography/Places/Faeshholt.md:components: [settlement]
docs/Geography/Places/Faeshholt.md-status: draft
docs/Geography/Places/Faeshholt.md-aliases:
docs/Geography/Places/Faeshholt.md-  - Zoaldaerk
docs/Geography/Places/Faeshholt.md-province: "[[Menshal]]"
docs/Geography/Places/Faeshholt.md:controlled_by: "[[Toundkom]]"
docs/Geography/Places/Faeshholt.md-created: 2026-01-01
docs/Geography/Places/Faeshholt.md-updated: 2026-01-01
docs/Geography/Places/Faeshholt.md----
docs/Geography/Places/Faeshholt.md-# Faeshholt
docs/Geography/Places/Faeshholt.md-
docs/Geography/Places/Faeshholt.md-Faeshholt is one of the settlement notes.
docs/Geography/Places/Faeshholt.md-
docs/Geography/Places/Faeshholt.md-Its fortunes were tied to [[Gr
... (7034 characters in all)
```

## fantasy-wiki / ancestors / grep

Task: `{"note": "Nixfuld Biarkbar", "field": "parents", "depth": 2}`. True answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`
Arm's answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`

```
$ find docs -name 'Nixfuld Biarkbar.md'
docs/People/Nixfuld Biarkbar.md
```

```
$ cat 'docs/People/Nixfuld Biarkbar.md'
---
components: [character]
status: draft
aliases:
  - Wathlan
affiliation:
  - "[[Khozim League]]"
  - "[[Pundthush Compact]]"
location: "[[Thyldgate]]"
children: []
parents:
  - "[[Fundmorax Curtol]]"
  - "[[Quenourverix Teste]]"
created: 2026-01-01
updated: 2026-01-01
---
# Nixfuld Biarkbar

Nixfuld Biarkbar is one of the character notes.

The road toward Targour Sisoum is long.
```

```
$ find docs -name 'Fundmorax Curtol.md'
docs/People/Fundmorax Curtol.md
```

```
$ cat 'docs/People/Fundmorax Curtol.md'
---
components: [character]
status: draft
affiliation:
  - "[[Ostuxaldos Compact]]"
  - "[[Khozim League]]"
location: "[[Growick]]"
children:
  - "[[Nixfuld Biarkbar]]"
parents: []
created: 2026-01-01
updated: 2026-01-01
---
# Fundmorax Curtol

Fundmorax Curtol is one of the character notes.

Few remember that [[Wond Dryrkmoum]] once held sway here. Even now Wond Dryrkmoum comes up.

Few remember that [[Faethvial Lethour|Thiamdral]] once held sway here.

Travellers from [[Aldaefil Doutaloum]] still speak of it.

The road toward Brush Gymvar is long.
```

```
$ find docs -name 'Quenourverix Teste.md'
docs/People/Quenourverix Teste.md
```

```
$ cat 'docs/People/Quenourverix Teste.md'
---
components: [character]
status: draft
aliases:
  - Mankhark
affiliation: []
location: "[[Wyrkholt]]"
children:
  - "[[Nixfuld Biarkbar]]"
parents:
  - "[[Piamcen Cesresh]]"
created: 2026-01-01
updated: 2026-01-01
---
# Quenourverix Teste

Quenourverix Teste is one of the character notes.

Travellers from [[borhend crowning]] still speak of it.
```

## fantasy-wiki / missing / grep

Task: `{}`. True answer: `["Dusvereld Spire", "Gorkkum Codex", "Gouryruth Accord", "Grestym Accord", "Hiarnond Spire", "Nonkae Tower", "Nyldtia Spire", "Quenaelgrax Accord", "Rournostax Codex", "Tialdlaeld Accord", "Tonkher Tower", "Veristou Accord", "Woulostin Codex", "Yrenverk Tower", "Zyfus Accord"]`
Arm's answer: `["dusvereld spire", "gorkkum codex", "gouryruth accord", "grestym accord", "hiarnond spire", "nonkae tower", "nyldtia spire", "quenaelgrax accord", "rournostax codex", "tialdlaeld accord", "tonkher tower", "veristou accord", "woulostin codex", "yrenverk tower", "zyfus accord"]`

```
$ comm -23 <(grep -rhoE --include='*.md' '\[\[[^]|#]+' docs | sed 's/\[\[//' | tr '[:upper:]' '[:lower:]' | sort -u) <(find docs -name '*.md' -printf '%f\n' | sed 's/\.md$//' | tr '[:upper:]' '[:lower:]' | sort -u)
dusvereld spire
gorkkum codex
gouryruth accord
grestym accord
hiarnond spire
nonkae tower
nyldtia spire
quenaelgrax accord
rournostax codex
tialdlaeld accord
tonkher tower
veristou accord
woulostin codex
yrenverk tower
zyfus accord
```

## fantasy-wiki / unlinked / grep

Task: `{"note": "Se Lyrntalias"}`. True answer: `["Byldbresh Curtol"]`
Arm's answer: `["Byldbresh Curtol"]`

```
$ grep -rnwF --include='*.md' 'Se Lyrntalias' docs | sed -E 's/\[\[[^]]*\]\]//g' | grep -wF 'Se Lyrntalias'
docs/People/Byldbresh Curtol.md:18:Old songs name Se Lyrntalias among the lost.
docs/People/Se Lyrntalias.md:13:# Se Lyrntalias
docs/People/Se Lyrntalias.md:15:Se Lyrntalias is one of the character notes.
```

## fantasy-wiki / phrase / grep

Task: `{"phrase": "salt toll"}`. True answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`
Arm's answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`

```
$ grep -rliF --include='*.md' 'salt toll' docs
docs/People/Ostiamnia Thiarklox.md
docs/People/Miam Yreshoum.md
```

## fantasy-wiki / lookup / lorewright

Task: `{"note": "Toundkom", "field": "leadership"}`. True answer: `["Woush Laemsim"]`
Arm's answer: `["Woush Laemsim"]`

```
$ lorewright get Toundkom --fields leadership --json
{"fields":{"leadership":["[[Woush Laemsim]]"]},"name":"Toundkom","path":"Societies/Toundkom.md","traits":["faction"]}
```

## fantasy-wiki / refs / lorewright

Task: `{"note": "Morounshoul Crowning"}`. True answer: `["Quenaerk Graendkhial"]`
Arm's answer: `["Quenaerk Graendkhial"]`

```
$ lorewright refs 'Morounshoul Crowning' --limit 1000000 --json
{"narrowed_by":null,"note":"Morounshoul Crowning","refs":[{"dist":1,"fields":[],"name":"Quenaerk Graendkhial","quote":"Quenaerk Graendkhial: Travellers from Morounshoul Crowning still speak of it.","trait":"character"}]}
```

## fantasy-wiki / path / lorewright

Task: `{"a": "Sualdoux Accord", "b": "Drourkgraend Driasyrn"}`. True answer: `4`
Arm's answer: `4`

```
$ lorewright chains 'Sualdoux Accord' 'Drourkgraend Driasyrn' --max 1 --len 12 --short --through-hubs --json
{"chains":[[{"back":[],"from":"Sualdoux Accord","fwd":["place"],"quote":null,"to":"Dendvale"},{"back":["location"],"from":"Dendvale","fwd":[],"quote":null,"to":"Se Lyrntalias"},{"back":[],"from":"Se Lyrntalias","fwd":["affiliation"],"quote":null,"to":"Moraduld League"},{"back":["affiliation"],"from":"Moraduld League","fwd":["text"],"quote":null,"to":"Drourkgraend Driasyrn"}]],"from":"Sualdoux Accord","to":"Drourkgraend Driasyrn"}
```

## fantasy-wiki / neighbourhood / lorewright

Task: `{"note": "Graeldshae", "kind": "character", "depth": 2}`. True answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`
Arm's answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`

```
$ lorewright around Graeldshae --depth 2 --no-text --through-hubs --where character --limit 1000000 --json
{"count":24,"depth":2,"narrowed_by":"(character)","not_walked_through":[],"note":"Graeldshae","notes":[{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Aldirn Verythvox","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Col Khuxshoun","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Dir Dryrkmoum","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Kaezild Tiandaldy","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Marnlin Tesbas","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":["leadership"],"hub":false,"name":"Ostagrar Gymvar","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Putheth Cesresh","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Queneldkhum Doutaloum","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Quenushond Ostorthian","trait":"character","via":"Graeldshae"},{"back":["affiliation"],"by_fields":true,"dist":1,"fwd":[],"hub":false,"name":"Se Lyrntalias","trait":"character","via":"Graeldshae"},{"back":["affilia
... (3502 characters in all)
```

## fantasy-wiki / filter / lorewright

Task: `{"kind": "settlement", "f1": "province", "x": "Menshal", "f2": "controlled_by", "y": "Pundthush Compact"}`. True answer: `["Mothholt", "Ziamoor"]`
Arm's answer: `["Mothholt", "Ziamoor"]`

```
$ lorewright query 'settlement && province == [[Menshal]] && controlled_by contains [[Pundthush Compact]]' --limit 1000000 --json
[{"name":"Mothholt","path":"Geography/Places/Mothholt.md"},{"name":"Ziamoor","path":"Geography/Places/Ziamoor.md"}]
```

## fantasy-wiki / ancestors / lorewright

Task: `{"note": "Nixfuld Biarkbar", "field": "parents", "depth": 2}`. True answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`
Arm's answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`

```
$ lorewright get 'Nixfuld Biarkbar' --fields parents --json
{"fields":{"parents":["[[Fundmorax Curtol]]","[[Quenourverix Teste]]"]},"name":"Nixfuld Biarkbar","path":"People/Nixfuld Biarkbar.md","traits":["character"]}
```

```
$ lorewright get 'Fundmorax Curtol' --fields parents --json
{"fields":{"parents":[]},"name":"Fundmorax Curtol","path":"People/Fundmorax Curtol.md","traits":["character"]}
```

```
$ lorewright get 'Quenourverix Teste' --fields parents --json
{"fields":{"parents":["[[Piamcen Cesresh]]"]},"name":"Quenourverix Teste","path":"People/Quenourverix Teste.md","traits":["character"]}
```

## fantasy-wiki / missing / lorewright

Task: `{}`. True answer: `["Dusvereld Spire", "Gorkkum Codex", "Gouryruth Accord", "Grestym Accord", "Hiarnond Spire", "Nonkae Tower", "Nyldtia Spire", "Quenaelgrax Accord", "Rournostax Codex", "Tialdlaeld Accord", "Tonkher Tower", "Veristou Accord", "Woulostin Codex", "Yrenverk Tower", "Zyfus Accord"]`
Arm's answer: `["Dusvereld Spire", "Gorkkum Codex", "Gouryruth Accord", "Grestym Accord", "Hiarnond Spire", "Nonkae Tower", "Nyldtia Spire", "Quenaelgrax Accord", "Rournostax Codex", "Tialdlaeld Accord", "Tonkher Tower", "Veristou Accord", "Woulostin Codex", "Yrenverk Tower", "Zyfus Accord"]`

```
$ lorewright missing --limit 1000000 --json
{"missing":[{"from":["Celd Fythyrol"],"links":1,"name":"Dusvereld Spire"},{"from":["Virnmorend Tiandaldy"],"links":1,"name":"Gorkkum Codex"},{"from":["Sualdoux Accord"],"links":1,"name":"Gouryruth Accord"},{"from":["Aldous Thiarklox"],"links":1,"name":"Grestym Accord"},{"from":["Bus Thiarklox"],"links":1,"name":"Hiarnond Spire"},{"from":["Verondcin Accord"],"links":1,"name":"Nonkae Tower"},{"from":["Drould Ostypum"],"links":1,"name":"Nyldtia Spire"},{"from":["Raeldviark Gymvar"],"links":1,"name":"Quenaelgrax Accord"},{"from":["Tu Ratirn"],"links":1,"name":"Rournostax Codex"},{"from":["Fia Driasyrn"],"links":1,"name":"Tialdlaeld Accord"},{"from":["Ostuxaldos Compact"],"links":1,"name":"Tonkher Tower"},{"from":["Kemwild Tesbas"],"links":1,"name":"Veristou Accord"},{"from":["Byldbresh Curtol"],"links":1,"name":"Woulostin Codex"},{"from":["Khythshou Horbron"],"links":1,"name":"Yrenverk Tower"},{"from":["Wonaldas Tesbas"],"links":1,"name":"Zyfus Accord"}],"total":15}
```

## fantasy-wiki / unlinked / lorewright

Task: `{"note": "Se Lyrntalias"}`. True answer: `["Byldbresh Curtol"]`
Arm's answer: `["Byldbresh Curtol"]`

```
$ lorewright mentions 'Se Lyrntalias' --limit 1000000 --json
[{"line":18,"name":"Byldbresh Curtol","path":"People/Byldbresh Curtol.md","said":"Se Lyrntalias","text":"Old songs name Se Lyrntalias among the lost."}]
```

## fantasy-wiki / phrase / lorewright

Task: `{"phrase": "salt toll"}`. True answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`
Arm's answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`

```
$ lorewright find 'salt toll' --body --limit 1000000 --json
{"hits":[{"field":null,"heading":"Ostiamnia Thiarklox","line":25,"name":"Ostiamnia Thiarklox","path":"People/Ostiamnia Thiarklox.md","text":"This touches the salt toll as well.","trait":"character"},{"field":null,"heading":"Miam Yreshoum","line":23,"name":"Miam Yreshoum","path":"People/Miam Yreshoum.md","text":"This touches the salt toll as well.","trait":"character"}],"lines":2,"narrowed_by":null,"notes":2,"query":"\"salt toll\""}
```

## fantasy-wiki / lookup / lorewright-text

Task: `{"note": "Toundkom", "field": "leadership"}`. True answer: `["Woush Laemsim"]`
Arm's answer: `["Woush Laemsim"]`

```
$ lorewright get Toundkom --fields leadership
Toundkom (Societies/Toundkom.md)
leadership: [[Woush Laemsim]]
```

## fantasy-wiki / refs / lorewright-text

Task: `{"note": "Morounshoul Crowning"}`. True answer: `["Quenaerk Graendkhial"]`
Arm's answer: `["Quenaerk Graendkhial"]`

```
$ lorewright refs 'Morounshoul Crowning' --limit 1000000
Morounshoul Crowning (event): linked from 1 note
in the text:
  Quenaerk Graendkhial (character): "Quenaerk Graendkhial: Travellers from Morounshoul Crowning still speak of it."
```

## fantasy-wiki / path / lorewright-text

Task: `{"a": "Sualdoux Accord", "b": "Drourkgraend Driasyrn"}`. True answer: `4`
Arm's answer: `4`

```
$ lorewright chains 'Sualdoux Accord' 'Drourkgraend Driasyrn' --max 1 --len 12 --short --through-hubs
Sualdoux Accord to Drourkgraend Driasyrn: 1 way, shortest 4 steps
1. Sualdoux Accord -place-> Dendvale <-location- Se Lyrntalias -affiliation-> Moraduld League <-affiliation- Drourkgraend Driasyrn
```

## fantasy-wiki / neighbourhood / lorewright-text

Task: `{"note": "Graeldshae", "kind": "character", "depth": 2}`. True answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`
Arm's answer: `["Aldirn Verythvox", "Briagril Zennand", "Brush Gymvar", "Byldbresh Curtol", "Col Khuxshoun", "Dir Dryrkmoum", "Fildmorond Tiandaldy", "Kaezild Tiandaldy", "Khi Tilostul", "Kialdsiath Thiarklox", "Lus Wousshom", "Marnlin Tesbas", "Morysh Lethour", "Ostagrar Gymvar", "Putheth Cesresh", "Quenaerk Graendkhial", "Queneldkhum Doutaloum", "Quenushond Ostorthian", "Se Lyrntalias", "Taenmys Aldaerksym", "`

```
$ lorewright around Graeldshae --depth 2 --no-text --through-hubs --where character --limit 1000000
Graeldshae (faction): 24 notes within 2 steps matching (character)
1 step:
  character: <-affiliation- Aldirn Verythvox; <-affiliation- Col Khuxshoun; <-affiliation- Dir Dryrkmoum; <-affiliation- Kaezild Tiandaldy; <-affiliation- Marnlin Tesbas; -leadership-> Ostagrar Gymvar; <-affiliation- Putheth Cesresh; <-affiliation- Queneldkhum Doutaloum; <-affiliation- Quenushond Ostorthian; <-affiliation- Se Lyrntalias; <-affiliation- Taenmys Aldaerksym; <-affiliation- Taesh Lyrntalias; <-affiliation- Verae Delem
2 steps:
  character: Briagril Zennand (via Marnlin Tesbas); Brush Gymvar (via Putheth Cesresh); Byldbresh Curtol (via Taesh Lyrntalias); Fildmorond Tiandaldy (via Putheth Cesresh); Khi Tilostul (via Aldirn Verythvox); Kialdsiath Thiarklox (via Briasvale); Lus Wousshom (via Briasvale); Morysh Lethour (via Aldirn Verythvox); Quenaerk Graendkhial (via Quenushond Ostorthian); Torbin Lethour (via Kaezild Tiandaldy); Verymold Aldaerksym (via Kaezild Tiandaldy)
```

## fantasy-wiki / filter / lorewright-text

Task: `{"kind": "settlement", "f1": "province", "x": "Menshal", "f2": "controlled_by", "y": "Pundthush Compact"}`. True answer: `["Mothholt", "Ziamoor"]`
Arm's answer: `["Mothholt", "Ziamoor"]`

```
$ lorewright query 'settlement && province == [[Menshal]] && controlled_by contains [[Pundthush Compact]]' --limit 1000000
Mothholt
Ziamoor
```

## fantasy-wiki / ancestors / lorewright-text

Task: `{"note": "Nixfuld Biarkbar", "field": "parents", "depth": 2}`. True answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`
Arm's answer: `["Fundmorax Curtol", "Piamcen Cesresh", "Quenourverix Teste"]`

```
$ lorewright get 'Nixfuld Biarkbar' --fields parents
Nixfuld Biarkbar (People/Nixfuld Biarkbar.md)
parents: [[Fundmorax Curtol]]; [[Quenourverix Teste]]
```

```
$ lorewright get 'Fundmorax Curtol' --fields parents
Fundmorax Curtol (People/Fundmorax Curtol.md)
parents:
```

```
$ lorewright get 'Quenourverix Teste' --fields parents
Quenourverix Teste (People/Quenourverix Teste.md)
parents: [[Piamcen Cesresh]]
```

## fantasy-wiki / missing / lorewright-text

Task: `{}`. True answer: `["Dusvereld Spire", "Gorkkum Codex", "Gouryruth Accord", "Grestym Accord", "Hiarnond Spire", "Nonkae Tower", "Nyldtia Spire", "Quenaelgrax Accord", "Rournostax Codex", "Tialdlaeld Accord", "Tonkher Tower", "Veristou Accord", "Woulostin Codex", "Yrenverk Tower", "Zyfus Accord"]`
Arm's answer: `["Dusvereld Spire", "Gorkkum Codex", "Gouryruth Accord", "Grestym Accord", "Hiarnond Spire", "Nonkae Tower", "Nyldtia Spire", "Quenaelgrax Accord", "Rournostax Codex", "Tialdlaeld Accord", "Tonkher Tower", "Veristou Accord", "Woulostin Codex", "Yrenverk Tower", "Zyfus Accord"]`

```
$ lorewright missing --limit 1000000
  1  Dusvereld Spire  <- Celd Fythyrol
  1  Gorkkum Codex  <- Virnmorend Tiandaldy
  1  Gouryruth Accord  <- Sualdoux Accord
  1  Grestym Accord  <- Aldous Thiarklox
  1  Hiarnond Spire  <- Bus Thiarklox
  1  Nonkae Tower  <- Verondcin Accord
  1  Nyldtia Spire  <- Drould Ostypum
  1  Quenaelgrax Accord  <- Raeldviark Gymvar
  1  Rournostax Codex  <- Tu Ratirn
  1  Tialdlaeld Accord  <- Fia Driasyrn
  1  Tonkher Tower  <- Ostuxaldos Compact
  1  Veristou Accord  <- Kemwild Tesbas
  1  Woulostin Codex  <- Byldbresh Curtol
  1  Yrenverk Tower  <- Khythshou Horbron
  1  Zyfus Accord  <- Wonaldas Tesbas
15 unwritten link targets
```

## fantasy-wiki / unlinked / lorewright-text

Task: `{"note": "Se Lyrntalias"}`. True answer: `["Byldbresh Curtol"]`
Arm's answer: `["Byldbresh Curtol"]`

```
$ lorewright mentions 'Se Lyrntalias' --limit 1000000
Byldbresh Curtol:18  Old songs name Se Lyrntalias among the lost.
1 unlinked mentions
```

## fantasy-wiki / phrase / lorewright-text

Task: `{"phrase": "salt toll"}`. True answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`
Arm's answer: `["Miam Yreshoum", "Ostiamnia Thiarklox"]`

```
$ lorewright find 'salt toll' --body --limit 1000000
"salt toll": 2 lines in 2 notes
Ostiamnia Thiarklox (character)
  Ostiamnia Thiarklox: This touches the salt toll as well.
Miam Yreshoum (character)
  Miam Yreshoum: This touches the salt toll as well.
```

## code-docs / lookup / naive-grep

Task: `{"note": "Team Quenashyrol", "field": "leads"}`. True answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`
Arm's answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`

```
$ find docs -name 'Team Quenashyrol.md'
docs/Teams/Team Quenashyrol.md
```

```
$ grep -A20 -E '^leads:' 'docs/Teams/Team Quenashyrol.md'
leads:
  - "[[Tiax Moushnyth]]"
  - "[[Kyl Moroldhax]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Quenashyrol

Team Quenashyrol is one of the team notes.

See [[Team Bryxyrex|Yraemhir]] for the details.

Nobody is sure bal_model is still used here.
```

## code-docs / refs / naive-grep

Task: `{"note": "POST moms"}`. True answer: `["Tamfoul Leshesh", "braem-gateway"]`
Arm's answer: `["Tamfoul Leshesh", "braem-gateway"]`

```
$ grep -rlF --include='*.md' '[[POST moms]]' docs
docs/People/Tamfoul Leshesh.md
docs/Services/braem-gateway.md
```

```
$ grep -rlF --include='*.md' '[[POST moms|' docs

```

## code-docs / path / naive-grep

Task: `{"a": "griam_client", "b": "aldold_io"}`. True answer: `2`
Arm's answer: `2`

```
$ find docs -name griam_client.md
docs/Modules/griam_client.md
```

```
$ cat docs/Modules/griam_client.md
---
components: [module]
status: draft
area: "[[Kem Search]]"
used_by: []
depends_on:
  - "[[vera_store]]"
  - "[[vu_store]]"
  - "[[verae_store]]"
owner: "[[Team Herkketh]]"
created: 2026-01-01
updated: 2026-01-01
---
# griam_client

griam_client is one of the module notes.

This calls into [[ca_core|ca_core]] on every request.

This calls into [[gald-api]] on every request.
```

```
$ grep -rliE --include='*.md' '\[\[griam_client(\||#|\]\])' docs
docs/Modules/vera_store.md
docs/Modules/verae_store.md
docs/Modules/bal_model.md
docs/Modules/vu_store.md
docs/People/Talish Cyrveraern.md
docs/Areas/Kem Search.md
docs/Decisions/ADR 992 Yrohould.md
```

```
$ find docs -name 'Team Herkketh.md'
docs/Teams/Team Herkketh.md
```

```
$ cat 'docs/Teams/Team Herkketh.md'
---
components: [team]
status: draft
members:
  - "[[Dourosty Fiaquener]]"
  - "[[Veroum Moushnyth]]"
  - "[[Queneshfaem Rysvem]]"
  - "[[Fex Fiaquener]]"
  - "[[Talish Cyrveraern]]"
  - "[[Talaex Sythe]]"
  - "[[Terk Shirkher]]"
leads:
  - "[[Talaex Sythe]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Herkketh

Team Herkketh is one of the team notes.

This calls into [[talu_io]] on every request.
```

```
$ grep -rliE --include='*.md' '\[\[Team\ Herkketh(\||#|\]\])' docs
docs/Modules/osta_store.md
docs/Modules/du_client.md
docs/Modules/thyrn_io.md
docs/Modules/dras_core.md
docs/Modules/war_model.md
docs/Modules/shem_model.md
docs/Modules/shaer_util.md
docs/Modules/kou_io.md
docs/Modules/drork_client.md
docs/Modules/los_core.md
docs/Modules/draern_core.md
docs/Modules/verae_store.md
docs/Modules/khuld_util.md
docs/Modules/griam_client.md
docs/Modules/broun_core.md
docs/Modules/aldeth_core.md
docs/Modules/hond_util.md
docs/Modules/sian_io.md
docs/People/Terk Shirkher.md
docs/People/Dourosty Fiaquener.md
docs/People/Talish Cyrveraern.md
docs/People/Talaex Sythe.md
docs/People/Queneshfaem Rysvem.md
docs/People/Veroum Moushnyth.md
docs/People/Fex Fiaquener.md
docs/Services/vond-worker.md
docs/Services/tias-gateway.md
docs/Services/braem-gateway.md
docs/Decisions/ADR 090 Kundgri.md
```

```
$ find docs -name 'ADR 992 Yrohould.md'
docs/Decisions/ADR 992 Yrohould.md
```

```
$ cat 'docs/Decisions/ADR 992 Yrohould.md'
---
components: [decision]
status: draft
affects:
  - "[[za_store]]"
  - "[[griam_client]]"
decided_by:
  - "[[Biald Fiaquener]]"
  - "[[Kermorork Aldybrol]]"
created: 2026-01-01
updated: 2026-01-01
---
# ADR 992 Yrohould

ADR 992 Yrohould is one of the decision notes.

This calls into [[wex_client]] on every request. Even now wex_client comes up.

A comment in the code points at mark_core.
```

```
$ grep -rliE --include='*.md' '\[\[ADR\ 992\ Yrohould(\||#|\]\])' docs
docs/Modules/yra_client.md
```

```
$ find docs -name ca_core.md
docs/Modules/ca_core.md
```

```
$ cat docs/Modules/ca_core.md
---
components: [module]
status: draft
area: "[[Lish Identity]]"
used_by:
  - "[[brund_model]]"
  - "[[talaes_client]]"
  - "[[kash_model]]"
depends_on: []
owner: "[[Team Bryxyrex]]"
created: 2026-01-01
updated: 2026-01-01
---
# ca_core

ca_core is one of the module notes.

This calls into [[talas_model]] on every request. Even now talas_model comes up.

The details are in [[Grianbaeth Migration]], which nobody has written.
```

```
$ grep -rliE --include='*.md' '\[\[ca_core(\||#|\]\])' docs
docs/Modules/broun.md
docs/Modules/los_core.md
docs/Modules/brund_model.md
docs/Modules/griam_client.md
docs/Modules/talaes_client.md
docs/Modules/kash_model.md
docs/Areas/Lish Identity.md
docs/Decisions/ADR 583 Moraemdax.md
```

... and 15 more commands.

## code-docs / neighbourhood / naive-grep

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ find docs -name 'Team Lialiax.md'
docs/Teams/Team Lialiax.md
```

```
$ cat 'docs/Teams/Team Lialiax.md'
---
components: [team]
status: draft
members:
  - "[[Dum Khushtyrk]]"
  - "[[Liarnbae Rysvem]]"
  - "[[Tourk Shyrnzim]]"
  - "[[Thil Gouthostus]]"
  - "[[Hyth Talouldveror]]"
  - "[[Mush Musve]]"
  - "[[Hon Sythe]]"
leads:
  - "[[Liarnbae Rysvem]]"
  - "[[Mush Musve]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Lialiax

Team Lialiax is one of the team notes.

This calls into [[draern_core]] on every request. Even now draern_core comes up.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Team\ Lialiax(\||\]\])' docs
docs/Modules/shir_core.md
docs/Modules/talo_model.md
docs/Modules/thaes_client.md
docs/Modules/fath_io.md
docs/Modules/graeld_client.md
docs/Modules/curk_client.md
docs/Modules/gul_store.md
docs/Modules/land_util.md
docs/Modules/nex_core.md
docs/Modules/cal_core.md
docs/Modules/kash_model.md
docs/Modules/ce_store.md
docs/Modules/mark_core.md
docs/Modules/bal_model.md
docs/People/Tourk Shyrnzim.md
docs/People/Dum Khushtyrk.md
docs/People/Hon Sythe.md
docs/People/Thil Gouthostus.md
docs/People/Liarnbae Rysvem.md
docs/People/Mush Musve.md
docs/People/Hyth Talouldveror.md
docs/Services/gys-gateway.md
docs/Services/lex-gateway.md
```

```
$ find docs -name lex-gateway.md
docs/Services/lex-gateway.md
```

```
$ cat docs/Services/lex-gateway.md
---
components: [service]
status: draft
built_from:
  - "[[pox_store]]"
  - "[[talu_io]]"
  - "[[bal_model]]"
owner: "[[Team Lialiax]]"
apis: []
created: 2026-01-01
updated: 2026-01-01
---
# lex-gateway

lex-gateway is one of the service notes.

Nobody is sure griam_client is still used here.

This touches the hot path as well.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[lex\-gateway(\||\]\])' docs

```

```
$ find docs -name kash_model.md
docs/Modules/kash_model.md
```

```
$ cat docs/Modules/kash_model.md
---
components: [module]
status: draft
area: "[[Ostour Search]]"
used_by:
  - "[[nourn_store]]"
  - "[[bal_model]]"
depends_on:
  - "[[zyth_client]]"
  - "[[ca_core]]"
  - "[[drork_client]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# kash_model

kash_model is one of the module notes.

This calls into [[POST hiands]] on every request.

It was split out of [[ADR 245 Shurnbrild|adr]] last year. Even now ADR 245 Shurnbrild comes up.

See [[PUT yryrs]] for the details.

The old notes still mention Team Quenashyrol.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[kash_model(\||\]\])' docs
docs/Modules/ca_core.md
docs/Modules/drork_client.md
docs/Modules/nourn_store.md
docs/Modules/zyth_client.md
docs/Modules/bal_model.md
docs/Areas/Ostour Search.md
```

```
$ find docs -name 'Dum Khushtyrk.md'
docs/People/Dum Khushtyrk.md
```

```
$ cat 'docs/People/Dum Khushtyrk.md'
---
components: [person]
status: draft
team: "[[Team Lialiax]]"
reviews:
  - "[[aldou_model]]"
  - "[[talaes_client]]"
  - "[[pox_store]]"
created: 2026-01-01
updated: 2026-01-01
---
# Dum Khushtyrk

Dum Khushtyrk is one of the person notes.

The old notes still mention morosh_model.

This touches the blue green deploy as well.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Dum\ Khushtyrk(\||\]\])' docs
docs/Teams/Team Lialiax.md
```

... and 62 more commands.

## code-docs / filter / naive-grep

Task: `{"kind": "module", "f1": "area", "x": "Ostour Search", "f2": "owner", "y": "Team Talaeldmorel"}`. True answer: `["rix_util"]`
Arm's answer: `["rix_util"]`

```
$ grep -rlE --include='*.md' '^area: "\[\[Ostour\ Search(\||\]\])' docs
docs/Modules/shir_core.md
docs/Modules/aldond_store.md
docs/Modules/bynd_store.md
docs/Modules/cial_io.md
docs/Modules/thia_client.md
docs/Modules/dras_core.md
docs/Modules/quenim_model.md
docs/Modules/nis_store.md
docs/Modules/kou_io.md
docs/Modules/drork_client.md
docs/Modules/wex_client.md
docs/Modules/khuld_util.md
docs/Modules/shuld_io.md
docs/Modules/kash_model.md
docs/Modules/zu_util.md
docs/Modules/zyth_client.md
docs/Modules/hond_util.md
docs/Modules/sian_io.md
docs/Modules/viath_util.md
docs/Modules/rix_util.md
```

```
$ grep -rlE --include='*.md' '^area: "\[\[Ostour\ Search(\||\]\])' docs
docs/Modules/shir_core.md
docs/Modules/aldond_store.md
docs/Modules/bynd_store.md
docs/Modules/cial_io.md
docs/Modules/thia_client.md
docs/Modules/dras_core.md
docs/Modules/quenim_model.md
docs/Modules/nis_store.md
docs/Modules/kou_io.md
docs/Modules/drork_client.md
docs/Modules/wex_client.md
docs/Modules/khuld_util.md
docs/Modules/shuld_io.md
docs/Modules/kash_model.md
docs/Modules/zu_util.md
docs/Modules/zyth_client.md
docs/Modules/hond_util.md
docs/Modules/sian_io.md
docs/Modules/viath_util.md
docs/Modules/rix_util.md
```

```
$ grep -H -A12 -E '^(components|owner):' docs/Modules/shir_core.md docs/Modules/aldond_store.md docs/Modules/bynd_store.md docs/Modules/cial_io.md docs/Modules/thia_client.md docs/Modules/dras_core.md docs/Modules/quenim_model.md docs/Modules/nis_store.md docs/Modules/kou_io.md docs/Modules/drork_client.md docs/Modules/wex_client.md docs/Modules/khuld_util.md docs/Modules/shuld_io.md docs/Modules/kash_model.md docs/Modules/zu_util.md docs/Modules/zyth_client.md docs/Modules/hond_util.md docs/Modules/sian_io.md docs/Modules/viath_util.md docs/Modules/rix_util.md
docs/Modules/shir_core.md:components: [module]
docs/Modules/shir_core.md-status: draft
docs/Modules/shir_core.md-area: "[[Ostour Search]]"
docs/Modules/shir_core.md-used_by:
docs/Modules/shir_core.md-  - "[[dound_model]]"
docs/Modules/shir_core.md-depends_on:
docs/Modules/shir_core.md-  - "[[aldold_io]]"
docs/Modules/shir_core.md:owner: "[[Team Lialiax]]"
docs/Modules/shir_core.md-created: 2026-01-01
docs/Modules/shir_core.md-updated: 2026-01-01
docs/Modules/shir_core.md----
docs/Modules/shir_core.md-# shir_core
docs/Modules/shir_core.md-
docs/Modules/shir_core.md-shir_core is one of the module notes.
docs/Modules/shir_core.md-
docs/Modules/shir_core.md-It was split out of [[aldeth_core]] last year. Even now aldeth_core comes up.
--
docs/Modules/aldond_store.md:components: [module]
docs/Modules/aldond_store.md-status: draft
docs/Modules/aldond_store.md-area: "[[Ostour Search]]"
docs/Modules/aldond_store.md-used_by:
docs/Modules/aldond_store.md-  - "[[vera_store]]"
docs/Modules/aldond_store.md-  - "[[thyrn_io]]"
docs/Modules/aldond_store.md-  - "[[dound_model]]"
docs/Modules/aldond_store.md-  - "[[brul_util]]"
docs/Modules/aldond_store.md-  - "[[quenim_model]]"
docs/Modules/aldond_store.md-depends_on:
docs/Modules/aldond_store.md-  - "[[aldold_io]]"
docs/Modules/aldond_store.md-  - "[[loush_client]]"
docs/Modules/aldond_store.md:owner: "[[Team Bryxyrex]]"
docs/Modules/aldond_store.md-created: 2026-01-01
docs/Modules/aldond_store.md-updated: 2026-01-01
docs/Modules/aldond_store
... (18404 characters in all)
```

## code-docs / ancestors / naive-grep

Task: `{"note": "gould_store", "field": "depends_on", "depth": 2}`. True answer: `["dras_core", "land_util", "zyth_client"]`
Arm's answer: `["dras_core", "land_util", "zyth_client"]`

```
$ find docs -name gould_store.md
docs/Modules/gould_store.md
```

```
$ cat docs/Modules/gould_store.md
---
components: [module]
status: draft
area: "[[Draes Payments]]"
used_by:
  - "[[grous_util]]"
depends_on:
  - "[[dras_core]]"
  - "[[land_util]]"
owner: "[[Team Bryxyrex]]"
created: 2026-01-01
updated: 2026-01-01
---
# gould_store

gould_store is one of the module notes.

See [[GET moriass]] for the details.

A comment in the code points at Kermorork Aldybrol.

It was split out of [[braem-gateway]] last year.
```

```
$ find docs -name dras_core.md
docs/Modules/dras_core.md
```

```
$ cat docs/Modules/dras_core.md
---
components: [module]
status: draft
area: "[[Ostour Search]]"
used_by:
  - "[[vera_store]]"
  - "[[cal_core]]"
  - "[[cial_io]]"
  - "[[be_store]]"
  - "[[gould_store]]"
  - "[[talas_model]]"
depends_on: []
owner: "[[Team Herkketh]]"
created: 2026-01-01
updated: 2026-01-01
---
# dras_core

dras_core is one of the module notes.

See [[tias-gateway]] for the details.

Nobody is sure vend-worker is still used here.
```

```
$ find docs -name land_util.md
docs/Modules/land_util.md
```

```
$ cat docs/Modules/land_util.md
---
components: [module]
status: draft
area: "[[Kem Search]]"
used_by:
  - "[[gould_store]]"
  - "[[thaes_client]]"
  - "[[viath_util]]"
depends_on:
  - "[[zyth_client]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# land_util

land_util is one of the module notes.

See [[Kermorork Aldybrol]] for the details.

See [[ce_store]] for the details.

This touches the blue green deploy as well.
```

## code-docs / missing / naive-grep

Task: `{}`. True answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`
Arm's answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC", "adr 132 gaelfynd", "adr 245 shurnbrild", "adr 282 nymkhil", "adr 337 tirtae", "adr 637 aldarksen", "adr 735 veranddriarn", "dum khushtyrk", "fex fiaquener", "get biars", "get gunds", "get ostuss", "get va`

```
$ comm -23 <(grep -rhoE --include='*.md' '\[\[[^]|#]+' docs | sed 's/\[\[//' | sort -u) <(find docs -name '*.md' -printf '%f\n' | sed 's/\.md$//' | sort -u)
Aldaelnourn Runbook
Burgrin RFC
Grianbaeth Migration
Hala Migration
Naernrul Runbook
Ostournwour Runbook
Rialpou Migration
Rianvor Spec
Thaetalu RFC
Zishostysh RFC
adr 132 gaelfynd
adr 245 shurnbrild
adr 282 nymkhil
adr 337 tirtae
adr 637 aldarksen
adr 735 veranddriarn
dum khushtyrk
fex fiaquener
get biars
get gunds
get ostuss
get valds
gourquenin daezae
his gaxgith
kermorork aldybrol
kush yrahush
kyl moroldhax
lamnaerk sourknaeth
lax yrimpond
liarnbae rysvem
ostour search
post luss
post ostyths
post tuths
put nyxs
put shiarks
put zals
queneshfaem rysvem
team herkketh
team talaeldmorel
terk shirkher
veroum moushnyth
```

## code-docs / unlinked / naive-grep

Task: `{"note": "dyrn_core"}`. True answer: `["vound-api"]`
Arm's answer: `[]`

```
$ grep -rnwF --include='*.md' dyrn_core docs | grep -vF '[[dyrn_core'
docs/Modules/dyrn_core.md:14:# dyrn_core
docs/Modules/dyrn_core.md:16:dyrn_core is one of the module notes.
```

## code-docs / phrase / naive-grep

Task: `{"phrase": "hot path"}`. True answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`
Arm's answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`

```
$ grep -rliF --include='*.md' 'hot path' docs
docs/People/Aldold Cyrveraern.md
docs/Services/lex-gateway.md
docs/Teams/Team Talaeldmorel.md
docs/Decisions/ADR 789 Khoxostond.md
```

## code-docs / lookup / grep

Task: `{"note": "Team Quenashyrol", "field": "leads"}`. True answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`
Arm's answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`

```
$ find docs -name 'Team Quenashyrol.md'
docs/Teams/Team Quenashyrol.md
```

```
$ grep -A20 -E '^leads:' 'docs/Teams/Team Quenashyrol.md'
leads:
  - "[[Tiax Moushnyth]]"
  - "[[Kyl Moroldhax]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Quenashyrol

Team Quenashyrol is one of the team notes.

See [[Team Bryxyrex|Yraemhir]] for the details.

Nobody is sure bal_model is still used here.
```

## code-docs / refs / grep

Task: `{"note": "POST moms"}`. True answer: `["Tamfoul Leshesh", "braem-gateway"]`
Arm's answer: `["Tamfoul Leshesh", "braem-gateway"]`

```
$ find docs -name 'POST moms.md'
docs/APIs/POST moms.md
```

```
$ grep -rliE --include='*.md' '\[\[POST\ moms(\||#|\]\])' docs
docs/People/Tamfoul Leshesh.md
docs/Services/braem-gateway.md
```

## code-docs / path / grep

Task: `{"a": "griam_client", "b": "aldold_io"}`. True answer: `2`
Arm's answer: `2`

```
$ find docs -name griam_client.md
docs/Modules/griam_client.md
```

```
$ cat docs/Modules/griam_client.md
---
components: [module]
status: draft
area: "[[Kem Search]]"
used_by: []
depends_on:
  - "[[vera_store]]"
  - "[[vu_store]]"
  - "[[verae_store]]"
owner: "[[Team Herkketh]]"
created: 2026-01-01
updated: 2026-01-01
---
# griam_client

griam_client is one of the module notes.

This calls into [[ca_core|ca_core]] on every request.

This calls into [[gald-api]] on every request.
```

```
$ grep -rliE --include='*.md' '\[\[griam_client(\||#|\]\])' docs
docs/Modules/vera_store.md
docs/Modules/verae_store.md
docs/Modules/bal_model.md
docs/Modules/vu_store.md
docs/People/Talish Cyrveraern.md
docs/Areas/Kem Search.md
docs/Decisions/ADR 992 Yrohould.md
```

```
$ find docs -name 'Team Herkketh.md'
docs/Teams/Team Herkketh.md
```

```
$ cat 'docs/Teams/Team Herkketh.md'
---
components: [team]
status: draft
members:
  - "[[Dourosty Fiaquener]]"
  - "[[Veroum Moushnyth]]"
  - "[[Queneshfaem Rysvem]]"
  - "[[Fex Fiaquener]]"
  - "[[Talish Cyrveraern]]"
  - "[[Talaex Sythe]]"
  - "[[Terk Shirkher]]"
leads:
  - "[[Talaex Sythe]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Herkketh

Team Herkketh is one of the team notes.

This calls into [[talu_io]] on every request.
```

```
$ grep -rliE --include='*.md' '\[\[Team\ Herkketh(\||#|\]\])' docs
docs/Modules/osta_store.md
docs/Modules/du_client.md
docs/Modules/thyrn_io.md
docs/Modules/dras_core.md
docs/Modules/war_model.md
docs/Modules/shem_model.md
docs/Modules/shaer_util.md
docs/Modules/kou_io.md
docs/Modules/drork_client.md
docs/Modules/los_core.md
docs/Modules/draern_core.md
docs/Modules/verae_store.md
docs/Modules/khuld_util.md
docs/Modules/griam_client.md
docs/Modules/broun_core.md
docs/Modules/aldeth_core.md
docs/Modules/hond_util.md
docs/Modules/sian_io.md
docs/People/Terk Shirkher.md
docs/People/Dourosty Fiaquener.md
docs/People/Talish Cyrveraern.md
docs/People/Talaex Sythe.md
docs/People/Queneshfaem Rysvem.md
docs/People/Veroum Moushnyth.md
docs/People/Fex Fiaquener.md
docs/Services/vond-worker.md
docs/Services/tias-gateway.md
docs/Services/braem-gateway.md
docs/Decisions/ADR 090 Kundgri.md
```

```
$ find docs -name 'ADR 992 Yrohould.md'
docs/Decisions/ADR 992 Yrohould.md
```

```
$ cat 'docs/Decisions/ADR 992 Yrohould.md'
---
components: [decision]
status: draft
affects:
  - "[[za_store]]"
  - "[[griam_client]]"
decided_by:
  - "[[Biald Fiaquener]]"
  - "[[Kermorork Aldybrol]]"
created: 2026-01-01
updated: 2026-01-01
---
# ADR 992 Yrohould

ADR 992 Yrohould is one of the decision notes.

This calls into [[wex_client]] on every request. Even now wex_client comes up.

A comment in the code points at mark_core.
```

```
$ grep -rliE --include='*.md' '\[\[ADR\ 992\ Yrohould(\||#|\]\])' docs
docs/Modules/yra_client.md
```

```
$ find docs -name ca_core.md
docs/Modules/ca_core.md
```

```
$ cat docs/Modules/ca_core.md
---
components: [module]
status: draft
area: "[[Lish Identity]]"
used_by:
  - "[[brund_model]]"
  - "[[talaes_client]]"
  - "[[kash_model]]"
depends_on: []
owner: "[[Team Bryxyrex]]"
created: 2026-01-01
updated: 2026-01-01
---
# ca_core

ca_core is one of the module notes.

This calls into [[talas_model]] on every request. Even now talas_model comes up.

The details are in [[Grianbaeth Migration]], which nobody has written.
```

```
$ grep -rliE --include='*.md' '\[\[ca_core(\||#|\]\])' docs
docs/Modules/broun.md
docs/Modules/los_core.md
docs/Modules/brund_model.md
docs/Modules/griam_client.md
docs/Modules/talaes_client.md
docs/Modules/kash_model.md
docs/Areas/Lish Identity.md
docs/Decisions/ADR 583 Moraemdax.md
```

... and 15 more commands.

## code-docs / neighbourhood / grep

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ find docs -name 'Team Lialiax.md'
docs/Teams/Team Lialiax.md
```

```
$ cat 'docs/Teams/Team Lialiax.md'
---
components: [team]
status: draft
members:
  - "[[Dum Khushtyrk]]"
  - "[[Liarnbae Rysvem]]"
  - "[[Tourk Shyrnzim]]"
  - "[[Thil Gouthostus]]"
  - "[[Hyth Talouldveror]]"
  - "[[Mush Musve]]"
  - "[[Hon Sythe]]"
leads:
  - "[[Liarnbae Rysvem]]"
  - "[[Mush Musve]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Lialiax

Team Lialiax is one of the team notes.

This calls into [[draern_core]] on every request. Even now draern_core comes up.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Team\ Lialiax(\||\]\])' docs
docs/Modules/shir_core.md
docs/Modules/talo_model.md
docs/Modules/thaes_client.md
docs/Modules/fath_io.md
docs/Modules/graeld_client.md
docs/Modules/curk_client.md
docs/Modules/gul_store.md
docs/Modules/land_util.md
docs/Modules/nex_core.md
docs/Modules/cal_core.md
docs/Modules/kash_model.md
docs/Modules/ce_store.md
docs/Modules/mark_core.md
docs/Modules/bal_model.md
docs/People/Tourk Shyrnzim.md
docs/People/Dum Khushtyrk.md
docs/People/Hon Sythe.md
docs/People/Thil Gouthostus.md
docs/People/Liarnbae Rysvem.md
docs/People/Mush Musve.md
docs/People/Hyth Talouldveror.md
docs/Services/gys-gateway.md
docs/Services/lex-gateway.md
```

```
$ find docs -name lex-gateway.md
docs/Services/lex-gateway.md
```

```
$ cat docs/Services/lex-gateway.md
---
components: [service]
status: draft
built_from:
  - "[[pox_store]]"
  - "[[talu_io]]"
  - "[[bal_model]]"
owner: "[[Team Lialiax]]"
apis: []
created: 2026-01-01
updated: 2026-01-01
---
# lex-gateway

lex-gateway is one of the service notes.

Nobody is sure griam_client is still used here.

This touches the hot path as well.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[lex\-gateway(\||\]\])' docs

```

```
$ find docs -name kash_model.md
docs/Modules/kash_model.md
```

```
$ cat docs/Modules/kash_model.md
---
components: [module]
status: draft
area: "[[Ostour Search]]"
used_by:
  - "[[nourn_store]]"
  - "[[bal_model]]"
depends_on:
  - "[[zyth_client]]"
  - "[[ca_core]]"
  - "[[drork_client]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# kash_model

kash_model is one of the module notes.

This calls into [[POST hiands]] on every request.

It was split out of [[ADR 245 Shurnbrild|adr]] last year. Even now ADR 245 Shurnbrild comes up.

See [[PUT yryrs]] for the details.

The old notes still mention Team Quenashyrol.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[kash_model(\||\]\])' docs
docs/Modules/ca_core.md
docs/Modules/drork_client.md
docs/Modules/nourn_store.md
docs/Modules/zyth_client.md
docs/Modules/bal_model.md
docs/Areas/Ostour Search.md
```

```
$ find docs -name 'Dum Khushtyrk.md'
docs/People/Dum Khushtyrk.md
```

```
$ cat 'docs/People/Dum Khushtyrk.md'
---
components: [person]
status: draft
team: "[[Team Lialiax]]"
reviews:
  - "[[aldou_model]]"
  - "[[talaes_client]]"
  - "[[pox_store]]"
created: 2026-01-01
updated: 2026-01-01
---
# Dum Khushtyrk

Dum Khushtyrk is one of the person notes.

The old notes still mention morosh_model.

This touches the blue green deploy as well.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Dum\ Khushtyrk(\||\]\])' docs
docs/Teams/Team Lialiax.md
```

... and 62 more commands.

## code-docs / filter / grep

Task: `{"kind": "module", "f1": "area", "x": "Ostour Search", "f2": "owner", "y": "Team Talaeldmorel"}`. True answer: `["rix_util"]`
Arm's answer: `["rix_util"]`

```
$ grep -rlE --include='*.md' '^area: "\[\[Ostour\ Search(\||\]\])' docs
docs/Modules/shir_core.md
docs/Modules/aldond_store.md
docs/Modules/bynd_store.md
docs/Modules/cial_io.md
docs/Modules/thia_client.md
docs/Modules/dras_core.md
docs/Modules/quenim_model.md
docs/Modules/nis_store.md
docs/Modules/kou_io.md
docs/Modules/drork_client.md
docs/Modules/wex_client.md
docs/Modules/khuld_util.md
docs/Modules/shuld_io.md
docs/Modules/kash_model.md
docs/Modules/zu_util.md
docs/Modules/zyth_client.md
docs/Modules/hond_util.md
docs/Modules/sian_io.md
docs/Modules/viath_util.md
docs/Modules/rix_util.md
```

```
$ grep -rlE --include='*.md' '^area: "\[\[Ostour\ Search(\||\]\])' docs
docs/Modules/shir_core.md
docs/Modules/aldond_store.md
docs/Modules/bynd_store.md
docs/Modules/cial_io.md
docs/Modules/thia_client.md
docs/Modules/dras_core.md
docs/Modules/quenim_model.md
docs/Modules/nis_store.md
docs/Modules/kou_io.md
docs/Modules/drork_client.md
docs/Modules/wex_client.md
docs/Modules/khuld_util.md
docs/Modules/shuld_io.md
docs/Modules/kash_model.md
docs/Modules/zu_util.md
docs/Modules/zyth_client.md
docs/Modules/hond_util.md
docs/Modules/sian_io.md
docs/Modules/viath_util.md
docs/Modules/rix_util.md
```

```
$ grep -H -A12 -E '^(components|owner):' docs/Modules/shir_core.md docs/Modules/aldond_store.md docs/Modules/bynd_store.md docs/Modules/cial_io.md docs/Modules/thia_client.md docs/Modules/dras_core.md docs/Modules/quenim_model.md docs/Modules/nis_store.md docs/Modules/kou_io.md docs/Modules/drork_client.md docs/Modules/wex_client.md docs/Modules/khuld_util.md docs/Modules/shuld_io.md docs/Modules/kash_model.md docs/Modules/zu_util.md docs/Modules/zyth_client.md docs/Modules/hond_util.md docs/Modules/sian_io.md docs/Modules/viath_util.md docs/Modules/rix_util.md
docs/Modules/shir_core.md:components: [module]
docs/Modules/shir_core.md-status: draft
docs/Modules/shir_core.md-area: "[[Ostour Search]]"
docs/Modules/shir_core.md-used_by:
docs/Modules/shir_core.md-  - "[[dound_model]]"
docs/Modules/shir_core.md-depends_on:
docs/Modules/shir_core.md-  - "[[aldold_io]]"
docs/Modules/shir_core.md:owner: "[[Team Lialiax]]"
docs/Modules/shir_core.md-created: 2026-01-01
docs/Modules/shir_core.md-updated: 2026-01-01
docs/Modules/shir_core.md----
docs/Modules/shir_core.md-# shir_core
docs/Modules/shir_core.md-
docs/Modules/shir_core.md-shir_core is one of the module notes.
docs/Modules/shir_core.md-
docs/Modules/shir_core.md-It was split out of [[aldeth_core]] last year. Even now aldeth_core comes up.
--
docs/Modules/aldond_store.md:components: [module]
docs/Modules/aldond_store.md-status: draft
docs/Modules/aldond_store.md-area: "[[Ostour Search]]"
docs/Modules/aldond_store.md-used_by:
docs/Modules/aldond_store.md-  - "[[vera_store]]"
docs/Modules/aldond_store.md-  - "[[thyrn_io]]"
docs/Modules/aldond_store.md-  - "[[dound_model]]"
docs/Modules/aldond_store.md-  - "[[brul_util]]"
docs/Modules/aldond_store.md-  - "[[quenim_model]]"
docs/Modules/aldond_store.md-depends_on:
docs/Modules/aldond_store.md-  - "[[aldold_io]]"
docs/Modules/aldond_store.md-  - "[[loush_client]]"
docs/Modules/aldond_store.md:owner: "[[Team Bryxyrex]]"
docs/Modules/aldond_store.md-created: 2026-01-01
docs/Modules/aldond_store.md-updated: 2026-01-01
docs/Modules/aldond_store
... (18404 characters in all)
```

## code-docs / ancestors / grep

Task: `{"note": "gould_store", "field": "depends_on", "depth": 2}`. True answer: `["dras_core", "land_util", "zyth_client"]`
Arm's answer: `["dras_core", "land_util", "zyth_client"]`

```
$ find docs -name gould_store.md
docs/Modules/gould_store.md
```

```
$ cat docs/Modules/gould_store.md
---
components: [module]
status: draft
area: "[[Draes Payments]]"
used_by:
  - "[[grous_util]]"
depends_on:
  - "[[dras_core]]"
  - "[[land_util]]"
owner: "[[Team Bryxyrex]]"
created: 2026-01-01
updated: 2026-01-01
---
# gould_store

gould_store is one of the module notes.

See [[GET moriass]] for the details.

A comment in the code points at Kermorork Aldybrol.

It was split out of [[braem-gateway]] last year.
```

```
$ find docs -name dras_core.md
docs/Modules/dras_core.md
```

```
$ cat docs/Modules/dras_core.md
---
components: [module]
status: draft
area: "[[Ostour Search]]"
used_by:
  - "[[vera_store]]"
  - "[[cal_core]]"
  - "[[cial_io]]"
  - "[[be_store]]"
  - "[[gould_store]]"
  - "[[talas_model]]"
depends_on: []
owner: "[[Team Herkketh]]"
created: 2026-01-01
updated: 2026-01-01
---
# dras_core

dras_core is one of the module notes.

See [[tias-gateway]] for the details.

Nobody is sure vend-worker is still used here.
```

```
$ find docs -name land_util.md
docs/Modules/land_util.md
```

```
$ cat docs/Modules/land_util.md
---
components: [module]
status: draft
area: "[[Kem Search]]"
used_by:
  - "[[gould_store]]"
  - "[[thaes_client]]"
  - "[[viath_util]]"
depends_on:
  - "[[zyth_client]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# land_util

land_util is one of the module notes.

See [[Kermorork Aldybrol]] for the details.

See [[ce_store]] for the details.

This touches the blue green deploy as well.
```

## code-docs / missing / grep

Task: `{}`. True answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`
Arm's answer: `["aldaelnourn runbook", "burgrin rfc", "grianbaeth migration", "hala migration", "naernrul runbook", "ostournwour runbook", "rialpou migration", "rianvor spec", "thaetalu rfc", "zishostysh rfc"]`

```
$ comm -23 <(grep -rhoE --include='*.md' '\[\[[^]|#]+' docs | sed 's/\[\[//' | tr '[:upper:]' '[:lower:]' | sort -u) <(find docs -name '*.md' -printf '%f\n' | sed 's/\.md$//' | tr '[:upper:]' '[:lower:]' | sort -u)
aldaelnourn runbook
burgrin rfc
grianbaeth migration
hala migration
naernrul runbook
ostournwour runbook
rialpou migration
rianvor spec
thaetalu rfc
zishostysh rfc
```

## code-docs / unlinked / grep

Task: `{"note": "dyrn_core"}`. True answer: `["vound-api"]`
Arm's answer: `["vound-api"]`

```
$ grep -rnwF --include='*.md' dyrn_core docs | sed -E 's/\[\[[^]]*\]\]//g' | grep -wF dyrn_core
docs/Modules/dyrn_core.md:14:# dyrn_core
docs/Modules/dyrn_core.md:16:dyrn_core is one of the module notes.
docs/Services/vound-api.md:19:It was split out of  last year. Even now dyrn_core comes up.
```

## code-docs / phrase / grep

Task: `{"phrase": "hot path"}`. True answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`
Arm's answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`

```
$ grep -rliF --include='*.md' 'hot path' docs
docs/People/Aldold Cyrveraern.md
docs/Services/lex-gateway.md
docs/Teams/Team Talaeldmorel.md
docs/Decisions/ADR 789 Khoxostond.md
```

## code-docs / lookup / lorewright

Task: `{"note": "Team Quenashyrol", "field": "leads"}`. True answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`
Arm's answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`

```
$ lorewright get 'Team Quenashyrol' --fields leads --json
{"fields":{"leads":["[[Tiax Moushnyth]]","[[Kyl Moroldhax]]"]},"name":"Team Quenashyrol","path":"Teams/Team Quenashyrol.md","traits":["team"]}
```

## code-docs / refs / lorewright

Task: `{"note": "POST moms"}`. True answer: `["Tamfoul Leshesh", "braem-gateway"]`
Arm's answer: `["Tamfoul Leshesh", "braem-gateway"]`

```
$ lorewright refs 'POST moms' --limit 1000000 --json
{"narrowed_by":null,"note":"POST moms","refs":[{"dist":1,"fields":["apis"],"name":"braem-gateway","quote":null,"trait":"service"},{"dist":1,"fields":[],"name":"Tamfoul Leshesh","quote":"Tamfoul Leshesh: See POST moms for the details.","trait":"person"}]}
```

## code-docs / path / lorewright

Task: `{"a": "griam_client", "b": "aldold_io"}`. True answer: `2`
Arm's answer: `2`

```
$ lorewright chains griam_client aldold_io --max 1 --len 12 --short --through-hubs --json
{"chains":[[{"back":["used_by"],"from":"griam_client","fwd":["depends_on"],"quote":null,"to":"verae_store"},{"back":["used_by"],"from":"verae_store","fwd":["depends_on"],"quote":null,"to":"aldold_io"}]],"from":"griam_client","to":"aldold_io"}
```

## code-docs / neighbourhood / lorewright

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ lorewright around 'Team Lialiax' --depth 2 --no-text --through-hubs --where person --limit 1000000 --json
{"count":10,"depth":2,"narrowed_by":"(person)","not_walked_through":[],"note":"Team Lialiax","notes":[{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Dum Khushtyrk","trait":"person","via":"Team Lialiax"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Hon Sythe","trait":"person","via":"Team Lialiax"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Hyth Talouldveror","trait":"person","via":"Team Lialiax"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["leads","members"],"hub":false,"name":"Liarnbae Rysvem","trait":"person","via":"Team Lialiax"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["leads","members"],"hub":false,"name":"Mush Musve","trait":"person","via":"Team Lialiax"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Thil Gouthostus","trait":"person","via":"Team Lialiax"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Tourk Shyrnzim","trait":"person","via":"Team Lialiax"},{"back":["reviews"],"by_fields":true,"dist":2,"fwd":[],"hub":false,"name":"Ben Shirkher","trait":"person","via":"bal_model"},{"back":["reviews"],"by_fields":true,"dist":2,"fwd":[],"hub":false,"name":"Drernwian Shirkher","trait":"person","via":"bal_model"},{"back":["reviews"],"by_fields":true,"dist":2,"fwd":[],"hub":false,"name":"Varnpash Morixquenath","trait":"person","via":"cal_core"}]}
```

## code-docs / filter / lorewright

Task: `{"kind": "module", "f1": "area", "x": "Ostour Search", "f2": "owner", "y": "Team Talaeldmorel"}`. True answer: `["rix_util"]`
Arm's answer: `["rix_util"]`

```
$ lorewright query 'module && area == [[Ostour Search]] && owner contains [[Team Talaeldmorel]]' --limit 1000000 --json
[{"name":"rix_util","path":"Modules/rix_util.md"}]
```

## code-docs / ancestors / lorewright

Task: `{"note": "gould_store", "field": "depends_on", "depth": 2}`. True answer: `["dras_core", "land_util", "zyth_client"]`
Arm's answer: `["dras_core", "land_util", "zyth_client"]`

```
$ lorewright get gould_store --fields depends_on --json
{"fields":{"depends_on":["[[dras_core]]","[[land_util]]"]},"name":"gould_store","path":"Modules/gould_store.md","traits":["module"]}
```

```
$ lorewright get dras_core --fields depends_on --json
{"fields":{"depends_on":[]},"name":"dras_core","path":"Modules/dras_core.md","traits":["module"]}
```

```
$ lorewright get land_util --fields depends_on --json
{"fields":{"depends_on":["[[zyth_client]]"]},"name":"land_util","path":"Modules/land_util.md","traits":["module"]}
```

## code-docs / missing / lorewright

Task: `{}`. True answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`
Arm's answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`

```
$ lorewright missing --limit 1000000 --json
{"missing":[{"from":["drous_store"],"links":1,"name":"Aldaelnourn Runbook"},{"from":["talas_model"],"links":1,"name":"Burgrin RFC"},{"from":["ca_core"],"links":1,"name":"Grianbaeth Migration"},{"from":["morosh_model"],"links":1,"name":"Hala Migration"},{"from":["broun_core"],"links":1,"name":"Naernrul Runbook"},{"from":["POST ostyths"],"links":1,"name":"Ostournwour Runbook"},{"from":["POST loshs"],"links":1,"name":"Rialpou Migration"},{"from":["Tourk Shyrnzim"],"links":1,"name":"Rianvor Spec"},{"from":["viath_util"],"links":1,"name":"Thaetalu RFC"},{"from":["pox_store"],"links":1,"name":"Zishostysh RFC"}],"total":10}
```

## code-docs / unlinked / lorewright

Task: `{"note": "dyrn_core"}`. True answer: `["vound-api"]`
Arm's answer: `["vound-api"]`

```
$ lorewright mentions dyrn_core --limit 1000000 --json
[{"line":19,"name":"vound-api","path":"Services/vound-api.md","said":"dyrn_core","text":"It was split out of [[dyrn_core]] last year. Even now dyrn_core comes up."}]
```

## code-docs / phrase / lorewright

Task: `{"phrase": "hot path"}`. True answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`
Arm's answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`

```
$ lorewright find 'hot path' --body --limit 1000000 --json
{"hits":[{"field":null,"heading":"Aldold Cyrveraern","line":21,"name":"Aldold Cyrveraern","path":"People/Aldold Cyrveraern.md","text":"This touches the hot path as well.","trait":"person"},{"field":null,"heading":"lex-gateway","line":19,"name":"lex-gateway","path":"Services/lex-gateway.md","text":"This touches the hot path as well.","trait":"service"},{"field":null,"heading":"Team Talaeldmorel","line":27,"name":"Team Talaeldmorel","path":"Teams/Team Talaeldmorel.md","text":"This touches the hot path as well.","trait":"team"},{"field":null,"heading":"ADR 789 Khoxostond","line":20,"name":"ADR 789 Khoxostond","path":"Decisions/ADR 789 Khoxostond.md","text":"This touches the hot path as well.","trait":"decision"}],"lines":4,"narrowed_by":null,"notes":4,"query":"\"hot path\""}
```

## code-docs / lookup / lorewright-text

Task: `{"note": "Team Quenashyrol", "field": "leads"}`. True answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`
Arm's answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`

```
$ lorewright get 'Team Quenashyrol' --fields leads
Team Quenashyrol (Teams/Team Quenashyrol.md)
leads: [[Tiax Moushnyth]]; [[Kyl Moroldhax]]
```

## code-docs / refs / lorewright-text

Task: `{"note": "POST moms"}`. True answer: `["Tamfoul Leshesh", "braem-gateway"]`
Arm's answer: `["Tamfoul Leshesh", "braem-gateway"]`

```
$ lorewright refs 'POST moms' --limit 1000000
POST moms (api): linked from 2 notes
apis: braem-gateway (service)
in the text:
  Tamfoul Leshesh (person): "Tamfoul Leshesh: See POST moms for the details."
```

## code-docs / path / lorewright-text

Task: `{"a": "griam_client", "b": "aldold_io"}`. True answer: `2`
Arm's answer: `2`

```
$ lorewright chains griam_client aldold_io --max 1 --len 12 --short --through-hubs
griam_client to aldold_io: 1 way, shortest 2 steps
1. griam_client -depends_on-> verae_store -depends_on-> aldold_io
```

## code-docs / neighbourhood / lorewright-text

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ lorewright around 'Team Lialiax' --depth 2 --no-text --through-hubs --where person --limit 1000000
Team Lialiax (team): 10 notes within 2 steps matching (person)
1 step:
  person: -members-> Dum Khushtyrk; -members-> Hon Sythe; -members-> Hyth Talouldveror; -leads,members-> Liarnbae Rysvem; -leads,members-> Mush Musve; -members-> Thil Gouthostus; -members-> Tourk Shyrnzim
2 steps:
  person: Ben Shirkher (via bal_model); Drernwian Shirkher (via bal_model); Varnpash Morixquenath (via cal_core)
```

## code-docs / filter / lorewright-text

Task: `{"kind": "module", "f1": "area", "x": "Ostour Search", "f2": "owner", "y": "Team Talaeldmorel"}`. True answer: `["rix_util"]`
Arm's answer: `["rix_util"]`

```
$ lorewright query 'module && area == [[Ostour Search]] && owner contains [[Team Talaeldmorel]]' --limit 1000000
rix_util
```

## code-docs / ancestors / lorewright-text

Task: `{"note": "gould_store", "field": "depends_on", "depth": 2}`. True answer: `["dras_core", "land_util", "zyth_client"]`
Arm's answer: `["dras_core", "land_util", "zyth_client"]`

```
$ lorewright get gould_store --fields depends_on
gould_store (Modules/gould_store.md)
depends_on: [[dras_core]]; [[land_util]]
```

```
$ lorewright get dras_core --fields depends_on
dras_core (Modules/dras_core.md)
depends_on:
```

```
$ lorewright get land_util --fields depends_on
land_util (Modules/land_util.md)
depends_on: [[zyth_client]]
```

## code-docs / missing / lorewright-text

Task: `{}`. True answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`
Arm's answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`

```
$ lorewright missing --limit 1000000
  1  Aldaelnourn Runbook  <- drous_store
  1  Burgrin RFC  <- talas_model
  1  Grianbaeth Migration  <- ca_core
  1  Hala Migration  <- morosh_model
  1  Naernrul Runbook  <- broun_core
  1  Ostournwour Runbook  <- POST ostyths
  1  Rialpou Migration  <- POST loshs
  1  Rianvor Spec  <- Tourk Shyrnzim
  1  Thaetalu RFC  <- viath_util
  1  Zishostysh RFC  <- pox_store
10 unwritten link targets
```

## code-docs / unlinked / lorewright-text

Task: `{"note": "dyrn_core"}`. True answer: `["vound-api"]`
Arm's answer: `["vound-api"]`

```
$ lorewright mentions dyrn_core --limit 1000000
vound-api:19  It was split out of [[dyrn_core]] last year. Even now dyrn_core comes up.
1 unlinked mentions
```

## code-docs / phrase / lorewright-text

Task: `{"phrase": "hot path"}`. True answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`
Arm's answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`

```
$ lorewright find 'hot path' --body --limit 1000000
"hot path": 4 lines in 4 notes
Aldold Cyrveraern (person)
  Aldold Cyrveraern: This touches the hot path as well.
lex-gateway (service)
  lex-gateway: This touches the hot path as well.
Team Talaeldmorel (team)
  Team Talaeldmorel: This touches the hot path as well.
ADR 789 Khoxostond (decision)
  ADR 789 Khoxostond: This touches the hot path as well.
```

## team-wiki / lookup / naive-grep

Task: `{"note": "Team Duldbae", "field": "leads"}`. True answer: `["Gurn Talirngrael"]`
Arm's answer: `["Gurn Talirngrael"]`

```
$ find docs -name 'Team Duldbae.md'
docs/Teams/Team Duldbae.md
```

```
$ grep -A20 -E '^leads:' 'docs/Teams/Team Duldbae.md'
leads:
  - "[[Gurn Talirngrael]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Duldbae

Team Duldbae is one of the team notes.

Raised first by [[Drialdquenorn Review]].
```

## team-wiki / refs / naive-grep

Task: `{"note": "Fi Tirax"}`. True answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`
Arm's answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`

```
$ grep -rlF --include='*.md' '[[Fi Tirax]]' docs
docs/Projects/Project Taloure.md
docs/People/Morynyraeth Gromkhae.md
docs/Meetings/2026-11-08 Rael sync.md
docs/Meetings/2026-06-11 Morirk sync.md
docs/Meetings/2026-09-23 Hond sync.md
```

```
$ grep -rlF --include='*.md' '[[Fi Tirax|' docs

```

## team-wiki / path / naive-grep

Task: `{"a": "2026-10-22 Bae sync", "b": "2026-07-22 Miash sync"}`. True answer: `2`
Arm's answer: `2`

```
$ find docs -name '2026-10-22 Bae sync.md'
docs/Meetings/2026-10-22 Bae sync.md
```

```
$ cat 'docs/Meetings/2026-10-22 Bae sync.md'
---
components: [meeting]
status: draft
project: "[[Project Kyshkhul]]"
attendees:
  - "[[Thial Forgrosh]]"
  - "[[Moreth Cymorish]]"
  - "[[Drounostiax Talirngrael]]"
  - "[[Thythkael Cymorish]]"
  - "[[Fiand Gromkhae]]"
created: 2026-01-01
updated: 2026-01-01
---
# 2026-10-22 Bae sync

2026-10-22 Bae sync is one of the meeting notes.

This follows on from [[Zaththiar Review]].
```

```
$ grep -rliE --include='*.md' '\[\[2026\-10\-22\ Bae\ sync(\||#|\]\])' docs
docs/Projects/Project Kyshkhul.md
docs/People/Fiand Gromkhae.md
docs/People/Fi Tirax.md
```

```
$ find docs -name 'Zaththiar Review.md'
docs/Docs/Zaththiar Review.md
```

```
$ cat 'docs/Docs/Zaththiar Review.md'
---
components: [document]
status: draft
project: "[[Project Khendzyrn]]"
authors:
  - "[[Kel Cymorish]]"
  - "[[Talaern Shaespash]]"
  - "[[Gryrnwial Gromkhae]]"
created: 2026-01-01
updated: 2026-01-01
---
# Zaththiar Review

Zaththiar Review is one of the document notes.

Action items went to [[Miashaldend Drialharn]].

This follows on from [[goslound notes]].

Raised first by [[2026-07-09 Aldaem sync|2026-07-09]].

This follows on from [[pu vaengyth]].
```

```
$ grep -rliE --include='*.md' '\[\[Zaththiar\ Review(\||#|\]\])' docs
docs/Projects/Project Doveraex.md
docs/Projects/Project Khendzyrn.md
docs/Meetings/2026-10-22 Bae sync.md
```

```
$ find docs -name 'Project Kyshkhul.md'
docs/Projects/Project Kyshkhul.md
```

```
$ cat 'docs/Projects/Project Kyshkhul.md'
---
components: [project]
status: draft
owner: "[[Team Drianpiark]]"
contributors:
  - "[[Wyld Gryshtaeth]]"
  - "[[Zirouth Nournvero]]"
  - "[[Mymyrysh Grarkmorurk]]"
  - "[[Sheth Ralyrend]]"
meetings:
  - "[[2026-03-24 Kurk sync]]"
  - "[[2026-08-12 Ha sync]]"
  - "[[2026-01-20 Khael sync]]"
  - "[[2026-10-22 Bae sync]]"
  - "[[2026-04-08 Lith sync]]"
  - "[[2026-12-16 Vurk sync]]"
  - "[[2026-07-15 Bun sync]]"
documents:
  - "[[Sondquenes Notes]]"
  - "[[Veriaxgrus Guide]]"
created: 2026-01-01
updated: 2026-01-01
---
# Project Kyshkhul

Project Kyshkhul is one of the project notes.

This follows on from [[2026-05-12 Cold sync]]. Even now 2026-05-12 Cold sync comes up.

This follows on from [[Ceshveran Gromkhae]].

Someone mentioned Sondquenes Notes in passing.

Someone mentioned Ceshveran Gromkhae in passing.
```

```
$ grep -rliE --include='*.md' '\[\[Project\ Kyshkhul(\||#|\]\])' docs
docs/Docs/Vyrkcaerk Plan.md
docs/Docs/Sondquenes Notes.md
docs/Docs/Veriaxgrus Guide.md
docs/People/Pourn Fesdosh.md
docs/Teams/Team Drianpiark.md
docs/Meetings/2026-03-24 Kurk sync.md
docs/Meetings/2026-08-12 Ha sync.md
docs/Meetings/2026-10-22 Bae sync.md
docs/Meetings/2026-12-16 Vurk sync.md
docs/Meetings/2026-04-08 Lith sync.md
docs/Meetings/2026-01-20 Khael sync.md
docs/Meetings/2026-04-17 Ran sync.md
docs/Meetings/2026-07-15 Bun sync.md
```

```
$ find docs -name 'Thythkael Cymorish.md'
docs/People/Thythkael Cymorish.md
```

```
$ cat 'docs/People/Thythkael Cymorish.md'
---
components: [person]
status: draft
team: "[[Team Duldbae]]"
reports:
  - "[[Bymhy Gryshtaeth]]"
manager: "[[Khoundwun Cymorish]]"
created: 2026-01-01
updated: 2026-01-01
---
# Thythkael Cymorish

Thythkael Cymorish is one of the person notes.

Action items went to [[2026-10-05 Sound sync]].

This follows on from [[Moruxwys Notes|moruxwys]]. Even now Moruxwys Notes comes up.
```

```
$ grep -rliE --include='*.md' '\[\[Thythkael\ Cymorish(\||#|\]\])' docs
docs/Docs/Ceshosturk Plan.md
docs/Projects/Project Cuthtalael.md
docs/People/Khoundwun Cymorish.md
docs/People/Bymhy Gryshtaeth.md
docs/Teams/Team Duldbae.md
docs/Meetings/2026-10-22 Bae sync.md
docs/Meetings/2026-01-20 Khael sync.md
docs/Meetings/2026-01-14 Li sync.md
docs/Meetings/2026-06-26 To sync.md
docs/Meetings/2026-03-13 Pash sync.md
```

... and 15 more commands.

## team-wiki / neighbourhood / naive-grep

Task: `{"note": "Team Paekarn", "kind": "person", "depth": 2}`. True answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`
Arm's answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`

```
$ find docs -name 'Team Paekarn.md'
docs/Teams/Team Paekarn.md
```

```
$ cat 'docs/Teams/Team Paekarn.md'
---
components: [team]
status: draft
members:
  - "[[Vus Foulhyn]]"
  - "[[Zerkthaeld Drialharn]]"
  - "[[Pourn Fesdosh]]"
  - "[[Giald Shouldgrou]]"
  - "[[Thourk Mournyrex]]"
  - "[[Thour Baendtalild]]"
  - "[[Zirouth Nournvero]]"
  - "[[Wyld Gryshtaeth]]"
  - "[[Gryrnwial Gromkhae]]"
  - "[[Pourn Cymorish]]"
  - "[[Kel Cymorish]]"
  - "[[Thial Forgrosh]]"
  - "[[Yryxmar Drentalaem]]"
  - "[[Memoras Forgrosh]]"
  - "[[Khin Aldouldverys]]"
  - "[[Drounostiax Talirngrael]]"
  - "[[Bam Biandgrem]]"
  - "[[Toth Baendtalild]]"
projects:
  - "[[Project Aldexcou]]"
  - "[[Project Nyrnvereld]]"
leads:
  - "[[Drounostiax Talirngrael]]"
  - "[[Thour Baendtalild]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Paekarn

Team Paekarn is one of the team notes.

This follows on from [[thourk mournyrex]].

The old plan relied on Sheth Ralyrend.

Action items went to [[2026-05-22 Pe sync]].
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Team\ Paekarn(\||\]\])' docs
docs/Projects/Project Aldexcou.md
docs/Projects/Project Nyrnvereld.md
docs/People/Pourn Fesdosh.md
docs/People/Gryrnwial Gromkhae.md
docs/People/Drounostiax Talirngrael.md
docs/People/Thour Baendtalild.md
docs/People/Kel Cymorish.md
docs/People/Toth Baendtalild.md
docs/People/Yryxmar Drentalaem.md
docs/People/Giald Shouldgrou.md
docs/People/Khin Aldouldverys.md
docs/People/Thourk Mournyrex.md
docs/People/Zirouth Nournvero.md
docs/People/Vus Foulhyn.md
docs/People/Bam Biandgrem.md
docs/People/Thial Forgrosh.md
docs/People/Wyld Gryshtaeth.md
docs/People/Memoras Forgrosh.md
docs/People/Pourn Cymorish.md
docs/People/Zerkthaeld Drialharn.md
```

```
$ find docs -name 'Kel Cymorish.md'
docs/People/Kel Cymorish.md
```

```
$ cat 'docs/People/Kel Cymorish.md'
---
components: [person]
status: draft
team: "[[Team Paekarn]]"
reports: []
manager: "[[Ostaex Foulhyn]]"
created: 2026-01-01
updated: 2026-01-01
---
# Kel Cymorish

Kel Cymorish is one of the person notes.

This follows on from [[Luthaldyx Draldcus]].

The old plan relied on 2026-12-16 Vurk sync.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Kel\ Cymorish(\||\]\])' docs
docs/Docs/Zaththiar Review.md
docs/Projects/Project Khendzyrn.md
docs/People/Ostaex Foulhyn.md
docs/Teams/Team Paekarn.md
docs/Meetings/2026-10-01 Talaern sync.md
docs/Meetings/2026-01-11 Yrild sync.md
docs/Meetings/2026-04-08 Lith sync.md
docs/Meetings/2026-06-16 Ostim sync.md
docs/Meetings/2026-06-12 Morould sync.md
docs/Meetings/2026-07-15 Bun sync.md
```

```
$ find docs -name 'Bam Biandgrem.md'
docs/People/Bam Biandgrem.md
```

```
$ cat 'docs/People/Bam Biandgrem.md'
---
components: [person]
status: draft
team: "[[Team Paekarn]]"
reports: []
manager: "[[Morold Noundaldiarn]]"
created: 2026-01-01
updated: 2026-01-01
---
# Bam Biandgrem

Bam Biandgrem is one of the person notes.

Raised first by [[Ki Foulhyn]].

Action items went to [[graex tirax]].

This follows on from [[Thour Baendtalild]]. Even now Thour Baendtalild comes up.

Action items went to [[2026-07-25 Pyl sync]].

The details are in [[Shyldbol Retro]], which nobody has written.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Bam\ Biandgrem(\||\]\])' docs
docs/Projects/Project Doveraex.md
docs/People/Morold Noundaldiarn.md
docs/Teams/Team Paekarn.md
docs/Meetings/2026-06-26 To sync.md
docs/Meetings/2026-12-28 Miax sync.md
docs/Meetings/2026-10-23 Grund sync.md
```

```
$ find docs -name 'Wyld Gryshtaeth.md'
docs/People/Wyld Gryshtaeth.md
```

```
$ cat 'docs/People/Wyld Gryshtaeth.md'
---
components: [person]
status: draft
team: "[[Team Paekarn]]"
reports:
  - "[[Gresh Grarkmorurk]]"
manager: "[[Zerkthaeld Drialharn]]"
created: 2026-01-01
updated: 2026-01-01
---
# Wyld Gryshtaeth

Wyld Gryshtaeth is one of the person notes.

Action items went to [[Graex Tirax|graex]].

This follows on from [[Braermyth Grarkmorurk|braermyth]]. Even now Braermyth Grarkmorurk comes up.

Raised first by [[weraldar plan]]. Even now Weraldar Plan comes up.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Wyld\ Gryshtaeth(\||\]\])' docs
docs/Docs/Polran Plan.md
docs/Docs/Drerkaldian Notes.md
docs/Projects/Project Kyshkhul.md
docs/People/Gresh Grarkmorurk.md
docs/People/Zerkthaeld Drialharn.md
docs/Teams/Team Paekarn.md
docs/Meetings/2026-10-01 Talaern sync.md
docs/Meetings/2026-05-02 Grous sync.md
docs/Meetings/2026-04-08 Lith sync.md
docs/Meetings/2026-09-12 Fyrk sync.md
docs/Meetings/2026-03-22 Zyr sync.md
docs/Meetings/2026-10-08 Zourn sync.md
docs/Meetings/2026-07-15 Bun sync.md
docs/Meetings/2026-12-13 Mun sync.md
```

... and 53 more commands.

## team-wiki / filter / naive-grep

Task: `{"kind": "meeting", "f1": "project", "x": "Project Nulcial", "f2": "attendees", "y": "Fiand Gromkhae"}`. True answer: `["2026-09-25 Ha sync"]`
Arm's answer: `["2026-09-25 Ha sync"]`

```
$ grep -rlE --include='*.md' '^project: "\[\[Project\ Nulcial(\||\]\])' docs
docs/Docs/Goldrirn Review.md
docs/Docs/Khydous Review.md
docs/Meetings/2026-01-07 Quenur sync.md
docs/Meetings/2026-09-25 Ha sync.md
docs/Meetings/2026-04-09 Drash sync.md
docs/Meetings/2026-05-10 Talath sync.md
docs/Meetings/2026-09-12 Fyrk sync.md
docs/Meetings/2026-03-22 Zyr sync.md
docs/Meetings/2026-10-23 Grund sync.md
```

```
$ grep -rlE --include='*.md' '^project: "\[\[Project\ Nulcial(\||\]\])' docs
docs/Docs/Goldrirn Review.md
docs/Docs/Khydous Review.md
docs/Meetings/2026-01-07 Quenur sync.md
docs/Meetings/2026-09-25 Ha sync.md
docs/Meetings/2026-04-09 Drash sync.md
docs/Meetings/2026-05-10 Talath sync.md
docs/Meetings/2026-09-12 Fyrk sync.md
docs/Meetings/2026-03-22 Zyr sync.md
docs/Meetings/2026-10-23 Grund sync.md
```

```
$ grep -H -A12 -E '^(components|attendees):' 'docs/Docs/Goldrirn Review.md' 'docs/Docs/Khydous Review.md' 'docs/Meetings/2026-01-07 Quenur sync.md' 'docs/Meetings/2026-09-25 Ha sync.md' 'docs/Meetings/2026-04-09 Drash sync.md' 'docs/Meetings/2026-05-10 Talath sync.md' 'docs/Meetings/2026-09-12 Fyrk sync.md' 'docs/Meetings/2026-03-22 Zyr sync.md' 'docs/Meetings/2026-10-23 Grund sync.md'
docs/Docs/Goldrirn Review.md:components: [document]
docs/Docs/Goldrirn Review.md-status: draft
docs/Docs/Goldrirn Review.md-project: "[[Project Nulcial]]"
docs/Docs/Goldrirn Review.md-authors:
docs/Docs/Goldrirn Review.md-  - "[[Giald Shouldgrou]]"
docs/Docs/Goldrirn Review.md-  - "[[Memoras Forgrosh]]"
docs/Docs/Goldrirn Review.md-created: 2026-01-01
docs/Docs/Goldrirn Review.md-updated: 2026-01-01
docs/Docs/Goldrirn Review.md----
docs/Docs/Goldrirn Review.md-# Goldrirn Review
docs/Docs/Goldrirn Review.md-
docs/Docs/Goldrirn Review.md-Goldrirn Review is one of the document notes.
docs/Docs/Goldrirn Review.md-
--
docs/Docs/Khydous Review.md:components: [document]
docs/Docs/Khydous Review.md-status: draft
docs/Docs/Khydous Review.md-project: "[[Project Nulcial]]"
docs/Docs/Khydous Review.md-authors:
docs/Docs/Khydous Review.md-  - "[[Ostaex Foulhyn]]"
docs/Docs/Khydous Review.md-  - "[[Memoras Forgrosh]]"
docs/Docs/Khydous Review.md-created: 2026-01-01
docs/Docs/Khydous Review.md-updated: 2026-01-01
docs/Docs/Khydous Review.md----
docs/Docs/Khydous Review.md-# Khydous Review
docs/Docs/Khydous Review.md-
docs/Docs/Khydous Review.md-Khydous Review is one of the document notes.
docs/Docs/Khydous Review.md-
--
docs/Meetings/2026-01-07 Quenur sync.md:components: [meeting]
docs/Meetings/2026-01-07 Quenur sync.md-status: draft
docs/Meetings/2026-01-07 Quenur sync.md-project: "[[Project Nulcial]]"
docs/Meetings/2026-01-07 Quenur sync.md:attendees:
docs/Meetings/2026-01-07 Quenur sync.
... (7832 characters in all)
```

## team-wiki / ancestors / naive-grep

Task: `{"note": "Hosh Shandvias", "field": "manager", "depth": 2}`. True answer: `["Luthaldyx Draldcus"]`
Arm's answer: `["Luthaldyx Draldcus"]`

```
$ find docs -name 'Hosh Shandvias.md'
docs/People/Hosh Shandvias.md
```

```
$ cat 'docs/People/Hosh Shandvias.md'
---
components: [person]
status: draft
team: "[[Team Dysshou]]"
reports: []
manager: "[[Luthaldyx Draldcus]]"
created: 2026-01-01
updated: 2026-01-01
---
# Hosh Shandvias

Hosh Shandvias is one of the person notes.

Someone mentioned Veruxverold Tirax in passing.

The details are in [[Moriarmoround Proposal]], which nobody has written.
```

```
$ find docs -name 'Luthaldyx Draldcus.md'
docs/People/Luthaldyx Draldcus.md
```

```
$ cat 'docs/People/Luthaldyx Draldcus.md'
---
components: [person]
status: draft
team: "[[Team Duldbae]]"
reports:
  - "[[Thial Forgrosh]]"
  - "[[Hosh Shandvias]]"
  - "[[Ceshveran Gromkhae]]"
  - "[[Paernveral Vathquenol]]"
created: 2026-01-01
updated: 2026-01-01
---
# Luthaldyx Draldcus

Luthaldyx Draldcus is one of the person notes.

Ask 2026-10-01 Talaern sync if this is still true.

Raised first by [[Pourn Cymorish]].
```

## team-wiki / missing / naive-grep

Task: `{}`. True answer: `["Gryrkgaeth Brief", "Kethvurn Retro", "Laendwaerk Proposal", "Lildshurk Brief", "Moriarmoround Proposal", "Quenerkdrul Proposal", "Roupym Brief", "Shyldbol Retro", "Toustaend Proposal", "Voxvux Retro", "Yrouldwox Proposal"]`
Arm's answer: `["2026-01-14 li sync", "2026-03-03 liand sync", "2026-03-03 nind sync", "2026-03-22 zyr sync", "2026-03-24 ostaesh sync", "2026-04-09 drash sync", "2026-04-11 khe sync", "2026-04-28 shyx sync", "2026-05-10 talath sync", "2026-05-12 cold sync", "2026-06-02 dys sync", "2026-06-06 woum sync", "2026-06-11 dirk sync", "2026-06-11 morirk sync", "2026-06-26 to sync", "2026-07-15 bun sync", "2026-07-25 py`

```
$ comm -23 <(grep -rhoE --include='*.md' '\[\[[^]|#]+' docs | sed 's/\[\[//' | sort -u) <(find docs -name '*.md' -printf '%f\n' | sed 's/\.md$//' | sort -u)
2026-01-14 li sync
2026-03-03 liand sync
2026-03-03 nind sync
2026-03-22 zyr sync
2026-03-24 ostaesh sync
2026-04-09 drash sync
2026-04-11 khe sync
2026-04-28 shyx sync
2026-05-10 talath sync
2026-05-12 cold sync
2026-06-02 dys sync
2026-06-06 woum sync
2026-06-11 dirk sync
2026-06-11 morirk sync
2026-06-26 to sync
2026-07-15 bun sync
2026-07-25 pyl sync
2026-08-07 ryld sync
2026-09-07 lirk sync
2026-09-27 osty sync
2026-10-07 morol sync
2026-10-08 mel sync
2026-10-16 pol sync
2026-11-08 rael sync
2026-11-19 maeth sync
2026-12-21 khash sync
2026-12-27 veround sync
Gryrkgaeth Brief
Kethvurn Retro
Laendwaerk Proposal
Lildshurk Brief
Moriarmoround Proposal
Quenerkdrul Proposal
Roupym Brief
Shyldbol Retro
Toustaend Proposal
Voxvux Retro
Yrouldwox Proposal
braenlath review
braermyth grarkmorurk
ceshveran gromkhae
faldbri review
goslound notes
graex tirax
gryrnwial gromkhae
hosh shandvias
khin aldouldverys
khoundwun cymorish
ki foulhyn
laexmorur nournvero
luthaldyx draldcus
miashaldend drialharn
moreth cymorish
morkkhourk notes
moruxwys notes
morynyraeth gromkhae
mymyrysh grarkmorurk
pourn cymorish
project aldexcou
project cuthtalael
project dounddruld
project dryldgryx
project khendzyrn
project kyshkhul
project nulcial
pu vaengyth
quenotalyr notes
rindrur review
rolhyn raldshia
rusmu plan
shaenmond guide
sharbria plan
sheth ralyrend
shouldbrouth review
shy foulhyn
team drianpiark
thourk mournyrex
toth baendtalild
tux talirngrael
verermore groundher
veryth alduldgrum
vyrkcaerk plan
... (1573 characters in all)
```

## team-wiki / unlinked / naive-grep

Task: `{"note": "Tux Talirngrael"}`. True answer: `["Project Dryldgryx"]`
Arm's answer: `["Project Dryldgryx"]`

```
$ grep -rnwF --include='*.md' 'Tux Talirngrael' docs | grep -vF '[[Tux Talirngrael'
docs/Projects/Project Dryldgryx.md:31:Ask Tux Talirngrael if this is still true.
docs/People/Tux Talirngrael.md:14:# Tux Talirngrael
docs/People/Tux Talirngrael.md:16:Tux Talirngrael is one of the person notes.
```

## team-wiki / phrase / naive-grep

Task: `{"phrase": "offsite agenda"}`. True answer: `["2026-06-11 Morirk sync"]`
Arm's answer: `["2026-06-11 Morirk sync"]`

```
$ grep -rliF --include='*.md' 'offsite agenda' docs
docs/Meetings/2026-06-11 Morirk sync.md
```

## team-wiki / lookup / grep

Task: `{"note": "Team Duldbae", "field": "leads"}`. True answer: `["Gurn Talirngrael"]`
Arm's answer: `["Gurn Talirngrael"]`

```
$ find docs -name 'Team Duldbae.md'
docs/Teams/Team Duldbae.md
```

```
$ grep -A20 -E '^leads:' 'docs/Teams/Team Duldbae.md'
leads:
  - "[[Gurn Talirngrael]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Duldbae

Team Duldbae is one of the team notes.

Raised first by [[Drialdquenorn Review]].
```

## team-wiki / refs / grep

Task: `{"note": "Fi Tirax"}`. True answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`
Arm's answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`

```
$ find docs -name 'Fi Tirax.md'
docs/People/Fi Tirax.md
```

```
$ grep -rliE --include='*.md' '\[\[Fi\ Tirax(\||#|\]\])' docs
docs/Projects/Project Taloure.md
docs/People/Morynyraeth Gromkhae.md
docs/Meetings/2026-11-08 Rael sync.md
docs/Meetings/2026-06-11 Morirk sync.md
docs/Meetings/2026-09-23 Hond sync.md
```

## team-wiki / path / grep

Task: `{"a": "2026-10-22 Bae sync", "b": "2026-07-22 Miash sync"}`. True answer: `2`
Arm's answer: `2`

```
$ find docs -name '2026-10-22 Bae sync.md'
docs/Meetings/2026-10-22 Bae sync.md
```

```
$ cat 'docs/Meetings/2026-10-22 Bae sync.md'
---
components: [meeting]
status: draft
project: "[[Project Kyshkhul]]"
attendees:
  - "[[Thial Forgrosh]]"
  - "[[Moreth Cymorish]]"
  - "[[Drounostiax Talirngrael]]"
  - "[[Thythkael Cymorish]]"
  - "[[Fiand Gromkhae]]"
created: 2026-01-01
updated: 2026-01-01
---
# 2026-10-22 Bae sync

2026-10-22 Bae sync is one of the meeting notes.

This follows on from [[Zaththiar Review]].
```

```
$ grep -rliE --include='*.md' '\[\[2026\-10\-22\ Bae\ sync(\||#|\]\])' docs
docs/Projects/Project Kyshkhul.md
docs/People/Fiand Gromkhae.md
docs/People/Fi Tirax.md
```

```
$ find docs -name 'Zaththiar Review.md'
docs/Docs/Zaththiar Review.md
```

```
$ cat 'docs/Docs/Zaththiar Review.md'
---
components: [document]
status: draft
project: "[[Project Khendzyrn]]"
authors:
  - "[[Kel Cymorish]]"
  - "[[Talaern Shaespash]]"
  - "[[Gryrnwial Gromkhae]]"
created: 2026-01-01
updated: 2026-01-01
---
# Zaththiar Review

Zaththiar Review is one of the document notes.

Action items went to [[Miashaldend Drialharn]].

This follows on from [[goslound notes]].

Raised first by [[2026-07-09 Aldaem sync|2026-07-09]].

This follows on from [[pu vaengyth]].
```

```
$ grep -rliE --include='*.md' '\[\[Zaththiar\ Review(\||#|\]\])' docs
docs/Projects/Project Doveraex.md
docs/Projects/Project Khendzyrn.md
docs/Meetings/2026-10-22 Bae sync.md
```

```
$ find docs -name 'Project Kyshkhul.md'
docs/Projects/Project Kyshkhul.md
```

```
$ cat 'docs/Projects/Project Kyshkhul.md'
---
components: [project]
status: draft
owner: "[[Team Drianpiark]]"
contributors:
  - "[[Wyld Gryshtaeth]]"
  - "[[Zirouth Nournvero]]"
  - "[[Mymyrysh Grarkmorurk]]"
  - "[[Sheth Ralyrend]]"
meetings:
  - "[[2026-03-24 Kurk sync]]"
  - "[[2026-08-12 Ha sync]]"
  - "[[2026-01-20 Khael sync]]"
  - "[[2026-10-22 Bae sync]]"
  - "[[2026-04-08 Lith sync]]"
  - "[[2026-12-16 Vurk sync]]"
  - "[[2026-07-15 Bun sync]]"
documents:
  - "[[Sondquenes Notes]]"
  - "[[Veriaxgrus Guide]]"
created: 2026-01-01
updated: 2026-01-01
---
# Project Kyshkhul

Project Kyshkhul is one of the project notes.

This follows on from [[2026-05-12 Cold sync]]. Even now 2026-05-12 Cold sync comes up.

This follows on from [[Ceshveran Gromkhae]].

Someone mentioned Sondquenes Notes in passing.

Someone mentioned Ceshveran Gromkhae in passing.
```

```
$ grep -rliE --include='*.md' '\[\[Project\ Kyshkhul(\||#|\]\])' docs
docs/Docs/Vyrkcaerk Plan.md
docs/Docs/Sondquenes Notes.md
docs/Docs/Veriaxgrus Guide.md
docs/People/Pourn Fesdosh.md
docs/Teams/Team Drianpiark.md
docs/Meetings/2026-03-24 Kurk sync.md
docs/Meetings/2026-08-12 Ha sync.md
docs/Meetings/2026-10-22 Bae sync.md
docs/Meetings/2026-12-16 Vurk sync.md
docs/Meetings/2026-04-08 Lith sync.md
docs/Meetings/2026-01-20 Khael sync.md
docs/Meetings/2026-04-17 Ran sync.md
docs/Meetings/2026-07-15 Bun sync.md
```

```
$ find docs -name 'Thythkael Cymorish.md'
docs/People/Thythkael Cymorish.md
```

```
$ cat 'docs/People/Thythkael Cymorish.md'
---
components: [person]
status: draft
team: "[[Team Duldbae]]"
reports:
  - "[[Bymhy Gryshtaeth]]"
manager: "[[Khoundwun Cymorish]]"
created: 2026-01-01
updated: 2026-01-01
---
# Thythkael Cymorish

Thythkael Cymorish is one of the person notes.

Action items went to [[2026-10-05 Sound sync]].

This follows on from [[Moruxwys Notes|moruxwys]]. Even now Moruxwys Notes comes up.
```

```
$ grep -rliE --include='*.md' '\[\[Thythkael\ Cymorish(\||#|\]\])' docs
docs/Docs/Ceshosturk Plan.md
docs/Projects/Project Cuthtalael.md
docs/People/Khoundwun Cymorish.md
docs/People/Bymhy Gryshtaeth.md
docs/Teams/Team Duldbae.md
docs/Meetings/2026-10-22 Bae sync.md
docs/Meetings/2026-01-20 Khael sync.md
docs/Meetings/2026-01-14 Li sync.md
docs/Meetings/2026-06-26 To sync.md
docs/Meetings/2026-03-13 Pash sync.md
```

... and 15 more commands.

## team-wiki / neighbourhood / grep

Task: `{"note": "Team Paekarn", "kind": "person", "depth": 2}`. True answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`
Arm's answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`

```
$ find docs -name 'Team Paekarn.md'
docs/Teams/Team Paekarn.md
```

```
$ cat 'docs/Teams/Team Paekarn.md'
---
components: [team]
status: draft
members:
  - "[[Vus Foulhyn]]"
  - "[[Zerkthaeld Drialharn]]"
  - "[[Pourn Fesdosh]]"
  - "[[Giald Shouldgrou]]"
  - "[[Thourk Mournyrex]]"
  - "[[Thour Baendtalild]]"
  - "[[Zirouth Nournvero]]"
  - "[[Wyld Gryshtaeth]]"
  - "[[Gryrnwial Gromkhae]]"
  - "[[Pourn Cymorish]]"
  - "[[Kel Cymorish]]"
  - "[[Thial Forgrosh]]"
  - "[[Yryxmar Drentalaem]]"
  - "[[Memoras Forgrosh]]"
  - "[[Khin Aldouldverys]]"
  - "[[Drounostiax Talirngrael]]"
  - "[[Bam Biandgrem]]"
  - "[[Toth Baendtalild]]"
projects:
  - "[[Project Aldexcou]]"
  - "[[Project Nyrnvereld]]"
leads:
  - "[[Drounostiax Talirngrael]]"
  - "[[Thour Baendtalild]]"
created: 2026-01-01
updated: 2026-01-01
---
# Team Paekarn

Team Paekarn is one of the team notes.

This follows on from [[thourk mournyrex]].

The old plan relied on Sheth Ralyrend.

Action items went to [[2026-05-22 Pe sync]].
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Team\ Paekarn(\||\]\])' docs
docs/Projects/Project Aldexcou.md
docs/Projects/Project Nyrnvereld.md
docs/People/Pourn Fesdosh.md
docs/People/Gryrnwial Gromkhae.md
docs/People/Drounostiax Talirngrael.md
docs/People/Thour Baendtalild.md
docs/People/Kel Cymorish.md
docs/People/Toth Baendtalild.md
docs/People/Yryxmar Drentalaem.md
docs/People/Giald Shouldgrou.md
docs/People/Khin Aldouldverys.md
docs/People/Thourk Mournyrex.md
docs/People/Zirouth Nournvero.md
docs/People/Vus Foulhyn.md
docs/People/Bam Biandgrem.md
docs/People/Thial Forgrosh.md
docs/People/Wyld Gryshtaeth.md
docs/People/Memoras Forgrosh.md
docs/People/Pourn Cymorish.md
docs/People/Zerkthaeld Drialharn.md
```

```
$ find docs -name 'Kel Cymorish.md'
docs/People/Kel Cymorish.md
```

```
$ cat 'docs/People/Kel Cymorish.md'
---
components: [person]
status: draft
team: "[[Team Paekarn]]"
reports: []
manager: "[[Ostaex Foulhyn]]"
created: 2026-01-01
updated: 2026-01-01
---
# Kel Cymorish

Kel Cymorish is one of the person notes.

This follows on from [[Luthaldyx Draldcus]].

The old plan relied on 2026-12-16 Vurk sync.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Kel\ Cymorish(\||\]\])' docs
docs/Docs/Zaththiar Review.md
docs/Projects/Project Khendzyrn.md
docs/People/Ostaex Foulhyn.md
docs/Teams/Team Paekarn.md
docs/Meetings/2026-10-01 Talaern sync.md
docs/Meetings/2026-01-11 Yrild sync.md
docs/Meetings/2026-04-08 Lith sync.md
docs/Meetings/2026-06-16 Ostim sync.md
docs/Meetings/2026-06-12 Morould sync.md
docs/Meetings/2026-07-15 Bun sync.md
```

```
$ find docs -name 'Bam Biandgrem.md'
docs/People/Bam Biandgrem.md
```

```
$ cat 'docs/People/Bam Biandgrem.md'
---
components: [person]
status: draft
team: "[[Team Paekarn]]"
reports: []
manager: "[[Morold Noundaldiarn]]"
created: 2026-01-01
updated: 2026-01-01
---
# Bam Biandgrem

Bam Biandgrem is one of the person notes.

Raised first by [[Ki Foulhyn]].

Action items went to [[graex tirax]].

This follows on from [[Thour Baendtalild]]. Even now Thour Baendtalild comes up.

Action items went to [[2026-07-25 Pyl sync]].

The details are in [[Shyldbol Retro]], which nobody has written.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Bam\ Biandgrem(\||\]\])' docs
docs/Projects/Project Doveraex.md
docs/People/Morold Noundaldiarn.md
docs/Teams/Team Paekarn.md
docs/Meetings/2026-06-26 To sync.md
docs/Meetings/2026-12-28 Miax sync.md
docs/Meetings/2026-10-23 Grund sync.md
```

```
$ find docs -name 'Wyld Gryshtaeth.md'
docs/People/Wyld Gryshtaeth.md
```

```
$ cat 'docs/People/Wyld Gryshtaeth.md'
---
components: [person]
status: draft
team: "[[Team Paekarn]]"
reports:
  - "[[Gresh Grarkmorurk]]"
manager: "[[Zerkthaeld Drialharn]]"
created: 2026-01-01
updated: 2026-01-01
---
# Wyld Gryshtaeth

Wyld Gryshtaeth is one of the person notes.

Action items went to [[Graex Tirax|graex]].

This follows on from [[Braermyth Grarkmorurk|braermyth]]. Even now Braermyth Grarkmorurk comes up.

Raised first by [[weraldar plan]]. Even now Weraldar Plan comes up.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Wyld\ Gryshtaeth(\||\]\])' docs
docs/Docs/Polran Plan.md
docs/Docs/Drerkaldian Notes.md
docs/Projects/Project Kyshkhul.md
docs/People/Gresh Grarkmorurk.md
docs/People/Zerkthaeld Drialharn.md
docs/Teams/Team Paekarn.md
docs/Meetings/2026-10-01 Talaern sync.md
docs/Meetings/2026-05-02 Grous sync.md
docs/Meetings/2026-04-08 Lith sync.md
docs/Meetings/2026-09-12 Fyrk sync.md
docs/Meetings/2026-03-22 Zyr sync.md
docs/Meetings/2026-10-08 Zourn sync.md
docs/Meetings/2026-07-15 Bun sync.md
docs/Meetings/2026-12-13 Mun sync.md
```

... and 53 more commands.

## team-wiki / filter / grep

Task: `{"kind": "meeting", "f1": "project", "x": "Project Nulcial", "f2": "attendees", "y": "Fiand Gromkhae"}`. True answer: `["2026-09-25 Ha sync"]`
Arm's answer: `["2026-09-25 Ha sync"]`

```
$ grep -rlE --include='*.md' '^project: "\[\[Project\ Nulcial(\||\]\])' docs
docs/Docs/Goldrirn Review.md
docs/Docs/Khydous Review.md
docs/Meetings/2026-01-07 Quenur sync.md
docs/Meetings/2026-09-25 Ha sync.md
docs/Meetings/2026-04-09 Drash sync.md
docs/Meetings/2026-05-10 Talath sync.md
docs/Meetings/2026-09-12 Fyrk sync.md
docs/Meetings/2026-03-22 Zyr sync.md
docs/Meetings/2026-10-23 Grund sync.md
```

```
$ grep -rlE --include='*.md' '^project: "\[\[Project\ Nulcial(\||\]\])' docs
docs/Docs/Goldrirn Review.md
docs/Docs/Khydous Review.md
docs/Meetings/2026-01-07 Quenur sync.md
docs/Meetings/2026-09-25 Ha sync.md
docs/Meetings/2026-04-09 Drash sync.md
docs/Meetings/2026-05-10 Talath sync.md
docs/Meetings/2026-09-12 Fyrk sync.md
docs/Meetings/2026-03-22 Zyr sync.md
docs/Meetings/2026-10-23 Grund sync.md
```

```
$ grep -H -A12 -E '^(components|attendees):' 'docs/Docs/Goldrirn Review.md' 'docs/Docs/Khydous Review.md' 'docs/Meetings/2026-01-07 Quenur sync.md' 'docs/Meetings/2026-09-25 Ha sync.md' 'docs/Meetings/2026-04-09 Drash sync.md' 'docs/Meetings/2026-05-10 Talath sync.md' 'docs/Meetings/2026-09-12 Fyrk sync.md' 'docs/Meetings/2026-03-22 Zyr sync.md' 'docs/Meetings/2026-10-23 Grund sync.md'
docs/Docs/Goldrirn Review.md:components: [document]
docs/Docs/Goldrirn Review.md-status: draft
docs/Docs/Goldrirn Review.md-project: "[[Project Nulcial]]"
docs/Docs/Goldrirn Review.md-authors:
docs/Docs/Goldrirn Review.md-  - "[[Giald Shouldgrou]]"
docs/Docs/Goldrirn Review.md-  - "[[Memoras Forgrosh]]"
docs/Docs/Goldrirn Review.md-created: 2026-01-01
docs/Docs/Goldrirn Review.md-updated: 2026-01-01
docs/Docs/Goldrirn Review.md----
docs/Docs/Goldrirn Review.md-# Goldrirn Review
docs/Docs/Goldrirn Review.md-
docs/Docs/Goldrirn Review.md-Goldrirn Review is one of the document notes.
docs/Docs/Goldrirn Review.md-
--
docs/Docs/Khydous Review.md:components: [document]
docs/Docs/Khydous Review.md-status: draft
docs/Docs/Khydous Review.md-project: "[[Project Nulcial]]"
docs/Docs/Khydous Review.md-authors:
docs/Docs/Khydous Review.md-  - "[[Ostaex Foulhyn]]"
docs/Docs/Khydous Review.md-  - "[[Memoras Forgrosh]]"
docs/Docs/Khydous Review.md-created: 2026-01-01
docs/Docs/Khydous Review.md-updated: 2026-01-01
docs/Docs/Khydous Review.md----
docs/Docs/Khydous Review.md-# Khydous Review
docs/Docs/Khydous Review.md-
docs/Docs/Khydous Review.md-Khydous Review is one of the document notes.
docs/Docs/Khydous Review.md-
--
docs/Meetings/2026-01-07 Quenur sync.md:components: [meeting]
docs/Meetings/2026-01-07 Quenur sync.md-status: draft
docs/Meetings/2026-01-07 Quenur sync.md-project: "[[Project Nulcial]]"
docs/Meetings/2026-01-07 Quenur sync.md:attendees:
docs/Meetings/2026-01-07 Quenur sync.
... (7832 characters in all)
```

## team-wiki / ancestors / grep

Task: `{"note": "Hosh Shandvias", "field": "manager", "depth": 2}`. True answer: `["Luthaldyx Draldcus"]`
Arm's answer: `["Luthaldyx Draldcus"]`

```
$ find docs -name 'Hosh Shandvias.md'
docs/People/Hosh Shandvias.md
```

```
$ cat 'docs/People/Hosh Shandvias.md'
---
components: [person]
status: draft
team: "[[Team Dysshou]]"
reports: []
manager: "[[Luthaldyx Draldcus]]"
created: 2026-01-01
updated: 2026-01-01
---
# Hosh Shandvias

Hosh Shandvias is one of the person notes.

Someone mentioned Veruxverold Tirax in passing.

The details are in [[Moriarmoround Proposal]], which nobody has written.
```

```
$ find docs -name 'Luthaldyx Draldcus.md'
docs/People/Luthaldyx Draldcus.md
```

```
$ cat 'docs/People/Luthaldyx Draldcus.md'
---
components: [person]
status: draft
team: "[[Team Duldbae]]"
reports:
  - "[[Thial Forgrosh]]"
  - "[[Hosh Shandvias]]"
  - "[[Ceshveran Gromkhae]]"
  - "[[Paernveral Vathquenol]]"
created: 2026-01-01
updated: 2026-01-01
---
# Luthaldyx Draldcus

Luthaldyx Draldcus is one of the person notes.

Ask 2026-10-01 Talaern sync if this is still true.

Raised first by [[Pourn Cymorish]].
```

## team-wiki / missing / grep

Task: `{}`. True answer: `["Gryrkgaeth Brief", "Kethvurn Retro", "Laendwaerk Proposal", "Lildshurk Brief", "Moriarmoround Proposal", "Quenerkdrul Proposal", "Roupym Brief", "Shyldbol Retro", "Toustaend Proposal", "Voxvux Retro", "Yrouldwox Proposal"]`
Arm's answer: `["gryrkgaeth brief", "kethvurn retro", "laendwaerk proposal", "lildshurk brief", "moriarmoround proposal", "quenerkdrul proposal", "roupym brief", "shyldbol retro", "toustaend proposal", "voxvux retro", "yrouldwox proposal"]`

```
$ comm -23 <(grep -rhoE --include='*.md' '\[\[[^]|#]+' docs | sed 's/\[\[//' | tr '[:upper:]' '[:lower:]' | sort -u) <(find docs -name '*.md' -printf '%f\n' | sed 's/\.md$//' | tr '[:upper:]' '[:lower:]' | sort -u)
gryrkgaeth brief
kethvurn retro
laendwaerk proposal
lildshurk brief
moriarmoround proposal
quenerkdrul proposal
roupym brief
shyldbol retro
toustaend proposal
voxvux retro
yrouldwox proposal
```

## team-wiki / unlinked / grep

Task: `{"note": "Tux Talirngrael"}`. True answer: `["Project Dryldgryx"]`
Arm's answer: `["Project Dryldgryx"]`

```
$ grep -rnwF --include='*.md' 'Tux Talirngrael' docs | sed -E 's/\[\[[^]]*\]\]//g' | grep -wF 'Tux Talirngrael'
docs/Projects/Project Dryldgryx.md:31:Ask Tux Talirngrael if this is still true.
docs/People/Tux Talirngrael.md:14:# Tux Talirngrael
docs/People/Tux Talirngrael.md:16:Tux Talirngrael is one of the person notes.
```

## team-wiki / phrase / grep

Task: `{"phrase": "offsite agenda"}`. True answer: `["2026-06-11 Morirk sync"]`
Arm's answer: `["2026-06-11 Morirk sync"]`

```
$ grep -rliF --include='*.md' 'offsite agenda' docs
docs/Meetings/2026-06-11 Morirk sync.md
```

## team-wiki / lookup / lorewright

Task: `{"note": "Team Duldbae", "field": "leads"}`. True answer: `["Gurn Talirngrael"]`
Arm's answer: `["Gurn Talirngrael"]`

```
$ lorewright get 'Team Duldbae' --fields leads --json
{"fields":{"leads":["[[Gurn Talirngrael]]"]},"name":"Team Duldbae","path":"Teams/Team Duldbae.md","traits":["team"]}
```

## team-wiki / refs / lorewright

Task: `{"note": "Fi Tirax"}`. True answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`
Arm's answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`

```
$ lorewright refs 'Fi Tirax' --limit 1000000 --json
{"narrowed_by":null,"note":"Fi Tirax","refs":[{"dist":1,"fields":["attendees"],"name":"2026-06-11 Morirk sync","quote":null,"trait":"meeting"},{"dist":1,"fields":["attendees"],"name":"2026-09-23 Hond sync","quote":null,"trait":"meeting"},{"dist":1,"fields":["attendees"],"name":"2026-11-08 Rael sync","quote":null,"trait":"meeting"},{"dist":1,"fields":["contributors"],"name":"Project Taloure","quote":null,"trait":"project"},{"dist":1,"fields":["reports"],"name":"Morynyraeth Gromkhae","quote":null,"trait":"person"}]}
```

## team-wiki / path / lorewright

Task: `{"a": "2026-10-22 Bae sync", "b": "2026-07-22 Miash sync"}`. True answer: `2`
Arm's answer: `2`

```
$ lorewright chains '2026-10-22 Bae sync' '2026-07-22 Miash sync' --max 1 --len 12 --short --through-hubs --json
{"chains":[[{"back":[],"from":"2026-10-22 Bae sync","fwd":["attendees"],"quote":null,"to":"Drounostiax Talirngrael"},{"back":["attendees"],"from":"Drounostiax Talirngrael","fwd":[],"quote":null,"to":"2026-07-22 Miash sync"}]],"from":"2026-10-22 Bae sync","to":"2026-07-22 Miash sync"}
```

## team-wiki / neighbourhood / lorewright

Task: `{"note": "Team Paekarn", "kind": "person", "depth": 2}`. True answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`
Arm's answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`

```
$ lorewright around 'Team Paekarn' --depth 2 --no-text --through-hubs --where person --limit 1000000 --json
{"count":33,"depth":2,"narrowed_by":"(person)","not_walked_through":[],"note":"Team Paekarn","notes":[{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Bam Biandgrem","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["leads","members"],"hub":false,"name":"Drounostiax Talirngrael","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Giald Shouldgrou","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Gryrnwial Gromkhae","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Kel Cymorish","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Khin Aldouldverys","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Memoras Forgrosh","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Pourn Cymorish","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Pourn Fesdosh","trait":"person","via":"Team Paekarn"},{"back":["team"],"by_fields":true,"dist":1,"fwd":["members"],"hub":false,"name":"Thial Forgrosh","trait":"person","via":"Team Paekarn"},{"back":["team
... (4766 characters in all)
```

## team-wiki / filter / lorewright

Task: `{"kind": "meeting", "f1": "project", "x": "Project Nulcial", "f2": "attendees", "y": "Fiand Gromkhae"}`. True answer: `["2026-09-25 Ha sync"]`
Arm's answer: `["2026-09-25 Ha sync"]`

```
$ lorewright query 'meeting && project == [[Project Nulcial]] && attendees contains [[Fiand Gromkhae]]' --limit 1000000 --json
[{"name":"2026-09-25 Ha sync","path":"Meetings/2026-09-25 Ha sync.md"}]
```

## team-wiki / ancestors / lorewright

Task: `{"note": "Hosh Shandvias", "field": "manager", "depth": 2}`. True answer: `["Luthaldyx Draldcus"]`
Arm's answer: `["Luthaldyx Draldcus"]`

```
$ lorewright get 'Hosh Shandvias' --fields manager --json
{"fields":{"manager":"[[Luthaldyx Draldcus]]"},"name":"Hosh Shandvias","path":"People/Hosh Shandvias.md","traits":["person"]}
```

```
$ lorewright get 'Luthaldyx Draldcus' --fields manager --json
{"fields":{"manager":""},"name":"Luthaldyx Draldcus","path":"People/Luthaldyx Draldcus.md","traits":["person"]}
```

## team-wiki / missing / lorewright

Task: `{}`. True answer: `["Gryrkgaeth Brief", "Kethvurn Retro", "Laendwaerk Proposal", "Lildshurk Brief", "Moriarmoround Proposal", "Quenerkdrul Proposal", "Roupym Brief", "Shyldbol Retro", "Toustaend Proposal", "Voxvux Retro", "Yrouldwox Proposal"]`
Arm's answer: `["Gryrkgaeth Brief", "Kethvurn Retro", "Laendwaerk Proposal", "Lildshurk Brief", "Moriarmoround Proposal", "Quenerkdrul Proposal", "Roupym Brief", "Shyldbol Retro", "Toustaend Proposal", "Voxvux Retro", "Yrouldwox Proposal"]`

```
$ lorewright missing --limit 1000000 --json
{"missing":[{"from":["2026-09-27 Osty sync"],"links":1,"name":"Gryrkgaeth Brief"},{"from":["Bymhy Gryshtaeth"],"links":1,"name":"Kethvurn Retro"},{"from":["2026-10-07 Quenis sync"],"links":1,"name":"Laendwaerk Proposal"},{"from":["2026-08-04 Ostoun sync"],"links":1,"name":"Lildshurk Brief"},{"from":["Hosh Shandvias"],"links":1,"name":"Moriarmoround Proposal"},{"from":["Thourk Mournyrex"],"links":1,"name":"Quenerkdrul Proposal"},{"from":["Weraldar Plan"],"links":1,"name":"Roupym Brief"},{"from":["Bam Biandgrem"],"links":1,"name":"Shyldbol Retro"},{"from":["Pourn Cymorish"],"links":1,"name":"Toustaend Proposal"},{"from":["Nialdbrurn Guide"],"links":1,"name":"Voxvux Retro"},{"from":["Drialdquenorn Review"],"links":1,"name":"Yrouldwox Proposal"}],"total":11}
```

## team-wiki / unlinked / lorewright

Task: `{"note": "Tux Talirngrael"}`. True answer: `["Project Dryldgryx"]`
Arm's answer: `["Project Dryldgryx"]`

```
$ lorewright mentions 'Tux Talirngrael' --limit 1000000 --json
[{"line":31,"name":"Project Dryldgryx","path":"Projects/Project Dryldgryx.md","said":"Tux Talirngrael","text":"Ask Tux Talirngrael if this is still true."}]
```

## team-wiki / phrase / lorewright

Task: `{"phrase": "offsite agenda"}`. True answer: `["2026-06-11 Morirk sync"]`
Arm's answer: `["2026-06-11 Morirk sync"]`

```
$ lorewright find 'offsite agenda' --body --limit 1000000 --json
{"hits":[{"field":null,"heading":"2026-06-11 Morirk sync","line":20,"name":"2026-06-11 Morirk sync","path":"Meetings/2026-06-11 Morirk sync.md","text":"This touches the offsite agenda as well.","trait":"meeting"}],"lines":1,"narrowed_by":null,"notes":1,"query":"\"offsite agenda\""}
```

## team-wiki / lookup / lorewright-text

Task: `{"note": "Team Duldbae", "field": "leads"}`. True answer: `["Gurn Talirngrael"]`
Arm's answer: `["Gurn Talirngrael"]`

```
$ lorewright get 'Team Duldbae' --fields leads
Team Duldbae (Teams/Team Duldbae.md)
leads: [[Gurn Talirngrael]]
```

## team-wiki / refs / lorewright-text

Task: `{"note": "Fi Tirax"}`. True answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`
Arm's answer: `["2026-06-11 Morirk sync", "2026-09-23 Hond sync", "2026-11-08 Rael sync", "Morynyraeth Gromkhae", "Project Taloure"]`

```
$ lorewright refs 'Fi Tirax' --limit 1000000
Fi Tirax (person): linked from 5 notes
attendees: 2026-06-11 Morirk sync (meeting), 2026-09-23 Hond sync (meeting), 2026-11-08 Rael sync (meeting)
contributors: Project Taloure (project)
reports: Morynyraeth Gromkhae (person)
```

## team-wiki / path / lorewright-text

Task: `{"a": "2026-10-22 Bae sync", "b": "2026-07-22 Miash sync"}`. True answer: `2`
Arm's answer: `2`

```
$ lorewright chains '2026-10-22 Bae sync' '2026-07-22 Miash sync' --max 1 --len 12 --short --through-hubs
2026-10-22 Bae sync to 2026-07-22 Miash sync: 1 way, shortest 2 steps
1. 2026-10-22 Bae sync -attendees-> Drounostiax Talirngrael <-attendees- 2026-07-22 Miash sync
```

## team-wiki / neighbourhood / lorewright-text

Task: `{"note": "Team Paekarn", "kind": "person", "depth": 2}`. True answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`
Arm's answer: `["Bam Biandgrem", "Dindthirn Nournvero", "Drounostiax Talirngrael", "Fiand Gromkhae", "Giald Shouldgrou", "Gresh Grarkmorurk", "Gryrnwial Gromkhae", "Kel Cymorish", "Khin Aldouldverys", "Laexmorur Nournvero", "Luthaldyx Draldcus", "Memoras Forgrosh", "Moreth Cymorish", "Morold Noundaldiarn", "Morynyraeth Gromkhae", "Nu Foulhyn", "Ostaex Foulhyn", "Pourn Cymorish", "Pourn Fesdosh", "Ryth Shounhosh"`

```
$ lorewright around 'Team Paekarn' --depth 2 --no-text --through-hubs --where person --limit 1000000
Team Paekarn (team): 33 notes within 2 steps matching (person)
1 step:
  person: -members-> Bam Biandgrem; -leads,members-> Drounostiax Talirngrael; -members-> Giald Shouldgrou; -members-> Gryrnwial Gromkhae; -members-> Kel Cymorish; -members-> Khin Aldouldverys; -members-> Memoras Forgrosh; -members-> Pourn Cymorish; -members-> Pourn Fesdosh; -members-> Thial Forgrosh; -leads,members-> Thour Baendtalild; -members-> Thourk Mournyrex; -members-> Toth Baendtalild; -members-> Vus Foulhyn; -members-> Wyld Gryshtaeth; -members-> Yryxmar Drentalaem; -members-> Zerkthaeld Drialharn; -members-> Zirouth Nournvero
2 steps:
  person: Dindthirn Nournvero (via Thial Forgrosh); Fiand Gromkhae (via Project Nyrnvereld); Gresh Grarkmorurk (via Wyld Gryshtaeth); Laexmorur Nournvero (via Giald Shouldgrou); Luthaldyx Draldcus (via Thial Forgrosh); Moreth Cymorish (via Gryrnwial Gromkhae); Morold Noundaldiarn (via Bam Biandgrem); Morynyraeth Gromkhae (via Vus Foulhyn); Nu Foulhyn (via Zerkthaeld Drialharn); Ostaex Foulhyn (via Kel Cymorish); Ryth Shounhosh (via Pourn Fesdosh); Talaern Shaespash (via Project Aldexcou); Tux Talirngrael (via Vus Foulhyn); Veryth Alduldgrum (via Yryxmar Drentalaem); Yryxgrurn Saegrul (via Memoras Forgrosh)
```

## team-wiki / filter / lorewright-text

Task: `{"kind": "meeting", "f1": "project", "x": "Project Nulcial", "f2": "attendees", "y": "Fiand Gromkhae"}`. True answer: `["2026-09-25 Ha sync"]`
Arm's answer: `["2026-09-25 Ha sync"]`

```
$ lorewright query 'meeting && project == [[Project Nulcial]] && attendees contains [[Fiand Gromkhae]]' --limit 1000000
2026-09-25 Ha sync
```

## team-wiki / ancestors / lorewright-text

Task: `{"note": "Hosh Shandvias", "field": "manager", "depth": 2}`. True answer: `["Luthaldyx Draldcus"]`
Arm's answer: `["Luthaldyx Draldcus"]`

```
$ lorewright get 'Hosh Shandvias' --fields manager
Hosh Shandvias (People/Hosh Shandvias.md)
manager: [[Luthaldyx Draldcus]]
```

```
$ lorewright get 'Luthaldyx Draldcus' --fields manager
Luthaldyx Draldcus (People/Luthaldyx Draldcus.md)
manager:
```

## team-wiki / missing / lorewright-text

Task: `{}`. True answer: `["Gryrkgaeth Brief", "Kethvurn Retro", "Laendwaerk Proposal", "Lildshurk Brief", "Moriarmoround Proposal", "Quenerkdrul Proposal", "Roupym Brief", "Shyldbol Retro", "Toustaend Proposal", "Voxvux Retro", "Yrouldwox Proposal"]`
Arm's answer: `["Gryrkgaeth Brief", "Kethvurn Retro", "Laendwaerk Proposal", "Lildshurk Brief", "Moriarmoround Proposal", "Quenerkdrul Proposal", "Roupym Brief", "Shyldbol Retro", "Toustaend Proposal", "Voxvux Retro", "Yrouldwox Proposal"]`

```
$ lorewright missing --limit 1000000
  1  Gryrkgaeth Brief  <- 2026-09-27 Osty sync
  1  Kethvurn Retro  <- Bymhy Gryshtaeth
  1  Laendwaerk Proposal  <- 2026-10-07 Quenis sync
  1  Lildshurk Brief  <- 2026-08-04 Ostoun sync
  1  Moriarmoround Proposal  <- Hosh Shandvias
  1  Quenerkdrul Proposal  <- Thourk Mournyrex
  1  Roupym Brief  <- Weraldar Plan
  1  Shyldbol Retro  <- Bam Biandgrem
  1  Toustaend Proposal  <- Pourn Cymorish
  1  Voxvux Retro  <- Nialdbrurn Guide
  1  Yrouldwox Proposal  <- Drialdquenorn Review
11 unwritten link targets
```

## team-wiki / unlinked / lorewright-text

Task: `{"note": "Tux Talirngrael"}`. True answer: `["Project Dryldgryx"]`
Arm's answer: `["Project Dryldgryx"]`

```
$ lorewright mentions 'Tux Talirngrael' --limit 1000000
Project Dryldgryx:31  Ask Tux Talirngrael if this is still true.
1 unlinked mentions
```

## team-wiki / phrase / lorewright-text

Task: `{"phrase": "offsite agenda"}`. True answer: `["2026-06-11 Morirk sync"]`
Arm's answer: `["2026-06-11 Morirk sync"]`

```
$ lorewright find 'offsite agenda' --body --limit 1000000
"offsite agenda": 1 line in 1 note
2026-06-11 Morirk sync (meeting)
  2026-06-11 Morirk sync: This touches the offsite agenda as well.
```

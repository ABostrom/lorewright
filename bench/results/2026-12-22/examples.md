# Example transcripts

One task per family per arm, on the smallest vault of the first seed: every command an arm ran and everything it read. Long outputs are cut at 1,500 characters here (the scores count all of it).

## code-docs / lookup / naive-grep

Task: `{"note": "Team Quenashyrol", "field": "leads"}`. True answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`
Arm's answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`

```
$ find docs -iname 'Team Quenashyrol.md'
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
$ find docs -iname griam_client.md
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
$ find docs -iname vera_store.md
docs/Modules/vera_store.md
```

```
$ cat docs/Modules/vera_store.md
---
components: [module]
status: draft
area: "[[Kem Search]]"
used_by:
  - "[[thia_client]]"
  - "[[talaes_client]]"
  - "[[griam_client]]"
depends_on:
  - "[[kysh_util]]"
  - "[[aldond_store]]"
  - "[[dras_core]]"
owner: "[[Team Quenashyrol]]"
created: 2026-01-01
updated: 2026-01-01
---
# vera_store

vera_store is one of the module notes.

It was split out of [[khiax_store]] last year.

A comment in the code points at PUT yryrs.

This calls into [[POST thyrns]] on every request.

This touches the schema drift as well.
```

```
$ grep -rliE --include='*.md' '\[\[vera_store(\||#|\]\])' docs
docs/Modules/aldond_store.md
docs/Modules/thia_client.md
docs/Modules/kysh_util.md
docs/Modules/dras_core.md
docs/Modules/griam_client.md
docs/Modules/talaes_client.md
docs/People/Bath Zindhould.md
docs/People/Kermorork Aldybrol.md
docs/APIs/GET valds.md
docs/Areas/Kem Search.md
docs/Decisions/ADR 311 Finkym.md
```

```
$ find docs -iname vu_store.md
docs/Modules/vu_store.md
```

```
$ cat docs/Modules/vu_store.md
---
components: [module]
status: draft
area: "[[Draes Payments]]"
used_by:
  - "[[wex_client]]"
  - "[[hond_util]]"
  - "[[khiax_store]]"
  - "[[verae_store]]"
  - "[[griam_client]]"
depends_on:
  - "[[aldold_io]]"
  - "[[loush_client]]"
owner: "[[Team Quenashyrol]]"
created: 2026-01-01
updated: 2026-01-01
---
# vu_store

vu_store is one of the module notes.

See [[ADR 020 Zyndgur]] for the details. Even now ADR 020 Zyndgur comes up.
```

```
$ grep -rliE --include='*.md' '\[\[vu_store(\||#|\]\])' docs
docs/Modules/khiax_store.md
docs/Modules/wex_client.md
docs/Modules/verae_store.md
docs/Modules/aldold_io.md
docs/Modules/griam_client.md
docs/Modules/loush_client.md
docs/Modules/hond_util.md
docs/Modules/rix_util.md
docs/People/Kyl Moroldhax.md
docs/Services/cor-svc.md
docs/Areas/Draes Payments.md
docs/Decisions/ADR 132 Gaelfynd.md
docs/Decisions/ADR 090 Kundgri.md
```

## code-docs / neighbourhood / naive-grep

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ find docs -iname 'Team Lialiax.md'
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
$ find docs -iname shir_core.md
docs/Modules/shir_core.md
```

```
$ cat docs/Modules/shir_core.md
---
components: [module]
status: draft
area: "[[Ostour Search]]"
used_by:
  - "[[dound_model]]"
depends_on:
  - "[[aldold_io]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# shir_core

shir_core is one of the module notes.

It was split out of [[aldeth_core]] last year. Even now aldeth_core comes up.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[shir_core(\||\]\])' docs
docs/Modules/dound_model.md
docs/Modules/aldold_io.md
docs/Areas/Ostour Search.md
docs/Decisions/ADR 371 Sirerk.md
```

```
$ find docs -iname kash_model.md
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
$ find docs -iname 'Liarnbae Rysvem.md'
docs/People/Liarnbae Rysvem.md
```

```
$ cat 'docs/People/Liarnbae Rysvem.md'
---
components: [person]
status: draft
aliases:
  - Brialddren
team: "[[Team Lialiax]]"
reviews: []
created: 2026-01-01
updated: 2026-01-01
---
# Liarnbae Rysvem

Liarnbae Rysvem is one of the person notes.

It was split out of [[drous_store]] last year.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Liarnbae\ Rysvem(\||\]\])' docs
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
$ find docs -iname gould_store.md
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
$ find docs -iname dras_core.md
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
$ find docs -iname land_util.md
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
$ find docs -iname 'Team Quenashyrol.md'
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
$ find docs -iname 'POST moms.md'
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
$ find docs -iname griam_client.md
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
$ find docs -iname vera_store.md
docs/Modules/vera_store.md
```

```
$ cat docs/Modules/vera_store.md
---
components: [module]
status: draft
area: "[[Kem Search]]"
used_by:
  - "[[thia_client]]"
  - "[[talaes_client]]"
  - "[[griam_client]]"
depends_on:
  - "[[kysh_util]]"
  - "[[aldond_store]]"
  - "[[dras_core]]"
owner: "[[Team Quenashyrol]]"
created: 2026-01-01
updated: 2026-01-01
---
# vera_store

vera_store is one of the module notes.

It was split out of [[khiax_store]] last year.

A comment in the code points at PUT yryrs.

This calls into [[POST thyrns]] on every request.

This touches the schema drift as well.
```

```
$ grep -rliE --include='*.md' '\[\[vera_store(\||#|\]\])' docs
docs/Modules/aldond_store.md
docs/Modules/thia_client.md
docs/Modules/kysh_util.md
docs/Modules/dras_core.md
docs/Modules/griam_client.md
docs/Modules/talaes_client.md
docs/People/Bath Zindhould.md
docs/People/Kermorork Aldybrol.md
docs/APIs/GET valds.md
docs/Areas/Kem Search.md
docs/Decisions/ADR 311 Finkym.md
```

```
$ find docs -iname vu_store.md
docs/Modules/vu_store.md
```

```
$ cat docs/Modules/vu_store.md
---
components: [module]
status: draft
area: "[[Draes Payments]]"
used_by:
  - "[[wex_client]]"
  - "[[hond_util]]"
  - "[[khiax_store]]"
  - "[[verae_store]]"
  - "[[griam_client]]"
depends_on:
  - "[[aldold_io]]"
  - "[[loush_client]]"
owner: "[[Team Quenashyrol]]"
created: 2026-01-01
updated: 2026-01-01
---
# vu_store

vu_store is one of the module notes.

See [[ADR 020 Zyndgur]] for the details. Even now ADR 020 Zyndgur comes up.
```

```
$ grep -rliE --include='*.md' '\[\[vu_store(\||#|\]\])' docs
docs/Modules/khiax_store.md
docs/Modules/wex_client.md
docs/Modules/verae_store.md
docs/Modules/aldold_io.md
docs/Modules/griam_client.md
docs/Modules/loush_client.md
docs/Modules/hond_util.md
docs/Modules/rix_util.md
docs/People/Kyl Moroldhax.md
docs/Services/cor-svc.md
docs/Areas/Draes Payments.md
docs/Decisions/ADR 132 Gaelfynd.md
docs/Decisions/ADR 090 Kundgri.md
```

## code-docs / neighbourhood / grep

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ find docs -iname 'Team Lialiax.md'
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
$ find docs -iname shir_core.md
docs/Modules/shir_core.md
```

```
$ cat docs/Modules/shir_core.md
---
components: [module]
status: draft
area: "[[Ostour Search]]"
used_by:
  - "[[dound_model]]"
depends_on:
  - "[[aldold_io]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# shir_core

shir_core is one of the module notes.

It was split out of [[aldeth_core]] last year. Even now aldeth_core comes up.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[shir_core(\||\]\])' docs
docs/Modules/dound_model.md
docs/Modules/aldold_io.md
docs/Areas/Ostour Search.md
docs/Decisions/ADR 371 Sirerk.md
```

```
$ find docs -iname kash_model.md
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
$ find docs -iname 'Liarnbae Rysvem.md'
docs/People/Liarnbae Rysvem.md
```

```
$ cat 'docs/People/Liarnbae Rysvem.md'
---
components: [person]
status: draft
aliases:
  - Brialddren
team: "[[Team Lialiax]]"
reviews: []
created: 2026-01-01
updated: 2026-01-01
---
# Liarnbae Rysvem

Liarnbae Rysvem is one of the person notes.

It was split out of [[drous_store]] last year.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Liarnbae\ Rysvem(\||\]\])' docs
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
$ find docs -iname gould_store.md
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
$ find docs -iname dras_core.md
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
$ find docs -iname land_util.md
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

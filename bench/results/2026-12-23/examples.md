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
$ find docs -iname gald-api.md
docs/Services/gald-api.md
```

```
$ cat docs/Services/gald-api.md
---
components: [service]
status: draft
built_from:
  - "[[kysh_util]]"
owner: "[[Team Nondro]]"
apis:
  - "[[GET ostens]]"
  - "[[PUT zals]]"
  - "[[GET moriass]]"
created: 2026-01-01
updated: 2026-01-01
---
# gald-api

gald-api is one of the service notes.

This calls into [[adr 132 gaelfynd]] on every request.

It was split out of [[ADR 282 Nymkhil]] last year.

See [[Mush Musve]] for the details.

See [[nous-gateway]] for the details.

This touches the circuit breaker as well.
```

```
$ grep -rliE --include='*.md' '\[\[gald\-api(\||#|\]\])' docs
docs/Modules/griam_client.md
docs/APIs/PUT zals.md
docs/APIs/GET ostens.md
docs/APIs/GET moriass.md
```

```
$ find docs -iname 'Team Herkketh.md'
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

... and 3 more commands.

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
$ find docs -iname gys-gateway.md
docs/Services/gys-gateway.md
```

```
$ cat docs/Services/gys-gateway.md
---
components: [service]
status: draft
built_from:
  - "[[brund_model]]"
  - "[[bround_core]]"
owner: "[[Team Lialiax]]"
apis: []
created: 2026-01-01
updated: 2026-01-01
---
# gys-gateway

gys-gateway is one of the service notes.

Nobody is sure Terk Shirkher is still used here.

It was split out of [[team talaeldmorel]] last year.

See [[talo_model|talo_model]] for the details.

This calls into [[shem_model|shem_model]] on every request.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[gys\-gateway(\||\]\])' docs

```

```
$ find docs -iname graeld_client.md
docs/Modules/graeld_client.md
```

```
$ cat docs/Modules/graeld_client.md
---
components: [module]
status: draft
aliases:
  - Aldonshiax
area: "[[Lish Identity]]"
used_by:
  - "[[vyr_io]]"
  - "[[grous_util]]"
depends_on:
  - "[[wex_client]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# graeld_client

graeld_client is one of the module notes.

This calls into [[verae_store|verae_store]] on every request.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[graeld_client(\||\]\])' docs
docs/Modules/wex_client.md
docs/Modules/vyr_io.md
docs/Modules/grous_util.md
docs/Areas/Lish Identity.md
docs/Decisions/ADR 960 Quenartaliand.md
```

```
$ find docs -iname 'Hyth Talouldveror.md'
docs/People/Hyth Talouldveror.md
```

```
$ cat 'docs/People/Hyth Talouldveror.md'
---
components: [person]
status: draft
aliases:
  - Cahiand
team: "[[Team Lialiax]]"
reviews: []
created: 2026-01-01
updated: 2026-01-01
---
# Hyth Talouldveror

Hyth Talouldveror is one of the person notes.

The old notes still mention Ostor Touldnyrn.

See [[Lamnaerk Sourknaeth]] for the details.

See [[nash-worker]] for the details.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Hyth\ Talouldveror(\||\]\])' docs
docs/Teams/Team Lialiax.md
docs/Decisions/ADR 337 Tirtae.md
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
$ find docs -iname gald-api.md
docs/Services/gald-api.md
```

```
$ cat docs/Services/gald-api.md
---
components: [service]
status: draft
built_from:
  - "[[kysh_util]]"
owner: "[[Team Nondro]]"
apis:
  - "[[GET ostens]]"
  - "[[PUT zals]]"
  - "[[GET moriass]]"
created: 2026-01-01
updated: 2026-01-01
---
# gald-api

gald-api is one of the service notes.

This calls into [[adr 132 gaelfynd]] on every request.

It was split out of [[ADR 282 Nymkhil]] last year.

See [[Mush Musve]] for the details.

See [[nous-gateway]] for the details.

This touches the circuit breaker as well.
```

```
$ grep -rliE --include='*.md' '\[\[gald\-api(\||#|\]\])' docs
docs/Modules/griam_client.md
docs/APIs/PUT zals.md
docs/APIs/GET ostens.md
docs/APIs/GET moriass.md
```

```
$ find docs -iname 'Team Herkketh.md'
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

... and 3 more commands.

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
$ find docs -iname gys-gateway.md
docs/Services/gys-gateway.md
```

```
$ cat docs/Services/gys-gateway.md
---
components: [service]
status: draft
built_from:
  - "[[brund_model]]"
  - "[[bround_core]]"
owner: "[[Team Lialiax]]"
apis: []
created: 2026-01-01
updated: 2026-01-01
---
# gys-gateway

gys-gateway is one of the service notes.

Nobody is sure Terk Shirkher is still used here.

It was split out of [[team talaeldmorel]] last year.

See [[talo_model|talo_model]] for the details.

This calls into [[shem_model|shem_model]] on every request.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[gys\-gateway(\||\]\])' docs

```

```
$ find docs -iname graeld_client.md
docs/Modules/graeld_client.md
```

```
$ cat docs/Modules/graeld_client.md
---
components: [module]
status: draft
aliases:
  - Aldonshiax
area: "[[Lish Identity]]"
used_by:
  - "[[vyr_io]]"
  - "[[grous_util]]"
depends_on:
  - "[[wex_client]]"
owner: "[[Team Lialiax]]"
created: 2026-01-01
updated: 2026-01-01
---
# graeld_client

graeld_client is one of the module notes.

This calls into [[verae_store|verae_store]] on every request.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[graeld_client(\||\]\])' docs
docs/Modules/wex_client.md
docs/Modules/vyr_io.md
docs/Modules/grous_util.md
docs/Areas/Lish Identity.md
docs/Decisions/ADR 960 Quenartaliand.md
```

```
$ find docs -iname 'Hyth Talouldveror.md'
docs/People/Hyth Talouldveror.md
```

```
$ cat 'docs/People/Hyth Talouldveror.md'
---
components: [person]
status: draft
aliases:
  - Cahiand
team: "[[Team Lialiax]]"
reviews: []
created: 2026-01-01
updated: 2026-01-01
---
# Hyth Talouldveror

Hyth Talouldveror is one of the person notes.

The old notes still mention Ostor Touldnyrn.

See [[Lamnaerk Sourknaeth]] for the details.

See [[nash-worker]] for the details.
```

```
$ grep -rliE --include='*.md' '^(\s+- |[a-z_]+: )"\[\[Hyth\ Talouldveror(\||\]\])' docs
docs/Teams/Team Lialiax.md
docs/Decisions/ADR 337 Tirtae.md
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

## code-docs / lookup / one-off

Task: `{"note": "Team Quenashyrol", "field": "leads"}`. True answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`
Arm's answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`

```
$ find docs -iname 'Team Quenashyrol.md' -exec awk '/^[^ ]/{p=0} /^leads:/{p=1} p' {} +
leads:
  - "[[Tiax Moushnyth]]"
  - "[[Kyl Moroldhax]]"
```

## code-docs / refs / one-off

Task: `{"note": "POST moms"}`. True answer: `["Tamfoul Leshesh", "braem-gateway"]`
Arm's answer: `["Tamfoul Leshesh", "braem-gateway"]`

```
$ grep -rliE '\[\[POST moms(\||#|\])' docs
docs/People/Tamfoul Leshesh.md
docs/Services/braem-gateway.md
```

## code-docs / path / one-off

Task: `{"a": "griam_client", "b": "aldold_io"}`. True answer: `2`
Arm's answer: `2`

```
$ python3 - <<'E'
import re,glob,os
from collections import defaultdict
G=defaultdict(set);K={}
for p in glob.glob('docs/**/*.md',recursive=True):
  a=os.path.basename(p)[:-3];t=open(p).read();K[a.lower()]=a,t
  for b in re.findall(r'\[\[([^]|#]+)',t):b=b.lower();G[a.lower()].add(b);G[b].add(a.lower())
d={'griam_client':0};q=list(d)
for x in q:
  for y in G[x]:
    if y not in d:d[y]=d[x]+1;q.append(y)
print(d.get('aldold_io'))
E
2
```

## code-docs / neighbourhood / one-off

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ python3 - <<'E'
import re,glob,os
from collections import defaultdict
G=defaultdict(set);K={}
for p in glob.glob('docs/**/*.md',recursive=True):
  a=os.path.basename(p)[:-3];t=open(p).read().split('\n---')[0];K[a.lower()]=a,t
  for b in re.findall(r'\[\[([^]|#]+)',t):b=b.lower();G[a.lower()].add(b);G[b].add(a.lower())
d={'team lialiax':0};q=list(d)
for x in q:
  for y in G[x]:
    if y not in d:d[y]=d[x]+1;q.append(y)
print(*[K[x][0] for x in q[1:] if d[x]<=2 and x in K and '[person]' in K[x][1]],sep='\n')
E
Thil Gouthostus
Dum Khushtyrk
Mush Musve
Hyth Talouldveror
Tourk Shyrnzim
Liarnbae Rysvem
Hon Sythe
Varnpash Morixquenath
Drernwian Shirkher
Ben Shirkher
```

## code-docs / filter / one-off

Task: `{"kind": "module", "f1": "area", "x": "Ostour Search", "f2": "owner", "y": "Team Talaeldmorel"}`. True answer: `["rix_util"]`
Arm's answer: `["rix_util"]`

```
$ grep -rlZE '^area: "\[\[Ostour Search[]|]' docs | xargs -0r grep -lZ '^components: .module' | xargs -0r grep -lzP '\nowner:.*(\n +- .*)*\[\[Team Talaeldmorel[]|]'
docs/Modules/rix_util.md
```

## code-docs / ancestors / one-off

Task: `{"note": "gould_store", "field": "depends_on", "depth": 2}`. True answer: `["dras_core", "land_util", "zyth_client"]`
Arm's answer: `["dras_core", "land_util", "zyth_client"]`

```
$ f(){ find docs -iname "$1.md" -exec awk '/^[^ ]/{p=0} /^depends_on:/{p=1} p' {} + | grep -oP '\[\[\K[^]|]+'; }
f gould_store | tee /dev/stderr | while read -r n; do f "$n"; done
zyth_client
dras_core
land_util
```

## code-docs / missing / one-off

Task: `{}`. True answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`
Arm's answer: `["aldaelnourn runbook", "burgrin rfc", "grianbaeth migration", "hala migration", "naernrul runbook", "ostournwour runbook", "rialpou migration", "rianvor spec", "thaetalu rfc", "zishostysh rfc"]`

```
$ comm -23 <(grep -rhoP '\[\[\K[^]|#]+' docs | tr A-Z a-z | sort -u) <(find docs -name '*.md' -printf '%f\n' | sed 's/\.md$//' | tr A-Z a-z | sort -u)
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

## code-docs / unlinked / one-off

Task: `{"note": "dyrn_core"}`. True answer: `["vound-api"]`
Arm's answer: `["vound-api"]`

```
$ L=$(find docs -name '*dyrn_core*.md' ! -name dyrn_core.md -printf '\\Q%f|' | sed 's/\.md|/\\E|/g')
grep -rlP '(\[\[.*?\]\]|'"$L"'\n)(*SKIP)(*F)|''(?<!\w)dyrn_core(?!\w)' docs
docs/Modules/dyrn_core.md
docs/Services/vound-api.md
```

## code-docs / phrase / one-off

Task: `{"phrase": "hot path"}`. True answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`
Arm's answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`

```
$ grep -rliF 'hot path' docs
docs/People/Aldold Cyrveraern.md
docs/Services/lex-gateway.md
docs/Teams/Team Talaeldmorel.md
docs/Decisions/ADR 789 Khoxostond.md
```

## code-docs / lookup / saved-script

Task: `{"note": "Team Quenashyrol", "field": "leads"}`. True answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`
Arm's answer: `["Kyl Moroldhax", "Tiax Moushnyth"]`

```
$ python3 v.py get 'Team Quenashyrol' leads
Kyl Moroldhax
Tiax Moushnyth
```

## code-docs / refs / saved-script

Task: `{"note": "POST moms"}`. True answer: `["Tamfoul Leshesh", "braem-gateway"]`
Arm's answer: `["Tamfoul Leshesh", "braem-gateway"]`

```
$ python3 v.py refs 'POST moms'
Tamfoul Leshesh
braem-gateway
```

## code-docs / path / saved-script

Task: `{"a": "griam_client", "b": "aldold_io"}`. True answer: `2`
Arm's answer: `2`

```
$ python3 v.py path griam_client aldold_io
2
```

## code-docs / neighbourhood / saved-script

Task: `{"note": "Team Lialiax", "kind": "person", "depth": 2}`. True answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`
Arm's answer: `["Ben Shirkher", "Drernwian Shirkher", "Dum Khushtyrk", "Hon Sythe", "Hyth Talouldveror", "Liarnbae Rysvem", "Mush Musve", "Thil Gouthostus", "Tourk Shyrnzim", "Varnpash Morixquenath"]`

```
$ python3 v.py near 'Team Lialiax' person 2
Ben Shirkher
Drernwian Shirkher
Dum Khushtyrk
Hon Sythe
Hyth Talouldveror
Liarnbae Rysvem
Mush Musve
Thil Gouthostus
Tourk Shyrnzim
Varnpash Morixquenath
```

## code-docs / filter / saved-script

Task: `{"kind": "module", "f1": "area", "x": "Ostour Search", "f2": "owner", "y": "Team Talaeldmorel"}`. True answer: `["rix_util"]`
Arm's answer: `["rix_util"]`

```
$ python3 v.py query module 'area=Ostour Search' 'owner=Team Talaeldmorel'
rix_util
```

## code-docs / ancestors / saved-script

Task: `{"note": "gould_store", "field": "depends_on", "depth": 2}`. True answer: `["dras_core", "land_util", "zyth_client"]`
Arm's answer: `["dras_core", "land_util", "zyth_client"]`

```
$ python3 v.py up gould_store depends_on 2

dras_core
land_util
zyth_client
```

## code-docs / missing / saved-script

Task: `{}`. True answer: `["Aldaelnourn Runbook", "Burgrin RFC", "Grianbaeth Migration", "Hala Migration", "Naernrul Runbook", "Ostournwour Runbook", "Rialpou Migration", "Rianvor Spec", "Thaetalu RFC", "Zishostysh RFC"]`
Arm's answer: `["aldaelnourn runbook", "burgrin rfc", "grianbaeth migration", "hala migration", "naernrul runbook", "ostournwour runbook", "rialpou migration", "rianvor spec", "thaetalu rfc", "zishostysh rfc"]`

```
$ python3 v.py missing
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

## code-docs / unlinked / saved-script

Task: `{"note": "dyrn_core"}`. True answer: `["vound-api"]`
Arm's answer: `["vound-api"]`

```
$ python3 v.py unlinked dyrn_core
vound-api
```

## code-docs / phrase / saved-script

Task: `{"phrase": "hot path"}`. True answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`
Arm's answer: `["ADR 789 Khoxostond", "Aldold Cyrveraern", "Team Talaeldmorel", "lex-gateway"]`

```
$ python3 v.py phrase 'hot path'
ADR 789 Khoxostond
Aldold Cyrveraern
Team Talaeldmorel
lex-gateway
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
{"close":[],"hits":[{"field":null,"heading":"lex-gateway","line":19,"name":"lex-gateway","path":"Services/lex-gateway.md","text":"This touches the hot path as well.","trait":"service"},{"field":null,"heading":"ADR 789 Khoxostond","line":20,"name":"ADR 789 Khoxostond","path":"Decisions/ADR 789 Khoxostond.md","text":"This touches the hot path as well.","trait":"decision"},{"field":null,"heading":"Team Talaeldmorel","line":27,"name":"Team Talaeldmorel","path":"Teams/Team Talaeldmorel.md","text":"This touches the hot path as well.","trait":"team"},{"field":null,"heading":"Aldold Cyrveraern","line":21,"name":"Aldold Cyrveraern","path":"People/Aldold Cyrveraern.md","text":"This touches the hot path as well.","trait":"person"}],"lines":4,"narrowed_by":null,"notes":4,"query":"\"hot path\""}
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
lex-gateway (service)
  lex-gateway: This touches the hot path as well.
ADR 789 Khoxostond (decision)
  ADR 789 Khoxostond: This touches the hot path as well.
Team Talaeldmorel (team)
  Team Talaeldmorel: This touches the hot path as well.
Aldold Cyrveraern (person)
  Aldold Cyrveraern: This touches the hot path as well.
```

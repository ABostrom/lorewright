# Search by meaning: public question sets

Lorewright main c945926 (recall: search-by-meaning 0.1.0 built from plugins/); find: PR #272 at 6383ccd (ranked find; the same code shipped in 2.0.7-pre.153 through #274); talon 0.4.6; tokens o200k_base (gpt-tokenizer). Vaults capped at 2500 notes; 8 resamples of 25 questions.

| Dataset | notes | questions |
|---|---|---|
| SciFact | 2500 | 200 |
| NFCorpus | 2823 | 200 |
| ArguAna | 2500 | 200 |
| SciDocs | 2500 | 200 |
| FiQA | 2500 | 200 |
| HotpotQA (1238 links; 169 of the question pairs linked) | 2500 | 200 |

## nDCG@10

| Dataset | Search by meaning | Ranked find | Meaning + find | Meaning + links | Find + links | grep | talon (hybrid) | talon (lexical) | bge-small (reference) |
|---|---|---|---|---|---|---|---|---|---|
| SciFact | 0.729 | 0.740 | 0.751 | n/a | n/a | 0.548 | 0.721 | 0.727 | 0.751 |
| NFCorpus | 0.348 | 0.329 | 0.351 | n/a | n/a | 0.264 | 0.381 | 0.328 | 0.369 |
| ArguAna | 0.557 | 0.474 | 0.584 | n/a | n/a | 0.225 | 0.676 | 0.636 | 0.688 |
| SciDocs | 0.331 | 0.333 | 0.341 | n/a | n/a | 0.181 | 0.380 | 0.321 | 0.398 |
| FiQA | 0.546 | 0.538 | 0.559 | n/a | n/a | 0.349 | 0.639 | 0.511 | 0.674 |
| HotpotQA | 0.758 | 0.799 | 0.791 | 0.839 | 0.907 | 0.642 | 0.118 | 0.074 | 0.765 |
| All | 0.545 | 0.535 | 0.563 | 0.839 | 0.907 | 0.368 | 0.486 | 0.433 | 0.608 |

## Right note first

| Dataset | Search by meaning | Ranked find | Meaning + find | Meaning + links | Find + links | grep | talon (hybrid) | talon (lexical) | bge-small (reference) |
|---|---|---|---|---|---|---|---|---|---|
| SciFact | 0.635 | 0.640 | 0.655 | n/a | n/a | 0.440 | 0.595 | 0.610 | 0.640 |
| NFCorpus | 0.470 | 0.475 | 0.470 | n/a | n/a | 0.360 | 0.500 | 0.445 | 0.515 |
| ArguAna | 0.285 | 0.275 | 0.295 | n/a | n/a | 0.095 | 0.360 | 0.350 | 0.430 |
| SciDocs | 0.400 | 0.430 | 0.430 | n/a | n/a | 0.230 | 0.480 | 0.395 | 0.510 |
| FiQA | 0.495 | 0.510 | 0.530 | n/a | n/a | 0.280 | 0.660 | 0.545 | 0.690 |
| HotpotQA | 0.820 | 0.900 | 0.860 | 0.775 | 0.900 | 0.670 | 0.115 | 0.070 | 0.785 |
| All | 0.517 | 0.538 | 0.540 | 0.775 | 0.900 | 0.346 | 0.452 | 0.403 | 0.595 |

## A right note in the first ten

| Dataset | Search by meaning | Ranked find | Meaning + find | Meaning + links | Find + links | grep | talon (hybrid) | talon (lexical) | bge-small (reference) |
|---|---|---|---|---|---|---|---|---|---|
| SciFact | 0.825 | 0.865 | 0.870 | n/a | n/a | 0.680 | 0.850 | 0.850 | 0.865 |
| NFCorpus | 0.740 | 0.695 | 0.725 | n/a | n/a | 0.600 | 0.750 | 0.685 | 0.725 |
| ArguAna | 0.830 | 0.670 | 0.855 | n/a | n/a | 0.370 | 0.955 | 0.905 | 0.925 |
| SciDocs | 0.775 | 0.745 | 0.790 | n/a | n/a | 0.515 | 0.815 | 0.770 | 0.820 |
| FiQA | 0.830 | 0.805 | 0.840 | n/a | n/a | 0.665 | 0.880 | 0.765 | 0.875 |
| HotpotQA | 0.995 | 1.000 | 1.000 | 0.995 | 1.000 | 0.950 | 0.145 | 0.090 | 0.975 |
| All | 0.833 | 0.797 | 0.847 | 0.995 | 1.000 | 0.630 | 0.733 | 0.677 | 0.864 |

## MRR@10

| Dataset | Search by meaning | Ranked find | Meaning + find | Meaning + links | Find + links | grep | talon (hybrid) | talon (lexical) | bge-small (reference) |
|---|---|---|---|---|---|---|---|---|---|
| SciFact | 0.703 | 0.712 | 0.721 | n/a | n/a | 0.512 | 0.684 | 0.697 | 0.717 |
| NFCorpus | 0.548 | 0.547 | 0.554 | n/a | n/a | 0.439 | 0.590 | 0.528 | 0.580 |
| ArguAna | 0.469 | 0.410 | 0.496 | n/a | n/a | 0.179 | 0.585 | 0.548 | 0.610 |
| SciDocs | 0.523 | 0.536 | 0.539 | n/a | n/a | 0.321 | 0.584 | 0.515 | 0.614 |
| FiQA | 0.610 | 0.618 | 0.635 | n/a | n/a | 0.408 | 0.728 | 0.610 | 0.759 |
| HotpotQA | 0.886 | 0.943 | 0.916 | 0.861 | 0.937 | 0.759 | 0.127 | 0.077 | 0.859 |
| All | 0.623 | 0.628 | 0.644 | 0.861 | 0.937 | 0.436 | 0.550 | 0.496 | 0.690 |

## HotpotQA: both paragraphs in the first ten

| Method | both in ten | first | calls | tokens (median) | seconds (median) |
|---|---|---|---|---|---|
| Search by meaning | 0.685 | 0.820 | 1.0 | 644 | 0.46 |
| Ranked find | 0.730 | 0.900 | 1.0 | 722 | 0.09 |
| Meaning + find | 0.740 | 0.860 | 2.0 | 2650 | 0.46 |
| Meaning + links | 0.870 | 0.775 | 4.0 | 2071 | 0.46 |
| Find + links | 0.955 | 0.900 | 4.0 | 868 | 0.17 |
| grep | 0.535 | 0.670 | 1.0 | 117 | 0.04 |
| talon (hybrid) | 0.120 | 0.115 | 1.0 | 23 | 0.02 |
| talon (lexical) | 0.080 | 0.070 | 1.0 | 18 | 0.04 |
| bge-small (reference) | 0.730 | 0.785 | 1.0 | 55 | 0.08 |

## HotpotQA: pairs with a link between them, and pairs without

HotpotQA's questions were made from pairs of pages joined by a hyperlink, so most pairs are linked here too. Following links can only help where the pair is linked.

| Both in the first ten | linked pairs (169) | unlinked pairs (31) |
|---|---|---|
| Search by meaning | 0.680 | 0.710 |
| Ranked find | 0.710 | 0.839 |
| Meaning + find | 0.722 | 0.839 |
| Meaning + links | 0.893 | 0.742 |
| Find + links | 0.988 | 0.774 |
| grep | 0.533 | 0.548 |
| talon (hybrid) | 0.112 | 0.161 |
| talon (lexical) | 0.077 | 0.097 |
| bge-small (reference) | 0.740 | 0.677 |

## Cost per question

| Method | calls | tokens (median) | seconds (median) | set-up seconds (total) |
|---|---|---|---|---|
| Search by meaning | 1.0 | 752 | 0.59 | 1 |
| Ranked find | 1.0 | 780 | 0.14 | 0 |
| Meaning + find | 2.0 | 2906 | 0.76 | 0 |
| Meaning + links | 4.0 | 2071 | 0.46 | 0 |
| Find + links | 4.0 | 868 | 0.17 | 0 |
| grep | 1.0 | 192 | 0.07 | 0 |
| talon (hybrid) | 1.0 | 1008 | 0.69 | 5302 |
| talon (lexical) | 1.0 | 980 | 0.04 | 24 |
| bge-small (reference) | 1.0 | 141 | 0.07 | 18 |

## Average ranks, nDCG@10 (48 problems, CD 1.300)

bge-small (reference) 2.19; talon (hybrid) 2.97; Meaning + find 3.17; Ranked find 4.19; Search by meaning 4.25; talon (lexical) 4.59; grep 6.65;

Friedman chi2 128.5, Iman-Davenport F 37.9.

## Average ranks, seconds per search (48 problems, CD 1.088)

talon (lexical) 1.79; grep 1.92; Ranked find 2.98; Search by meaning 4.33; talon (hybrid) 4.40; Meaning + find 5.58;

Friedman chi2 158.2, Iman-Davenport F 90.9.


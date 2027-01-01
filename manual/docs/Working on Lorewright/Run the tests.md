---
components: [guide]
status: done
summary: Unit tests, what CI runs, and the end-to-end suites for the website and the app
area: "[[Working on Lorewright]]"
audience: developer
next: "[[Publish a release]]"
covers:
  - scripts/ci-local.sh
  - tests/e2e/**
  - .github/workflows/end-to-end.yml
verified_at: ebcd98f44aef4a7f5fe939a9888cb0e894c9de05
---
# Run the tests

## Steps

| What | How |
|---|---|
| Unit and integration tests | `cargo test --workspace` |
| Everything CI runs (fmt, clippy `-D warnings`, tests, the web build) | `scripts/ci-local.sh` |
| The commands the README and this manual show | `scripts/manual-examples.py` ([[Update this manual]]) |
| Plus the end-to-end tests | `scripts/ci-local.sh --e2e` |

`ci-local.sh` stops at the first failure and names the step. Use it whenever GitHub Actions can't
run, and say in the pull request that it passed.

**End-to-end**: `tests/e2e/` drives the real programs on a small invented vault written fresh each
run.

- `node tests/e2e/web.mjs` builds the site (full and `--public`), serves it and drives it in headless
  Chromium: Go to note, links, the map, the timeline, public hiding, handout export, no script
  errors.
- `node tests/e2e/desktop.mjs` starts the app under Xvfb, presses keys with xdotool and finds
  buttons by reading the screen with tesseract: opening, editing, the map editor, Generate, no
  logged errors.
- Key screens are compared with `tests/e2e/baselines/*.png` (a screen passes when at most
  0.5% of pixels differ by more than 12%, with both pictures blurred a little). After a deliberate change to the look, `--update` refreshes them;
  look at them before committing.

GitHub runs both suites each night that `main` has changed (`end-to-end.yml`), and keeps the pictures
of a run that failed. To run them on a branch there, choose Actions, end-to-end, Run workflow.

Needs Node 18+, Playwright with Chromium, Python 3 with Pillow, Xvfb, xdotool, ImageMagick and
tesseract-ocr.

# Demo Splint — final receipt, 2026-12-29 (slot 2)

**Outcome: INCOMPLETE.** Working application in a public repository. The release gate fails, nothing is deployed, there is no public demo, no success-ledger row and no Core Memory outcome.

## Why it was relevant, who uses it, what it solves
A solutions engineer whose offline demo breaks on another laptop can replay its path, see which step fails and why, choose the repair, and export a ZIP that opens from a folder. Demand is inferred from this slot's direction and common packaging faults. No user research was done and no existing tool was compared head-to-head.

## Verified source
- Repository: https://github.com/nicholas-ruest/demo-splint-dream-machine-20261229 (public, anonymous HTTP 200)
- Source commit validated in hosted CI: `44eddb725b90d8b20f388175081188f80ba1bdaa`. The commit adding this receipt comes after it.
- Run: https://github.com/nicholas-ruest/demo-splint-dream-machine-20261229/actions/runs/52664419524
  - validate: **success** · release-gate: **failure** · deploy: **skipped**
- Pages URL: HTTP 404. GitHub deployments: 0.

## Reproduce
```sh
./scripts/validate.sh                      # all engineering gates, then the release gate (exit 1)
./scripts/validate.sh --engineering-only   # what the CI validate job runs
```
Covers: fmt, warning-denied Clippy, all-feature tests, release build, warning-free docs, workspace packaging (no-verify), unsafe scan, SVG XML, RustSec, production npm audit, WASM build, lint, frontend unit tests, strict typecheck and build, Playwright.

## Local evidence
- 48 Rust tests, 3 frontend unit tests, 30 browser tests (desktop 1440x900 and Pixel 7), including accessibility scans (serious/critical only; preview frames excluded).
- The exported sample opens from `file://` with its five berth rows and drawn plan.
- A hostile page's refresh, fetch, image, link and location attempts reached a local listener 0 times.
- A full from-scratch local run of `validate.sh` was not done: free disk fell to 158 MB. The from-scratch run is the hosted one.

## Release gate (fails)
| Requirement | Have / need |
|---|---|
| Rust crates | 21 / 20 |
| ADRs | 27 / 25 |
| Full bounded contexts | 6 / 10 |
| Ruvnet integrations | 0 / 3 |
| Enterprise integrations (strict) | 1 / 3 |
| Frontier ahead of strong baseline | 0 / 1 |

Also not met, and not in the script: three scored concepts and the 15-enterprise / 8-ruvnet discovery comparison were not produced; the README integration table lacks full-length revisions; contexts have no domain events or ports except the decision ledger's events; some crates have a single test.

## Frontier mechanism
Necessary-question pruning, adapted from Farsight (arXiv 2612.38503v1, 2026-12-23; its code repository was not verified). Held-out synthetic: 8516 → 5579 questions (−34.5%), 0 verdict mismatches. That baseline is weak. Straightforward local pruning gives the same result, so no advantage or novelty is claimed. Slot 5 also started from Farsight.

## Integrations
- Enterprise, counted: Cloudflare `lol_html` 2.9.0 (`92b690d4`), BSD-3-Clause.
- Supporting, not counted: `cssparser` 0.35.0 (Servo), SWC parser 48.1.1, rust-url, zip 9.
- Ruvnet: none. A search of ruvnet's Rust repositories by description found no natural runtime role. Their source was not examined in depth.
- Rotation: no earlier success in the ledger repairs demo bundles.

## Review and fixes
An independent reviewer and a separate test writer ran. Fixed: "loads offline" steps that failed from a folder; preview navigation escape; rewrites hitting a comment instead of the script; exponential and repeated-use memory blow-ups; deep-nesting crash; duplicate ZIP entries; unscanned `srcset`, `poster`, `style`; lost focus; stale restore offer; sideways scroll. Six RustSec advisories in the ZIP reader were cleared by upgrading it.

## Limits
Checks that files load, not that the product works. URLs built at run time are not seen. ES modules and workers are not repaired, which rules out many bundled single-page apps. Static faults only; no click interactions.

## Language inventory (lines)
Rust source 3051 (includes inline tests) + 475 integration tests · TypeScript app 413 (includes unit tests) · CSS 104 · browser tests and tool scripts 382 · generated WASM glue 467 · synthetic sample JS 22. Handwritten application logic is in Rust; TypeScript renders it.

## Screenshots and trace (in the repository)
| File | SHA-256 |
|---|---|
| docs/assets/desktop.png | `b45133415b486e13d59fcacb32e6dd16d67afa1e6fd5f25ba15fc8941e0f75c5` |
| docs/assets/desktop-repaired.png | `80a0c1697086d0204977c66dfc55ae289ea0c02fb623452d05d9339424b5cd61` |
| docs/assets/mobile.png | `e9d87cc17bc2528fde69c9df1da72bcabe1cb98a704456df974c6aaf9cf97f3a` |
| docs/evidence/primary-journey-trace.zip | `e91f40ac7d9c6fa7805d978acfd8def420517b85a00b4d2ebbf0440894e0bb2a` |

The trace has call stacks and the local WASM binary removed to keep local paths out.

MIT © 2026 Nicholas Ruest

# Demo Splint — final receipt, 2026-12-29 (slot 2)

**Outcome: INCOMPLETE.** Working application in a public repository. The release gate fails, so nothing is deployed, there is no public demo, no success-ledger row and no Core Memory outcome.

## Why it was relevant, who uses it, what it solves
A solutions engineer whose offline demo breaks on another laptop can replay its path, see which step fails and why, choose the repair, and export a ZIP that opens from a folder. Demand is inferred from this slot's direction and common packaging faults. No user research was done and no existing tool was compared head to head.

## Independent verification pass (same day, second session)
Found in the first author's build, confirmed in Chromium over `file://`, and fixed:
- **False "Loads offline".** A local stylesheet, script or image with `crossorigin` or `integrity` was reported as working but is blocked from a folder. Now flagged and repaired.
- **Default bundler builds stayed blank.** `<script type="module" crossorigin>` could only be removed or kept. A self-contained module is now converted to a deferred strict classic script (ADR 28, 29).
- **Release gate.** Integration counts were hardcoded. They are now read from `docs/integrations.tsv`. The earlier "enterprise 1 of 3" was wrong: `lol_html` shipped on 2026-12-10, inside the 30-success cooldown, so the eligible count is **0**.

A separate reviewer then exercised the new conversion and found faults in it (a shared classic script lost its globals, a preload hid or blocked the entry script, `srcset` and media `crossorigin` were missed, a script included twice ran twice). These are fixed with Rust regression tests. Unsafe cases are now left to the user instead of converted.

## Verified source
- Repository: https://github.com/nicholas-ruest/demo-splint-dream-machine-20261229 (public, anonymous HTTP 200, default branch `main`)
- Source commit validated in hosted CI: `185abb4ceab851ec402a11a4326b4499d4ccbde6`. Later commits add only this receipt and status.
- Run: https://github.com/nicholas-ruest/demo-splint-dream-machine-20261229/actions/runs/52667942893
  - validate: **success** · release-gate: **failure** · deploy: **skipped**
- Pages URL: HTTP 404. GitHub deployments: 0. So there is no deployed journey to verify.

## Reproduce
```sh
./scripts/validate.sh                      # all engineering gates, then the release gate (exit 1)
./scripts/validate.sh --engineering-only   # what the CI validate job runs
```
The full command was run locally this time (including a fresh `npm ci`): every engineering step passed and it exited 1 at the release gate. Rust build output was reused from a shared target directory.

## Evidence
- 53 Rust tests, 3 frontend unit tests, 32 browser tests (desktop 1440x900 and Pixel 7), RustSec and production npm audit clean.
- Browser tests open exports from `file://`: the sample, and a default bundler build that is blank as received and runs after repair.
- Screenshots and trace come from a local production build, not a deployment.

## Release gate (fails)
| Requirement | Have / need |
|---|---|
| Rust crates | 21 / 20 |
| ADRs | 29 / 25 |
| Full bounded contexts | 6 / 10 |
| Ruvnet integrations | 0 / 3 |
| Enterprise integrations (eligible) | 0 / 3 |
| Frontier ahead of strong baseline | 0 / 1 |

Also not met, and not in the script: three scored concepts and the 15-enterprise / 8-ruvnet discovery comparison; full-length revisions in the README table; domain events and ports outside the decision ledger; several crates have one test or none of their own.

## What was not attempted in this pass
No new frontier method was searched for or preregistered, and the product was not re-scoped. Three eligible enterprise and three ruvnet integrations with real roles were not found by the first author, and adding thin wrappers to raise a count is ruled out by the contract. The eligibility rows in `docs/integrations.tsv` are recorded judgements, not automatic checks.

## Frontier mechanism
Necessary-question pruning, adapted from Farsight (arXiv 2612.38503v1, 2026-12-23; its code repository was not verified). Held-out synthetic: 8516 → 5579 questions (−34.5%), 0 verdict mismatches. That baseline is weak; straightforward local pruning gives the same result, so no advantage or novelty is claimed. Other slots also started from Farsight.

## Integrations
- Used, not counted: Cloudflare `lol_html` 2.9.0 (`92b690d4`, cooldown), `cssparser` 0.35.0, SWC parser 48.1.1, rust-url, zip.
- Ruvnet: none.

## Limits
Checks that files load, not that the product works. URLs built at run time are not seen. Module graphs (code splitting, dynamic `import()`), inline modules with imports, `import.meta`, top-level `await` and workers are not repaired and still need a local server. Caption tracks do not load from a folder and are not flagged. A converted script sees a non-null `document.currentScript`. Static faults only; no click interactions.

## Language inventory (lines)
Rust source 3444 (includes inline tests) + 475 integration tests · TypeScript app 440 (includes unit tests) · plus CSS, browser tests, tool scripts, generated WASM glue and a synthetic sample. Application rules are in Rust; TypeScript renders them.

## Screenshots and trace (in the repository)
| File | SHA-256 |
|---|---|
| docs/assets/desktop.png | `b45133415b486e13d59fcacb32e6dd16d67afa1e6fd5f25ba15fc8941e0f75c5` |
| docs/assets/desktop-repaired.png | `80a0c1697086d0204977c66dfc55ae289ea0c02fb623452d05d9339424b5cd61` |
| docs/assets/mobile.png | `e9d87cc17bc2528fde69c9df1da72bcabe1cb98a704456df974c6aaf9cf97f3a` |
| docs/evidence/primary-journey-trace.zip | `f97fdb5a253017ae77c106086e7752d05705382cb6457394f54a8933a5e3d2e0` |

The trace has call stacks and the WASM binary removed to keep local paths out.

MIT © 2026 Nicholas Ruest

# Demo Splint — final receipt, 2026-12-29 (slot 2)

**Outcome: INCOMPLETE.** Working application in a public repository. The release gate fails, so nothing is deployed, there is no public demo, no success-ledger row and no Core Memory outcome.

## Why it was relevant, who uses it, what it solves
A solutions engineer whose offline demo breaks on another laptop can replay its path, see which step fails and why, choose the repair, and export a ZIP that opens from a folder. Demand is inferred from this slot's direction and common packaging faults. No user research was done and no existing tool was compared head to head.

## Ruvnet correction (evening, third session)
The earlier build used **no** ruvnet project. The repair workflow now has three, each doing a different job in normal use. All are MIT and outside the last-10-success cooldown.

| Project | Pin | Job in the workflow |
|---|---|---|
| `site-harness` | `80a4bef8c9a5e5ee84d488714194c85042cebe78` (vendored subset) | Reads a recording (HAR) the user supplies: groups endpoints, notes which were signed in, compares response shapes, so a data request the folder copy cannot make can be answered from what was really recorded. |
| `metaharness` | `206c837c1470a5b3d46a430e4a99e6bb0a5510c3` (vendored `redact.ts`) | Judges secret-looking values in the files being exported. Export is blocked until each is masked or kept, and refused if masking would break the replay. |
| `RuCelium` | `rucelium-notary` 0.1.0 from crates.io (`813da13eb9a46b6acf78fe7ecc8c220ecf83b386`) | Seals each exported file with a Merkle proof, so a later copy can be checked and changed, missing or added files named. |

Eight or more projects were screened; reasons for each choice and rejection are in `docs/ruvnet-screening.md`, and the design in ADRs 30 to 33.

Limits of the claim: `site-harness` is the thinnest of the three. It supplies grouping, sign-in observation and shapes, while URL matching is this project's Rust. The two TypeScript integrations are pinned source subsets, not installed packages. The seal is not a signature. A separate reviewer examined this work in two rounds; the second round's faults are fixed and covered by tests, but those fixes were not reviewed again.

## Earlier verification pass (second session)
Fixed a false "Loads offline" for stylesheets, scripts and images with `crossorigin` or `integrity`; made default bundler builds convertible to a classic script (ADR 28, 29); and made the release gate read integration counts from `docs/integrations.tsv` instead of hardcoding them. `lol_html` shipped on 2026-12-10, inside the 30-success cooldown, so the eligible enterprise count is **0**.

## Verified source
- Repository: https://github.com/nicholas-ruest/demo-splint (public, default branch `main`)
- Source commit validated in hosted CI: `51f2181192754a0dbd48c612901a3324be4a5f68`. Later commits add only this receipt and status.
- Run: https://github.com/nicholas-ruest/demo-splint/actions/runs/52677767320
  - validate: **success** · release-gate: **failure** · deploy: **skipped**
- Pages URL: HTTP 404. GitHub deployments: 0. So there is no deployed journey to verify.

## Reproduce
```sh
./scripts/validate.sh                      # all engineering gates, then the release gate (exit 1)
./scripts/validate.sh --engineering-only   # what the CI validate job runs
```
The full command was run locally this time (including a fresh `npm ci`): every engineering step passed and it exited 1 at the release gate. Rust build output was reused from a shared target directory.

## Evidence
- 67 Rust tests, 11 frontend unit tests, 42 browser tests (desktop and mobile), RustSec and npm audit clean.
- Browser tests cover a recording-backed export, a rejected recording, a secret blocking export until masked, and a changed or incomplete copy.
- Removing the evidence (editing the vendored `redact.ts`) drops the gate's ruvnet count to 2/3; restoring it returns 3/3.
- Screenshots and trace come from a local production build, not a deployment.

## Release gate (fails)
| Requirement | Have / need |
|---|---|
| Rust crates | 24 / 20 |
| ADRs | 33 / 25 |
| Full bounded contexts | 9 / 10 |
| Ruvnet integrations | 3 / 3 |
| Enterprise integrations (eligible) | 0 / 3 |
| Frontier ahead of strong baseline | 0 / 1 |

Also not met, and not in the script: three scored concepts and the 15-enterprise discovery comparison; full-length revisions in the README table; domain events and ports outside the decision ledger; several crates have one test or none of their own.

## What was not attempted
No new frontier method was searched for or preregistered, and no enterprise integration was added. Adding thin wrappers to raise a count is ruled out by the contract. The eligibility rows in `docs/integrations.tsv` are recorded judgements, not automatic checks.

## Frontier mechanism
Necessary-question pruning, adapted from Farsight (arXiv 2612.38503v1, 2026-12-23; its code repository was not verified). Held-out synthetic: 8516 → 5579 questions (−34.5%), 0 verdict mismatches. That baseline is weak; straightforward local pruning gives the same result, so no advantage or novelty is claimed. Other slots also started from Farsight.

## Integrations
- Counted (ruvnet, 3): `site-harness`, `metaharness`, `RuCelium`. The other same-day slot 3 build also considered `RuCelium` and `metaharness` but did not qualify, so neither has a new cooldown claim.
- Used, not counted: Cloudflare `lol_html` 2.9.0 (`92b690d4`, cooldown), `cssparser` 0.35.0, SWC parser 48.1.1, rust-url, zip.

## Limits
Checks that files load, not that the product works. URLs built at run time are not seen. Module graphs (code splitting, dynamic `import()`), inline modules with imports, `import.meta`, top-level `await` and workers are not repaired and still need a local server. Caption tracks do not load from a folder and are not flagged. A converted script sees a non-null `document.currentScript`. Static faults only; no click interactions.

Recorded answers cover successful GET JSON requests of up to 1 MB each. Secret detection misses short values, and UTF-16 files are listed as not checked rather than decoded. Large integers are rounded in an answer that has anything redacted. The copy check ignores `__MACOSX` and `.DS_Store`.

## Language inventory (lines)
Rust, including tests, about 5,450 · first-party TypeScript (app, unit and browser tests) about 1,940 · plus vendored TypeScript, CSS, tool scripts, generated WASM glue and synthetic samples.

## Screenshots and trace (in the repository)
| File | SHA-256 |
|---|---|
| docs/assets/desktop-recording.png | `26eec1594a771f6bf08f12c4228731b42786d9395501bdbeec4bb2660c259cea` |
| docs/assets/desktop.png | `b45133415b486e13d59fcacb32e6dd16d67afa1e6fd5f25ba15fc8941e0f75c5` |
| docs/assets/desktop-repaired.png | `80a0c1697086d0204977c66dfc55ae289ea0c02fb623452d05d9339424b5cd61` |
| docs/assets/mobile.png | `e9d87cc17bc2528fde69c9df1da72bcabe1cb98a704456df974c6aaf9cf97f3a` |
| docs/evidence/primary-journey-trace.zip | `f97fdb5a253017ae77c106086e7752d05705382cb6457394f54a8933a5e3d2e0` |

The other screenshots and the trace were recorded before the recording, secret and copy-check panels were added. The trace has call stacks and the WASM binary removed to keep local paths out.

MIT © 2026 Nicholas Ruest

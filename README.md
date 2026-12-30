# 🩹 Demo Splint

**Your offline customer demo broke on someone else's laptop. Replay it, fix what stops each step loading, and take away a repaired ZIP you can check on that laptop.**

Runs entirely in your browser · MIT

> **Not released. There is no public demo.** The engineering checks run, but the release gate fails on the [unmet requirements](#not-met) (enterprise integrations, bounded contexts, frontier result), and deployment is blocked until it passes. Run it from source below.

![A step that will not load yet, with the repair question beside the preview](docs/assets/desktop.png)

![The repaired berth board, with the ships drawn from data built into the script](docs/assets/desktop-repaired.png)

<img src="docs/assets/mobile.png" alt="The same step on a phone" width="300">

A browser trace of the repair journey (recorded before the recording, secret and copy-check panels were added) is in [docs/evidence](docs/evidence/primary-journey-trace.zip) (open it with `npx playwright show-trace`).

## Who it is for
A solutions engineer or consultant who has a static demo (HTML, CSS, JavaScript, assets) and has to show it offline tomorrow. The export is meant to be opened straight from a folder. Typical faults: a stylesheet whose name differs in capitals, Windows backslashes, `/root` paths, a script from a CDN, data fetched from a server that only runs on the author's machine, any `fetch` of a local file (browsers block it from a folder, so the data is built into the script), or a default bundler build whose `type="module"` and `crossorigin` tags leave the page blank.

## Three things beyond loading
![Recovering server data from a recording](docs/assets/desktop-recording.png)

- **The data was on your server.** Save the network log of the demo working on your machine (HAR) and add it. A recorded answer is offered as a repair, with secrets blanked and a warning if the request was signed in.
- **Do not hand over a token.** Values that look like secrets stop the export until you mask them (each can be kept) or say ship. Masking that would break a step is refused.
- **Check the other laptop.** The receipt seals every file. Give *Check a copy* the ZIP and receipt and it names what changed. It is not a signature: compare the seal code with your own.

## What you do
1. Open the ZIP (the fictional *Harbourline* sample is loaded on first visit).
2. Step through the path. A failing step says why.
3. Answer the questions. Unambiguous faults are already fixed; questions that cannot change any step are skipped.
4. Replay, decide about anything that looks secret, then export the repaired ZIP and its receipt.

Add a `demo-journey.json` to fix the order of steps; otherwise links are followed from `index.html`:
```json
{"steps":[{"title":"Arrive","page":"index.html"},{"title":"Assign a berth","page":"pages/berths.html"}]}
```

## Official Ruvnet integrations
Three, each doing a different job on the user's path ([record](docs/integrations.tsv), [screening](docs/ruvnet-screening.md)).

| Project | Maintainer · licence | Release · revision | Runtime role · where | Tested: success / rejection | Lost without it |
|---|---|---|---|---|---|
| [site-harness](https://github.com/ruvnet/site-harness) | rUv · MIT | 0.2.1 · `80a4bef8c9a5e5ee84d488714194c85042cebe78`, [vendored subset](web/vendor/site-harness/UPSTREAM.json) | `inventoryCapture` groups the endpoints in a recording of the working demo and notices signed-in requests; `inferSchema` compares a recorded answer with the ZIP's copy (URL matching is this app's own Rust) · [`web/src/ruvnet.ts`](web/src/ruvnet.ts), rules in [`splint-recording`](crates/splint-recording/src/lib.rs) | ids templated, cookies not echoed / unmodelled requests and unlisted answers give nothing | Server data missing from the ZIP cannot be recovered |
| [metaharness](https://github.com/ruvnet/metaharness) | rUv · MIT | 0.4.28 · `206c837c1470a5b3d46a430e4a99e6bb0a5510c3`, [vendored file](web/vendor/metaharness/UPSTREAM.json) | `redactSecretsDeep` blanks secrets in recorded answers; `looksLikeSecretValue` judges the copy before export · [`web/src/ruvnet.ts`](web/src/ruvnet.ts), rules in [`splint-secrets`](crates/splint-secrets/src/lib.rs) | provider token and secret-named keys caught / ordinary ids pass; export refused until judged and decided | Nothing can be exported (fails closed), and nothing would stop a token reaching a customer |
| [RuCelium](https://github.com/ruvnet/RuCelium) `rucelium-notary` | rUv and RuField Contributors · MIT | crates.io 0.1.0 · `813da13eb9a46b6acf78fe7ecc8c220ecf83b386`, locked checksum | Merkle root and per-file inclusion proofs seal the export; a copy is checked file by file · [`splint-seal`](crates/splint-seal/src/lib.rs) | identical and re-zipped copies match / changed, missing, added files and trimmed receipts are caught | No way to tell whether the copy on the other laptop is the one rehearsed |

site-harness and metaharness are copied source (their digests are checked), not installed packages: the published packages bring browser automation and an MCP server this app has no use for.

## Enterprise integrations
**None of these currently counts toward the run contract** ([record](docs/integrations.tsv)).

| Project | Maintainer · licence | Release · revision | Runtime role · where | Tested | Lost without it | Counts? |
|---|---|---|---|---|---|---|
| [lol_html](https://github.com/cloudflare/lol-html) | Cloudflare · BSD-3-Clause | 2.9.0 · `92b690d4` | HTML scan and rewrite · `crates/splint-html` | alternatives, removal; parse errors surface as scan issues | No HTML repair or preview | No: shipped 2026-12-10, inside the 30-success cooldown |
| [cssparser](https://github.com/servo/rust-cssparser) | Servo project (began at Mozilla) · MPL-2.0 | 0.35.0 · `3dd4f636` | CSS references · `crates/splint-css` | ignores comments and strings | No CSS repair | No: foundation project |
| [SWC parser](https://github.com/swc-project/swc) | SWC project · Apache-2.0 | 48.1.1 · `a46137c6` | JavaScript references · `crates/splint-js` | accepts calls, reports parse errors | No script repair | No: independent project |

Supporting: [graphql](https://github.com/graphql/graphql-js) 16.11.0 (imported by the site-harness inventory), [rust-url](https://github.com/servo/rust-url) 2.5.9, [zip2](https://github.com/zip-rs/zip2) 2.6.1, RustCrypto sha2 0.10.9, wasm-bindgen, Vite, Playwright. Third-party licences are unchanged; `cssparser` stays MPL-2.0.

## How it works
![Path faults](docs/assets/resolution.svg)
![Questions that cannot change the answer are skipped](docs/assets/necessary-question.svg)
![Sealed preview](docs/assets/sealed-preview.svg)
![Replay](docs/assets/replay.svg)

```mermaid
flowchart LR
  ZIP --> intake --> graph
  html & css & js & path --> graph --> diagnose --> candidates --> decisions --> patch
  journey --> verify
  patch --> verify --> demand --> questions[Questions shown]
  patch --> preview
  HAR --> site-harness --> recording --> redact[metaharness redact] --> candidates
  patch --> secrets --> judge[metaharness judge] --> secrets
  secrets --> seal[rucelium-notary seal] --> export & receipt
  decisions --> session
  app --- wasm --- UI[TypeScript view]
```
All rules are Rust (24 crates, [inventory and graph](docs/architecture.md)). TypeScript renders the serialized view and sends commands. Decisions are recorded in [33 ADRs](docs/adr); boundaries in [docs/contexts.md](docs/contexts.md).

## The method, and what was measured
A repair question is asked only if two answers to it could change whether some step loads. This adapts the *necessary cell* definition from [Farsight](https://arxiv.org/abs/2612.38503) (v1, 2026-12-23) to an AND-of-OR formula over page resources. It is **not** an implementation of Farsight's database engine, and pruning an AND-OR formula is not new in itself.

| Held-out (2000 synthetic cases, seed `0x20261229`) | Questions |
|---|---|
| Baseline: ask every unresolved reference on any step | 8516 |
| Candidate: ask only necessary ones | 5579 (−34.5%) |
| Step verdicts that differ from answering everything | 0 |

Threshold, fixed before the held-out run: no differing verdicts and at least 25% fewer ([preregistration](docs/preregistration.md)). **The baseline is weak.** It asks even about steps already broken or already satisfied; the candidate is what straightforward local pruning of an AND-of-OR formula gives, so no advantage over that is claimed. The cases come from the same generator as development, and nothing here measures user time or how often real bundles contain alternatives.

## Run and verify
Needs Rust with `wasm32-unknown-unknown`, `wasm-pack`, `cargo-audit`, Node 22.
```sh
cd web && npm ci && npm run wasm && npm run dev   # try it
cd ..
./scripts/validate.sh                             # everything, ending in the release gate (fails today)
./scripts/validate.sh --engineering-only          # without the release gate
```

## Privacy and security
Nothing is uploaded. A recording is read in memory and dropped; only an answer you choose is built in, after redaction. Only your repair choices are kept, in this browser's local storage. ZIPs are limited to 8 MB, 800 files and 24 MB unpacked. Previews run without same-origin access under a `default-src 'none'` policy, and the app's own `frame-src 'none'` stops a previewed page navigating out; both are tested with a local listener. The exported ZIP runs your demo's scripts unrestricted, as before. The receipt is not signed. Secret detection favours precision and misses short or unprefixed secrets; binary files are not read (the receipt lists them).

## Limits
Checks that files load, not that the product behaves. Not seen: URLs built at run time, `new URL()`, `import.meta`, other attributes that scripts read, click interactions, server APIs. A module script that imports and exports nothing (the usual single-chunk build) is converted to a classic script. Module graphs (code splitting, dynamic `import()`), inline modules that import, `import.meta`, top-level `await` and workers are not repaired; demos that rely on them need a local server. A module file that a classic tag also loads, or that one page includes twice, is left for you to decide. Caption tracks (`<track>`) do not load from a folder and are not flagged. A script that does not parse is reported as unchecked. A removed dependency may remove a feature.

## Not met
- Enterprise integrations: 0 of 3 eligible. `lol_html` is used but is inside the exact-project cooldown.
- Independent review found false "works" verdicts, a navigation escape, wrong-text rewrites and hostile-input hangs. Those were fixed; it also judged that a green verdict is only a preflight, which is the honest reading.
- Full domain-driven bounded contexts: 9 of 10 by the definition in [contexts.md](docs/contexts.md), which does not require the domain events the contract asks for.
- The frontier method does not beat the strongest baseline (straightforward local pruning).
- A recording restores GET JSON answers whose path and query match exactly; other server behaviour still needs a server.
- No head-to-head with existing tools; no novelty claim.
- Core Memory was consulted as unscreened background only; no outcome was recorded to it.

MIT © 2026 Nicholas Ruest

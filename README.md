# 🩹 Demo Splint

**Your offline customer demo broke on someone else's laptop. Replay it, fix what stops each step loading, and take away a repaired ZIP.**

Runs entirely in your browser · MIT

> **Not released. There is no public demo.** The engineering checks run, but the release gate fails on the [unmet requirements](#not-met), and deployment is blocked until it passes. Run it from source below.

![A step that will not load yet, with the repair question beside the preview](docs/assets/desktop.png)

![The repaired berth board, with the ships drawn from data built into the script](docs/assets/desktop-repaired.png)

<img src="docs/assets/mobile.png" alt="The same step on a phone" width="300">

A browser trace of the whole journey is in [docs/evidence](docs/evidence/primary-journey-trace.zip) (open it with `npx playwright show-trace`).

## Who it is for
A solutions engineer or consultant who has a static demo (HTML, CSS, JavaScript, assets) and has to show it offline tomorrow. The export is meant to be opened straight from a folder. Typical faults: a stylesheet whose name differs in capitals, Windows backslashes, `/root` paths, a script from a CDN, data fetched from a server that only runs on the author's machine, any `fetch` of a local file (browsers block it from a folder, so the data is built into the script), or a default bundler build whose `type="module"` and `crossorigin` tags leave the page blank.

## What you do
1. Open the ZIP (the fictional *Harbourline* sample is loaded on first visit).
2. Step through the path. A failing step says why.
3. Answer the questions. Unambiguous faults are already fixed; questions that cannot change any step are skipped.
4. Replay, then export the repaired ZIP and a receipt.

Add a `demo-journey.json` to fix the order of steps; otherwise links are followed from `index.html`:
```json
{"steps":[{"title":"Arrive","page":"index.html"},{"title":"Assign a berth","page":"pages/berths.html"}]}
```

## Enterprise integrations
**None of these currently counts toward the run contract** ([record](docs/integrations.tsv)).

| Project | Maintainer · licence | Release · revision | Runtime role · where | Tested | Lost without it | Counts? |
|---|---|---|---|---|---|---|
| [lol_html](https://github.com/cloudflare/lol-html) | Cloudflare · BSD-3-Clause | 2.9.0 · `92b690d4` | HTML scan and rewrite · `crates/splint-html` | alternatives, removal; parse errors surface as scan issues | No HTML repair or preview | No: shipped 2026-12-10, inside the 30-success cooldown |
| [cssparser](https://github.com/servo/rust-cssparser) | Servo project (began at Mozilla) · MPL-2.0 | 0.35.0 · `3dd4f636` | CSS references · `crates/splint-css` | ignores comments and strings | No CSS repair | No: foundation project |
| [SWC parser](https://github.com/swc-project/swc) | SWC project · Apache-2.0 | 48.1.1 · `a46137c6` | JavaScript references · `crates/splint-js` | accepts calls, reports parse errors | No script repair | No: independent project |

Supporting: [rust-url](https://github.com/servo/rust-url) 2.5.9, [zip2](https://github.com/zip-rs/zip2) 2.6.1, RustCrypto sha2 0.10.9, wasm-bindgen, Vite, Playwright. Third-party licences are unchanged; `cssparser` stays MPL-2.0.

## Official Ruvnet integrations
| Project | Role |
|---|---|
| none | No ruvnet library had a natural runtime role in this product, so none is listed. |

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
  patch --> export & receipt
  decisions --> session
  app --- wasm --- UI[TypeScript view]
```
All rules are Rust (21 crates, [inventory and graph](docs/architecture.md)). TypeScript renders the serialized view and sends commands. Decisions are recorded in [29 ADRs](docs/adr); boundaries in [docs/contexts.md](docs/contexts.md).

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
Nothing is uploaded. Only your repair choices are kept, in this browser's local storage. ZIPs are limited to 8 MB, 800 files and 24 MB unpacked. Previews run without same-origin access under a `default-src 'none'` policy, and the app's own `frame-src 'none'` stops a previewed page navigating out; both are tested with a local listener. The exported ZIP runs your demo's scripts unrestricted, as before. The receipt is not signed.

## Limits
Checks that files load, not that the product behaves. Not seen: URLs built at run time, `new URL()`, `import.meta`, other attributes that scripts read, click interactions, server APIs. A module script that imports and exports nothing (the usual single-chunk build) is converted to a classic script. Module graphs (code splitting, dynamic `import()`), inline modules that import, `import.meta`, top-level `await` and workers are not repaired; demos that rely on them need a local server. A module file that a classic tag also loads, or that one page includes twice, is left for you to decide. Caption tracks (`<track>`) do not load from a folder and are not flagged. A script that does not parse is reported as unchecked. A removed dependency may remove a feature.

## Not met
- Ruvnet integrations: 0 of 3.
- Enterprise integrations: 0 of 3 eligible. `lol_html` is used but is inside the exact-project cooldown.
- Independent review found false "works" verdicts, a navigation escape, wrong-text rewrites and hostile-input hangs. Those were fixed; it also judged that a green verdict is only a preflight, which is the honest reading.
- Full domain-driven bounded contexts: 6 of 10.
- The frontier method does not beat the strongest baseline (straightforward local pruning).
- No ruvnet project was found with a natural runtime role; none was forced in.
- No head-to-head with existing tools; no novelty claim.
- Core Memory was consulted as unscreened background only; no outcome was recorded to it.

MIT © 2026 Nicholas Ruest

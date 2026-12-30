# Crate inventory

Generated from `cargo metadata`. Responsibility is each crate's own manifest description.

| Crate | Responsibility | Depends on | Tests |
|---|---|---|---|
| splint-app | Repair workflow use cases | -candidates, -decisions, -demand, -diagnose, -export, -graph, -intake, -journey, -patch, -preview, -receipt, -session, -types, -verify | 19 |
| splint-bench | Held-out demand benchmark | -demand | 1 |
| splint-candidates | Repair candidate generation | -diagnose, -graph, -js, -path, -types | 2 |
| splint-css | CSS reference scan and rewrite | -types | 2 |
| splint-decisions | Decision ledger | -candidates | 1 |
| splint-demand | Demand-driven necessary-decision probe | none | 2 |
| splint-diagnose | Offline defect classification | -graph, -path, -types | 1 |
| splint-export | Deterministic repaired ZIP | -types | 1 |
| splint-graph | Resource graph | -css, -html, -js, -path, -types | 1 |
| splint-html | HTML reference scan and rewrite | -types | 3 |
| splint-intake | Bounded ZIP intake | -types | 2 |
| splint-journey | Guided journey model | -graph, -path, -types | 1 |
| splint-js | JavaScript reference scan and rewrite | -types | 3 |
| splint-patch | Apply accepted repairs | -candidates, -css, -decisions, -graph, -html, -js, -path, -types | 5 |
| splint-path | Offline URL resolution | -types | 2 |
| splint-preview | Sealed offline page preview | -css, -diagnose, -graph, -html, -js, -path, -types | 1 |
| splint-receipt | Repair receipt | -types, -verify | 1 |
| splint-session | Versioned save and restore | -decisions, -journey | 1 |
| splint-types | Bundle, path and reference vocabulary | none | 2 |
| splint-verify | Replay verdicts | -demand, -diagnose, -graph, -journey, -path, -types | 1 |
| splint-wasm | Browser facade | -app | 1 |

## Dependency graph

```mermaid
flowchart LR
  -app --> -candidates
  -app --> -decisions
  -app --> -demand
  -app --> -diagnose
  -app --> -export
  -app --> -graph
  -app --> -intake
  -app --> -journey
  -app --> -patch
  -app --> -preview
  -app --> -receipt
  -app --> -session
  -app --> -types
  -app --> -verify
  -bench --> -demand
  -candidates --> -diagnose
  -candidates --> -graph
  -candidates --> -js
  -candidates --> -path
  -candidates --> -types
  -css --> -types
  -decisions --> -candidates
  -diagnose --> -graph
  -diagnose --> -path
  -diagnose --> -types
  -export --> -types
  -graph --> -css
  -graph --> -html
  -graph --> -js
  -graph --> -path
  -graph --> -types
  -html --> -types
  -intake --> -types
  -journey --> -graph
  -journey --> -path
  -journey --> -types
  -js --> -types
  -patch --> -candidates
  -patch --> -css
  -patch --> -decisions
  -patch --> -graph
  -patch --> -html
  -patch --> -js
  -patch --> -path
  -patch --> -types
  -path --> -types
  -preview --> -css
  -preview --> -diagnose
  -preview --> -graph
  -preview --> -html
  -preview --> -js
  -preview --> -path
  -preview --> -types
  -receipt --> -types
  -receipt --> -verify
  -session --> -decisions
  -session --> -journey
  -verify --> -demand
  -verify --> -diagnose
  -verify --> -graph
  -verify --> -journey
  -verify --> -path
  -verify --> -types
  -wasm --> -app
```

Crates with no tests of their own are exercised only through `splint-app`; that is a shortfall against the contract's per-crate test requirement.

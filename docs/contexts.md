# Bounded contexts

"full" means the context has its own language, a consistency boundary, an invariant and a test.
"module" means it is a pipeline stage without an aggregate. The run contract asks for 10 full
contexts with domain events and ports; this design has fewer and does not pretend otherwise.

| Level | Context | Crates | Consistency boundary | Invariant |
|---|---|---|---|---|
| full | Intake | splint-intake | Bundle | Only safe relative names within size limits |
| full | Reference analysis | path, html, css, js, graph | Graph | Every edge is resolved as a browser would from its base |
| full | Journey | splint-journey | Journey | 1 to 30 safe page paths |
| full | Repair decisions | candidates, decisions | Ledger (events: Decided, Undone) | Only offered repairs are recorded |
| full | Replay | diagnose, demand, verify | Requirement per step | No open step when no necessary decision remains |
| full | Session | splint-session | Saved | Restores only onto identical bytes |
| full | Recording recovery | splint-recording | Recording | Only successful JSON answers that the endpoint inventory lists are offered; the recording is not kept |
| full | Secret review | splint-secrets | Review | No export until every candidate is judged and every hit decided |
| full | Seal | splint-seal | Seal | Every listed file has one position; a trimmed list is refused |
| module | Patch | splint-patch | none | Source is never mutated |
| module | Preview | splint-preview | none | No network access |
| module | Delivery | export, receipt | none | Same input gives same bytes |

## External systems and their anti-corruption boundaries
| External | Kind | Boundary | What crosses it |
|---|---|---|---|
| ruvnet/site-harness | vendored TypeScript | `splint-recording` converts HAR to its capture format; `web/src/ruvnet.ts` carries it | capture in, endpoint inventory out |
| ruvnet/metaharness | vendored TypeScript | `splint-secrets` cuts candidates; `web/src/ruvnet.ts` carries them | strings in, verdicts and redacted JSON out |
| ruvnet/RuCelium `rucelium-notary` | Rust crate | `splint-seal` | path and bytes leaf in, root and proofs out |

The rows marked full meet the definition above. None of them publishes domain events apart from the
decision ledger, so they do not meet the run contract's fuller definition.

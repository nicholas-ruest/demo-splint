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
| module | Patch | splint-patch | none | Source is never mutated |
| module | Preview | splint-preview | none | No network access |
| module | Delivery | export, receipt | none | Same input gives same bytes |

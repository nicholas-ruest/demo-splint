# Preregistration (written 2026-12-29T20:58:23-0500, before the held-out seed was first run)
Baseline: ask every open repair decision referenced by any journey step.
Candidate: ask only decisions returned by splint-demand, one at a time, lowest id first.
Development seed 7 (200 cases). Held-out seed 0x20261229 (2000 cases), same generator.
Pass: zero step-verdict mismatches against fully answering everything, and >= 25% fewer questions.
Limit: cases are synthetic; this measures question pruning, not user time or real-bundle prevalence.

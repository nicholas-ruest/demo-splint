# 33. Choose ruvnet libraries by role and rotation

Status: accepted (2026-12-29)

## Context
Earlier revisions listed no ruvnet integration because the first product design was treated as
fixed. The job (hand over a demo that works) has three further steps that existing libraries cover.

## Alternatives
Keep the design and report 0 of 3; add wrappers around libraries with no user-visible role.

## Decision
Extend the job: recover server data, keep secrets out, prove the copy. Accept a project only with a
licence file, outside the 10-success cooldown, and with a runtime call on the user's path. The
screening record is docs/ruvnet-screening.md.

## Consequences
Two libraries are TypeScript, so two small adapters live in the view; every rule stays in Rust.
Vendored subsets must be updated by hand and their digests are checked by the release gate.

## Evidence
docs/integrations.tsv, scripts/publication-gate.sh, web/src/ruvnet.test.ts

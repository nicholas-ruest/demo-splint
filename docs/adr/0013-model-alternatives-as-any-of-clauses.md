# 13. Model alternatives as any-of clauses

Status: accepted (2026-12-29)

## Context
A missing webm is harmless when an mp4 plays.

## Alternatives
Require every reference.

## Decision
A step is an AND of clauses; a media or font group is an OR.

## Consequences
Codec support is not checked.

## Evidence
splint-verify::tests::alternative_source_keeps_step_working

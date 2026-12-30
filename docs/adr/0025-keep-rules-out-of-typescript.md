# 25. Keep rules out of TypeScript

Status: accepted (2026-12-29)

## Context
Two implementations of a rule drift.

## Alternatives
Compute status in the UI.

## Decision
TypeScript renders the serialized view and sends commands.

## Consequences
View types are declared by hand and checked by browser tests, not generated.

## Evidence
web/src/types.ts; e2e

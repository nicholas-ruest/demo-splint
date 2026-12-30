# 23. Bind a receipt to input and output

Status: accepted (2026-12-29)

## Context
Handover needs to know what was changed and not checked.

## Alternatives
Report only success.

## Decision
JSON receipt with both digests, step results, removed dependencies and limits. Unsigned.

## Consequences
It is a record, not proof of authorship.

## Evidence
sample end-to-end test

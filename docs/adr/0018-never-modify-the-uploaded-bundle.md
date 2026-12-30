# 18. Never modify the uploaded bundle

Status: accepted (2026-12-29)

## Context
Users must be able to compare and undo.

## Alternatives
Patch in place.

## Decision
Derive the repaired copy from source plus choices on each read.

## Consequences
Work repeats per view; acceptable at the size limits.

## Evidence
splint-patch; As received toggle

# 14. Auto-apply only unambiguous repairs

Status: accepted (2026-12-29)

## Context
A wrong silent substitution is worse than a question.

## Alternatives
Apply the best-scored guess.

## Decision
Automatic only for a unique case, slash or root fix, and for removing connection hints.

## Consequences
Similar-name matches always ask.

## Evidence
splint-candidates tests

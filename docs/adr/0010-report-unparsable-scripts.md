# 10. Report unparsable scripts

Status: accepted (2026-12-29)

## Context
Silence would read as success.

## Alternatives
Ignore parse errors.

## Decision
Record a scan issue shown to the user.

## Consequences
Inline non-JavaScript blocks are skipped without a report.

## Evidence
splint-graph; issues in View

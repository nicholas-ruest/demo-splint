# 17. Keep decisions as an event log

Status: accepted (2026-12-29)

## Context
Undo and restore need history, not a mutable map.

## Alternatives
Mutable map with snapshots.

## Decision
Record Decided and Undone events and derive choices.

## Consequences
Only offered options can be recorded.

## Evidence
splint-app::sample::tests

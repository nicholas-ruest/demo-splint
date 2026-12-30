# 24. Restore only onto the same bytes

Status: accepted (2026-12-29)

## Context
Choices applied to a different build would be wrong.

## Alternatives
Match by filename.

## Decision
Version the session, require the source digest, and revalidate every event.

## Consequences
The ZIP must be reopened after a reload; only choices are stored.

## Evidence
splint-session tests

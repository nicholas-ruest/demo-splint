# 22. Export a deterministic archive

Status: accepted (2026-12-29)

## Context
Two exports of the same choices should be comparable.

## Alternatives
Keep original timestamps.

## Decision
Sorted entries, fixed timestamp, deflate.

## Consequences
Original file times and modes are lost.

## Evidence
splint-export::tests::is_byte_stable

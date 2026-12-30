# 4. Make bundle paths a validated type

Status: accepted (2026-12-29)

## Context
Raw strings let traversal leak into later stages.

## Alternatives
Validate at each use.

## Decision
BundlePath can only be built from normalized relative segments.

## Consequences
Some legal filenames containing ':' are refused.

## Evidence
splint-types::tests::rejects_traversal_and_absolute

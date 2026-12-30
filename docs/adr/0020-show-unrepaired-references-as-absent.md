# 20. Show unrepaired references as absent

Status: accepted (2026-12-29)

## Context
The As received view must look broken where it is broken.

## Alternatives
Inline whatever resolves in the resolver.

## Decision
Inline only defect-free references; point others at an empty data URL.

## Consequences
No network attempt is made from the preview.

## Evidence
preview_shows_the_fault_then_the_repair

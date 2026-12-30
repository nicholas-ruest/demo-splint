# 15. Ask only necessary decisions

Status: accepted (2026-12-29)

## Context
Many unresolved references cannot change any step.

## Alternatives
Ask about every finding; rank by frequency.

## Decision
Probe necessity over the AND-of-OR formula, after the definition in Farsight (arXiv 2612.38503).

## Consequences
34.5% fewer questions on synthetic held-out cases, against a simple baseline. Skipped references stay broken.

## Evidence
splint-demand tests; splint-bench

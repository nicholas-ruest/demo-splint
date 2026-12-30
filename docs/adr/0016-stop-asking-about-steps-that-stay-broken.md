# 16. Stop asking about steps that stay broken

Status: accepted (2026-12-29)

## Context
Further answers cannot make an already broken step load.

## Alternatives
Keep asking so users can repair fully.

## Decision
Skip them and say the step is broken.

## Consequences
A user cannot repair the rest of that step from the UI.

## Evidence
splint-demand::tests::prunes_satisfied_alternatives_and_dead_steps

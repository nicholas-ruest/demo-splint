# 21. Keep failing thumbnails inert

Status: accepted (2026-12-29)

## Context
Broken pages throw errors and a filmstrip multiplies them.

## Alternatives
Run scripts in every thumbnail.

## Decision
Only steps that load run scripts in thumbnails.

## Consequences
Failing thumbnails are static.

## Evidence
web flow run with zero console errors

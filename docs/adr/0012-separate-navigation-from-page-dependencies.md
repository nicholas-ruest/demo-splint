# 12. Separate navigation from page dependencies

Status: accepted (2026-12-29)

## Context
An outbound link does not stop a page rendering.

## Alternatives
Treat every reference as required.

## Decision
Links and connection hints never fail a step.

## Consequences
A broken link between pages is found only if that page is a step.

## Evidence
splint-diagnose::tests::classifies_each_defect

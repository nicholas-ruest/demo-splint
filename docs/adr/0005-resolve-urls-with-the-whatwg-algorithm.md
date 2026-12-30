# 5. Resolve URLs with the WHATWG algorithm

Status: accepted (2026-12-29)

## Context
Browser resolution of '..', '//' and percent encoding is subtle.

## Alternatives
Hand-written path joining.

## Decision
Use the url crate against a placeholder origin and classify the result.

## Consequences
Behaviour matches HTTP serving; file:// differences are reported as rooted paths.

## Evidence
splint-path tests

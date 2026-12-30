# 9. Parse JavaScript to an AST

Status: accepted (2026-12-29)

## Context
String literals that look like paths are usually not loads.

## Alternatives
Regular expressions; executing the page.

## Decision
Use SWC and collect only import, fetch, XHR open and Worker literals.

## Consequences
Run-time-built URLs are invisible and stated as not checked. WASM grows.

## Evidence
splint-js::tests::finds_only_calls

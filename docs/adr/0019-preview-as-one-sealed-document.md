# 19. Preview as one sealed document

Status: accepted (2026-12-29)

## Context
Untrusted demo scripts must not reach the app or the network.

## Alternatives
Service worker origin; same-origin iframe.

## Decision
Inline resources as data URLs in a srcdoc iframe without allow-same-origin and with a restrictive CSP.

## Consequences
ES module imports between files and storage APIs do not work in the preview.

## Evidence
splint-preview::tests; e2e

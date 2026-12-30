# 8. Tokenize CSS instead of matching text

Status: accepted (2026-12-29)

## Context
url() inside comments and strings must not be rewritten.

## Alternatives
Regular expressions.

## Decision
Use Mozilla/Servo cssparser and replace token spans.

## Consequences
@font-face sources are grouped as alternatives.

## Evidence
splint-css::tests::finds_only_real_urls

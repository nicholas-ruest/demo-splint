# 7. Scan HTML with a streaming rewriter

Status: accepted (2026-12-29)

## Context
Rewriting must leave untouched markup byte-identical.

## Alternatives
DOM parse and reserialize; regular expressions.

## Decision
Use Cloudflare lol_html.

## Consequences
srcset and CSS in style attributes are not scanned.

## Evidence
splint-html tests

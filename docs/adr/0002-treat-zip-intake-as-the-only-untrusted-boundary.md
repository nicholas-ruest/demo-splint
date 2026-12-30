# 2. Treat ZIP intake as the only untrusted boundary

Status: accepted (2026-12-29)

## Context
Archives can carry traversal names, links and decompression bombs.

## Alternatives
Trust the archive library defaults.

## Decision
Validate names, reject links, and bound the bytes actually read, not the declared size.

## Consequences
Legitimate archives over 8 MB compressed or 24 MB unpacked are refused.

## Evidence
splint-intake::tests::rejects_hostile_archives

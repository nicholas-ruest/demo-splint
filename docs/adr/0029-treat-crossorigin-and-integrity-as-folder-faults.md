# 29. Treat crossorigin and integrity as folder faults

Status: accepted (2026-12-29)

## Context
A local stylesheet, script or image carrying `crossorigin` or `integrity` is blocked from
`file://` although the file is present. Earlier builds reported such a step as loading offline.

## Alternatives
Strip the attributes silently on export; warn without repairing.

## Decision
Flag the reference as needing a server and repair it automatically by removing the attributes.

## Consequences
The integrity check on a local file is dropped. The bytes still come from the uploaded ZIP.

## Evidence
splint-patch::tests::a_default_bundler_build_becomes_openable_from_a_folder, web/e2e/folder.spec.ts

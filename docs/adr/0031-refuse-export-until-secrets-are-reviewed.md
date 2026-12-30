# 31. Refuse export until secret-like values are reviewed

Status: accepted (2026-12-29)

## Context
The export is handed to customers. Demo code and recorded responses often hold live tokens.

## Alternatives
Write our own patterns; warn without blocking; mask everything automatically, which can break a demo
that needs a value.

## Decision
`ruvnet/metaharness` (`redact.ts`, vendored at `206c837c`) judges every candidate string and blanks
secrets in recorded answers. Rust owns candidate extraction (including inside built-in `data:`
URLs), the review state and the refusal: export fails until the judge has answered for this exact
copy and any hit has been masked or explicitly shipped.

## Consequences
If the library does not run, nothing can be exported (fail closed). Its rules favour precision:
short, lowercase-only or unprefixed secrets pass, so this is not a guarantee. Binary files are not
read. A masked value can stop a demo feature working.

## Evidence
splint-secrets tests; splint-app/tests/ruvnet_flow.rs::secrets_block_the_export_until_decided;
web/src/ruvnet.test.ts; web/e2e/ruvnet.spec.ts

# 32. Seal each export so a copy can be checked file by file

Status: accepted (2026-12-29)

## Context
The presenter cannot tell whether the ZIP or folder on the customer laptop is the one they
rehearsed. A single archive digest changes when a folder is re-zipped and names no file.

## Alternatives
A list of SHA-256 digests written by us; `rvm-witness` (its repository has no licence file, and its
chain does not cover record contents); signing with a key the user would have to manage.

## Decision
Use `rucelium-notary` 0.1.0 (RuCelium, MIT; published from commit `813da13e`): one leaf per file
over path and bytes, the root in the receipt with an inclusion proof per file. Checking names
changed, missing and added files and refuses a receipt whose file list is incomplete.

## Consequences
A plain list of digests would give much the same guarantee; the tree adds one short root to compare. OS metadata entries (`__MACOSX`, `.DS_Store`) in a copy are ignored.
This is integrity against the receipt, not authenticity: a person who rewrites both can make them
agree, so the short seal code must be compared with the presenter's own. Its ed25519 signer is not
used.

## Evidence
splint-seal tests; splint-app/tests/ruvnet_flow.rs::a_changed_copy_is_named; web/e2e/ruvnet.spec.ts

# 6. Resolve script fetches against the page

Status: accepted (2026-12-29)

## Context
fetch() is relative to the document, not the script file.

## Alternatives
Resolve against the script.

## Decision
The graph records a base per edge and repairs are written relative to it.

## Consequences
Superseded in part by ADR 26: the repair now embeds the data.
A script shared by pages in different folders uses the first page only.

## Evidence
splint-candidates::tests::script_fetch_repair_is_relative_to_the_page

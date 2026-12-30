# 30. Recover server data from a recording of the working demo

Status: accepted (2026-12-29)

## Context
A demo that fetches from a server on its author's machine could only be repaired if a copy of the
data already sat in the ZIP, and that copy could be stale. The author usually still has a machine
where the demo works and can save its network log as HAR.

## Alternatives
Read HAR entries directly and match URLs ourselves; capture with a browser-automation tool
(`ruvnet/auto-browser` accepts only https and disables JavaScript, so it cannot do this); ask the
user to paste JSON by hand.

## Decision
Use `inventoryCapture` from `ruvnet/site-harness` (vendored at `80a4bef8`) to group, template and
describe the recorded endpoints, including whether a request was signed in. Rust converts HAR to the
library's capture format and offers only successful JSON answers for endpoints the inventory lists.
The library's `inferSchema` also compares the answer with the ZIP's own copy of the same data, and the option names fields the recording lacks. Values of eight or more characters from sign-in cookies and headers (by name, or long opaque cookie values) are removed wherever a text value in an answer repeats them; shorter ones are left. Blanking re-serializes the answer, which can round very large numbers. A relative address answered by two different servers is not recovered. The answer is offered, never applied automatically. No capture, replay or MCP code is included.

## Consequences
URL matching is our own Rust; the library contributes the endpoint grouping, the sign-in observation and the shapes.
The HAR is untrusted and holds cookies: it is bounded (12 MB, 5000 entries; bodies over 1 MB are ignored), stays in memory and is
dropped after import. Without the inventory no answer is offered. Matching is exact on server, path
and query, so a request with a changing query is not recovered. Only GET is supported.

## Evidence
splint-recording tests; splint-app/tests/ruvnet_flow.rs; web/src/ruvnet.test.ts; web/e2e/ruvnet.spec.ts

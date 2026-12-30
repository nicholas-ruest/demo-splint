# 1. Run entirely in the browser

Status: accepted (2026-12-29)

## Context
Demo bundles often hold unreleased customer material; a presenter may be offline.

## Alternatives
A Rust HTTP service; a desktop app.

## Decision
Compile the engine to WebAssembly and serve static files.

## Consequences
No upload path exists. Bundle size is limited by browser memory.

## Evidence
splint-wasm; e2e loads with a static server only

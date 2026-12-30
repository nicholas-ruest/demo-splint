# 3. Strip one shared top folder, never a dot segment

Status: accepted (2026-12-29)

## Context
Zipping a folder adds a prefix that shifts every root-absolute path.

## Alternatives
Keep names as stored; strip any common prefix.

## Decision
Strip a single shared folder unless it is '.', '..' or empty.

## Consequences
A test caught that naive stripping hid a traversal name.

## Evidence
splint-intake tests

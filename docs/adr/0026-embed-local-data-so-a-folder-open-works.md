# 26. Embed local data so a folder open works

Status: accepted (2026-12-29)

## Context
Independent review showed a step marked as loading still failed from file://, because browsers block fetch of local files.

## Alternatives
Require a local web server; report the step as broken with no repair.

## Decision
A fetch of an existing local file is a defect. The repair writes the file into the script as a data URL. Modules and workers are reported and not repaired.

## Consequences
Scripts grow by the data size. Code that derives further URLs from the fetch URL would break.

## Evidence
web/e2e/folder.spec.ts opens the exported sample from file://

# 28. Convert self-contained module scripts to classic scripts

Status: accepted (2026-12-29)

## Context
Bundlers such as Vite emit `<script type="module" crossorigin>` by default. Browsers refuse both for
a page opened from a folder, so the whole demo stays blank.

## Alternatives
Leave modules broken; bundle multi-file module graphs into one classic script; ship a local server.

## Decision
A `<script type="module" src>` whose file is a valid module with no `import`, `export`,
`import.meta` or top-level `await` becomes a `defer` classic script, and the file is wrapped in a
strict function. Defer keeps the run order; the wrapper keeps module scope and strict mode.
Module graphs, workers and inline modules are not converted, nor is a file that a classic tag also
loads or that one page includes twice.

## Consequences
Single-chunk builds now open from a folder. Code-split builds still need a server. The exported
script file differs from the upload, and the receipt lists it as changed. `document.currentScript`
is no longer `null` in the converted file.

## Evidence
splint-js::tests::only_self_contained_modules_can_become_classic_scripts,
splint-patch::tests::a_default_bundler_build_becomes_openable_from_a_folder,
web/e2e/folder.spec.ts (fails as received and works after repair from `file://`)

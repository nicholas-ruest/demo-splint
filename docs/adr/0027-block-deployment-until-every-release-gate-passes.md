# 27. Block deployment until every release gate passes

Status: accepted (2026-12-29)

## Context
An earlier workflow deployed a preview as soon as the engineering checks passed, which could be read as delivery while integration and domain-model requirements were unmet.

## Alternatives
Deploy a labelled preview; delete the gate; lower the thresholds.

## Decision
CI runs engineering validation and a separate release gate. Deployment needs both, then checks the deployed commit id. The local validation command ends with the same gate.

## Consequences
While requirements are unmet the workflow is red and there is no public demo. The application is run from source.

## Evidence
.github/workflows/ci.yml and scripts/publication-gate.sh

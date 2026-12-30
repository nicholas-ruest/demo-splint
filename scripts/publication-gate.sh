#!/usr/bin/env bash
# The nightly run contract's delivery counts. Expected to FAIL today; see README "Not met".
set -uo pipefail
cd "$(dirname "$0")/.."
fail=0
check() { printf '%-28s %3s / %-3s %s\n' "$1" "$2" "$3" "$([ "$2" -ge "$3" ] && echo ok || echo SHORT)"; [ "$2" -ge "$3" ] || fail=1; }
check "Rust workspace crates" "$(ls -d crates/*/ | wc -l | tr -d ' ')" 20
check "ADRs" "$(ls docs/adr/[0-9]*.md | wc -l | tr -d ' ')" 25
check "Full DDD bounded contexts" "$(grep -c '^| full |' docs/contexts.md)" 10
# Counted from docs/integrations.tsv: the row must be marked eligible and its crate locked.
# Eligibility itself (organisation, cooldown, real role) is a recorded human judgement.
count() {
  local n=0 group project crate eligible reason
  while IFS=$'\t' read -r group project crate eligible reason; do
    [ "$group" = "$1" ] && [ "$eligible" = yes ] && grep -qx "name = \"$crate\"" Cargo.lock && n=$((n + 1))
  done < docs/integrations.tsv
  echo "$n"
}
check "Ruvnet integrations" "$(count ruvnet)" 3
check "Enterprise integrations" "$(count enterprise)" 3
# The method matches straightforward local pruning, the strongest baseline for this formula.
check "Frontier beats strong baseline" 0 1
exit $fail

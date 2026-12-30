#!/usr/bin/env bash
# The nightly run contract's delivery counts. Expected to FAIL today; see README "Not met".
set -uo pipefail
cd "$(dirname "$0")/.."
fail=0
check() { printf '%-28s %3s / %-3s %s\n' "$1" "$2" "$3" "$([ "$2" -ge "$3" ] && echo ok || echo SHORT)"; [ "$2" -ge "$3" ] || fail=1; }
check "Rust workspace crates" "$(ls -d crates/*/ | wc -l | tr -d ' ')" 20
check "ADRs" "$(ls docs/adr/[0-9]*.md | wc -l | tr -d ' ')" 25
check "Full DDD bounded contexts" "$(grep -c '^| full |' docs/contexts.md)" 10
# Counted from docs/integrations.tsv. A row counts only if it is marked eligible AND its pin holds
# (locked crate version, or vendored files matching their recorded upstream digests) AND the named
# first-party file still calls it. Eligibility (cooldown, real role) is a recorded human judgement;
# behaviour and ablation are tested by validate.sh, not here.
pinned() {
  case "$1" in
    crate:*@*)
      local spec="${1#crate:}"
      grep -A1 -x "name = \"${spec%@*}\"" Cargo.lock | grep -qx "version = \"${spec#*@}\"" ;;
    crate:*) grep -qx "name = \"${1#crate:}\"" Cargo.lock ;;
    vendor:*)
      python3 -I - "${1#vendor:}" <<'PY'
import hashlib, json, pathlib, sys
root = pathlib.Path(sys.argv[1])
pin = json.loads((root / "UPSTREAM.json").read_text())
ok = bool(pin["files"]) and all(
    hashlib.sha256((root / name).read_bytes()).hexdigest() == entry["sha256"]
    for name, entry in pin["files"].items()
)
sys.exit(0 if ok else 1)
PY
      ;;
    *) return 1 ;;
  esac
}
count() {
  local n=0 seen=" " group project pin eligible used symbol reason
  while IFS=$'\t' read -r group project pin eligible used symbol reason; do
    [ "$group" = "$1" ] && [ "$eligible" = yes ] || continue
    case "$seen" in *" $project "*) continue ;; esac
    if pinned "$pin" && grep -v '^[[:space:]]*//' "$used" 2>/dev/null | grep -qw "$symbol"; then
      n=$((n + 1)); seen="$seen$project "
    fi
  done < docs/integrations.tsv
  echo "$n"
}
check "Ruvnet integrations" "$(count ruvnet)" 3
check "Enterprise integrations" "$(count enterprise)" 3
# The method matches straightforward local pruning, the strongest baseline for this formula.
check "Frontier beats strong baseline" 0 1
exit $fail

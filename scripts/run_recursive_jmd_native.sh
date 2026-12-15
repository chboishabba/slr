#!/usr/bin/env bash
# One bounded original golden replay; no article/parser acquisition.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SLR_WORLD_ROOT:?initialized recursive campaign directory}"
: "${SLR_GOLDEN_LEAN_ROOT:?golden Lean checkout}"
DRIVER="${SLR_WORLD_DRIVER:-$PWD/target/debug/examples/recursive_world_campaign}"
LIMIT="${SLR_TIMEOUT_SECONDS:-90}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=90))
[[ "${1:-}" == --commit && -x "$DRIVER" ]] || exit 2
SLR_WORLD_ROOT="$(realpath "$SLR_WORLD_ROOT")"
exec 9>"$SLR_WORLD_ROOT/runner.lock"
flock -n 9 || { echo "campaign runner already active" >&2; exit 2; }
tmp="$SLR_WORLD_ROOT/operation.json"
call(){ timeout --kill-after=5s "$LIMIT" "$@"; }
# Drain one revision-bound proof obligation independently.
# The golden checkout is a runtime input, never a replacement JMD engine.
if [[ -n "${SLR_GOLDEN_LEAN_ROOT:-}" ]];then
  golden="$(realpath "$SLR_GOLDEN_LEAN_ROOT")"
  expected="${SLR_GOLDEN_LEAN_HEAD:-cf2285fb617c9241039dd0056349b1f2f5ff7fa9}"
  [[ "$(git -C "$golden" rev-parse HEAD)" == "$expected" ]]
  [[ -z "$(git -C "$golden" status --porcelain --untracked-files=normal)" ]]
  call "$DRIVER" "$SLR_WORLD_ROOT" jmd-next "$expected" >"$tmp"
  jq -e 'type=="object" and has("next") and (.pending|type=="number")' "$tmp" >/dev/null
  if jq -e '.next!=null' "$tmp" >/dev/null;then
    qid="$(jq -er '.next.qid' "$tmp")"
    input="$(jq -er '.next.path' "$tmp")"
    digest="$(jq -er '.next.digest' "$tmp")"
    work="$(mktemp -d "$SLR_WORLD_ROOT/jmd-run.XXXXXX")"
    proof_started=$SECONDS
    status=0
    (cd "$golden" && call lake env lean --run tools/JmdAllPropertiesRunner.lean "$qid" "$input" "$digest" "$work/report.json") >"$work/runner.log" 2>&1 || status=$?
    artifact="$work/runner.log"
    if [[ "$status" == 0 || "$status" == 3 ]];then artifact="$work/report.json";fi
    call "$DRIVER" "$SLR_WORLD_ROOT" jmd-record "$expected" "$qid" "$status" "$artifact"
    call "$DRIVER" "$SLR_WORLD_ROOT" jmd-next "$expected" >"$tmp"
    cat "$tmp"
    elapsed=$((SECONDS-proof_started))
    pending="$(jq -er .pending "$tmp")"
    awk -v e="$elapsed" -v p="$pending" 'BEGIN {if(e<1)e=1; printf "JMD replay rate=%.3f entities/s pending=%d estimated seconds=%.1f (current workset only)\n",1/e,p,p*e}' >&2
    # One bounded proof unit per invocation. Explicit nonzero continuation.
    exit 3
  fi
  cat "$tmp"
fi

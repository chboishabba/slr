#!/usr/bin/env bash
# Finish one acquired article through original native parser/PNF and source report.
# Local only, bounded checkpoints; the existing model adapter is not new semantics.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SLR_WORLD_ROOT:?initialized recursive campaign directory}"
: "${SLR_PARSER_VERSION:?exact existing parser version}"
: "${SLR_PARSER_MODEL:?exact existing parser model}"
: "${SLR_PARSER_CONFIG_JSON:?exact existing parser config JSON}"
DRIVER="${SLR_WORLD_DRIVER:-$PWD/target/debug/examples/recursive_world_campaign}"
WORKER="${SLR_NATIVE_WORKER:-$PWD/target/debug/examples/scale1_long_document}"
LIMIT="${SLR_TIMEOUT_SECONDS:-90}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=90))
BATCH_SIZE="${SLR_PARSER_BATCH_SIZE:-16}"
[[ "$BATCH_SIZE" =~ ^[1-9][0-9]*$ ]] && ((BATCH_SIZE<=256))
[[ "${1:-}" == --commit ]] || exit 2
[[ -x "$DRIVER" && -x "$WORKER" ]]
SLR_WORLD_ROOT="$(realpath "$SLR_WORLD_ROOT")"
exec 9>"$SLR_WORLD_ROOT/runner.lock"
flock -n 9 || { echo "campaign runner already active" >&2; exit 2; }
tmp="$SLR_WORLD_ROOT/operation.json"
call(){ timeout --kill-after=5s "$LIMIT" "$@"; }
# Drain one revision-bound proof obligation before further acquisition.
# The golden checkout is a runtime input, never a replacement JMD engine.
if [[ -n "${SLR_GOLDEN_LEAN_ROOT:-}" ]];then
  golden="$(realpath "$SLR_GOLDEN_LEAN_ROOT")"
  expected="${SLR_GOLDEN_LEAN_HEAD:-cf2285fb617c9241039dd0056349b1f2f5ff7fa9}"
  [[ "$(git -C "$golden" rev-parse HEAD)" == "$expected" ]]
  [[ -z "$(git -C "$golden" status --porcelain --untracked-files=normal)" ]]
  call "$DRIVER" "$SLR_WORLD_ROOT" jmd-next "$expected" >"$tmp"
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
call "$DRIVER" "$SLR_WORLD_ROOT" next --acquire >"$tmp"
if jq -e '.stop==true' "$tmp" >/dev/null; then
  cat "$tmp"
  # Acquisition exhaustion is not proof completion. Exit 4 denotes a
  # durable held/pending domain wake, not automatic retry or semantic closure.
  if jq -e '.proof_work_pending>0' "$tmp" >/dev/null; then exit 4; fi
  exit 0
fi
if ! jq -e '.active|type=="string"' "$tmp" >/dev/null; then cat "$tmp"; exit 3; fi
call "$DRIVER" "$SLR_WORLD_ROOT" prepare spacy "$SLR_PARSER_VERSION" "$SLR_PARSER_MODEL" "$SLR_PARSER_CONFIG_JSON" --commit >"$tmp"
dir="$(jq -er .directory "$tmp")"
rev="$(jq -er .prepared.source_revision_ref "$tmp")"
parser="$(jq -er .prepared.parser_run_ref "$tmp")"
# Durable lease/checkpoint owner reopens previous work on every invocation.
if [[ ! -s "$dir/final.json" ]];then
  # Completed parser runs never invoke the model adapter on finalizer retry.
  call "$WORKER" status "$parser" >"$dir/worker-status.json.tmp"
  mv "$dir/worker-status.json.tmp" "$dir/worker-status.json"
  if ! jq -e --arg p "$parser" '.parser_run_ref==$p and .queued==0 and .leased==0 and .unattempted_semantic_regions==0' "$dir/worker-status.json" >/dev/null;then
    : "${SLR_PARSER_SCRIPT:?existing model observation adapter required only for missing parser jobs}"
    status=0
    call "$WORKER" worker "$parser" "worker:recursive-local" "$BATCH_SIZE" "$SLR_PARSER_SCRIPT" >"$dir/worker.json.tmp" || status=$?
    if [[ "$status" != 0 ]];then
      printf 'parser phase held exit=%s; durable leases retained\n' "$status" >&2
      exit "$status"
    fi
    jq -e --arg p "$parser" '.parser_run_ref==$p and ([.queued,.leased,.unattempted_semantic_regions]|all(type=="number" and .>=0))' "$dir/worker.json.tmp" >/dev/null
    mv "$dir/worker.json.tmp" "$dir/worker.json"
    if ! jq -e '.queued==0 and .leased==0 and .unattempted_semantic_regions==0' "$dir/worker.json" >/dev/null;then
      cat "$dir/worker.json"; exit 3
    fi
  fi
  call "$WORKER" finalize "$parser" >"$dir/final.json.tmp"
  jq -e --arg p "$parser" --arg r "$rev" '.parser_run_ref==$p and .source_revision_ref==$r and .canonical_bytes_reload_identically and .every_region_reloaded and .candidate_pnf_reopen_complete and .candidate_only==true and .creates_semantic_authority==false' "$dir/final.json.tmp" >/dev/null
  mv "$dir/final.json.tmp" "$dir/final.json"
fi
# Ordinary candidate acquisition has no numeric-prefix prerequisite.
# Preserve existing partial numeric work, historical packet and receipts.
# Numeric proof consumers still use their existing exact publication path.
language="$(jq -er '.projection.site | sub("\\.wikipedia\\.org$";"")' "$dir/prepared.json")"
# One bounded search/entity/input attempt per 90s phase by default; resume
# until the currently recorded candidate frontier is exhausted.
for mode in search entity jmd-input;do
  extra=(); [[ "$mode" != search ]] || extra=("$language")
  call "$DRIVER" "$SLR_WORLD_ROOT" "$mode" "${extra[@]}" "${SLR_RETRIEVAL_BATCH_SIZE:-2}" --acquire >"$tmp"
  if ! jq -e '.remaining==0' "$tmp" >/dev/null;then cat "$tmp";exit 3;fi
done
call "$DRIVER" "$SLR_WORLD_ROOT" reenter --commit
# Pending original JMD input is replayed before the next acquisition invocation.

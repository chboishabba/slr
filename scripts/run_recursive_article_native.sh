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
# Golden replay is scheduled independently by run_recursive_jmd_native.sh.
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

#!/usr/bin/env bash
# Finish one acquired article through existing native workers and numeric owners.
# Local only, bounded checkpoints; the existing model adapter is not new semantics.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SLR_WORLD_ROOT:?initialized recursive campaign directory}"
: "${SLR_PARSER_VERSION:?exact existing parser version}"
: "${SLR_PARSER_MODEL:?exact existing parser model}"
: "${SLR_PARSER_SCRIPT:?existing parser model adapter}"
: "${SLR_PARSER_CONFIG_JSON:?exact existing parser config JSON}"
DRIVER="${SLR_WORLD_DRIVER:-$PWD/target/debug/examples/recursive_world_campaign}"
WORKER="${SLR_NATIVE_WORKER:-$PWD/target/debug/examples/scale1_long_document}"
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
LIMIT="${SLR_TIMEOUT_SECONDS:-90}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=90))
BATCH_SIZE="${SLR_PARSER_BATCH_SIZE:-16}"
[[ "$BATCH_SIZE" =~ ^[1-9][0-9]*$ ]] && ((BATCH_SIZE<=256))
NUMERIC_SENTENCE_BUDGET="${SLR_NUMERIC_SENTENCE_BUDGET:-16}"
[[ "$NUMERIC_SENTENCE_BUDGET" =~ ^[1-9][0-9]*$ ]] && ((NUMERIC_SENTENCE_BUDGET<=64))
[[ "${1:-}" == --commit ]] || exit 2
[[ -x "$DRIVER" && -x "$WORKER" && -x "$BIN" ]]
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
if [[ ! -s "$dir/publication.json" ]];then
call "$BIN" numeric-pnf-native last-source-token "$rev" "$parser" >"$dir/terminal.json.tmp"
mv "$dir/terminal.json.tmp" "$dir/terminal.json"
start="$(jq -er .start "$dir/terminal.json")";end="$(jq -er .end "$dir/terminal.json")";literal="$(jq -er .literal "$dir/terminal.json")"
source scripts/lib/slr_checkpoint_progress.sh
slr_checkpoint_begin
ready=0
for ((i=0;i<${SLR_NUMERIC_MAX_STEPS:-32};i++));do
  call "$BIN" numeric-pnf-native compile-prefix "$rev" "$parser" "$start" "$NUMERIC_SENTENCE_BUDGET" --commit >"$dir/compile.json.tmp"
  mv "$dir/compile.json.tmp" "$dir/compile.json"
  slr_checkpoint_observe "$dir/compile.json" || true
  if jq -e '.sentence_jobs_remaining==0 and .exact_parser_sentence_receipts' "$dir/compile.json" >/dev/null;then ready=1;break;fi
  if jq -e '.sentence_jobs_remaining==0' "$dir/compile.json" >/dev/null;then exit 3;fi
done
((ready==1)) || exit 3
call "$BIN" numeric-pnf-native publish-relation-prefix "$rev" "$parser" "$start" "$end" "$literal" --commit >"$dir/publication.json.tmp"
mv "$dir/publication.json.tmp" "$dir/publication.json"
fi
jq -e --arg rev "$rev" --arg parser "$parser" '.source_revision_ref==$rev and .parser_run_ref==$parser and .world_truth_paid==false' "$dir/publication.json" >/dev/null
language="$(jq -er '.projection.site | sub("\\.wikipedia\\.org$";"")' "$dir/prepared.json")"
# One bounded search/entity/input attempt per 90s phase by default; resume
# until the currently recorded candidate frontier is exhausted.
for mode in search entity jmd-input;do
  extra=(); [[ "$mode" != search ]] || extra=("$language")
  call "$DRIVER" "$SLR_WORLD_ROOT" "$mode" "${extra[@]}" "${SLR_RETRIEVAL_BATCH_SIZE:-2}" --acquire >"$tmp"
  if ! jq -e '.remaining==0' "$tmp" >/dev/null;then cat "$tmp";exit 3;fi
done
# Reopen original numeric packet at the reentry boundary, not on every provider page.
call "$BIN" numeric-pnf-native relation-reopen "$(jq -er .numeric_run_ref "$dir/publication.json")" "$(jq -er .document_ref "$dir/publication.json")" "$(jq -er .snapshot_ref "$dir/publication.json")" "$(jq -er .packet_sha256 "$dir/publication.json")" >"$dir/reopened.json.tmp"
jq -e '.exact_persisted_packet_readback' "$dir/reopened.json.tmp" >/dev/null
mv "$dir/reopened.json.tmp" "$dir/reopened.json"
call "$DRIVER" "$SLR_WORLD_ROOT" reenter "$dir/publication.json" --commit
# Pending original JMD input is replayed before the next acquisition invocation.

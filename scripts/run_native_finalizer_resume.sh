#!/usr/bin/env bash
# Resume one already completed, residual-free parser/candidate stage.
# No acquisition, parser invocation, new parser run, or database reset.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# == 5 && "$5" == --commit ]] || {
  echo "usage: $0 PARSER_RUN_REF EXPECTED_REGIONS EXPECTED_FACTORS OUT_DIR --commit" >&2
  exit 2
}
run="$1"; regions="$2"; factors="$3"; out="$4"
[[ "$regions" =~ ^[1-9][0-9]*$ && "$factors" =~ ^[0-9]+$ ]]
: "${SLR_EXPECTED_HEAD:?Pin compiled SLR checkout}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" ]]
worker="${SLR_NATIVE_WORKER:-$PWD/target/debug/examples/scale1_long_document}"
limit="${SLR_TIMEOUT_SECONDS:-90}"
[[ "$limit" =~ ^[1-9][0-9]*$ ]] && ((limit<=90))
[[ -x "$worker" ]]
umask 077
mkdir -p "$out"; out="$(realpath "$out")"
exec 9>"$out/runner.lock"; flock -n 9 || exit 2
scope="$( { printf '%s\n' "$SLR_EXPECTED_HEAD" "$run" "$regions" "$factors"; sha256sum "$worker"; } | sha256sum | cut -d' ' -f1)"
if [[ -e "$out/scope" ]];then
  [[ "$(cat "$out/scope")" == "$scope" ]] || { echo "HOLD: resume scope changed" >&2; exit 3; }
else printf '%s\n' "$scope" >"$out/scope"; fi
start=$SECONDS
status=0
# The default path uses the original completed candidate stage. Never enable
# the full-factor referee accidentally during ordinary restart.
SLR_FINALIZER_REQUIRE_REUSE=1 SLR_FINALIZER_VERIFY_FULL=0 timeout --kill-after=5s "$limit" "$worker" finalize "$run" \
  >"$out/final.json.tmp" 2> >(tee -a "$out/finalizer.stderr" >&2) || status=$?
printf 'finalizer exit=%s elapsed=%ss\n' "$status" "$((SECONDS-start))" >&2
if [[ "$status" != 0 ]];then
  echo "HOLD: downstream finalizer not complete; retain all native checkpoints; resume the same run." >&2
  exit "$status"
fi
jq -e --arg run "$run" --argjson n "$regions" --argjson f "$factors" '
 .parser_run_ref==$run and .parser_success_regions==$n and .parser_residual_regions==0
 and .unattempted_semantic_regions==0 and .persisted_statement_count==$n
 and .persisted_candidate_batch_count==$n and .persisted_candidate_factor_count==$f
 and .candidate_pnf_reopen_complete==true and .candidate_persistence_reused==true
 and .candidate_partition_recovered_without_m12==true and .timing_m12_compile_ns==0
 and .candidate_commit_count==0 and .candidate_postcommit_reopen_query_count==0
 and .candidate_product_factor_rows_inserted_this_run==0
 and .source_statement_rows_inserted_this_run==0 and .candidate_batch_rows_inserted_this_run==0
 and .canonical_bytes_reload_identically==true and .every_region_reloaded==true
 and .candidate_only==true and .creates_semantic_authority==false and .claim_truth_promoted==false
' "$out/final.json.tmp" >/dev/null || { echo "HOLD: finalizer did not satisfy warm reuse gates" >&2; exit 3; }
mv "$out/final.json.tmp" "$out/final.json"
sha256sum "$out/final.json" >"$out/final.json.sha256"
cat "$out/final.json"

#!/usr/bin/env bash
# Bounded PG-only diagnostic. No full product gate, network acquisition or
# parser execution. Export files are observations, never recovery authority.
set -euo pipefail
cd "$(dirname "$0")/.."
mode="${1:---preflight}"
[[ "$#" -le 1 && ( "$mode" == --preflight || "$mode" == --warm-commit || "$mode" == --warm-read-only ) ]] || exit 2
# Backward compatible historical name; both warm modes are read-only.
if [[ "$mode" == --warm-commit ]];then mode=--warm-read-only;fi
: "${SLR_EXPECTED_HEAD:?pin SLR checkout}"
: "${SLR_CONSUMER_REF:?exact adopted PG consumer}"
: "${SLR_CAMPAIGN_REF:?exact adopted PG campaign}"
: "${SLR_P0_OUT:?private diagnostic output directory}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" ]]
[[ -z "$(git status --porcelain --untracked-files=no)" ]]
for c in jq sha256sum;do command -v "$c" >/dev/null;done
: "${SLR_P0_BUILD_RECEIPT:?local exact-head build observation required}"
jq -e --arg head "$SLR_EXPECTED_HEAD" --arg lock "$(sha256sum Cargo.lock|cut -d' ' -f1)" '
  .schema=="slr.indexed-p0-local-build.v1" and .checkout_head==$head and .cargo_lock_sha256==$lock
  and .offline_locked_build_completed==true' "$SLR_P0_BUILD_RECEIPT" >/dev/null
DRIVER="$(jq -er '.driver_path' "$SLR_P0_BUILD_RECEIPT")"
WORKER="$(jq -er '.worker_path' "$SLR_P0_BUILD_RECEIPT")"
[[ -x "$DRIVER" && -x "$WORKER" ]]
driver_sha="$(sha256sum "$DRIVER"|cut -d' ' -f1)"
worker_sha="$(sha256sum "$WORKER"|cut -d' ' -f1)"
jq -e --arg d "$driver_sha" --arg w "$worker_sha" '.driver_sha256==$d and .worker_sha256==$w' "$SLR_P0_BUILD_RECEIPT" >/dev/null
for c in jq timeout sha256sum flock realpath mktemp;do command -v "$c" >/dev/null;done
LIMIT="${SLR_TIMEOUT_SECONDS:-85}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=85))
umask 077; mkdir -p "$SLR_P0_OUT"; OUT="$(realpath "$SLR_P0_OUT")"
exec 8>"$OUT/indexed-diagnostic.lock"; flock -n 8 || exit 2
scratch="$(mktemp -d "$OUT/recovery.XXXXXXXX")"
mkdir "$scratch/a" "$scratch/b"
trap 'rm -rf -- "$scratch"' EXIT
call(){ timeout --kill-after=5s "${LIMIT}s" "$@"; }
stage(){ local label="$1";shift; printf '[slr-preflight] %s\n' "$label" >&2
  local start end rc=0
  start="$(date +%s%N)"
  call "$@" >"$OUT/$label.json.tmp" 2>"$OUT/$label.stderr.log" || rc=$?
  end="$(date +%s%N)"
  jq -n --arg label "$label" --argjson elapsed "$((end-start))" --argjson status "$rc" \
    '{stage:$label,elapsed_ns:$elapsed,exit_status:$status}' >"$OUT/$label.timing.json"
  if ((rc!=0));then cat "$OUT/$label.stderr.log" >&2;return "$rc";fi
  mv "$OUT/$label.json.tmp" "$OUT/$label.json"; }
# Fresh observation files only; never consume a stale previous report.
rm -f "$OUT/diagnostic.json"
stage pg-before "$DRIVER" "$scratch/a" inspect-indexed-pg
jq -e '.required_relations_readable==true' "$OUT/pg-before.json" >/dev/null
stage scope "$DRIVER" "$scratch/a" inspect-indexed "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF"
stage recovery-a "$DRIVER" "$scratch/a" recover-indexed "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF"
stage recovery-b "$DRIVER" "$scratch/b" recover-indexed "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF"
stage scope-after "$DRIVER" "$scratch/b" inspect-indexed "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF"
jq -e --slurpfile after "$OUT/scope-after.json" --arg c "$SLR_CONSUMER_REF" --arg g "$SLR_CAMPAIGN_REF" \
  '.schema=="slr.candidate-route-workset.v1" and .consumer_ref==$c and .campaign_ref==$g and .candidate_only==true and .==$after[0]' "$OUT/scope.json" >/dev/null
a="$OUT/recovery-a.json"; b="$OUT/recovery-b.json"
jq -e --slurpfile b "$b" '(.unfinished|type)=="boolean" and .unfinished==$b[0].unfinished and .candidate_only==true and $b[0].candidate_only==true' "$a" >/dev/null
jq -e --slurpfile a "$a" '.unfinished_acquisition==$a[0].unfinished' "$OUT/scope.json" >/dev/null
if jq -e '.unfinished==true' "$a" >/dev/null;then
  pa="$(jq -er '.pin' "$a")"; pb="$(jq -er '.pin' "$b")"
  jq -e '.provider_called==false' "$a" >/dev/null
  jq -e '.provider_called==false' "$b" >/dev/null
  cmp "$pa" "$pb"
  id="$(jq -er '.selection_ref' "$pa")"; [[ "$id" =~ ^[a-f0-9]{64}$ ]]
  cmp "$scratch/a/route-selections/$id.json" "$scratch/b/route-selections/$id.json"
fi
# Empty recovery and a retained operation are distinct acceptance observations.
unfinished="$(jq -er '.unfinished|tostring' "$a")"
if [[ "${SLR_REQUIRE_UNFINISHED:-0}" == 1 && "$unfinished" != true ]];then
  printf '%s\n' 'HOLD: no unfinished canonical acquisition; nonvacuous recovery not exercised' >&2
  exit 3
fi
render_recovered=false
if [[ "$unfinished" == true && "${SLR_REQUIRE_RETAINED_RENDER:-0}" == 1 ]];then
  mkdir "$scratch/a/render" "$scratch/b/render"
  # Deliberately stale exports in B; neither is a canonical input.
  printf 'stale' >"$scratch/b/render/render.html"
  printf '{}' >"$scratch/b/render/render-receipt.json"
  stage render-a "$DRIVER" "$scratch/a" render-indexed "$pa" "$scratch/a/render" --reopen
  stage render-b "$DRIVER" "$scratch/b" render-indexed "$pb" "$scratch/b/render" --reopen
  for x in a b;do
    jq -e '.render_ready==true and .provider_called==false and .pg_render_reopened==true and .candidate_only==true' "$OUT/render-$x.json" >/dev/null
  done
  cmp "$scratch/a/render/render.html" "$scratch/b/render/render.html"
  cmp "$scratch/a/render/render-receipt.json" "$scratch/b/render/render-receipt.json"
  render_recovered=true
elif [[ "${SLR_REQUIRE_RETAINED_RENDER:-0}" == 1 ]];then
  printf '%s\n' 'HOLD: retained rendering requires unfinished acquired operation' >&2; exit 3
fi
warm=false
if [[ "$mode" == --warm-read-only ]];then
  # Strict warm reopening cannot invoke the repair-capable finalizer.
  : "${SLR_WARM_REFERENCE:?historical native finalizer reference receipt}"
  : "${SLR_WARM_PARSER_RUN:?exact retained parser run}"
  : "${SLR_WARM_SOURCE_REVISION:?exact retained source revision}"
  jq -e --arg p "$SLR_WARM_PARSER_RUN" --arg r "$SLR_WARM_SOURCE_REVISION" \
    '.parser_run_ref==$p and .source_revision_ref==$r and .canonical_bytes_reload_identically==true
    and .every_region_reloaded==true and .candidate_pnf_reopen_complete==true and .candidate_only==true
    and .creates_semantic_authority==false and (.total_structural_regions|type)=="number"
    and (.persisted_candidate_factor_count|type)=="number"' "$SLR_WARM_REFERENCE" >/dev/null
  stage warm-membership "$DRIVER" "$scratch/a" inspect-indexed-parser "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" "$SLR_WARM_SOURCE_REVISION" "$SLR_WARM_PARSER_RUN"
  jq -e --arg c "$SLR_CONSUMER_REF" --arg g "$SLR_CAMPAIGN_REF" --arg p "$SLR_WARM_PARSER_RUN" --arg r "$SLR_WARM_SOURCE_REVISION" '
    .member==true and .consumer_ref==$c and .campaign_ref==$g and .parser_run_ref==$p and .source_revision_ref==$r and .candidate_only==true and .creates_semantic_authority==false
    ' "$OUT/warm-membership.json" >/dev/null
  stage warm-status "$WORKER" status "$SLR_WARM_PARSER_RUN"
  jq -e --arg p "$SLR_WARM_PARSER_RUN" '.parser_run_ref==$p and .queued==0 and .leased==0 and .unattempted_semantic_regions==0' "$OUT/warm-status.json" >/dev/null
  stage warm-finalizer "$WORKER" reopen-warm "$SLR_WARM_PARSER_RUN"
  jq -e --slurpfile ref "$SLR_WARM_REFERENCE" '
    .schema=="slr.strict-warm-reopen.v1" and .strict_read_only_transaction==true
    and .repair_invoked==false and .writes_database==false
    and .transaction_user_table_stats.inserted==0
    and .transaction_user_table_stats.updated==0
    and .transaction_user_table_stats.deleted==0
    and .parser_run_ref==$ref[0].parser_run_ref and .source_revision_ref==$ref[0].source_revision_ref
    and .content_digest_ref==$ref[0].content_digest_ref and .total_structural_regions==$ref[0].total_structural_regions
    and .persisted_candidate_factor_count==$ref[0].persisted_candidate_factor_count
    and .canonical_bytes_reload_identically==true and .every_region_reloaded==true
    and .candidate_pnf_reopen_complete==true and .candidate_partition_recovered_without_m12==true
    and .candidate_product_new_this_run==0 and .candidate_product_factor_rows_inserted_this_run==0
    and .source_statement_rows_inserted_this_run==0 and .candidate_batch_rows_inserted_this_run==0
    and .candidate_only==true and .creates_semantic_authority==false
    and .l2_reconciliation_reused==true and .review_projection_reused==true and .auto_event_projection_reused==true
    ' "$OUT/warm-finalizer.json" >/dev/null
  stage warm-membership-after "$DRIVER" "$scratch/a" inspect-indexed-parser "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" "$SLR_WARM_SOURCE_REVISION" "$SLR_WARM_PARSER_RUN"
  jq -e --slurpfile before "$OUT/warm-membership.json" '.==$before[0]' "$OUT/warm-membership-after.json" >/dev/null
  warm=true
fi
stage pg-after "$DRIVER" "$scratch/a" inspect-indexed-pg
jq -e --slurpfile before "$OUT/pg-before.json" '
  .database==$before[0].database and .database_oid==$before[0].database_oid and .runtime_role==$before[0].runtime_role
  and .stats_reset==$before[0].stats_reset and .required_relations_readable==true
  and .database_tuples_inserted >= $before[0].database_tuples_inserted
  and .database_tuples_updated >= $before[0].database_tuples_updated
  and .database_tuples_deleted >= $before[0].database_tuples_deleted' "$OUT/pg-after.json" >/dev/null
jq -n --slurpfile a "$OUT/pg-before.json" --slurpfile b "$OUT/pg-after.json" '
 {scope:"database_global_cumulative_may_lag",worker_write_attribution:false,
  inserted:($b[0].database_tuples_inserted-$a[0].database_tuples_inserted),
  updated:($b[0].database_tuples_updated-$a[0].database_tuples_updated),
  deleted:($b[0].database_tuples_deleted-$a[0].database_tuples_deleted)}' >"$OUT/pg-observed-delta.json"
[[ "$driver_sha" == "$(sha256sum "$DRIVER"|cut -d' ' -f1)" && "$worker_sha" == "$(sha256sum "$WORKER"|cut -d' ' -f1)" ]]
jq -n --arg head "$SLR_EXPECTED_HEAD" --arg d "$driver_sha" --arg w "$worker_sha" \
  --arg mode "$mode" --argjson warm "$warm" --argjson unfinished "$unfinished" --argjson render "$render_recovered" --slurpfile scope "$OUT/scope.json" \
  '{schema:"slr.indexed-p0-diagnostic.v1",checkout_head:$head,driver_sha256:$d,worker_sha256:$w,
   local_locked_build_receipt_checked:true,binary_build_head_authenticated:false,mode:$mode,pg_adopted_scope:$scope[0],
   fresh_directory_selection_recovery_consistent:true,nonvacuous_unfinished_recovery:$unfinished,retained_render_stale_and_missing_projection_recovery:$render,provider_or_parser_invoked:false,
   warm_reference_selected_counters_match:$warm,warm_strict_read_only_paid:$warm,full_workload_acceptance_paid:false,
   integrated_release_paid:false,all_cache_loss_paid:false,all_physical_writes_measured:false}' >"$OUT/diagnostic.json.tmp"
mv "$OUT/diagnostic.json.tmp" "$OUT/diagnostic.json"
cat "$OUT/diagnostic.json"

#!/usr/bin/env bash
# GWB-only bounded native fixture. No new campaign, parser execution, or
# issuer credentials. Never infer convergence from a sweep boundary.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$#" == 1 || "$#" == 2 ]] && [[ "$1" == --commit ]] || exit 2
acq=()
if [[ "$#" == 2 ]];then [[ "$2" == --acquire ]] || exit 2;acq=(--acquire);fi
: "${SLR_EXPECTED_HEAD:?exact checkout}"
: "${SLR_P0_BUILD_RECEIPT:?exact-head build receipt with SLR_BUILD_GWB=1}"
: "${SLR_CONSUMER_REF:?original adopted GWB consumer}"
: "${SLR_CAMPAIGN_REF:?original adopted GWB campaign}"
: "${SLR_GWB_BOOK_CONSUMER:?original registered book consumer}"
: "${SLR_GOLDEN_LEAN_HEAD:?pinned golden checkout}"
: "${SLR_GOLDEN_LEAN_ROOT:?pinned golden checkout}"
: "${SLR_P0_OUT:?private observation directory}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" ]]
[[ "$(git -C "$SLR_GOLDEN_LEAN_ROOT" rev-parse HEAD)" == "$SLR_GOLDEN_LEAN_HEAD" ]]
[[ -z "$(git status --porcelain --untracked-files=no -- . ':(exclude)Cargo.lock')" ]]
[[ -z "$(git -C "$SLR_GOLDEN_LEAN_ROOT" status --porcelain --untracked-files=no)" ]]
for c in jq timeout sha256sum flock realpath mktemp;do command -v "$c" >/dev/null;done
jq -e --arg h "$SLR_EXPECTED_HEAD" --arg l "$(sha256sum Cargo.lock|cut -d' ' -f1)" '
 .schema=="slr.indexed-p0-local-build.v1" and .checkout_head==$h and .cargo_lock_sha256==$l
 and .offline_locked_build_completed==true' "$SLR_P0_BUILD_RECEIPT" >/dev/null
DRIVER="$(jq -er .driver_path "$SLR_P0_BUILD_RECEIPT")"
BIN="$(jq -er .cli_path "$SLR_P0_BUILD_RECEIPT")"
[[ -x "$DRIVER" && -x "$BIN" ]]
verify_bins(){
 jq -e --arg d "$(sha256sum "$DRIVER"|cut -d' ' -f1)" --arg b "$(sha256sum "$BIN"|cut -d' ' -f1)" '
 .driver_sha256==$d and .cli_sha256==$b' "$SLR_P0_BUILD_RECEIPT" >/dev/null
}
verify_bins
LIMIT="${SLR_TIMEOUT_SECONDS:-85}";STEPS="${SLR_GWB_STEPS_PER_LANE:-32}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ && "$STEPS" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=85 && STEPS<=1000))
umask 077;mkdir -p "$SLR_P0_OUT"; OUT="$(realpath "$SLR_P0_OUT")"
exec 8>"$OUT/gwb-fixture.lock";flock -n 8 || exit 2
RUN="$(mktemp -d "$OUT/gwb.XXXXXXXX")";mkdir "$RUN/scratch"
trap 'rm -rf -- "$RUN/scratch"' EXIT
printf '[gwb] observations: %s\n' "$RUN" >&2
call(){ timeout --kill-after=5s "${LIMIT}s" "$@"; }
stage(){ local name="$1";shift;printf '[gwb] %s\n' "$name" >&2
 call "$@" >"$RUN/$name.json.tmp" 2>"$RUN/$name.stderr" || return $?
 jq -e 'type=="object"' "$RUN/$name.json.tmp" >/dev/null || return $?
 mv "$RUN/$name.json.tmp" "$RUN/$name.json"; }
book=artifacts/gwb/v8-receipt-inspection.json
rev="$(jq -er .source_revision_ref "$book")";parser="$(jq -er .parser_run_ref "$book")";source_sha="$(jq -er .source_sha256 "$book")"
C="$SLR_CONSUMER_REF";G="$SLR_CAMPAIGN_REF"
stage scope-before "$DRIVER" "$RUN/scratch" inspect-indexed "$C" "$G"
jq -e --arg c "$C" --arg g "$G" '.consumer_ref==$c and .campaign_ref==$g and
 .candidate_only==true and .attempted>=1 and .unfinished_acquisition==true' "$RUN/scope-before.json" >/dev/null
# Keep the exact traversal coordinate across bounded invocations. It is
# not semantic state: a crash before rename safely replays the PG transition.
state="$OUT/gwb-recurrent-cursor.json"
attempted="$(jq -er '.attempted|select(type=="number" and floor==.)' "$RUN/scope-before.json")"
binding="$(jq -nc --arg h "$SLR_EXPECTED_HEAD" --arg gh "$SLR_GOLDEN_LEAN_HEAD" \
 --arg c "$C" --arg g "$G" --arg bc "$SLR_GWB_BOOK_CONSUMER" --arg r "$rev" --arg p "$parser" --arg sha "$source_sha" \
 --arg driver "$(jq -er .driver_sha256 "$SLR_P0_BUILD_RECEIPT")" --arg cli "$(jq -er .cli_sha256 "$SLR_P0_BUILD_RECEIPT")" \
 --argjson n "$attempted" --argjson acquire "$([[ ${#acq[@]} == 1 ]] && echo true || echo false)" \
 '{head:$h,golden_head:$gh,consumer:$c,campaign:$g,book_consumer:$bc,book_revision:$r,book_parser:$p,book_sha:$sha,driver_sha:$driver,cli_sha:$cli,attempted:$n,acquire:$acquire}')"
article="";book_cursor="";article_done=false;book_done=false;article_mode=full
joint_round_changed=false;joint_round=0;inflight=false
if [[ -f "$state" ]];then
 jq -e --argjson binding "$binding" '
   .schema=="slr.gwb-recurrent-cursor.v1" and .binding==$binding and
   ([.article,.book]|all(has("cursor") and (.done|type=="boolean") and
      (if .done then .cursor==null else (.cursor=="" or (.cursor|type=="object")) end))) and
   ((.joint_round_changed//false)|type=="boolean") and ((.inflight//false)|type=="boolean") and
   ((.joint_round//0)|type=="number" and floor==. and .>=0)' "$state" >/dev/null
 article="$(jq -c '.article.cursor' "$state")";[[ "$article" != '""' ]] || article=""
 book_cursor="$(jq -c '.book.cursor' "$state")";[[ "$book_cursor" != '""' ]] || book_cursor=""
 article_done="$(jq -r '.article.done' "$state")";book_done="$(jq -r '.book.done' "$state")"
 article_mode="$(jq -er '(.article_mode//"full")|select(.=="full" or .=="affected")' "$state")"
 joint_round="$(jq -r '.joint_round//0' "$state")"
 joint_round_changed="$(jq -r '(.joint_round_changed//false) or (.inflight//false)' "$state")"
 # A crash after a DB commit but before receipt checkpoint can lose the
 # observed progress bit. Conservatively require another full joint round.
fi
checkpoint(){
 local a="$article" b="$book_cursor"
 [[ -n "$a" ]] || a='""'; [[ -n "$b" ]] || b='""'
 jq -n --argjson binding "$binding" --argjson a "$a" --argjson b "$b" \
    --argjson ad "$article_done" --argjson bd "$book_done" --arg mode "$article_mode" \
    --argjson changed "$joint_round_changed" --argjson round "$joint_round" --argjson inflight "$inflight" \
    '{schema:"slr.gwb-recurrent-cursor.v1",binding:$binding,article_mode:$mode,joint_round:$round,joint_round_changed:$changed,inflight:$inflight,article:{cursor:$a,done:$ad},book:{cursor:$b,done:$bd}}' >"$RUN/cursor.tmp"
 mv -f -- "$RUN/cursor.tmp" "$state"
}
# A completed traversal is not a fixed point. An explicitly requested
# new sweep reopens the original PG frontier without resetting the campaign.
case "${SLR_GWB_NEXT_SWEEP:-0}" in
  0) ;;
  1|affected)
    [[ -f "$state" && "$article_done" == true && "$book_done" == true ]] || {
      echo "next sweep requires both prior traversal cursors exhausted" >&2;exit 2;
    }
    article="";book_cursor="";article_done=false;book_done=false
    joint_round_changed=false;joint_round=$((joint_round+1))
    if [[ "$SLR_GWB_NEXT_SWEEP" == affected ]];then article_mode=affected;else article_mode=full;fi;;
  *) echo "invalid next-sweep authorization" >&2;exit 2;;
esac
observe_progress(){
 # Native receipts determine progress; shell only retains traversal state.
 if jq -e '.numeric_progress==true' "$1" >/dev/null;then joint_round_changed=true;fi
 inflight=false
}
restart_joint_if_changed(){
 if [[ "$article_done" == true && "$book_done" == true && "$joint_round_changed" == true ]];then
   # The full original registry is required here: the numeric sparse selector
   # cannot certify absence of formal-only or newly registered source work.
   article="";book_cursor="";article_done=false;book_done=false;article_mode=full
   joint_round_changed=false;joint_round=$((joint_round+1))
 fi
}
restart_joint_if_changed
checkpoint
for ((i=1;i<=STEPS;i++));do
 if [[ "$article_done" == false ]];then
   article_dispatch=dispatch-indexed-recurrent
   if [[ "$article_mode" == affected ]];then article_dispatch=dispatch-indexed-affected-recurrent;fi
   inflight=true;checkpoint
   stage "article-$i" "$DRIVER" "$RUN/scratch" "$article_dispatch" "$C" "$G" "$SLR_GOLDEN_LEAN_HEAD" "$SLR_GOLDEN_LEAN_ROOT" "$article" --commit "${acq[@]}"
   jq -e 'has("next_cursor") and (.next_cursor==null or (.next_cursor|type=="object")) and .global_frontier_complete==false' "$RUN/article-$i.json" >/dev/null
   article="$(jq -c '.next_cursor' "$RUN/article-$i.json")"
   [[ "$article" != null ]] || article_done=true
   observe_progress "$RUN/article-$i.json"
   checkpoint
 fi
 if [[ "$book_done" == false ]];then
   inflight=true;checkpoint
   stage "book-$i" "$DRIVER" "$RUN/scratch" dispatch-registered-source-recurrent "$SLR_GWB_BOOK_CONSUMER" "$rev" "$parser" "$book_cursor" --commit "${acq[@]}"
   jq -e 'has("next_cursor") and (.next_cursor==null or (.next_cursor|type=="object")) and .global_frontier_complete==false' "$RUN/book-$i.json" >/dev/null
   book_cursor="$(jq -c '.next_cursor' "$RUN/book-$i.json")"
   [[ "$book_cursor" != null ]] || book_done=true
   observe_progress "$RUN/book-$i.json"
   checkpoint
 fi
 restart_joint_if_changed
 checkpoint
 [[ "$article_done" != true || "$book_done" != true ]] || break
done
stage scope-after "$DRIVER" "$RUN/scratch" inspect-indexed "$C" "$G"
jq -e --slurpfile b "$RUN/scope-before.json" '.attempted==$b[0].attempted' "$RUN/scope-after.json" >/dev/null
holds=();authority_holds=()
registered_cut=false;numeric_empty_at_cut=false
local_pair_checked=false;source_mp_checked=false;authority_queries_checked=false
# Full reference and MP inverse scans are acceptance observations, not
# prerequisites for each bounded mutation step. Do not repeatedly traverse
# the whole book while the original recurrent cursors are still advancing.
if [[ "$article_done" == true && "$book_done" == true ]];then
# Populate the actual original registered scopes before observing their inverse.
# This uses the existing native producer and never invents a source/consumer.
if [[ -n "${GWB_FAMILY_REF:-}" ]];then
 mkdir -p "$OUT/gwb-local-proof"
 if stage local-pair-check "$DRIVER" "$OUT/gwb-local-proof" jmd-check-gwb-office-pairs "$GWB_FAMILY_REF" "$SLR_GOLDEN_LEAN_HEAD" "$SLR_GOLDEN_LEAN_ROOT" &&
    jq -e --arg f "$GWB_FAMILY_REF" '.schema=="slr.gwb-office-local-check-observation.v1" and .family_ref==$f
      and .local_mathematical_check_passed==true and .all_six_declarations_observed==true
      and .source_current_after_check==true and .authority_authenticated==false and .writes_database==false
      and .proof_payment_created==false and (.consumer_ref|type=="string" and length>0)' "$RUN/local-pair-check.json" >/dev/null;then
   local_pair_checked=true
 else holds+=(local-pair-computation);fi
 cohort=artifacts/gwb/multiview-native/gwb-office-query-candidate-cohort-v1.json
 plan=artifacts/gwb/multiview-native/gwb-product-consumer-plan-v1.json
 if [[ -f "$cohort" && -f "$plan" ]] &&
    jq -e '.schema=="slr.gwb-office-query-candidate-cohort.v1" and ([.views[].edition]|sort)==["en","es","simple"]
      and all(.views[];([.source_revision_ref,.parser_run_ref,.source_sha256]|all(type=="string" and length>0)))' "$cohort" >/dev/null;then
   family_consumer="$(jq -er '.consumer_ref|select(type=="string" and length>0)' "$plan")"
   # The original plan pins the consumer; if the local family read succeeded,
   # also require agreement with its actual retained native coordinates.
   if [[ "$local_pair_checked" == true ]] &&
      ! jq -e --arg c "$family_consumer" '.consumer_ref==$c' "$RUN/local-pair-check.json" >/dev/null;then
     holds+=(foreign-family-mp-consumer)
   else
     source_mp_checked=true
     scope_mp(){
       local tag="$1" consumer="$2" revision="$3" parser="$4" digest="$5"
       if ! stage "$tag-mp-populate" "$DRIVER" "$RUN/scratch" mp-source-panel-indexed "$consumer" "$revision" "$parser" --commit;then
         holds+=("$tag-mp-population");source_mp_checked=false;return
       fi
       if ! stage "$tag-mp-features" "$DRIVER" "$RUN/scratch" mp-audit-source-features-indexed "$consumer" "$revision" "$parser" ||
          ! jq -e --arg c "$consumer" --arg r "$revision" --arg p "$parser" --arg sha "$digest" '
           .schema=="slr.native-mp-source-feature-audit.v1" and .consumer_ref==$c and .source_revision_ref==$r and .parser_run_ref==$p
           and (.source_sha256==$sha or .source_sha256==("sha256:"+$sha)) and .exact_nonempty_original_features_equal==true
           and .expected_rows>0 and .actual_rows==.expected_rows and .missing_rows==0 and .extra_rows==0 and .changed_feature_rows==0
           and .expected_rows_sha256==.actual_rows_sha256 and .retained_inventory_matches==true
           and .shared_read_only_transaction==true and .writes_database==false' "$RUN/$tag-mp-features.json" >/dev/null;then
         holds+=("$tag-mp-feature-inverse");source_mp_checked=false
       fi
     }
     while IFS=if [[ "$lane" == book ]];then consumer="$SLR_GWB_BOOK_CONSUMER";fi
 if ! stage "$lane-mp" "$DRIVER" "$RUN/scratch" mp-audit-indexed "$consumer";then holds+=("$lane-mp-execution");fi
done
for audit in article-mp book-mp;do
 if ! jq -e '.schema=="slr.native-indexed-mp-explicit-audit.v2" and .full_rebuild_reference_checked==true
   and .transpose_support_frequency_scope_hashes_checked==true and (.owner_order|type=="array" and length>0)
   and (.integer_panel.n|type=="number" and .>=2) and (.integer_panel.columns|type=="array" and length>0)
   and .integer_panel.n==(.owner_order|length)
   and .whole_campaign_mp_coverage_paid==false and .candidate_only==true' "$RUN/$audit.json" >/dev/null;then
    holds+=("$audit-nonvacuous-reference")
 fi
done
# Original C04 reference inventory: do not substitute the old numeric
# prefix or regenerate the historical reference from the current database.
reference_dir=artifacts/gwb/c04-prepared-report-20261130
article_ref="$reference_dir/article-batch.json"
article_capsule="$reference_dir/article-capsule-receipt.json"
book_manifest="$reference_dir/book-window-export-manifest.json"
manifest_digest=sha256:d22f7c9445eb15baa565b76962ce17833e5a2ac51a2614a26d0e0ed93bdd40df
article_digest=sha256:0356bb5c3b012505041d8eb74c8029b11edcdc4cb143b247477646e22599442d
if [[ -f "$article_ref" && -f "$article_capsule" ]] &&
 jq -e --arg d "$article_digest" '.original_input_sha256==$d' "$article_capsule" >/dev/null &&
 jq -e '.historical_reports|length>0' "$article_ref" >/dev/null;then
 mapfile -t aargs < <(jq -er '.historical_reports[0].report|[.source_revision_ref,.parser_run_ref,.consumer_ref,.source_sha256][]' "$article_ref")
 if ! stage original-article-reference "$BIN" numeric-pnf-native verify-source-report-reference "${aargs[@]}" "$article_digest" ||
    ! jq -e --arg d "$article_digest" '.schema=="slr.native-source-report-reference.v1" and
      .expected_input_sha256==$d and .actual_input_sha256==$d and .exact_recorded_reference_equal==true
      and .writes_database==false and .semantic_coverage_paid==false' "$RUN/original-article-reference.json" >/dev/null;then
   holds+=(original-article-reference)
 fi
else holds+=(missing-original-article-reference);fi
if [[ -f "$book_manifest" ]] &&
 jq -e --arg d "$manifest_digest" --arg r "$rev" --arg p "$parser" --arg s "$source_sha" --arg c "$SLR_GWB_BOOK_CONSUMER" '
 .manifest_sha256==$d and .manifest.source_revision_ref==$r and .manifest.parser_run_ref==$p
 and .manifest.source_sha256==$s and .manifest.consumer_ref==$c and .manifest.total_parser_job_regions==6730
 and (.manifest.windows|length)==106' "$book_manifest" >/dev/null;then
 # A timeout is an explicit hold. The same CLI supports bounded page checks
 # for diagnosing changed windows; their union is not a common snapshot.
 if ! stage original-book-reference "$BIN" numeric-pnf-native verify-source-report-reference-page "$book_manifest" "$manifest_digest" "$rev" "$parser" "$SLR_GWB_BOOK_CONSUMER" 0 106 ||
    ! jq -e --arg d "$manifest_digest" '.schema=="slr.native-source-report-reference-page.v1"
      and .manifest_sha256==$d and .same_snapshot_full_recorded_reference_equal==true
      and .shared_read_only_transaction==true and .selected_regions==6730 and .matched_windows==106
      and (.observed_windows|length)==106 and .next_ordinal==null and .writes_database==false
      and .semantic_coverage_paid==false' "$RUN/original-book-reference.json" >/dev/null;then
   holds+=(original-book-reference)
 fi
else holds+=(missing-or-foreign-original-book-reference);fi
if [[ -n "${SLR_GWB_PARITY_PUBLICATION:-}" ]];then
 jq -e --arg r "$rev" --arg p "$parser" --arg s "$source_sha" '.schema=="slr.native-source-relation-prefix.v1"
 and .source_revision_ref==$r and .parser_run_ref==$p and .source_sha256==$s and .candidate_only==true and .world_truth_paid==false
 and ([.numeric_run_ref,.document_ref,.snapshot_ref,.packet_sha256,.source_sha256]|all(type=="string" and length>0))' "$SLR_GWB_PARITY_PUBLICATION" >/dev/null
 mapfile -t args < <(jq -r --arg c "$SLR_GWB_BOOK_CONSUMER" '[.source_revision_ref,.parser_run_ref,$c,.numeric_run_ref,.document_ref,.snapshot_ref,.packet_sha256,.source_sha256][]' "$SLR_GWB_PARITY_PUBLICATION")
 if ! stage source-parity "$BIN" numeric-pnf-native source-report-discovery-parity "${args[@]}" ||
    ! jq -e '.same_snapshot_exact_report_parity==true and .source_local_incidence_parity==true and .incidence_count>0
 and .writes_database==false and .semantic_payment_created==false' "$RUN/source-parity.json" >/dev/null;then holds+=(source-parity);fi
else holds+=(missing-original-reference-publication);fi
if [[ -n "${GWB_FAMILY_REF:-}" ]];then
 if [[ "${SLR_GWB_CHECK_AUTHORITY:-0}" == 1 ]];then
   if SLR_NATIVE_EXECUTABLE="$BIN" GWB_QUERY_OUT="$RUN/typed-queries" GWB_TIMEOUT_SECONDS="$LIMIT" bash scripts/run_gwb_query_consumers.sh >"$RUN/typed-queries.log" 2>&1;then
     authority_queries_checked=true
   else authority_holds+=(typed-query-authentication);fi
 else authority_holds+=(authenticated-query-check-deferred);fi
else holds+=(missing-original-positive-family);authority_holds+=(missing-original-positive-family);fi
# This cut is deliberately after reference observations. A no-progress
# sweep is not proof that durable owners are empty at the next observation.
if stage joint-registered-frontier "$DRIVER" "$RUN/scratch" inspect-joint-registered-frontier "$C" "$G" "$SLR_GWB_BOOK_CONSUMER" &&
 jq -e --arg a "$C" --arg g "$G" --arg b "$SLR_GWB_BOOK_CONSUMER" '
   .schema=="slr.joint-registered-frontier-observation.v1" and .article_consumer_ref==$a and
   .book_consumer_ref==$b and .campaign_ref==$g and .observed_owner_cut_consistent==true and
   .shared_read_only_transaction==true and .writes_database==false and .global_frontier_complete==false
   and ([.lanes[].consumer_ref]==[$a,$b]) and (.numeric_queue_empty_at_cut|type=="boolean")
   and all(.lanes[];(.authority_debt|type=="array") and (.pending_numeric|type=="number" and .>=0))
   and (.numeric_queue_empty_at_cut==all(.lanes[];.pending_numeric==0))
   and (.postgres_snapshot|type=="string" and length>0)' "$RUN/joint-registered-frontier.json" >/dev/null;then
 registered_cut=true
 numeric_empty_at_cut="$(jq -r .numeric_queue_empty_at_cut "$RUN/joint-registered-frontier.json")"
 if [[ "$numeric_empty_at_cut" != true ]];then holds+=(registered-numeric-work-remains-at-cut);fi
 if jq -e 'any(.lanes[];.authority_debt|length>0)' "$RUN/joint-registered-frontier.json" >/dev/null;then
   authority_holds+=(registered-authority-debt-remains-at-cut)
 fi
else holds+=(joint-registered-frontier-observation);fi
else
 holds+=(reference-checks-deferred-until-traversal-exhausted)
fi
verify_bins
if [[ "$article_done" != true ]];then holds+=(article-sweep-incomplete);fi
if [[ "$book_done" != true ]];then holds+=(book-sweep-incomplete);fi
printf '%s\n' "${holds[@]}" >"$RUN/holds.txt"
# Nonvacuous recorded source/reference parity and authenticated query checks
# are distinct from semantic closure and from the original Vesper leg.
reference_observed=false
if [[ ${#holds[@]} == 0 ]];then reference_observed=true;fi
holds_json="$(jq -n --args '$ARGS.positional' "${holds[@]}")"
authority_json="$(jq -n --args '$ARGS.positional' "${authority_holds[@]}")"
jq -n --arg head "$SLR_EXPECTED_HEAD" --argjson a "${article:-null}" --argjson b "${book_cursor:-null}" \
 --argjson ad "$article_done" --argjson bd "$book_done" --arg mode "$article_mode" --argjson observed "$reference_observed" --argjson holds "$holds_json" \
 --argjson round "$joint_round" --argjson changed "$joint_round_changed" \
 --argjson cut "$registered_cut" --argjson empty "$numeric_empty_at_cut" \
 --argjson local "$local_pair_checked" --argjson source_mp "$source_mp_checked" --argjson authority "$authority_queries_checked" --argjson authority_holds "$authority_json" \
 '{schema:"slr.gwb-indexed-recurrent-fixture.v1",runtime_head:$head,article_mode:$mode,article_next_cursor:$a,book_next_cursor:$b,
 article_sweep_exhausted:$ad,book_sweep_exhausted:$bd,joint_round:$round,joint_round_changed:$changed,
 joint_no_observed_progress_round:($ad and $bd and ($changed|not)),registered_owner_cut_observed:$cut,
 numeric_queue_empty_at_cut:(if $cut then $empty else null end),consistent_pg_frontier_observed:false,adopted_attempt_count_unchanged:true,
 recorded_reference_checks_and_sweeps_observed:($observed and $authority and ($authority_holds|length==0)),
 computational_reference_checks_and_sweeps_observed:$observed,local_pair_computation_observed:$local,original_scope_mp_inverse_observed:$source_mp,
 authenticated_queries_observed:$authority,authority_holds:$authority_holds,holds:$holds,
 global_frontier_complete:false,full_workload_acceptance_paid:false}' >"$RUN/fixture.json"
cat "$RUN/fixture.json"
printf 'HOLD: bounded GWB fixture only; original integrated GWB + Vesper acceptance remains separate from authority.\n' >&2
exit 3
\t' read -r edition sr pr sh;do
       scope_mp "office-$edition" "$family_consumer" "$sr" "$pr" "$sh"
     done < <(jq -r '.views[]|[.edition,.source_revision_ref,.parser_run_ref,.source_sha256]|@tsv' "$cohort")
     scope_mp original-book "$SLR_GWB_BOOK_CONSUMER" "$rev" "$parser" "$source_sha"
     # Reopen the full family-consumer panel after all three contributions.
     if ! stage office-mp "$DRIVER" "$RUN/scratch" mp-audit-indexed "$family_consumer" ||
        ! jq -e '.schema=="slr.native-indexed-mp-explicit-audit.v2" and .full_rebuild_reference_checked==true
          and .transpose_support_frequency_scope_hashes_checked==true and .integer_panel.n>=2
          and (.integer_panel.columns|type=="array" and length>0) and .integer_panel.n==(.owner_order|length)' "$RUN/office-mp.json" >/dev/null;then
       holds+=(office-mp-nonvacuous-reference);source_mp_checked=false
     fi
   fi
 else holds+=(missing-original-office-mp-coordinates);fi
fi
for lane in article book;do
 consumer="$C";if [[ "$lane" == book ]];then consumer="$SLR_GWB_BOOK_CONSUMER";fi
 if ! stage "$lane-mp" "$DRIVER" "$RUN/scratch" mp-audit-indexed "$consumer";then holds+=("$lane-mp-execution");fi
done
for audit in article-mp book-mp;do
 if ! jq -e '.schema=="slr.native-indexed-mp-explicit-audit.v2" and .full_rebuild_reference_checked==true
   and .transpose_support_frequency_scope_hashes_checked==true and (.owner_order|type=="array" and length>0)
   and (.integer_panel.n|type=="number" and .>=2) and (.integer_panel.columns|type=="array" and length>0)
   and .integer_panel.n==(.owner_order|length)
   and .whole_campaign_mp_coverage_paid==false and .candidate_only==true' "$RUN/$audit.json" >/dev/null;then
    holds+=("$audit-nonvacuous-reference")
 fi
done
# Original C04 reference inventory: do not substitute the old numeric
# prefix or regenerate the historical reference from the current database.
reference_dir=artifacts/gwb/c04-prepared-report-20261130
article_ref="$reference_dir/article-batch.json"
article_capsule="$reference_dir/article-capsule-receipt.json"
book_manifest="$reference_dir/book-window-export-manifest.json"
manifest_digest=sha256:d22f7c9445eb15baa565b76962ce17833e5a2ac51a2614a26d0e0ed93bdd40df
article_digest=sha256:0356bb5c3b012505041d8eb74c8029b11edcdc4cb143b247477646e22599442d
if [[ -f "$article_ref" && -f "$article_capsule" ]] &&
 jq -e --arg d "$article_digest" '.original_input_sha256==$d' "$article_capsule" >/dev/null &&
 jq -e '.historical_reports|length>0' "$article_ref" >/dev/null;then
 mapfile -t aargs < <(jq -er '.historical_reports[0].report|[.source_revision_ref,.parser_run_ref,.consumer_ref,.source_sha256][]' "$article_ref")
 if ! stage original-article-reference "$BIN" numeric-pnf-native verify-source-report-reference "${aargs[@]}" "$article_digest" ||
    ! jq -e --arg d "$article_digest" '.schema=="slr.native-source-report-reference.v1" and
      .expected_input_sha256==$d and .actual_input_sha256==$d and .exact_recorded_reference_equal==true
      and .writes_database==false and .semantic_coverage_paid==false' "$RUN/original-article-reference.json" >/dev/null;then
   holds+=(original-article-reference)
 fi
else holds+=(missing-original-article-reference);fi
if [[ -f "$book_manifest" ]] &&
 jq -e --arg d "$manifest_digest" --arg r "$rev" --arg p "$parser" --arg s "$source_sha" --arg c "$SLR_GWB_BOOK_CONSUMER" '
 .manifest_sha256==$d and .manifest.source_revision_ref==$r and .manifest.parser_run_ref==$p
 and .manifest.source_sha256==$s and .manifest.consumer_ref==$c and .manifest.total_parser_job_regions==6730
 and (.manifest.windows|length)==106' "$book_manifest" >/dev/null;then
 # A timeout is an explicit hold. The same CLI supports bounded page checks
 # for diagnosing changed windows; their union is not a common snapshot.
 if ! stage original-book-reference "$BIN" numeric-pnf-native verify-source-report-reference-page "$book_manifest" "$manifest_digest" "$rev" "$parser" "$SLR_GWB_BOOK_CONSUMER" 0 106 ||
    ! jq -e --arg d "$manifest_digest" '.schema=="slr.native-source-report-reference-page.v1"
      and .manifest_sha256==$d and .same_snapshot_full_recorded_reference_equal==true
      and .shared_read_only_transaction==true and .selected_regions==6730 and .matched_windows==106
      and (.observed_windows|length)==106 and .next_ordinal==null and .writes_database==false
      and .semantic_coverage_paid==false' "$RUN/original-book-reference.json" >/dev/null;then
   holds+=(original-book-reference)
 fi
else holds+=(missing-or-foreign-original-book-reference);fi
if [[ -n "${SLR_GWB_PARITY_PUBLICATION:-}" ]];then
 jq -e --arg r "$rev" --arg p "$parser" --arg s "$source_sha" '.schema=="slr.native-source-relation-prefix.v1"
 and .source_revision_ref==$r and .parser_run_ref==$p and .source_sha256==$s and .candidate_only==true and .world_truth_paid==false
 and ([.numeric_run_ref,.document_ref,.snapshot_ref,.packet_sha256,.source_sha256]|all(type=="string" and length>0))' "$SLR_GWB_PARITY_PUBLICATION" >/dev/null
 mapfile -t args < <(jq -r --arg c "$SLR_GWB_BOOK_CONSUMER" '[.source_revision_ref,.parser_run_ref,$c,.numeric_run_ref,.document_ref,.snapshot_ref,.packet_sha256,.source_sha256][]' "$SLR_GWB_PARITY_PUBLICATION")
 if ! stage source-parity "$BIN" numeric-pnf-native source-report-discovery-parity "${args[@]}" ||
    ! jq -e '.same_snapshot_exact_report_parity==true and .source_local_incidence_parity==true and .incidence_count>0
 and .writes_database==false and .semantic_payment_created==false' "$RUN/source-parity.json" >/dev/null;then holds+=(source-parity);fi
else holds+=(missing-original-reference-publication);fi
if [[ -n "${GWB_FAMILY_REF:-}" ]];then
 if ! SLR_NATIVE_EXECUTABLE="$BIN" GWB_QUERY_OUT="$RUN/typed-queries" GWB_TIMEOUT_SECONDS="$LIMIT" bash scripts/run_gwb_query_consumers.sh >"$RUN/typed-queries.log" 2>&1;then holds+=(typed-query-authentication);fi
else holds+=(missing-original-positive-family);fi
# This cut is deliberately after reference observations. A no-progress
# sweep is not proof that durable owners are empty at the next observation.
if stage joint-registered-frontier "$DRIVER" "$RUN/scratch" inspect-joint-registered-frontier "$C" "$G" "$SLR_GWB_BOOK_CONSUMER" &&
 jq -e --arg a "$C" --arg g "$G" --arg b "$SLR_GWB_BOOK_CONSUMER" '
   .schema=="slr.joint-registered-frontier-observation.v1" and .article_consumer_ref==$a and
   .book_consumer_ref==$b and .campaign_ref==$g and .observed_owner_cut_consistent==true and
   .shared_read_only_transaction==true and .writes_database==false and .global_frontier_complete==false
   and ([.lanes[].consumer_ref]==[$a,$b]) and (.numeric_queue_empty_at_cut|type=="boolean")
   and all(.lanes[];(.authority_debt|type=="array") and (.pending_numeric|type=="number" and .>=0))
   and (.numeric_queue_empty_at_cut==all(.lanes[];.pending_numeric==0))
   and (.postgres_snapshot|type=="string" and length>0)' "$RUN/joint-registered-frontier.json" >/dev/null;then
 registered_cut=true
 numeric_empty_at_cut="$(jq -r .numeric_queue_empty_at_cut "$RUN/joint-registered-frontier.json")"
 if [[ "$numeric_empty_at_cut" != true ]];then holds+=(registered-numeric-work-remains-at-cut);fi
 if jq -e 'any(.lanes[];.authority_debt|length>0)' "$RUN/joint-registered-frontier.json" >/dev/null;then
   holds+=(registered-authority-debt-remains-at-cut)
 fi
else holds+=(joint-registered-frontier-observation);fi
else
 holds+=(reference-checks-deferred-until-traversal-exhausted)
fi
verify_bins
if [[ "$article_done" != true ]];then holds+=(article-sweep-incomplete);fi
if [[ "$book_done" != true ]];then holds+=(book-sweep-incomplete);fi
printf '%s\n' "${holds[@]}" >"$RUN/holds.txt"
# Nonvacuous recorded source/reference parity and authenticated query checks
# are distinct from semantic closure and from the original Vesper leg.
reference_observed=false
if [[ ${#holds[@]} == 0 ]];then reference_observed=true;fi
holds_json="$(jq -n --args '$ARGS.positional' "${holds[@]}")"
jq -n --arg head "$SLR_EXPECTED_HEAD" --argjson a "${article:-null}" --argjson b "${book_cursor:-null}" \
 --argjson ad "$article_done" --argjson bd "$book_done" --arg mode "$article_mode" --argjson observed "$reference_observed" --argjson holds "$holds_json" \
 --argjson round "$joint_round" --argjson changed "$joint_round_changed" \
 --argjson cut "$registered_cut" --argjson empty "$numeric_empty_at_cut" \
 '{schema:"slr.gwb-indexed-recurrent-fixture.v1",runtime_head:$head,article_mode:$mode,article_next_cursor:$a,book_next_cursor:$b,
 article_sweep_exhausted:$ad,book_sweep_exhausted:$bd,joint_round:$round,joint_round_changed:$changed,
 joint_no_observed_progress_round:($ad and $bd and ($changed|not)),registered_owner_cut_observed:$cut,
 numeric_queue_empty_at_cut:(if $cut then $empty else null end),consistent_pg_frontier_observed:false,adopted_attempt_count_unchanged:true,
 recorded_reference_checks_and_sweeps_observed:$observed,holds:$holds,
 global_frontier_complete:false,full_workload_acceptance_paid:false}' >"$RUN/fixture.json"
cat "$RUN/fixture.json"
printf 'HOLD: bounded GWB fixture only; independent issuance, live convergence and reference acceptance must be established.\n' >&2
exit 3

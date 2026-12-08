#!/usr/bin/env bash
# Local shell-only regression; no real native, DB, provider or issuer execution.
set -euo pipefail
fixture="${1:?path to run_gwb_indexed_recurrent_fixture.sh}"
tmp="$(mktemp -d)";trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/checkout/scripts" "$tmp/checkout/artifacts/gwb" "$tmp/bin" "$tmp/golden"
cp "$fixture" "$tmp/checkout/scripts/run_gwb_indexed_recurrent_fixture.sh"
: > "$tmp/checkout/Cargo.lock"
printf '%s\n' '{"source_revision_ref":"book-revision","parser_run_ref":"book-parser","source_sha256":"book-sha"}' > "$tmp/checkout/artifacts/gwb/v8-receipt-inspection.json"
cat > "$tmp/bin/git" <<'MOCK'
#!/usr/bin/env bash
set -eu
head="$SLR_EXPECTED_HEAD"
if [[ "$1" == -C ]];then shift 2;head="$SLR_GOLDEN_LEAN_HEAD";fi
case "$1" in rev-parse) printf '%s\n' "$head";; status) :;; *) exit 42;; esac
MOCK
cat > "$tmp/bin/driver" <<'MOCK'
#!/usr/bin/env bash
set -eu
shift
case "$1" in
 inspect-indexed) jq -nc --arg c "$2" --arg g "$3" '{consumer_ref:$c,campaign_ref:$g,attempted:2221,candidate_only:true,unfinished_acquisition:true}' ;;
 dispatch-indexed-recurrent|dispatch-indexed-affected-recurrent|dispatch-registered-source-recurrent)
   kind="$1"; if [[ "$kind" != dispatch-registered-source-recurrent ]];then cursor="$6";else cursor="$5";fi
   printf '%s:%s\n' "$kind" "$cursor" >> "$MOCK_LOG"
   if [[ "${MOCK_FAIL_BOOK:-0}" == 1 && "$kind" == dispatch-registered-source-recurrent ]];then exit 5;fi
   case "$cursor" in
     '') echo '{"next_cursor":{"n":1},"global_frontier_complete":false}' ;;
     '{"n":1}')
       if [[ "${MOCK_BOOK_LATE_WAKE:-0}" == 1 && "$kind" == dispatch-registered-source-recurrent && ! -e "$MOCK_LOG.late" ]];then
         touch "$MOCK_LOG.late"
         echo '{"next_cursor":null,"numeric_progress":true,"global_frontier_complete":false}'
       elif [[ "${MOCK_NUMERIC_DELTA:-0}" == 1 && "$kind" == dispatch-indexed-recurrent && -e "$MOCK_PAYMENT_MARKER" && ! -e "$MOCK_PAYMENT_MARKER.numeric" ]];then
         touch "$MOCK_PAYMENT_MARKER.numeric"
         echo '{"next_cursor":null,"phase":"numeric","result":{"signed_projection":{"delta":{"changed_numeric_output_rows":1}}},"numeric_progress":true,"global_frontier_complete":false}'
       else echo '{"next_cursor":null,"numeric_progress":false,"global_frontier_complete":false}';fi ;;
     *) exit 43;; esac ;;
 inspect-joint-registered-frontier)
   jq -nc --arg a "$2" --arg g "$3" --arg b "$4" --argjson pending "${MOCK_FRONTIER_PENDING:-0}" '
    {schema:"slr.joint-registered-frontier-observation.v1",article_consumer_ref:$a,campaign_ref:$g,book_consumer_ref:$b,
     lanes:[{consumer_ref:$a,pending_numeric:$pending,authority_debt:[]},{consumer_ref:$b,pending_numeric:0,authority_debt:[]}],
     numeric_queue_empty_at_cut:($pending==0),postgres_snapshot:"mock-only",observed_owner_cut_consistent:true,
     shared_read_only_transaction:true,writes_database:false,global_frontier_complete:false}' ;;
 jmd-check-gwb-office-pairs)
   jq -nc --arg f "$2" '{schema:"slr.gwb-office-local-check-observation.v1",family_ref:$f,consumer_ref:"office",local_mathematical_check_passed:true,all_six_declarations_observed:true,source_current_after_check:true,authority_authenticated:false,writes_database:false,proof_payment_created:false}' ;;
 mp-source-panel-indexed)
   printf 'populate:%s:%s:%s\n' "$2" "$3" "$4" >> "$MOCK_SCOPE_LOG"
   echo '{}' ;;
 mp-audit-source-features-indexed)
   printf 'inverse:%s:%s:%s\n' "$2" "$3" "$4" >> "$MOCK_SCOPE_LOG"
   jq -nc --arg c "$2" --arg r "$3" --arg p "$4" --arg sha "${3%-revision}-sha" '{schema:"slr.native-mp-source-feature-audit.v1",consumer_ref:$c,source_revision_ref:$r,parser_run_ref:$p,source_sha256:$sha,exact_nonempty_original_features_equal:true,expected_rows:2,actual_rows:2,missing_rows:0,extra_rows:0,changed_feature_rows:0,expected_rows_sha256:"same",actual_rows_sha256:"same",retained_inventory_matches:true,shared_read_only_transaction:true,writes_database:false}' ;;
 mp-audit-indexed)
   printf '%s\n' "$2" >> "$MOCK_AUDIT_LOG"
   if [[ "${MOCK_SCOPE_POSITIVE:-0}" == 1 ]];then owners='["a","b"]';columns='["feature"]';elif [[ "$2" == book ]];then owners='[]';columns='[]';else owners='["a","b"]';columns='[]';fi
   jq -nc --argjson owners "$owners" --argjson columns "$columns" '{schema:"slr.native-indexed-mp-explicit-audit.v2",full_rebuild_reference_checked:true,transpose_support_frequency_scope_hashes_checked:true,owner_order:$owners,integer_panel:{n:($owners|length),columns:$columns},whole_campaign_mp_coverage_paid:false,candidate_only:true}' ;;
 *) exit 44;;
esac
MOCK
cat > "$tmp/bin/cli" <<'MOCK'
#!/usr/bin/env bash
set -eu
[[ "$1" == relational-family ]] || exit 45
case "$2" in
 register-gwb-office-pair-demands)
   jq -nc --arg f "$3" --arg h "$4" '{schema:"slr.gwb-office-direct-pair-registration.v1",family_ref:$f,golden_head:$h,registered:[range(6)|{demand_ref:(tostring)}],same_serializable_transaction:true,independent_receipt_issued:false,proof_payment_created:false}' ;;
 inspect-gwb-office-pair-payment-plan)
   issued="${MOCK_ISSUED:-0}";paid=0
   [[ ! -e "$MOCK_PAYMENT_MARKER" ]] || paid=6
   jq -nc --arg f "$3" --arg h "$4" --argjson issued "$issued" --argjson paid "$paid" '{plan:{schema:"slr.gwb-office-pair-payment-plan.v1",family_ref:$f,golden_head:$h,registered_count:6,all_six_independent_receipts_present:($issued==1),held_missing_count:(if $issued==1 then 0 else 6 end),authenticated_paid_count:$paid,pending_count:(if $issued==1 then 6-$paid else 0 end),writes_database:false},plan_sha256:("mock-plan-"+($paid|tostring))}' ;;
 pay-gwb-office-pair-cohort)
   [[ "${MOCK_ISSUED:-0}" == 1 && "$6" == --commit ]] || exit 46
   if [[ -e "$MOCK_PAYMENT_MARKER" ]];then
     [[ "$5" == mock-plan-6 ]] || exit 47
     jq -nc --arg f "$3" '{schema:"slr.gwb-office-guarded-pair-cohort-payment.v1",family_ref:$f,status:"already_paid_current_cohort",all_six_formal_premises_paid:true,writes_database:false,new_payment_count:0,world_truth_paid:false}'
   else
     [[ "$5" == mock-plan-0 ]] || exit 47
     touch "$MOCK_PAYMENT_MARKER"
     jq -nc --arg f "$3" '{schema:"slr.gwb-office-guarded-pair-cohort-payment.v1",family_ref:$f,status:"current_direct_pair_cohort_paid",same_serializable_transaction:true,both_affected_queries_reentered:true,all_six_formal_premises_paid:true,writes_database:true,new_payment_count:6,world_truth_paid:false}'
   fi ;;
 *) exit 45;;
esac
MOCK
chmod +x "$tmp/bin/"*
export PATH="$tmp/bin:$PATH" SLR_EXPECTED_HEAD=runtime-head SLR_GOLDEN_LEAN_HEAD=golden-head SLR_GOLDEN_LEAN_ROOT="$tmp/golden"
export SLR_CONSUMER_REF=wiki SLR_CAMPAIGN_REF=campaign SLR_GWB_BOOK_CONSUMER=book SLR_GWB_STEPS_PER_LANE=1
export SLR_P0_BUILD_RECEIPT="$tmp/build.json" SLR_P0_OUT="$tmp/out" MOCK_LOG="$tmp/dispatch.log"
export MOCK_AUDIT_LOG="$tmp/audits.log"
unset SLR_GWB_PARITY_PUBLICATION GWB_FAMILY_REF SLR_GWB_NEXT_SWEEP SLR_GWB_ADVANCE_AUTHORITY MOCK_NUMERIC_DELTA MOCK_ISSUED
hash(){ sha256sum "$1"|cut -d' ' -f1; }
jq -n --arg h "$SLR_EXPECTED_HEAD" --arg l "$(hash "$tmp/checkout/Cargo.lock")" --arg d "$tmp/bin/driver" --arg b "$tmp/bin/cli" --arg ds "$(hash "$tmp/bin/driver")" --arg bs "$(hash "$tmp/bin/cli")" '{schema:"slr.indexed-p0-local-build.v1",checkout_head:$h,cargo_lock_sha256:$l,offline_locked_build_completed:true,driver_path:$d,cli_path:$b,driver_sha256:$ds,cli_sha256:$bs}' > "$SLR_P0_BUILD_RECEIPT"
run(){ local rc=0;bash "$tmp/checkout/scripts/run_gwb_indexed_recurrent_fixture.sh" "$@" > "$tmp/receipt" 2> "$tmp/log" || rc=$?;return "$rc"; }
expect_hold(){ local rc=0;run "$@" || rc=$?;[[ "$rc" == 3 ]] || { cat "$tmp/log" >&2;echo "unexpected status $rc" >&2;exit 1; }; }
state="$SLR_P0_OUT/gwb-recurrent-cursor.json"
expect_hold --commit
jq -e '.article.cursor.n==1 and .book.cursor.n==1 and .article.done==false and .book.done==false and .article_mode=="full"' "$state" >/dev/null
jq -e '.holds|index("reference-checks-deferred-until-traversal-exhausted")!=null' "$tmp/receipt" >/dev/null
[[ ! -e "$MOCK_AUDIT_LOG" ]]
expect_hold --commit
jq -e '.article.done==true and .book.done==true and .article.cursor==null and .book.cursor==null' "$state" >/dev/null
jq -e '.holds|index("book-mp-nonvacuous-reference")!=null' "$tmp/receipt" >/dev/null
jq -e '.holds|index("article-mp-nonvacuous-reference")!=null' "$tmp/receipt" >/dev/null
[[ "$(wc -l < "$MOCK_LOG")" == 4 ]]
expect_hold --commit
[[ "$(wc -l < "$MOCK_LOG")" == 4 ]]
pin="$(hash "$state")";if run --commit --acquire;then exit 1;fi
[[ "$(hash "$state")" == "$pin" && "$(wc -l < "$MOCK_LOG")" == 4 ]]
# Explicit sparse restart, then ordinary bounded resume must keep that mode.
export SLR_GWB_NEXT_SWEEP=affected
expect_hold --commit
jq -e '.article_mode=="affected" and .article.cursor.n==1 and .book.cursor.n==1' "$state" >/dev/null
pin="$(hash "$state")";if run --commit;then exit 1;fi
[[ "$(hash "$state")" == "$pin" && "$(wc -l < "$MOCK_LOG")" == 6 ]]
unset SLR_GWB_NEXT_SWEEP
expect_hold --commit
jq -e '.article_mode=="affected" and .article.done and .book.done' "$state" >/dev/null
[[ "$(grep -c '^dispatch-indexed-affected-recurrent:' "$MOCK_LOG")" == 2 ]]
[[ "$(grep -c '^dispatch-indexed-recurrent:' "$MOCK_LOG")" == 2 ]]
export SLR_P0_OUT="$tmp/interrupted" MOCK_FAIL_BOOK=1
state="$SLR_P0_OUT/gwb-recurrent-cursor.json"
if run --commit;then exit 1;fi
jq -e '.article.cursor.n==1 and .book.cursor=="" and .inflight==true' "$state" >/dev/null
export MOCK_FAIL_BOOK=0
expect_hold --commit
jq -e '.article.done==true and .book.cursor.n==1' "$state" >/dev/null
expect_hold --commit
jq -e '.article.done==false and .book.done==false and .joint_round==1 and .joint_round_changed==false' "$state" >/dev/null
expect_hold --commit
expect_hold --commit
jq -e '.article.done==true and .book.done==true and .joint_round==1' "$state" >/dev/null
# A book result that lands after article exhaustion must reopen both lanes.
export SLR_P0_OUT="$tmp/late-wake" MOCK_BOOK_LATE_WAKE=1
state="$SLR_P0_OUT/gwb-recurrent-cursor.json"
expect_hold --commit
expect_hold --commit
jq -e '.article.done==false and .book.done==false and .article_mode=="full" and .joint_round==1' "$state" >/dev/null
[[ ! -e "$state.tmp" ]]
expect_hold --commit
expect_hold --commit
jq -e '.article.done and .book.done and .joint_round==1 and (.joint_round_changed|not)' "$state" >/dev/null
jq -e '.joint_no_observed_progress_round and .registered_owner_cut_observed and .numeric_queue_empty_at_cut and (.consistent_pg_frontier_observed|not) and (.global_frontier_complete|not)' "$tmp/receipt" >/dev/null
# Mock a late durable wake despite both persisted traversal cursors being exhausted.
export MOCK_FRONTIER_PENDING=1
expect_hold --commit
jq -e '.registered_owner_cut_observed and (.numeric_queue_empty_at_cut|not) and (.holds|index("registered-numeric-work-remains-at-cut")!=null) and (.global_frontier_complete|not)' "$tmp/receipt" >/dev/null
printf 'PASS: bounded restart, terminal replay, mode refusal, sparse restart, deferred full audits, interrupted lane recovery, late cross-lane wake, nonvacuous MP hold\n'

# Exercise the recovered original-scope loop, not only the missing-family path.
bash -n "$fixture"
export SLR_P0_OUT="$tmp/positive-scopes" MOCK_SCOPE_POSITIVE=1 MOCK_SCOPE_LOG="$tmp/scopes.log"
export GWB_FAMILY_REF=family MOCK_FRONTIER_PENDING=0 MOCK_BOOK_LATE_WAKE=0 SLR_GWB_CHECK_AUTHORITY=0
mkdir -p "$tmp/checkout/artifacts/gwb/multiview-native"
jq -n '{schema:"slr.gwb-office-query-candidate-cohort.v1",views:[("en","es","simple")|{edition:.,source_revision_ref:(.+ "-revision"),parser_run_ref:(.+ "-parser"),source_sha256:(.+ "-sha")}]}' > "$tmp/checkout/artifacts/gwb/multiview-native/gwb-office-query-candidate-cohort-v1.json"
printf '%s\n' '{"consumer_ref":"office"}' > "$tmp/checkout/artifacts/gwb/multiview-native/gwb-product-consumer-plan-v1.json"
expect_hold --commit
[[ ! -e "$MOCK_SCOPE_LOG" ]]
expect_hold --commit
cat > "$tmp/expected-scopes" <<'EXPECTED'
populate:office:en-revision:en-parser
inverse:office:en-revision:en-parser
populate:office:es-revision:es-parser
inverse:office:es-revision:es-parser
populate:office:simple-revision:simple-parser
inverse:office:simple-revision:simple-parser
populate:book:book-revision:book-parser
inverse:book:book-revision:book-parser
EXPECTED
diff -u "$tmp/expected-scopes" "$MOCK_SCOPE_LOG"
jq -e '.local_pair_computation_observed and .original_scope_mp_inverse_observed and (.authenticated_queries_observed|not) and (.authority_holds|index("authenticated-query-check-deferred")!=null) and (.holds|index("authenticated-query-check-deferred")==null) and (.full_workload_acceptance_paid|not)' "$tmp/receipt" >/dev/null
printf 'PASS: original four scopes, native inverse order, independent authority deferral\n'

# Explicit original cohort handoff; missing independent receipts cannot pay.
# Mock-only controls, never an actual authority or numeric receipt.
export SLR_P0_OUT="$tmp/cohort-handoff" MOCK_PAYMENT_MARKER="$tmp/pair-paid" SLR_GWB_ADVANCE_AUTHORITY=1 MOCK_ISSUED=0
export SLR_GWB_STEPS_PER_LANE=8
state="$SLR_P0_OUT/gwb-recurrent-cursor.json"
printf '#!/usr/bin/env bash\nexit 0\n' > "$tmp/checkout/scripts/run_gwb_query_consumers.sh"
expect_hold --commit
[[ ! -e "$MOCK_PAYMENT_MARKER" ]]
jq -e '.article.done and .book.done and .authority_registration_observed and (.numeric_output_delta_observed|not)' "$state" >/dev/null
jq -e '(.independent_pair_receipts_observed|not) and (.guarded_pair_cohort_payment_observed|not) and (.authority_holds|index("independent-pair-cohort-not-ready")!=null)' "$tmp/receipt" >/dev/null
export MOCK_ISSUED=1 MOCK_NUMERIC_DELTA=1
expect_hold --commit
[[ -e "$MOCK_PAYMENT_MARKER" && -e "$MOCK_PAYMENT_MARKER.numeric" ]]
jq -e '.article.done and .book.done and .numeric_output_delta_observed' "$state" >/dev/null
jq -e '.numeric_output_delta_observed and .independent_pair_receipts_observed and .guarded_pair_cohort_payment_observed and (.global_frontier_complete|not) and (.full_workload_acceptance_paid|not)' "$tmp/receipt" >/dev/null
before="$(wc -l < "$MOCK_LOG")"
expect_hold --commit
[[ "$(wc -l < "$MOCK_LOG")" == "$before" ]]
jq -e '.numeric_output_delta_observed and .guarded_pair_cohort_payment_observed' "$tmp/receipt" >/dev/null
# Family substitution is refused before any mutation.
export GWB_FAMILY_REF=foreign
if run --commit;then exit 1;fi
[[ "$(wc -l < "$MOCK_LOG")" == "$before" ]]
printf 'PASS: held independent receipt, guarded payment, late recurrence, retained numeric delta and exact family refusal\n'

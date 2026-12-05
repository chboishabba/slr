#!/usr/bin/env bash
# Host acceptance: existing acquired-world driver, exact original identity scopes,
# independent proof locators, and existing six-workload runner. No proof invention.
set -euo pipefail
# Explicit diagnostic uses the new PG-indexed entrypoint, not the legacy
# comparator. Full production acceptance is still held below.
if [[ "${1:-}" == --diagnostic ]];then
  shift
  exec bash "$(dirname "$0")/run_recursive_p0_indexed_diagnostic.sh" "$@"
fi
# The GWB-only fixture observes the actual retained campaign, not the six-workload gate.
if [[ "${1:-}" == --gwb ]];then
  shift
  exec bash "$(dirname "$0")/run_gwb_indexed_recurrent_fixture.sh" "$@"
fi
# This retained comparator still invokes the legacy article/JMD filesystem
# lifecycle. It must not be mistaken for the indexed production release gate.
# Explicit opt-in preserves historical parity work, never production payment.
if [[ "${SLR_P0_LEGACY_REFERENCE:-0}" != 1 ]];then
  printf '%s\n' 'HOLD: indexed production acceptance is not implemented by this legacy reference runner; explicit SLR_P0_LEGACY_REFERENCE=1 is reference-only.' >&2
  exit 3
fi
printf '%s\n' 'SLR legacy reference only; indexed production acceptance remains unpaid.' >&2
cd "$(dirname "$0")/.."
: "${SLR_EXPECTED_HEAD:?Pin compiled SLR checkout}"
: "${SLR_GOLDEN_LEAN_ROOT:?Golden Lean checkout}"
: "${SLR_GOLDEN_LEAN_HEAD:?Pin golden Lean checkout}"
: "${SLR_WORLD_ROOT:?Initialized recursive campaign}"
: "${SLR_P0_OUT:?Private acceptance output directory}"
[[ "${1:-}" == --commit ]] || exit 2
[[ "${2:-}" == "" || "${2:-}" == --acquisition-only ]] || exit 2
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" ]]
[[ "$(git -C "$SLR_GOLDEN_LEAN_ROOT" rev-parse HEAD)" == "$SLR_GOLDEN_LEAN_HEAD" ]]
[[ -z "$(git status --porcelain --untracked-files=no -- . ':(exclude)Cargo.lock')" ]]
[[ -z "$(git -C "$SLR_GOLDEN_LEAN_ROOT" status --porcelain --untracked-files=no)" ]]
export SLR_NATIVE_MP_VERIFY_FULL=1 SLR_NATIVE_IDENTITY_DELTA=1 SLR_NATIVE_ENVELOPE_VERIFY_FULL=1
DRIVER="${SLR_WORLD_DRIVER:-$PWD/target/debug/examples/recursive_world_campaign}"
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
LIMIT="${SLR_TIMEOUT_SECONDS:-90}"
STEPS="${SLR_P0_MAX_STEPS:-1000}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ && "$STEPS" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=90))
[[ -x "$DRIVER" && -x "$BIN" ]]
umask 077; mkdir -p "$SLR_P0_OUT"; OUT="$(realpath "$SLR_P0_OUT")"
exec 8>"$OUT/acceptance.lock"; flock -n 8 || exit 2
call(){ timeout --kill-after=5s "$LIMIT" "$@"; }
hold(){ printf "HOLD: %s\n" "$*" >&2; printf "%s\n" "$*" >>"$OUT/holds.txt"; }
: >"$OUT/holds.txt"
# Release gates are separate from the single-article production runner.
# Require the original measured workload receipts at this integrated head.
# Do not recompile a source merely to validate a retained receipt.
for variable in SAME_RUN_RECEIPT SMALL_EDIT_RECEIPT SAME_DOMAIN_RECEIPT SLR_P0_EXACT_REPLAY_RECEIPT SLR_P0_PARITY_PUBLICATION SLR_P0_PARITY_CONSUMER;do
  if [[ -z "${!variable:-}" ]];then hold "missing original regression input $variable";fi
done
[[ ! -s "$OUT/holds.txt" ]] || exit 3
for receipt in "$SAME_RUN_RECEIPT" "$SMALL_EDIT_RECEIPT" "$SAME_DOMAIN_RECEIPT" "$SLR_P0_EXACT_REPLAY_RECEIPT";do
  jq -e --arg head "$SLR_EXPECTED_HEAD" '.runtime_head==$head' "$receipt" >/dev/null ||
    hold "foreign runtime head in original performance receipt: $receipt"
done
[[ ! -s "$OUT/holds.txt" ]] || exit 3
call bash scripts/check_scale1_cold_source_baseline.sh --verify-receipt "$SAME_RUN_RECEIPT" >"$OUT/cold-gate.json" ||
  hold "original cold source gate"
TARGET_RATIO=0.1 call bash scripts/check_scale1_same_run_parser_relative.sh --verify-receipt "$SAME_RUN_RECEIPT" >"$OUT/parser-relative-gate.json" ||
  hold "original measured post-parser <= 10% gate"
call bash scripts/check_scale1_source_exact_replay_economy.sh --verify-receipt "$SLR_P0_EXACT_REPLAY_RECEIPT" >"$OUT/exact-replay-gate.json" ||
  hold "original exact replay gate"
MIN_REUSE_HITS=1 call bash scripts/check_scale1_same_domain_new_source.sh --verify-receipt "$SAME_DOMAIN_RECEIPT" >"$OUT/same-domain-gate.json" ||
  hold "original same-domain reuse gate"
SAME_RUN_RECEIPT="$SAME_RUN_RECEIPT" SMALL_EDIT_RECEIPT="$SMALL_EDIT_RECEIPT" SAME_DOMAIN_RECEIPT="$SAME_DOMAIN_RECEIPT" \
  OUTPUT="$OUT/economy-closure.json" call bash scripts/check_scale1_economy_closure.sh >"$OUT/economy-closure.log" ||
  hold "original combined small-edit/economy gate"
[[ ! -s "$OUT/holds.txt" ]] || exit 3
# Reference comparison is explicit, read-only, and uses an already published
# original historical fixture. Never create a full numeric prefix for this gate.
jq -e '.schema=="slr.native-source-relation-prefix.v1" and .candidate_only==true
    and .world_truth_paid==false and
    ([.source_revision_ref,.parser_run_ref,.numeric_run_ref,.document_ref,.snapshot_ref,.packet_sha256,.source_sha256]|
     all(type=="string" and length>0))' "$SLR_P0_PARITY_PUBLICATION" >/dev/null ||
  { hold "foreign historical parity fixture"; exit 3; }
mapfile -t parity_args < <(jq -r --arg c "$SLR_P0_PARITY_CONSUMER" \
  '[.source_revision_ref,.parser_run_ref,$c,.numeric_run_ref,.document_ref,.snapshot_ref,.packet_sha256,.source_sha256][]' \
  "$SLR_P0_PARITY_PUBLICATION")
call "$BIN" numeric-pnf-native source-report-discovery-parity "${parity_args[@]}" >"$OUT/source-report-parity.json" ||
  hold "historical versus direct source report comparator held"
jq -e '.same_snapshot_exact_report_parity==true and .source_local_incidence_parity==true and .incidence_count>0
    and .writes_database==false and .semantic_payment_created==false' "$OUT/source-report-parity.json" >/dev/null ||
  hold "nonvacuous original discovery incidence parity not established"
[[ ! -s "$OUT/holds.txt" ]] || exit 3
if [[ -n "${SLR_P0_ORIGINAL_FRONTIER:-}" ]];then call "$DRIVER" "$SLR_WORLD_ROOT" frontier "$SLR_P0_ORIGINAL_FRONTIER" >"$OUT/frontier.json"; fi
exhausted=0; start=$SECONDS
for ((i=1;i<=STEPS;i++));do
  status=0; bash scripts/run_recursive_article_native.sh --commit >"$OUT/step.json.tmp" 2>>"$OUT/steps.log" || status=$?
  mv "$OUT/step.json.tmp" "$OUT/step.json"
  printf "P0 step=%s/%s elapsed=%ss status=%s\n" "$i" "$STEPS" "$((SECONDS-start))" "$status" >&2
  if [[ "$status" != 0 && "$status" != 3 && "$status" != 4 ]];then hold "recursive worker exit $status"; break; fi
  if [[ "$status" == 4 ]] || jq -e -s 'any(.[]; .stop==true)' "$OUT/step.json" >/dev/null 2>&1;then exhausted=1; break;fi
done
((exhausted==1)) || hold "acquisition budget or step limit not exhausted"
call "$DRIVER" "$SLR_WORLD_ROOT" report >"$OUT/world.json.tmp"; mv "$OUT/world.json.tmp" "$OUT/world.json"
jq -e '.active==null and .report.pending_in_depth==0 and .report.failed_routes==0 and .report.breadth_exhausted==true
  and .completed_native_discovery==.report.attempted_routes
  and (.acquisition_holds|type=="object" and all(.[]; .==0))' "$OUT/world.json" >/dev/null ||
  hold "breadth, original mention continuation, historical upgrade or provider work held"
call "$DRIVER" "$SLR_WORLD_ROOT" gap-audit >"$OUT/gap-audit.json" ||
  hold "original proof-gap route audit unavailable"
if [[ -s "$OUT/gap-audit.json" ]];then
  jq -e '.verified_article_paths>0 and (.verified_reentered_residuals|length)>0 and .proof_payment_created==false' "$OUT/gap-audit.json" >/dev/null ||
    hold "no exercised original proof-gap article route"
fi
# Preserve the original golden gate, but do not serialize it with acquisition.
# A separate bounded replay budget permits restart without reacquisition.
JMD_STEPS="${SLR_P0_MAX_JMD_STEPS:-$STEPS}"
[[ "$JMD_STEPS" =~ ^[1-9][0-9]*$ ]] || exit 2
for ((i=1;i<=JMD_STEPS;i++));do
  status=0; bash scripts/run_recursive_jmd_native.sh --commit >"$OUT/jmd-step.json.tmp" 2>>"$OUT/jmd-steps.log" || status=$?
  mv "$OUT/jmd-step.json.tmp" "$OUT/jmd-step.json"
  printf 'P0 golden replay step=%s/%s status=%s\n' "$i" "$JMD_STEPS" "$status" >&2
  if [[ "$status" == 0 ]];then break;fi
  if [[ "$status" != 3 ]];then hold "golden replay worker exit $status";break;fi
done
call "$DRIVER" "$SLR_WORLD_ROOT" jmd-manifest >"$OUT/jmd-manifest.json" || hold "original JMD manifest export held"
call "$DRIVER" "$SLR_WORLD_ROOT" jmd-audit "$SLR_GOLDEN_LEAN_HEAD" >"$OUT/jmd-audit.json"
jq -e '.inputs>0 and .pending==0 and .held_or_failed==0 and .audited==.inputs' "$OUT/jmd-audit.json" >/dev/null || hold "golden entity replays pending or failed"
count=0
while IFS= read -r -d "" receipt;do
  count=$((count+1))
  jq -e '.persistent_candidate_moments.full_rebuild_reference_checked==true and .name_inventory.full_document_parser_coverage==true
    and .name_inventory.lexical_noun_page_candidates_included==true and .candidate_only==true and .world_truth_paid==false' "$receipt" >/dev/null ||
    hold "missing complete original parser inventory or checked moment reference: $receipt"
done < <(find "$SLR_WORLD_ROOT/articles" -name discovery-reentry.json -print0)
[[ "$count" == "$(jq -er .completed_native_discovery "$OUT/world.json")" ]] || hold "completed discovery receipt count mismatch"
# Acquisition-only is a separately labelled milestone, not full acceptance.
if [[ "${2:-}" == --acquisition-only ]];then
  if [[ -s "$OUT/holds.txt" ]];then cat "$OUT/holds.txt" >&2; exit 3;fi
  printf 'Legacy reference acquisition and geometry comparison complete; indexed production acceptance, semantic licence and six-workload payment outstanding.\n'
  exit 0
fi
if [[ -n "${SLR_P0_IDENTITY_SCOPES:-}" ]];then
  jq -e 'type=="array" and length>0 and all(.[]; (.demand_id|type)=="number" and .demand_id>0 and ([.run,.document,.source_sha,.consumer,.query,.policy]|all(type=="string")))' "$SLR_P0_IDENTITY_SCOPES" >/dev/null
  n=0; while IFS= read -r row;do
    n=$((n+1)); mapfile -t args < <(jq -r '[.run,.document,.source_sha,(.demand_id|tostring),.consumer,.query,.policy][]' <<<"$row")
    call "$BIN" numeric-pnf-native identity-projection-incremental "${args[@]}" >"$OUT/identity-$n-cold.json"
    call "$BIN" numeric-pnf-native identity-projection-incremental "${args[@]}" >"$OUT/identity-$n-warm.json"
    jq -e '.refreshed==0 and .envelope_recomposition.cold_parity==true and .envelope_recomposition.evaluated==0 and .candidate_only==true' "$OUT/identity-$n-warm.json" >/dev/null || hold "identity warm parity $n"
  done < <(jq -c '.[]' "$SLR_P0_IDENTITY_SCOPES")
else hold "missing original identity scope manifest";fi
if [[ -n "${SLR_P0_PROOF_LOCATORS:-}" ]];then
  jq -e 'type=="array" and length>0 and all(.[]; ([.residual,.evidence,.repo,.sha,.path,.thread]|all(type=="string" and length>0)))' "$SLR_P0_PROOF_LOCATORS" >/dev/null
  n=0; while IFS= read -r row;do
    n=$((n+1)); mapfile -t args < <(jq -r '[.residual,.evidence,.repo,.sha,.path,.thread][]' <<<"$row")
    call "$DRIVER" "$SLR_WORLD_ROOT" proof-reopen "${args[@]}" >"$OUT/proof-$n.json"
    if licence="$(jq -er '.guarded_licence.licence_ref' "$OUT/proof-$n.json")";then
      call "$DRIVER" "$SLR_WORLD_ROOT" proof-use "$licence" >"$OUT/proof-$n-use.json"
      jq -e '.current_in_checked_snapshot==true and .permanent_sql_stop_published==false' "$OUT/proof-$n-use.json" >/dev/null || hold "guarded proof not current: $n"
    else hold "independent proof transport/authority held: $n";fi
  done < <(jq -c '.[]' "$SLR_P0_PROOF_LOCATORS")
else hold "missing independently issued proof locators";fi
call "$DRIVER" "$SLR_WORLD_ROOT" proof-wakes >"$OUT/proof-wakes.json"
jq -e '.pending_count==0' "$OUT/proof-wakes.json" >/dev/null || hold "original formal wakes remain pending"
if [[ -n "${SLR_P0_51_QID_TSV:-}" ]];then
  manifest="$(realpath "$SLR_P0_51_QID_TSV")"; mkdir -p "$OUT/jmd-51"
  [[ "$(awk -F "\t" 'NF{print $1}' "$manifest" | sort -u | wc -l)" == 51 ]] || exit 2
  (cd "$SLR_GOLDEN_LEAN_ROOT" && bash scripts/run_jmd_all_properties.sh "$manifest" "$OUT/jmd-51") || hold "51-QID golden runner held or failed"
else hold "missing original pinned 51-QID TSV";fi
export SLR_WORKLOAD_OUT="$OUT/workloads"
bash scripts/run_operator_workload_campaign.sh || hold "six-workload runner held or failed"
call "$DRIVER" "$SLR_WORLD_ROOT" report >"$OUT/world-final.json"
jq -e '.report.open_residual_refs|length==0' "$OUT/world-final.json" >/dev/null || hold "original open residuals remain"
if [[ -s "$OUT/holds.txt" ]];then cat "$OUT/holds.txt" >&2; exit 3;fi
printf "Legacy reference host checks complete; indexed production acceptance remains unpaid. Inspect original kernel and authority receipts separately.\n"

#!/usr/bin/env bash
# Reopen the same native positive family under both distinct typed consumers.
# No issue/payment/semantic inference; evidence locators must be independent.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
BIN="${SLR_NATIVE_EXECUTABLE:-$ROOT/target/debug/sensiblaw}"
LIMIT="${GWB_TIMEOUT_SECONDS:-90}"
OUT="${GWB_QUERY_OUT:-$ROOT/artifacts/gwb/office-query-readback-local}"
: "${GWB_FAMILY_REF:?Exact persisted positive family required}"
plan="$ROOT/artifacts/gwb/multiview-native/gwb-product-consumer-plan-v1.json"
consumer="$(jq -er .consumer_ref "$plan")"
mkdir -p "$OUT"
invoke(){
  local target="$1";shift
  rm -f "$target" "$target.tmp"
  timeout --kill-after=5s "$LIMIT" "$BIN" relational-family "$@" >"$target.tmp" 2>"$target.stderr"
  jq -e 'type=="object"' "$target.tmp" >/dev/null
  mv "$target.tmp" "$target"
}
invoke "$OUT/family.json" inspect "$GWB_FAMILY_REF"
jq -e --arg c "$consumer" '.projection.consumer_ref==$c and
  (.projection.sources|length==3) and (.projection.directed_comparisons|length==6)' "$OUT/family.json" >/dev/null
for lane in year_support day_support;do
  d="$OUT/$lane";mkdir -p "$d"
  q="$(jq -er --arg lane "$lane" '.queries[$lane].query_ref' "$plan")"
  evidence='[]'
  if [[ "$lane" == year_support ]];then f="${GWB_YEAR_EVIDENCE_JSON:-}";else f="${GWB_DAY_EVIDENCE_JSON:-}";fi
  if [[ -n "$f" ]];then
    evidence="$(jq -ce 'if type=="array" then . else error("expected locator array") end' "$f")"
  else
    # No manual locator list is required for already paid exact receipts.
    # An unconsumed independent receipt is reported, not silently admitted.
    invoke "$d/referee-discovery.json" discover-reciprocal-referee-pairs "$GWB_FAMILY_REF" "$q"
    jq -e --arg q "$q" --arg family "$GWB_FAMILY_REF" --arg c "$consumer" '
      .schema=="slr.reciprocal-referee-discovery.v1" and .family_ref==$family and .consumer_ref==$c
      and .query_ref==$q and .pair_count==3 and .shared_read_only_transaction==true
      and .writes_database==false and .world_truth_paid==false and (.paid_locators|type=="array")
      and (.pending_guarded_payment_locators|type=="array")' "$d/referee-discovery.json" >/dev/null
    evidence="$(jq -ce .paid_locators "$d/referee-discovery.json")"
  fi
  printf '%s\n' "$evidence" >"$d/evidence-locators.json"
  invoke "$d/cohort.json" inspect-licensed-view-cohort "$GWB_FAMILY_REF" "$q" "$evidence"
  jq -e --arg q "$q" '.query_ref==$q and .pair_count==3 and (.pairs|length==3)
    and (.world_truth_paid==false) and (.derives_transitive_licences==false)' "$d/cohort.json" >/dev/null
  invoke "$d/capsule.json" inspect-query-context-capsule "$GWB_FAMILY_REF" "$q" "$evidence"
  invoke "$d/capsule-repeat.json" inspect-query-context-capsule "$GWB_FAMILY_REF" "$q" "$evidence"
  cmp "$d/capsule.json" "$d/capsule-repeat.json"
  digest="$(jq -er .capsule_digest "$d/capsule.json")"
  invoke "$d/expanded.json" expand-query-context-capsule "$GWB_FAMILY_REF" "$q" "$evidence" "$digest"
  jq -e --arg d "$digest" --slurpfile c "$d/cohort.json" '.exact_current_replay and
    .capsule_digest==$d and .cohort==$c[0] and (.writes_database==false)' "$d/expanded.json" >/dev/null
  jq '{query_ref,pair_count,authenticated_pair_count,available_pair_count,equal_support_pair_count,
    inconsistent_selector_refs,all_pairs_bounded_signed_support_equal,world_truth_paid}' "$d/cohort.json"
done
# Difference/unavailability is a valid consumer outcome; all-equal is not the
# success criterion for day precision. Require authenticated direct pairs
# separately, and never infer them from the candidate handoff.
if jq -e '.authenticated_pair_count==3 and (.inconsistent_selector_refs|length==0)' "$OUT/year_support/cohort.json" >/dev/null &&
   jq -e '.authenticated_pair_count==3 and (.inconsistent_selector_refs|length==0)' "$OUT/day_support/cohort.json" >/dev/null;then
  echo "Six direct authenticated pairs inspected; bounded signed outputs retained (not global equivalence)."
else
  echo "HOLD: missing or inconsistent independent pair receipts; both query capsules retained."
  exit 3
fi

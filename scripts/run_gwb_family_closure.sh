#!/usr/bin/env bash
# Exact closure campaign. No live acquisition, identity admission or auto-review.
set -euo pipefail
cd "$(dirname "$0")/.."
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
LIMIT="${GWB_TIMEOUT_SECONDS:-180}"
: "${GWB_FAMILY_REF:?Exact persisted family required}"
: "${GWB_CLOSURE_OUT:?Fresh output directory required}"
QUERY="${GWB_QUERY_REF:-query:gwb:recorded-head-root:v1}"
EVIDENCE="${GWB_PAIR_EVIDENCE_JSON:-[]}"
[[ -x "$BIN" ]]
jq -e 'type=="array"' <<<"$EVIDENCE" >/dev/null
[[ "$#" == 0 || ( "$#" == 1 && "$1" == --prepare-reviews ) ]]
mkdir "$GWB_CLOSURE_OUT"
OUT="$(realpath "$GWB_CLOSURE_OUT")"
invoke(){
  local name="$1"; shift
  timeout --kill-after=5s "$LIMIT" "$BIN" relational-family "$@" >"$OUT/$name.tmp" 2> >(tee "$OUT/$name.stderr" >&2)
  jq -e 'type=="object"' "$OUT/$name.tmp" >/dev/null
  mv "$OUT/$name.tmp" "$OUT/$name"
}
invoke family.json inspect "$GWB_FAMILY_REF"
invoke initial-closure.json inspect-family-closure "$GWB_FAMILY_REF" "$QUERY" "$EVIDENCE"
if [[ "${1:-}" == --prepare-reviews ]]; then
  scope="$(jq -er .scope_digest "$OUT/initial-closure.json")"
  invoke prepared-reviews.json prepare-family-closure-reviews "$GWB_FAMILY_REF" "$QUERY" "$EVIDENCE" "$scope" --commit
fi
invoke closure.json inspect-family-closure "$GWB_FAMILY_REF" "$QUERY" "$EVIDENCE"
jq -e --arg family "$GWB_FAMILY_REF" '.family_ref==$family and .candidate_only and
  (.world_truth_paid==false) and (.formal_consumer_equivalence_paid==false) and (.writes_database==false)
  and .all_recorded_residuals_retained and .all_source_occurrences_protected_from_omission
  and (.semantic_omission_count==0)
  and (.residual_occurrence_count==([.review_rows[].orbit.members[]]|length))
  and (.residual_occurrence_count==([.review_rows[].orbit.members[].residual_ref]|unique|length))' "$OUT/closure.json" >/dev/null
invoke name-routes.json inspect-family-name-routes "$GWB_FAMILY_REF" "$QUERY" "$EVIDENCE"
jq -e --slurpfile c "$OUT/closure.json" '.candidate_only and (.writes_database==false)
  and (.provider_acquisition_executed==false) and (.identity_paid==false)
  and (.closure_scope_digest==$c[0].scope_digest)
  and (([.residual_dispositions[].residual_ref]|sort)==([$c[0].review_rows[].orbit.members[].residual_ref]|sort))' "$OUT/name-routes.json" >/dev/null
jq -r '.protected_source_regions[]|select(.source_region!=null)|.selector_ref' "$OUT/closure.json" >"$OUT/selectors.txt"
i=0
while IFS= read -r selector; do
  i=$((i+1))
  invoke "reading-$i.json" inspect-family-protected-reading "$GWB_FAMILY_REF" "$QUERY" "$EVIDENCE" "$selector"
  digest="$(jq -er .binding_digest "$OUT/reading-$i.json")"
  jq -e --slurpfile c "$OUT/closure.json" '.protected_reading|
    .closure_scope_digest==$c[0].scope_digest and .exact_expansion_verified and .all_original_rows_retained
    and (.semantic_omission_count==0) and (.consumer_sufficiency_paid==false)' "$OUT/reading-$i.json" >/dev/null
  invoke "expanded-$i.json" expand-family-protected-reading "$GWB_FAMILY_REF" "$QUERY" "$EVIDENCE" "$selector" "$digest"
  jq -e --slurpfile r "$OUT/reading-$i.json" '.exact_current_replay and .binding_digest==$r[0].binding_digest
    and .protected_reading==$r[0].protected_reading and (.writes_database==false)' "$OUT/expanded-$i.json" >/dev/null
done <"$OUT/selectors.txt"
golden=held_missing_lean_project
if [[ -n "${GWB_LEAN_PROJECT_ROOT:-}" ]]; then
  LEAN="$(realpath "$GWB_LEAN_PROJECT_ROOT")"
  : "${GWB_LEAN_EXPECTED_COMMIT:?Pin actual golden checkout commit}"
  : "${GWB_LEFT_SELECTOR:?Exact left selector required}"
  : "${GWB_RIGHT_SELECTOR:?Exact right selector required}"
  [[ "$(git -C "$LEAN" rev-parse HEAD)" == "$GWB_LEAN_EXPECTED_COMMIT" ]]
  [[ -z "$(git -C "$LEAN" status --porcelain --untracked-files=no)" ]]
  (cd "$LEAN"; timeout --kill-after=5s "$LIMIT" lake build RequestProject.Slr.GwbFamilyClosure) >"$OUT/golden-build.log" 2>&1
  (cd "$LEAN"; timeout --kill-after=5s "$LIMIT" lake env lean --run RequestProject/Slr/GwbFamilyClosureRunner.lean "$OUT/family.json" "$OUT/closure.json" "$GWB_LEFT_SELECTOR" "$GWB_RIGHT_SELECTOR") >"$OUT/golden.json.tmp" 2>"$OUT/golden.stderr"
  jq -e --slurpfile c "$OUT/closure.json" '.exact_recorded_partition_checked and
    (.original_residual_count==$c[0].residual_occurrence_count) and
    (.expanded_residual_count==.original_residual_count) and (.formal_document_equivalence_paid==false)' "$OUT/golden.json.tmp" >/dev/null
  mv "$OUT/golden.json.tmp" "$OUT/golden.json"
  golden=recorded_partition_checked
fi
invoke final-closure.json inspect-family-closure "$GWB_FAMILY_REF" "$QUERY" "$EVIDENCE"
jq -e --slurpfile c "$OUT/closure.json" '.==$c[0]' "$OUT/final-closure.json" >/dev/null
jq -n --arg family "$GWB_FAMILY_REF" --arg query "$QUERY" --arg golden "$golden" --argjson readings "$i" --slurpfile c "$OUT/closure.json" '
  {family_ref:$family,query_ref:$query,recorded_residual_count:$c[0].residual_occurrence_count,
   orbit_count:$c[0].orbit_count,reading_roundtrips:$readings,golden_runner:$golden,
   provider_authorization_paid:false,identity_paid:false,semantic_equivalence_paid:false,
   semantic_omission_count:0,world_truth_paid:false}' >"$OUT/campaign-summary.json"
(cd "$OUT"; sha256sum -- *.json >artifact-digests.txt)
cat "$OUT/campaign-summary.json"

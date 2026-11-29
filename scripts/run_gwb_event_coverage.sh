#!/usr/bin/env bash
# Native full recorded event retrieval, independent of selected office/election.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
BIN="${SLR_NATIVE_EXECUTABLE:-$ROOT/target/debug/sensiblaw}"
OUT="${GWB_EVENT_OUT:-$ROOT/artifacts/gwb/event-coverage-local}"
LIMIT="${GWB_TIMEOUT_SECONDS:-90}"
: "${GWB_INDEXED_RECEIPT:?Use accepted bound English indexed receipt}"
: "${GWB_INVESTIGATION_CONSUMER:?Explicit consumer scope required}"
[[ -x "$BIN" && -s "$GWB_INDEXED_RECEIPT" ]]
mkdir -p "$OUT"
original_book="$ROOT/artifacts/gwb/v8-receipt-inspection.json"
book="${GWB_BOOK_PACKET_RECEIPT:-$original_book}"
jq -e --slurpfile original "$original_book" '.source_revision_ref==$original[0].source_revision_ref and
 .parser_run_ref==$original[0].parser_run_ref and .source_sha256==$original[0].source_sha256' "$book" >/dev/null
run="$(jq -er .numeric_run_ref "$book")"
snapshot="$(jq -er .snapshot_ref "$book")"
packet="$(jq -er .packet_sha256 "$book")"
sha="$(jq -er .source_sha256 "$book")"
jq -e '.qid=="Q207" and .source_observation_checked and (.world_truth_paid==false)
  and .source_sha256=="a88ef63b9c109f0f09c2fc2a266373a9ecaae855104cb0e11c4e6c53d90d3233"' "$GWB_INDEXED_RECEIPT" >/dev/null
# Explicit paged mode preserves legacy artifact contract by default. The
# output directory must be fresh; failed partial writes never replace receipts.
if [[ "${GWB_EVENT_PAGED:-0}" == 1 ]];then
 pages="$OUT/pages"
 [[ ! -e "$pages" ]] || { echo "HOLD: page directory already exists; use fresh GWB_EVENT_OUT" >&2; exit 2; }
 timeout --kill-after=5s "$LIMIT" "$BIN" relational-family publish-heterogeneous-pages \
   "$GWB_INDEXED_RECEIPT" "$GWB_INVESTIGATION_CONSUMER" "$run" "document:sha256:$sha" "$snapshot" "$packet" "$pages" \
   >"$OUT/page-publication.json.tmp" 2> >(tee "$OUT/overlap.stderr" >&2)
 jq -e '.schema=="slr.heterogeneous-overlap-page-publication.v1" and .candidate_only and (.world_truth_paid==false)' "$OUT/page-publication.json.tmp" >/dev/null
 expected="$(jq -er .manifest_sha256 "$OUT/page-publication.json.tmp")"
 actual="$(sha256sum "$pages/manifest.json" | cut -d' ' -f1)"
 [[ "$actual" == "$expected" ]]
 mv "$OUT/page-publication.json.tmp" "$OUT/page-publication.json"
 jq '.summary' "$OUT/page-publication.json" >"$OUT/usability-samples.json.tmp"
 mv "$OUT/usability-samples.json.tmp" "$OUT/usability-samples.json"
 sha256sum "$pages/manifest.json" "$OUT/page-publication.json" "$OUT/usability-samples.json" >"$OUT/artifact-digests.txt"
 echo "Paged recorded event inventory ready; no full overlap JSON required for review."
 exit 0
fi
timeout --kill-after=5s "$LIMIT" "$BIN" relational-family inspect-heterogeneous-source-demands \
  "$GWB_INDEXED_RECEIPT" "$GWB_INVESTIGATION_CONSUMER" "$run" "document:sha256:$sha" "$snapshot" "$packet" \
  >"$OUT/overlap.json.tmp" 2> >(tee "$OUT/overlap.stderr" >&2)
jq -e '.candidate_only and (.world_truth_paid==false) and
  .event_coverage.all_original_members_retained and
  (.event_coverage.whole_source_absence_paid==false)' "$OUT/overlap.json.tmp" >/dev/null
mv "$OUT/overlap.json.tmp" "$OUT/overlap.json"
jq '{left_source,right_source,event_coverage,book_participant_entity_demands,source_name_event_incidence}' "$OUT/overlap.json" >"$OUT/event-coverage.json.tmp"
mv "$OUT/event-coverage.json.tmp" "$OUT/event-coverage.json"
jq '.source_name_demands' "$OUT/overlap.json" >"$OUT/name-demands.json.tmp"
mv "$OUT/name-demands.json.tmp" "$OUT/name-demands.json"
jq '{left_source,right_source,usability_samples}' "$OUT/overlap.json" >"$OUT/usability-samples.json.tmp"
mv "$OUT/usability-samples.json.tmp" "$OUT/usability-samples.json"
sha256sum "$OUT/overlap.json" "$OUT/event-coverage.json" "$OUT/name-demands.json" "$OUT/usability-samples.json" >"$OUT/artifact-digests.txt"
echo "Recorded event coverage and candidate spectral ranking ready. Original inverses in overlap.json; no semantic absence or authority paid."

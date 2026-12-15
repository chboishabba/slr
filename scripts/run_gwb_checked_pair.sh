#!/usr/bin/env bash
# Explicit pair, exact persisted parser and pinned immutable inventory.
# No provider dispatch, identity selection, semantic promotion or auto review.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
BIN="${SLR_NATIVE_EXECUTABLE:-$ROOT/target/debug/sensiblaw}"
LIMIT="${GWB_TIMEOUT_SECONDS:-90}"
: "${GWB_INDEXED_RECEIPT:?Exact DB-bound indexed receipt required}"
: "${GWB_EVENT_PAGES_DIR:?Existing immutable event pages required}"
: "${GWB_EVENT_MANIFEST_SHA256:?Pinned event manifest SHA256 required}"
: "${GWB_WIKI_MEMBER_INDEX:?Explicit wiki occurrence index required}"
: "${GWB_BOOK_MEMBER_INDEX:?Explicit book relation index required}"
: "${GWB_ARTICLE_PARSER_RUN:?Exact persisted article parser run required}"
: "${GWB_CHECKED_PAIR_OUT:?New output directory required}"
AXES="${GWB_CONTEXT_AXES_JSON:-[\"scope\",\"time\",\"modality\",\"quantifier\",\"attribution\",\"ontology\",\"language\"]}"
[[ -x "$BIN" && -s "$GWB_INDEXED_RECEIPT" && -d "$GWB_EVENT_PAGES_DIR" ]]
[[ "$GWB_EVENT_MANIFEST_SHA256" =~ ^[a-f0-9]{64}$ ]]
[[ "$(sha256sum "$GWB_EVENT_PAGES_DIR/manifest.json" | cut -d' ' -f1)" == "$GWB_EVENT_MANIFEST_SHA256" ]]
[[ "$GWB_WIKI_MEMBER_INDEX" =~ ^[0-9]+$ && "$GWB_BOOK_MEMBER_INDEX" =~ ^[0-9]+$ ]]
if [[ "$#" -gt 1 || ( "$#" -eq 1 && "$1" != --commit ) ]]; then
    echo "usage: $0 [--commit]" >&2; exit 2
fi
if [[ "${1:-}" == --commit ]]; then : "${GWB_VIEW_ACCESS_REF:?Explicit access constraint required}"; fi
mkdir "$GWB_CHECKED_PAIR_OUT"
OUT="$(realpath "$GWB_CHECKED_PAIR_OUT")"
pages="$(realpath "$GWB_EVENT_PAGES_DIR")"
receipt="$(realpath "$GWB_INDEXED_RECEIPT")"
invoke(){
    local name="$1";shift
    timeout --kill-after=5s "$LIMIT" "$BIN" relational-family "$@" >"$OUT/$name.tmp" 2> >(tee "$OUT/$name.stderr" >&2)
    jq -e 'type=="object"' "$OUT/$name.tmp" >/dev/null
    mv "$OUT/$name.tmp" "$OUT/$name"
}
invoke request.json prepare-paged-checked-selection-request "$receipt" "$pages" "$GWB_EVENT_MANIFEST_SHA256" \
    "$GWB_WIKI_MEMBER_INDEX" "$GWB_BOOK_MEMBER_INDEX" "$GWB_ARTICLE_PARSER_RUN" "$AXES"
invoke selection.json inspect-paged-heterogeneous-selection "$OUT/request.json" "$pages" "$GWB_EVENT_MANIFEST_SHA256" \
    "$GWB_WIKI_MEMBER_INDEX" "$GWB_BOOK_MEMBER_INDEX"
jq -e '.candidate_only and (.world_truth_paid==false) and (.semantic_alignment_paid==false) and
   (.right_inverse_policy=="checked-original-parser-not-numeric-prefix")' "$OUT/selection.json" >/dev/null
if ! jq -e '.candidate_selector_ready and (.holds|length==0)' "$OUT/selection.json" >/dev/null; then
    jq '{holds,left_checked_discovery,right_checked_discovery}' "$OUT/selection.json"
    echo "HOLD: exact candidate inverse unavailable or ambiguous; no family written." >&2; exit 3
fi
if [[ "${1:-}" != --commit ]]; then
    echo "Checked candidate pair ready for explicit family publication; no DB writes."
    exit 0
fi
selection="$(jq -er .selection_ref "$OUT/selection.json")"
invoke journey.json run-paged-heterogeneous-family "$OUT/request.json" "$pages" "$GWB_EVENT_MANIFEST_SHA256" \
    "$GWB_WIKI_MEMBER_INDEX" "$GWB_BOOK_MEMBER_INDEX" "$GWB_VIEW_ACCESS_REF" "$selection" --commit
jq -e --arg s "$selection" '.selection.selection_ref==$s and .candidate_only and
    (.world_truth_paid==false) and (.provider_acquisition_executed==false) and
    (.family.projection.sources|length==2) and (.family.projection.directed_comparisons|length==2)' "$OUT/journey.json" >/dev/null
family="$(jq -er .family.family_ref "$OUT/journey.json")"
invoke investigation.json inspect-investigation "$family"
jq -e --slurpfile j "$OUT/journey.json" '.==$j[0].investigation' "$OUT/investigation.json" >/dev/null
sha256sum "$OUT/request.json" "$OUT/selection.json" "$OUT/journey.json" "$OUT/investigation.json" >"$OUT/artifact-digests.txt"
echo "Exact checked pair and native family replay complete; acquisition, identity and formal payment remain separate."

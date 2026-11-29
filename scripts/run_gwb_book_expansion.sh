#!/usr/bin/env bash
# Extend immutable book numeric coverage to the last recorded original token.
# Not an assertion that every book sentence was parsed or every event found.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
BIN="${SLR_NATIVE_EXECUTABLE:-$ROOT/target/debug/sensiblaw}"
OUT="${GWB_BOOK_EXPANSION_OUT:-$ROOT/artifacts/gwb/book-expansion-local}"
LIMIT="${GWB_TIMEOUT_SECONDS:-90}"
STEPS="${GWB_BOOK_MAX_STEPS:-32}"
: "${GWB_INVESTIGATION_CONSUMER:?Explicit consumer required}"
[[ "$STEPS" =~ ^[0-9]+$ ]] && ((STEPS>=1&&STEPS<=128))
[[ "${1:-}" == "--commit" ]] || { echo "Explicit --commit required for native book publication"; exit 2; }
mkdir -p "$OUT"
book="$ROOT/artifacts/gwb/v8-receipt-inspection.json"
rev="$(jq -er .source_revision_ref "$book")"
parser="$(jq -er .parser_run_ref "$book")"
sha="$(jq -er .source_sha256 "$book")"
invoke(){
 local f="$1";shift
 timeout --kill-after=5s "$LIMIT" "$BIN" numeric-pnf-native "$@" >"$f.tmp" 2> >(tee "$f.stderr" >&2)
 jq -e 'type=="object"' "$f.tmp" >/dev/null
 mv "$f.tmp" "$f"
}
invoke "$OUT/name-demands.json" source-name-demands "$rev" "$parser" "$GWB_INVESTIGATION_CONSUMER"
invoke "$OUT/reading-view.json" source-region-reading-view "$rev" "$parser" "$GWB_INVESTIGATION_CONSUMER"
invoke "$OUT/terminal.json" last-source-token "$rev" "$parser"
jq -e --arg sha "$sha" '.plan.canonical_source_sha256==$sha and .candidate_only and (.world_truth_paid==false)' "$OUT/terminal.json" >/dev/null
start="$(jq -er .start "$OUT/terminal.json")"
end="$(jq -er .end "$OUT/terminal.json")"
literal="$(jq -er .literal "$OUT/terminal.json")"
ready=0
campaign_started=$SECONDS
previous_remaining=-1
previous_elapsed=0
for ((i=0;i<STEPS;i++));do
 printf '[slr-campaign] checkpoint=%s/%s elapsed=%ss\n' "$((i+1))" "$STEPS" "$((SECONDS-campaign_started))" >&2
 f="$OUT/step-$(printf '%03d' "$i").json"
 invoke "$f" compile-prefix "$rev" "$parser" "$start" 64 --commit
 remaining="$(jq -er .sentence_jobs_remaining "$f")"
 elapsed=$((SECONDS-campaign_started))
 jq -r '"[slr-campaign] committed_slice=\(.sentence_jobs_completed) remaining_registered_jobs=\(.sentence_jobs_remaining) required_scope=\(.required_sentence_refs|length) exact_receipts=\(.exact_parser_sentence_receipts) prior_verified=\(.already_verified_required_refs|length) newly_registered=\(.newly_registered_sentence_refs|length)"' "$f" >&2
 # Registered jobs can increase as bootstrap advances. Do not estimate global
 # ETA from this dynamic queue; only report measured checkpoint contraction.
 if ((previous_remaining>=0 && previous_remaining>remaining && elapsed>previous_elapsed));then
   printf '[slr-campaign] net_queue_contraction=%s jobs/%ss (not global ETA)\n' "$((previous_remaining-remaining))" "$((elapsed-previous_elapsed))" >&2
 fi
 previous_remaining=$remaining
 previous_elapsed=$elapsed
 if jq -e '.sentence_jobs_remaining==0 and .exact_parser_sentence_receipts and
   ([.residuals[]|select(startswith("original_numeric_parser_sentence_bootstrap_pending:"))]|length==0)' "$f" >/dev/null;then ready=1;break;fi
 if jq -e '.sentence_jobs_remaining==0 and (.exact_parser_sentence_receipts|not)' "$f" >/dev/null;then
   echo "HOLD: source jobs are exhausted but exact original parser receipts remain unavailable; stopping without redundant zero-work commits." >&2
   exit 3
 fi
done
if ((ready==0));then echo "HOLD: bounded source extension incomplete; native persisted progress retained.";exit 3;fi
invoke "$OUT/publication.json" publish-relation-prefix "$rev" "$parser" "$start" "$end" "$literal" --commit
run="$(jq -er .numeric_run_ref "$OUT/publication.json")"
doc="$(jq -er .document_ref "$OUT/publication.json")"
snapshot="$(jq -er .snapshot_ref "$OUT/publication.json")"
digest="$(jq -er .packet_sha256 "$OUT/publication.json")"
invoke "$OUT/reopened.json" relation-reopen "$run" "$doc" "$snapshot" "$digest"
jq -e --arg digest "$digest" '.exact_persisted_packet_readback and .packet_sha256==$digest' "$OUT/reopened.json" >/dev/null
sha256sum "$OUT/name-demands.json" "$OUT/reading-view.json" "$OUT/publication.json" "$OUT/reopened.json" >"$OUT/artifact-digests.txt"
if [[ -n "${GWB_INDEXED_RECEIPT:-}" ]];then
 export GWB_BOOK_PACKET_RECEIPT="$OUT/publication.json"
 export GWB_EVENT_OUT="$OUT/event-coverage"
 bash scripts/run_gwb_event_coverage.sh
fi
echo "Extended packet reopened. Original parser coverage and semantic debt remain explicit."

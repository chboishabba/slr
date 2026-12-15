#!/usr/bin/env bash
# Consume an ALREADY independently issued receipt, using only native owners.
# Does not create a demand, issue a receipt, approve review or publish.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SLR_EXPECTED_HEAD:?Pin compiled SLR checkout}"
: "${SLR_WORKLOAD_OUT:?Set fresh private receipt directory}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" ]]
[[ -z "$(git status --porcelain --untracked-files=no)" ]]
[[ $# == 3 && "$3" == --commit ]] || { echo "usage: $0 PAIR_LOCATOR_JSON EXPECTED_PREPAYMENT_WORKBENCH_SHA256 --commit" >&2; exit 2; }
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
[[ -x "$BIN" ]]
PLAN="$PWD/artifacts/operator-workloads/campaign-v1.json"
locator="$(jq -ce 'if (keys|sort)==(["left_selector_ref","right_selector_ref","evidence_ref","repo","sha","path","canonical_thread_id"]|sort) and all(.[];type=="string" and length>0) then . else error("exact locator only") end' "$1")"
expected="$2"
[[ "$expected" =~ ^sha256:[a-f0-9]{64}$ ]]
row="$(jq -ce '.workloads[]|select(.id=="gwb-ghwb")' "$PLAN")"
family="$(jq -er .family_ref <<<"$row")"
query="$(jq -er .query_ref <<<"$row")"
pins="$(jq -ce .source_pins <<<"$row")"
left="$(jq -er .left_selector_ref <<<"$locator")"
right="$(jq -er .right_selector_ref <<<"$locator")"
evidence="$(jq -er .evidence_ref <<<"$locator")"
repo="$(jq -er .repo <<<"$locator")"
sha="$(jq -er .sha <<<"$locator")"
path="$(jq -er .path <<<"$locator")"
thread="$(jq -er .canonical_thread_id <<<"$locator")"
# Exact oriented checked pair, not another query or a source nomination.
[[ "$left" == "selector:native-pnf:sha256:66387ca42038df47c1ab9bdcd4135c20593dcb4d195f955cf01630a057af9f67" ]]
[[ "$right" == "selector:native-pnf:sha256:6fe862930b51824c0810eb07f86d9439d284840385c46019b42c53306cf31585" ]]
[[ "$repo" == "chboishabba/dashi_lean4" && "$path" == "DASHI/output-final_aristotle/RequestProject/Slr/GwbFamilyClosure.lean" ]]
[[ "$query" == "query:gwb:recorded-head-root:v1" ]]
umask 077
mkdir "$SLR_WORKLOAD_OUT"
OUT="$(realpath "$SLR_WORKLOAD_OUT")"
printf '%s\n' "$SLR_EXPECTED_HEAD" >"$OUT/checkout"
sha256sum "$BIN" "$PLAN" >"$OUT/input-digests.txt"
printf '%s\n' "$locator" >"$OUT/locator.json"
printf '%s\n' "$expected" >"$OUT/expected-workbench"
run() {
  local name="$1"; shift
  timeout --kill-after=5s 90 "$BIN" relational-family "$@" >"$OUT/$name.tmp" 2>"$OUT/$name.stderr"
  jq -e 'type=="object"' "$OUT/$name.tmp" >/dev/null
  mv "$OUT/$name.tmp" "$OUT/$name.json"
}
start=$SECONDS
progress() { local n="$1"; local elapsed=$((SECONDS-start)); awk -v d="$n" -v e="$elapsed" 'BEGIN {printf "[gwb-payment] phases=%d/5 elapsed=%ds rate=",d,e; if(e>0)printf "%.3f/s eta=%.1fs\n",d/e,(5-d)*e/d;else print "unknown eta=unknown"}' >&2; }
run before inspect-operator-workload-acceptance "$family" "$query" '[]' "$pins"
jq -e --arg expected "$expected" '.all_source_pins_match and .original_residuals_retained and .workbench.workbench_sha256==$expected and (.nonvacuous_authenticated_pairs|length)==0 and (.held_pairs|length)==1' "$OUT/before.json" >/dev/null
progress 1
# Native receiver validates actual independently stored evidence, current
# family and expected digest, and atomically archives pre-payment state.
run payment pay-guarded-operator-reciprocal-query "$family" "$left" "$right" "$query" "$evidence" "$repo" "$sha" "$path" "$thread" '[]' "$expected" --commit
jq -e --arg expected "$expected" '.schema=="slr.guarded-operator-reciprocal-payment.v1" and .same_serializable_transaction and .checked_pre_payment_workbench_sha256==$expected and .payment.formal_premise_paid and (.world_truth_paid==false)' "$OUT/payment.json" >/dev/null
progress 2
archive="$(jq -er .archive_sha256 "$OUT/payment.json")"
run history reopen-operator-history "$family" "$archive"
jq -e --arg archive "$archive" '.archive_sha256==$archive and .exact_archived_readback and (.historical_authority_reactivated==false)' "$OUT/history.json" >/dev/null
progress 3
run licensed licensed-reciprocal "$family" "$left" "$right" "$query" "$evidence" "$repo" "$sha" "$path" "$thread"
jq -e --arg e "$evidence" '.schema=="slr.authenticated-bounded-reciprocal-query.v1" and .authenticated_formal_premise.evidence_ref==$e and .authenticated_formal_premise.formal_premise_paid and (.world_truth_paid==false)' "$OUT/licensed.json" >/dev/null
progress 4
requests="$(jq -cn --argjson l "$locator" '[$l]')"
run after inspect-operator-workload-acceptance "$family" "$query" "$requests" "$pins"
jq -e '.all_source_pins_match and .original_residuals_retained and (.nonvacuous_authenticated_pairs|length)==1 and (.held_pairs|length)==0 and .declared_slice_ready_for_operator_review and (.publication_authorized==false) and (.full_workload_acceptance_paid==false)' "$OUT/after.json" >/dev/null
jq --argjson evidence "$requests" '(.workloads[]|select(.id=="gwb-ghwb")|.pair_evidence)=$evidence' "$PLAN" >"$OUT/campaign-pinned.json"
progress 5
(cd "$OUT"; sha256sum -- *.json >artifact-digests.txt)
echo "Bounded pair ready for operator review; full workload still held. Campaign manifest: $OUT/campaign-pinned.json"
# A failure after payment must be recovered by native licensed/history
# readback; do not blindly replay mutation with a new expected digest.

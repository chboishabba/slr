#!/usr/bin/env bash
# Local explicitly reviewed lifecycle. No auto-review or formal proof payment.
# Inputs contain an already prepared/reviewed transition and independent evidence.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$#" == 2 && "$2" == --commit ]] || { echo "usage: $0 PLAN_JSON --commit" >&2; exit 2; }
PLAN="$1"
: "${SLR_EXPECTED_HEAD:?Pin checkout}"
: "${SLR_LIFECYCLE_OUT:?Fresh private output directory}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" && -z "$(git status --porcelain --untracked-files=no)" ]]
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
[[ -x "$BIN" ]]
jq -e '.schema=="slr.operator-lifecycle-input.v1" and
 ([.family_ref,.query_ref,.transition_ref,.expected_frontier_sha256,.expected_workbench_sha256,.independent_export_path] | all(.[];type=="string" and length>0)) and
 (.pair_evidence|type=="array") and (.source_pins|type=="object" and length>=2)
 and (.expected_frontier_sha256|test("^sha256:[0-9a-f]{64}$")) and
 (.expected_workbench_sha256|test("^sha256:[0-9a-f]{64}$"))' "$PLAN" >/dev/null
umask 077
mkdir "$SLR_LIFECYCLE_OUT"
OUT="$(realpath "$SLR_LIFECYCLE_OUT")"
get(){ jq -er --arg k "$1" '.[$k]' "$PLAN"; }
family="$(get family_ref)"; query="$(get query_ref)"
transition="$(get transition_ref)"; expected="$(get expected_frontier_sha256)"
workbench="$(get expected_workbench_sha256)"
export_path="$(get independent_export_path)"
evidence="$(jq -c .pair_evidence "$PLAN")"; pins="$(jq -c .source_pins "$PLAN")"
sha256sum "$BIN" "$PLAN" "$export_path" >"$OUT/input-digests.txt"
printf '%s\n' "$SLR_EXPECTED_HEAD" >"$OUT/head"
invoke(){
 local dest="$1"; shift
 local start=$SECONDS
 timeout --kill-after=5s 90 "$BIN" relational-family "$@" >"$OUT/$dest.tmp" 2>"$OUT/$dest.stderr"
 jq -e 'type=="object"' "$OUT/$dest.tmp" >/dev/null
 mv "$OUT/$dest.tmp" "$OUT/$dest"
 printf '[operator-lifecycle] %s complete elapsed=%ds\n' "$dest" "$((SECONDS-start))" >&2
}
invoke pre.json inspect-operator-workload-acceptance "$family" "$query" "$evidence" "$pins"
jq -e --arg d "$workbench" '.declared_slice_ready_for_operator_review and .workbench.workbench_sha256==$d' "$OUT/pre.json" >/dev/null
invoke protection.json verify-operator-formal-export "$family" "$export_path"
jq -e --slurpfile pre "$OUT/pre.json" '.exact_formal_owner_rows_match and
 .protection_sha256==$pre[0].workbench.workbench.protected_inventory.protection_sha256' "$OUT/protection.json" >/dev/null
invoke frontier.json inspect-family-publication-frontier "$transition"
jq -e --arg f "$family" --arg d "$expected" '.frontier_sha256==$d and
 .frontier.transition.old_family_ref==$f and .frontier.old_family.superseded_by==null and
 .frontier.new_family.superseded_by==null' "$OUT/frontier.json" >/dev/null
child="$(jq -er .frontier.transition.new_family_ref "$OUT/frontier.json")"
# Save exact prestate. Guarded archive refuses a changed workbench.
invoke archive.json archive-operator-workbench "$family" "$query" "$evidence" "$workbench" --commit
digest="$(jq -er .archive_sha256 "$OUT/archive.json")"
invoke before-history.json reopen-operator-history "$family" "$digest"
jq -e --slurpfile pre "$OUT/pre.json" '.exact_archived_readback and .archive.operator_workbench==$pre[0].workbench and (.promotion_authorized==false)' "$OUT/before-history.json" >/dev/null
# Stale digest must refuse without changing the frontier. No auto-review:
# an unaccepted transition also refuses and the actual publication below fails.
wrong="sha256:$(printf '%064d' 0)"
[[ "$wrong" != "$expected" ]]
rc=0
timeout --kill-after=5s 90 "$BIN" relational-family publish-guarded-family-revision "$transition" "$wrong" --commit >"$OUT/stale.stdout" 2>"$OUT/stale.stderr" || rc=$?
[[ "$rc" != 0 && "$rc" != 124 && "$rc" != 137 && ! -s "$OUT/stale.stdout" ]]
invoke frontier-repeat.json inspect-family-publication-frontier "$transition"
cmp "$OUT/frontier.json" "$OUT/frontier-repeat.json"
sha256sum -c "$OUT/input-digests.txt" >/dev/null
invoke published.json publish-guarded-family-revision "$transition" "$expected" --commit
invoke after-history.json reopen-operator-history "$family" "$digest"
cmp "$OUT/before-history.json" "$OUT/after-history.json"
invoke current-child.json inspect "$child"
invoke retired-parent.json inspect "$family"
jq -e --arg child "$child" '.superseded_by==$child' "$OUT/retired-parent.json" >/dev/null
jq -e --arg child "$child" '.family_ref==$child and .superseded_by==null' "$OUT/current-child.json" >/dev/null
# Archive readback size is an actual JSON byte count, not PG/TOAST savings.
jq -n --arg family "$family" --arg child "$child" --arg archive "$digest" --argjson bytes "$(wc -c <"$OUT/after-history.json")" \
 '{schema:"slr.operator-lifecycle-acceptance.v1",parent:$family,child:$child,archive_sha256:$archive,
  exact_historical_reopen_after_revision:true,stale_publication_refused:true,
  original_family_successor_observed:true,archive_readback_json_bytes:$bytes,
  independent_export_authentication_paid:false,global_protection_inventory_complete:false,
  full_workload_acceptance_paid:false,world_truth_paid:false}' >"$OUT/summary.json"
(cd "$OUT"; sha256sum -- *.json >artifact-digests.txt)
cat "$OUT/summary.json"

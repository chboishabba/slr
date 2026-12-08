#!/usr/bin/env bash
# Orchestration only: native Rust owns all source/authority and receipt checks.
# No live acquisition, fabricated proof, automated review or publication.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SLR_EXPECTED_HEAD:?Pin compiled SLR checkout}"
: "${SLR_WORKLOAD_OUT:?Set private output directory}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" ]]
[[ -z "$(git status --porcelain --untracked-files=no)" ]]
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
[[ -x "$BIN" ]]
PLAN="${SLR_WORKLOAD_PLAN:-$PWD/artifacts/operator-workloads/campaign-v1.json}"
umask 077
mkdir -p "$SLR_WORKLOAD_OUT"
OUT="$(realpath "$SLR_WORKLOAD_OUT")"
jq -e '.schema=="slr.operator-workload-campaign.v1" and
  ([.workloads[].id]|sort)==(["gwb-ghwb","epstein","woogaroo","missing-deceased-scientists","australian-corruption","glj"]|sort)' "$PLAN" >/dev/null
scope="$( { printf '%s\n' "$SLR_EXPECTED_HEAD"; sha256sum "$BIN" "$PLAN"; } | sha256sum | cut -d' ' -f1)"
if [[ -e "$OUT/scope" ]];then
  [[ "$(cat "$OUT/scope")" == "$scope" ]] || { echo "HOLD: checkpoint scope changed" >&2; exit 3; }
else printf '%s\n' "$scope" >"$OUT/scope"; fi
start=$SECONDS
done_count=0
holds=0
while IFS= read -r row;do
  id="$(jq -er .id <<<"$row")"
  dest="$OUT/$id.json"
  # A checkpoint is a retained prior observation, never a fresh live pass.
  # Re-execute each native read to establish current state on resumed runs.
  status=0
  if [[ "$(jq -r .family_ref <<<"$row")" == null ]];then
    jq -n --argjson row "$row" '{workload:$row.id,status:"held_missing_native_source_binding",donors:$row.donors,remaining:$row.remaining,executed:false}' >"$dest.tmp"
    status=3
  else
    family="$(jq -er .family_ref <<<"$row")"
    query="$(jq -er .query_ref <<<"$row")"
    evidence="$(jq -ce .pair_evidence <<<"$row")"
    pins="$(jq -ce .source_pins <<<"$row")"
    rc=0
    timeout --kill-after=5s 90 "$BIN" relational-family inspect-operator-workload-acceptance "$family" "$query" "$evidence" "$pins" >"$dest.native.tmp" 2>"$OUT/$id.stderr" || rc=$?
    if [[ "$rc" == 0 ]] && jq -e --arg f "$family" --arg q "$query" '.schema=="slr.operator-workload-acceptance.v1" and .family_ref==$f and .query_ref==$q and .all_source_pins_match and (.writes_database==false) and (.publication_authorized==false)' "$dest.native.tmp" >/dev/null;then
      mv "$dest.native.tmp" "$OUT/$id.native.json"
      jq -n --arg id "$id" --slurpfile r "$OUT/$id.native.json" '{workload:$id,status:(if $r[0].declared_slice_ready_for_operator_review then "bounded_slice_ready_for_review" else "held_missing_slice_obligation" end),executed:true,full_workload_acceptance_paid:false}' >"$dest.tmp"
      jq -e .declared_slice_ready_for_operator_review "$OUT/$id.native.json" >/dev/null || status=3
    else
      jq -n --arg id "$id" --argjson rc "$rc" '{workload:$id,status:"held_native_readback_failed",exit_code:$rc,executed:true,full_workload_acceptance_paid:false}' >"$dest.tmp"
      status=3
    fi
  fi
  mv "$dest.tmp" "$dest"
  [[ "$status" == 0 ]] || holds=$((holds+1))
  done_count=$((done_count+1))
  elapsed=$((SECONDS-start))
  awk -v d="$done_count" -v e="$elapsed" 'BEGIN {printf "[operator-campaign] cases=%d/6 elapsed=%ds rate=",d,e; if(e>0)printf "%.3f/s eta=%.1fs\n",d/e,(6-d)*e/d;else print "unknown eta=unknown"}' >&2
done < <(jq -c '.workloads[]' "$PLAN")
jq -s '{schema:"slr.operator-campaign-summary.v1",cases:.,full_workload_acceptance_paid:false,publication_authorized:false}' "$OUT/gwb-ghwb.json" "$OUT/epstein.json" "$OUT/woogaroo.json" "$OUT/missing-deceased-scientists.json" "$OUT/australian-corruption.json" "$OUT/glj.json" >"$OUT/summary.json.tmp"
mv "$OUT/summary.json.tmp" "$OUT/summary.json"
(cd "$OUT"; sha256sum -- *.json >artifact-digests.txt)
cat "$OUT/summary.json"
# This read-only phase cannot claim full product acceptance even if all slices are ready.
exit 3

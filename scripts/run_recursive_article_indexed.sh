#!/usr/bin/env bash
# Guarded native indexed runner. Original source/PNF parser owners retained.
# Selection pin and rendered artifacts are evidence/recovery inputs, not a
# mutable graph ledger. A held operation never silently moves to another pin.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SLR_WORLD_ROOT:?original/adopted campaign artifact root}"
: "${SLR_CAMPAIGN_REF:?exact adopted PG campaign}"
: "${SLR_CONSUMER_REF:?exact adopted PG consumer}"
: "${SLR_PARSER_VERSION:?}"
: "${SLR_PARSER_MODEL:?}"
: "${SLR_PARSER_CONFIG_JSON:?}"
DRIVER="${SLR_WORLD_DRIVER:-$PWD/target/debug/examples/recursive_world_campaign}"
WORKER="${SLR_NATIVE_WORKER:-$PWD/target/debug/examples/scale1_long_document}"
LIMIT="${SLR_TIMEOUT_SECONDS:-90}"
BATCH_SIZE="${SLR_PARSER_BATCH_SIZE:-16}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=90))
[[ "$BATCH_SIZE" =~ ^[1-9][0-9]*$ ]] && ((BATCH_SIZE<=256))
[[ "${1:-}" == --commit && -x "$DRIVER" && -x "$WORKER" ]] || exit 2
root="$(realpath "$SLR_WORLD_ROOT")"
exec 9>"$root/runner.lock"
flock -n 9 || exit 2
# Default per-command wall telemetry retained in stderr and a separate
# append-only operator log. No database or source inventory restoration.
# Checkout head is NOT proof of the invoked binary build identity.
checkout_head="$(git rev-parse HEAD)"
metrics="$root/indexed-runtime-metrics.log"
call(){
  local executable="$1" operation status=0 elapsed
  if [[ "$executable" == "$DRIVER" ]];then operation="$3";else operation="$2";fi
  if [[ "${SLR_METRICS:-1}" == 0 ]];then
    timeout --kill-after=5s "$LIMIT" "$@";return
  fi
  local start="$SECONDS"
  timeout --kill-after=5s "$LIMIT" "$@" 2> >(while IFS= read -r line || [[ -n "$line" ]];do
    printf '%s\n' "$line" >&2 || :
    case "$line" in
      '[slr-metrics]'*|'[slr-pg-metrics]'*|'[slr-stage-metrics]'*) printf '%s\n' "$line" >>"$metrics" || :;;
    esac
  done) || status=$?
  elapsed=$((SECONDS-start))
  printf '[slr-runner-metrics] checkout_head=%s operation=%s exit=%s elapsed_seconds_coarse=%s\n' "$checkout_head" "$operation" "$status" "$elapsed" >&2
  printf '[slr-runner-metrics] checkout_head=%s operation=%s exit=%s elapsed_seconds_coarse=%s\n' "$checkout_head" "$operation" "$status" "$elapsed" >>"$metrics" || :
  return "$status"
}
driver(){ call "$DRIVER" "$root" "$@"; }
# A pin is immutable archived selection evidence. The PG reservation/outcome,
# not this pointer, decides whether provider I/O or publication is required.
pointer="$root/indexed-active-pin"
tmp="$root/indexed-operation.json.tmp"
# The ordinary source lane publishes retained source geometry before discovery.
# Explicit deferred retrieval remains separately bounded; no exhaustive drain.
STREAM_SECONDS="${SLR_RETRIEVAL_STREAM_SECONDS:-60}"
STREAM_STEPS="${SLR_RETRIEVAL_STREAM_STEPS:-128}"
[[ "$STREAM_SECONDS" =~ ^[0-9]+$ && "$STREAM_STEPS" =~ ^[0-9]+$ ]]
((STREAM_SECONDS>=30 && STREAM_SECONDS<=75 && STREAM_SECONDS+5<=LIMIT && STREAM_STEPS>=1 && STREAM_STEPS<=1024))
driver publish-indexed-active-source "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" --commit >"$tmp"
if jq -e '.workset_present==true' "$tmp" >/dev/null;then
  jq -e '.source_publication_paid==true and .discovery_workset_retained==true and .provider_called==false and .candidate_only==true' "$tmp" >/dev/null
  cat "$tmp";rm -f "$pointer";exit 3
fi
jq -e '.workset_present==false' "$tmp" >/dev/null
# Always recover from PG; a stale/missing active pointer cannot select work.
driver recover-indexed "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" >"$tmp"
if jq -e '.unfinished==false' "$tmp" >/dev/null;then
  driver plan-indexed-pg "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" --commit >"$tmp"
  if jq -e '.held!=null' "$tmp" >/dev/null;then cat "$tmp";exit 4;fi
  if jq -e '.stop==true' "$tmp" >/dev/null;then cat "$tmp";exit 0;fi
fi
pin="$(jq -er '.pin' "$tmp")"
printf '%s\n' "$pin" >"$pointer.tmp"
mv "$pointer.tmp" "$pointer"
jq -e --arg c "$SLR_CAMPAIGN_REF" --arg u "$SLR_CONSUMER_REF" '.campaign_ref==$c and .consumer_ref==$u' "$pin" >/dev/null
id="$(jq -er '.selection_ref' "$pin")"
[[ "$id" =~ ^[a-f0-9]{64}$ ]]
dir="$root/indexed-articles/$id"
mkdir -p "$dir"
driver next-indexed "$pin" --acquire >"$tmp"
if ! jq -e '.acquired==true' "$tmp" >/dev/null;then
  cat "$tmp"
  jq -e '.acquired==false and .acquisition.outcome_ref!=null' "$tmp" >/dev/null
  rm "$pointer";exit 3
fi
# Reopen authoritative published step before trusting a local receipt.
driver render-indexed "$pin" "$dir" --acquire >"$dir/render-status.json.tmp"
mv "$dir/render-status.json.tmp" "$dir/render-status.json"
if jq -e '.published==true and .candidate_only==true' "$dir/render-status.json" >/dev/null;then
  cat "$dir/render-status.json";rm "$pointer";exit 3
fi
jq -e '.render_ready==true and .candidate_only==true' "$dir/render-status.json" >/dev/null
historical="$(jq -er '.historical_continuation // false | tostring' "$dir/render-status.json")"
if [[ "$historical" == true || ! -s "$dir/prepared.json" ]];then
  driver prepare-indexed "$pin" "$dir/render.html" spacy "$SLR_PARSER_VERSION" "$SLR_PARSER_MODEL" "$SLR_PARSER_CONFIG_JSON" --commit >"$dir/prepared.json.tmp"
  mv "$dir/prepared.json.tmp" "$dir/prepared.json"
fi
jq -e --arg v "$SLR_PARSER_VERSION" --arg m "$SLR_PARSER_MODEL" --arg c "$SLR_PARSER_CONFIG_JSON" \
  --slurpfile r "$dir/render-status.json" '.parser_identity=={parser:"spacy",version:$v,model:$m,config:$c}
    and .acquisition_operation_ref==$r[0].operation_ref and .render_sha256==$r[0].html_sha256' "$dir/prepared.json" >/dev/null
rev="$(jq -er '.source_revision_ref' "$dir/prepared.json")"
parser="$(jq -er '.parser_run_ref' "$dir/prepared.json")"
if [[ "$historical" == true ]];then
  # An adopted historical parser product must reopen strictly. Never
  # invoke repair or parser workers just because local exports disappeared.
  call "$WORKER" reopen-warm "$parser" >"$dir/final.json.tmp"
  jq -e --arg p "$parser" --arg r "$rev" '.schema=="slr.strict-warm-reopen.v1"
    and .parser_run_ref==$p and .source_revision_ref==$r and .strict_read_only_transaction==true
    and .repair_invoked==false and .candidate_pnf_reopen_complete==true' "$dir/final.json.tmp" >/dev/null
  mv "$dir/final.json.tmp" "$dir/final.json"
elif [[ ! -s "$dir/final.json" ]];then
  call "$WORKER" status "$parser" >"$dir/worker-status.json.tmp"
  mv "$dir/worker-status.json.tmp" "$dir/worker-status.json"
  if ! jq -e --arg p "$parser" '.parser_run_ref==$p and .queued==0 and .leased==0 and .unattempted_semantic_regions==0' "$dir/worker-status.json" >/dev/null;then
    : "${SLR_PARSER_SCRIPT:?existing parser observation adapter for missing jobs}"
    call "$WORKER" worker "$parser" worker:recursive-indexed "$BATCH_SIZE" "$SLR_PARSER_SCRIPT" >"$dir/worker.json.tmp"
    jq -e --arg p "$parser" '.parser_run_ref==$p and ([.queued,.leased,.unattempted_semantic_regions]|all(type=="number" and .>=0))' "$dir/worker.json.tmp" >/dev/null
    mv "$dir/worker.json.tmp" "$dir/worker.json"
    if ! jq -e '.queued==0 and .leased==0 and .unattempted_semantic_regions==0' "$dir/worker.json" >/dev/null;then cat "$dir/worker.json";exit 3;fi
  fi
  call "$WORKER" finalize "$parser" >"$dir/final.json.tmp"
  jq -e --arg p "$parser" --arg r "$rev" '.parser_run_ref==$p and .source_revision_ref==$r and .canonical_bytes_reload_identically and .every_region_reloaded and .candidate_pnf_reopen_complete and .candidate_only==true and .creates_semantic_authority==false' "$dir/final.json.tmp" >/dev/null
  mv "$dir/final.json.tmp" "$dir/final.json"
fi
lang="$(jq -er '.projection.site | sub("\\.wikipedia\\.org$";"")' "$dir/prepared.json")"
# Cached finalizer receipt remains a coordinate guard, not a payment.
jq -e --arg p "$parser" --arg r "$rev" '.parser_run_ref==$p and .source_revision_ref==$r and .canonical_bytes_reload_identically and .every_region_reloaded and .candidate_pnf_reopen_complete and .candidate_only==true and .creates_semantic_authority==false' "$dir/final.json" >/dev/null
# Initialize the complete original demand inventory without external acquisition.
driver initialize-indexed-retrieval "$pin" "$dir/prepared.json" "$dir/render.html" "$lang" --commit >"$tmp"
jq -e '.workset_present==true and .initialization_only==true and .provider_called==false' "$tmp" >/dev/null
driver publish-indexed-active-source "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" --commit >"$dir/published.json.tmp"
jq -e '.source_publication_paid==true and .discovery_workset_retained==true and .provider_called==false and .candidate_only==true' "$dir/published.json.tmp" >/dev/null
mv "$dir/published.json.tmp" "$dir/published.json"
cat "$dir/published.json"
rm -f "$pointer"
# Source publication is not discovery or reasoning completion.
exit 3

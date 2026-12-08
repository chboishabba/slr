#!/usr/bin/env bash
# Existing source-open + original parser worker/finalizer. No network access,
# invented licence, source interpretation, review or publication.
set -euo pipefail
[[ "$#" == 1 && "$1" == --commit ]] || { echo "explicit --commit required" >&2; exit 2; }
cd "$(dirname "$0")/.."
: "${SLR_EXPECTED_HEAD:?Pin compiled checkout}"
: "${SLR_SOURCE_INPUTS:?Local governed source binding JSON}"
: "${SLR_SOURCE_OUT:?Private checkpoint directory}"
: "${SLR_ARCHIVE_ROOT:?Existing private raw archive root}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" && -z "$(git status --porcelain --untracked-files=no)" ]]
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
WORKER="${SLR_SCALE1_EXECUTABLE:-$PWD/target/debug/examples/scale1_long_document}"
PARSER="${SLR_PARSER_SCRIPT:-$PWD/scripts/scale1_spacy_json_parser.py}"
[[ -x "$BIN" && -x "$WORKER" && -f "$PARSER" && -d "$SLR_ARCHIVE_ROOT" ]]
umask 077
mkdir -p "$SLR_SOURCE_OUT"
OUT="$(realpath "$SLR_SOURCE_OUT")"
archive="$(realpath "$SLR_ARCHIVE_ROOT")"
REG=artifacts/operator-workloads/source-locator-frontier-v1.json
jq -e 'type=="array" and length>0 and length<=1000 and
  (map(.workload+"/"+.source_key)|unique|length)==length and
  all(.[]; ([.workload,.source_key,.locator,.local_path,.raw_sha256,.format,.source_ref,.provider_ref,.acquisition_receipt_ref,.source_family,.parser_version,.model_ref,.access_constraint_ref] | all(.[];type=="string" and length>0 and (contains("\u0000")|not))) and
    (.workload|test("^[a-z0-9-]+$")) and (.source_key|test("^[A-Za-z0-9_-]+$")) and
    (.raw_sha256|test("^sha256:[0-9a-f]{64}$")) and (.parser_config|type=="object"))' "$SLR_SOURCE_INPUTS" >/dev/null
scope="$( { printf '%s\n%s\n' "$SLR_EXPECTED_HEAD" "$archive"; sha256sum "$BIN" "$WORKER" "$PARSER" "$REG" "$SLR_SOURCE_INPUTS"; } | sha256sum | cut -d' ' -f1)"
if [[ -f "$OUT/scope" ]];then [[ "$(cat "$OUT/scope")" == "$scope" ]];else printf '%s\n' "$scope" >"$OUT/scope";fi
invoke(){
  local dest="$1"; shift
  timeout --kill-after=5s 90 "$@" >"$dest.tmp" 2>"$dest.stderr" || return $?
  jq -e 'type=="object"' "$dest.tmp" >/dev/null || return 1
  mv "$dest.tmp" "$dest"
}
start=$SECONDS
done_count=0
holds=0
total="$(jq length "$SLR_SOURCE_INPUTS")"
while IFS= read -r row;do
  lane="$(jq -er .workload <<<"$row")"; key="$(jq -er .source_key <<<"$row")"
  d="$OUT/$lane/$key"; mkdir -p "$d"
  status=ready_for_explicit_selection
  # Only explicit recorded registry coordinates. A locator does not pay access.
  if ! jq -e --argjson r "$row" 'any(.lanes[]; .workload==$r.workload and any(.locators[]; .source_key==$r.source_key and .locator==$r.locator))' "$REG" >/dev/null;then
    status=held_unknown_locator
  else
    get(){ jq -er --arg k "$1" '.[$k]' <<<"$row"; }
    localfile="$(get local_path)"
    raw="$(get raw_sha256)"
    if [[ ! -f "$localfile" || "sha256:$(sha256sum "$localfile" | cut -d' ' -f1)" != "$raw" ]];then
      status=held_original_bytes
    elif ! invoke "$d/prepare.json" "$BIN" source-open prepare-archived-pinned "$(get format)" "$localfile" "$archive" "$(get source_ref)" "$(get provider_ref)" "$(get acquisition_receipt_ref)" "$(get source_family)" spacy "$(get parser_version)" "$(get model_ref)" "$(jq -c .parser_config <<<"$row")" "$raw" --commit;then
      status=held_native_prepare
    else
      rev="$(jq -er .source_revision_ref "$d/prepare.json")"
      run="$(jq -er .parser_run_ref "$d/prepare.json")"
      if ! invoke "$d/reopen.json" "$BIN" source-open reopen "$rev" "$archive" ||
         ! jq -e --arg raw "$raw" '.raw_and_canonical_reopened and .opening.raw_sha256==$raw' "$d/reopen.json" >/dev/null;then
        status=held_source_inverse
      elif ! invoke "$d/status.json" "$WORKER" status "$run";then
        status=held_parser_status
      else
        if ! jq -e '.complete and .queued==0 and .leased==0 and .unattempted_semantic_regions==0' "$d/status.json" >/dev/null;then
          invoke "$d/worker.json" "$WORKER" worker "$run" "worker:operator:$lane:$key" 16 "$PARSER" || status=held_parser_worker
        fi
        # The worker commits existing leases/checkpoints; do not discard or
        # pretend complete after a timeout. Rerun status on the same parser run.
        if [[ "$status" == ready_for_explicit_selection ]];then
          if ! invoke "$d/status-final.json" "$WORKER" status "$run" ||
             ! jq -e '.complete and .queued==0 and .leased==0 and .unattempted_semantic_regions==0' "$d/status-final.json" >/dev/null;then
            status=held_parser_pending
          elif ! invoke "$d/final.json" "$WORKER" finalize "$run" ||
               ! jq -e --arg rev "$rev" --arg run "$run" '.source_revision_ref==$rev and .parser_run_ref==$run and .source_region_loss_count==0 and .canonical_bytes_reload_identically and .every_region_reloaded and .candidate_pnf_reopen_complete and .compiled_statement_count>0 and (.creates_semantic_authority==false)' "$d/final.json" >/dev/null;then
            status=held_native_finalization
          fi
        fi
      fi
    fi
  fi
  jq -n --arg lane "$lane" --arg key "$key" --arg status "$status" '{workload:$lane,source_key:$key,status:$status,source_permission_independently_authenticated:false,semantic_authority_paid:false}' >"$d/summary.json.tmp"
  mv "$d/summary.json.tmp" "$d/summary.json"
  [[ "$status" == ready_for_explicit_selection ]] || holds=$((holds+1))
  done_count=$((done_count+1)); elapsed=$((SECONDS-start))
  awk -v d="$done_count" -v t="$total" -v e="$elapsed" 'BEGIN {printf "[source-campaign] sources=%d/%d elapsed=%ds rate=",d,t,e; if(e>0)printf "%.3f/s eta=%.1fs\n",d/e,(t-d)*e/d;else print "unknown eta=unknown"}' >&2
done < <(jq -c '.[]' "$SLR_SOURCE_INPUTS")
printf 'source staging: %s/%s held; no semantic authority paid\n' "$holds" "$total"
[[ "$holds" == 0 ]] || exit 3

# Reusable exact numeric workset checkpoint observer.
# Source after defining BIN. State is process-local, not a persistence receipt.
slr_checkpoint_begin() {
  SLR_CP_START=$SECONDS
  SLR_CP_SCOPE=
  SLR_CP_BASE=
  SLR_CP_PREVIOUS=
}
slr_checkpoint_observe() {
  local receipt="$1" key total before done elapsed estimate
  key="$(jq -cer '[.numeric_run_ref,.original_source_sha256,.original_parser_run_ref,.required_scope_digest,.required_scope_jobs_total]
    | select(all(.[]; .!=null))' "$receipt")" || return 1
  total="$(jq -er .required_scope_jobs_total "$receipt")" || return 1
  before="$(jq -er .required_scope_jobs_completed_before "$receipt")" || return 1
  done="$(jq -er .required_scope_jobs_completed "$receipt")" || return 1
  if [[ -z "$SLR_CP_SCOPE" ]];then
    SLR_CP_SCOPE="$key"
    SLR_CP_BASE="$before"
    SLR_CP_PREVIOUS="$before"
  elif [[ "$SLR_CP_SCOPE" != "$key" ]];then
    printf '[slr-campaign] ETA held: workset changed across checkpoints\n' >&2
    return 1
  fi
  elapsed=$((SECONDS-SLR_CP_START))
  estimate="$("$BIN" numeric-pnf-native checkpoint-progress "$total" "$SLR_CP_BASE" "$SLR_CP_PREVIOUS" "$done" "$elapsed")" || return 1
  jq -r '"[slr-campaign] scope_done=\(.completed)/\(.total) remaining=\(.remaining) elapsed=\(.elapsed_seconds)s net_rate=\(.net_scope_rate_per_second // "unknown")/s eta=\(.estimated_remaining_seconds // "unknown")s no_advance=\(.no_counter_advance) (registered + unregistered sentence work only)"' <<<"$estimate" >&2
  SLR_CP_PREVIOUS="$done"
}

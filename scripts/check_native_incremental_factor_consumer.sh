#!/usr/bin/env bash
# Compare the original read-only query to native persistent projection reuse.
# Arguments pin the original numeric run, document, snapshot and packet.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# == 4 ]] || { echo "usage: bash scripts/check_native_incremental_factor_consumer.sh RUN DOC SNAPSHOT PACKET_SHA256" >&2; exit 2; }
BIN="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
LIMIT="${SLR_TIMEOUT_SECONDS:-90}"
[[ "$LIMIT" =~ ^[1-9][0-9]*$ ]] && ((LIMIT<=90))
[[ -x "$BIN" ]]
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for axis in type_ref referential_type role value; do
  start=$SECONDS
  timeout --kill-after=5s "$LIMIT" "$BIN" numeric-pnf-native factor-consumer "$@" "$axis" >"$tmp/cold"
  timeout --kill-after=5s "$LIMIT" "$BIN" numeric-pnf-native factor-consumer-incremental "$@" "$axis" >"$tmp/first"
  timeout --kill-after=5s "$LIMIT" "$BIN" numeric-pnf-native factor-consumer-incremental "$@" "$axis" >"$tmp/warm"
  jq -e --slurpfile c "$tmp/cold" '.report==$c[0] and .candidate_only and
    (.semantic_coverage_paid==false) and (.durable_admission_paid==false)' "$tmp/first" >/dev/null
  jq -e --slurpfile c "$tmp/cold" '.report==$c[0] and .candidate_only and
    (.evaluated==0) and (.retained==.report.factor_count) and
    (.removed_factor_refs|length==0) and (.durable_admission_paid==false)' "$tmp/warm" >/dev/null
  jq -c --arg axis "$axis" --argjson elapsed "$((SECONDS-start))" '{axis:$axis,retained,evaluated,elapsed_seconds:$elapsed}' "$tmp/warm"
done

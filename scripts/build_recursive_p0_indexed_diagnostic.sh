#!/usr/bin/env bash
# Local build observation only; no CI, database, parser or provider operation.
# Keep a head-specific target cache across bounded build attempts.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${SLR_EXPECTED_HEAD:?exact checkout head}"
: "${SLR_BUILD_ROOT:?private external build directory}"
[[ "$(git rev-parse HEAD)" == "$SLR_EXPECTED_HEAD" ]]
[[ -z "$(git status --porcelain --untracked-files=no)" ]]
for c in git tar diff cargo rustc timeout sha256sum jq realpath mktemp flock;do command -v "$c" >/dev/null;done
umask 077
mkdir -p "$SLR_BUILD_ROOT"
root="$(realpath "$SLR_BUILD_ROOT")"
case "$root/" in "$PWD/"*) echo 'build root must be outside checkout' >&2;exit 2;;esac
mkdir -p "$root/$SLR_EXPECTED_HEAD"
root="$root/$SLR_EXPECTED_HEAD"
exec 8>"$root/build.lock";flock -n 8 || exit 2
receipt="$root/build-receipt.json"
rm -f -- "$receipt"
tmp="$(mktemp -d "$root/exact-source.XXXXXXXX")"
trap 'rm -rf -- "$tmp"' EXIT
timeout --kill-after=5s 85s git archive "$SLR_EXPECTED_HEAD" >"$tmp/source.tar"
mkdir "$tmp/source";timeout --kill-after=5s 85s tar -xf "$tmp/source.tar" -C "$tmp/source"
archive_sha="$(sha256sum "$tmp/source.tar"|cut -d' ' -f1)"
if [[ -d "$root/source" ]];then
  timeout --kill-after=5s 85s diff -qr "$tmp/source" "$root/source" >/dev/null || { echo 'retained build source changed; use a new private build root' >&2;exit 3; }
else
  mkdir "$root/source"
  timeout --kill-after=5s 85s tar -xf "$tmp/source.tar" -C "$root/source"
fi
cd "$root/source"
lock_sha="$(sha256sum Cargo.lock|cut -d' ' -f1)"
export CARGO_TARGET_DIR="$root/target"
# Existing operator toolchain and offline package cache; no updates/downloads.
timeout --kill-after=5s 85s cargo build --locked --offline -p sensiblaw-world-expansion-runtime --example recursive_world_campaign >&2
timeout --kill-after=5s 85s cargo build --locked --offline -p sensiblaw-pg-source-store --example scale1_long_document >&2
cli=""; cli_sha=""
if [[ "${SLR_BUILD_GWB:-0}" == 1 ]];then
  timeout --kill-after=5s 85s cargo build --locked --offline -p sensiblaw-cli --bin sensiblaw >&2
  cli="$CARGO_TARGET_DIR/debug/sensiblaw"
  [[ -x "$cli" ]]
  cli_sha="$(sha256sum "$cli"|cut -d' ' -f1)"
fi
driver="$CARGO_TARGET_DIR/debug/examples/recursive_world_campaign"
worker="$CARGO_TARGET_DIR/debug/examples/scale1_long_document"
[[ -x "$driver" && -x "$worker" ]]
timeout --kill-after=5s 85s diff -qr "$tmp/source" "$root/source" >/dev/null
jq -n --arg head "$SLR_EXPECTED_HEAD" --arg archive "$archive_sha" --arg lock "$lock_sha" \
  --arg cargo "$(cargo --version)" --arg rustc "$(rustc -vV)" \
  --arg d "$driver" --arg w "$worker" --arg cli "$cli" --arg cli_sha "$cli_sha" \
  --arg ds "$(sha256sum "$driver"|cut -d' ' -f1)" --arg ws "$(sha256sum "$worker"|cut -d' ' -f1)" \
  '{schema:"slr.indexed-p0-local-build.v1",checkout_head:$head,source_archive_sha256:$archive,cargo_lock_sha256:$lock,
    cargo_version:$cargo,rustc_version:$rustc,driver_path:$d,worker_path:$w,driver_sha256:$ds,worker_sha256:$ws,
    cli_path:$cli,cli_sha256:$cli_sha,offline_locked_build_completed:true,independent_build_attestation:false}' >"$receipt.tmp"
mv "$receipt.tmp" "$receipt"
cat "$receipt"

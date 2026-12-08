#!/usr/bin/env bash
# Run as independently administered issuer account only. No runtime credentials,
# source preparation by caller, or candidate-supplied proof artifacts.
set -euo pipefail
umask 077
: "${SLR_ISSUER_USER:?administrator-pinned Unix account}"
: "${SLR_ISSUER_DRIVER:?administrator-pinned absolute driver}"
: "${SLR_ISSUER_DRIVER_SHA256:?administrator-pinned binary digest}"
: "${SLR_ISSUER_ROOT:?private state directory}"
: "${SLR_GOLDEN_LEAN_HEAD:?pinned golden commit}"
: "${SLR_GOLDEN_LEAN_ROOT:?pinned golden checkout}"
: "${SLR_TRUSTED_JMD_NIX_ENVIRONMENT_SHA256:?independent environment pin}"
: "${SLR_JMD_NIX_IMPORT_PATH:?immutable import roots}"
# Explicit administrator-pinned GWB mode; otherwise retain indexed entity sweep.
if [[ -z "${SLR_ISSUER_GWB_FAMILY:-}" ]];then
  : "${SLR_ISSUER_CONSUMER:?existing consumer}"
  : "${SLR_ISSUER_CAMPAIGN:?existing campaign}"
else
  : "${SLR_ISSUER_GWB_LIMIT:=2}"
  [[ "$SLR_ISSUER_GWB_LIMIT" =~ ^[1-6]$ ]]
fi
[[ "$#" == 1 && "$1" == --commit ]] || exit 2
[[ "$(id -un)" == "$SLR_ISSUER_USER" && "$(id -u)" != 0 ]]
[[ "$SLR_ISSUER_DRIVER" == /* && "$SLR_ISSUER_ROOT" == /* && "$SLR_GOLDEN_LEAN_ROOT" == /* ]]
[[ -x "$SLR_ISSUER_DRIVER" && -d "$SLR_ISSUER_ROOT" ]]
root="$(realpath "$SLR_ISSUER_ROOT")"
[[ "$(stat -c '%u:%a' "$root")" == "$(id -u):700" ]]
verify_driver(){ [[ "$(sha256sum "$SLR_ISSUER_DRIVER" | cut -d' ' -f1)" == "$SLR_ISSUER_DRIVER_SHA256" ]]; }
verify_driver
exec 8>"$root/issuer-sweep.lock"; flock -n 8 || exit 3
tmp="$(mktemp -d "$root/issuer-step.XXXXXXXX")"
trap 'rm -rf -- "$tmp"' EXIT
call(){ timeout --kill-after=5s 85s "$SLR_ISSUER_DRIVER" "$root" "$@"; }
call jmd-preflight-independent "$SLR_GOLDEN_LEAN_HEAD" "$SLR_GOLDEN_LEAN_ROOT" >"$tmp/preflight.json"
jq -e --arg h "$SLR_GOLDEN_LEAN_HEAD" --arg p "$SLR_TRUSTED_JMD_NIX_ENVIRONMENT_SHA256" '
 .schema=="slr.independent-jmd-preflight.v1" and .golden_head==$h and .environment_sha256==$p
 and .issuer_role_checked and .private_root_checked and (.proof_payment_created==false)
 and (.writes_database==false)' "$tmp/preflight.json" >/dev/null
if [[ -n "${SLR_ISSUER_GWB_FAMILY:-}" ]];then
  # PG exact registered demand and receipt inventory is the durable checkpoint.
  # Do not share the indexed entity cursor or accept a candidate manifest.
  call jmd-issue-gwb-office-pairs "$SLR_ISSUER_GWB_FAMILY" "$SLR_GOLDEN_LEAN_HEAD" "$SLR_GOLDEN_LEAN_ROOT" "$SLR_ISSUER_GWB_LIMIT" --commit >"$tmp/step.json"
  verify_driver
  jq -e --arg f "$SLR_ISSUER_GWB_FAMILY" '
    .schema=="slr.gwb-office-independent-issuer-step.v1" and .family_ref==$f and .registered_count==6
    and (.observed_issued_count>=0 and .observed_issued_count<=6)
    and (.proof_payment_created==false) and (.global_frontier_complete==false)' "$tmp/step.json" >/dev/null
  cat "$tmp/step.json"
  exit 0
fi
# The cursor is only scheduling state; current PG work is revalidated by the
# native owner each step. A lost checkpoint can replay without new issuance.
state="$root/issuer-cursor.json"
cursor=""
if [[ -f "$state" ]];then
  cursor="$(jq -c --arg c "$SLR_ISSUER_CONSUMER" --arg g "$SLR_ISSUER_CAMPAIGN" --arg h "$SLR_GOLDEN_LEAN_HEAD" --arg p "$SLR_TRUSTED_JMD_NIX_ENVIRONMENT_SHA256" --arg driver "$SLR_ISSUER_DRIVER_SHA256" '
    if .driver_sha256==$driver and .consumer_ref==$c and .campaign_ref==$g and .golden_head==$h and .environment_sha256==$p
       and has("cursor") and (.cursor==null or (.cursor|type=="object"))
    then .cursor else error("foreign issuer checkpoint") end' "$state")"
  [[ "$cursor" != null ]] || cursor=""
fi
call jmd-issue-indexed-recurrent "$SLR_ISSUER_CONSUMER" "$SLR_ISSUER_CAMPAIGN" "$SLR_GOLDEN_LEAN_HEAD" "$SLR_GOLDEN_LEAN_ROOT" "$cursor" --commit >"$tmp/step.json"
verify_driver
jq -e --arg c "$SLR_ISSUER_CONSUMER" --arg g "$SLR_ISSUER_CAMPAIGN" '
 .schema=="slr.independent-jmd-recurrent-step.v1" and .consumer_ref==$c and .campaign_ref==$g
 and .global_frontier_complete==false and has("next_cursor") and
 (.next_cursor==null or (.next_cursor|type=="object"))' "$tmp/step.json" >/dev/null
jq -n --arg c "$SLR_ISSUER_CONSUMER" --arg g "$SLR_ISSUER_CAMPAIGN" --arg h "$SLR_GOLDEN_LEAN_HEAD" --arg p "$SLR_TRUSTED_JMD_NIX_ENVIRONMENT_SHA256" --arg driver "$SLR_ISSUER_DRIVER_SHA256" --slurpfile s "$tmp/step.json" '
 {consumer_ref:$c,campaign_ref:$g,golden_head:$h,environment_sha256:$p,driver_sha256:$driver,cursor:$s[0].next_cursor}' >"$tmp/cursor.json"
mv -f -- "$tmp/cursor.json" "$state"
cat "$tmp/step.json"

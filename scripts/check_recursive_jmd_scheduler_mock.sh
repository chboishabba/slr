#!/usr/bin/env bash
# Local glue regression only: no real Lean, Rust, provider, or DB acceptance.
set -euo pipefail
cd "$(dirname "$0")/.."
runner="$PWD/scripts/run_recursive_jmd_native.sh"
bash -n "$runner"
d="$(mktemp -d)"
trap 'rm -rf "$d"' EXIT
mkdir -p "$d/world" "$d/golden" "$d/bin"
git -C "$d/golden" init -q
git -C "$d/golden" -c user.name=test -c user.email=test@example.com commit -q --allow-empty -m init
export SLR_WORLD_ROOT="$d/world" SLR_GOLDEN_LEAN_ROOT="$d/golden"
export SLR_GOLDEN_LEAN_HEAD="$(git -C "$d/golden" rev-parse HEAD)"
export SLR_WORLD_DRIVER="$d/bin/driver" SLR_TIMEOUT_SECONDS=90
export PATH="$d/bin:$PATH"
cat >"$d/bin/driver" <<'DRIVER'
#!/usr/bin/env bash
set -eu
root=$1; shift
case $1 in
jmd-next)
  if [[ -e "$root/bad" ]];then echo '{}'
  elif [[ -e "$root/done" ]];then echo '{"next":null,"pending":0}'
  else echo '{"next":{"qid":"Q1","path":"/dummy","digest":"x"},"pending":1}';fi;;
jmd-record)
  [[ "$3" == Q1 && -f "$5" ]]; echo "$4" >"$root/done"; echo '{"recorded":true}';;
*) exit 77;;
esac
DRIVER
cat >"$d/bin/lake" <<'LAKE'
#!/usr/bin/env bash
set -eu
printf '{"fake":true}\n' > "${@: -1}"
exit "${FAKE_STATUS:-0}"
LAKE
chmod +x "$d/bin/driver" "$d/bin/lake"
run(){
  local expected=$1 status=0
  bash "$runner" --commit >"$d/out" 2>"$d/err" || status=$?
  [[ $status == "$expected" ]] || {
    cat "$d/out" "$d/err"; echo "expected $expected got $status" >&2; exit 1;
  }
}
export FAKE_STATUS=0
run 3; [[ $(cat "$d/world/done") == 0 ]]
run 0
rm "$d/world/done"; export FAKE_STATUS=3
run 3; [[ $(cat "$d/world/done") == 3 ]]
rm "$d/world/done"; export FAKE_STATUS=9
run 3; [[ $(cat "$d/world/done") == 9 ]]
touch "$d/world/bad"; run 1; rm "$d/world/bad"
SLR_GOLDEN_LEAN_HEAD=bad run 1
printf '6/6 mocked scheduler scenarios passed (no actual proof execution)\n'

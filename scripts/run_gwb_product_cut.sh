#!/usr/bin/env bash
# Explicit scoped candidate execution; access is never minted by this script.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${GWB_VIEW_ACCESS_REF:?Operator must provide actual governed access scope}"
: "${GWB_CAMPAIGN_OUT:?Existing accepted export/golden/numeric directory required}"
plan=artifacts/gwb/multiview-native/gwb-product-consumer-plan-v1.json
export GWB_VIEW_CONSUMER_REF="$(jq -er .consumer_ref "$plan")"
export GWB_VIEW_QUERY_REF="$(jq -er .queries.year_support.query_ref "$plan")"
export GWB_NEGATIVE_CONSUMER_REF="$(jq -er .negative_control.consumer_ref "$plan")"
export GWB_NEGATIVE_QUERY_REF="$(jq -er .negative_control.query_ref "$plan")"
status=0
python3 tools/run_gwb_multiview_closure.py --stage native --out "$GWB_CAMPAIGN_OUT" --commit || status=$?
[[ "$status" == 0 || "$status" == 3 ]] || exit "$status"
campaign="$GWB_CAMPAIGN_OUT/campaign.json"
if ! jq -e '.stage=="native" and .commit_requested and (.native_families.positive|type=="string" and length>0)' "$campaign" >/dev/null;then
  echo "HOLD: no positive native family in current campaign; inspect campaign receipt."
  exit 3
fi
export GWB_FAMILY_REF="$(jq -er .native_families.positive "$campaign")"
export GWB_QUERY_OUT="$GWB_CAMPAIGN_OUT/positive/typed-queries"
query_status=0
bash scripts/run_gwb_query_consumers.sh || query_status=$?
if [[ -n "${ITIR_ROOT:-}" ]];then
  export ITIR_SLR_NATIVE_EXECUTABLE="${SLR_NATIVE_EXECUTABLE:-$PWD/target/debug/sensiblaw}"
  PYTHONPATH="$ITIR_ROOT/itir-mcp/src${PYTHONPATH:+:$PYTHONPATH}" python3 - <<'PY' >"$GWB_QUERY_OUT/itir-readback.json.tmp"
import json, os
from pathlib import Path
from itir_mcp.native_relational_tools import inspect_relational_family
family=os.environ["GWB_FAMILY_REF"]
plan=json.loads(Path("artifacts/gwb/multiview-native/gwb-product-consumer-plan-v1.json").read_bytes())
def inspect(action, **coordinates):
    return inspect_relational_family(dict(action=action, family_ref=family, **coordinates))
out={a:inspect(a) for a in ("family","investigation","research_frontier","local_research")}
for lane, key in (("year_support","GWB_YEAR_EVIDENCE_JSON"),("day_support","GWB_DAY_EVIDENCE_JSON")):
    query=plan["queries"][lane]["query_ref"]
    locators=json.loads(Path(os.environ[key]).read_bytes()) if os.environ.get(key) else []
    out[lane]={a:inspect(a,query_ref=query,pair_evidence=locators)
               for a in ("licensed_view_cohort","query_context_capsule","signed_query_frontier")}
print(json.dumps(out,ensure_ascii=False,indent=2))
PY
  mv "$GWB_QUERY_OUT/itir-readback.json.tmp" "$GWB_QUERY_OUT/itir-readback.json"
fi
if ! jq -e '(.native_families.negative|type=="string" and length>0) and
  .native_families.positive!=.native_families.negative' "$campaign" >/dev/null;then
  echo "HOLD: negative family incomplete in current campaign."
  exit 3
fi
exit "$query_status"

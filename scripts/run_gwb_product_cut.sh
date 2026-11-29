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
if [[ ! -s "$GWB_CAMPAIGN_OUT/positive/family/journey.json" ]];then
  echo "HOLD: no positive native family; inspect campaign receipt."
  exit 3
fi
export GWB_FAMILY_REF="$(jq -er .family.family_ref "$GWB_CAMPAIGN_OUT/positive/family/journey.json")"
export GWB_QUERY_OUT="$GWB_CAMPAIGN_OUT/positive/typed-queries"
bash scripts/run_gwb_query_consumers.sh

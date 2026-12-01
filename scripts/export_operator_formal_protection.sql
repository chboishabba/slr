-- Independent original-owner export. No candidate capsule input.
-- psql -X -qAt -v ON_ERROR_STOP=1 -v consumer_ref=... -f scripts/export_operator_formal_protection.sql
-- Local trusted operator only: global open obligation rows may include unrelated matters.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL statement_timeout='90000ms';
WITH d AS MATERIALIZED (
  SELECT * FROM formal_bridge.demand WHERE consumer_ref=:'consumer_ref'
), o AS MATERIALIZED (
  SELECT * FROM legal_controversy.proof_obligation
  WHERE obligation_ref IN (SELECT obligation_ref FROM d)
     OR (required_by=:'consumer_ref' AND is_open)
), g AS MATERIALIZED (
  SELECT * FROM legal_controversy.proof_obligation WHERE is_open
), r AS MATERIALIZED (
  SELECT r.* FROM formal_bridge.route_receipt r JOIN d USING(demand_ref)
), e AS MATERIALIZED (
  SELECT e.* FROM formal_bridge.evidence e JOIN d USING(demand_ref)
), p AS MATERIALIZED (
  SELECT p.* FROM formal_bridge.payment p JOIN d USING(demand_ref)
)
SELECT jsonb_build_object(
  'schema','slr.independent-operator-formal-protection.v1',
  'consumer_ref',:'consumer_ref',
  'demands',COALESCE((SELECT jsonb_agg(to_jsonb(d) ORDER BY demand_ref) FROM d),'[]'::jsonb),
  'obligations',COALESCE((SELECT jsonb_agg(to_jsonb(o) ORDER BY obligation_ref) FROM o),'[]'::jsonb),
  'route_pointers',COALESCE((SELECT jsonb_agg(to_jsonb(r) ORDER BY route_ref) FROM r),'[]'::jsonb),
  'evidence_pointers',COALESCE((SELECT jsonb_agg(to_jsonb(e) ORDER BY evidence_ref) FROM e),'[]'::jsonb),
  'payment_pointers',COALESCE((SELECT jsonb_agg(to_jsonb(p) ORDER BY evidence_ref) FROM p),'[]'::jsonb),
  'global_open_obligations',COALESCE((SELECT jsonb_agg(to_jsonb(g) ORDER BY obligation_ref) FROM g),'[]'::jsonb),
  'scope_matches_candidate_budget',(SELECT GREATEST((SELECT count(*) FROM d),(SELECT count(*) FROM o),(SELECT count(*) FROM g),(SELECT count(*) FROM r),(SELECT count(*) FROM e),(SELECT count(*) FROM p))<=4096),
  'global_protection_inventory_complete',false
);
COMMIT;

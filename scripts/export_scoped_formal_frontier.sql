-- Independent read-only original-owner export for Golden Lean
-- GwbFamilyClosureRunner source-state-capsule. Not a capsule extraction.
-- psql -X -qAt -v ON_ERROR_STOP=1 -v source_revision_ref=... -v consumer_ref=... -f scripts/export_scoped_formal_frontier.sql
-- Requires the existing full formal-bridge/obligation schema; absence is a
-- refusal, not an empty acceptance inventory. Never use capsule JSON as input.
BEGIN TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY;
SET LOCAL statement_timeout='90000ms';
WITH selected_demands AS MATERIALIZED (
  SELECT d.* FROM formal_bridge.demand d
  WHERE d.consumer_ref=:'consumer_ref' AND :'source_revision_ref'=ANY(d.source_revision_refs)
), selected_obligations AS MATERIALIZED (
  SELECT o.* FROM legal_controversy.proof_obligation o
  WHERE o.obligation_ref IN (SELECT obligation_ref FROM selected_demands)
     OR (o.required_by=:'consumer_ref' AND o.is_open)
), selected_routes AS (
  SELECT r.* FROM formal_bridge.route_receipt r JOIN selected_demands d USING(demand_ref)
), selected_evidence AS (
  SELECT e.* FROM formal_bridge.evidence e JOIN selected_demands d USING(demand_ref)
), selected_payments AS (
  SELECT p.* FROM formal_bridge.payment p JOIN selected_demands d USING(demand_ref)
)
SELECT jsonb_build_object(
 'schema','slr.source-report-observed-formal-frontier.v1',
 'source_revision_ref',:'source_revision_ref',
 'consumer_ref',:'consumer_ref',
 'demands',COALESCE((SELECT jsonb_agg(to_jsonb(d) ORDER BY d.demand_ref) FROM selected_demands d),'[]'::jsonb),
 'obligations',COALESCE((SELECT jsonb_agg(to_jsonb(o) ORDER BY o.obligation_ref) FROM selected_obligations o),'[]'::jsonb),
 'route_pointers',COALESCE((SELECT jsonb_agg(to_jsonb(r) ORDER BY r.route_ref) FROM selected_routes r),'[]'::jsonb),
 'evidence_pointers',COALESCE((SELECT jsonb_agg(to_jsonb(e) ORDER BY e.evidence_ref) FROM selected_evidence e),'[]'::jsonb),
 'payment_pointers',COALESCE((SELECT jsonb_agg(to_jsonb(p) ORDER BY p.evidence_ref) FROM selected_payments p),'[]'::jsonb)
);
COMMIT;

-- Nonvacuous rollback parity of the original scope-wide m110 advancement
-- versus the native exact selected-demand transition. Both demands must
-- be actual distinct represented demands on the same run/document.
\set ON_ERROR_STOP on
BEGIN ISOLATION LEVEL SERIALIZABLE;
SET LOCAL statement_timeout='75000ms';
SELECT set_config('slr.test_a', :'demand_a', true),set_config('slr.test_b', :'demand_b', true);
DO $$
DECLARE a bigint:=current_setting('slr.test_a')::bigint;
        b bigint:=current_setting('slr.test_b')::bigint;
        ra record;rb record;
        base text:='slr:rollback-horizon-parity:'||txid_current()::text;
        original text:=base||':original';native text:=base||':native';
        q text:=base||':query'; changed bigint;
BEGIN
    IF a=b THEN RAISE EXCEPTION 'two distinct demands required'; END IF;
    SELECT r.run_id,r.document_id INTO STRICT ra FROM execution.semantic_pnf_demand d
      JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id WHERE d.demand_id=a;
    SELECT r.run_id,r.document_id INTO STRICT rb FROM execution.semantic_pnf_demand d
      JOIN execution.semantic_pnf_region r ON r.region_id=d.source_region_id WHERE d.demand_id=b;
    IF ra.run_id<>rb.run_id OR ra.document_id<>rb.document_id THEN RAISE EXCEPTION 'different source scope'; END IF;
    IF (SELECT count(DISTINCT demand_id) FROM execution.semantic_pnf_candidate_universe WHERE demand_id IN(a,b))<>2 THEN
        RAISE EXCEPTION 'vacuous candidate fibre';
    END IF;
    INSERT INTO execution.semantic_pnf_consumer_horizon_work_queue(demand_id,consumer_ref,query_ref,policy_ref,horizon)
      SELECT d,c,q,'',3 FROM unnest(ARRAY[a,b]) d CROSS JOIN unnest(ARRAY[original,native]) c;
    PERFORM execution.advance_numeric_pnf_horizon_work_for_consumer(ra.run_id,ra.document_id,3::smallint,original,q,'');
    SELECT execution.slr_advance_numeric_pnf_selected_horizon(ra.run_id,ra.document_id,3::smallint,native,q,'',a) INTO changed;
    IF changed<>1 OR NOT EXISTS(SELECT 1 FROM execution.semantic_pnf_consumer_horizon_work_queue
      WHERE demand_id=b AND consumer_ref=native AND query_ref=q AND horizon=3 AND work_state=1) THEN
        RAISE EXCEPTION 'selected advance consumed sibling';
    END IF;
    SELECT execution.slr_advance_numeric_pnf_selected_horizon(ra.run_id,ra.document_id,3::smallint,native,q,'',b) INTO changed;
    IF changed<>1 THEN RAISE EXCEPTION 'second actual fibre not advanced'; END IF;
    IF EXISTS(
      (SELECT demand_id,horizon,work_state FROM execution.semantic_pnf_consumer_horizon_work_queue WHERE consumer_ref=original AND query_ref=q
       EXCEPT SELECT demand_id,horizon,work_state FROM execution.semantic_pnf_consumer_horizon_work_queue WHERE consumer_ref=native AND query_ref=q)
      UNION ALL
      (SELECT demand_id,horizon,work_state FROM execution.semantic_pnf_consumer_horizon_work_queue WHERE consumer_ref=native AND query_ref=q
       EXCEPT SELECT demand_id,horizon,work_state FROM execution.semantic_pnf_consumer_horizon_work_queue WHERE consumer_ref=original AND query_ref=q)
    ) THEN RAISE EXCEPTION 'queue reference mismatch'; END IF;
    IF EXISTS(
      (SELECT to_jsonb(o)-'consumer_ref'-'refreshed_at' FROM execution.semantic_pnf_consumer_horizon_outcome o WHERE consumer_ref=original AND query_ref=q
       EXCEPT SELECT to_jsonb(o)-'consumer_ref'-'refreshed_at' FROM execution.semantic_pnf_consumer_horizon_outcome o WHERE consumer_ref=native AND query_ref=q)
      UNION ALL
      (SELECT to_jsonb(o)-'consumer_ref'-'refreshed_at' FROM execution.semantic_pnf_consumer_horizon_outcome o WHERE consumer_ref=native AND query_ref=q
       EXCEPT SELECT to_jsonb(o)-'consumer_ref'-'refreshed_at' FROM execution.semantic_pnf_consumer_horizon_outcome o WHERE consumer_ref=original AND query_ref=q)
    ) THEN RAISE EXCEPTION 'outcome reference mismatch'; END IF;
    SELECT execution.slr_advance_numeric_pnf_selected_horizon(ra.run_id,ra.document_id,3::smallint,native,q,'',a) INTO changed;
    IF changed<>0 THEN RAISE EXCEPTION 'unchanged replay advanced again'; END IF;
END;
$$;
ROLLBACK;

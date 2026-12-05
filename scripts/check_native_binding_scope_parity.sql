-- Rollback-only reference parity over two distinct actual retained demand
-- scopes. Oracle: pinned SensibLaw m009, only table names redirected to
-- an isolated exact chart and former v2 order aliases.
-- psql -X -v demand_a=... -v demand_b=... -f scripts/check_native_binding_scope_parity.sql
\set ON_ERROR_STOP on
BEGIN ISOLATION LEVEL REPEATABLE READ;
SET LOCAL statement_timeout='75000ms';
SELECT set_config('slr.binding_test_a', :'demand_a',true),set_config('slr.binding_test_b', :'demand_b',true);
CREATE TEMP TABLE slr_binding_oracle_anchor AS SELECT * FROM pnf.factor_anchor WITH NO DATA;
CREATE TEMP TABLE slr_binding_oracle_revision(factor_revision_ref text PRIMARY KEY,factor_ref text NOT NULL);
CREATE OR REPLACE FUNCTION pg_temp.slr_binding_original_oracle(
    p_reference_factor_revision_ref TEXT,
    p_referential_type_ref TEXT,
    p_accessibility_declaration_ref TEXT,
    p_compatibility_declaration_ref TEXT,
    p_candidate_limit INTEGER DEFAULT 64
)
RETURNS TABLE (
    candidate_factor_revision_ref TEXT,
    candidate_factor_ref TEXT,
    accessibility_path_ref TEXT,
    distance_tokens INTEGER
)
LANGUAGE SQL
STABLE
AS $$
WITH reference_anchor AS (
    SELECT anchor.*
    FROM pg_temp.slr_binding_oracle_anchor AS anchor
    WHERE anchor.factor_revision_ref = p_reference_factor_revision_ref
),
kind_candidates AS (
    SELECT
        candidate.*,
        reference.start_token - candidate.start_token AS distance_tokens,
        CASE
            WHEN candidate.start_token >= reference.start_token
                THEN 'not_preceding_reference'
            WHEN reference.quotation_depth IS NOT NULL
                 AND candidate.quotation_depth IS NOT NULL
                 AND reference.quotation_depth <> candidate.quotation_depth
                 AND (reference.reporting_scope_ref IS NOT NULL
                      OR candidate.reporting_scope_ref IS NOT NULL)
                THEN 'reporting_content_boundary'
            WHEN reference.quotation_depth IS NOT NULL
                 AND candidate.quotation_depth IS NOT NULL
                 AND reference.quotation_depth <> candidate.quotation_depth
                THEN 'quotation_boundary_crossed'
            WHEN reference.clause_ref IS NOT NULL
                 AND reference.clause_ref = candidate.clause_ref
                THEN 'same_clause'
            WHEN reference.reporting_scope_ref IS NOT NULL
                 AND reference.reporting_scope_ref = candidate.reporting_scope_ref
                THEN 'governing_clause'
            WHEN reference.coordination_group_ref IS NOT NULL
                 AND reference.coordination_group_ref = candidate.coordination_group_ref
                THEN 'preceding_coordinated_clause'
            WHEN reference.sentence_index IS NOT NULL
                 AND reference.sentence_index = candidate.sentence_index
                THEN 'same_sentence'
            WHEN reference.paragraph_index IS NOT NULL
                 AND reference.paragraph_index = candidate.paragraph_index
                THEN 'preceding_discourse_unit'
            WHEN reference.paragraph_index IS NOT NULL
                 AND candidate.paragraph_index IS NOT NULL
                 AND candidate.paragraph_index < reference.paragraph_index
                THEN 'preceding_paragraph'
            ELSE 'preceding_document_unit'
        END AS accessibility_path_ref
    FROM reference_anchor AS reference
    JOIN pg_temp.slr_binding_oracle_anchor AS candidate
      ON candidate.document_ref = reference.document_ref
     AND candidate.factor_revision_ref <> reference.factor_revision_ref
    JOIN resolution.binding_referential_kind AS kind
      ON kind.compatibility_declaration_ref = p_compatibility_declaration_ref
     AND kind.referential_type_ref = p_referential_type_ref
     AND kind.pnf_kind_ref = candidate.pnf_kind_ref
    WHERE p_referential_type_ref <> 'entity_reference'
       OR candidate.parser_pos_ref IN ('NOUN', 'PROPN')
),
accessible AS (
    SELECT candidate.*
    FROM kind_candidates AS candidate
    JOIN resolution.binding_accessibility_path AS path
      ON path.accessibility_declaration_ref = p_accessibility_declaration_ref
     AND path.referential_type_ref = p_referential_type_ref
     AND path.accessibility_path_ref = candidate.accessibility_path_ref
),
morphologically_compatible AS (
    SELECT candidate.*
    FROM accessible AS candidate
    WHERE NOT EXISTS (
        SELECT 1
        FROM (
            SELECT feature_ref
            FROM pnf.factor_morphology
            WHERE factor_revision_ref = p_reference_factor_revision_ref
              AND feature_ref IN ('Number', 'Gender', 'Person')
            INTERSECT
            SELECT feature_ref
            FROM pnf.factor_morphology
            WHERE factor_revision_ref = candidate.factor_revision_ref
              AND feature_ref IN ('Number', 'Gender', 'Person')
        ) AS shared_feature
        WHERE NOT EXISTS (
            SELECT 1
            FROM pnf.factor_morphology AS reference_morphology
            JOIN pnf.factor_morphology AS candidate_morphology
              ON candidate_morphology.factor_revision_ref = candidate.factor_revision_ref
             AND candidate_morphology.feature_ref = reference_morphology.feature_ref
             AND candidate_morphology.value_ref = reference_morphology.value_ref
            WHERE reference_morphology.factor_revision_ref =
                  p_reference_factor_revision_ref
              AND reference_morphology.feature_ref = shared_feature.feature_ref
        )
    )
)
SELECT
    candidate.factor_revision_ref,
    revision.factor_ref,
    candidate.accessibility_path_ref,
    candidate.distance_tokens
FROM morphologically_compatible AS candidate
JOIN pg_temp.slr_binding_oracle_revision AS revision
  ON revision.factor_revision_ref = candidate.factor_revision_ref
ORDER BY candidate.distance_tokens, revision.factor_ref
LIMIT GREATEST(p_candidate_limit, 0);
$$;


DO $fixture$
DECLARE a bigint:=current_setting('slr.binding_test_a')::bigint;
        b bigint:=current_setting('slr.binding_test_b')::bigint;
        ha record; hb record; d bigint; h record; build record;
        lim integer; cap integer; expected jsonb; actual jsonb; persisted jsonb; projected jsonb;
        nonempty integer; total integer;
BEGIN
    IF a=b THEN RAISE EXCEPTION 'two distinct demands required'; END IF;
    SELECT * INTO STRICT ha FROM execution.slr_native_binding_scope_head WHERE demand_id=a;
    SELECT * INTO STRICT hb FROM execution.slr_native_binding_scope_head WHERE demand_id=b;
    IF (ha.run_ref,ha.document_ref) IS DISTINCT FROM (hb.run_ref,hb.document_ref)
        OR ha.focus_token_id=hb.focus_token_id OR ha.snapshot_ref=hb.snapshot_ref THEN
        RAISE EXCEPTION 'two different focuses in one exact source chart required';
    END IF;
    IF NOT EXISTS(SELECT 1 FROM execution.slr_native_binding_scope_member m
         JOIN execution.slr_native_binding_scope_member n USING(factor_revision_ref)
         WHERE m.snapshot_ref=ha.snapshot_ref AND n.snapshot_ref=hb.snapshot_ref) THEN
         RAISE EXCEPTION 'vacuous shared-anchor population';
    END IF;
    FOREACH d IN ARRAY ARRAY[a,b,a] LOOP
        SELECT * INTO STRICT h FROM execution.slr_native_binding_scope_head WHERE demand_id=d;
        TRUNCATE pg_temp.slr_binding_oracle_anchor,pg_temp.slr_binding_oracle_revision;
        INSERT INTO pg_temp.slr_binding_oracle_anchor
          SELECT anchor.* FROM pnf.factor_anchor anchor
          JOIN execution.slr_native_binding_scope_projection p USING(factor_revision_ref)
          WHERE p.snapshot_ref=h.snapshot_ref AND p.active;
        INSERT INTO pg_temp.slr_binding_oracle_revision
          SELECT factor_revision_ref,order_ref FROM execution.slr_native_binding_scope_projection p
          WHERE p.snapshot_ref=h.snapshot_ref AND p.active;
        SELECT count(*)::integer INTO lim FROM pg_temp.slr_binding_oracle_anchor;
        IF lim=0 OR lim<>(SELECT count(*) FROM pg_temp.slr_binding_oracle_revision) THEN
            RAISE EXCEPTION 'scope inverse is empty or incomplete';
        END IF;
        nonempty:=0;total:=0;
        FOR build IN SELECT s.* FROM resolution.binding_candidate_set s
            JOIN execution.binding_candidate_set_build b USING(candidate_set_ref)
            WHERE b.document_pnf_index_ref=h.snapshot_ref AND b.build_state_ref='completed'
        LOOP
            total:=total+1;
            FOREACH cap IN ARRAY ARRAY[lim,64] LOOP
                SELECT COALESCE(jsonb_agg(jsonb_build_array(q.candidate_factor_revision_ref,q.candidate_factor_ref,
                    q.accessibility_path_ref,q.distance_tokens) ORDER BY q.ordinality),'[]'::jsonb)
                INTO expected FROM pg_temp.slr_binding_original_oracle(build.reference_factor_revision_ref,
                    build.referential_type_ref,build.accessibility_declaration_ref,build.compatibility_declaration_ref,cap)
                    WITH ORDINALITY q;
                SELECT COALESCE(jsonb_agg(jsonb_build_array(q.candidate_factor_revision_ref,p.order_ref,
                    q.accessibility_path_ref,q.distance_tokens) ORDER BY q.ordinality),'[]'::jsonb)
                INTO actual FROM resolution.slr_query_binding_candidates_in_scope(h.snapshot_ref,build.reference_factor_revision_ref,
                    build.referential_type_ref,build.accessibility_declaration_ref,build.compatibility_declaration_ref,cap)
                    WITH ORDINALITY q JOIN execution.slr_native_binding_scope_projection p
                    ON p.snapshot_ref=h.snapshot_ref AND p.factor_revision_ref=q.candidate_factor_revision_ref AND p.active;
                IF actual IS DISTINCT FROM expected THEN RAISE EXCEPTION 'original scope/order mismatch %',build.candidate_set_ref; END IF;
                IF cap=lim AND jsonb_array_length(expected)>0 THEN nonempty:=nonempty+1; END IF;
            END LOOP;
            SELECT COALESCE(jsonb_agg(jsonb_build_array(m.candidate_factor_ref,m.accessibility_path_ref)
               ORDER BY m.ordinal),'[]'::jsonb) INTO persisted
            FROM resolution.binding_candidate_member m WHERE m.candidate_set_ref=build.candidate_set_ref;
            SELECT COALESCE(jsonb_agg(jsonb_build_array(q.candidate_factor_ref,q.accessibility_path_ref)
               ORDER BY q.ordinality),'[]'::jsonb) INTO projected
            FROM resolution.slr_query_binding_candidates_in_scope(h.snapshot_ref,build.reference_factor_revision_ref,
                build.referential_type_ref,build.accessibility_declaration_ref,build.compatibility_declaration_ref,64) WITH ORDINALITY q;
            IF persisted IS DISTINCT FROM projected OR jsonb_array_length(persisted)<>build.member_count THEN
                RAISE EXCEPTION 'persisted ordered candidate inverse differs %',build.candidate_set_ref;
            END IF;
        END LOOP;
        IF total=0 OR nonempty=0 THEN RAISE EXCEPTION 'vacuous reference comparison for %',d; END IF;
    END LOOP;
    RAISE NOTICE 'nonvacuous A-B-A retained original scope, full order and cap parity';
END
$fixture$;
ROLLBACK;

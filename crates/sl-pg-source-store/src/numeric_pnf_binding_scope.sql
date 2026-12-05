-- Normalize native binding scope membership over the existing physical
-- anchor/factor/span owner. Legacy v2 charts remain exact historical inputs.
CREATE TABLE IF NOT EXISTS execution.slr_native_binding_scope_member(
    snapshot_ref text NOT NULL,
    factor_revision_ref text NOT NULL REFERENCES execution.slr_native_binding_anchor_projection(factor_revision_ref),
    order_ref text NOT NULL,
    reference_anchor boolean NOT NULL,
    PRIMARY KEY(snapshot_ref,factor_revision_ref),
    UNIQUE(snapshot_ref,order_ref)
);
CREATE INDEX IF NOT EXISTS slr_native_binding_scope_member_inverse_idx
    ON execution.slr_native_binding_scope_member(factor_revision_ref,snapshot_ref);
CREATE TABLE IF NOT EXISTS execution.slr_native_binding_scope_head(
    demand_id bigint PRIMARY KEY REFERENCES execution.semantic_pnf_demand(demand_id),
    run_ref text NOT NULL, document_ref text NOT NULL, focus_token_id bigint NOT NULL,
    snapshot_ref text NOT NULL
);
CREATE INDEX IF NOT EXISTS slr_native_binding_scope_head_focus_idx
    ON execution.slr_native_binding_scope_head(run_ref,document_ref,focus_token_id,snapshot_ref);
CREATE INDEX IF NOT EXISTS slr_native_binding_scope_head_snapshot_idx
    ON execution.slr_native_binding_scope_head(snapshot_ref);

CREATE OR REPLACE VIEW execution.slr_native_binding_scope_projection
WITH (security_invoker=true) AS
SELECT p.factor_revision_ref,p.run_ref,p.document_ref,p.snapshot_ref,p.span_ref,
       p.token_ids,p.object_ids,p.active,p.source_key,r.factor_ref AS order_ref,true AS reference_anchor
FROM execution.slr_native_binding_anchor_projection p
JOIN algebra.factor_revision r USING(factor_revision_ref)
WHERE p.snapshot_ref <> 'slr-native-binding-shared:v3'
UNION ALL
SELECT p.factor_revision_ref,p.run_ref,p.document_ref,m.snapshot_ref,p.span_ref,
       p.token_ids,p.object_ids,
       p.active AND EXISTS(SELECT 1 FROM execution.slr_native_binding_scope_head h
                           WHERE h.snapshot_ref=m.snapshot_ref AND h.run_ref=p.run_ref
                             AND h.document_ref=p.document_ref) AS active,
       p.source_key,m.order_ref,m.reference_anchor
FROM execution.slr_native_binding_scope_member m
JOIN execution.slr_native_binding_anchor_projection p USING(factor_revision_ref)
WHERE p.snapshot_ref='slr-native-binding-shared:v3';

-- Refuse to replace a locally changed donor policy. The original m009 body
-- must match the pinned source modulo whitespace, or our own exact wrapper.
DO $slr_guard$
DECLARE installed text;
BEGIN
    SELECT prosrc INTO installed FROM pg_proc
    WHERE oid=to_regprocedure('resolution.query_binding_candidates(text,text,text,text,integer)');
    IF installed IS NULL OR (regexp_replace(installed,'[[:space:]]','','g') <>
        regexp_replace($slr_donor$
WITH reference_anchor AS (
    SELECT anchor.*
    FROM pnf.factor_anchor AS anchor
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
    JOIN pnf.factor_anchor AS candidate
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
JOIN algebra.factor_revision AS revision
  ON revision.factor_revision_ref = candidate.factor_revision_ref
ORDER BY candidate.distance_tokens, revision.factor_ref
LIMIT GREATEST(p_candidate_limit, 0);
$slr_donor$,'[[:space:]]','','g')
        AND position('slr_binding_scope_guard_v3' in installed)=0)
    THEN RAISE EXCEPTION 'original binding policy differs from pinned m009'; END IF;
END
$slr_guard$;

-- Native scope restriction of the original SensibLaw m009 query.
-- Source: f9c4670ef04b40e8153caa7dd00fa1eba7013ef4,
-- database/postgres_migrations/009_structural_binding_index.sql.
-- Membership joins precede accessibility, morphology, ordering and LIMIT.
-- The unscoped ABI delegates to this same kernel with an explicit guard.
CREATE OR REPLACE FUNCTION resolution.slr_query_binding_candidates_in_scope(
    p_snapshot_ref TEXT,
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
    FROM pnf.factor_anchor AS anchor
    LEFT JOIN execution.slr_native_binding_scope_projection AS scope
      ON scope.factor_revision_ref = anchor.factor_revision_ref
     AND scope.document_ref = anchor.document_ref
     AND scope.snapshot_ref = p_snapshot_ref AND scope.active
    WHERE anchor.factor_revision_ref = p_reference_factor_revision_ref
      AND (p_snapshot_ref IS NULL OR (scope.factor_revision_ref IS NOT NULL AND scope.reference_anchor))
),
kind_candidates AS (
    SELECT
        candidate.*, scope.order_ref AS scope_order_ref,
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
    JOIN pnf.factor_anchor AS candidate
      ON candidate.document_ref = reference.document_ref
     AND candidate.factor_revision_ref <> reference.factor_revision_ref
    LEFT JOIN execution.slr_native_binding_scope_projection AS scope
      ON scope.factor_revision_ref = candidate.factor_revision_ref
     AND scope.document_ref = candidate.document_ref
     AND scope.snapshot_ref = p_snapshot_ref AND scope.active
    JOIN resolution.binding_referential_kind AS kind
      ON kind.compatibility_declaration_ref = p_compatibility_declaration_ref
     AND kind.referential_type_ref = p_referential_type_ref
     AND kind.pnf_kind_ref = candidate.pnf_kind_ref
    WHERE (p_snapshot_ref IS NULL OR scope.factor_revision_ref IS NOT NULL)
      AND (p_referential_type_ref <> 'entity_reference'
       OR candidate.parser_pos_ref IN ('NOUN', 'PROPN'))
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
JOIN algebra.factor_revision AS revision
  ON revision.factor_revision_ref = candidate.factor_revision_ref
ORDER BY candidate.distance_tokens, COALESCE(candidate.scope_order_ref,revision.factor_ref)
LIMIT GREATEST(p_candidate_limit, 0);
$$;


-- Original API: genuine original references use the original unscoped
-- semantics; a native reference requires exactly one completed active build
-- for the specified declarations. Do not silently merge candidate scopes.
CREATE OR REPLACE FUNCTION resolution.query_binding_candidates(
    p_reference_factor_revision_ref TEXT,
    p_referential_type_ref TEXT,
    p_accessibility_declaration_ref TEXT,
    p_compatibility_declaration_ref TEXT,
    p_candidate_limit INTEGER DEFAULT 64
)
RETURNS TABLE (
    candidate_factor_revision_ref TEXT, candidate_factor_ref TEXT,
    accessibility_path_ref TEXT, distance_tokens INTEGER
)
LANGUAGE plpgsql STABLE
AS $slr_wrapper$
DECLARE scopes text[]; selected_scope text;
BEGIN
    -- slr_binding_scope_guard_v3
    IF EXISTS(SELECT 1 FROM execution.slr_native_binding_anchor_projection p
              WHERE p.factor_revision_ref=p_reference_factor_revision_ref) THEN
        SELECT array_agg(DISTINCT b.document_pnf_index_ref) INTO scopes
        FROM execution.binding_candidate_set_build b
        JOIN execution.slr_native_binding_scope_projection p
          ON p.factor_revision_ref=b.reference_factor_revision_ref
         AND p.snapshot_ref=b.document_pnf_index_ref AND p.active AND p.reference_anchor
        WHERE b.reference_factor_revision_ref=p_reference_factor_revision_ref
          AND b.referential_type_ref=p_referential_type_ref
          AND b.accessibility_declaration_ref=p_accessibility_declaration_ref
          AND b.compatibility_declaration_ref=p_compatibility_declaration_ref
          AND b.build_state_ref='completed';
        IF COALESCE(cardinality(scopes),0)<>1 THEN
            RAISE EXCEPTION 'native binding requires one exact active build or explicit scope';
        END IF;
        selected_scope:=scopes[1];
    ELSIF EXISTS(SELECT 1 FROM pnf.factor_anchor a
                 JOIN execution.slr_native_binding_anchor_projection p
                   ON p.document_ref=a.document_ref AND p.active
                 WHERE a.factor_revision_ref=p_reference_factor_revision_ref) THEN
        RAISE EXCEPTION 'foreign binding chart mixed with native anchors';
    END IF;
    RETURN QUERY SELECT * FROM resolution.slr_query_binding_candidates_in_scope(
        selected_scope,p_reference_factor_revision_ref,p_referential_type_ref,
        p_accessibility_declaration_ref,p_compatibility_declaration_ref,p_candidate_limit);
END
$slr_wrapper$;

-- Native scope restriction of the original SensibLaw m009 query.
-- Source: f9c4670ef04b40e8153caa7dd00fa1eba7013ef4,
-- database/postgres_migrations/009_structural_binding_index.sql.
-- Membership joins precede accessibility, morphology, ordering and LIMIT.
-- Original unscoped ABI and declarations are unchanged.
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
    JOIN execution.slr_native_binding_anchor_projection AS scope
      ON scope.factor_revision_ref = anchor.factor_revision_ref
     AND scope.document_ref = anchor.document_ref
     AND scope.snapshot_ref = p_snapshot_ref AND scope.active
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
    JOIN execution.slr_native_binding_anchor_projection AS scope
      ON scope.factor_revision_ref = candidate.factor_revision_ref
     AND scope.document_ref = candidate.document_ref
     AND scope.snapshot_ref = p_snapshot_ref AND scope.active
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
$$;


-- Opt-in physical layout on the ORIGINAL parser tables and existing
-- execution.semantic_symbol owner (SensibLaw migration 040).
-- The old text columns are exact residuals; legacy rows keep their text.
-- No semantic identity or parser product key changes.
INSERT INTO execution.semantic_symbol_kind(kind_id,kind_name)
VALUES(30000,'slr_original_morphology_json') ON CONFLICT DO NOTHING;
DO $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM execution.semantic_symbol_kind
               WHERE kind_id=30000 AND kind_name='slr_original_morphology_json')
 THEN RAISE EXCEPTION 'original morphology symbol kind conflict'; END IF;
 IF (SELECT count(*) FROM execution.semantic_symbol_kind
       WHERE (kind_id,kind_name) IN ((1,'orth'),(2,'lemma'),(3,'pos'),(4,'tag'),(5,'dependency'),(8,'entity_type')))<>6
 THEN RAISE EXCEPTION 'original semantic symbol kind contract mismatch'; END IF;
END;
$$;
ALTER TABLE ingest.parser_token
 ADD COLUMN IF NOT EXISTS surface_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ADD COLUMN IF NOT EXISTS lemma_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ADD COLUMN IF NOT EXISTS pos_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ADD COLUMN IF NOT EXISTS morph_json_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ADD COLUMN IF NOT EXISTS dependency_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ADD COLUMN IF NOT EXISTS original_tag_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ALTER COLUMN surface DROP NOT NULL, ALTER COLUMN lemma DROP NOT NULL,
 ALTER COLUMN pos DROP NOT NULL, ALTER COLUMN dependency_ref DROP NOT NULL;
ALTER TABLE ingest.parser_entity
 ADD COLUMN IF NOT EXISTS surface_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ADD COLUMN IF NOT EXISTS label_symbol_id BIGINT REFERENCES execution.semantic_symbol(symbol_id) ON DELETE RESTRICT,
 ALTER COLUMN surface DROP NOT NULL, ALTER COLUMN label_ref DROP NOT NULL;
ALTER TABLE ingest.parser_token DROP CONSTRAINT IF EXISTS parser_token_annotation_inverse;
ALTER TABLE ingest.parser_token ADD CONSTRAINT parser_token_annotation_inverse CHECK(
 (surface IS NOT NULL OR surface_symbol_id IS NOT NULL) AND
 (lemma IS NOT NULL OR lemma_symbol_id IS NOT NULL) AND
 (pos IS NOT NULL OR pos_symbol_id IS NOT NULL) AND
 (dependency_ref IS NOT NULL OR dependency_symbol_id IS NOT NULL) AND
 (morph_json IS NULL OR morph_json_symbol_id IS NULL));
ALTER TABLE ingest.parser_entity DROP CONSTRAINT IF EXISTS parser_entity_annotation_inverse;
ALTER TABLE ingest.parser_entity ADD CONSTRAINT parser_entity_annotation_inverse CHECK(
 (surface IS NOT NULL OR surface_symbol_id IS NOT NULL) AND
 (label_ref IS NOT NULL OR label_symbol_id IS NOT NULL));

-- Stable dictionary identity is essential to an inverse. Insertion still
-- uses the original intern_all; conflicts never update an existing symbol.
CREATE OR REPLACE FUNCTION ingest.guard_original_parser_symbol_identity() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
 IF ROW(NEW.symbol_id,NEW.kind_id,NEW.symbol_text,NEW.symbol_digest)
    IS DISTINCT FROM ROW(OLD.symbol_id,OLD.kind_id,OLD.symbol_text,OLD.symbol_digest)
 THEN RAISE EXCEPTION 'canonical parser symbol identity immutable'; END IF;
 RETURN NEW;
END;
$$;
DO $$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='execution.semantic_symbol'::regclass AND tgname='guard_original_parser_symbol_identity')
 THEN
 CREATE TRIGGER guard_original_parser_symbol_identity BEFORE UPDATE OF symbol_id,kind_id,symbol_text,symbol_digest
 ON execution.semantic_symbol FOR EACH ROW EXECUTE FUNCTION ingest.guard_original_parser_symbol_identity();
 END IF;
END;
$$;

CREATE OR REPLACE VIEW ingest.parser_token_effective AS
SELECT j.compilation_key,t.token_ordinal,
 t.start_char-o.region_start_char+j.region_start_char AS start_char,
 t.end_char-o.region_start_char+j.region_start_char AS end_char,
 COALESCE(t.surface,s.symbol_text) AS surface,
 COALESCE(t.lemma,l.symbol_text) AS lemma,
 COALESCE(t.pos,p.symbol_text) AS pos,
 COALESCE(t.morph_json,m.symbol_text) AS morph_json,
 t.head_ordinal,
 COALESCE(t.dependency_ref,d.symbol_text) AS dependency_ref,
 COALESCE(t.original_tag,g.symbol_text) AS original_tag
FROM ingest.parser_job j
JOIN ingest.parser_job o ON o.compilation_key=COALESCE(j.payload_owner_compilation_key,j.compilation_key)
JOIN ingest.parser_token t ON t.compilation_key=o.compilation_key
LEFT JOIN execution.semantic_symbol s ON s.symbol_id=t.surface_symbol_id AND s.kind_id=1
LEFT JOIN execution.semantic_symbol l ON l.symbol_id=t.lemma_symbol_id AND l.kind_id=2
LEFT JOIN execution.semantic_symbol p ON p.symbol_id=t.pos_symbol_id AND p.kind_id=3
LEFT JOIN execution.semantic_symbol m ON m.symbol_id=t.morph_json_symbol_id AND m.kind_id=30000
LEFT JOIN execution.semantic_symbol d ON d.symbol_id=t.dependency_symbol_id AND d.kind_id=5
LEFT JOIN execution.semantic_symbol g ON g.symbol_id=t.original_tag_symbol_id AND g.kind_id=4;
CREATE OR REPLACE VIEW ingest.parser_entity_effective AS
SELECT j.compilation_key,e.entity_ordinal,
 e.start_char-o.region_start_char+j.region_start_char AS start_char,
 e.end_char-o.region_start_char+j.region_start_char AS end_char,
 COALESCE(e.surface,s.symbol_text) AS surface,
 COALESCE(e.label_ref,l.symbol_text) AS label_ref
FROM ingest.parser_job j
JOIN ingest.parser_job o ON o.compilation_key=COALESCE(j.payload_owner_compilation_key,j.compilation_key)
JOIN ingest.parser_entity e ON e.compilation_key=o.compilation_key
LEFT JOIN execution.semantic_symbol s ON s.symbol_id=e.surface_symbol_id AND s.kind_id=1
LEFT JOIN execution.semantic_symbol l ON l.symbol_id=e.label_symbol_id AND l.kind_id=8;

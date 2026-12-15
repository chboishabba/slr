-- Administrator only, on the migrated SLR database, with psql -X.
-- Creates a dedicated local-login principal; no password or implicit role membership.
-- Optional GWB read scope: supply BOTH -v gwb_scope_role=... -v gwb_consumer_role=...
-- from operator_access_role_names for the exact administrator-authorized family.
-- Does not change PUBLIC grants, existing users, schema owners or HBA.
-- Supply -v runtime_role=THE_ACTUAL_RUNTIME_LOGIN. A failing check rolls back.
\set ON_ERROR_STOP on
\if :{?runtime_role}
\else
  DO $$BEGIN RAISE EXCEPTION 'runtime_role is required'; END$$;
\endif
\if :{?gwb_scope_role}
  \if :{?gwb_consumer_role}
  \else
    DO $BEGIN RAISE EXCEPTION 'both exact GWB scope roles required'; END$;
  \endif
\else
  \if :{?gwb_consumer_role}
    DO $BEGIN RAISE EXCEPTION 'both exact GWB scope roles required'; END$;
  \endif
  \set gwb_scope_role ''
  \set gwb_consumer_role ''
\endif
BEGIN;
SET LOCAL statement_timeout='75s';
SET LOCAL lock_timeout='5s';
SELECT pg_advisory_xact_lock(hashtextextended('slr:jmd:issuer:provision:v1',0));
SELECT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=:'runtime_role' AND rolcanlogin)
  AND :'runtime_role'<>'slr_jmd_issuer' AS valid_runtime \gset
\if :valid_runtime
\else
  DO $$BEGIN RAISE EXCEPTION 'invalid runtime login'; END$$;
\endif
SELECT 'CREATE ROLE slr_jmd_issuer LOGIN NOINHERIT NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS PASSWORD NULL'
WHERE NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname='slr_jmd_issuer') \gexec
-- Exact opt-in role names, not a role search or an inferred authorization.
SELECT (:'gwb_scope_role'='' AND :'gwb_consumer_role'='') OR
 (:'gwb_scope_role' ~ '^slr_scope_[0-9a-f]{48}$'
  AND :'gwb_consumer_role' ~ '^slr_consumer_[0-9a-f]{48}$'
  AND (SELECT count(*) FROM pg_roles r
       WHERE r.rolname IN (:'gwb_scope_role',:'gwb_consumer_role')
         AND NOT(r.rolcanlogin OR r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls)
         AND NOT EXISTS(SELECT 1 FROM pg_auth_members m WHERE m.member=r.oid))=2) AS scoped_gwb \gset
\if :scoped_gwb
\else
  DO $$BEGIN RAISE EXCEPTION 'invalid or non-isolated GWB scope roles'; END$$;
\endif
DO $$
BEGIN
  IF NOT EXISTS(
    SELECT 1 FROM pg_roles r
    WHERE r.rolname='slr_jmd_issuer'
      AND r.rolcanlogin
      AND NOT(r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR r.rolinherit)
      AND NOT EXISTS(SELECT 1 FROM pg_auth_members m WHERE m.roleid=r.oid)
  ) THEN
    RAISE EXCEPTION 'existing issuer role is not isolated';
  END IF;
END$$;
-- Reject pre-existing role membership outside the administrator's exact
-- current scope, including ADMIN OPTION on otherwise allowed roles.
SELECT NOT EXISTS(SELECT 1 FROM pg_auth_members m
  JOIN pg_roles r ON r.oid=m.member JOIN pg_roles p ON p.oid=m.roleid
  WHERE r.rolname='slr_jmd_issuer'
    AND (m.admin_option OR p.rolname NOT IN (:'gwb_scope_role',:'gwb_consumer_role'))) AS memberships_isolated \gset
\if :memberships_isolated
\else
  DO $$BEGIN RAISE EXCEPTION 'issuer has unexpected existing role membership'; END$$;
\endif
-- Exact read dependencies of the present indexed JMD issuer.
GRANT USAGE ON SCHEMA ingest,execution,formal_bridge,legal_controversy,algebra,corpus,formal TO slr_jmd_issuer;
SELECT format('GRANT SELECT ON %s TO slr_jmd_issuer',q.rel)
  FROM (VALUES
    ('ingest.source_report_provider_workset'),
    ('ingest.source_report_discovery_scope'),
    ('ingest.source_report_sealed_entity_provider'),
    ('ingest.source_report_campaign_import_payload'),
    ('execution.slr_source_report_registered_work_sealed'),
    ('execution.slr_jmd_indexed_input'),
    ('execution.slr_jmd_indexed_replay'),
    ('formal_bridge.demand'),
    ('legal_controversy.proof_obligation'),
    ('algebra.factor_revision')) q(rel)
  WHERE to_regclass(q.rel) IS NOT NULL \gexec
GRANT SELECT,INSERT ON formal.referee_receipt,corpus.canonical_content TO slr_jmd_issuer;
-- Optional scope membership is granted only when both exact role names were
-- supplied.  Dynamic statements keep this script portable across migrations
-- where some historical inspection relations do not exist.
SELECT format('GRANT %I TO slr_jmd_issuer', :'gwb_scope_role')
 WHERE :'gwb_scope_role' <> '' \gexec
SELECT format('GRANT %I TO slr_jmd_issuer', :'gwb_consumer_role')
 WHERE :'gwb_consumer_role' <> '' \gexec
SELECT 'GRANT USAGE ON SCHEMA acceptance,semantic,pnf TO slr_jmd_issuer'
 WHERE :'gwb_scope_role' <> '' \gexec
SELECT format('GRANT SELECT ON %s TO slr_jmd_issuer',q.rel)
  FROM (VALUES
    ('acceptance.rel_consumer'),('acceptance.rel_consumer_source_family'),
    ('acceptance.rel_consumer_required_role'),('acceptance.rel_consumer_role_type_demand'),
    ('acceptance.rel_consumer_alignment'),('acceptance.observation_selector'),
    ('semantic.itir_relational_family'),('semantic.itir_relational_family_revision'),
    ('semantic.itir_relational_family_successor'),('semantic.itir_relational_comparison'),
    ('semantic.investigation_acquisition_obligation'),('semantic.investigation_acquisition_route'),
    ('semantic.investigation_acquisition_priority'),('semantic.investigation_acquisition_update'),
    ('semantic.investigation_selective_reopening'),('semantic.review_item'),('semantic.review_item_action'),
    ('semantic.review_item_provenance'),('semantic.review_item_source'),('semantic.review_item_consumer'),
    ('ingest.generic_source_revision'),('ingest.parser_run'),('ingest.parser_job'),
    ('ingest.parser_token'),('ingest.parser_entity'),('corpus.document'),('corpus.source_statement'),
    ('corpus.source_statement_origin'),('pnf.statement_candidate_batch'),('pnf.statement_candidate_factor'),
    ('pnf.candidate_semantic_product_factor')) q(rel)
  WHERE :'gwb_scope_role' <> '' AND to_regclass(q.rel) IS NOT NULL \gexec
SELECT format('GRANT SELECT ON %s TO slr_jmd_issuer',q.rel)
  FROM (VALUES ('ingest.parser_token_effective'),('ingest.parser_entity_effective'),
               ('corpus.chat_archive_message')) q(rel)
  WHERE :'gwb_scope_role' <> '' AND to_regclass(q.rel) IS NOT NULL \gexec
-- Check the real effective privileges of every reachable role, including PUBLIC grants.
-- Algebra is included because PNF factor identity is an issuer input.
SELECT NOT EXISTS(
 SELECT 1 FROM pg_roles r CROSS JOIN pg_class t JOIN pg_namespace s ON s.oid=t.relnamespace
 WHERE pg_has_role('slr_jmd_issuer',r.oid,'MEMBER')
 AND s.nspname NOT IN ('pg_catalog','information_schema') AND s.nspname NOT LIKE 'pg_toast%'
 AND s.nspname NOT LIKE 'pg_temp_%'
 AND t.relkind IN ('r','p','v','m','f') AND
 (has_table_privilege(r.oid,t.oid,'UPDATE,DELETE,TRUNCATE,TRIGGER')
 OR has_any_column_privilege(r.oid,t.oid,'UPDATE')
 OR ((r.rolname<>'slr_jmd_issuer' OR (s.nspname,t.relname) NOT IN (('formal','referee_receipt'),('corpus','canonical_content')))
 AND (has_table_privilege(r.oid,t.oid,'INSERT') OR has_any_column_privilege(r.oid,t.oid,'INSERT')))))
 AND NOT EXISTS(SELECT 1 FROM pg_roles r CROSS JOIN pg_namespace s
 WHERE pg_has_role('slr_jmd_issuer',r.oid,'MEMBER')
 AND s.nspname NOT IN ('pg_catalog','information_schema') AND s.nspname NOT LIKE 'pg_toast%'
 AND s.nspname NOT LIKE 'pg_temp_%' AND has_schema_privilege(r.oid,s.oid,'CREATE')) AS writes_isolated \gset
\if :writes_isolated
\else
  DO $$BEGIN RAISE EXCEPTION 'issuer has unexpected effective write or schema-create privileges'; END$$;
\endif
-- Every role the actual runtime can assume must be incapable of issuing or
-- modifying referee rows (including a partial-column insert/update grant).
SELECT NOT EXISTS(SELECT 1 FROM pg_roles r WHERE pg_has_role(:'runtime_role',r.oid,'MEMBER')
 AND (r.rolsuper OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls
 OR r.rolname='slr_jmd_issuer'
 OR has_table_privilege(r.oid,'formal.referee_receipt','INSERT,UPDATE,DELETE,TRUNCATE,TRIGGER')
 OR has_any_column_privilege(r.oid,'formal.referee_receipt','INSERT,UPDATE')
 OR has_schema_privilege(r.oid,'formal','CREATE'))) AS runtime_cannot_issue \gset
\if :runtime_cannot_issue
\else
  DO $$BEGIN RAISE EXCEPTION 'runtime has issuer-equivalent privileges'; END$$;
\endif
-- Do not silently accept SECURITY DEFINER escalation through an existing
-- application function. Review and restrict the exposed ACL separately.
SELECT n.nspname,p.proname,pg_get_function_identity_arguments(p.oid) AS args
 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace
 WHERE p.prosecdef AND n.nspname NOT IN ('pg_catalog','information_schema')
 AND EXISTS(SELECT 1 FROM pg_roles r WHERE
   (pg_has_role('slr_jmd_issuer',r.oid,'MEMBER') OR pg_has_role(:'runtime_role',r.oid,'MEMBER'))
   AND has_schema_privilege(r.oid,n.oid,'USAGE') AND has_function_privilege(r.oid,p.oid,'EXECUTE'));
SELECT NOT EXISTS(SELECT 1 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace
 WHERE p.prosecdef AND n.nspname NOT IN ('pg_catalog','information_schema')
 AND EXISTS(SELECT 1 FROM pg_roles r WHERE
   (pg_has_role('slr_jmd_issuer',r.oid,'MEMBER') OR pg_has_role(:'runtime_role',r.oid,'MEMBER'))
   AND has_schema_privilege(r.oid,n.oid,'USAGE') AND has_function_privilege(r.oid,p.oid,'EXECUTE'))) AS definer_isolated \gset
\if :definer_isolated
\else
  DO $$BEGIN RAISE EXCEPTION 'review executable SECURITY DEFINER functions before deploying'; END$$;
\endif
COMMIT;
\echo 'Issuer role ACLs provisioned; local authentication, immutable executable/environment pins and native preflight still required.'

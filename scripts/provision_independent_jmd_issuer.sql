-- Administrator only, on the migrated SLR database, with psql -X.
-- Creates a dedicated local-login principal; no password or role membership.
-- Does not change PUBLIC grants, existing users, schema owners or HBA.
-- Supply -v runtime_role=THE_ACTUAL_RUNTIME_LOGIN. A failing check rolls back.
\set ON_ERROR_STOP on
\if :{?runtime_role}
\else
  DO $$BEGIN RAISE EXCEPTION 'runtime_role is required'; END$$;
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
-- Never silently repair an existing principal with incompatible authority.
SELECT EXISTS(SELECT 1 FROM pg_roles r WHERE r.rolname='slr_jmd_issuer'
  AND r.rolcanlogin AND NOT(r.rolsuper OR r.rolcreatedb OR r.rolcreaterole OR r.rolreplication OR r.rolbypassrls OR r.rolinherit)
  AND NOT EXISTS(SELECT 1 FROM pg_auth_members m WHERE m.member=r.oid OR m.roleid=r.oid)) AS isolated \gset
\if :isolated
\else
  DO $$BEGIN RAISE EXCEPTION 'existing issuer role is not isolated'; END$$;
\endif
-- Exact read dependencies of the present indexed JMD issuer.
GRANT USAGE ON SCHEMA ingest,execution,formal_bridge,legal_controversy,algebra,corpus,formal TO slr_jmd_issuer;
GRANT SELECT ON ingest.source_report_provider_workset,ingest.source_report_discovery_scope,
    ingest.source_report_sealed_entity_provider,ingest.source_report_campaign_import_payload,
    execution.slr_source_report_registered_work_sealed,execution.slr_jmd_indexed_input,execution.slr_jmd_indexed_replay,
    formal_bridge.demand,legal_controversy.proof_obligation,algebra.factor_revision TO slr_jmd_issuer;
GRANT SELECT,INSERT ON formal.referee_receipt,corpus.canonical_content TO slr_jmd_issuer;
-- Check the real effective privileges, including inherited PUBLIC grants.
-- Algebra is included because PNF factor identity is an issuer input.
SELECT NOT EXISTS(
 SELECT 1 FROM pg_class t JOIN pg_namespace s ON s.oid=t.relnamespace
 WHERE s.nspname IN ('ingest','execution','formal_bridge','legal_controversy','algebra','corpus','formal')
 AND t.relkind IN ('r','p','v','m','f') AND
 (has_table_privilege('slr_jmd_issuer',t.oid,'UPDATE,DELETE,TRUNCATE,TRIGGER')
 OR has_any_column_privilege('slr_jmd_issuer',t.oid,'UPDATE')
 OR ((s.nspname,t.relname) NOT IN (('formal','referee_receipt'),('corpus','canonical_content'))
 AND (has_table_privilege('slr_jmd_issuer',t.oid,'INSERT') OR has_any_column_privilege('slr_jmd_issuer',t.oid,'INSERT')))))
 AND NOT EXISTS(SELECT 1 FROM pg_namespace s
 WHERE s.nspname IN ('ingest','execution','formal_bridge','legal_controversy','algebra','corpus','formal')
 AND has_schema_privilege('slr_jmd_issuer',s.oid,'CREATE')) AS writes_isolated \gset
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
   (r.rolname='slr_jmd_issuer' OR pg_has_role(:'runtime_role',r.oid,'MEMBER'))
   AND has_schema_privilege(r.oid,n.oid,'USAGE') AND has_function_privilege(r.oid,p.oid,'EXECUTE'));
SELECT NOT EXISTS(SELECT 1 FROM pg_proc p JOIN pg_namespace n ON n.oid=p.pronamespace
 WHERE p.prosecdef AND n.nspname NOT IN ('pg_catalog','information_schema')
 AND EXISTS(SELECT 1 FROM pg_roles r WHERE
   (r.rolname='slr_jmd_issuer' OR pg_has_role(:'runtime_role',r.oid,'MEMBER'))
   AND has_schema_privilege(r.oid,n.oid,'USAGE') AND has_function_privilege(r.oid,p.oid,'EXECUTE'))) AS definer_isolated \gset
\if :definer_isolated
\else
  DO $$BEGIN RAISE EXCEPTION 'review executable SECURITY DEFINER functions before deploying'; END$$;
\endif
COMMIT;
\echo 'Issuer role ACLs provisioned; local authentication, immutable executable/environment pins and native preflight still required.'

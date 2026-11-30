//! Read-only migration audit of the actual native storage owners. No new
//! symbol table, semantic store, tokenisation, or write/migration authority.
use crate::{DatabaseConfig,numeric_pnf_parser_store::normalize};
use postgres::{Client,NoTls};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Default)]
struct LexicalRole{
    present:u64,nulls:u64,raw_bytes:u128,distinct_raw_bytes:u128,
    raw_distinct:usize,normalization_changed_occurrences:u64,
    normalization_changed_distinct:usize,normalization_held_occurrences:u64,
    normalized:BTreeMap<String,BTreeSet<String>>,
}
impl LexicalRole{
    fn add(&mut self,kind:i16,raw:Option<String>,count:u64){
        let Some(raw)=raw else{self.nulls+=count;return;};
        self.present+=count;self.raw_distinct+=1;
        self.raw_bytes+=raw.len() as u128*count as u128;
        self.distinct_raw_bytes+=raw.len() as u128;
        // Raw morphology JSON is its own exact lexical observation.
        // Do not normalize JSON or assume a null/empty object equivalence.
        let normalized=if kind==0{Ok(raw.clone())}else{normalize(kind,&raw)};
        match normalized{
            Ok(n)=>{
                if n!=raw{self.normalization_changed_occurrences+=count;self.normalization_changed_distinct+=1;}
                self.normalized.entry(n).or_default().insert(raw);
            },
            Err(_)=>{self.normalization_held_occurrences+=count;}
        }
    }
    fn finish(&self)->Value{
        let collision_classes=self.normalized.values().filter(|v|v.len()>1).count();
        let changed_variants=self.normalized.iter().map(|(n,raw)|raw.iter().filter(|r|*r!=n).count()).sum::<usize>();
        json!({"present_occurrences":self.present,"null_occurrences":self.nulls,
            "distinct_original_literals":self.raw_distinct,"original_expanded_utf8_bytes":self.raw_bytes.to_string(),
            "distinct_original_utf8_bytes":self.distinct_raw_bytes.to_string(),
            "distinct_normalized_literals":self.normalized.len(),
            "normalized_dictionary_utf8_bytes":self.normalized.keys().map(|x|x.len() as u128).sum::<u128>().to_string(),
            "normalization_changed_occurrences":self.normalization_changed_occurrences,
            "normalization_changed_distinct_literals":self.normalization_changed_distinct,
            "normalization_collision_classes":collision_classes,
            "exact_original_variants_needing_residual":changed_variants,
            "normalization_held_occurrences":self.normalization_held_occurrences,
            "normalized_dictionary_alone_is_exact":self.normalization_changed_occurrences==0&&self.normalization_held_occurrences==0})
    }
}

/// One scoped snapshot of native raw annotation fields, actual reusable
/// parser products (including sibling jobs in other revisions), productized
/// candidate PNF, and current physical relation allocation. Byte counts of
/// fields are logical, not a claim of compressed database size.
pub fn inspect_native_lexical_storage(config:&DatabaseConfig,revision:&str,parser_run:&str)->Result<Value,String>{
    let pg=|e:postgres::Error|e.to_string();
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL statement_timeout='90000ms'").map_err(pg)?;
    let (source,text)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,revision)
        .map_err(|e|e.to_string())?;
    let sha=format!("sha256:{:x}",Sha256::digest(text.as_bytes()));
    if source.content_digest_ref!=sha{return Err("canonical content digest mismatch".into());}
    let run=tx.query_opt("SELECT source_revision_ref,status,candidate_only,creates_semantic_authority,
        applicability_promoted,claim_truth_promoted FROM ingest.parser_run WHERE parser_run_ref=$1",&[&parser_run]).map_err(pg)?
        .ok_or("missing parser run")?;
    if run.get::<_,String>(0)!=revision||!run.get::<_,bool>(2)||run.get::<_,bool>(3)
        ||run.get::<_,bool>(4)||run.get::<_,bool>(5){return Err("foreign parser run".into());}
    let status:String=run.get(1);
    let invalid:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.parser_job
        WHERE parser_run_ref=$1 AND (source_revision_ref<>$2 OR NOT candidate_only
        OR creates_semantic_authority OR applicability_promoted OR claim_truth_promoted))",&[&parser_run,&revision]).map_err(pg)?.get(0);
    if invalid{return Err("foreign or promoted parser job".into());}
    let progress=sensiblaw_core::progress::Progress::new("native-lexical-storage-audit","phases",Some(4));
    let tag:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_attribute
        WHERE attrelid='ingest.parser_token'::regclass AND attname='original_tag' AND NOT attisdropped)",&[]).map_err(pg)?.get(0);
    let tag_expr=if tag{"t.original_tag"}else{"NULL::text"};
    let (token_relation,entity_relation)=crate::db_native_parser::parser_observation_relations(&mut tx).map_err(pg)?;
    let sql=format!("SELECT v.role,v.kind,v.literal,count(*)::bigint
        FROM {token_relation} t JOIN ingest.parser_job j USING(compilation_key)
        CROSS JOIN LATERAL (VALUES ('surface',1::smallint,t.surface),('lemma',2::smallint,t.lemma),
            ('pos',3::smallint,t.pos),('tag',4::smallint,{tag_expr}),
            ('dependency',5::smallint,t.dependency_ref),('raw_morphology_json',0::smallint,t.morph_json)) v(role,kind,literal)
        WHERE j.parser_run_ref=$1 AND j.status='succeeded'
        GROUP BY v.role,v.kind,v.literal ORDER BY v.role,v.kind,v.literal");
    let mut roles=BTreeMap::<String,LexicalRole>::new();
    for r in tx.query(&sql,&[&parser_run]).map_err(pg)?{
        let role:String=r.get(0);let kind:i16=r.get(1);let raw:Option<String>=r.get(2);
        let count=u64::try_from(r.get::<_,i64>(3)).map_err(|_|"invalid lexical count")?;
        roles.entry(role).or_default().add(kind,raw,count);
    }
    let label_sql=format!("SELECT e.label_ref,count(*)::bigint FROM {entity_relation} e
        JOIN ingest.parser_job j USING(compilation_key) WHERE j.parser_run_ref=$1 AND j.status='succeeded'
        GROUP BY e.label_ref ORDER BY e.label_ref");
    for r in tx.query(&label_sql,&[&parser_run]).map_err(pg)?{
        roles.entry("entity_label".into()).or_default().add(8,Some(r.get(0)),u64::try_from(r.get::<_,i64>(1)).map_err(|_|"invalid label count")?);
    }
    let lexical=roles.iter().map(|(k,v)|(k.clone(),v.finish())).collect::<BTreeMap<_,_>>();
    progress.update(1,"exact raw lexical variants and existing normalization policy");
    let job_rows=tx.query("SELECT status,count(*)::bigint,count(*) FILTER(WHERE parser_product_key IS NULL)::bigint,
        count(*) FILTER(WHERE product_reused)::bigint FROM ingest.parser_job WHERE parser_run_ref=$1 GROUP BY status ORDER BY status",
        &[&parser_run]).map_err(pg)?;
    let jobs=job_rows.iter().map(|r|json!({"status":r.get::<_,String>(0),"jobs":r.get::<_,i64>(1),
        "missing_product_keys":r.get::<_,i64>(2),"reused_jobs":r.get::<_,i64>(3)})).collect::<Vec<_>>();
    // Exact equality of ordered relative annotations, NOT merely key or
    // count equality. Include null TAG/morph, heads, ordinals and case.
    // Payload grouping is performed in PG; only compact receipts leave SQL.
    let product_sql=format!("WITH wanted AS (
        SELECT DISTINCT parser_product_key FROM ingest.parser_job WHERE parser_run_ref=$1 AND status='succeeded'
        AND parser_product_key IS NOT NULL
      ), siblings AS (
        SELECT j.* FROM ingest.parser_job j JOIN wanted w USING(parser_product_key)
        WHERE j.status='succeeded'
      ), payloads AS (
        SELECT j.parser_product_key,j.compilation_key,j.parser_run_ref,
          (j.candidate_only AND NOT j.creates_semantic_authority AND NOT j.applicability_promoted AND NOT j.claim_truth_promoted) AS boundary_ok,
          jsonb_build_array(j.region_end_char-j.region_start_char,
            COALESCE((SELECT jsonb_agg(jsonb_build_array(t.token_ordinal,t.start_char-j.region_start_char,t.end_char-j.region_start_char,
                t.surface,t.lemma,t.pos,t.morph_json,t.head_ordinal,t.dependency_ref,{tag_expr}) ORDER BY t.token_ordinal)
                FROM {token_relation} t WHERE t.compilation_key=j.compilation_key),'[]'::jsonb),
            COALESCE((SELECT jsonb_agg(jsonb_build_array(e.entity_ordinal,e.start_char-j.region_start_char,e.end_char-j.region_start_char,
                e.surface,e.label_ref) ORDER BY e.entity_ordinal)
                FROM {entity_relation} e WHERE e.compilation_key=j.compilation_key),'[]'::jsonb)) AS payload
        FROM siblings j
      ), groups AS (
        SELECT parser_product_key,count(*)::bigint AS jobs,count(DISTINCT payload)::bigint AS variants,
          bool_and(boundary_ok) AS boundary_ok,
          count(*) FILTER(WHERE parser_run_ref=$1)::bigint AS scoped_jobs
        FROM payloads GROUP BY parser_product_key
      )
      SELECT parser_product_key,jobs,variants,boundary_ok,scoped_jobs
      FROM groups ORDER BY parser_product_key");
    let mut groups=0usize;let mut repeated_groups=0usize;let mut equal_groups=0usize;let mut equal_extra_jobs=0u64;
    let mut conflicting=Vec::new();
    for r in tx.query(&product_sql,&[&parser_run]).map_err(pg)?{
        groups+=1;
        let key:String=r.get(0);let jobs:i64=r.get(1);let variants:i64=r.get(2);
        let boundary:bool=r.get(3);let scoped:i64=r.get(4);
        if jobs>1{repeated_groups+=1;}
        if variants==1&&boundary{
            if jobs>1{equal_groups+=1;equal_extra_jobs+=u64::try_from(jobs-1).map_err(|_|"invalid product count")?;}
        }else{conflicting.push(json!({"parser_product_key":key,"jobs":jobs,"exact_relative_payload_variants":variants,
            "candidate_boundary_ok":boundary,"scoped_jobs":scoped}));}
    }
    let binding_present:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_attribute
        WHERE attrelid='ingest.parser_job'::regclass AND attname='payload_owner_compilation_key' AND NOT attisdropped)",&[]).map_err(pg)?.get(0);
    let bindings=if binding_present{
        let r=tx.query_one("SELECT count(*)::bigint,count(DISTINCT payload_owner_compilation_key)::bigint,
            (SELECT count(*) FROM ingest.parser_token t JOIN ingest.parser_job j USING(compilation_key)
             WHERE j.parser_run_ref=$1 AND j.payload_owner_compilation_key IS NOT NULL),
            (SELECT count(*) FROM ingest.parser_entity e JOIN ingest.parser_job j USING(compilation_key)
             WHERE j.parser_run_ref=$1 AND j.payload_owner_compilation_key IS NOT NULL)
            FROM ingest.parser_job WHERE parser_run_ref=$1 AND payload_owner_compilation_key IS NOT NULL",&[&parser_run]).map_err(pg)?;
        json!({"reference_only_jobs":r.get::<_,i64>(0),"distinct_payload_owners":r.get::<_,i64>(1),
            "physical_token_rows_on_bound_jobs":r.get::<_,i64>(2),"physical_entity_rows_on_bound_jobs":r.get::<_,i64>(3)})
    }else{json!({"status":"shared_binding_schema_not_installed"})};
    progress.update(2,"cross-revision parser products compared by exact ordered relative payload");
    let pnf_exists:bool=tx.query_one("SELECT to_regclass('pnf.statement_candidate_batch') IS NOT NULL
        AND to_regclass('pnf.candidate_semantic_product_factor') IS NOT NULL",&[]).map_err(pg)?.get(0);
    let pnf=if pnf_exists{
        let r=tx.query_one("WITH b AS (SELECT b.batch_ref,b.factor_count,b.candidate_product_ref
            FROM pnf.statement_candidate_batch b JOIN corpus.source_statement s ON s.statement_ref=b.statement_ref
            WHERE s.source_revision_ref=$1 AND b.parser_receipt_ref='db-parser:'||$2||':'||b.exact_span_ref)
            SELECT count(*)::bigint,count(*) FILTER(WHERE candidate_product_ref IS NOT NULL)::bigint,
                count(DISTINCT candidate_product_ref)::bigint,COALESCE(sum(factor_count),0)::text,
                (SELECT count(*)::bigint FROM pnf.statement_candidate_factor f JOIN b USING(batch_ref)),
                (SELECT count(*)::bigint FROM pnf.statement_candidate_factor f JOIN b USING(batch_ref) WHERE b.candidate_product_ref IS NOT NULL),
                (SELECT count(*)::bigint FROM pnf.candidate_semantic_product_factor f
                 WHERE f.product_ref IN(SELECT DISTINCT candidate_product_ref FROM b))
            FROM b",&[&revision,&parser_run]).map_err(pg)?;
        json!({"batches":r.get::<_,i64>(0),"product_backed_batches":r.get::<_,i64>(1),
            "distinct_shared_products":r.get::<_,i64>(2),"expanded_candidate_factor_occurrences":r.get::<_,String>(3),
            "physical_legacy_factor_rows_in_scope":r.get::<_,i64>(4),
            "legacy_factor_rows_on_product_backed_batches":r.get::<_,i64>(5),
            "shared_product_factor_rows_in_scope":r.get::<_,i64>(6)})
    }else{json!({"status":"pnf_product_schema_unavailable"})};
    progress.update(3,"existing product-backed candidate factor store");
    let physical=tx.query("SELECT n.nspname,c.relname,pg_total_relation_size(c.oid)
        FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
        WHERE (n.nspname,c.relname) IN (
         ('corpus','canonical_content'),('ingest','parser_job'),('ingest','parser_token'),('ingest','parser_entity'),
         ('ingest','parser_artifact'),('ingest','source_report_route_scope'),('ingest','source_report_route_window'),
         ('ingest','source_report_route_support'),('ingest','source_report_route_block'),('pnf','candidate_semantic_product'),('pnf','candidate_semantic_product_factor'),
         ('pnf','statement_candidate_batch'),('pnf','statement_candidate_factor'),('pnf','direct_numeric_candidate_product'),
         ('execution','semantic_symbol'),('execution','semantic_morph_set'),('execution','semantic_morph_set_member'),
         ('execution','semantic_parser_token'),('execution','slr_native_parser_sentence_receipt'))
        ORDER BY n.nspname,c.relname",&[]).map_err(pg)?.iter().map(|r|json!({"schema":r.get::<_,String>(0),
            "table":r.get::<_,String>(1),"total_allocated_bytes":r.get::<_,i64>(2)})).collect::<Vec<_>>();
    progress.update(4,"database-wide selected relation allocation");
    tx.commit().map_err(pg)?;
    progress.finish("complete","read-only audit; no migration authorized");
    Ok(json!({"schema":"slr.native-lexical-storage-audit.v1","source_revision_ref":revision,
        "source_sha256":sha,"parser_run_ref":parser_run,"parser_run_status":status,"canonical_source_utf8_bytes":text.len(),
        "original_tag_column_present":tag,"job_statuses":jobs,"lexical_roles":lexical,
        "parser_product_groups":{"scoped_nonnull_product_keys":groups,"repeated_product_groups":repeated_groups,
            "exact_equal_repeated_groups":equal_groups,"extra_jobs_with_equal_relative_payloads":equal_extra_jobs,
            "conflicting_or_non_candidate_groups":conflicting,
            "comparison":"ordered relative token and entity payload; original annotation strings, nullable morphology/TAG, offsets and heads",
            "parser_artifact_equality_checked":false,"source_literal_product_inverse_checked":false,
            "all_consumers_reference_only_ready":false,"deletion_authorized":false},
        "candidate_pnf":pnf,"shared_parser_bindings":bindings,"physical_relations_database_wide":physical,"physical_budget_paid":false,
        "scope":"selected original parser run; sibling succeeded product jobs across revisions; physical sizes database-wide",
        "source_byte_gap_inverse_measured_here":false,"writes_database":false,"semantic_omission_authorized":false}))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn normalization_is_not_original_lemma_or_surface_inverse(){
        let mut role=LexicalRole::default();
        role.add(2,Some("Straße".into()),2);
        role.add(2,Some("strasse".into()),1);
        role.add(2,None,3);
        let v=role.finish();
        assert_eq!(v["distinct_original_literals"],2);
        assert_eq!(v["distinct_normalized_literals"],1);
        assert_eq!(v["normalization_collision_classes"],1);
        assert_eq!(v["normalization_changed_occurrences"],2);
        assert_eq!(v["null_occurrences"],3);
        assert_eq!(v["normalized_dictionary_alone_is_exact"],false);
        let mut morph=LexicalRole::default();
        morph.add(0,Some("{}".into()),1);
        morph.add(0,None,1);
        assert_eq!(morph.finish()["null_occurrences"],1);
    }
}

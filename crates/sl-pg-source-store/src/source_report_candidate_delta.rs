//! Candidate incidence extension of the existing native source-report routing
//! owner. Same PostgreSQL, no reviewed algebra.relation or execution.dependency
//! writes. Historical original inverse, not semantic currentness or payment.
use crate::DatabaseConfig;
use postgres::{Client,NoTls,Transaction,IsolationLevel};
use serde_json::{json,Value};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

const DDL:&str=r#"
CREATE TABLE IF NOT EXISTS ingest.source_report_candidate_incidence(
 consumer_ref TEXT NOT NULL,request_ref TEXT NOT NULL,
 left_coordinate TEXT NOT NULL,right_coordinate TEXT NOT NULL,association JSONB NOT NULL,
 PRIMARY KEY(consumer_ref,request_ref),CHECK(left_coordinate<>right_coordinate),
 CHECK((association->'observation'->>'request_ref'=request_ref) IS TRUE),
 CHECK((association->'observation'->>'object_ref'=left_coordinate) IS TRUE),
 CHECK((association->'observation'->>'value_ref'=right_coordinate) IS TRUE),
 CHECK((association->'observation'->'candidate_only'='true'::jsonb) IS TRUE),
 CHECK((association->'observation'->'creates_semantic_authority'='false'::jsonb) IS TRUE),
 CHECK((association->'observation'->'claim_truth_promoted'='false'::jsonb) IS TRUE));
CREATE INDEX IF NOT EXISTS source_report_candidate_incidence_left_idx
 ON ingest.source_report_candidate_incidence(consumer_ref,left_coordinate,request_ref);
CREATE INDEX IF NOT EXISTS source_report_candidate_incidence_right_idx
 ON ingest.source_report_candidate_incidence(consumer_ref,right_coordinate,request_ref);
CREATE TABLE IF NOT EXISTS ingest.source_report_candidate_delta(
 consumer_ref TEXT NOT NULL,delta_ref TEXT NOT NULL,
 source_revision_ref TEXT NOT NULL REFERENCES ingest.generic_source_revision(source_revision_ref),
 parser_run_ref TEXT NOT NULL,source_sha256 TEXT NOT NULL,inventory_sha256 TEXT NOT NULL,
 article_route TEXT NOT NULL,association_count BIGINT NOT NULL CHECK(association_count>=0),
 nominations JSONB NOT NULL,sealed BOOLEAN NOT NULL DEFAULT FALSE,
 PRIMARY KEY(consumer_ref,delta_ref));
CREATE INDEX IF NOT EXISTS source_report_candidate_delta_source_idx
 ON ingest.source_report_candidate_delta(consumer_ref,source_revision_ref,parser_run_ref,article_route);
CREATE TABLE IF NOT EXISTS ingest.source_report_candidate_delta_member(
 consumer_ref TEXT NOT NULL,delta_ref TEXT NOT NULL,request_ref TEXT NOT NULL,
 PRIMARY KEY(consumer_ref,delta_ref,request_ref),
 FOREIGN KEY(consumer_ref,delta_ref) REFERENCES ingest.source_report_candidate_delta(consumer_ref,delta_ref),
 FOREIGN KEY(consumer_ref,request_ref) REFERENCES ingest.source_report_candidate_incidence(consumer_ref,request_ref));
CREATE INDEX IF NOT EXISTS source_report_candidate_delta_member_inverse_idx
 ON ingest.source_report_candidate_delta_member(consumer_ref,request_ref,delta_ref);

CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_head(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,genesis_ref text NOT NULL,
 sequence bigint NOT NULL DEFAULT 0 CHECK(sequence>=0),head_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref));
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_step(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 sequence bigint NOT NULL CHECK(sequence>0),prior_ref text NOT NULL,step_ref text NOT NULL,
 delta_ref text NOT NULL,active_route text NOT NULL,selection_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref),
 UNIQUE(consumer_ref,campaign_ref,sequence),UNIQUE(consumer_ref,campaign_ref,step_ref),
 FOREIGN KEY(consumer_ref,campaign_ref) REFERENCES ingest.source_report_campaign_head(consumer_ref,campaign_ref),
 FOREIGN KEY(consumer_ref,delta_ref) REFERENCES ingest.source_report_candidate_delta(consumer_ref,delta_ref));
CREATE INDEX IF NOT EXISTS source_report_campaign_step_delta_idx
 ON ingest.source_report_campaign_step(consumer_ref,campaign_ref,delta_ref,sequence);
CREATE TABLE IF NOT EXISTS ingest.source_report_campaign_nomination(
 consumer_ref text NOT NULL,campaign_ref text NOT NULL,operation_ref text NOT NULL,
 route text NOT NULL,witness_ref text NOT NULL,
 PRIMARY KEY(consumer_ref,campaign_ref,operation_ref,route,witness_ref),
 FOREIGN KEY(consumer_ref,campaign_ref,operation_ref)
 REFERENCES ingest.source_report_campaign_step(consumer_ref,campaign_ref,operation_ref));
CREATE INDEX IF NOT EXISTS source_report_campaign_nomination_route_idx
 ON ingest.source_report_campaign_nomination(consumer_ref,campaign_ref,route,operation_ref);
CREATE OR REPLACE FUNCTION ingest.guard_source_report_campaign_head() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_OP='UPDATE' THEN
  IF NEW.consumer_ref=OLD.consumer_ref AND NEW.campaign_ref=OLD.campaign_ref
     AND NEW.genesis_ref=OLD.genesis_ref AND NEW.sequence=OLD.sequence+1
     AND EXISTS(SELECT 1 FROM ingest.source_report_campaign_step s
       JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
       WHERE s.consumer_ref=OLD.consumer_ref AND s.campaign_ref=OLD.campaign_ref
       AND s.sequence=NEW.sequence AND s.prior_ref=OLD.head_ref AND s.step_ref=NEW.head_ref AND d.sealed)
  THEN RETURN NEW; END IF;
 END IF;
 RAISE EXCEPTION 'campaign head must advance through sealed consecutive source step';
END;
$$;
CREATE OR REPLACE FUNCTION ingest.guard_source_report_campaign_nomination() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE bad BOOLEAN;
BEGIN
 WITH locked AS MATERIALIZED(
  SELECT h.sequence AS head_sequence,h.head_ref,s.sequence AS step_sequence,s.prior_ref
  FROM (SELECT DISTINCT consumer_ref,campaign_ref,operation_ref FROM inserted_nominations) i
  JOIN ingest.source_report_campaign_step s USING(consumer_ref,campaign_ref,operation_ref)
  JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
  ORDER BY h.consumer_ref,h.campaign_ref FOR UPDATE OF h)
 SELECT COALESCE(bool_or(head_sequence+1<>step_sequence OR head_ref<>prior_ref),FALSE) INTO bad FROM locked;
 IF bad THEN RAISE EXCEPTION 'campaign nomination history is sealed'; END IF;
 RETURN NULL;
END;
$$;
CREATE OR REPLACE FUNCTION ingest.guard_source_candidate_delta_mutation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
 IF TG_TABLE_NAME='source_report_candidate_delta' AND TG_OP='UPDATE' THEN
  IF NOT OLD.sealed AND NEW.sealed AND (to_jsonb(OLD)-'sealed')=(to_jsonb(NEW)-'sealed') THEN RETURN NEW; END IF;
 END IF;
 RAISE EXCEPTION 'candidate source incidence history immutable';
END;
$$;
CREATE OR REPLACE FUNCTION ingest.guard_source_candidate_delta_members() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE bad BOOLEAN;
BEGIN
 WITH locked AS MATERIALIZED(
  SELECT d.sealed FROM ingest.source_report_candidate_delta d
  JOIN (SELECT DISTINCT consumer_ref,delta_ref FROM inserted_members) i USING(consumer_ref,delta_ref)
  ORDER BY d.consumer_ref,d.delta_ref FOR UPDATE OF d)
 SELECT COALESCE(bool_or(sealed),FALSE) INTO bad FROM locked;
 IF bad THEN RAISE EXCEPTION 'sealed candidate source delta'; END IF;
 RETURN NULL;
END;
$$;
DO $$
DECLARE t TEXT;
BEGIN
 FOREACH t IN ARRAY ARRAY['source_report_candidate_incidence','source_report_candidate_delta','source_report_candidate_delta_member','source_report_campaign_step','source_report_campaign_nomination'] LOOP
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=('ingest.'||t)::regclass AND tgname='guard_source_candidate_delta_mutation') THEN
 EXECUTE format('CREATE TRIGGER guard_source_candidate_delta_mutation BEFORE UPDATE OR DELETE ON ingest.%I FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_candidate_delta_mutation()',t);
 END IF;
 END LOOP;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_campaign_head'::regclass AND tgname='guard_source_report_campaign_head') THEN
 CREATE TRIGGER guard_source_report_campaign_head BEFORE UPDATE OR DELETE ON ingest.source_report_campaign_head
 FOR EACH ROW EXECUTE FUNCTION ingest.guard_source_report_campaign_head();
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_campaign_nomination'::regclass AND tgname='guard_source_report_campaign_nomination') THEN
 CREATE TRIGGER guard_source_report_campaign_nomination AFTER INSERT ON ingest.source_report_campaign_nomination
 REFERENCING NEW TABLE AS inserted_nominations FOR EACH STATEMENT EXECUTE FUNCTION ingest.guard_source_report_campaign_nomination();
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid='ingest.source_report_candidate_delta_member'::regclass AND tgname='guard_source_candidate_delta_members') THEN
 CREATE TRIGGER guard_source_candidate_delta_members AFTER INSERT ON ingest.source_report_candidate_delta_member
 REFERENCING NEW TABLE AS inserted_members FOR EACH STATEMENT EXECUTE FUNCTION ingest.guard_source_candidate_delta_members();
 END IF;
END;
$$;
"#;

fn pg(e:postgres::Error)->String{format!("{e:?}")}
fn field<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{
    v[k].as_str().filter(|s|!s.trim().is_empty()).ok_or_else(||format!("missing {k}"))
}
fn array<'a>(v:&'a Value,k:&str)->Result<&'a Vec<Value>,String>{
    v[k].as_array().ok_or_else(||format!("invalid {k}"))
}
fn coordinate(v:&Value)->Result<String,String>{
    let kind=field(v,"kind")?;
    if !matches!(kind,"Event"|"Mention"|"Entity"|"Article"|"Other"){return Err("unknown node kind".into());}
    Ok(format!("{}:{}",kind,field(v,"reference")?))
}
pub(crate) fn checked_rows(delta:&Value)->Result<BTreeMap<String,Value>,String>{
    if delta["schema"]!="slr.source-candidate-delta.v1"||delta["candidate_only"]!=true
        ||delta["proof_payment_created"]!=false||delta["world_truth_paid"]!=false{
        return Err("foreign candidate delta contract".into());
    }
    field(delta,"article_route")?;
    let mut rows=BTreeMap::new();
    for a in array(delta,"associations")?{
        let o=&a["observation"];
        let key=field(o,"request_ref")?;
        let left=coordinate(&a["left"])?;
        let right=coordinate(&a["right"])?;
        for f in ["source_ref","source_revision_ref","content_digest_ref","relation_ref"]{field(o,f)?;}
        if left==right||o["object_ref"]!=left||o["value_ref"]!=right
            ||o["retrieval_status"]!="Retrieved"||a["original"].is_null()
            ||o["candidate_only"]!=true||o["creates_semantic_authority"]!=false||o["claim_truth_promoted"]!=false{
            return Err("invalid candidate incidence".into());
        }
        let row=json!({"request_ref":key,"left_coordinate":left,"right_coordinate":right,"association":a});
        if let Some(prior)=rows.insert(key.to_owned(),row.clone()){
            if prior!=row{return Err("conflicting candidate request ref".into());}
        }
    }
    let mut last:Option<(&str,&str)>=None;
    for n in array(delta,"nominations")?{
        let pair=(field(n,"route")?,field(n,"witness_ref")?);
        if last.is_some_and(|p|p>=pair){return Err("noncanonical nominations".into());}
        last=Some(pair);
    }
    Ok(rows)
}
fn digest(v:&Value)->Result<String,String>{
    Ok(format!("sha256:{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))
}

/// Explicit migration; no per-source schema installation.
pub fn install_native_source_candidate_delta(config:&DatabaseConfig)->Result<(),String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.transaction().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    tx.batch_execute(DDL).map_err(pg)?;
    tx.batch_execute(crate::source_report_acquisition::DDL).map_err(pg)?;
    tx.batch_execute(crate::source_report_campaign_import::DDL).map_err(pg)?;
    crate::source_report_campaign_import::install_public_wikidata_products_on_tx(&mut tx)?;
    tx.batch_execute(crate::source_report_acquisition::RENDER_DDL).map_err(pg)?;
    tx.batch_execute(crate::source_report_route_index::DDL).map_err(pg)?;
    tx.batch_execute(crate::source_report_provider_records::DDL).map_err(pg)?;
    tx.batch_execute(crate::source_report_registered_work::DDL).map_err(pg)?;
    // Existing formal owner may already be installed. This is an explicit
    // schema migration, never a per-source or routing hot-path DDL.
    tx.batch_execute("DO $$ BEGIN IF to_regclass('formal_bridge.demand') IS NOT NULL THEN
        CREATE INDEX IF NOT EXISTS formal_bridge_demand_consumer_residual_proposition_idx
        ON formal_bridge.demand(consumer_ref,residual_ref,proposition_ref,demand_ref);
        CREATE INDEX IF NOT EXISTS formal_bridge_demand_source_revision_idx
        ON formal_bridge.demand USING gin(source_revision_refs);
        END IF; END; $$;").map_err(pg)?;
    tx.commit().map_err(pg)
}


fn campaign_request(v:&Value)->Result<(&str,&str,i64,&str,&str,&str),String>{
    if v["schema"]!="slr.candidate-campaign-step.v1"{return Err("foreign campaign step schema".into());}
    let sequence=v["expected_sequence"].as_i64().filter(|n|*n>=0).ok_or("invalid expected sequence")?;
    Ok((field(v,"campaign_ref")?,field(v,"operation_ref")?,sequence,field(v,"expected_head_ref")?,
        field(v,"active_route")?,field(v,"selection_ref")?))
}

/// Explicit empty publication chain initialization. Genesis is an operator
/// supplied immutable scope pin, NOT an assertion that legacy campaign state
/// has been migrated. Existing chains cannot be reset or rebound.
pub fn initialize_native_candidate_campaign(config:&DatabaseConfig,consumer:&str,campaign:&str,genesis:&str)
    ->Result<Value,String>{
    if [consumer,campaign,genesis].iter().any(|s|s.trim().is_empty()){return Err("empty campaign scope".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    let head=digest(&json!(["slr.candidate-campaign-genesis.v1",consumer,campaign,genesis]))?;
    tx.execute("INSERT INTO ingest.source_report_campaign_head(consumer_ref,campaign_ref,genesis_ref,head_ref)
        VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",&[&consumer,&campaign,&genesis,&head]).map_err(pg)?;
    let row=tx.query_one("SELECT genesis_ref,sequence,head_ref FROM ingest.source_report_campaign_head
        WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",&[&consumer,&campaign]).map_err(pg)?;
    if row.get::<_,String>(0)!=genesis{return Err("campaign genesis changed".into());}
    let result=json!({"schema":"slr.candidate-campaign-head.v1","consumer_ref":consumer,"campaign_ref":campaign,
        "genesis_ref":genesis,"sequence":row.get::<_,i64>(1),"head_ref":row.get::<_,String>(2),
        "legacy_migration_paid":false,"candidate_only":true});
    tx.commit().map_err(pg)?;Ok(result)
}

/// Source-publication checkpoint, not the entire acquisition/lease scheduler.
/// Replay uses immutable operation identity before CAS, including when a later
/// head exists. Stale or changed operation rolls back the original transaction.
fn advance_campaign_on_tx(tx:&mut Transaction<'_>,consumer:&str,delta_ref:&str,request:&Value,
    nominations:&Value)->Result<Value,String>{
    let (campaign,operation,expected,prior,active,selection)=campaign_request(request)?;
    let next=expected.checked_add(1).ok_or("campaign sequence overflow")?;
    let step=digest(&json!(["slr.candidate-campaign-step.v1",consumer,campaign,operation,next,prior,delta_ref,active,selection]))?;
    let head=tx.query_opt("SELECT sequence,head_ref FROM ingest.source_report_campaign_head
        WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",&[&consumer,&campaign]).map_err(pg)?
        .ok_or("uninitialized campaign publication scope")?;
    let current:i64=head.get(0);let current_ref:String=head.get(1);
    let existing=tx.query_opt("SELECT sequence,prior_ref,step_ref,delta_ref,active_route,selection_ref
        FROM ingest.source_report_campaign_step WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3",
        &[&consumer,&campaign,&operation]).map_err(pg)?;
    let replay=existing.is_some();
    if let Some(r)=existing{
        if r.get::<_,i64>(0)!=next||r.get::<_,String>(1)!=prior||r.get::<_,String>(2)!=step
          ||r.get::<_,String>(3)!=delta_ref||r.get::<_,String>(4)!=active||r.get::<_,String>(5)!=selection
          ||current<next||(current==next&&current_ref!=step){
            return Err("changed campaign operation replay".into());
        }
    }else{
        if current!=expected||current_ref!=prior{return Err("stale campaign checkpoint".into());}
        tx.execute("INSERT INTO ingest.source_report_campaign_step
          (consumer_ref,campaign_ref,operation_ref,sequence,prior_ref,step_ref,delta_ref,active_route,selection_ref)
          VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)",
          &[&consumer,&campaign,&operation,&next,&prior,&step,&delta_ref,&active,&selection]).map_err(pg)?;
        let count=tx.execute("INSERT INTO ingest.source_report_campaign_nomination
          (consumer_ref,campaign_ref,operation_ref,route,witness_ref)
          SELECT $1,$2,$3,x.route,x.witness_ref FROM jsonb_to_recordset($4::jsonb) AS x(route text,witness_ref text)",
          &[&consumer,&campaign,&operation,nominations]).map_err(pg)?;
        if count!=nominations.as_array().ok_or("invalid nominations")?.len() as u64{return Err("nomination count mismatch".into());}
        if tx.execute("UPDATE ingest.source_report_campaign_head SET sequence=$4,head_ref=$5
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND sequence=$3 AND head_ref=$6",
          &[&consumer,&campaign,&expected,&next,&step,&prior]).map_err(pg)?!=1{return Err("campaign CAS lost".into());}
    }
    let rows=tx.query("SELECT route,witness_ref FROM ingest.source_report_campaign_nomination
        WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3
        ORDER BY route COLLATE \"C\",witness_ref COLLATE \"C\"",&[&consumer,&campaign,&operation]).map_err(pg)?;
    let reopened=rows.iter().map(|r|json!({"route":r.get::<_,String>(0),"witness_ref":r.get::<_,String>(1)})).collect::<Vec<_>>();
    if json!(reopened)!=*nominations{return Err("campaign nomination inverse changed".into());}
    Ok(json!({"schema":"slr.candidate-campaign-step-receipt.v1","campaign_ref":campaign,
        "operation_ref":operation,"sequence":next,"prior_ref":prior,"step_ref":step,"delta_ref":delta_ref,
        "active_route":active,"selection_ref":selection,"exact_replay":replay,
        "head_advanced":!replay,"nomination_count":reopened.len(),"candidate_only":true,
        "current_sequence":if replay{current}else{next},"current_head_ref":if replay{&current_ref}else{&step},
        "registered_dependency_dispatch_paid":false,"legacy_migration_paid":false}))
}

/// Read one scope head; no campaign or world inventory.
pub fn inspect_native_candidate_campaign(config:&DatabaseConfig,consumer:&str,campaign:&str)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().read_only(true).start().map_err(pg)?;
    let row=tx.query_opt("SELECT genesis_ref,sequence,head_ref FROM ingest.source_report_campaign_head
        WHERE consumer_ref=$1 AND campaign_ref=$2",&[&consumer,&campaign]).map_err(pg)?.ok_or("unknown campaign")?;
    let v=json!({"schema":"slr.candidate-campaign-head.v1","consumer_ref":consumer,"campaign_ref":campaign,
        "genesis_ref":row.get::<_,String>(0),"sequence":row.get::<_,i64>(1),"head_ref":row.get::<_,String>(2),
        "legacy_migration_paid":false,"candidate_only":true});
    tx.rollback().map_err(pg)?;Ok(v)
}

/// Private to native source transaction. Caller must have checked the exact
/// original source/parser/PNF inventory; this function cannot grant authority.
pub(crate) fn publish_on_tx(tx:&mut Transaction<'_>,consumer:&str,revision:&str,parser:&str,
    source_sha:&str,inventory:&str,delta:&Value)->Result<Value,String>{
    if [consumer,revision,parser,source_sha,inventory].iter().any(|x|x.trim().is_empty()){
        return Err("empty source scope".into());
    }
    let isolation:String=tx.query_one("SHOW transaction_isolation",&[]).map_err(pg)?.get(0);
    if isolation!="serializable"{return Err("candidate delta requires serializable original producer".into());}
    let rows=checked_rows(delta)?;
    let ordered=rows.values().collect::<Vec<_>>();
    let route=field(delta,"article_route")?;
    let nominations=&delta["nominations"];
    let delta_ref=digest(&json!([consumer,revision,parser,source_sha,inventory,route,&ordered,nominations]))?;
    let count=i64::try_from(rows.len()).map_err(|_|"candidate count overflow".to_owned())?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended($1,13))",&[&consumer]).map_err(pg)?;
    let prior=tx.query_opt("SELECT source_revision_ref,parser_run_ref,source_sha256,inventory_sha256,article_route,
      association_count,nominations,sealed FROM ingest.source_report_candidate_delta WHERE consumer_ref=$1 AND delta_ref=$2",
      &[&consumer,&delta_ref]).map_err(pg)?;
    let mut inserted=0;
    if let Some(p)=&prior{
        if p.get::<_,String>(0)!=revision||p.get::<_,String>(1)!=parser||p.get::<_,String>(2)!=source_sha
            ||p.get::<_,String>(3)!=inventory||p.get::<_,String>(4)!=route||p.get::<_,i64>(5)!=count
            ||p.get::<_,Value>(6)!=*nominations||!p.get::<_,bool>(7){
            return Err("changed or unsealed candidate delta replay".into());
        }
    }else{
        inserted=tx.execute("INSERT INTO ingest.source_report_candidate_incidence
          (consumer_ref,request_ref,left_coordinate,right_coordinate,association)
          SELECT $1,x.* FROM jsonb_to_recordset($2::jsonb)
          AS x(request_ref text,left_coordinate text,right_coordinate text,association jsonb)
          ON CONFLICT(consumer_ref,request_ref) DO NOTHING",&[&consumer,&json!(ordered)]).map_err(pg)?;
        tx.execute("INSERT INTO ingest.source_report_candidate_delta
          (consumer_ref,delta_ref,source_revision_ref,parser_run_ref,source_sha256,inventory_sha256,article_route,association_count,nominations)
          VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)",
          &[&consumer,&delta_ref,&revision,&parser,&source_sha,&inventory,&route,&count,nominations]).map_err(pg)?;
        let refs=rows.keys().cloned().collect::<Vec<_>>();
        let members=tx.execute("INSERT INTO ingest.source_report_candidate_delta_member
          (consumer_ref,delta_ref,request_ref) SELECT $1,$2,unnest($3::text[])",
          &[&consumer,&delta_ref,&refs]).map_err(pg)?;
        if members!=rows.len() as u64{return Err("candidate member count mismatch".into());}
    }
    let reopened=tx.query("SELECT i.request_ref,i.left_coordinate,i.right_coordinate,i.association
      FROM ingest.source_report_candidate_delta_member m
      JOIN ingest.source_report_candidate_incidence i USING(consumer_ref,request_ref)
      WHERE m.consumer_ref=$1 AND m.delta_ref=$2",&[&consumer,&delta_ref]).map_err(pg)?;
    if reopened.len()!=rows.len(){return Err("candidate membership changed".into());}
    for r in reopened{
        let key:String=r.get(0);
        let actual=json!({"request_ref":key,"left_coordinate":r.get::<_,String>(1),
            "right_coordinate":r.get::<_,String>(2),"association":r.get::<_,Value>(3)});
        if rows.get(&key)!=Some(&actual){return Err("conflicting durable candidate incidence".into());}
    }
    if prior.is_none()&&tx.execute("UPDATE ingest.source_report_candidate_delta SET sealed=true
        WHERE consumer_ref=$1 AND delta_ref=$2 AND NOT sealed",&[&consumer,&delta_ref]).map_err(pg)?!=1{
        return Err("candidate delta sealing mismatch".into());
    }
    let enrichment=match delta.get("source_enrichment"){
        Some(request)=>{
            if delta.get("source_representation").is_some()||delta.get("campaign_step").is_some(){
                return Err("enrichment must not advance source history".into());}
            if request["article_route"]!=route{return Err("foreign enrichment article route".into());}
            Some(crate::source_report_provider_records::bind_source_enrichment_on_tx(tx,consumer,revision,parser,&delta_ref,request,nominations)?)
        },
        None=>None,
    };
    let representation=match delta.get("source_representation"){
        Some(request)=>{
            if delta.get("campaign_step").is_some(){return Err("source representation cannot advance discovery".into());}
            let mut bound=crate::source_report_provider_records::bind_source_representation_on_tx(tx,consumer,revision,parser,&delta_ref,request)?;
            bound["registered_source_work"]=crate::source_report_registered_work::nominate_represented_source_work_on_tx(
                tx,consumer,revision,field(request,"campaign_ref")?,field(request,"operation_ref")?,&delta_ref)?;
            Some(bound)
        },
        None=>None,
    };
    let campaign_step=match delta.get("campaign_step"){
        Some(request)=>{
            if request["consumer_ref"]!=consumer||request["source_revision_ref"]!=revision||request["parser_run_ref"]!=parser{
                return Err("foreign campaign source scope".into());
            }
            if crate::source_report_route_index::adopted(tx,consumer,field(request,"campaign_ref")?)?{
                crate::source_report_route_index::validate_event_coordinates(delta)?;
            }
            let strict=request.get("acquisition_operation_ref").is_some();
            if strict{
                crate::source_report_acquisition::verify_acquisition_on_tx(tx,consumer,revision,request)?;
            }else{
                crate::source_report_acquisition::guard_legacy_campaign_step(tx,consumer,request)?;
            }
            let mut step=advance_campaign_on_tx(tx,consumer,&delta_ref,request,nominations)?;
            crate::source_report_provider_records::seal_step_provider_refs_on_tx(tx,consumer,request,&step)?;
            crate::source_report_route_index::publish_route_nominations_on_tx(tx,consumer,request,nominations,&step)?;
            let work=crate::source_report_registered_work::nominate_registered_source_work_on_tx(tx,consumer,revision,request,&step)?;
            step["registered_source_work"]=work;
            if strict{crate::source_report_acquisition::mark_acquisition_published_on_tx(tx,consumer,request,&step)?;}
            Some(step)
        },
        None=>None,
    };
    let advanced=campaign_step.as_ref().is_some_and(|r|r["head_advanced"]==true);
    Ok(json!({"schema":"slr.native-source-candidate-delta-receipt.v1","consumer_ref":consumer,
        "delta_ref":delta_ref,"source_revision_ref":revision,"parser_run_ref":parser,"source_sha256":source_sha,
        "inventory_sha256":inventory,"article_route":route,"association_count":count,"new_incidence_rows":inserted,
        "new_delta":prior.is_none(),"exact_source_delta_readback":true,"candidate_only":true,
        "world_truth_paid":false,"proof_payment_created":false,"campaign_checkpoint_advanced":advanced,
        "candidate_campaign_step":campaign_step,"source_representation":representation,"source_enrichment":enrichment}))
}

/// Bounded endpoint lookup. Only sealed historical candidate observations;
/// no currentness or registered dependency assertion.
pub fn read_native_source_candidate_neighbours(config:&DatabaseConfig,consumer:&str,
    coordinates:&[String],limit:usize)->Result<Value,String>{
    if consumer.trim().is_empty()||coordinates.is_empty()||coordinates.iter().any(|s|s.trim().is_empty())
        ||!(1..=10000).contains(&limit){return Err("invalid candidate neighbour scope".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let cap=(limit+1) as i64;
    let rows=tx.query("SELECT i.request_ref,i.association FROM ingest.source_report_candidate_incidence i JOIN (
        SELECT request_ref FROM ingest.source_report_candidate_incidence WHERE consumer_ref=$1 AND left_coordinate=ANY($2::text[])
        UNION SELECT request_ref FROM ingest.source_report_candidate_incidence WHERE consumer_ref=$1 AND right_coordinate=ANY($2::text[])
      ) hit USING(request_ref) WHERE i.consumer_ref=$1 AND EXISTS(
        SELECT 1 FROM ingest.source_report_candidate_delta_member m JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
        WHERE m.consumer_ref=i.consumer_ref AND m.request_ref=i.request_ref AND d.sealed)
      ORDER BY i.request_ref LIMIT $3",&[&consumer,&coordinates,&cap]).map_err(pg)?;
    let truncated=rows.len()>limit;
    let associations=rows.into_iter().take(limit).map(|r|r.get::<_,Value>(1)).collect::<Vec<_>>();
    tx.rollback().map_err(pg)?;
    Ok(json!({"schema":"slr.native-source-candidate-neighbours.v1","consumer_ref":consumer,
        "associations":associations,"truncated":truncated,"candidate_only":true,
        "historical_observations_only":true,"proof_payment_created":false}))
}

/// Exact source-local recovery/export. Requires the committed delta identity,
/// never selects an arbitrary "latest" among historical provider observations.
/// Recomputes the same digest over sealed scope, nominations and original rows.
pub fn reopen_native_source_candidate_delta(config:&DatabaseConfig,consumer:&str,delta_ref:&str)->Result<Value,String>{
    if consumer.trim().is_empty()||delta_ref.trim().is_empty(){return Err("empty candidate delta identity".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let p=tx.query_opt("SELECT source_revision_ref,parser_run_ref,source_sha256,inventory_sha256,article_route,
        association_count,nominations,sealed FROM ingest.source_report_candidate_delta
        WHERE consumer_ref=$1 AND delta_ref=$2",&[&consumer,&delta_ref]).map_err(pg)?
        .ok_or("unknown candidate delta")?;
    if !p.get::<_,bool>(7){return Err("unsealed candidate delta".into());}
    let (revision,parser,source_sha,inventory,route):(String,String,String,String,String)=
        (p.get(0),p.get(1),p.get(2),p.get(3),p.get(4));
    let count=p.get::<_,i64>(5);
    let nominations=p.get::<_,Value>(6);
    let rows=tx.query("SELECT i.request_ref,i.left_coordinate,i.right_coordinate,i.association
      FROM ingest.source_report_candidate_delta_member m
      JOIN ingest.source_report_candidate_incidence i USING(consumer_ref,request_ref)
      WHERE m.consumer_ref=$1 AND m.delta_ref=$2 ORDER BY i.request_ref COLLATE \"C\"",
      &[&consumer,&delta_ref]).map_err(pg)?;
    if i64::try_from(rows.len()).ok()!=Some(count){return Err("candidate delta count changed".into());}
    let mut inverse=BTreeMap::new();
    for r in rows{
        let key:String=r.get(0);
        let row=json!({"request_ref":key,"left_coordinate":r.get::<_,String>(1),
            "right_coordinate":r.get::<_,String>(2),"association":r.get::<_,Value>(3)});
        if inverse.insert(key,row).is_some(){return Err("duplicate candidate inverse".into());}
    }
    let associations=inverse.values().map(|r|r["association"].clone()).collect::<Vec<_>>();
    let delta=json!({"schema":"slr.source-candidate-delta.v1","article_route":route,
        "associations":associations,"nominations":nominations,"candidate_only":true,
        "proof_payment_created":false,"world_truth_paid":false});
    if checked_rows(&delta)?!=inverse{return Err("candidate inverse coordinate mismatch".into());}
    let ordered=inverse.values().collect::<Vec<_>>();
    if digest(&json!([consumer,revision,parser,source_sha,inventory,route,&ordered,nominations]))?!=delta_ref{
        return Err("candidate delta digest mismatch".into());
    }
    tx.rollback().map_err(pg)?;
    Ok(json!({"schema":"slr.native-source-candidate-delta-reopen.v1","consumer_ref":consumer,
        "delta_ref":delta_ref,"source_revision_ref":revision,"parser_run_ref":parser,
        "source_sha256":source_sha,"inventory_sha256":inventory,"delta":delta,
        "exact_source_delta_readback":true,"candidate_only":true,"proof_payment_created":false,
        "campaign_checkpoint_advanced":false}))
}


/// Bounded candidate neighbourhood in one pinned campaign snapshot. The
/// scope is the committed publication prefix, not all consumer observations.
pub fn read_native_candidate_campaign_neighbourhood(config:&DatabaseConfig,consumer:&str,campaign:&str,
    sequence:i64,head_ref:&str,seeds:&[String],max_hops:usize,max_edges:usize,max_nodes:usize)->Result<Value,String>{
    if [consumer,campaign,head_ref].iter().any(|s|s.trim().is_empty())||sequence<0||seeds.is_empty()
      ||seeds.iter().any(|s|s.trim().is_empty())||max_hops>64||!(1..=10000).contains(&max_edges)
      ||!(1..=10000).contains(&max_nodes){return Err("invalid campaign neighbourhood scope".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let h=tx.query_opt("SELECT sequence,head_ref FROM ingest.source_report_campaign_head
      WHERE consumer_ref=$1 AND campaign_ref=$2",&[&consumer,&campaign]).map_err(pg)?.ok_or("unknown campaign")?;
    if h.get::<_,i64>(0)!=sequence||h.get::<_,String>(1)!=head_ref{return Err("stale campaign head".into());}
    let mut visited:BTreeSet<String>=seeds.iter().cloned().collect();
    if visited.len()>max_nodes{return Err("seed set exceeds budget".into());}
    let mut frontier=visited.clone();let mut edges=BTreeMap::<String,Value>::new();
    let mut truncated=false;let mut waves=0;
    for _ in 0..max_hops{
        if frontier.is_empty(){break;}
        let coords=frontier.iter().cloned().collect::<Vec<_>>();
        let seen=edges.keys().cloned().collect::<Vec<_>>();
        let remaining=max_edges-edges.len();let cap=(remaining+1) as i64;
        let rows=tx.query("SELECT i.request_ref,i.left_coordinate,i.right_coordinate,i.association
          FROM ingest.source_report_candidate_incidence i JOIN (
            SELECT request_ref FROM ingest.source_report_candidate_incidence WHERE consumer_ref=$1 AND left_coordinate=ANY($2::text[])
            UNION SELECT request_ref FROM ingest.source_report_candidate_incidence WHERE consumer_ref=$1 AND right_coordinate=ANY($2::text[])
          ) hit USING(request_ref)
          WHERE i.consumer_ref=$1 AND NOT(i.request_ref=ANY($3::text[])) AND (EXISTS(
            SELECT 1 FROM ingest.source_report_candidate_delta_member m
            JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
            JOIN ingest.source_report_campaign_step s USING(consumer_ref,delta_ref)
            WHERE m.consumer_ref=i.consumer_ref AND m.request_ref=i.request_ref AND d.sealed
              AND s.campaign_ref=$4 AND s.sequence<=$5) OR EXISTS(
            SELECT 1 FROM ingest.source_report_candidate_delta_member m
            JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
            JOIN ingest.source_report_discovery_enrichment e USING(consumer_ref,delta_ref)
            JOIN ingest.source_report_campaign_step s USING(consumer_ref,campaign_ref,operation_ref)
            WHERE m.consumer_ref=i.consumer_ref AND m.request_ref=i.request_ref AND d.sealed
              AND e.campaign_ref=$4 AND s.sequence<=$5) OR EXISTS(
            SELECT 1 FROM ingest.source_report_campaign_baseline_edge b WHERE b.consumer_ref=i.consumer_ref
              AND b.campaign_ref=$4 AND b.request_ref=i.request_ref))
          ORDER BY i.request_ref COLLATE \"C\" LIMIT $6",
          &[&consumer,&coords,&seen,&campaign,&sequence,&cap]).map_err(pg)?;
        waves+=1;
        if rows.len()>remaining{truncated=true;}
        let mut next=BTreeSet::new();
        for r in rows.into_iter().take(remaining){
            let key:String=r.get(0);let left:String=r.get(1);let right:String=r.get(2);let a:Value=r.get(3);
            if (!frontier.contains(&left)&&!frontier.contains(&right))||coordinate(&a["left"])?!=left
              ||coordinate(&a["right"])?!=right||field(&a["observation"],"request_ref")?!=key{
                return Err("candidate endpoint inverse mismatch".into());
            }
            let new=[&left,&right].into_iter().filter(|n|!visited.contains(*n)).count();
            if visited.len()+new>max_nodes{truncated=true;continue;}
            for n in [left,right]{if visited.insert(n.clone()){next.insert(n);}}
            edges.insert(key,a);
        }
        if truncated{break;}
        frontier=next;
    }
    tx.rollback().map_err(pg)?;
    Ok(json!({"schema":"slr.candidate-campaign-neighbourhood.v1","consumer_ref":consumer,"campaign_ref":campaign,
        "sequence":sequence,"head_ref":head_ref,"associations":edges.into_values().collect::<Vec<_>>(),
        "visited_coordinates":visited,"query_waves":waves,"max_hops":max_hops,"truncated":truncated,
        "complete_within_requested_hops":!truncated,"candidate_only":true,"historical_observations_only":true,
        "proof_payment_created":false,"actual_examined_rows_measured":false}))
}

/// Exact operation recovery; never guesses the latest historical receipt.
pub fn reopen_native_candidate_campaign_step(config:&DatabaseConfig,consumer:&str,campaign:&str,operation:&str)->Result<Value,String>{
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'").map_err(pg)?;
    let r=tx.query_opt("SELECT s.sequence,s.prior_ref,s.step_ref,s.delta_ref,s.active_route,s.selection_ref,
        h.sequence,h.head_ref,d.nominations,d.sealed
        FROM ingest.source_report_campaign_step s JOIN ingest.source_report_campaign_head h USING(consumer_ref,campaign_ref)
        JOIN ingest.source_report_candidate_delta d USING(consumer_ref,delta_ref)
        WHERE s.consumer_ref=$1 AND s.campaign_ref=$2 AND s.operation_ref=$3",
        &[&consumer,&campaign,&operation]).map_err(pg)?.ok_or("unknown campaign operation")?;
    let seq:i64=r.get(0);let prior:String=r.get(1);let step:String=r.get(2);let delta:String=r.get(3);
    let active:String=r.get(4);let selection:String=r.get(5);let current:i64=r.get(6);let current_ref:String=r.get(7);
    if !r.get::<_,bool>(9)||current<seq||(current==seq&&current_ref!=step)
      ||digest(&json!(["slr.candidate-campaign-step.v1",consumer,campaign,operation,seq,prior,delta,active,selection]))?!=step{
        return Err("campaign step inverse mismatch".into());}
    let rows=tx.query("SELECT route,witness_ref FROM ingest.source_report_campaign_nomination
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 ORDER BY route COLLATE \"C\",witness_ref COLLATE \"C\"",
      &[&consumer,&campaign,&operation]).map_err(pg)?;
    let nominations=rows.iter().map(|r|json!({"route":r.get::<_,String>(0),"witness_ref":r.get::<_,String>(1)})).collect::<Vec<_>>();
    if json!(nominations)!=r.get::<_,Value>(8){return Err("campaign nomination inverse mismatch".into());}
    let provider_refs=tx.query("SELECT kind,record_key,payload_sha256 FROM ingest.source_report_campaign_step_provider
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 ORDER BY kind,record_key",
      &[&consumer,&campaign,&operation]).map_err(pg)?.into_iter()
      .map(|r|json!({"kind":r.get::<_,String>(0),"record_key":r.get::<_,String>(1),
          "payload_sha256":r.get::<_,String>(2)})).collect::<Vec<_>>();
    let source_only:bool=tx.query_one("SELECT EXISTS(SELECT 1 FROM ingest.source_report_provider_workset
      WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND source_only_step_ref=$4)",
      &[&consumer,&campaign,&operation,&step]).map_err(pg)?.get(0);
    if source_only&&!provider_refs.is_empty(){return Err("source-only step has foreign exhaustive readset".into());}
    tx.rollback().map_err(pg)?;
    Ok(json!({"schema":"slr.candidate-campaign-step-reopen.v1","consumer_ref":consumer,"campaign_ref":campaign,
      "operation_ref":operation,"sequence":seq,"prior_ref":prior,"step_ref":step,"delta_ref":delta,
      "active_route":active,"selection_ref":selection,"nominations":nominations,
      "provider_record_refs":provider_refs,"source_only_publication":source_only,
      "exhaustive_provider_readset_sealed":!source_only&&!provider_refs.is_empty(),"current_sequence":current,"current_head_ref":current_ref,"candidate_only":true,"legacy_migration_paid":false,
      "registered_dependency_dispatch_paid":false}))
}

#[cfg(test)]
mod tests{
    use super::*;
    fn edge()->Value{json!({"left":{"kind":"Article","reference":"a"},"right":{"kind":"Mention","reference":"b"},
        "observation":{"request_ref":"e","object_ref":"Article:a","value_ref":"Mention:b","relation_ref":"candidate:mention",
            "source_ref":"s","source_revision_ref":"r","content_digest_ref":"sha256:x","retrieval_status":"Retrieved",
            "candidate_only":true,"creates_semantic_authority":false,"claim_truth_promoted":false},"original":{"raw_ref":"x"}})}
    fn delta(rows:Vec<Value>)->Value{json!({"schema":"slr.source-candidate-delta.v1","article_route":"a",
        "associations":rows,"nominations":[],"candidate_only":true,"proof_payment_created":false,"world_truth_paid":false})}
    #[test] fn exact_replay_and_conflicts(){
        let e=edge();assert_eq!(checked_rows(&delta(vec![e.clone(),e.clone()])).unwrap().len(),1);
        let mut other=e.clone();other["original"]["raw_ref"]=json!("y");
        assert!(checked_rows(&delta(vec![e.clone(),other])).is_err());
        let mut promoted=e.clone();promoted["observation"]["claim_truth_promoted"]=json!(true);
        assert!(checked_rows(&delta(vec![promoted])).is_err());
        let mut wrong=e;wrong["right"]["reference"]=json!("other");
        assert!(checked_rows(&delta(vec![wrong])).is_err());
    }

    #[test]
    fn campaign_request_requires_nonnegative_predecessor_and_exact_identity(){
        let mut v=json!({"schema":"slr.candidate-campaign-step.v1","campaign_ref":"c","operation_ref":"op",
            "expected_sequence":0,"expected_head_ref":"genesis","active_route":"a","selection_ref":"sel"});
        assert_eq!(campaign_request(&v).unwrap(),("c","op",0,"genesis","a","sel"));
        v["expected_sequence"]=json!(-1);assert!(campaign_request(&v).is_err());
        v["expected_sequence"]=json!(0);v["selection_ref"]=json!("");assert!(campaign_request(&v).is_err());
    }

    #[test]
    #[ignore = "requires installed graph schema and SLR_GRAPH_TEST_SOURCE_REVISION in local PG"]
    fn pg_campaign_cas_replay_stale_and_rollback(){
        let config=crate::load_database_config(None).unwrap();
        let revision=std::env::var("SLR_GRAPH_TEST_SOURCE_REVISION").unwrap();
        let mut db=Client::connect(config.database_url(),NoTls).unwrap();
        let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().unwrap();
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").unwrap();
        let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,&revision).unwrap();
        let consumer=format!("test:campaign-cas:{}:{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        tx.execute("INSERT INTO ingest.source_report_campaign_head(consumer_ref,campaign_ref,genesis_ref,head_ref)
            VALUES($1,'campaign','genesis','head0')",&[&consumer]).unwrap();
        let request=|op:&str,sequence:i64,prior:&str|json!({"schema":"slr.candidate-campaign-step.v1",
            "consumer_ref":consumer,"source_revision_ref":revision,"parser_run_ref":"test:parser",
            "campaign_ref":"campaign","operation_ref":op,"expected_sequence":sequence,
            "expected_head_ref":prior,"active_route":"a","selection_ref":"selection"});
        let mut d=delta(vec![edge()]);
        d["nominations"]=json!([{"route":"b","witness_ref":"original:witness"}]);
        d["campaign_step"]=request("op1",0,"head0");
        let first=publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&d).unwrap();
        let h=first["candidate_campaign_step"]["step_ref"].as_str().unwrap();
        assert_eq!(first["campaign_checkpoint_advanced"],true);
        let replay=publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&d).unwrap();
        assert_eq!(replay["candidate_campaign_step"]["exact_replay"],true);
        assert_eq!(replay["campaign_checkpoint_advanced"],false);
        let mut second=d.clone();second["campaign_step"]=request("op2",1,h);
        let second=publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&second).unwrap();
        assert_eq!(second["candidate_campaign_step"]["sequence"],2);
        let old=publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&d).unwrap();
        assert_eq!(old["candidate_campaign_step"]["current_sequence"],2);
        assert_eq!(old["candidate_campaign_step"]["sequence"],1);
        tx.batch_execute("SAVEPOINT stale").unwrap();
        let mut stale=d.clone();stale["campaign_step"]=request("stale",0,"head0");
        assert!(publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&stale).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT stale").unwrap();
        tx.batch_execute("SAVEPOINT changed").unwrap();
        let mut changed=d.clone();changed["campaign_step"]["selection_ref"]=json!("different");
        assert!(publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&changed).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT changed").unwrap();
        tx.batch_execute("SAVEPOINT late").unwrap();
        assert!(tx.execute("INSERT INTO ingest.source_report_campaign_nomination VALUES($1,'campaign','op1','late','late')",&[&consumer]).is_err());
        tx.batch_execute("ROLLBACK TO SAVEPOINT late").unwrap();
        let count:i64=tx.query_one("SELECT count(*) FROM ingest.source_report_campaign_step WHERE consumer_ref=$1",&[&consumer]).unwrap().get(0);
        assert_eq!(count,2);
        tx.rollback().unwrap();
        for table in ["source_report_campaign_head","source_report_campaign_step","source_report_campaign_nomination",
            "source_report_candidate_incidence","source_report_candidate_delta","source_report_candidate_delta_member"]{
            let count:i64=db.query_one(&format!("SELECT count(*) FROM ingest.{table} WHERE consumer_ref=$1"),&[&consumer]).unwrap().get(0);
            assert_eq!(count,0);
        }
    }

    // Explicit operator test: installed schema and existing native source FK.
    // Synthetic candidate payload, always rolled back; does not establish
    // original producer correspondence or live workload acceptance.
    #[test]
    #[ignore = "requires installed graph schema and SLR_GRAPH_TEST_SOURCE_REVISION in local PG"]
    fn pg_candidate_delta_replay_and_rollback(){
        let config=crate::load_database_config(None).unwrap();
        let revision=std::env::var("SLR_GRAPH_TEST_SOURCE_REVISION").unwrap();
        let mut db=Client::connect(config.database_url(),NoTls).unwrap();
        let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().unwrap();
        tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").unwrap();
        let (source,_)=crate::generic_source_content_store::load_generic_text_source_on_client(&mut tx,&revision).unwrap();
        let consumer=format!("test:source-candidate-delta:{}:{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let e=edge();
        let d=delta(vec![e.clone()]);
        let first=publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&d).unwrap();
        assert_eq!(first["new_incidence_rows"],1);
        assert_eq!(first["new_delta"],true);
        let second=publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&d).unwrap();
        assert_eq!(second["delta_ref"],first["delta_ref"]);
        assert_eq!(second["new_incidence_rows"],0);
        assert_eq!(second["new_delta"],false);
        let mut changed=e;changed["original"]["raw_ref"]=json!("conflict");
        assert!(publish_on_tx(&mut tx,&consumer,&revision,"test:parser",&source.content_digest_ref,"test:inventory",&delta(vec![changed])).is_err());
        tx.rollback().unwrap();
        for table in ["source_report_candidate_incidence","source_report_candidate_delta","source_report_candidate_delta_member"]{
            let count:i64=db.query_one(&format!("SELECT count(*) FROM ingest.{table} WHERE consumer_ref=$1"),&[&consumer]).unwrap().get(0);
            assert_eq!(count,0);
        }
    }
}


/// Advance canonical source history from its already sealed representation.
/// No provider references are sealed as exhaustive; the original workset
/// receives a distinct durable source-publication anchor in the same CAS.
pub fn advance_native_represented_source(config:&DatabaseConfig,c:&str,g:&str,op:&str)->Result<Value,String>{
    if [c,g,op].iter().any(|v|v.trim().is_empty()){return Err("invalid represented source scope".into());}
    let mut db=Client::connect(config.database_url(),NoTls).map_err(pg)?;
    let mut tx=db.build_transaction().isolation_level(IsolationLevel::Serializable).start().map_err(pg)?;
    tx.batch_execute("SET LOCAL statement_timeout='75000ms'; SET LOCAL lock_timeout='5000ms'").map_err(pg)?;
    tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended($1,13))",&[&c]).map_err(pg)?;
    tx.query_one("SELECT 1 FROM ingest.source_report_campaign_head WHERE consumer_ref=$1 AND campaign_ref=$2 FOR UPDATE",&[&c,&g]).map_err(pg)?;
    let row=tx.query_one("SELECT r.delta_ref,d.source_revision_ref,d.parser_run_ref,d.nominations,d.article_route,
        a.expected_sequence,a.expected_head_ref,a.route,a.selection_ref,a.published_step_ref,
        w.source_only_step_ref,w.total_keys,w.completed_keys
      FROM ingest.source_report_source_representation r
      JOIN ingest.source_report_provider_workset w USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_acquisition a USING(consumer_ref,campaign_ref,operation_ref)
      JOIN ingest.source_report_candidate_delta d ON d.consumer_ref=r.consumer_ref AND d.delta_ref=r.delta_ref
      WHERE r.consumer_ref=$1 AND r.campaign_ref=$2 AND r.operation_ref=$3 AND d.sealed
        AND r.coverage->'binding'=w.binding AND r.coverage->>'seed_sha256'=w.seed_sha256
        AND d.source_revision_ref=w.binding->>'source_revision_ref' AND d.parser_run_ref=w.binding->>'parser_run_ref",
       &[&c,&g,&op]).map_err(pg)?;
    let delta:String=row.get(0);let revision:String=row.get(1);let parser:String=row.get(2);
    let nominations:Value=row.get(3);let route:String=row.get(7);
    if route!=row.get::<_,String>(4){return Err("foreign represented article route".into());}
    let published:Option<String>=row.get(9);let early:Option<String>=row.get(10);
    if published!=early{return Err("operation already published through a different lifecycle".into());}
    let request=json!({"schema":"slr.candidate-campaign-step.v1","consumer_ref":c,"campaign_ref":g,
        "operation_ref":op,"acquisition_operation_ref":op,"expected_sequence":row.get::<_,i64>(5),
        "expected_head_ref":row.get::<_,String>(6),"active_route":route,"selection_ref":row.get::<_,String>(8),
        "source_revision_ref":revision,"parser_run_ref":parser});
    crate::source_report_acquisition::verify_acquisition_on_tx(&mut tx,c,&revision,&request)?;
    // The source-local delta already paid exact checked_rows at sealing;
    // check event coordinates again for old representation anchors.
    let events=tx.query("SELECT i.association FROM ingest.source_report_candidate_delta_member m
      JOIN ingest.source_report_candidate_incidence i USING(consumer_ref,request_ref)
      WHERE m.consumer_ref=$1 AND m.delta_ref=$2 AND
        (i.association->'left'->>'kind'='Event' OR i.association->'right'->>'kind'='Event')",
       &[&c,&delta]).map_err(pg)?.into_iter().map(|r|r.get::<_,Value>(0)).collect::<Vec<_>>();
    crate::source_report_route_index::validate_event_coordinates(&json!({"associations":events}))?;
    let step=advance_campaign_on_tx(&mut tx,c,&delta,&request,&nominations)?;
    if step["head_advanced"]==true{
        crate::source_report_route_index::publish_route_nominations_on_tx(&mut tx,c,&request,&nominations,&step)?;
        crate::source_report_acquisition::mark_acquisition_published_on_tx(&mut tx,c,&request,&step)?;
        let s=field(&step,"step_ref")?;
        if tx.execute("UPDATE ingest.source_report_provider_workset SET source_only_step_ref=$4
          WHERE consumer_ref=$1 AND campaign_ref=$2 AND operation_ref=$3 AND source_only_step_ref IS NULL",
          &[&c,&g,&op,&s]).map_err(pg)?!=1{return Err("lost independent discovery anchor".into());}
    }else if early.as_deref()!=step["step_ref"].as_str(){return Err("changed source-only replay".into());}
    tx.commit().map_err(pg)?;
    Ok(json!({"step":step,"source_publication_paid":true,"external_discovery_paid":false,"discovery_workset_retained":true,
      "total_keys":row.get::<_,i64>(11),"completed_keys":row.get::<_,i64>(12),"candidate_only":true,"proof_payment_created":false}))
}

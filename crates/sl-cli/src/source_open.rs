use std::path::Path;
use serde_json::json;
use sensiblaw_core::source_ingest::SourceFamily;
use sensiblaw_proof_search_loop::source_open::open_local_source;

pub fn run(args:&[String])->Result<(),String>{
    let out=match args{
        [mode,format,path] if mode=="inspect"=>{
            let source=open_local_source(Path::new(path),format)?;
            json!({"opening":source.receipt,"canonical_text":source.canonical_text,
                "writes_database":false})
        }
        [mode,format,path,source_ref,provider,acquisition,family,parser,version,model,config,flag]
            if mode=="prepare"&&flag=="--commit"=>{
            let source=open_local_source(Path::new(path),format)?;
            // Nonidentity projections need a persisted original-format inverse,
            // not a transient extraction receipt. Until that owner is attached,
            // do not publish them through this generic write command.
            if source.receipt["identity_byte_projection"]!=true{
                return Err("nonidentity opening requires original-format provenance persistence; inspect only".into());
            }
            let family=match family.as_str(){
                "document"=>SourceFamily::Document,"web"=>SourceFamily::Web,
                "wiki"=>SourceFamily::Wiki,"transcript"=>SourceFamily::Transcript,
                "image_ocr"=>SourceFamily::ImageOcr,"legal_authority"=>SourceFamily::LegalAuthority,
                "note_research"=>SourceFamily::NoteResearch,
                _=>return Err("unsupported generic text source family".into())
            };
            let digest=source.receipt["canonical_sha256"].as_str().ok_or("missing digest")?;
            let revision=sensiblaw_pg_source_store::canonical_generic_source_revision_ref(
                source_ref,provider,acquisition,digest,"text/plain");
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            let prepared=sensiblaw_pg_source_store::prepare_db_native_long_source(
                &db,source_ref,&revision,provider,acquisition,family,None,None,
                &source.canonical_text,parser,version,model,config).map_err(|e|e.to_string())?;
            json!({"opening":source.receipt,"source_revision_ref":prepared.source.source_revision_ref,
                "parser_run_ref":prepared.parser_run.parser_run_ref,"semantic_region_count":prepared.semantic_region_count,
                "newly_enqueued_job_count":prepared.newly_enqueued_job_count,
                "candidate_only":true,"semantic_authority_paid":false,"writes_database":true})
        }
        _=>return Err("source-open inspect FORMAT FILE | source-open prepare FORMAT FILE SOURCE PROVIDER ACQUISITION FAMILY PARSER VERSION MODEL CONFIG_JSON --commit".into())
    };
    println!("{}",serde_json::to_string(&out).map_err(|e|e.to_string())?);
    Ok(())
}

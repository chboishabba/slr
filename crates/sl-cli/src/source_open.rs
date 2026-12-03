use std::path::Path;
use serde_json::json;
use sensiblaw_core::source_ingest::SourceFamily;
use sensiblaw_proof_search_loop::source_open::{open_local_source,archive_and_open_source,archive_and_open_source_pinned,reopen_archived_source};

pub fn run(args:&[String])->Result<(),String>{
    let out=match args{
        [mode,file,demand,flag] if mode=="advance-selection-numeric"&&flag=="--commit"=>{
            let request=read_selection(file)?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            sensiblaw_pg_source_store::advance_scoped_source_selection_numeric(&db,&request,
                demand.parse::<i64>().map_err(|_|"invalid demand ID".to_owned())?)?
        }
        [mode,file,after,flag] if mode=="next-selection-formal"&&flag=="--commit"=>{
            let request=read_selection(file)?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            sensiblaw_pg_source_store::advance_scoped_source_selection_formal_next(&db,&request,
                (after!="--start").then_some(after.as_str()),
                Some(&sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection))?
        }
        [mode,file,demand,flag] if mode=="advance-selection-formal"&&flag=="--commit"=>{
            let request=read_selection(file)?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            sensiblaw_pg_source_store::advance_scoped_source_selection_formal(&db,&request,demand,
                Some(&sensiblaw_proof_search_loop::incremental_envelope::recompose_native_identity_projection))?
        }
        [mode,file,parser,root,start,old_end,new_end,budget,flag] if mode=="advance-selection-pnf"&&flag=="--commit"=>{
            let request=read_selection(file)?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            let number=|s:&str|s.parse::<usize>().map_err(|_|"invalid codepoint or budget".to_owned());
            sensiblaw_pg_source_store::advance_scoped_source_selection_pnf(&db,&request,parser,Path::new(root),
                [number(start)?,number(old_end)?,number(new_end)?],number(budget)?)?
        }
        [mode,flag] if mode=="install-selection"&&flag=="--commit"=>{
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            sensiblaw_pg_source_store::install_scoped_source_selection_schema(&db)?;
            json!({"installed":true,"source_selection_changed":false})
        }
        [mode,file,flag] if mode=="prepare-selection"&&flag=="--commit"=>{
            let request=read_selection(file)?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            let item=sensiblaw_pg_source_store::prepare_scoped_source_selection(&db,&request)?;
            json!({"review_item_ref":item.review_item_ref,"semantic_ref":item.semantic_ref,
                "source_refs":item.source_refs,"consumer_refs":item.affected_consumer_refs,
                "review_status":format!("{:?}",item.current_status),"selection_changed":false})
        }
        [mode,file,receipt,flag] if mode=="commit-selection"&&flag=="--commit"=>{
            let request=read_selection(file)?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            sensiblaw_pg_source_store::commit_scoped_source_selection(&db,&request,receipt)?
        }
        [mode,file] if mode=="inspect-selection"=>{
            let request=read_selection(file)?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            sensiblaw_pg_source_store::inspect_scoped_source_selection(&db,&request)?
        }
        [mode,format,path] if mode=="inspect"=>{
            let source=open_local_source(Path::new(path),format)?;
            json!({"opening":source.receipt,"canonical_text":source.canonical_text,
                "writes_database":false})
        }
        [mode,revision,root] if mode=="reopen"=>{
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            let (receipt,canonical)=sensiblaw_pg_source_store::load_generic_source_opening(&db,revision).map_err(|e|e.to_string())?;
            let source=reopen_archived_source(Path::new(root),&receipt)?;
            if source.canonical_text!=canonical{return Err("canonical source replay mismatch".into());}
            json!({"opening":source.receipt,"source_revision_ref":revision,"raw_and_canonical_reopened":true,
                "writes_database":false,"candidate_only":true})
        }
        [mode,format,path,root,source_ref,provider,acquisition,family,parser,version,model,config,expected,flag]
            if mode=="prepare-archived-pinned"&&flag=="--commit"=>{
            let family=source_family(family)?;
            let source=archive_and_open_source_pinned(Path::new(path),format,Path::new(root),expected)?;
            prepare_opened_source(source,source_ref,provider,acquisition,family,parser,version,model,config)?
        }
        [mode,format,path,root,source_ref,provider,acquisition,family,parser,version,model,config,flag]
            if mode=="prepare-archived"&&flag=="--commit"=>{
            let family=source_family(family)?;
            let source=archive_and_open_source(Path::new(path),format,Path::new(root))?;
            prepare_opened_source(source,source_ref,provider,acquisition,family,parser,version,model,config)?
        }
        [mode,format,path,source_ref,provider,acquisition,family,parser,version,model,config,flag]
            if mode=="prepare"&&flag=="--commit"=>{
            let source=open_local_source(Path::new(path),format)?;
            if source.receipt["identity_byte_projection"]!=true{
                return Err("nonidentity opening requires original-format provenance persistence; inspect only".into());
            }
            let family=source_family(family)?;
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
        _=>return Err("source-open inspect FORMAT FILE | source-open prepare FORMAT FILE SOURCE PROVIDER ACQUISITION FAMILY PARSER VERSION MODEL CONFIG_JSON --commit | source-open prepare-archived FORMAT FILE ARCHIVE_ROOT SOURCE PROVIDER ACQUISITION FAMILY PARSER VERSION MODEL CONFIG_JSON --commit | source-open prepare-archived-pinned FORMAT FILE ARCHIVE_ROOT SOURCE PROVIDER ACQUISITION FAMILY PARSER VERSION MODEL CONFIG_JSON RAW_SHA256 --commit | source-open reopen SOURCE_REV ARCHIVE_ROOT | source-open install-selection --commit | source-open prepare-selection REQUEST_JSON_FILE --commit | source-open commit-selection REQUEST_JSON_FILE REVIEW_COMMAND_REF --commit | source-open inspect-selection REQUEST_JSON_FILE | source-open advance-selection-pnf REQUEST_JSON_FILE PARSER_RUN SOURCE_ROOT START OLD_END NEW_END MAX_SENTENCES --commit | source-open advance-selection-formal REQUEST_JSON_FILE DEMAND_REF --commit | source-open next-selection-formal REQUEST_JSON_FILE --start|AFTER_DEMAND_REF --commit | source-open advance-selection-numeric REQUEST_JSON_FILE DEMAND_ID --commit".into())
    };
    println!("{}",serde_json::to_string(&out).map_err(|e|e.to_string())?);
    Ok(())
}

fn prepare_opened_source(source:sensiblaw_proof_search_loop::source_open::OpenedSource,
    source_ref:&str,provider:&str,acquisition:&str,family:SourceFamily,parser:&str,version:&str,model:&str,config:&str)
    ->Result<serde_json::Value,String>{

            let revision=sensiblaw_pg_source_store::canonical_opened_source_revision_ref(
                source_ref,provider,acquisition,&source.receipt).map_err(|e|e.to_string())?;
            let (document,_)=sensiblaw_pg_source_store::build_plain_text_long_source_with_family(
                source_ref,&revision,provider,acquisition,family,None,None,&source.canonical_text)
                .map_err(|e|e.to_string())?;
            let db=sensiblaw_pg_source_store::load_database_config(None).map_err(|e|e.to_string())?;
            sensiblaw_pg_source_store::persist_generic_opened_text_source(
                &db,&document.ingest,&source.canonical_text,&source.receipt).map_err(|e|e.to_string())?;
            let prepared=sensiblaw_pg_source_store::prepare_db_native_long_source(
                &db,source_ref,&revision,provider,acquisition,family,None,None,&source.canonical_text,
                parser,version,model,config).map_err(|e|e.to_string())?;
            Ok(json!({"opening":source.receipt,"source_revision_ref":prepared.source.source_revision_ref,
                "parser_run_ref":prepared.parser_run.parser_run_ref,"semantic_region_count":prepared.semantic_region_count,
                "newly_enqueued_job_count":prepared.newly_enqueued_job_count,
                "candidate_only":true,"semantic_authority_paid":false,"writes_database":true}))
}

fn source_family(s:&str)->Result<SourceFamily,String>{
    Ok(match s{
        "document"=>SourceFamily::Document,"web"=>SourceFamily::Web,
        "wiki"=>SourceFamily::Wiki,"transcript"=>SourceFamily::Transcript,
        "image_ocr"=>SourceFamily::ImageOcr,"legal_authority"=>SourceFamily::LegalAuthority,
        "note_research"=>SourceFamily::NoteResearch,
        _=>return Err("unsupported generic text source family".into())
    })
}


fn read_selection(file:&str)->Result<sensiblaw_pg_source_store::ScopedSourceSelection,String>{
    let bytes=std::fs::read(file).map_err(|e|e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e|e.to_string())
}

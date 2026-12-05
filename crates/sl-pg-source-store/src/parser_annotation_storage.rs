//! Physical exact-annotation inverse on the existing original parser owner.
//! Reuses SensibLaw migration 040's vocabulary and native set-wise intern_all.
//! Normalized lemma/POS/DEP/entity values are candidate coordinates only.
//! Original canonicalized morphology JSON remains byte-exact (not a second
//! semantic morph set); original absence remains NULL.
use crate::{DatabaseConfig,db_native_parser::{DbNativeParserError,DB_NATIVE_PARSER_SCHEMA_SQL,ParserTokenRecord,ParserEntityRecord},
    numeric_pnf_parser_store::{normalize,intern_all}};
use postgres::{Client,NoTls,Transaction};
use std::collections::{BTreeMap,BTreeSet};

const EXACT_MORPH_JSON:i16=30000;
const INSTALL:&str=include_str!("parser_annotation_storage.sql");

pub fn install_parser_annotation_storage(config:&DatabaseConfig)->Result<serde_json::Value,DbNativeParserError>{
    let mut db=Client::connect(config.database_url(),NoTls)?;
    let mut tx=db.transaction()?;
    tx.batch_execute("SET LOCAL statement_timeout='90000ms'; SET LOCAL lock_timeout='5000ms'")?;
    let present:bool=tx.query_one("SELECT to_regclass('execution.semantic_symbol') IS NOT NULL
        AND to_regclass('execution.semantic_symbol_kind') IS NOT NULL",&[])?.get(0);
    if !present{return Err(DbNativeParserError::AnnotationCodec("existing numeric symbol owner is required".into()));}
    tx.batch_execute(DB_NATIVE_PARSER_SCHEMA_SQL)?;
    tx.batch_execute(INSTALL)?;
    tx.commit()?;
    Ok(serde_json::json!({"schema":"slr.parser-annotation-storage-install.v1",
        "existing_symbol_owner":"execution.semantic_symbol","existing_parser_owner":"ingest.parser_token",
        "new_writes_use_symbol_residual_inverse":true,"historical_rows_rewritten":false,
        "requires_effective_view_consumers":true,"semantic_identity_paid":false}))
}

pub(crate) fn installed(tx:&mut Transaction<'_>)->Result<bool,DbNativeParserError>{
    let r=tx.query_one("SELECT EXISTS(SELECT 1 FROM pg_attribute WHERE attrelid='ingest.parser_token'::regclass
        AND attname='surface_symbol_id' AND NOT attisdropped), EXISTS(SELECT 1 FROM pg_attribute
        WHERE attrelid='ingest.parser_entity'::regclass AND attname='surface_symbol_id' AND NOT attisdropped)",&[])?;
    let a:bool=r.get(0);let b:bool=r.get(1);
    if a!=b{return Err(DbNativeParserError::AnnotationCodec("partial annotation layout".into()));}
    Ok(a)
}
fn key(kind:i16,value:&str)->Result<Option<String>,DbNativeParserError>{
    // The original parser permits an empty observation in some roles.
    // Preserve it as a raw residual instead of fabricating a normalized ID.
    if value.is_empty(){return Ok(None);}
    if kind==EXACT_MORPH_JSON{return Ok(Some(value.to_owned()));}
    normalize(kind,value).map(Some).map_err(|e|DbNativeParserError::AnnotationCodec(e.to_string()))
}
pub(crate) struct AnnotationSymbols{
    ids:BTreeMap<(i16,String),i64>,
}
pub(crate) struct AnnotationColumn{
    pub(crate) residual:Vec<Option<String>>,
    pub(crate) symbol:Vec<Option<i64>>,
}
impl AnnotationSymbols{
    pub(crate) fn prepare(tx:&mut Transaction<'_>,tokens:&[ParserTokenRecord],entities:&[ParserEntityRecord],
        morph:&[Option<String>],tags:&[Option<String>])->Result<Self,DbNativeParserError>{
        if tokens.len()!=morph.len()||tokens.len()!=tags.len(){return Err(DbNativeParserError::AnnotationCodec("annotation cardinality mismatch".into()));}
        let mut needed=BTreeSet::new();
        let mut add=|kind,value:&str|->Result<(),DbNativeParserError>{
            if let Some(v)=key(kind,value)?{needed.insert((kind,v));}Ok(())
        };
        for (i,t) in tokens.iter().enumerate(){
            for (k,v) in [(1,t.surface.as_str()),(2,t.lemma.as_str()),(3,t.pos.as_str()),(5,t.dependency_ref.as_str())]{add(k,v)?;}
            if let Some(v)=&morph[i]{add(EXACT_MORPH_JSON,v)?;}
            if let Some(v)=&tags[i]{add(4,v)?;}
        }
        for e in entities{add(1,&e.surface)?;add(8,&e.label_ref)?;}
        let ids=intern_all(tx,&needed).map_err(|e|DbNativeParserError::AnnotationCodec(e.to_string()))?;
        Ok(Self{ids})
    }
    pub(crate) fn column<'a>(&self,kind:i16,values:impl IntoIterator<Item=Option<&'a str>>)
        ->Result<AnnotationColumn,DbNativeParserError>{
        let mut residual=Vec::new();let mut symbol=Vec::new();
        for v in values{
            match v{
                None=>{residual.push(None);symbol.push(None);}
                Some(raw)=>match key(kind,raw)?{
                    None=>{residual.push(Some(raw.to_owned()));symbol.push(None);}
                    Some(normalized)=>{
                        let id=*self.ids.get(&(kind,normalized.clone())).ok_or_else(||DbNativeParserError::AnnotationCodec("missing interned symbol".into()))?;
                        residual.push((raw!=normalized).then(||raw.to_owned()));
                        symbol.push(Some(id));
                    }
                }
            }
        }
        Ok(AnnotationColumn{residual,symbol})
    }
    pub(crate) fn morph_column(&self,values:&[Option<String>])->Result<AnnotationColumn,DbNativeParserError>{
        self.column(EXACT_MORPH_JSON,values.iter().map(Option::as_deref))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn exact_residual_distinguishes_unicode_case_and_absence(){
        let s=AnnotationSymbols{ids:BTreeMap::from([((2,"strasse".into()),11),((EXACT_MORPH_JSON,"{}".into()),12)])};
        let c=s.column(2,[Some("Straße"),Some("strasse"),Some(""),None]).unwrap();
        assert_eq!(c.symbol,vec![Some(11),Some(11),None,None]);
        assert_eq!(c.residual,vec![Some("Straße".into()),None,Some("".into()),None]);
        let c=s.morph_column(&[Some("{}".into()),None]).unwrap();
        assert_eq!(c.symbol,vec![Some(12),None]);assert_eq!(c.residual,vec![None,None]);
    }
}

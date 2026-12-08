//! Format opening is structural, before generic source ingestion. No semantic
//! parser, source family inference or authority promotion lives here.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use xml::reader::{EventReader, XmlEvent};

const MAX_BYTES: usize = 64 * 1024 * 1024;
fn sha(bytes: &[u8]) -> String { format!("sha256:{:x}", Sha256::digest(bytes)) }

#[derive(Debug)]
pub struct OpenedSource {
    pub canonical_text: String,
    pub receipt: Value,
}

fn read_bounded(path:&Path)->Result<Vec<u8>,String>{
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let mut raw=Vec::new();
    file.take(MAX_BYTES as u64+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
    if raw.len()>MAX_BYTES{return Err("raw source exceeds opening budget".into());}
    Ok(raw)
}

pub fn open_local_source(path: &Path, format: &str) -> Result<OpenedSource,String> {
    let raw=read_bounded(path)?;
    let mut opened=open_source_bytes(&raw,format)?;
    opened.receipt["raw_locator"]=json!(path.to_string_lossy());
    Ok(opened)
}

/// Explicit operator-managed archive. Content bytes are shared by SHA-256;
/// each opening retains its own projection metadata. No overwrite, no
/// directory traversal from untrusted receipt keys. The archive root must
/// be a trusted local directory, not a hostile concurrently mutable mount.
pub fn archive_and_open_source(path:&Path,format:&str,root:&Path)->Result<OpenedSource,String>{
    archive_and_open_source_inner(path,format,root,None)
}

/// The digest is checked on the exact byte buffer that is archived and
/// opened, before any publication. No second read of the mutable input.
pub fn archive_and_open_source_pinned(path:&Path,format:&str,root:&Path,expected:&str)->Result<OpenedSource,String>{
    archive_and_open_source_inner(path,format,root,Some(expected))
}
fn archive_and_open_source_inner(path:&Path,format:&str,root:&Path,expected:Option<&str>)->Result<OpenedSource,String>{
    let raw=read_bounded(path)?;
    let digest=sha(&raw);
    if expected.is_some_and(|v|v!=digest.as_str()){return Err("original source digest mismatch".into());}
    let mut opened=open_source_bytes(&raw,format)?;
    let key=digest.strip_prefix("sha256:").ok_or("invalid digest")?;
    let target=root.join(key);
    if !root.is_dir(){return Err("archive root must already exist".into());}
    // Temporary file in same directory, hard-link publication is no-clobber.
    // If another writer wins, verify its complete original bytes.
    if !target.exists(){
        let mut staged=None;
        for i in 0..1024{
            let temp=root.join(format!(".opening-{}-{i}",std::process::id()));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&temp){
                Ok(f)=>{staged=Some((temp,f));break;}
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>continue,
                Err(e)=>return Err(e.to_string()),
            }
        }
        let (temp,mut file)=staged.ok_or("archive staging slots exhausted")?;
        let result=(||->Result<(),String>{
            file.write_all(&raw).map_err(|e|e.to_string())?;
            file.sync_all().map_err(|e|e.to_string())?;
            match std::fs::hard_link(&temp,&target){
                Ok(())=>Ok(()),
                Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists=>Ok(()),
                Err(e)=>Err(e.to_string()),
            }
        })();
        drop(file);
        let cleanup=std::fs::remove_file(&temp);
        result?;cleanup.map_err(|e|e.to_string())?;
    }
    if std::fs::symlink_metadata(&target).map_err(|e|e.to_string())?.file_type().is_symlink()
        ||read_bounded(&target)?!=raw{return Err("archive content mismatch".into());}
    // Linux/local filesystem durability boundary, not a backup guarantee.
    std::fs::File::open(root).and_then(|f|f.sync_all()).map_err(|e|e.to_string())?;
    opened.receipt["archive_key"]=json!(key);
    opened.receipt["raw_archive_persistence_verified"]=json!(true);
    Ok(opened)
}

pub fn reopen_archived_source(root:&Path,receipt:&Value)->Result<OpenedSource,String>{
    let key=receipt["archive_key"].as_str().ok_or("missing archive key")?;
    if key.len()!=64||!key.bytes().all(|c|c.is_ascii_digit()||(b'a'..=b'f').contains(&c)){
        return Err("invalid archive key".into());
    }
    let path=root.join(key);
    if std::fs::symlink_metadata(&path).map_err(|e|e.to_string())?.file_type().is_symlink(){
        return Err("archive key resolves to symlink".into());
    }
    let raw=read_bounded(&path)?;
    if sha(&raw)!=format!("sha256:{key}"){return Err("archive digest mismatch".into());}
    let format=receipt["format"].as_str().ok_or("missing format")?;
    let mut opened=open_source_bytes(&raw,format)?;
    opened.receipt["archive_key"]=json!(key);
    opened.receipt["raw_archive_persistence_verified"]=json!(true);
    if opened.receipt!=*receipt{return Err("opening replay mismatch".into());}
    Ok(opened)
}

pub fn open_source_bytes(raw: &[u8], format: &str) -> Result<OpenedSource,String> {
    if raw.len()>MAX_BYTES{return Err("raw source exceeds opening budget".into());}
    let (text,detail,identity)=match format {
        "text"|"txt"|"markdown"|"md"=>{
            let s=std::str::from_utf8(raw).map_err(|_|"source is not UTF-8")?;
            (s.to_owned(),json!({"projection":"identity_utf8"}),true)
        }
        "xml"|"xhtml"=>{
            let s=std::str::from_utf8(raw).map_err(|_|"XML source is not UTF-8")?;
            if s.contains("<!DOCTYPE"){return Err("DTD-bearing XML held for a governed adapter".into());}
            let mut text=String::new();
            let mut spans=Vec::new();
            let mut cursor=0usize;
            for (ordinal,event) in EventReader::new(s.as_bytes()).into_iter().enumerate(){
                match event.map_err(|e|e.to_string())?{
                    XmlEvent::Characters(s)|XmlEvent::CData(s)|XmlEvent::Whitespace(s)=>{
                        if text.len().checked_add(s.len()).filter(|n|*n<=MAX_BYTES).is_none(){
                            return Err("canonical text exceeds opening budget".into());
                        }
                        let start=cursor;cursor+=s.chars().count();
                        text.push_str(&s);
                        if cursor>start{spans.push(json!({"xml_event_ordinal":ordinal,"canonical_codepoint_span":[start,cursor]}));}
                    }
                    _=>{}
                }
            }
            (text,json!({"projection":"ordered_xml_character_events","event_spans":spans,
                "markup_attributes_and_layout_not_in_text":true,"rendered_html_claimed":false}),false)
        }
        "docx"=>{
            // Reuse the original DOCX owner, with a bounded ZIP preflight.
            // Do not flatten footnotes into body or discard anchor metadata.
            let mut zip=zip::ZipArchive::new(Cursor::new(raw)).map_err(|e|e.to_string())?;
            let mut expanded=0u64;
            for i in 0..zip.len(){
                let entry=zip.by_index(i).map_err(|e|e.to_string())?;
                expanded=expanded.checked_add(entry.size()).ok_or("archive size overflow")?;
                if expanded>MAX_BYTES as u64{return Err("DOCX expanded size exceeds opening budget".into());}
            }
            drop(zip);
            let d=sensiblaw_governed_legal_provider::docx_text::extract_docx_canonical_judgment(raw)
                .map_err(|e|format!("{e:?}"))?;
            let paragraphs=d.body_paragraphs.iter().map(|p|json!({"ordinal":p.paragraph_ordinal,
                "text":p.text,"footnote_ids":p.footnote_ids})).collect::<Vec<_>>();
            let footnotes=d.footnotes.iter().map(|f|json!({"id":f.footnote_id,"text":f.text,
                "paragraph_count":f.paragraph_count})).collect::<Vec<_>>();
            (d.body.text,json!({"projection":"existing_docx_body","body_paragraphs":paragraphs,
                "footnotes":footnotes,"footnotes_not_in_body":true}),false)
        }
        _=>return Err(format!("format {format} has no admitted native opener; retain raw artifact and request adapter")),
    };
    if text.is_empty()||text.len()>MAX_BYTES{return Err("empty or oversized canonical text".into());}
    let receipt=json!({"schema":"slr.opened-source.v1","format":format,"adapter_version":"v1",
        "raw_sha256":sha(raw),"raw_bytes":raw.len(),"canonical_sha256":sha(text.as_bytes()),
        "canonical_utf8_bytes":text.len(),"canonical_codepoints":text.chars().count(),
        "identity_byte_projection":identity,"raw_archive_persistence_verified":false,
        "original_format_requires_raw_reopen":!identity,"detail":detail,
        "candidate_only":true,"semantic_authority_paid":false});
    Ok(OpenedSource{canonical_text:text,receipt})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_reuses_raw_bytes_and_rejects_corruption(){
        use std::sync::atomic::{AtomicU64,Ordering};
        static NEXT:AtomicU64=AtomicU64::new(0);
        let root=std::env::temp_dir().join(format!("slr-source-opening-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        std::fs::create_dir(&root).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        let _cleanup=Cleanup(root.clone());
        let input=root.join("input.xml");
        std::fs::write(&input,b"<p>Same</p>").unwrap();
        let a=archive_and_open_source(&input,"xml",&root).unwrap();
        let b=archive_and_open_source(&input,"xml",&root).unwrap();
        assert_eq!(a.receipt,b.receipt);
        let reopened=reopen_archived_source(&root,&a.receipt).unwrap();
        assert_eq!(reopened.canonical_text,"Same");
        let mut forged=a.receipt.clone();
        forged["detail"]["projection"]=json!("changed");
        assert!(reopen_archived_source(&root,&forged).is_err());
        let key=a.receipt["archive_key"].as_str().unwrap();
        std::fs::write(root.join(key),b"wrong").unwrap();
        assert!(reopen_archived_source(&root,&a.receipt).is_err());
        assert!(archive_and_open_source(&input,"xml",&root).is_err());
    }

    #[test]
    fn plain_text_and_xml_share_canonical_text_not_raw_identity() {
        let a=open_source_bytes("é & 猫".as_bytes(),"text").unwrap();
        let b=open_source_bytes("<p>é &amp; 猫</p>".as_bytes(),"xml").unwrap();
        assert_eq!(a.canonical_text,b.canonical_text);
        assert_eq!(a.receipt["canonical_sha256"],b.receipt["canonical_sha256"]);
        assert_ne!(a.receipt["raw_sha256"],b.receipt["raw_sha256"]);
        assert_eq!(b.receipt["identity_byte_projection"],false);
    }
    #[test]
    fn unsupported_and_malformed_sources_hold(){
        assert!(open_source_bytes(b"<p>broken","xml").is_err());
        assert!(open_source_bytes(b"<!DOCTYPE p><p>text</p>","xml").is_err());
        assert!(open_source_bytes(b"<p>html","html").is_err());
        assert!(open_source_bytes(b"book","epub").is_err());
        assert!(open_source_bytes(&[255],"text").is_err());
    }
}

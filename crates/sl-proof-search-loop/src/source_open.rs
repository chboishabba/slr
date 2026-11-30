//! Format opening is structural, before generic source ingestion. No semantic
//! parser, source family inference or authority promotion lives here.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::Path;
use xml::reader::{EventReader, XmlEvent};

const MAX_BYTES: usize = 64 * 1024 * 1024;
fn sha(bytes: &[u8]) -> String { format!("sha256:{:x}", Sha256::digest(bytes)) }

#[derive(Debug)]
pub struct OpenedSource {
    pub canonical_text: String,
    pub receipt: Value,
}

pub fn open_local_source(path: &Path, format: &str) -> Result<OpenedSource,String> {
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    let mut raw=Vec::new();
    file.take(MAX_BYTES as u64+1).read_to_end(&mut raw).map_err(|e|e.to_string())?;
    let mut opened=open_source_bytes(&raw,format)?;
    opened.receipt["raw_locator"]=json!(path.to_string_lossy());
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

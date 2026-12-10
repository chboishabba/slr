//! Source-bound durable publication of ORIGINAL DPJ1 bytes.
//! Requires a trusted local directory and externally serialized writer.
//! No new receipt format, cryptographic digest authority, or saved count.
//! The independent caller retains/persists the anchor outside this store.
use crate::{histogram::Histogram,journal::{Journal,Prefix,Scope,Work,ReplayError,MAX_FRAME,MAX_JOURNAL}};
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},path::{Path,PathBuf}};

#[derive(Debug)]
pub enum StoreError{
    Replay(ReplayError),
    Io(io::Error),
    AnchorMismatch,
    StaleSource,
    NotRegular,
    Budget,
    /// Rename succeeded; directory sync failed. Reattach and compare the
    /// independent anchor. Do not retry an append blindly.
    PublicationUncertain(io::Error),
}
impl From<ReplayError> for StoreError{fn from(e:ReplayError)->Self{Self::Replay(e)}}
impl From<io::Error> for StoreError{fn from(e:io::Error)->Self{Self::Io(e)}}

fn read_regular(path:&Path)->Result<Vec<u8>,StoreError>{
    if !fs::symlink_metadata(path)?.file_type().is_file(){return Err(StoreError::NotRegular);}
    let f=File::open(path)?;
    let meta=f.metadata()?;
    if !meta.is_file(){return Err(StoreError::NotRegular);}
    if meta.len()>MAX_JOURNAL as u64{return Err(StoreError::Budget);}
    let mut bytes=Vec::new();
    f.take(MAX_JOURNAL as u64+1).read_to_end(&mut bytes)?;
    if bytes.len()>MAX_JOURNAL{return Err(StoreError::Budget);}
    Ok(bytes)
}
fn pending_path(path:&Path)->Result<PathBuf,StoreError>{
    let mut name=path.file_name().ok_or(StoreError::NotRegular)?.to_os_string();
    name.push(".pending");
    Ok(path.with_file_name(name))
}
/// Same-directory atomic replacement on the supported local Unix
/// filesystem. The caller has exclusive writer ownership of both paths.
/// Never deletes a pre-existing pending file (explicit operator recovery).
fn publish(path:&Path,bytes:&[u8])->Result<(),StoreError>{
    let parent=path.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let dir=File::open(parent)?;
    let pending=pending_path(path)?;
    let mut f=OpenOptions::new().write(true).create_new(true).open(&pending)?;
    let staged=(||->io::Result<()>{f.write_all(bytes)?;f.sync_all()?;Ok(())})();
    drop(f);
    if let Err(e)=staged{let _=fs::remove_file(&pending);return Err(StoreError::Io(e));}
    if let Err(e)=fs::rename(&pending,path){let _=fs::remove_file(&pending);return Err(StoreError::Io(e));}
    dir.sync_all().map_err(StoreError::PublicationUncertain)
}

/// A replayed DPJ1 image that extends an independently supplied exact
/// valid frame-boundary anchor. Fields private; no histogram or count
/// can manufacture a source image. A byte prefix is stronger than a
/// matching semantic count, but is not an externally authenticated seal.
pub struct AnchoredJournal{
    path:PathBuf,scope:Scope,bytes:Vec<u8>,journal:Journal,
}
impl AnchoredJournal{
    /// Anchor must itself replay at the same independent scope and floor.
    /// The current file must contain those exact bytes and fully replay.
    /// Torn files, wrong scope, and substituted earlier evidence refuse.
    pub fn attach(path:impl AsRef<Path>,scope:&Scope,anchor:&[u8],min_checked:usize)
        ->Result<Self,StoreError>{
        let anchored=Journal::replay(anchor,scope,min_checked)?;
        let path=path.as_ref().to_path_buf();
        let bytes=read_regular(&path)?;
        if !bytes.starts_with(anchor){return Err(StoreError::AnchorMismatch);}
        let journal=Journal::replay(&bytes,scope,anchored.prefix().checked())?;
        Ok(Self{path,scope:scope.clone(),bytes,journal})
    }
    pub fn prefix(&self)->&Prefix{self.journal.prefix()}
    pub fn work(&self)->Work{self.journal.work()}
    /// Caller may retain this exact image as its NEXT independent anchor
    /// after successful publication. This module does not persist it.
    pub fn source_bytes(&self)->&[u8]{&self.bytes}
    pub fn histogram(&self,q:usize)->Result<Histogram,StoreError>{
        Ok(Histogram::unrestricted(q,self.scope.lo(),self.scope.hi(),self.prefix())?)
    }
    /// Verified compact snapshot is a separate export, not a replacement
    /// of the anchored DPJ1 source or its byte-prefix identity.
    pub fn compact_snapshot(&self)->Result<Vec<u8>,StoreError>{
        Ok(self.journal.compact_snapshot()?)
    }
    /// Stage one exact original DPR1 frame.
    pub fn append(&self,frame:&[u8])->Result<Self,StoreError>{
        self.append_many(&[frame])
    }
    /// Verify and atomically publish a nonempty batch of original frames.
    /// The entire bounded image is replayed/written ONCE per batch.
    /// No earlier valid frame escapes if a later frame is invalid.
    /// Old handles refuse further publication after a successful append.
    pub fn append_many(&self,frames:&[&[u8]])->Result<Self,StoreError>{
        use crate::journal::MAX_RECORDS;
        let target=self.prefix().checked().checked_add(frames.len()).ok_or(StoreError::Budget)?;
        if frames.is_empty()||target>MAX_RECORDS{return Err(StoreError::Budget);}
        let mut len=self.bytes.len();
        for frame in frames{
            if frame.is_empty()||frame.len()>MAX_FRAME{return Err(StoreError::Budget);}
            len=len.checked_add(4).and_then(|n|n.checked_add(frame.len())).ok_or(StoreError::Budget)?;
            if len>MAX_JOURNAL{return Err(StoreError::Budget);}
        }
        if read_regular(&self.path)?!=self.bytes{return Err(StoreError::StaleSource);}
        let mut bytes=Vec::with_capacity(len);
        bytes.extend_from_slice(&self.bytes);
        for frame in frames{
            bytes.extend_from_slice(&(frame.len() as u32).to_be_bytes());
            bytes.extend_from_slice(frame);
        }
        let journal=Journal::replay(&bytes,&self.scope,target)?;
        if journal.prefix().checked()!=target{
            return Err(StoreError::Replay(ReplayError::Sequence));
        }
        publish(&self.path,&bytes)?;
        Ok(Self{path:self.path.clone(),scope:self.scope.clone(),bytes,journal})
    }
}

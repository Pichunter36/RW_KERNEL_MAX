//! TX.4C immutable compiled texture storage. Only a published commit link is visible.
//! Trusted local cache root; no hostile concurrent filesystem mutation, network FS,
//! resource authorization, eviction or compiler orchestration in this layer.
use crate::compiled_texture::{validate_artifact, ArtifactBudget, CompileRequest, CompiledTextureArtifact, Hash256};
use crate::compiled_texture_dds::{decode_dds, encode_dds, DDS_HEADER_BYTES, MAX_SIDECAR_BYTES};
use crate::typed_texture::plan_layout;
use std::{fs::{self, File, OpenOptions}, io::{self, Read, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}, time::{SystemTime, UNIX_EPOCH}};

static NEXT: AtomicU64 = AtomicU64::new(0);
const MARKER_MAX: usize = 128;
#[derive(Debug)]
pub enum CasError {
    Invalid(&'static str),
    Corrupt(&'static str),
    Io(&'static str, io::Error),
    Conflict { existing: Hash256, candidate: Hash256 },
    /// Commit link already exists. Caller must look up before retrying.
    PublishedButSyncFailed(io::Error),
}
pub type CasResult<T> = Result<T, CasError>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishOutcome { Published, Reused }
#[derive(Clone, Debug)]
pub struct TextureCas { root: PathBuf }

fn hex(key: Hash256) -> String { key.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join("") }
fn ioerr(op: &'static str) -> impl FnOnce(io::Error) -> CasError { move |e| CasError::Io(op,e) }
fn is_redirect(m: &fs::Metadata) -> bool {
    #[cfg(windows)] { use std::os::windows::fs::MetadataExt; if m.file_attributes() & 0x400 != 0 { return true; } }
    m.file_type().is_symlink()
}
fn directory(path: &Path) -> CasResult<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() && !is_redirect(&m) => Ok(true),
        Ok(_) => Err(CasError::Corrupt("RW_TX_CAS_DIRECTORY")),
        Err(e) if e.kind()==io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(CasError::Io("directory metadata",e)),
    }
}
fn file_meta(path: &Path) -> CasResult<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && !is_redirect(&m) => Ok(Some(m)),
        Ok(_) => Err(CasError::Corrupt("RW_TX_CAS_FILE_TYPE")),
        Err(e) if e.kind()==io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(CasError::Io("file metadata",e)),
    }
}
fn read_bounded(path:&Path, max:usize, exact:Option<usize>) -> CasResult<Vec<u8>> {
    let m=file_meta(path)?.ok_or(CasError::Corrupt("RW_TX_CAS_MISSING_FILE"))?;
    if m.len()>max as u64 || exact.is_some_and(|n|m.len()!=n as u64) {return Err(CasError::Corrupt("RW_TX_CAS_FILE_SIZE"));}
    let mut f=File::open(path).map_err(ioerr("open file"))?;
    let mut data=Vec::new();
    data.try_reserve_exact(m.len() as usize).map_err(|_|CasError::Invalid("RW_TX_CAS_ALLOCATION"))?;
    (&mut f).take(max as u64+1).read_to_end(&mut data).map_err(ioerr("read file"))?;
    if data.len()>max || data.len() as u64!=m.len() {return Err(CasError::Corrupt("RW_TX_CAS_FILE_SIZE"));}
    Ok(data)
}
fn expected_dds(r:&CompileRequest,b:ArtifactBudget)->CasResult<usize>{
    r.compile_key().map_err(CasError::Invalid)?;
    let l=plan_layout(r.format,r.width,r.height,b.max_tight,b.max_copy).map_err(CasError::Invalid)?;
    usize::try_from(l.tight_bytes).ok().and_then(|n|n.checked_add(DDS_HEADER_BYTES)).filter(|n|(*n as u64)<u64::MAX).ok_or(CasError::Invalid("RW_TX_CAS_SIZE"))
}
fn write_new(path:&Path, slices:&[&[u8]])->CasResult<()> {
    let mut f=OpenOptions::new().write(true).create_new(true).open(path).map_err(ioerr("create file"))?;
    for s in slices { f.write_all(s).map_err(ioerr("write file"))?; }
    f.sync_all().map_err(ioerr("sync file"))
}
// Directory durability on Unix; Windows std does not expose a portable directory flush.
fn sync_dir(path:&Path)->io::Result<()> {
    #[cfg(unix)] { File::open(path)?.sync_all() }
    #[cfg(not(unix))] { let _=path; Ok(()) }
}
fn unique_dir(shard:&Path,key:&str,suffix:&str)->CasResult<PathBuf>{
    let t=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_|CasError::Invalid("RW_TX_CAS_CLOCK"))?.as_nanos();
    for _ in 0..64 {
        let n=NEXT.fetch_add(1,Ordering::Relaxed);
        let p=shard.join(format!("{key}-{:08x}-{t:032x}-{n:016x}.{suffix}",std::process::id()));
        match fs::create_dir(&p) {Ok(())=>return Ok(p),Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(CasError::Io("create generation",e))}
    }
    Err(CasError::Invalid("RW_TX_CAS_GENERATION_COLLISION"))
}
fn valid_generation(name:&str,key:&str)->bool {
    let Some(s)=name.strip_prefix(key).and_then(|v|v.strip_prefix('-')).and_then(|v|v.strip_suffix(".data")) else {return false;};
    let parts:Vec<_>=s.split('-').collect();
    parts.len()==3 && parts.iter().zip([8,32,16]).all(|(p,n)|p.len()==n && p.bytes().all(|c|c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
}
struct Stage { path:PathBuf, committed:bool }
impl Drop for Stage {fn drop(&mut self){if !self.committed {let _=fs::remove_dir_all(&self.path);}}}
fn read_generation(path:&Path,r:CompileRequest,b:ArtifactBudget,n:usize)->CasResult<CompiledTextureArtifact>{
    if !directory(path)? {return Err(CasError::Corrupt("RW_TX_CAS_MISSING_GENERATION"));}
    let s=read_bounded(&path.join("texture.json"),MAX_SIDECAR_BYTES,None)?;
    let d=read_bounded(&path.join("texture.dds"),n,Some(n))?;
    decode_dds(r,d,&s,b).map_err(CasError::Corrupt)
}
impl TextureCas {
    /// Root chosen by the trusted host (not a user-supplied resource path).
    pub fn open(root:impl AsRef<Path>)->CasResult<Self>{
        let p=root.as_ref(); fs::create_dir_all(p).map_err(ioerr("create cache root"))?;
        if !directory(p)? {return Err(CasError::Corrupt("RW_TX_CAS_ROOT"));}
        let root=fs::canonicalize(p).map_err(ioerr("canonicalize root"))?;
        Ok(Self{root})
    }
    fn paths(&self,r:&CompileRequest)->CasResult<(String,PathBuf,PathBuf)>{
        let key=hex(r.compile_key().map_err(CasError::Invalid)?);
        let shard=self.root.join(&key[..2]); let marker=shard.join(format!("{key}.commit"));
        Ok((key,shard,marker))
    }
    /// Only absence of the commit marker is MISS. A broken committed pair is an error.
    pub fn lookup(&self,r:&CompileRequest,b:ArtifactBudget)->CasResult<Option<CompiledTextureArtifact>>{
        let n=expected_dds(r,b)?;let(key,shard,marker)=self.paths(r)?;
        if !directory(&shard)? || file_meta(&marker)?.is_none() {return Ok(None);}
        let bytes=read_bounded(&marker,MARKER_MAX,None)?;
        let name=std::str::from_utf8(&bytes).map_err(|_|CasError::Corrupt("RW_TX_CAS_MARKER"))?;
        if !valid_generation(name,&key) {return Err(CasError::Corrupt("RW_TX_CAS_MARKER"));}
        read_generation(&shard.join(name),r.clone(),b,n).map(Some)
    }
    fn compare(a:&CompiledTextureArtifact,existing:&CompiledTextureArtifact)->CasResult<PublishOutcome>{
        if a.descriptor().payload_sha256==existing.descriptor().payload_sha256 {Ok(PublishOutcome::Reused)}
        else {Err(CasError::Conflict{existing:existing.descriptor().payload_sha256,candidate:a.descriptor().payload_sha256})}
    }
    /// Immutable first-writer wins. Hard-link commit is atomic and never replaces an existing marker.
    /// Requires a local filesystem supporting hard links. No rename/overwrite fallback.
    pub fn publish(&self,a:&CompiledTextureArtifact,b:ArtifactBudget)->CasResult<PublishOutcome>{
        let r=a.request();let n=expected_dds(r,b)?;
        validate_artifact(r,a.descriptor(),a.payload(),b).map_err(CasError::Invalid)?;
        if let Some(old)=self.lookup(r,b)? {return Self::compare(a,&old);}
        let(key,shard,marker)=self.paths(r)?;
        match fs::create_dir(&shard){Ok(())=>{},Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>{},Err(e)=>return Err(CasError::Io("create shard",e))}
        if !directory(&shard)? {return Err(CasError::Corrupt("RW_TX_CAS_SHARD"));}
        sync_dir(&self.root).map_err(ioerr("sync root"))?;
        let mut stage=Stage{path:unique_dir(&shard,&key,"data")?,committed:false};
        let v=encode_dds(a).map_err(CasError::Invalid)?;
        write_new(&stage.path.join("texture.dds"),&[&v.header,v.payload])?;
        write_new(&stage.path.join("texture.json"),&[&v.sidecar_json])?;
        // Read-back checks the actual pair on disk before making it visible.
        let checked=read_generation(&stage.path,r.clone(),b,n)?;
        Self::compare(a,&checked)?;drop(checked);
        let name=stage.path.file_name().and_then(|s|s.to_str()).ok_or(CasError::Invalid("RW_TX_CAS_GENERATION"))?;
        let link_source=stage.path.join("publish");
        write_new(&link_source,&[name.as_bytes()])?;
        sync_dir(&stage.path).map_err(ioerr("sync generation"))?;
        sync_dir(&shard).map_err(ioerr("sync shard before publish"))?;
        match fs::hard_link(&link_source,&marker) {
            Ok(())=>{stage.committed=true;sync_dir(&shard).map_err(CasError::PublishedButSyncFailed)?;Ok(PublishOutcome::Published)},
            Err(e)=>match self.lookup(r,b)? {Some(old)=>Self::compare(a,&old),None=>Err(CasError::Io("publish hard link",e))},
        }
    }
    /// Explicit operator recovery ONLY with every reader/writer stopped, including other processes.
    /// Preserves the marker and generation for diagnosis. No automatic repair/deletion.
    /// The caller can subsequently publish a newly compiled artifact for the same key.
    pub fn quarantine_offline(&self,r:&CompileRequest)->CasResult<Option<PathBuf>>{
        let(key,shard,marker)=self.paths(r)?;
        if !directory(&shard)? {return Ok(None);}
        // Even malformed markers can be quarantined, but not a directory or redirect.
        if file_meta(&marker)?.is_none(){return Ok(None);}
        let q=unique_dir(&shard,&key,"quarantine")?;
        fs::rename(&marker,q.join("commit")).map_err(ioerr("quarantine marker"))?;
        sync_dir(&q).map_err(ioerr("sync quarantine"))?;sync_dir(&shard).map_err(ioerr("sync shard after quarantine"))?;
        Ok(Some(q))
    }
}

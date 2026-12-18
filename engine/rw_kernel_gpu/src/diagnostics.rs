//! Bounded read-only access to the engine's native runtime log. No user paths.
use serde::Serialize;
use std::{fs::File,io::{Read,Seek,SeekFrom},path::Path};
const TAIL_BYTES:u64=128*1024;
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct RuntimeLogSnapshot {
    pub path:String,
    pub process_id:u32,
    pub lines:Vec<String>,
    pub truncated:bool,
}
fn tail(path:&Path,pid:u32)->Result<(Vec<String>,bool),String>{
    let mut file=match File::open(path){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok((Vec::new(),false)),Err(e)=>return Err(format!("RW_GPU_LOG_OPEN: {e}"))};
    let len=file.metadata().map_err(|e|format!("RW_GPU_LOG_METADATA: {e}"))?.len();
    let start=len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).map_err(|e|format!("RW_GPU_LOG_SEEK: {e}"))?;
    let mut bytes=Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes).map_err(|e|format!("RW_GPU_LOG_READ: {e}"))?;
    let end=bytes.iter().rposition(|b|*b==b'\n').map(|i|i+1).unwrap_or(0);
    let text=String::from_utf8_lossy(&bytes[..end]);
    let marker=format!("pid={pid}");
    // Drop the possibly partial first/last line; filter exact process field.
    let lines=text.split_terminator('\n').enumerate().filter_map(|(index,line)|{
        if (index==0&&start>0)||line.split_ascii_whitespace().nth(1)!=Some(marker.as_str()){return None;}
        Some(line.trim_end().to_owned())
    }).collect();
    Ok((lines,start>0))
}
pub fn runtime_log_snapshot()->Result<RuntimeLogSnapshot,String>{
    let root=std::env::var_os("LOCALAPPDATA").ok_or_else(||"RW_GPU_LOG_LOCALAPPDATA_UNAVAILABLE".to_owned())?;
    let dir=std::path::PathBuf::from(root).join("RW_KERNEL_GPU").join("logs");
    let path=dir.join("runtime.log");
    let pid=std::process::id();
    let (mut lines,old_truncated)=tail(&dir.join("runtime.previous.log"),pid)?;
    let (current,new_truncated)=tail(&path,pid)?;
    lines.extend(current);
    let excess=lines.len().saturating_sub(1000);
    if excess>0{lines.drain(..excess);}
    Ok(RuntimeLogSnapshot{path:path.to_string_lossy().into_owned(),process_id:pid,lines,truncated:old_truncated||new_truncated||excess>0})
}

// Explicit bounded native capture transport. No arbitrary paths or SDK controls.
#[derive(Debug,Serialize)]
#[serde(rename_all="camelCase")]
pub struct TemporalCaptureSnapshot {pub state:String,pub capture_path:String,pub report:String}
fn capture_dir()->Result<std::path::PathBuf,String>{
    let root=std::env::var_os("LOCALAPPDATA").ok_or("RW_GPU_CAPTURE_LOCALAPPDATA_UNAVAILABLE")?;
    Ok(std::path::PathBuf::from(root).join("RW_KERNEL_GPU").join("captures").join(std::process::id().to_string()))
}
static CAPTURE_REQUEST:std::sync::Mutex<()>=std::sync::Mutex::new(());
pub fn request_temporal_capture(full:bool,x:u32,y:u32)->Result<(),String>{
    use std::io::Write;
    let _lock=CAPTURE_REQUEST.lock().map_err(|_|"RW_GPU_CAPTURE_LOCK")?;
    if x>100||y>100{return Err("RW_GPU_CAPTURE_ROI_RANGE".into());}
    let dir=capture_dir()?;std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    let request=dir.join("request.txt");if request.exists(){return Err("RW_GPU_CAPTURE_BUSY".into());}
    if dir.join("active.txt").exists(){return Err("RW_GPU_CAPTURE_BUSY".into());}
    // A new explicit capture replaces the last capture of this process only.
    for name in ["capture.rwcap","report.jsonl"]{match std::fs::remove_file(dir.join(name)){Ok(())=>(),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>(),Err(e)=>return Err(e.to_string())}}
    let temp=dir.join("request.tmp");
    {let mut f=File::create(&temp).map_err(|e|e.to_string())?;writeln!(f,"{} {x} {y}",if full {1} else {0}).map_err(|e|e.to_string())?;f.sync_all().map_err(|e|e.to_string())?;}
    std::fs::write(dir.join("status.txt"),"REQUESTED\n").map_err(|e|e.to_string())?;
    if let Err(e)=std::fs::rename(&temp,&request){let _=std::fs::write(dir.join("status.txt"),"FAILED_REQUEST_IO\n");return Err(e.to_string());}Ok(())
}
pub fn temporal_capture_snapshot()->Result<TemporalCaptureSnapshot,String>{
    let dir=capture_dir()?;
    let mut state=std::fs::read_to_string(dir.join("status.txt")).unwrap_or_else(|_|"IDLE".into()).trim().to_owned();
    // If no active Beauty frame accepted the request, expire it rather than
    // silently capturing a later unrelated scene. Atomic native rename wins.
    if state=="REQUESTED" {
        let request=dir.join("request.txt");
        if std::fs::metadata(&request).and_then(|m|m.modified()).ok().and_then(|t|t.elapsed().ok()).map_or(false,|age|age.as_secs()>15) && std::fs::remove_file(request).is_ok(){
            state="FAILED_REQUEST_TIMEOUT".into();let _=std::fs::write(dir.join("status.txt"),&state);
        }
    }
    let report=if state=="COMPLETE"||state.starts_with("FAILED_"){
        let mut s=String::new();if let Ok(f)=File::open(dir.join("report.jsonl")){f.take(256*1024).read_to_string(&mut s).map_err(|e|e.to_string())?;}s
    }else{String::new()};
    Ok(TemporalCaptureSnapshot{state,capture_path:dir.join("capture.rwcap").to_string_lossy().into_owned(),report})
}

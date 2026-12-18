//! RC68 opt-in Windows automated Temporal AA A/B acceptance controller.
//! Real DocumentState/viewport/Gateway ACK remain the only authorities.
//! This module only offers a bounded QA event/trigger/receipt channel.
use serde_json::{json,Value};
use std::{fs::{self,OpenOptions},io::Write,path::PathBuf,
    sync::Mutex,time::{Duration,SystemTime,UNIX_EPOCH}};

// Exactly one outstanding one-shot request per opt-in QA process.
struct CaptureRequest { token:String, pose_index:u64 }
static PENDING_CAPTURE:Mutex<Option<CaptureRequest>>=Mutex::new(None);
fn receipt_name_for_frame(frame:u64)->String{format!("RW08_RC67_QUALITY_{frame}_receipt.json")}
fn parse_gpu_receipt_name(name:&str)->Option<u64>{
    let rest=name.strip_prefix("RW08_RC67_QUALITY_")?.strip_suffix("_receipt.json")?;
    if rest.is_empty()||!rest.bytes().all(|c|c.is_ascii_digit()){return None}
    rest.parse::<u64>().ok()
}

fn enabled()->bool {
    cfg!(all(windows,feature="native-composition-wry"))
        && super::rw_gpu_editor_adapter::review_requested()
        && std::env::args_os().any(|v|v.as_os_str()==std::ffi::OsStr::new("--rw08-temporal-auto-qa"))
        && std::env::var("RW08_TEMPORAL_AUTO_QA").as_deref()==Ok("1")
}
fn run_dir()->Result<PathBuf,String>{
    if !enabled(){return Err("RC68_AUTO_QA_NOT_ENABLED".into())}
    let root=PathBuf::from(std::env::var_os("RW08_TEMPORAL_AUTO_DIR")
        .ok_or("RC68_AUTO_QA_MISSING_OUTPUT_DIRECTORY")?);
    if !root.is_absolute(){return Err("RC68_AUTO_QA_OUTPUT_NOT_ABSOLUTE".into())}
    fs::create_dir_all(&root).map_err(|e|format!("RC68_AUTO_QA_MKDIR: {e}"))?;
    Ok(root)
}
fn variant()->Result<&'static str,String>{
    match std::env::var("RW08_TEMPORAL_AUTO_VARIANT").as_deref(){
        Ok("A")=>Ok("RC65"),Ok("B")=>Ok("RC66"),
        // RC75-HF3: same bounded Wry/Gateway ACK fixture mechanism, but no
        // RC65/66 history and no RC67 reconstruction capture dependencies.
        Ok("DLAA") if std::env::var("RW08_DLAA_GPU_AUTO_QA").as_deref()==Ok("1")
            && std::env::var("RW_NVIDIA_DLAA_EXECUTE").as_deref()==Ok("1")
            => Ok("DLAA"),
        _=>Err("RC68_AUTO_QA_VARIANT_INVALID".into())
    }
}
fn msaa4()->Result<bool,String>{
    match std::env::var("RW08_TEMPORAL_AUTO_MSAA4").as_deref(){
        Ok("0")=>Ok(false),Ok("1")=>Ok(true),_=>Err("RC68_AUTO_QA_MSAA_INVALID".into())
    }
}
fn log_event(dir:&PathBuf,action:&str,step:u32,frame:Option<u64>,metadata:&Value)->Result<(),String>{
    let line=json!({"contract":"RW08_RC68_AUTO_EVENT_0.1","action":action,"step":step,
        "frameSequence":frame,"variant":variant()?,"msaa4":msaa4()?,"metadata":metadata});
    let mut f=OpenOptions::new().create(true).append(true).open(dir.join("events.jsonl"))
        .map_err(|e|format!("RC68_AUTO_QA_LOG_OPEN: {e}"))?;
    writeln!(f,"{line}").map_err(|e|format!("RC68_AUTO_QA_LOG_WRITE: {e}"))
}

#[tauri::command]
pub fn rw08_temporal_auto_status()->Value{
    if !enabled(){return json!({"contract":"RW08_RC68_TEMPORAL_AUTO_QA_0.1","enabled":false})}
    json!({"contract":"RW08_RC68_TEMPORAL_AUTO_QA_0.1","enabled":true,
        "variant":variant().unwrap_or("INVALID"),"msaa4":msaa4().unwrap_or(false),
        "finalProfile":std::env::var("RW08_TEMPORAL_AUTO_FINAL").as_deref()==Ok("1")})
}

#[tauri::command]
pub fn rw08_temporal_auto_control(action:String,step:u32,frame_sequence:Option<u64>,
    metadata:Option<Value>)->Result<Value,String>{
    let dir=run_dir()?;
    if step>2000{return Err("RC68_AUTO_QA_STEP_BUDGET".into())}
    let data=metadata.unwrap_or(Value::Null);
    if data.to_string().len()>8192{return Err("RC68_AUTO_QA_METADATA_BUDGET".into())}
    if !matches!(action.as_str(),"record"|"capture"|"verify"|"finish"|"fail"){
        return Err("RC68_AUTO_QA_ACTION_INVALID".into());
    }
    let mut event_data=data.clone();
    let mut capture_receipt:Option<String>=None;
    let mut gpu_frame_sequence:Option<u64>=None;
    if action=="capture" {
        let pose_index=data["poseIndex"].as_u64()
            .filter(|index|*index<105).ok_or("RC68_AUTO_QA_CAPTURE_POSE_INVALID")?;
        let mut pending=PENDING_CAPTURE.lock().map_err(|_|"RC68_AUTO_QA_CAPTURE_LOCK")?;
        if pending.is_some(){return Err("RC68_AUTO_QA_CAPTURE_ALREADY_PENDING".into())}
        let flag=PathBuf::from("RW_VS4_AA1_QUALITY_CAPTURE_NOW.flag");
        if flag.exists(){return Err("RC68_AUTO_QA_STALE_CAPTURE_FLAG".into())}
        let nanos=SystemTime::now().duration_since(UNIX_EPOCH)
            .map_err(|_|"RC68_AUTO_QA_CLOCK_INVALID")?.as_nanos();
        let token=format!("RW08RC68_{}_{}_{}",variant()?,step,nanos);
        if token.len()>96{return Err("RC68_AUTO_QA_CAPTURE_TOKEN_BUDGET".into())}
        fs::write(&flag,format!("{token}\n"))
            .map_err(|e|format!("RC68_AUTO_QA_CAPTURE_SIGNAL: {e}"))?;
        *pending=Some(CaptureRequest{token:token.clone(),pose_index});
        event_data["captureToken"]=json!(token);
    }
    if action=="verify" {
        // Native Present sequence is NOT the D3D12 raster frame sequence:
        // an overlay/export can increment one independently of the other.
        let native_frame=frame_sequence.filter(|f|*f>0)
            .ok_or("RC68_AUTO_QA_NO_NATIVE_PRESENT")?;
        let mut pending=PENDING_CAPTURE.lock().map_err(|_|"RC68_AUTO_QA_CAPTURE_LOCK")?;
        let ticket=pending.as_ref().ok_or("RC68_AUTO_QA_NO_PENDING_CAPTURE")?;
        if data["captureToken"].as_str()!=Some(ticket.token.as_str()) ||
           data["poseIndex"].as_u64()!=Some(ticket.pose_index){
            return Err("RC68_AUTO_QA_CAPTURE_TOKEN_OR_POSE_MISMATCH".into())
        }
        let pointer=PathBuf::from("logs")
            .join(format!("RW08_RC68_AUTO_CAPTURE_{}.txt",ticket.token));
        let name=fs::read_to_string(&pointer)
            .map_err(|e|format!("RC68_AUTO_QA_CAPTURE_POINTER_MISSING token={}: {e}",ticket.token))?;
        let name=name.trim();
        let gpu_frame=parse_gpu_receipt_name(name)
            .ok_or("RC68_AUTO_QA_CAPTURE_POINTER_INVALID")?;
        let receipt=PathBuf::from("logs").join(name);
        let raw=fs::read_to_string(&receipt)
            .map_err(|e|format!("RC68_AUTO_QA_CAPTURE_MISSING gpuFrame={gpu_frame}: {e}"))?;
        let parsed:Value=serde_json::from_str(&raw)
            .map_err(|_|"RC68_AUTO_QA_CAPTURE_RECEIPT_INVALID")?;
        if parsed["autoQaToken"].as_str()!=Some(ticket.token.as_str()) ||
           parsed["frameSequence"].as_u64()!=Some(gpu_frame) ||
           parsed["variant"].as_str()!=Some(variant()?) ||
           parsed["msaa4"].as_bool()!=Some(msaa4()?) ||
           parsed["sceneRevision"].as_u64()!=data["sceneRevision"].as_u64() ||
           parsed["width"].as_u64().unwrap_or(0)==0 ||
           parsed["height"].as_u64().unwrap_or(0)==0 {
            return Err("RC68_AUTO_QA_CAPTURE_RECEIPT_MISMATCH".into())
        }
        event_data["captureReceipt"]=json!(receipt_name_for_frame(gpu_frame));
        event_data["gpuFrameSequence"]=json!(gpu_frame);
        event_data["nativePresentSequence"]=json!(native_frame);
        capture_receipt=Some(receipt_name_for_frame(gpu_frame));
        gpu_frame_sequence=Some(gpu_frame);
        *pending=None;
    }
    log_event(&dir,&action,step,frame_sequence,&event_data)?;
    if action=="finish"||action=="fail"{
        let success=action=="finish";
        let final_receipt=json!({"contract":"RW08_RC68_TEMPORAL_AUTO_QA_RESULT_0.1",
            "passed":success,"variant":variant()?,"msaa4":msaa4()?,"step":step,
            "frameSequence":frame_sequence,"metadata":data});
        fs::write(dir.join("result.json"),format!("{final_receipt}\n"))
            .map_err(|e|format!("RC68_AUTO_QA_RESULT_WRITE: {e}"))?;
        // Let the IPC response reach WebView before releasing the real Wry process.
        std::thread::spawn(move||{
            std::thread::sleep(Duration::from_millis(400));
            std::process::exit(if success{0}else{9});
        });
    }
    Ok(json!({"ok":true,"action":action,"step":step,
        "nativePresentSequence":frame_sequence,"captureToken":event_data["captureToken"],
        "captureReceipt":capture_receipt,"gpuFrameSequence":gpu_frame_sequence}))
}

//! Official SESSION-0 and ProcessTransport RPC 0.1 Rust client.
//! Use only inside a Tool's Rust Core. Never send launchToken to Vite/UI.
use std::{env, fs::OpenOptions, io::{self, Read, Write}};
use serde::{Deserialize, Serialize};

pub const CONTRACT: &str = "RW_PILOT_STANDALONE_TOOL_SESSION_0.1";
pub const PROCESS_CONTRACT: &str = "RW_PILOT_PROCESS_TRANSPORT_0.1";
const MAX_FRAME:usize=65536;

#[derive(Debug)]
pub enum PilotClientError {
    NotManaged,
    Transport(io::Error),
    Protocol(String),
    Incompatible(String),
    HostRpc { code:String,message:String,recoverable:bool },
}
impl std::fmt::Display for PilotClientError {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        match self {
            Self::NotManaged=>write!(f,"NO_PILOT_SESSION: launch this Tool through RW_PILOT"),
            Self::Transport(e)=>write!(f,"SESSION_HOST_UNAVAILABLE: {e}"),
            Self::Protocol(e)=>write!(f,"SESSION_PROTOCOL_ERROR: {e}"),
            Self::Incompatible(e)=>write!(f,"SESSION_PROTOCOL_UNSUPPORTED: {e}"),
            Self::HostRpc{code,message,..}=>write!(f,"{code}: {message}"),
        }
    }
}
impl std::error::Error for PilotClientError {}
impl From<io::Error> for PilotClientError { fn from(e:io::Error)->Self{Self::Transport(e)} }

#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SessionWorkspace { pub uid:String,pub name:String,pub kind:String }
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SessionTool { pub tool_id:String,pub version:String }
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SessionPermissions {pub domain_write:bool,pub resource_write:bool}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(rename_all="camelCase")]
pub struct SessionWelcome {
    pub session_id:String,
    pub workspace:SessionWorkspace,
    pub tool:SessionTool,
    pub pilot_version:String,
    pub sdk_version:String,
    pub capabilities:Vec<String>,
    pub permissions:SessionPermissions,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    contract:String,
    #[serde(rename="type")]
    kind:String,
    #[serde(rename="requestId")]
    request_id:String,
    payload:serde_json::Value,
}
fn envelope(kind:&str,request:&str,payload:serde_json::Value)->Vec<u8>{
    serde_json::to_vec(&serde_json::json!({"contract":CONTRACT,"type":kind,"requestId":request,"payload":payload})).expect("JSON")
}
fn send(stream:&mut std::fs::File, data:&[u8])->Result<(),PilotClientError>{
    if data.is_empty() || data.len()>MAX_FRAME {return Err(PilotClientError::Protocol("frame too large".into()));}
    stream.write_all(&(data.len() as u32).to_le_bytes())?;
    stream.write_all(data)?;
    stream.flush()?;
    Ok(())
}
fn receive(stream:&mut std::fs::File)->Result<Envelope,PilotClientError>{
    let mut prefix=[0u8;4];stream.read_exact(&mut prefix)?;
    let len=u32::from_le_bytes(prefix) as usize;
    if len==0||len>MAX_FRAME{return Err(PilotClientError::Protocol("invalid frame length".into()));}
    let mut body=vec![0u8;len];stream.read_exact(&mut body)?;
    let msg:Envelope=serde_json::from_slice(&body).map_err(|_|PilotClientError::Protocol("invalid JSON envelope".into()))?;
    if msg.contract!=CONTRACT && msg.contract!=PROCESS_CONTRACT{return Err(PilotClientError::Incompatible(msg.contract));}
    Ok(msg)
}

pub struct PilotClient {
    stream:std::fs::File,
    welcome:SessionWelcome,
    counter:u64,
    connected:bool,
}
impl PilotClient {
    pub fn connect_from_launch_env(tool_id:&str,tool_version:&str)->Result<Self,PilotClientError>{
        #[cfg(not(windows))]
        {let _=(tool_id,tool_version);return Err(PilotClientError::NotManaged);}
        #[cfg(windows)] {
            let endpoint=env::var("RW_PILOT_IPC_ENDPOINT").map_err(|_|PilotClientError::NotManaged)?;
            // Remove credential from this process environment as soon as read;
            // token must never cross frontend / diagnostics boundary.
            let token=env::var("RW_PILOT_LAUNCH_TOKEN").map_err(|_|PilotClientError::NotManaged)?;
            env::remove_var("RW_PILOT_LAUNCH_TOKEN");
            let contract=env::var("RW_PILOT_SESSION_CONTRACT").map_err(|_|PilotClientError::NotManaged)?;
            if contract!=CONTRACT{return Err(PilotClientError::Incompatible(contract));}
            if !endpoint.starts_with(r"\\.\pipe\rw-pilot-") || token.len()!=64 {
                return Err(PilotClientError::Protocol("invalid launch bootstrap".into()));
            }
            let mut stream=OpenOptions::new().read(true).write(true).open(endpoint)?;
            let req="hello_1";
            let hello=envelope("HELLO",req,serde_json::json!({
                "toolId":tool_id,"toolVersion":tool_version,"launchToken":token,"clientPid":std::process::id()
            }));
            send(&mut stream,&hello)?;
            let packet=receive(&mut stream)?;
            if packet.contract!=CONTRACT || packet.kind!="WELCOME" || packet.request_id!=req {
                return Err(PilotClientError::Protocol("WELCOME handshake missing".into()));
            }
            let welcome:SessionWelcome=serde_json::from_value(packet.payload)
                .map_err(|_|PilotClientError::Protocol("bad WELCOME payload".into()))?;
            if welcome.tool.tool_id!=tool_id || welcome.tool.version!=tool_version ||
                !welcome.capabilities.iter().any(|c|c=="SESSION_PING") {
                return Err(PilotClientError::Incompatible("Tool/capabilities mismatch".into()));
            }
            Ok(Self{stream,welcome,counter:1,connected:true})
        }
    }
    pub fn session(&self)->&SessionWelcome{&self.welcome}
    pub fn ping(&mut self,nonce:&str)->Result<(),PilotClientError>{
        if !self.connected{return Err(PilotClientError::NotManaged);}
        if nonce.is_empty()||nonce.chars().count()>128{return Err(PilotClientError::Protocol("nonce too long".into()));}
        self.counter+=1;
        let req=format!("ping_{}",self.counter);
        send(&mut self.stream,&envelope("PING",&req,serde_json::json!({"nonce":nonce})))?;
        let packet=receive(&mut self.stream)?;
        if packet.contract!=CONTRACT||packet.kind!="PONG"||packet.request_id!=req||packet.payload.get("nonce").and_then(|v|v.as_str())!=Some(nonce) {
            self.connected=false;
            return Err(PilotClientError::Protocol("PONG mismatch".into()));
        }
        Ok(())
    }
    pub fn disconnect(&mut self){
        if self.connected {
            self.counter+=1;
            let _=send(&mut self.stream,&envelope("GOODBYE",&format!("bye_{}",self.counter),serde_json::json!({})));
            self.connected=false;
        }
    }
}
impl Drop for PilotClient {fn drop(&mut self){self.disconnect();}}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn correct_frame_bounded() {
        let json=envelope("PING","ping_1",serde_json::json!({"nonce":"test"}));
        assert!(!json.is_empty() && json.len()<=MAX_FRAME);
    }
}

/// Versioned generic ProcessTransport RPC. This is available only when the
/// authenticated Host WELCOME advertises PROCESS_RPC_0.1. The transport never
/// exposes launch token, Domain root or raw registry file paths to Vite.
impl PilotClient {
    pub fn supports_process_rpc(&self)->bool {
        self.welcome.capabilities.iter().any(|v|v=="PROCESS_RPC_0.1")
    }
    pub fn rpc(&mut self,operation:&str,input:serde_json::Value)->Result<serde_json::Value,PilotClientError> {
        if !self.connected{return Err(PilotClientError::NotManaged);}
        if !self.supports_process_rpc(){return Err(PilotClientError::Incompatible("PROCESS_RPC_0.1 not granted".into()));}
        if operation.len()>64 || operation.is_empty() || !operation.bytes().all(|b|b.is_ascii_uppercase()||b==b'_'){
            return Err(PilotClientError::Protocol("Invalid RPC operation".into()));
        }
        self.counter+=1;
        let request=format!("rpc_{}",self.counter);
        let frame=serde_json::to_vec(&serde_json::json!({
            "contract":PROCESS_CONTRACT,"type":"RPC_REQUEST","requestId":request,
            "payload":{"operation":operation,"input":input}
        })).map_err(|e|PilotClientError::Protocol(e.to_string()))?;
        send(&mut self.stream,&frame)?;
        let answer=receive(&mut self.stream)?;
        if answer.contract!=PROCESS_CONTRACT || answer.request_id!=request {
            self.connected=false;return Err(PilotClientError::Protocol("RPC contract/requestId mismatch".into()));
        }
        match answer.kind.as_str() {
            "RPC_RESULT"=>answer.payload.get("data").cloned().ok_or_else(||PilotClientError::Protocol("RPC result missing data".into())),
            "RPC_ERROR"=>{
                let code=answer.payload.get("code").and_then(|v|v.as_str()).unwrap_or("RPC_ERROR");
                let message=answer.payload.get("message").and_then(|v|v.as_str()).unwrap_or("Host rejected request");
                Err(PilotClientError::HostRpc{code:code.into(),message:message.into(),recoverable:answer.payload.get("recoverable").and_then(|v|v.as_bool()).unwrap_or(false)})
            },
            _=>{self.connected=false;Err(PilotClientError::Protocol("Unexpected RPC reply type".into()))}
        }
    }
    pub fn host_error(&self,_error:&PilotClientError)->bool{matches!(_error,PilotClientError::HostRpc{recoverable:true,..})}
    pub fn discard_stage(&mut self,token:&str)->Result<(),PilotClientError>{self.rpc("BLOB_DISCARD",serde_json::json!({"token":token}))?;Ok(())}
    pub fn list_resources(&mut self,query:Option<serde_json::Value>)->Result<serde_json::Value,PilotClientError>{
        let mut rows=Vec::new();let mut offset=0usize;
        loop {
            let page=self.rpc("RESOURCE_LIST",serde_json::json!({"query":query,"offset":offset,"limit":16}))?;
            let items=page.get("items").and_then(|v|v.as_array()).ok_or_else(||PilotClientError::Protocol("Invalid Resource page".into()))?;
            if items.is_empty() && page.get("nextOffset").is_some_and(|v|!v.is_null()){
                return Err(PilotClientError::Protocol("Empty non-terminal page".into()));
            }
            rows.extend(items.iter().cloned());
            if let Some(next)=page.get("nextOffset").and_then(|v|v.as_u64()) {offset=next as usize;} else {break;}
        }
        Ok(serde_json::Value::Array(rows))
    }
    pub fn resolve_resource(&mut self,reference:serde_json::Value)->Result<serde_json::Value,PilotClientError>{
        self.rpc("RESOURCE_RESOLVE",serde_json::json!({"reference":reference}))
    }
    pub fn list_documents(&mut self)->Result<serde_json::Value,PilotClientError>{
        self.rpc("DOCUMENT_LIST",serde_json::json!({}))
    }
    pub fn get_document(&mut self,name:&str)->Result<Vec<u8>,PilotClientError>{
        let result=self.rpc("DOCUMENT_OPEN",serde_json::json!({"name":name}))?;
        self.read_blob(result.get("blob").ok_or_else(||PilotClientError::Protocol("missing blob".into()))?)
    }
    pub fn put_document(&mut self,name:&str,bytes:&[u8],expected_hash:Option<&str>)->Result<serde_json::Value,PilotClientError>{
        let stage=self.stage_binary("DOCUMENT",bytes)?;
        let result=self.rpc("DOCUMENT_SAVE",serde_json::json!({"token":stage,"name":name,"expectedHash":expected_hash}));
        let _=self.discard_stage(&stage);result
    }
    pub fn materialize_resource(&mut self,reference:serde_json::Value)->Result<(serde_json::Value,Vec<u8>),PilotClientError>{
        let result=self.rpc("RESOURCE_MATERIALIZE",serde_json::json!({"reference":reference}))?;
        let bytes=self.read_blob(result.get("blob").ok_or_else(||PilotClientError::Protocol("Missing Resource blob".into()))?)?;
        Ok((result,bytes))
    }
    pub fn publish_resource(&mut self,descriptor:serde_json::Value,expected_revision:u64,format:&str,bytes:&[u8])->Result<serde_json::Value,PilotClientError>{
        let hash=sha256_bytes(bytes);
        if descriptor.get("contentHash").and_then(|v|v.as_str())!=Some(hash.as_str()) {
            return Err(PilotClientError::Protocol("Descriptor contentHash differs from bytes".into()));
        }
        let stage=self.stage_binary("RESOURCE",bytes)?;
        let result=self.rpc("RESOURCE_PUBLISH",serde_json::json!({"token":stage,"descriptor":descriptor,"expectedRevision":expected_revision,"format":format}));
        let _=self.discard_stage(&stage);result
    }
    pub fn stage_binary(&mut self,purpose:&str,bytes:&[u8])->Result<String,PilotClientError>{
        use base64::Engine as _;
        if (bytes.is_empty() && purpose!="DOMAIN_FILE") || bytes.len()>256*1024*1024{return Err(PilotClientError::Protocol("Blob size out of bounds".into()));}
        let begin=self.rpc("BLOB_BEGIN",serde_json::json!({"purpose":purpose,"byteLength":bytes.len(),"sha256":sha256_bytes(bytes)}))?;
        let token=begin.get("token").and_then(|v|v.as_str()).ok_or_else(||PilotClientError::Protocol("Host omitted stage token".into()))?.to_string();
        for (i,chunk) in bytes.chunks(32*1024).enumerate() {
            if let Err(e)=self.rpc("BLOB_UPLOAD",serde_json::json!({"token":token,"offset":i*32*1024,"base64":base64::engine::general_purpose::STANDARD.encode(chunk)})) {let _=self.discard_stage(&token);return Err(e);}
        }
        if let Err(e)=self.rpc("BLOB_FINISH",serde_json::json!({"token":token})){let _=self.discard_stage(&token);return Err(e);}
        Ok(token)
    }
    pub fn read_blob(&mut self,blob:&serde_json::Value)->Result<Vec<u8>,PilotClientError>{
        use base64::Engine as _;
        let token=blob.get("token").and_then(|v|v.as_str()).ok_or_else(||PilotClientError::Protocol("Blob token missing".into()))?;
        let length=blob.get("byteLength").and_then(|v|v.as_u64()).ok_or_else(||PilotClientError::Protocol("Blob length missing".into()))?;
        let hash=blob.get("sha256").and_then(|v|v.as_str()).ok_or_else(||PilotClientError::Protocol("Blob hash missing".into()))?.to_string();
        if length>256*1024*1024{return Err(PilotClientError::Protocol("Blob exceeds limit".into()));}
        let mut out=Vec::with_capacity(length as usize);
        while out.len()<length as usize {
            let data=self.rpc("BLOB_READ",serde_json::json!({"token":token,"offset":out.len(),"limit":32*1024}))?;
            let encoded=data.get("base64").and_then(|v|v.as_str()).ok_or_else(||PilotClientError::Protocol("Chunk missing".into()))?;
            let chunk=base64::engine::general_purpose::STANDARD.decode(encoded).map_err(|_|PilotClientError::Protocol("Bad chunk encoding".into()))?;
            if chunk.is_empty()||chunk.len()>32*1024||out.len()+chunk.len()>length as usize{return Err(PilotClientError::Protocol("Bad chunk length".into()));}
            out.extend_from_slice(&chunk);
        }
        if sha256_bytes(&out)!=hash{return Err(PilotClientError::Protocol("Blob SHA-256 mismatch".into()));}
        let _=self.rpc("BLOB_DISCARD",serde_json::json!({"token":token}));
        Ok(out)
    }
}
fn sha256_bytes(bytes:&[u8])->String {
    use sha2::{Digest,Sha256};
    format!("sha256:{:x}",Sha256::digest(bytes))
}

/// Typed domain-local File API. Paths are UTF-8 relative to the current Tool
/// domain root. No file extension allowlist, no Windows absolute paths.
impl PilotClient {
    pub fn supports_domain_files(&self)->bool {
        self.welcome.capabilities.iter().any(|x|x=="DOMAIN_FILE_IO_0.1")
    }
    fn require_domain_files(&self)->Result<(),PilotClientError>{
        if !self.supports_domain_files(){return Err(PilotClientError::Incompatible("DOMAIN_FILE_IO_0.1 not granted by Pilot Host".into()));}
        Ok(())
    }
    pub fn list_files(&mut self,prefix:Option<&str>)->Result<serde_json::Value,PilotClientError>{
        self.require_domain_files()?;
        let mut files=Vec::new();let mut offset=0usize;
        loop {
            let page=self.rpc("DOMAIN_FILE_LIST",serde_json::json!({"prefix":prefix.unwrap_or(""),"offset":offset,"limit":32}))?;
            let current=page.get("files").and_then(|v|v.as_array()).ok_or_else(||PilotClientError::Protocol("Invalid domain file page".into()))?;
            files.extend(current.iter().cloned());
            if page.get("truncated").and_then(|v|v.as_bool())==Some(true) {
                return Err(PilotClientError::Incompatible("File listing limit reached; use a narrower prefix".into()));
            }
            if let Some(next)=page.get("nextOffset").and_then(|v|v.as_u64()) {
                if next as usize<=offset{return Err(PilotClientError::Protocol("Invalid file-list pagination".into()));}
                offset=next as usize;
            }else{break;}
        }
        Ok(serde_json::Value::Array(files))
    }
    pub fn get_file(&mut self,path:&str)->Result<(serde_json::Value,Vec<u8>),PilotClientError>{
        self.require_domain_files()?;
        let meta=self.rpc("DOMAIN_FILE_OPEN",serde_json::json!({"path":path}))?;
        let bytes=self.read_blob(meta.get("blob").ok_or_else(||PilotClientError::Protocol("Domain file blob missing".into()))?)?;
        Ok((meta,bytes))
    }
    pub fn put_file(&mut self,path:&str,bytes:&[u8],expected_hash:Option<&str>)->Result<serde_json::Value,PilotClientError>{
        self.require_domain_files()?;
        let token=self.stage_binary("DOMAIN_FILE",bytes)?;
        let result=self.rpc("DOMAIN_FILE_SAVE",serde_json::json!({"path":path,"token":token,"expectedHash":expected_hash}));
        let _=self.discard_stage(&token);
        result
    }
    pub fn delete_file(&mut self,path:&str,expected_hash:&str)->Result<serde_json::Value,PilotClientError>{
        self.require_domain_files()?;
        self.rpc("DOMAIN_FILE_DELETE",serde_json::json!({"path":path,"expectedHash":expected_hash}))
    }
    pub fn move_file(&mut self,source:&str,destination:&str,expected_hash:&str)->Result<serde_json::Value,PilotClientError>{
        self.require_domain_files()?;
        self.rpc("DOMAIN_FILE_MOVE",serde_json::json!({"source":source,"destination":destination,"expectedHash":expected_hash}))
    }
}

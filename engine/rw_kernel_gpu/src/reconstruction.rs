//! GPU-owned mapping of neutral requests to the private native transport.
use rw_render_contracts::reconstruction::{ReconstructionRequest,ReconstructionAvailability,ReconstructionDebugView};
pub fn resolve_interactive(request:&ReconstructionRequest)->Result<u32,String>{
    if let Some(debug)=request.debug_view.as_deref(){
        if request.reconstruction!="NVIDIA_DLSS_RR"||request.aa!="OFF" {return Err("RW_RT_DEBUG_VIEW_UNSUPPORTED".into());}
        return RR_DEBUG_VIEWS.iter().position(|(id,_)|*id==debug)
            .map(|index|175+index as u32).ok_or_else(||"RW_RT_DEBUG_VIEW_UNSUPPORTED".into());
    }
    match (request.reconstruction.as_str(),request.aa.as_str()) {
        ("NVIDIA_RELAX","OFF")=>Ok(154),
        ("NVIDIA_RELAX","TEMPORAL")=>Ok(153),
        ("NVIDIA_RELAX","DLAA")=>Ok(169),
        ("NVIDIA_REBLUR","OFF")=>Ok(166),
        ("NVIDIA_REBLUR","TEMPORAL")=>Ok(165),
        ("NVIDIA_REBLUR","DLAA")=>Ok(170),
        ("NVIDIA_DLSS_RR","OFF")=>Ok(175),
        _=>Err("RW_RT_RECONSTRUCTION_REQUEST_UNSUPPORTED".into()),
    }
}
// Ordered private native selectors, never sent as numeric IDs by UI.
const RR_DEBUG_VIEWS:[(&str,&str);11]=[
    ("BEAUTY","BEAUTY / RR OUTPUT"),("RAW_INPUT","RAW INPUT"),("LINEAR_DEPTH","LINEAR DEPTH"),
    ("NORMALS","NORMALS"),("ROUGHNESS","ROUGHNESS"),("DIFFUSE_ALBEDO","DIFFUSE ALBEDO"),
    ("SPECULAR_ALBEDO","SPECULAR ALBEDO"),("MOTION_VECTORS","MOTION VECTORS"),
    ("SPECULAR_HIT_T","SPECULAR HIT T"),("PRIMARY_ID","PRIMARY ID"),("VALIDITY","VALIDITY")];
pub fn requires_runtime_readiness(request:&ReconstructionRequest)->bool {request.reconstruction=="NVIDIA_DLSS_RR"}
pub fn validate_legacy_selector(view:u32)->Result<(),String>{
    if (175..=185).contains(&view) {return Err("RW_RT_RECONSTRUCTION_REQUIRES_NEUTRAL_REQUEST".into());}
    Ok(())
}
pub fn reconstruction_availability(code:i32, diagnostic:String)->Vec<ReconstructionAvailability>{
    vec![ReconstructionAvailability{id:"NVIDIA_DLSS_RR",label:"NVIDIA DLSS RR",state:match code{0=>"READY",1=>"PENDING",3=>"FAILED",_=>"UNAVAILABLE"},selectable:code==0,diagnostic,aa_locked:true,native_scale:true,debug_views:if code==0{RR_DEBUG_VIEWS.iter().map(|&(id,label)|ReconstructionDebugView{id,label}).collect()}else{vec![]}}]
}
pub fn unavailable_reconstructions()->Vec<ReconstructionAvailability>{
    reconstruction_availability(2,"NATIVE_SESSION_UNAVAILABLE".into())
}

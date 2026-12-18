//! PT.3A: checked transient payload boundary. No Resource UID, accepted revision,
//! persistent cache, filesystem, provider registration or project mutation.
use crate::{contract::{error,Result},identity::sha256,plan::Plan,ClippingPolicy,EncodedDraft};

/// Verify a complete generated set against the exact prepared request. This checks
/// metadata, byte identity and PNG header, not authenticity or arbitrary PNG decoding.
/// The future provider must still resolve pins, validate persisted payloads and commit.
pub fn validate_payload(plan:&Plan,draft:&EncodedDraft)->Result<()> {
    let fail=|path:&str,msg:&str|error("PT_COMMIT",path,msg);
    if [draft.width,draft.height]!=plan.dimensions()||draft.profile!=plan.profile||&draft.identity!=plan.semantic_identity()||draft.clipping_policy!=ClippingPolicy::Reject||draft.outputs.len()!=plan.outputs.len(){
        return Err(fail("/outputs","draft identity, dimensions, policy or count mismatch"));
    }
    let production=plan.profile=="rw.pt.cpu.production/1";
    let png_limit=if production{80*1024*1024}else{5*1024*1024};
    let set_limit=if production{240*1024*1024}else{32*1024*1024};
    let mut total=0usize;
    for (expected,output) in plan.outputs.iter().zip(&draft.outputs){
        let path=format!("/outputs/{}",expected.id);
        if output.id!=expected.id||output.semantic!=expected.semantic||output.encoding!=expected.encoding{return Err(fail(&path,"output identity/type mismatch"));}
        let (depth,color,channels)=match output.encoding.as_str(){
            "srgb8.rgb"|"data8.rgb"|"normal8.rgb"=>(8,2,3),"srgb8.rgba"=>(8,6,4),"data8.r"=>(8,0,1),"data16.r"=>(16,0,1),_=>return Err(fail(&path,"unknown encoding"))
        };
        let bytes=&output.png;
        if bytes.len()<33||bytes.len()>png_limit||bytes[..8]!=[137,80,78,71,13,10,26,10]||bytes[8..16]!=[0,0,0,13,73,72,68,82]||bytes[16..20]!=(draft.width as u32).to_be_bytes()||bytes[20..24]!=(draft.height as u32).to_be_bytes()||bytes[24]!=depth||bytes[25]!=color||sha256(bytes)!=output.sha256{
            return Err(fail(&path,"PNG header, dimensions, encoding or content hash mismatch"));
        }
        if output.height_range!=expected.height_range||crate::png_height_range(bytes)?!=expected.height_range{return Err(fail(&path,"physical range metadata mismatch"));}
        if output.channels.len()!=channels||output.channels.iter().any(|r|!r.min.is_finite()||!r.max.is_finite()||r.min>r.max||r.min<0.||r.max>1.||r.clipped!=0){return Err(fail(&path,"invalid channel range or clipping"));}
        total=total.checked_add(bytes.len()).ok_or_else(||fail(&path,"payload size overflow"))?;
    }
    if total>set_limit{return Err(fail("/outputs","set byte budget exceeded"));}
    Ok(())
}

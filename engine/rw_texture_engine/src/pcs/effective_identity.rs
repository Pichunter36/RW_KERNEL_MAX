//! Candidate-only identity, separate from authoring bytes, legacy SemanticIdentity
//! and internal revision admission. No persistent cache consumer is switched.
use crate::{contract::{Result,error}, identity::{hash_value,sha256}, Plan};
use serde_json::{Value,json};
use std::collections::BTreeMap;

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct CandidateIdentity {
    pub scheme: &'static str,
    pub authoring_sha256: String,
    pub effective_sha256: String,
    pub output_sha256: BTreeMap<String,String>,
}
#[derive(Debug)]
pub struct CandidatePlan {
    pub plan: Plan,
    pub identity: CandidateIdentity,
    /// Exact validated public declarations in authored order. Not Pilot data.
    pub public_parameters: Vec<Value>,
    /// Read-only native root projection for the editor; never persisted or hashed.
    pub editor_view: Value,
}
fn policy_fingerprint()->&'static str {
    static KEY:std::sync::OnceLock<String>=std::sync::OnceLock::new();
    KEY.get_or_init(||hash_value(b"rw.artist.pcs.policy.candidate/1",&json!([
        crate::identity::engine_source_sha256(),
        sha256(include_bytes!("../pcs.rs")),
        sha256(include_bytes!("generator_adapter.rs")),
        sha256(include_bytes!("control_ops.rs")),
        sha256(include_bytes!("domain_projection.rs")),
        sha256(include_bytes!("recipe_candidate.rs")),
        sha256(include_bytes!("recipe_candidate/uniform_boundary.rs")),
        sha256(include_bytes!("revision_candidate.rs")),
        sha256(include_bytes!("composite_candidate.rs")),
        sha256(include_bytes!("../composite.rs")),
        sha256(include_bytes!("effective_identity.rs")),
        sha256(include_bytes!("../../../rw_expression_core/src/lib.rs")),
        sha256(include_bytes!("../../../rw_expression_core/Cargo.toml")),
    ]))).as_str()
}
/// Use the already admitted native execution closure. The existing per-step
/// key includes typed native args, upstream fields, shape and seed identity.
/// Do NOT use selected_output_execution_key: it includes the whole Recipe digest.
/// The underlying step key still uses native Debug representations; this is a
/// conservative in-process candidate, not a frozen cross-build binary ABI.
pub(super) fn candidate_plan(plan:Plan, authored:&Value, public_parameters:Vec<Value>,editor_view:Value)->Result<CandidatePlan>{
    let mut slots=BTreeMap::new();
    for step in &plan.steps {
        for (port,slot) in step.slots.iter().enumerate(){
            slots.insert(*slot,(&step.cache_key,port));
        }
    }
    let context=json!({"policy":policy_fingerprint(),"engine":"rw.pt.cpu.core/3","encoder":"rw.pt.png/1",
        "arch":std::env::consts::ARCH,"os":std::env::consts::OS,"width":plan.width,"height":plan.height,
        "tile":plan.tile,"wrap":plan.wrap,"seed":plan.seed,"profile":plan.profile});
    let mut output_sha256=BTreeMap::new();
    for output in &plan.outputs {
        let (key,port)=slots.get(&output.field).ok_or_else(||error("PCS_IDENTITY","/outputs","missing native output closure"))?;
        let payload=json!({"context":context,"id":output.id,"semantic":output.semantic,"encoding":output.encoding,
            "type":output.ty,"nativeStep":key,"nativePort":port,"heightRange":output.height_range.map(|r|[r.min_mm.to_bits(),r.max_mm.to_bits()])});
        output_sha256.insert(output.id.clone(),hash_value(b"rw.artist.pcs.output.candidate/1",&payload));
    }
    let effective_sha256=hash_value(b"rw.artist.pcs.effective.candidate/1",&json!({"context":context,"outputs":output_sha256}));
    let authoring_sha256=hash_value(b"rw.artist.pcs.authoring.candidate/1",authored);
    Ok(CandidatePlan{plan,identity:CandidateIdentity{scheme:"rw.artist.pcs.candidate/1",authoring_sha256,effective_sha256,output_sha256},public_parameters,editor_view})
}

//! III-A1.1: shared semantic output checks and sealed CPU field admission.
//! No IO, Host authority, cache insertion, renderer ABI or publication receipt.
use crate::{contract::{error, Result}, evaluate::{generate, Draft, Output}, plan::Plan,
    HeightRange, SemanticIdentity};
use std::{collections::BTreeSet, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClippingPolicy { Reject, AllowReported }
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRange { pub min: f64, pub max: f64, pub clipped: u64 }

/// The existing field types determine active lanes and normal interpretation.
/// Inactive lanes are storage padding, not semantic channels.
#[derive(Clone, Copy)]
pub(crate) struct SampleSemantics { pub channels: usize, pub normal: bool }
impl SampleSemantics {
    pub(crate) fn for_output(output: &Output) -> Result<Self> {
        let ty = crate::output_field_type(&output.semantic, &output.encoding);
        if ty != Some(output.field_type.as_str()) {
            return Err(error("PT_TYPE", format!("/outputs/{}", output.id), "output semantic/encoding/type mismatch"));
        }
        let (channels, normal) = match output.field_type.as_str() {
            "F.float" | "F.mask" => (1, false),
            "F.color3" | "F.vec3" => (3, false),
            "F.color4" => (4, false),
            "F.normalTS" => (3, true),
            _ => return Err(error("PT_TYPE", "/outputs", "unsupported field type")),
        };
        Ok(Self { channels, normal })
    }
}

/// No public admission of caller-constructed Drafts. Match every output, in order,
/// against the sealed Plan before either consumer sees its samples.
pub(crate) fn validate_draft(plan: &Plan, draft: &Draft) -> Result<()> {
    let len = plan.width.checked_mul(plan.height)
        .filter(|&n| n != 0 && n.checked_mul(std::mem::size_of::<[f32;4]>()).is_some())
        .ok_or_else(|| error("PT_BUDGET", "/bake", "invalid field extent"))?;
    if [draft.width, draft.height] != plan.dimensions() || draft.profile != plan.profile || draft.outputs.len() != plan.outputs.len() {
        return Err(error("PT_COMMIT", "/outputs", "field draft dimensions, profile or count mismatch"));
    }
    for (out, expected) in draft.outputs.iter().zip(&plan.outputs) {
        let path = format!("/outputs/{}", expected.id);
        if out.id != expected.id || out.semantic != expected.semantic || out.encoding != expected.encoding || out.field_type != expected.ty || out.pixels.len() != len {
            return Err(error("PT_COMMIT", &path, "field output identity, type or extent mismatch"));
        }
        SampleSemantics::for_output(out)?;
        if expected.height_range.is_some_and(|r| out.semantic != "height" || !r.valid()) {
            return Err(error("PT_RANGE", &path, "invalid physical height range metadata"));
        }
    }
    Ok(())
}

/// Shared legacy-compatible range semantics. Color stays linear here; normalTS
/// is signed and nonzero in storage, normalized/remapped only for range checks
/// and encoding. Reported ranges match the encoded route, before sRGB transfer.
/// Callback receives validated active samples (not clamped or quantized).
pub(crate) fn visit_samples(output: &Output, width: usize, policy: ClippingPolicy,
    cancelled: &mut impl FnMut() -> bool, mut visit: impl FnMut(&[f64])) -> Result<Vec<ChannelRange>> {
    let path = format!("/outputs/{}", output.id);
    let semantics = SampleSemantics::for_output(output)?;
    if width == 0 || output.pixels.is_empty() || output.pixels.len() % width != 0 {
        return Err(error("PT_COMMIT", &path, "invalid sample lattice"));
    }
    let mut ranges = vec![ChannelRange { min: f64::INFINITY, max: f64::NEG_INFINITY, clipped: 0 }; semantics.channels];
    for row in output.pixels.chunks_exact(width) {
        if cancelled() { return Err(error("PT_CANCELLED", &path, "output validation cancelled")); }
        for pixel in row {
            let mut p = pixel.map(f64::from);
            if !p[..semantics.channels].iter().all(|v| v.is_finite()) {
                return Err(error("PT_NONFINITE", &path, "nonfinite output"));
            }
            if semantics.normal {
                let len = p[0].hypot(p[1]).hypot(p[2]);
                if len == 0. || !len.is_finite() { return Err(error("PT_RANGE", &path, "invalid normal length")); }
                for v in &mut p[..3] { *v = (*v / len + 1.) * 0.5; }
            }
            for (r, &x) in ranges.iter_mut().zip(&p) {
                r.min = r.min.min(x); r.max = r.max.max(x);
                if !(0.0..=1.0).contains(&x) { r.clipped += 1; }
            }
            visit(&p[..semantics.channels]);
        }
    }
    if policy == ClippingPolicy::Reject && ranges.iter().any(|r| r.clipped != 0) {
        return Err(error("PT_RANGE", &path, format!("encoding clipping requires explicit consent: {ranges:?}")));
    }
    Ok(ranges)
}

/// Native-only descriptor. Encoding is the source's declared output encoding,
/// not the representation of the float samples. No sampling mapping implied.
#[derive(Debug)]
pub struct FieldLease {
    output: Output,
    height_range: Option<HeightRange>,
    execution_key:String,
    channels: Vec<ChannelRange>,
}
impl FieldLease {
    pub fn id(&self) -> &str { &self.output.id }
    pub fn semantic(&self) -> &str { &self.output.semantic }
    pub fn field_type(&self) -> &str { &self.output.field_type }
    pub fn declared_encoding(&self) -> &str { &self.output.encoding }
    /// Immutable linear/data or signed normal samples. Only active lanes are meaningful.
    /// Normal consumers must normalize signed XYZ before use; no tangent frame is inferred.
    pub fn pixels(&self) -> &[[f32;4]] { self.output.pixels.as_slice() }
    pub fn height_range(&self) -> Option<HeightRange> { self.height_range }
    pub fn execution_key(&self)->&str{&self.execution_key}
    pub fn channel_ranges(&self) -> &[ChannelRange] { &self.channels }
}

/// Owns the entire admitted output set and its generation descriptor. Samples
/// are row-major on the evaluator's texel-center lattice (x+0.5,y+0.5); tile
/// describes the generation extent, not the consumer's mapping transform.
/// No Clone,
/// public constructor, serde or Arc escape; consumers borrow the set/fields.
#[derive(Debug)]
pub struct AdmittedFields {
    dimensions: [usize;2],
    tile_mm: [f32;2],
    wrap: bool,
    profile: String,
    identity: SemanticIdentity,
    resolved_recipe_ref: crate::ResourceRef,
    fields: Vec<FieldLease>,
    retained_bytes: u64,
}
impl AdmittedFields {
    pub fn dimensions(&self) -> [usize;2] { self.dimensions }
    pub fn tile_mm(&self) -> [f32;2] { self.tile_mm }
    pub fn wraps(&self) -> bool { self.wrap }
    pub fn profile(&self) -> &str { &self.profile }
    pub fn identity(&self) -> &SemanticIdentity { &self.identity }
    /// Exact root recipe ref checked during preparation, not provider authorization.
    pub fn resolved_recipe_ref(&self) -> &crate::ResourceRef { &self.resolved_recipe_ref }
    pub fn fields(&self) -> &[FieldLease] { &self.fields }
    /// Unique pixel Vec capacity bytes, excluding metadata/allocator overhead.
    pub fn retained_bytes(&self) -> u64 { self.retained_bytes }
}

/// Single-job POC admission. Caller supplies remaining job budget (including
/// existing pins externally); the existing planner's profile ceiling still applies.
/// No cache path yet: global accounting/reservation across jobs is Host work.
pub fn evaluate_admitted_fields(plan: &Plan, job_budget_bytes: u64,
    mut cancelled: impl FnMut() -> bool) -> Result<AdmittedFields> {
    if cancelled() { return Err(error("PT_CANCELLED", "/bake", "source evaluation cancelled")); }
    if plan.memory_upper_bound() > job_budget_bytes.min(crate::plan::memory_limit(&plan.profile)) {
        return Err(error("PT_BUDGET", "/bake", "native field job budget exceeded"));
    }
    let draft = generate(plan, &mut cancelled)?;
    admit_draft(plan, draft, job_budget_bytes, &mut cancelled)
}

/// Native incremental execution uses the same evaluator and sealed admission.
/// Reserve the entire cache capacity alongside the conservative planner bound.
/// No change to the full-generation identity or output validation.
pub fn evaluate_admitted_fields_cached(plan:&Plan,cache:&mut crate::FieldCache,job_budget_bytes:u64,
    mut cancelled:impl FnMut()->bool)->Result<AdmittedFields>{
    if cancelled(){return Err(error("PT_CANCELLED","/bake","source evaluation cancelled"));}
    let budget=job_budget_bytes.min(crate::plan::memory_limit(&plan.profile));
    if plan.memory_upper_bound().checked_add(cache.limit()).is_none_or(|n|n>budget){
        return Err(error("PT_BUDGET","/bake","incremental native field budget exceeded"));
    }
    let draft=crate::evaluate::generate_inner(plan,Some(cache),&mut cancelled)?;
    admit_draft(plan,draft,budget-cache.limit(),&mut cancelled)
}

/// Evaluate exactly the selected output closure of an already admitted plan.
/// Same evaluator, cache and budget. No new resource identity or source read.
/// Used by material compilation; Bake continues to use its explicit full demand.
pub fn evaluate_admitted_fields_for_outputs(plan:&Plan,ids:&[String],job_budget_bytes:u64,cancelled:impl FnMut()->bool)->Result<AdmittedFields>{
    let subset=plan.select_output_subset(ids)?;
    evaluate_admitted_fields(&subset,job_budget_bytes,cancelled)
}
pub fn evaluate_admitted_fields_cached_for_outputs(plan:&Plan,ids:&[String],cache:&mut crate::FieldCache,job_budget_bytes:u64,cancelled:impl FnMut()->bool)->Result<AdmittedFields>{
    let subset=plan.select_output_subset(ids)?;
    evaluate_admitted_fields_cached(&subset,cache,job_budget_bytes,cancelled)
}

fn admit_draft(plan: &Plan, draft: Draft, budget: u64, cancelled: &mut impl FnMut() -> bool) -> Result<AdmittedFields> {
    validate_draft(plan, &draft)?;
    let mut allocations = BTreeSet::new();
    let mut retained_bytes = 0u64;
    for out in &draft.outputs {
        if allocations.insert(Arc::as_ptr(&out.pixels)) {
            let bytes = (out.pixels.capacity() as u64).checked_mul(std::mem::size_of::<[f32;4]>() as u64)
                .ok_or_else(|| error("PT_BUDGET", "/outputs", "field byte size overflow"))?;
            retained_bytes = retained_bytes.checked_add(bytes)
                .ok_or_else(|| error("PT_BUDGET", "/outputs", "field byte total overflow"))?;
        }
    }
    if retained_bytes > budget.min(plan.memory_upper_bound()) { return Err(error("PT_BUDGET", "/outputs", "retained field budget exceeded")); }
    let mut fields = Vec::with_capacity(draft.outputs.len());
    for (output, selected) in draft.outputs.into_iter().zip(&plan.outputs) {
        let channels = visit_samples(&output, plan.width, ClippingPolicy::Reject, cancelled, |_| {})?;
        fields.push(FieldLease { output, height_range: selected.height_range, execution_key:selected.execution_key.clone(), channels });
    }
    if cancelled() { return Err(error("PT_CANCELLED", "/bake", "field admission cancelled")); }
    Ok(AdmittedFields { dimensions: plan.dimensions(), tile_mm: plan.tile, wrap: plan.wrap,
        profile: plan.profile.clone(), identity: plan.identity.clone(), resolved_recipe_ref: plan.resolved_recipe_ref.clone(), fields, retained_bytes })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn normal(p: [f32;4]) -> Output {
        Output { id:"normal".into(), semantic:"normalTS".into(), encoding:"normal8.rgb".into(), field_type:"F.normalTS".into(), pixels:Arc::new(vec![p]) }
    }
    #[test]
    fn normal_finiteness_and_signed_normalization() {
        let n = normal([-2.,0.,0.,0.]);
        let mut sample = vec![];
        let ranges = visit_samples(&n,1,ClippingPolicy::Reject,&mut ||false,|p|sample.extend_from_slice(p)).unwrap();
        assert_eq!(sample,vec![0.,0.5,0.5]);
        assert_eq!(ranges[0].min,0.);
        assert_eq!(n.pixels[0][0],-2.);
        assert_eq!(visit_samples(&normal([0.;4]),1,ClippingPolicy::Reject,&mut ||false,|_|{}).unwrap_err().code,"PT_RANGE");
        assert_eq!(visit_samples(&normal([f32::NAN,0.,1.,0.]),1,ClippingPolicy::Reject,&mut ||false,|_|{}).unwrap_err().code,"PT_NONFINITE");
        assert_eq!(visit_samples(&n,1,ClippingPolicy::Reject,&mut ||true,|_|panic!("cancelled sample visited")).unwrap_err().code,"PT_CANCELLED");
        assert_eq!(visit_samples(&n,0,ClippingPolicy::Reject,&mut ||false,|_|{}).unwrap_err().code,"PT_COMMIT");
    }
    #[test]
    fn pcs_material_output_subset_preserves_exact_execution_and_skips_unneeded_steps(){
        let recipe=crate::parse_recipe(include_str!("../tests/brick_recipe.json")).unwrap();
        let instance=crate::parse_instance(r#"{"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"res_brick_recipe_example","acceptedRevision":1},"overrides":{},"seed":42,"tileSizeMm":[600,300],"bake":{"width":32,"height":16,"profile":"rw.pt.cpu.ref/1","outputs":["baseColor","roughness"]}}"#).unwrap();
        let full=crate::prepare(&recipe,&instance,&instance.recipe_ref).unwrap();
        let ids=vec!["roughness".to_owned()];let subset=full.select_output_subset(&ids).unwrap();
        assert!(subset.step_count()<full.step_count());assert_eq!(subset.selected_output_execution_key("roughness"),full.selected_output_execution_key("roughness"));
        assert_eq!(subset.resolved_recipe_ref(),full.resolved_recipe_ref());assert_ne!(subset.semantic_identity().generation_sha256,full.semantic_identity().generation_sha256);
        assert_eq!(subset.memory_upper_bound(),full.memory_upper_bound());assert!(full.select_output_subset(&[]).is_err());assert!(full.select_output_subset(&["missing".into()]).is_err());assert!(full.select_output_subset(&["roughness".into(),"roughness".into()]).is_err());
        let a=evaluate_admitted_fields(&full,full.memory_upper_bound(),||false).unwrap();
        let b=evaluate_admitted_fields_for_outputs(&full,&ids,full.memory_upper_bound(),||false).unwrap();
        assert_eq!(b.fields().len(),1);assert_eq!(b.fields()[0].id(),"roughness");assert_eq!(b.fields()[0].pixels(),a.fields()[1].pixels());assert!(b.retained_bytes()<a.retained_bytes());
        let mut cache=crate::FieldCache::new(1<<20);let c=evaluate_admitted_fields_cached_for_outputs(&full,&ids,&mut cache,full.memory_upper_bound()+(1<<20),||false).unwrap();
        assert_eq!(c.fields()[0].pixels(),b.fields()[0].pixels());assert_eq!(cache.misses,subset.step_count() as u64);
        assert_eq!(evaluate_admitted_fields_for_outputs(&full,&ids,full.memory_upper_bound(),||true).unwrap_err().code,"PT_CANCELLED");
    }
    #[test]
    fn rejects_draft_shape_and_metadata_mismatches() {
        let recipe = crate::parse_recipe(include_str!("../tests/brick_recipe.json")).unwrap();
        let instance=crate::parse_instance(r#"{"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":"res_brick_recipe_example","acceptedRevision":1},"overrides":{},"seed":42,"tileSizeMm":[600,300],"bake":{"width":32,"height":16,"profile":"rw.pt.cpu.ref/1","outputs":["baseColor","roughness"]}}"#).unwrap();
        let plan=crate::prepare(&recipe,&instance,&instance.recipe_ref).unwrap();
        let mut draft=generate(&plan,||false).unwrap();
        draft.outputs.swap(0,1);
        assert_eq!(validate_draft(&plan,&draft).unwrap_err().code,"PT_COMMIT");
        draft.outputs.swap(0,1);
        draft.outputs[0].pixels=Arc::new(vec![]);
        assert_eq!(validate_draft(&plan,&draft).unwrap_err().code,"PT_COMMIT");
        let mut draft=generate(&plan,||false).unwrap();
        draft.width=0;
        assert_eq!(validate_draft(&plan,&draft).unwrap_err().code,"PT_COMMIT");
        let mut draft=generate(&plan,||false).unwrap();
        draft.outputs[0].field_type="F.normalTS".into();
        assert_eq!(validate_draft(&plan,&draft).unwrap_err().code,"PT_COMMIT");
    }
}

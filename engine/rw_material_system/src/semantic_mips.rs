//! TX.2A/B candidate: deterministic, base-referenced semantic area pyramid.
//! Independent of legacy prepare_inputs and GPU ABI. Input is already decoded.
use crate::contracts::prepared::{PreparedImage, PreparedMip, TextureInterpretation};
use sha2::{Digest, Sha256};
use rw_material_contracts::physical_field::PhysicalField;
use std::sync::Arc;

pub const POLICY_VERSION: &str = "rw.texture.mips.area.base/1";
const MAX_EXTENT: u32 = 16384;
const NORMAL_EPS: f64 = 1.0e-6;
pub type MipResult<T> = Result<T, &'static str>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MipPolicy {
    LinearColor,
    /// Explicit physical FP32 scalar or HDR RGB, never implicit UNORM.
    Physical(PhysicalField),
    StraightAlphaColor,
    /// Independent normalized scalar channels (channel selection remains in TX.1A).
    ScalarData,
    /// Independent normalized scalar channels; alpha is data, not coverage.
    PackedData,
    /// Canonical tangent-space XYZ in [0,1], +Y convention supplied by caller.
    NormalXyz,
    /// Same XYZ filtering, but rejects source normals outside +Z hemisphere.
    NormalXyPositiveZ,
    /// Straight-alpha color with explicit cutout coverage correction.
    CutoutColor { threshold: f32 },
    /// Separate conservative bounds artifact: R=min, G=max, B=0, A=1.
    HeightBounds { min_mm: f64, max_mm: f64 },
    /// Affine normalized height. Average in normalized space is metric-equivalent.
    HeightNormalized { min_mm: f64, max_mm: f64 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MipBudget {
    /// Base input + all retained new pixel and variance arrays; not caller-owned
    /// legacy lower mips, allocator overhead, decoder or subsequent typed packing.
    pub max_pixel_bytes: u64,
    /// Base validation + source overlaps + explicit policy-specific passes.
    pub max_sample_visits: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MipPlan {
    pub extents: Vec<[u32; 2]>,
    pub pixel_bytes: u64,
    pub sample_visits: u64,
}
#[derive(Clone, Debug)]
pub struct SemanticMipChain {
    pub image: PreparedImage,
    /// 1 - length(mean unit normal), one f32 per texel at each level, including
    /// zeros for mip0. Not a baked roughness correction or a GPU artifact.
    pub normal_variance: Option<Vec<Vec<f32>>>,
    pub plan: MipPlan,
    /// Exact sample counts at the declared threshold, before GPU quantization.
    pub cutout_coverage: Option<Vec<CoverageLevel>>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverageLevel {
    pub texels: u64,
    pub covered_before: u64,
    pub covered_after: u64,
    pub gain: f32,
}
const COVERAGE_GAINS: [f32;9] = [1.0,0.75,1.5,0.5,2.0,0.375,3.0,0.25,4.0];
fn is_normal(policy: MipPolicy) -> bool { matches!(policy,MipPolicy::NormalXyz|MipPolicy::NormalXyPositiveZ) }
fn mul(a: u64, b: u64) -> MipResult<u64> { a.checked_mul(b).ok_or("RW_TX_MIP_SIZE_OVERFLOW") }
fn add(a: u64, b: u64) -> MipResult<u64> { a.checked_add(b).ok_or("RW_TX_MIP_SIZE_OVERFLOW") }
fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 { let r = a % b; a = b; b = r; }
    a
}
fn overlaps(n: u64, m: u64) -> u64 { n + m - gcd(n, m) }
fn validate_policy(policy: MipPolicy) -> MipResult<()> {
    if let MipPolicy::HeightNormalized { min_mm, max_mm } | MipPolicy::HeightBounds { min_mm, max_mm } = policy {
        if !min_mm.is_finite() || !max_mm.is_finite() || max_mm <= min_mm || !(max_mm-min_mm).is_finite() {
            return Err("RW_TX_MIP_HEIGHT_RANGE_INVALID");
        }
    }
    if let MipPolicy::CutoutColor { threshold } = policy {
        if !threshold.is_finite() || threshold <= 0.0 || threshold > 1.0 { return Err("RW_TX_MIP_CUTOUT_THRESHOLD_INVALID"); }
    }
    Ok(())
}
/// Computes exact overlap visits before allocating pixel arrays. The area filter
/// partitions the full base extent; no sample crosses its boundary, so repeat
/// and clamp produce the same result for this particular phase/support.
pub fn plan_semantic_mips(width: u32, height: u32, policy: MipPolicy, budget: MipBudget) -> MipResult<MipPlan> {
    validate_policy(policy)?;
    if width == 0 || height == 0 || width > MAX_EXTENT || height > MAX_EXTENT { return Err("RW_TX_MIP_EXTENT_INVALID"); }
    let normal = is_normal(policy);
    let base_count = mul(u64::from(width), u64::from(height))?;
    // Most policies share mip0. Normal and bounds canonicalize into
    // new arrays; input remains live during compilation.
    let bounds = matches!(policy,MipPolicy::HeightBounds{..});
    let cutout = matches!(policy,MipPolicy::CutoutColor{..});
    let mut bytes = mul(base_count, if normal { 36 } else if bounds {32} else {16})?;
    let mut visits = base_count;
    let mut extents = vec![[width,height]];
    let (mut w, mut h) = (width,height);
    while w != 1 || h != 1 {
        w = (w/2).max(1); h = (h/2).max(1);
        extents.push([w,h]);
        bytes = add(bytes, mul(mul(u64::from(w),u64::from(h))?, if normal {20} else {16})?)?;
        visits = add(visits, mul(overlaps(u64::from(width),u64::from(w)), overlaps(u64::from(height),u64::from(h)))?)?;
        if cutout { visits = add(visits,mul(mul(u64::from(w),u64::from(h))?,10)?)?; }
    }
    if bytes > budget.max_pixel_bytes || visits > budget.max_sample_visits || usize::try_from(bytes).is_err() {
        return Err("RW_TX_MIP_BUDGET_EXCEEDED");
    }
    Ok(MipPlan {extents,pixel_bytes:bytes,sample_visits:visits})
}
fn reserved<T>(count: usize) -> MipResult<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(count).map_err(|_|"RW_TX_MIP_ALLOCATION_FAILED")?;
    Ok(v)
}
fn signed(p: [f32;4]) -> [f64;3] { [0,1,2].map(|i| f64::from(p[i])*2.0-1.0) }
fn length(v: [f64;3]) -> f64 { v.iter().map(|x|x*x).sum::<f64>().sqrt() }
fn encoded(n: [f64;3], alpha: f32) -> [f32;4] {
    let rgb = n.map(|v| ((v*0.5+0.5).clamp(0.0,1.0)) as f32);
    [rgb[0],rgb[1],rgb[2],alpha]
}
fn unit(p: [f32;4]) -> MipResult<[f64;3]> {
    let n = signed(p); let len = length(n);
    if len <= NORMAL_EPS { return Err("RW_TX_MIP_ZERO_SOURCE_NORMAL"); }
    Ok(n.map(|v|v/len))
}
fn check_cancel(cancel: &mut impl FnMut() -> bool) -> MipResult<()> {
    if cancel() { Err("RW_TX_MIP_CANCELLED") } else { Ok(()) }
}
/// Same derivative identity as the compiler, computable before pixel decode.
pub fn semantic_mip_identity(source_identity: &str, policy: MipPolicy, width: u32, height: u32) -> MipResult<String> {
    validate_policy(policy)?;
    if width == 0 || height == 0 || width > MAX_EXTENT || height > MAX_EXTENT { return Err("RW_TX_MIP_EXTENT_INVALID"); }
    if source_identity.len()!=64 || !source_identity.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
        return Err("RW_TX_MIP_SOURCE_IDENTITY_INVALID");
    }
    let mut h = Sha256::new();
    h.update(POLICY_VERSION.as_bytes()); h.update([0]); h.update(source_identity.as_bytes());
    h.update(width.to_le_bytes()); h.update(height.to_le_bytes());
    h.update([match policy { MipPolicy::LinearColor=>1, MipPolicy::StraightAlphaColor=>2, MipPolicy::ScalarData=>3, MipPolicy::PackedData=>4, MipPolicy::NormalXyz=>5, MipPolicy::HeightNormalized{..}=>6, MipPolicy::NormalXyPositiveZ=>7, MipPolicy::CutoutColor{..}=>8, MipPolicy::HeightBounds{..}=>9, MipPolicy::Physical(_)=>10 }]);
    if let MipPolicy::HeightNormalized{min_mm,max_mm} | MipPolicy::HeightBounds{min_mm,max_mm}=policy {
        for v in [min_mm,max_mm] { h.update((if v==0.0 {0.0} else {v}).to_le_bytes()); }
    }
    if let MipPolicy::CutoutColor{threshold}=policy { h.update(threshold.to_le_bytes()); }
    if let MipPolicy::Physical(field)=policy {h.update([field as u8]);}
    Ok(format!("{:x}",h.finalize()))
}
/// Builds a fresh pyramid from the verified prepared base only. Existing lower
/// levels are deliberately ignored. Caller supplies trusted source identity;
/// this is a derivative identity, not a verification of source pixel bytes.
/// No result is returned on failure or cancellation. All channels must be finite
/// normalized [0,1] except explicit physical FP32 policies.
pub fn compile_semantic_mips(source: &PreparedImage, policy: MipPolicy, budget: MipBudget, mut cancel: impl FnMut() -> bool) -> MipResult<SemanticMipChain> {
    check_cancel(&mut cancel)?;
    let physical = if let MipPolicy::Physical(field)=policy {Some(field)} else {None};
    let color = matches!(policy,MipPolicy::LinearColor|MipPolicy::StraightAlphaColor|MipPolicy::CutoutColor{..}) || physical.is_some_and(|p|p.is_rgb());
    let alpha = matches!(policy,MipPolicy::StraightAlphaColor|MipPolicy::CutoutColor{..});
    let bounds = matches!(policy,MipPolicy::HeightBounds{..});
    let threshold = if let MipPolicy::CutoutColor{threshold}=policy {Some(threshold)} else {None};
    let mut base_covered=0u64;
    let normal = is_normal(policy);
    let expected = if color {TextureInterpretation::LinearColor} else {TextureInterpretation::Data};
    if source.interpretation != expected { return Err("RW_TX_MIP_INTERPRETATION_INVALID"); }
    let base = source.levels.first().ok_or("RW_TX_MIP_BASE_MISSING")?;
    let plan = plan_semantic_mips(base.width,base.height,policy,budget)?;
    let id = semantic_mip_identity(&source.identity,policy,base.width,base.height)?;
    let count = (base.width as usize).checked_mul(base.height as usize).ok_or("RW_TX_MIP_SIZE_OVERFLOW")?;
    if base.pixels.len()!=count { return Err("RW_TX_MIP_BASE_LAYOUT_INVALID"); }
    let mut canonical = if normal || bounds {Some(reserved::<[f32;4]>(count)?)} else {None};
    for (i,&p) in base.pixels.iter().enumerate() {
        if i%4096==0 { check_cancel(&mut cancel)?; }
        if !physical.map_or_else(||p.iter().all(|v|v.is_finite()&&(0.0..=1.0).contains(v)),|field|field.valid_pixel(p)) { return Err("RW_TX_MIP_TEXEL_RANGE_INVALID"); }
        if let Some(t)=threshold { if p[3]>=t {base_covered+=1;} }
        if let Some(ref mut out) = canonical {
            if bounds { out.push([p[0],p[0],0.0,1.0]); }
            else {
                if policy==MipPolicy::NormalXyPositiveZ && p[2]<0.5 {return Err("RW_TX_MIP_NORMAL_NEGATIVE_Z");}
                out.push(encoded(unit(p)?,p[3]));
            }
        }
    }
    let base_pixels = canonical.map(Arc::new).unwrap_or_else(||Arc::clone(&base.pixels));
    let mut levels = vec![PreparedMip{width:base.width,height:base.height,pixels:Arc::clone(&base_pixels)}];
    let mut variance = if normal { let mut v=reserved::<f32>(count)?; v.resize(count,0.0); Some(vec![v]) } else {None};
    let mut coverage=threshold.map(|_|vec![CoverageLevel{texels:count as u64,covered_before:base_covered,covered_after:base_covered,gain:1.0}]);
    let sw=u64::from(base.width); let sh=u64::from(base.height);
    let weight_total=(sw*sh) as f64;
    let mut visit=0u64;
    for &[width,height] in plan.extents.iter().skip(1) {
        check_cancel(&mut cancel)?;
        let dw=u64::from(width); let dh=u64::from(height);
        let n=(dw*dh) as usize;
        let mut pixels=reserved::<[f32;4]>(n)?;
        let mut var=if normal {Some(reserved::<f32>(n)?)} else {None};
        for y in 0..dh { for x in 0..dw {
            let x0=x*sw; let x1=(x+1)*sw; let y0=y*sh; let y1=(y+1)*sh;
            let mut acc=[0.0f64;4];
            let mut lo=1.0f32; let mut hi=0.0f32;
            for sy in y0/dh..(y1+dh-1)/dh { for sx in x0/dw..(x1+dw-1)/dw {
                if visit%4096==0 { check_cancel(&mut cancel)?; } visit+=1;
                let wx=x1.min((sx+1)*dw)-x0.max(sx*dw);
                let wy=y1.min((sy+1)*dh)-y0.max(sy*dh);
                let weight=(wx*wy) as f64;
                let p=base_pixels[(sy*sw+sx) as usize];
                if bounds {lo=lo.min(p[0]);hi=hi.max(p[1]);}
                else if normal {
                    // Canonical mip0 was normalized before filtering. Work in signed XYZ,
                    // never average previously normalized lower levels.
                    let v=signed(p);
                    for c in 0..3 { acc[c]+=v[c]*weight; }
                } else {
                    let factor=if alpha {f64::from(p[3])} else {1.0};
                    for c in 0..3 {acc[c]+=f64::from(p[c])*factor*weight;}
                }
                acc[3]+=f64::from(p[3])*weight;
            }}
            let a=(acc[3]/weight_total).clamp(0.0,1.0) as f32;
            let p=if bounds { [lo,hi,0.0,1.0] } else if normal {
                let mean=[0,1,2].map(|c|acc[c]/weight_total);
                let len=length(mean);
                let direction=if len<=NORMAL_EPS {[0.0,0.0,1.0]} else {mean.map(|v|v/len)};
                if let Some(ref mut v)=var {v.push((1.0-len.clamp(0.0,1.0)) as f32);}
                encoded(direction,a)
            } else if let Some(field)=physical {
                let mut p=[0.0,0.0,0.0,1.0];
                for c in 0..(if field.is_rgb(){3}else{1}) {p[c]=field.narrow(acc[c]/weight_total).ok_or("RW_TX_MIP_PHYSICAL_RANGE")?;}
                p
            } else {
                let denominator=if alpha {acc[3]} else {weight_total};
                let rgb=if denominator>0.0 {[0,1,2].map(|c|(acc[c]/denominator).clamp(0.0,1.0) as f32)} else {[0.0;3]};
                [rgb[0],rgb[1],rgb[2],a]
            };
            pixels.push(p);
        }}
        if let (Some(t),Some(reports))=(threshold,&mut coverage) {
            let mut covered=[0u64;9];
            // Nine explicit candidate gains, not an unbounded iterative solver.
            for p in &pixels {
                for (j,&gain) in COVERAGE_GAINS.iter().enumerate() {
                    if visit%4096==0 {check_cancel(&mut cancel)?;} visit+=1;
                    if (p[3]*gain).min(1.0)>=t {covered[j]+=1;}
                }
            }
            // Compare exact rational coverage errors; prefer earlier gain on ties.
            let error=|j:usize| (covered[j]*count as u64).abs_diff(base_covered*n as u64);
            let best=(0..COVERAGE_GAINS.len()).min_by_key(|&j|(error(j),j)).unwrap();
            let gain=COVERAGE_GAINS[best];
            for p in &mut pixels {
                if visit%4096==0 {check_cancel(&mut cancel)?;} visit+=1;
                p[3]=(p[3]*gain).min(1.0);
            }
            reports.push(CoverageLevel{texels:n as u64,covered_before:covered[0],covered_after:covered[best],gain});
        }
        levels.push(PreparedMip{width,height,pixels:Arc::new(pixels)});
        if let (Some(all),Some(v))=(&mut variance,var) { all.push(v); }
    }
    check_cancel(&mut cancel)?;
    debug_assert_eq!(visit+count as u64,plan.sample_visits);
    Ok(SemanticMipChain{image:PreparedImage{identity:id,interpretation:expected,levels},normal_variance:variance,plan,cutout_coverage:coverage})
}

/// Explicit experimental, perceptual roughness profile. The caller must have
/// established matching physical repeat, UV transform, address mode, and normal
/// strength/convention. This token is not proof of compatibility by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointRoughnessRequest {
    pub channel: u8,
    pub variance_weight: f32,
    pub compatible_mapping: bool,
}
pub const JOINT_ROUGHNESS_VERSION: &str = "rw.texture.mips.roughness.variance-candidate/1";
/// Opt-in only. Builds both chains from verified bases. Corrects lower mips in
/// the selected perceptual roughness channel; never changes mip0 or authoring.
/// Budget conservatively sums both retained-array plans and correction visits.
pub fn compile_joint_roughness_mips(roughness: &PreparedImage, normal: &PreparedImage, req: JointRoughnessRequest, budget: MipBudget, mut cancel: impl FnMut()->bool) -> MipResult<SemanticMipChain> {
    check_cancel(&mut cancel)?;
    if !req.compatible_mapping || req.channel>3 || !req.variance_weight.is_finite() || !(0.0..=1.0).contains(&req.variance_weight) {return Err("RW_TX_MIP_JOINT_REQUEST_INVALID");}
    let r=roughness.levels.first().ok_or("RW_TX_MIP_BASE_MISSING")?;
    let n=normal.levels.first().ok_or("RW_TX_MIP_BASE_MISSING")?;
    if (r.width,r.height)!=(n.width,n.height) {return Err("RW_TX_MIP_JOINT_EXTENT_MISMATCH");}
    let mut plan=plan_semantic_mips(r.width,r.height,MipPolicy::ScalarData,budget)?;
    let np=plan_semantic_mips(n.width,n.height,MipPolicy::NormalXyz,budget)?;
    plan.pixel_bytes=add(plan.pixel_bytes,np.pixel_bytes)?;
    plan.sample_visits=add(plan.sample_visits,np.sample_visits)?;
    for &[w,h] in plan.extents.iter().skip(1) {plan.sample_visits=add(plan.sample_visits,mul(u64::from(w),u64::from(h))?)?;}
    if plan.pixel_bytes>budget.max_pixel_bytes || plan.sample_visits>budget.max_sample_visits || usize::try_from(plan.pixel_bytes).is_err() {return Err("RW_TX_MIP_BUDGET_EXCEEDED");}
    let mut result=compile_semantic_mips(roughness,MipPolicy::ScalarData,budget,&mut cancel)?;
    let normals=compile_semantic_mips(normal,MipPolicy::NormalXyz,budget,&mut cancel)?;
    let variance=normals.normal_variance.as_ref().ok_or("RW_TX_MIP_JOINT_VARIANCE_MISSING")?;
    let mut h=Sha256::new(); h.update(JOINT_ROUGHNESS_VERSION.as_bytes()); h.update([0]);
    h.update(result.image.identity.as_bytes()); h.update(normals.image.identity.as_bytes()); h.update([req.channel]);
    h.update((if req.variance_weight==0.0 {0.0} else {req.variance_weight}).to_le_bytes());
    result.image.identity=format!("{:x}",h.finalize());
    let c=usize::from(req.channel);
    for (l,v) in result.image.levels.iter_mut().zip(variance).skip(1) {
        let pixels=Arc::get_mut(&mut l.pixels).ok_or("RW_TX_MIP_JOINT_SHARED_OUTPUT")?;
        for (i,(p,&v)) in pixels.iter_mut().zip(v).enumerate() {
            if i%4096==0 {check_cancel(&mut cancel)?;}
            // Candidate only: a^2 = r^4 for perceptual roughness r, a=r^2.
            // No claim of equivalence to Toksvig or physically exact GGX filtering.
            if v>0.0 && req.variance_weight>0.0 {
                p[c]=(f64::from(p[c]).powi(4)+f64::from(req.variance_weight)*f64::from(v)).min(1.0).sqrt().sqrt() as f32;
            }
        }
    }
    check_cancel(&mut cancel)?;
    result.plan=plan;
    Ok(result)
}

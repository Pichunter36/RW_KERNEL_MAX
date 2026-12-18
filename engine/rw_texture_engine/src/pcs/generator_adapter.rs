//! Internal I-B bridge. Native registry supplies exact port semantics; the
//! ordinary planner remains the final authority for coupled/spatial constraints.
//! No reader/writer, publication, IPC, or cache switch in this checkpoint.
use super::*;
use crate::{authoring, contract::{Input, Recipe, Instance, ResourceRef}, registry::{self, Op}};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit { Native, Radians }
#[derive(Clone, Debug)]
pub(super) struct PortDescriptor { pub(super) canonical: Descriptor, native: Descriptor, unit: Unit, ty: &'static str }

// Explicit reviewed candidate subset; never infer quantity from a port label,
// a missing unit, or numeric range. Unsupported records stay pending review.
pub(super) const PORTS: &[(&str,&str,Storage,QuantityKind,Option<&str>)] = &[
    ("shape2.circle@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.circle@1","radiusMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.rectangle@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.rectangle@1","sizeMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.polygon@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.polygon@1","radiusMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.polygon@1","sides",Storage::Integer,QuantityKind::Count,None),
    ("shape2.polygon@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("coord.transform@1","rotationRad",Storage::Float,QuantityKind::Angle,Some("rad")),
    ("coord.transform@1","scale",Storage::Vec2,QuantityKind::Scalar,None),
    ("coord.transform@1","offset",Storage::Vec2,QuantityKind::Cycles,Some("cycles")),
    ("coord.transform@1","pivot",Storage::Vec2,QuantityKind::Cycles,Some("cycles")),
    ("field.constant.vec2@1","value",Storage::Vec2,QuantityKind::Scalar,None),
    ("field.constant.vec3@1","value",Storage::Vec3,QuantityKind::Scalar,None),
    ("instance.select@1","instanceId",Storage::Integer,QuantityKind::InstanceId,None),
    ("instance.suppress@1","instanceId",Storage::Integer,QuantityKind::InstanceId,None),
    ("pattern.stripe@2","count",Storage::Integer,QuantityKind::Count,None),
    ("pattern.stripe@2","duty",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("pattern.checker@2","cells",Storage::IVec2,QuantityKind::Count,None),
    ("noise.value@1","cells",Storage::IVec2,QuantityKind::Count,None),
    ("noise.value@1","seedOffset",Storage::Integer,QuantityKind::Seed,None),
    ("field.constant.float@1","value",Storage::Float,QuantityKind::Scalar,None),
    ("field.constant.color3@1","value",Storage::Color3,QuantityKind::LinearColor,Some("linear RGB")),
    ("field.constant.color4@1","value",Storage::Color4,QuantityKind::LinearColor,Some("linear RGBA")),
    ("filter.blur@1","sigmaPx",Storage::Float,QuantityKind::Pixel,Some("px")),
    ("filter.dilate@1","radiusPx",Storage::Integer,QuantityKind::Pixel,Some("px")),
    ("shape2.roundedRect@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.roundedRect@1","sizeMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.roundedRect@1","cornerRadiusMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.ellipse@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.ellipse@1","sizeMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.ellipse@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.slot@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.slot@1","lengthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.slot@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.slot@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.ring@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.ring@1","outerRadiusMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.ring@1","innerRadiusMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.arc@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.arc@1","radiusMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.arc@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.arc@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.arc@1","sweepDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.sector@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.sector@1","radiusMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.sector@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.sector@1","sweepDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.line@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.line@1","lengthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.line@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.line@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.chamferedRect@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.chamferedRect@1","sizeMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.chamferedRect@1","chamferMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.offset@1","offsetMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("pattern.grid@2","cells",Storage::IVec2,QuantityKind::Count,None),
    ("pattern.grid@2","lineFraction",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("pattern.brick@2","columns",Storage::Integer,QuantityKind::Count,None),
    ("pattern.brick@2","rows",Storage::Integer,QuantityKind::Count,None),
    ("pattern.brick@2","mortar",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("pattern.brick@2","stagger",Storage::Boolean,QuantityKind::Boolean,None),
    ("pattern.dot@2","cells",Storage::IVec2,QuantityKind::Count,None),
    ("pattern.dot@2","radius",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("math.scaleBias@1","scale",Storage::Float,QuantityKind::Scalar,None),
    ("math.scaleBias@1","bias",Storage::Float,QuantityKind::Scalar,None),
    ("math.clamp@1","low",Storage::Float,QuantityKind::Scalar,None),
    ("math.clamp@1","high",Storage::Float,QuantityKind::Scalar,None),
    ("math.remap@1","inMin",Storage::Float,QuantityKind::Scalar,None),
    ("math.remap@1","inMax",Storage::Float,QuantityKind::Scalar,None),
    ("math.remap@1","outMin",Storage::Float,QuantityKind::Scalar,None),
    ("math.remap@1","outMax",Storage::Float,QuantityKind::Scalar,None),
    ("math.remap@1","clamp",Storage::Boolean,QuantityKind::Boolean,None),
    ("math.smoothstep@1","low",Storage::Float,QuantityKind::Scalar,None),
    ("math.smoothstep@1","high",Storage::Float,QuantityKind::Scalar,None),
    ("math.threshold@1","threshold",Storage::Float,QuantityKind::Scalar,None),
    ("filter.erode@1","radiusPx",Storage::Integer,QuantityKind::Pixel,Some("px")),
    ("shape2.translate@1","translationMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.rotate@1","pivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.rotate@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.scale@1","pivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.scale@1","scaleFactor",Storage::Float,QuantityKind::Scalar,None),
    ("shape2.mirror@1","pivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("shape2.mirror@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("shape2.outline@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.smoothUnion@1","blendMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.smoothIntersection@1","blendMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.smoothDifference@1","blendMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.chamferUnion@1","blendMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.chamferIntersection@1","blendMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("shape2.chamferDifference@1","blendMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("sdf.mask@1","featherMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("sdf.offset@1","offsetMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("sdf.outline@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("array.linear@1","arrayCount",Storage::Integer,QuantityKind::Count,None),
    ("array.linear@1","pitchOrExtentMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("array.linear@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.rectangular@1","arrayCounts",Storage::IVec2,QuantityKind::Count,None),
    ("array.rectangular@1","pitchOrExtentXYMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.rectangular@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.radial@1","arrayCount",Storage::Integer,QuantityKind::Count,None),
    ("array.radial@1","pcdMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("array.radial@1","sourcePivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.radial@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.radial@1","startAngleDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.radial@1","sweepDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.staggered@1","arrayCounts",Storage::IVec2,QuantityKind::Count,None),
    ("array.staggered@1","pitchXYMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.staggered@1","rowShift",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("array.staggered@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.concentric@1","arrayCount",Storage::Integer,QuantityKind::Count,None),
    ("array.concentric@1","pcdMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("array.concentric@1","sourcePivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.concentric@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.concentric@1","startAngleDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.concentric@1","sweepDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.concentric@1","ringCount",Storage::Integer,QuantityKind::Count,None),
    ("array.concentric@1","ringPitchMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("array.mirror@1","pivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.mirror@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.border@1","arrayCounts",Storage::IVec2,QuantityKind::Count,None),
    ("array.border@1","spanMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.border@1","sourcePivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.border@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.border@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.corner@1","spanMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.corner@1","sourcePivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.corner@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.corner@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.scatter@1","arrayCount",Storage::Integer,QuantityKind::Count,None),
    ("array.scatter@1","spanMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.scatter@1","sourcePivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.scatter@1","centerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.scatter@1","rotationDeg",Storage::Float,QuantityKind::Angle,Some("deg")),
    ("array.scatter@1","scatterSeed",Storage::Integer,QuantityKind::Seed,None),
    ("array.path@1","arrayCount",Storage::Integer,QuantityKind::Count,None),
    ("array.path@1","pathStartMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.path@1","pathCornerMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.path@1","pathEndMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.path@1","sourcePivotMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("array.instanceData@2","seedOffset",Storage::Integer,QuantityKind::Seed,None),
    // DEV_25: explicit numeric review of noise, filtering, masks and physical relief.
    ("noise.fbm@1","cells",Storage::IVec2,QuantityKind::Count,None),
    ("noise.fbm@1","seedOffset",Storage::Integer,QuantityKind::Seed,None),
    ("noise.worley@1","cells",Storage::IVec2,QuantityKind::Count,None),
    ("noise.worley@1","seedOffset",Storage::Integer,QuantityKind::Seed,None),
    ("noise.gradient@1","cells",Storage::IVec2,QuantityKind::Count,None),
    ("noise.gradient@1","seedOffset",Storage::Integer,QuantityKind::Seed,None),
    ("noise.fbm@1","octaves",Storage::Integer,QuantityKind::Count,None),
    ("noise.fbm@1","lacunarity",Storage::Integer,QuantityKind::Scalar,None),
    ("noise.fbm@1","gain",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("noise.worley@1","jitter",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("vector.scale2@1","scale",Storage::Float,QuantityKind::Scalar,None),
    ("color.scaleBias@1","scale",Storage::Float,QuantityKind::Scalar,None),
    ("color.scaleBias@1","bias",Storage::Float,QuantityKind::Scalar,None),
    ("color.saturation@1","amount",Storage::Float,QuantityKind::Scalar,None),
    ("color.gamma@1","gamma",Storage::Float,QuantityKind::Scalar,None),
    ("warp.displace@1","strength",Storage::Float,QuantityKind::Scalar,None),
    ("filter.blurColor@1","sigmaPx",Storage::Float,QuantityKind::Pixel,Some("px")),
    ("filter.levels@1","black",Storage::Float,QuantityKind::Scalar,None),
    ("filter.levels@1","white",Storage::Float,QuantityKind::Scalar,None),
    ("filter.levels@1","gamma",Storage::Float,QuantityKind::Scalar,None),
    ("filter.levels@1","outLow",Storage::Float,QuantityKind::Scalar,None),
    ("filter.levels@1","outHigh",Storage::Float,QuantityKind::Scalar,None),
    ("normal.fromHeight@1","amplitudeMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("normal.strength@1","strength",Storage::Float,QuantityKind::Scalar,None),
    ("filter.curves@1","y0",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("filter.curves@1","y1",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("filter.curves@1","y2",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("filter.curves@1","y3",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("filter.curves@1","y4",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("color.curves@1","y0",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("color.curves@1","y1",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("color.curves@1","y2",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("color.curves@1","y3",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("color.curves@1","y4",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("math.blend@1","opacity",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("color.blend@1","opacity",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.blend@1","opacity",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("height.blend@1","opacity",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.colorize@1","background",Storage::Color3,QuantityKind::LinearColor,Some("linear RGB")),
    ("mask.colorize@1","foreground",Storage::Color3,QuantityKind::LinearColor,Some("linear RGB")),
    ("mask.constant@1","value",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.threshold@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.distance@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.dilate@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.erode@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.outline@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.feather@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.innerEdge@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.outerEdge@1","threshold",Storage::Float,QuantityKind::Coverage,Some("ratio")),
    ("mask.dilate@1","distanceMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("mask.erode@1","distanceMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("mask.outline@1","distanceMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("mask.feather@1","distanceMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("mask.innerEdge@1","distanceMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("mask.outerEdge@1","distanceMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("mask.range@1","low",Storage::Float,QuantityKind::Scalar,None),
    ("mask.range@1","high",Storage::Float,QuantityKind::Scalar,None),
    ("profile.raised@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.raised@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("profile.recess@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.recess@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("profile.vGroove@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.vGroove@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("profile.uGroove@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.uGroove@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("profile.rim@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.rim@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("profile.countersink@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.countersink@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("profile.stepped@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.stepped@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("profile.raised@1","bevelWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.recess@1","bevelWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.countersink@1","bevelWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.stepped@1","bevelWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.vGroove@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.uGroove@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.rim@1","widthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.uGroove@1","coreFraction",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("profile.rim@1","coreFraction",Storage::Float,QuantityKind::Scalar,Some("ratio")),
    ("profile.countersink@1","stepHeightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.countersink@1","shelfWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.countersink@1","innerWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.stepped@1","stepHeightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.stepped@1","shelfWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.stepped@1","innerWidthMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("profile.custom@1","knot0",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("profile.custom@1","knot1",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("profile.custom@1","knot2",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("profile.custom@1","knot3",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("profile.custom@1","knot4",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("profile.custom@1","allowApproximate",Storage::Boolean,QuantityKind::Boolean,None),
    ("height.fromScalar@1","amplitudeMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("height.fromScalar@1","baseMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("height.encode@1","minHeightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("height.encode@1","maxHeightMm",Storage::Float,QuantityKind::Length,Some("mm")),
    ("surface.microstructure@1","periodMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("surface.microstructure@1","seedOffset",Storage::Integer,QuantityKind::Seed,None),
    ("surface.periodicDistance@1","periodMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("surface.periodicDistance@1","featureSizeMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("surface.periodicRelief@1","periodMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("surface.periodicRelief@1","featureSizeMm",Storage::Vec2,QuantityKind::Length,Some("mm")),
    ("surface.periodicRelief@1","heightMm",Storage::Float,QuantityKind::Length,Some("mm")),
];
pub(super) fn storage_type(s:Storage)->&'static str { match s {
    Storage::Float=>"U.float", Storage::Integer=>"U.int",Storage::Boolean=>"U.bool",
    Storage::Vec2=>"U.vec2",Storage::Vec3=>"U.vec3",Storage::IVec2=>"U.ivec2",Storage::Color3=>"U.color3",Storage::Color4=>"U.color4",
}}
fn metadata_bound(m:&Value,d:&Descriptor,key:&str,path:&str)->Result<Option<Value>> {
    if d.components().len()==1 {return Ok(m.get(key).cloned());}
    let global_key=if key=="min"{"componentMin"}else{"componentMax"};
    if m.get(key).is_some() || (m.get(global_key).is_some()&&m.get("componentBounds").is_some()){
        return Err(error("PCS_METADATA_PENDING",path,"ambiguous vector bounds"));
    }
    if let Some(v)=m.get(global_key){return Ok(Some(Value::Array(vec![v.clone();d.components().len()])));}
    if let Some(v)=m.get("componentBounds"){
        let a=v.as_array().filter(|a|a.len()==d.components().len()).ok_or_else(||error("PCS_METADATA_PENDING",path,"invalid component bounds"))?;
        if a.iter().any(|v|!v.is_object()){return Err(error("PCS_METADATA_PENDING",path,"invalid component bound record"));}
        let parts=a.iter().map(|v|v.get(key).cloned().unwrap_or(Value::Null)).collect::<Vec<_>>();
        if parts.iter().any(|v|!v.is_null()){return Ok(Some(Value::Array(parts)));}
    }
    Ok(None)
}
pub(super) fn descriptor(op:&str,port:&str)->Result<PortDescriptor>{
    let path=format!("/{op}/{port}");
    let row=PORTS.iter().find(|r|r.0==op&&r.1==port).ok_or_else(||error("PCS_METADATA_PENDING",&path,"port not in initial PCS review subset"))?;
    let ty=storage_type(row.2);
    if Op::from_id(op).is_none()||authoring::retired_authoring_operator(op)||!registry::signature(op).is_some_and(|s|s.inputs.iter().any(|p|p.id==port&&p.ty.as_str()==ty)){
        return Err(error("PCS_METADATA_PENDING",&path,"native signature mismatch"));
    }
    let m=authoring::parameter_metadata(op,port).ok_or_else(||error("PCS_METADATA_PENDING",&path,"native metadata missing"))?;
    if m.get("inputRole").and_then(Value::as_str)!=Some("uniform")||m.get("unit").and_then(Value::as_str)!=row.4||m.get("metadataVersion").and_then(Value::as_u64)!=Some(1)||m.get("defaultFrom").is_some(){
        return Err(error("PCS_METADATA_PENDING",&path,"metadata policy mismatch"));
    }
    let mut native=Descriptor{storage:row.2,quantity:row.3,default:m.get("default").cloned(),min:None,max:None};
    native.min=metadata_bound(&m,&native,"min",&path)?;native.max=metadata_bound(&m,&native,"max",&path)?;
    native.check(&path)?;
    if let Some(v)=&native.default{native.check_value(v,&path)?;}
    let unit=if row.4==Some("rad"){Unit::Radians}else{Unit::Native};
    let mut canonical=native.clone();
    if unit==Unit::Radians {
        for v in [&mut canonical.default,&mut canonical.min,&mut canonical.max].into_iter().flatten(){
            *v=json!(v.as_f64().ok_or_else(||error("PCS_METADATA_PENDING",&path,"scalar radian metadata required"))?.to_degrees());
        }
    }
    canonical.check(&path)?;
    if let Some(v)=&canonical.default{canonical.check_value(v,&path)?;}
    Ok(PortDescriptor{canonical,native,unit,ty})
}
impl PortDescriptor {
    pub(super) fn uses_radians(&self)->bool{self.unit==Unit::Radians}
    pub(super) fn from_native_literal(&self,value:&Value,path:&str)->Result<Value>{
        self.native.check_value(value,path)?;
        let canonical=if self.uses_radians(){json!(value.as_f64().ok_or_else(||error("PCS_TYPE_MISMATCH",path,"radian literal required"))?.to_degrees())}else{value.clone()};
        self.kernel_value(&canonical,path)?;
        Ok(canonical)
    }
    pub(super) fn kernel_value(&self,value:&Value,path:&str)->Result<Value>{
        let parts=self.canonical.check_value(value,path)?;
        let parts=parts.into_iter().map(|v| {
            if matches!(self.canonical.storage,Storage::Integer|Storage::IVec2|Storage::Boolean){return Ok(v);}
            let mut n=v.as_f64().ok_or_else(||error("PCS_TYPE_MISMATCH",path,"numeric value required"))?;
            if self.unit==Unit::Radians{n=n.to_radians();}
            let rounded=n as f32;
            if !rounded.is_finite(){return Err(error("PCS_CONSTRAINT",path,"native f32 overflow"));}
            Ok(json!(if rounded==0. {0.}else{f64::from(rounded)}))
        }).collect::<Result<Vec<_>>>()?;
        let result=if parts.len()==1{parts[0].clone()}else{Value::Array(parts)};
        self.native.check_value(&result,path)?;
        if !crate::contract::uniform(self.ty,&result){return Err(error("PCS_TYPE_MISMATCH",path,"native port type mismatch"));}
        Ok(result)
    }
}
pub(super) fn spatial_edges(recipe:&Recipe)->usize{recipe.nodes.iter().flat_map(|n|n.inputs.values()).filter(|i|matches!(i,Input::Edge{..})).count()}

/// Testable native integration seam for dependency-free existing authoring
/// templates. All controls are passed as a temporary projection, NOT persisted.
/// No caller-supplied output alias map, no resource IO, no alternate admission.
/// The future /0.4 adapter must derive these data from its validated DTO.
#[allow(dead_code)] // internal until coordinated reader/writer cutover
pub(crate) fn prepare_projected(
    template:&Recipe, instance:&Instance, reference:&ResourceRef,
    parameters:BTreeMap<String,Parameter>, controls:&BTreeMap<Endpoint,Control>,
    overrides:&BTreeMap<String,Value>,
)->Result<crate::Plan>{
    if template.schema!=authoring::AUTHORING_SCHEMA||!template.dependencies.is_empty()||!template.parameters.is_empty()||!template.composite_inputs.is_empty()||!template.composite_exports.is_empty()||!instance.overrides.is_empty(){
        return Err(error("PCS_ADAPTER_PENDING","/","initial bridge requires dependency-free local template and separate PCS overrides"));
    }
    // Existing expansion accounts for generated default UV, conversion, and
    // demanded Mask nodes. Control replacement only changes literal values.
    let lowered=authoring::expand(template,&BTreeMap::new())?;
    let spatial=spatial_edges(&lowered);
    let remaining=1024usize.checked_sub(spatial).ok_or_else(||error("PCS_BUDGET","/nodes","spatial edge budget"))?;
    let mut graph=Graph{parameters,..Graph::default()};
    let mut descriptors=BTreeMap::new();
    for (ep,control) in controls{
        let node=template.nodes.iter().find(|n|n.id==ep.node_id).ok_or_else(||error("PCS_SOURCE_MISSING",&ep.node_id,"unknown template node"))?;
        if !matches!(node.inputs.get(&ep.port_id),Some(Input::Literal{..})) {return Err(error("PCS_ADAPTER_PENDING",&ep.port_id,"only explicit local template uniforms supported"));}
        let d=descriptor(&node.op,&ep.port_id)?;
        graph.slots.insert(ep.clone(),Slot{descriptor:d.canonical.clone(),control:control.clone()});
        descriptors.insert(ep.clone(),d);
    }
    let effective=graph.resolve(overrides,remaining)?;
    let mut transient=template.clone();
    for (ep,value) in effective{
        let d=&descriptors[&ep];let path=format!("/nodes/{}/inputs/{}",ep.node_id,ep.port_id);
        let native=d.kernel_value(&value,&path)?;
        let node=transient.nodes.iter_mut().find(|n|n.id==ep.node_id).expect("validated node");
        node.inputs.insert(ep.port_id,Input::Literal{value:native});
    }
    let lowered=authoring::expand(&transient,&BTreeMap::new())?;
    if spatial_edges(&lowered)!=spatial{return Err(error("PCS_BUDGET","/nodes","unexpected topology change during Uniform lowering"));}
    // Full ordinary validation includes kernel-specific coupled constraints,
    // dependency identity, profile, output types and memory/work budgets.
    crate::prepare(&lowered,instance,reference)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse_recipe,parse_instance};
    fn control(value:Value)->Control{parse_control(&json!({"control":value}).to_string()).unwrap().control}
    fn local(value:Value)->Control{control(json!({"local":{"kind":"literal","value":value}}))}
    fn length_param(value:f64,public:bool)->Parameter{Parameter{descriptor:Descriptor{storage:Storage::Float,quantity:QuantityKind::Length,default:None,min:Some(json!(0)),max:None},public,value:json!(value)}}
    fn instance()->(Instance,ResourceRef){let pin=json!({"scope":"SELF","resourceUid":"pcs_test","acceptedRevision":1});let r=serde_json::from_value(pin.clone()).unwrap();let i=parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":pin,"overrides":{},"seed":1,"tileSizeMm":[100,100],"bake":{"width":64,"height":64,"outputs":["result"],"profile":"rw.pt.cpu.preview/1"}}).to_string()).unwrap();(i,r)}
    fn outline()->Value{json!({"schema":authoring::AUTHORING_SCHEMA,"domain":"texture2d","id":"pcs_test","tile":{"defaultSizeMm":[100,100],"boundary":"clamp"},"parameters":[],"dependencies":{},"nodes":[{"id":"inner","op":"shape2.circle@1","inputs":{"centerMm":{"value":[0,0]},"radiusMm":{"value":15}}},{"id":"outer","op":"shape2.circle@1","inputs":{"centerMm":{"value":[0,0]},"radiusMm":{"value":18}}},{"id":"ring","op":"shape2.difference@1","inputs":{"a":{"node":"outer","port":"shape"},"b":{"node":"inner","port":"shape"}}}],"outputs":[{"id":"result","semantic":"mask","encoding":"data16.r","source":{"node":"ring","port":"shape","conversion":{"policy":"shapeMask@1"}}}]})}
    #[test]fn registry_candidates_exact_and_defaults_valid(){
        let keys=PORTS.iter().map(|r|(r.0,r.1)).collect::<BTreeSet<_>>();assert_eq!(keys.len(),PORTS.len());
        for row in PORTS {let d=descriptor(row.0,row.1).unwrap();let value=d.canonical.default.as_ref().unwrap();d.kernel_value(value,row.1).unwrap();}
        for (op,p) in [("shape2.circle@1","fake"),("pattern.stripe@2","uv"),("pattern.stripe@2","axis"),("color.ramp@1","stops"),("maskShape.circle@1","radiusMm")]{assert_eq!(descriptor(op,p).unwrap_err().code,"PCS_METADATA_PENDING");}
    }
    #[test]fn native_degrees_radians_and_integer_bounds(){
        let d=descriptor("coord.transform@1","rotationRad").unwrap();assert_eq!(d.kernel_value(&json!(45),"angle").unwrap(),json!(f64::from(std::f32::consts::FRAC_PI_4)));
        let d=descriptor("shape2.polygon@1","rotationDeg").unwrap();assert_eq!(d.kernel_value(&json!(45),"angle").unwrap().as_f64(),Some(45.));
        let d=descriptor("pattern.checker@2","cells").unwrap();assert_eq!(d.kernel_value(&json!([8,12]),"cells").unwrap(),json!([8,12]));assert!(d.kernel_value(&json!([1,12]),"cells").is_err());
        let d=descriptor("field.constant.color4@1","value").unwrap();assert!(d.kernel_value(&json!([-0.1,1.2,0.3,1]),"rgba").is_ok());assert!(d.kernel_value(&json!([0,0,0,1.1]),"rgba").is_err());
    }
    #[test]fn outline_resolver_reaches_real_native_plan_and_pixels(){
        let source=outline();let template=parse_recipe(&source.to_string()).unwrap();let (i,r)=instance();
        let params=BTreeMap::from([("radius".into(),length_param(20.,true)),("border".into(),length_param(5.,false))]);
        let mut controls=BTreeMap::from([(Endpoint::new("inner","radiusMm"),control(json!({"local":{"kind":"literal","value":15},"source":{"kind":"param","paramId":"radius"}}))),(Endpoint::new("outer","radiusMm"),control(json!({"local":{"kind":"literal","value":18},"source":{"kind":"expr","language":"rw.quantity.ast/1","ast":{"op":"add","args":[{"input":"r"},{"input":"b"}]},"refs":{"r":{"kind":"param","paramId":"radius"},"b":{"kind":"param","paramId":"border"}}}})))]);
        for radius in [20,30]{
            let actual=prepare_projected(&template,&i,&r,params.clone(),&controls,&BTreeMap::from([("radius".into(),json!(radius))])).unwrap();
            let mut expected=source.clone();expected["nodes"][0]["inputs"]["radiusMm"]["value"]=json!(radius);expected["nodes"][1]["inputs"]["radiusMm"]["value"]=json!(radius+5);
            let expected=crate::prepare(&parse_recipe(&expected.to_string()).unwrap(),&i,&r).unwrap();
            let a=crate::generate(&actual,||false).unwrap();let b=crate::generate(&expected,||false).unwrap();assert_eq!(a.outputs[0].pixels.as_ref(),b.outputs[0].pixels.as_ref());assert!(a.outputs[0].pixels.iter().any(|p|p[0]>0.5));
            assert_eq!(actual.selected_output_execution_key("result"),expected.selected_output_execution_key("result"));
        }
        let a=prepare_projected(&template,&i,&r,params.clone(),&controls,&BTreeMap::new()).unwrap();
        controls.get_mut(&Endpoint::new("inner","radiusMm")).unwrap().local=Local::Literal{value:json!(10)};
        let b=prepare_projected(&template,&i,&r,params.clone(),&controls,&BTreeMap::new()).unwrap();assert_eq!(a.selected_output_execution_key("result"),b.selected_output_execution_key("result"));
        controls.get_mut(&Endpoint::new("inner","radiusMm")).unwrap().source=None;
        let c=prepare_projected(&template,&i,&r,params,&controls,&BTreeMap::new()).unwrap();assert_ne!(a.selected_output_execution_key("result"),c.selected_output_execution_key("result"));
        assert!(matches!(template.nodes[0].inputs.get("radiusMm"),Some(Input::Literal{value}) if value.as_i64()==Some(15)));
    }
    #[test]fn stripe_count_uses_native_planner_and_auto_uv(){
        let source=include_str!("../../resources/artist_examples/E01.json");
        let template=parse_recipe(source).unwrap();let (mut i,r)=instance();i.bake.outputs=vec!["mask".into()];
        let controls=BTreeMap::from([(Endpoint::new("stripe","count"),local(json!(12)))]);
        let actual=prepare_projected(&template,&i,&r,BTreeMap::new(),&controls,&BTreeMap::new()).unwrap();
        let mut expected:Value=serde_json::from_str(source).unwrap();expected["nodes"][0]["inputs"]["count"]["value"]=json!(12);
        let expected=crate::prepare(&parse_recipe(&expected.to_string()).unwrap(),&i,&r).unwrap();
        assert_eq!(actual.selected_output_execution_key("mask"),expected.selected_output_execution_key("mask"));
        assert_eq!(crate::generate(&actual,||false).unwrap().outputs[0].pixels.as_ref(),crate::generate(&expected,||false).unwrap().outputs[0].pixels.as_ref());
        let controls=BTreeMap::from([(Endpoint::new("stripe","count"),local(json!(12.5)))]);
        assert_eq!(prepare_projected(&template,&i,&r,BTreeMap::new(),&controls,&BTreeMap::new()).unwrap_err().code,"PCS_TYPE_MISMATCH");
    }
    #[test]fn planner_still_rejects_coupled_or_kernel_invalid_values(){
        let template=parse_recipe(&outline().to_string()).unwrap();let (i,r)=instance();
        // Metadata permits zero at its inclusive boundary, native circle requires positive radius.
        let controls=BTreeMap::from([(Endpoint::new("inner","radiusMm"),local(json!(0)))]);
        assert!(prepare_projected(&template,&i,&r,BTreeMap::new(),&controls,&BTreeMap::new()).is_err());
        let controls=BTreeMap::from([(Endpoint::new("ring","a"),local(json!(1)))]);
        assert_eq!(prepare_projected(&template,&i,&r,BTreeMap::new(),&controls,&BTreeMap::new()).unwrap_err().code,"PCS_ADAPTER_PENDING");
    }
}

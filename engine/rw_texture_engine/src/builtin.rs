//! Packaged recipe provider. Local pins are evaluator inputs only, never Pilot ResourceRefs on disk.
use crate::{contract::{error,Result},parse_recipe,parse_instance,prepare,generate_encoded,ClippingPolicy,EncodedDraft,ResourceRef};
use serde::{Deserialize,Serialize};
use serde_json::{json,Value};
use std::collections::BTreeMap;
const RECIPES: &[(&str,&str)] = &[
    ("checker",include_str!("../resources/recipes/checker.json")),
    ("grid",include_str!("../resources/recipes/grid.json")),
    ("stripes",include_str!("../resources/recipes/stripes.json")),
    ("gradient",include_str!("../resources/recipes/gradient.json")),
    ("dots",include_str!("../resources/recipes/dots.json")),
    ("perforation",include_str!("../resources/recipes/perforation.json")),
    ("brick",include_str!("../resources/recipes/brick.json")),
    ("concrete",include_str!("../resources/recipes/concrete.json")),
    ("brushed_metal",include_str!("../resources/recipes/brushed_metal.json")),
    ("powder_coating",include_str!("../resources/recipes/powder_coating.json")),
    ("rubber",include_str!("../resources/recipes/rubber.json")),
    ("fabric",include_str!("../resources/recipes/fabric.json")),
    ("tread_plate",include_str!("../resources/recipes/tread_plate.json")),
    ("shape_composition",include_str!("../resources/recipes/shape_composition.json")),
    ("mask_composition",include_str!("../resources/recipes/mask_composition.json")),
    ("rounded_slot_panel",include_str!("../resources/recipes/rounded_slot_panel.json")),
    ("hex_nut_outline",include_str!("../resources/recipes/hex_nut_outline.json")),
    ("mask_panel_outline",include_str!("../resources/recipes/mask_panel_outline.json")),
    ("mask_distance_feather",include_str!("../resources/recipes/mask_distance_feather.json")),
    ("chamfered_panel_ellipse",include_str!("../resources/recipes/chamfered_panel_ellipse.json")),
    ("arc_gauge_mark",include_str!("../resources/recipes/arc_gauge_mark.json")),
    ("sdf_panel_frame",include_str!("../resources/recipes/sdf_panel_frame.json")),
    ("sdf_smooth_connector",include_str!("../resources/recipes/sdf_smooth_connector.json")),
    ("sdf_chamfer_connector",include_str!("../resources/recipes/sdf_chamfer_connector.json")),
    ("sdf_redistance_outline",include_str!("../resources/recipes/sdf_redistance_outline.json")),
    ("linear_vent_panel",include_str!("../resources/recipes/linear_vent_panel.json")),
    ("rectangular_perforation",include_str!("../resources/recipes/rectangular_perforation.json")),
    ("radial_flange",include_str!("../resources/recipes/radial_flange.json")),
    ("staggered_perforation",include_str!("../resources/recipes/staggered_perforation.json")),
    ("concentric_slots",include_str!("../resources/recipes/concentric_slots.json")),
    ("mirror_corner_panel",include_str!("../resources/recipes/mirror_corner_panel.json")),
    ("border_fastener_panel",include_str!("../resources/recipes/border_fastener_panel.json")),
    ("corner_mount_panel",include_str!("../resources/recipes/corner_mount_panel.json")),
    ("scatter_instance_variation",include_str!("../resources/recipes/scatter_instance_variation.json")),
    ("path_slot_panel",include_str!("../resources/recipes/path_slot_panel.json")),
    ("suppressed_fastener_panel",include_str!("../resources/recipes/suppressed_fastener_panel.json")),
    ("raised_beveled_panel",include_str!("../resources/recipes/raised_beveled_panel.json")),
    ("recessed_slot_profile",include_str!("../resources/recipes/recessed_slot_profile.json")),
    ("v_groove_panel",include_str!("../resources/recipes/v_groove_panel.json")),
    ("u_groove_seal",include_str!("../resources/recipes/u_groove_seal.json")),
    ("raised_rim_panel",include_str!("../resources/recipes/raised_rim_panel.json")),
    ("countersink_fastener",include_str!("../resources/recipes/countersink_fastener.json")),
    ("stepped_relief_panel",include_str!("../resources/recipes/stepped_relief_panel.json")),
    ("layered_round_panel",include_str!("../resources/recipes/layered_round_panel.json")),
    ("radial_fastener_recess",include_str!("../resources/recipes/radial_fastener_recess.json")),
    ("custom_terraced_panel",include_str!("../resources/recipes/custom_terraced_panel.json")),
    ("custom_contour_channel",include_str!("../resources/recipes/custom_contour_channel.json")),
    ("custom_signed_rim",include_str!("../resources/recipes/custom_signed_rim.json")),





];
#[derive(Debug,Clone,Deserialize,Serialize)]
#[serde(rename_all="camelCase",deny_unknown_fields)]
pub struct BuiltinPreviewRequest {
    pub recipe_id:String,
    pub overrides:BTreeMap<String,Value>,
    pub seed:u32,
    pub tile_size_mm:[f64;2],
    pub width:u32,
    pub height:u32,
    pub output:String,
}
pub fn parse_builtin_preview(json:&str)->Result<BuiltinPreviewRequest>{crate::contract::parse(json)}
/// New authoring sources are exact packaged Recipe /0.4 resources. No legacy fallback.
// Exact immutable source bytes for standard PCS examples. Generated Shape examples
// are sealed once from the same native authoring registry, not a second UI recipe.
fn extra_authoring_sources()->&'static BTreeMap<String,String>{
 static SOURCES:std::sync::OnceLock<BTreeMap<String,String>>=std::sync::OnceLock::new();
 SOURCES.get_or_init(||{
  let mut sources=BTreeMap::new();
  for (id,raw) in [
   ("pcs_outline",include_str!("../resources/pcs_candidates/CIRCLE_OUTLINE.json")),
   ("pcs_rect_circle",include_str!("../resources/pcs_candidates/RECTANGLE_CIRCLE.json")),
   ("pcs_stripe",include_str!("../resources/pcs_candidates/STRIPE_BROADCAST.json")),
   ("pcs_perforated_panel",include_str!("../resources/pcs_candidates/PERFORATED_PANEL.json")),
   ("pcs_radial_pattern",include_str!("../resources/pcs_candidates/RADIAL_PATTERN.json")),
   ("pcs_scalar_math",include_str!("../resources/pcs_candidates/SCALAR_MATH.json")),
   ("pcs_scaled_washer",include_str!("../resources/pcs_candidates/SCALED_WASHER.json")),
   ("pcs_angle_phase",include_str!("../resources/pcs_candidates/ANGLE_PHASE.json")),
   ("pcs_brick_stagger",include_str!("../resources/pcs_candidates/BRICK_STAGGER.json")),
   ("pcs_color_swatch",include_str!("../resources/pcs_candidates/COLOR_SWATCH.json")),
   ("graph_aa5500aa5500aa5500aa5500aa5500aa",include_str!("../resources/pcs_candidates/COMPOSITE_INDUSTRIAL_PANEL.json")),
   ("example_pbr_stripes",include_str!("../resources/pcs_foundation/PBR_STRIPES.json")),
  ]{sources.insert(id.to_owned(),raw.to_owned());}
  for op in ["shape2.circle@1","shape2.rectangle@1","shape2.roundedRect@1","shape2.chamferedRect@1","shape2.polygon@1","shape2.slot@1","shape2.ring@1","shape2.ellipse@1","shape2.line@1","shape2.arc@1","shape2.sector@1"]{
   if let Ok(recipe)=crate::pcs::shape_example(op){if let Some(id)=recipe["id"].as_str(){sources.insert(id.to_owned(),recipe.to_string());}}
  }
  sources
 })
}
pub fn authoring_source(id:&str)->Result<&'static str>{
    ARTIST_EXAMPLES.iter().find_map(|(lesson,raw)| {
        (id==format!("lesson_{}",lesson.to_ascii_lowercase())).then_some(*raw)
    }).or_else(||extra_authoring_sources().get(id).map(String::as_str)).ok_or_else(||error("PT_AUTHORING_RECIPE_RETIRED","/recipeId","choose a new authoring source"))
}
// The old strict corpus is still used by numerical qualification. It is not the artist catalog.
pub fn source(id:&str)->Result<&'static str>{if let Ok(raw)=authoring_source(id){return Ok(raw);}RECIPES.iter().find(|(key,_)|*key==id).map(|(_,s)|*s).or_else(||crate::system_library::system_recipe_source(id)).ok_or_else(||error("PT_UNSUPPORTED","/recipeId","unknown bundled recipe"))}
/// The active SYSTEM definition is dependency-free /0.4, never a project record.
pub fn authoring_interface(id:&str)->Result<crate::GeneratorInterface>{
    crate::pcs::standalone_generator_interface(authoring_source(id)?)
}
fn pin(id:&str)->ResourceRef{ResourceRef{scope:"SELF".into(),resource_uid:format!("builtin.pt.{id}"),accepted_revision:1,library_uid:None}}
fn plan(request:&BuiltinPreviewRequest)->Result<crate::Plan>{
    plan_outputs(request,&[request.output.clone()])
}
fn plan_outputs(request:&BuiltinPreviewRequest,outputs:&[String])->Result<crate::Plan>{
    plan_for_profile(request,outputs,"rw.pt.cpu.preview/1")
}
fn plan_for_profile(request:&BuiltinPreviewRequest,outputs:&[String],profile:&str)->Result<crate::Plan>{
    let raw=source(&request.recipe_id)?;
    let v=crate::pcs::parse_candidate_json(raw)?;
    if v["id"]!=request.recipe_id{return Err(error("PT_SCHEMA","/recipeId","bundled identity mismatch"));}
    let reference=pin(&request.recipe_id);
    let instance=builtin_instance(request,outputs,profile,&reference)?;
    if v["schema"]==crate::pcs::RECIPE_CANDIDATE_SCHEMA{
        return crate::pcs::prepare_recipe_candidate(raw,&instance,&reference);
    }
    let r=parse_recipe(raw)?;
    if r.dependencies.is_empty(){prepare(&r,&instance,&reference)}else{crate::system_library::prepare_system_recipe(&r,&instance,&reference)}
}
fn builtin_instance(request:&BuiltinPreviewRequest,outputs:&[String],profile:&str,reference:&ResourceRef)->Result<crate::Instance>{
    let max=if profile=="rw.pt.cpu.production/1"{4096}else{1024};
    if !(1..=max).contains(&request.width)||!(1..=max).contains(&request.height){return Err(error("PT_BUDGET","/bake","bundled profile dimension exceeded"));}
    parse_instance(&json!({"schema":"rw.texture.instance/0.1","recipeRef":{"scope":"SELF","resourceUid":reference.resource_uid,"acceptedRevision":1},"overrides":request.overrides,"seed":request.seed,"tileSizeMm":request.tile_size_mm,"bake":{"width":request.width,"height":request.height,"profile":profile,"outputs":outputs}}).to_string())
}
fn exact_authoring_source(id:&str,revision:&str)->Result<&'static str>{
    let raw=authoring_source(id)?;
    if crate::identity::sha256(raw.as_bytes())!=revision{return Err(error("PCS_REVISION","/recipeId","exact SYSTEM revision mismatch"));}
    Ok(raw)
}
pub fn builtin_public_descriptor(id:&str,revision:&str,parameter:&str)->Result<crate::pcs::Descriptor>{
    crate::pcs::standalone_generator_public_descriptor(exact_authoring_source(id,revision)?,parameter)
}
/// Same native candidate planner, with the exact packaged pin and all outputs.
pub fn prepare_builtin_pcs_candidate(request:&BuiltinPreviewRequest,revision:&str)->Result<crate::pcs::CandidatePlan>{
    let raw=exact_authoring_source(&request.recipe_id,revision)?;
    let interface=crate::pcs::standalone_generator_interface(raw)?;
    if interface.recipe_id!=request.recipe_id{return Err(error("PCS_REVISION","/recipeId","SYSTEM identity mismatch"));}
    let outputs:Vec<String>=interface.outputs.iter().map(|o|o.id.clone()).collect();
    if !outputs.contains(&request.output){return Err(error("PCS_REVISION","/outputs","unknown SYSTEM output"));}
    let reference=pin(&request.recipe_id);
    let instance=builtin_instance(request,&outputs,"rw.pt.cpu.preview/1",&reference)?;
    crate::pcs::prepare_recipe_candidate_with_identity(raw,&instance,&reference)
}
/// Validate one bundled recipe against the full maximum-preview plan. Never advertise a failed entry.
fn catalog_row(id:&str,raw:&str)->Result<Value>{catalog_row_at(id,raw,1024)}
fn catalog_row_at(id:&str,raw:&str,extent:u32)->Result<Value>{
    let v=crate::pcs::parse_candidate_json(raw)?;
    let (tile,outputs,rows,parameters)=if v["schema"]==crate::pcs::RECIPE_CANDIDATE_SCHEMA{
        let interface=crate::pcs::standalone_generator_interface(raw)?;
        // Preserve the authoring quantities, bounds and units, but expose only
        // the public parameters admitted by the same native interface as USS.
        let public:Vec<&Value>=v["parameters"].as_array().ok_or_else(||error("PT_SCHEMA","/parameters","missing parameters"))?.iter().filter(|p|p["visibility"]=="public").collect();
        if public.len()!=interface.parameters.len()||public.iter().zip(&interface.parameters).any(|(p,d)|p["id"].as_str()!=Some(d.id.as_str())){return Err(error("PT_SOURCE_INTERFACE","/parameters","public catalog/interface mismatch"));}
        (interface.default_tile_mm,interface.outputs.iter().map(|o|o.id.clone()).collect::<Vec<_>>(),interface.outputs.iter().map(|o|json!({"id":o.id,"semantic":o.semantic,"encoding":o.encoding})).collect::<Vec<_>>(),json!(public))
    }else{
        let r=parse_recipe(raw)?;
        (r.tile.default_size_mm,r.outputs.iter().map(|o|o.id.clone()).collect::<Vec<_>>(),r.outputs.iter().map(|o|json!({"id":o.id,"semantic":o.semantic,"encoding":o.encoding})).collect::<Vec<_>>(),v["parameters"].clone())
    };
    let first=outputs.first().ok_or_else(||error("PT_SCHEMA","/outputs","empty bundled output set"))?.clone();
    let request=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:tile,width:extent,height:extent,output:first};
    plan_outputs(&request,&outputs)?;
    let mut row=json!({"id":id,"revision":1,"thumbnailIdentity":crate::identity::sha256(raw.as_bytes()),"tile":v["tile"],"parameters":parameters,"outputs":rows,"presentation":v["presentation"]});
    if let Some(meta)=crate::system_preset_meta(id){for(k,v)in meta.as_object().expect("generated metadata"){row[k]=v.clone();}}else{
        row["librarySection"]=json!("TECHNICAL EXAMPLES & TESTS");
        // Presentation only. Exact legacy source lookup, catalog admission and bake stay intact.
        if matches!(id,"brick"|"concrete"|"brushed_metal"|"powder_coating"|"rubber"|"fabric"){row["catalogVisibility"]=json!("legacy");}
        if id=="tread_plate"{row["presentation"]["category"]=json!("Industrial Patterns");}
    }
    Ok(row)
}
/// Strict catalog for release tests: any bad default fails with its recipe ID.
pub fn builtin_catalog()->Result<Vec<Value>>{
    crate::system_library::preset_entries().iter().chain(RECIPES.iter()).map(|(id,raw)|catalog_row(id,raw).map_err(|mut e|{e.message=format!("Recipe {id}: {}",e.message);e})).collect()
}
/// New authored learning resources. Separate from SYSTEM recipes and presets:
/// opening one creates an ordinary editable project draft, never a published asset.
const ARTIST_EXAMPLES: &[(&str,&str)] = &[
    ("E01",include_str!("../resources/pcs_foundation/E01.json")),
    ("E02",include_str!("../resources/pcs_foundation/E02.json")),
    ("E03",include_str!("../resources/pcs_foundation/E03.json")),
    ("E04",include_str!("../resources/pcs_foundation/E04.json")),
    ("E05",include_str!("../resources/pcs_foundation/E05.json")),
    ("E06",include_str!("../resources/pcs_foundation/E06.json")),
    ("E07",include_str!("../resources/pcs_foundation/E07.json")),
    ("E08",include_str!("../resources/pcs_foundation/E08.json")),
    ("E09",include_str!("../resources/pcs_foundation/E09.json")),
    ("E10",include_str!("../resources/pcs_foundation/E10.json")),
    ("E11",include_str!("../resources/pcs_foundation/E11.json")),
];
fn artist_example_row(id:&str,raw:&str)->Result<Value>{
    let recipe=crate::pcs::parse_candidate_json(raw)?;
    if recipe["schema"]!=crate::pcs::RECIPE_CANDIDATE_SCHEMA || recipe["id"]!=format!("lesson_{}",id.to_ascii_lowercase()) || !recipe["dependencies"].as_object().is_some_and(|d|d.is_empty()) {return Err(error("PT_SCHEMA","/recipe","invalid foundation lesson"));}
    let interface=crate::pcs::standalone_generator_interface(raw)?;
    let mut ids=std::collections::BTreeSet::new();
    for key in ["nodes","outputs"] {for item in recipe[key].as_array().ok_or_else(||error("PT_SCHEMA","/recipe","invalid lesson rows"))? {if !item["id"].as_str().is_some_and(|s|ids.insert(s)){return Err(error("PT_SCHEMA","/outputs","authoring node/output ID collision"));}}}
    let outputs:Vec<String>=interface.outputs.iter().map(|o|o.id.clone()).collect();
    let first=outputs.first().ok_or_else(||error("PT_SCHEMA","/outputs","empty lesson"))?.clone();
    let request=BuiltinPreviewRequest{recipe_id:interface.recipe_id,overrides:BTreeMap::new(),seed:0,tile_size_mm:interface.default_tile_mm,width:64,height:64,output:first};
    plan_outputs(&request,&outputs)?;
    Ok(json!({"id":id,"recipe":recipe}))
}
/// Fault-isolated UI projection. A rejected row is diagnostics only, not an operator.
pub fn builtin_catalog_report()->Value{
    // One source of truth for both browsers. A lesson is offered only after
    // its declared all-output preview plan AND editable lesson plan are admitted.
    // E08 includes Worley; at 1024px that operation alone exceeds the existing
    // CPU preview work budget. 256px admits the full four-output lesson. This
    // is a disclosed default, never a rewrite of a user-requested plan.
    let mut sources=Vec::new();let mut lessons=Vec::new();let mut rejected=Vec::new();let mut lesson_rejected=Vec::new();
    for (lesson,raw) in ARTIST_EXAMPLES {
        let id=format!("lesson_{}",lesson.to_ascii_lowercase());
        let extent=if *lesson=="E08"{256}else{1024};
        match artist_example_row(lesson,raw).and_then(|mut example|{
            let mut row=catalog_row_at(&id,raw,extent)?;
            row["previewAdmissionExtent"]=json!(extent);
            example["previewAdmissionExtent"]=json!(extent);
            row["librarySection"]=json!("EXAMPLES");
            row["authoringSchema"]=json!(crate::pcs::RECIPE_CANDIDATE_SCHEMA);
            Ok((row,example))
        }) {
            Ok((row,example))=>{sources.push(row);lessons.push(example);},
            Err(e)=>{rejected.push(json!({"id":id,"diagnostic":&e}));lesson_rejected.push(json!({"id":lesson,"diagnostic":e}));}
        }
    }
    for (id,raw) in extra_authoring_sources(){
        match catalog_row_at(id,raw,128){
            Ok(mut row)=>{row["previewAdmissionExtent"]=json!(128);row["librarySection"]=json!("EXAMPLES");row["authoringSchema"]=json!(crate::pcs::RECIPE_CANDIDATE_SCHEMA);
                let (name,category)=match id.as_str(){
                    "pcs_outline"=>("Circle + Outline","Examples / Parameters & Relationships"),
                    "pcs_rect_circle"=>("Rectangle + Circle","Examples / Parameters & Relationships"),
                    "pcs_stripe"=>("Stripe Broadcast","Examples / Parameters & Relationships"),
                    "pcs_perforated_panel"=>("Perforated Panel","Examples / Parameters & Relationships"),
                    "pcs_radial_pattern"=>("Radial Pattern","Examples / Parameters & Relationships"),
                    "pcs_scalar_math"=>("Scalar Math · Stripe Intensity","Examples / Parameters & Relationships"),
                    "pcs_scaled_washer"=>("Length Math · Scaled Washer","Examples / Parameters & Relationships"),
                    "pcs_angle_phase"=>("Angle Math · Polygon Phase","Examples / Parameters & Relationships"),
                    "pcs_brick_stagger"=>("Boolean · Brick Stagger","Examples / Parameters & Relationships"),
                    "graph_aa5500aa5500aa5500aa5500aa5500aa"=>("Composite Industrial Panel","Examples / Parameters & Relationships"),
                    "pcs_color_swatch"=>("Color · Linear RGB Swatch","Examples / Parameters & Relationships"),
                    "pcs_shape_circle"=>("Circle","Examples / Shapes"),
                    "pcs_shape_rectangle"=>("Rectangle","Examples / Shapes"),
                    "pcs_shape_roundedRect"=>("Rounded Rectangle","Examples / Shapes"),
                    "pcs_shape_chamferedRect"=>("Chamfered Rectangle","Examples / Shapes"),
                    "pcs_shape_polygon"=>("Polygon","Examples / Shapes"),
                    "pcs_shape_slot"=>("Slot / Capsule","Examples / Shapes"),
                    "pcs_shape_ring"=>("Ring","Examples / Shapes"),
                    "pcs_shape_ellipse"=>("Ellipse","Examples / Shapes"),
                    "pcs_shape_line"=>("Line / Stroke","Examples / Shapes"),
                    "pcs_shape_arc"=>("Arc / Stroke","Examples / Shapes"),
                    "pcs_shape_sector"=>("Sector","Examples / Shapes"),
                    _=>("PBR Stripes · Color & Roughness","Examples / Material Bundle"),
                };
                row["presentation"]=json!({"name":name,"category":category});sources.push(row);},
            Err(e)=>rejected.push(json!({"id":id,"diagnostic":e})),
        }
    }
    // Old shipped SYSTEM modules are not new-palette assets. New modules arrive
    // with the new library; strict fixture records remain for native tests for now.
    json!({"schema":"rw.pt.builtinCatalogReport/1","recipes":sources,"rejected":rejected,
        "artistExamples":lessons,"artistExampleRejected":lesson_rejected,"systemModules":[]})
}
#[cfg(test)]
fn catalog_report(entries:&[(&str,&str)],mut row:impl FnMut(&str,&str)->Result<Value>)->Value{
    let mut recipes=Vec::new();let mut rejected=Vec::new();
    for (id,raw) in entries {match row(id,raw){Ok(v)=>recipes.push(v),Err(e)=>rejected.push(json!({"id":id,"diagnostic":e}))}}
    json!({"schema":"rw.pt.builtinCatalogReport/1","recipes":recipes,"rejected":rejected})
}
#[cfg(test)]
#[test]
fn catalog_report_isolates_failed_entry(){
    let report=catalog_report(&[("good",""),("bad",""),("other","")],|id,_|if id=="bad"{Err(error("PT_BUDGET","/bake","fixture"))}else{Ok(json!({"id":id}))});
    assert_eq!(report["recipes"].as_array().unwrap().len(),2);
    assert_eq!(report["rejected"][0]["id"],"bad");assert_eq!(report["rejected"][0]["diagnostic"]["code"],"PT_BUDGET");
}
pub fn prepare_builtin_preview(request:&BuiltinPreviewRequest)->Result<crate::Plan>{plan(request)}
pub fn preview_builtin(request:&BuiltinPreviewRequest,cancelled:impl FnMut()->bool)->Result<EncodedDraft>{generate_encoded(&plan(request)?,ClippingPolicy::Reject,cancelled)}

/// PT.3A transient staging. The immutable request and validated output bytes
/// stay together until consumed. This is NOT a published Generated Set.
#[derive(Debug)]
pub struct StagedBuiltinSet {request:BuiltinPreviewRequest,draft:EncodedDraft}
impl StagedBuiltinSet {
    pub fn request(&self)->&BuiltinPreviewRequest{&self.request}
    pub fn draft(&self)->&EncodedDraft{&self.draft}
    pub fn recipe_source(&self)->Result<&'static str>{source(&self.request.recipe_id)}
    pub fn into_draft(self)->EncodedDraft{self.draft}
}
pub fn prepare_builtin_preview_set(request:&BuiltinPreviewRequest)->Result<crate::Plan>{
    let raw=crate::pcs::parse_candidate_json(source(&request.recipe_id)?)?;
    let outputs:Vec<String>=raw["outputs"].as_array().ok_or_else(||error("PT_SCHEMA","/outputs","missing outputs"))?.iter().map(|o|o["id"].as_str().map(str::to_owned).ok_or_else(||error("PT_SCHEMA","/outputs","invalid output ID"))).collect::<Result<_>>()?;
    if !outputs.contains(&request.output){return Err(error("PT_SCHEMA","/output","unknown output"));}
    plan_outputs(request,&outputs)
}
/// Validate a candidate payload against the requested bundled recipe and exact
/// local execution identity; future provider must separately resolve/pin resources.
pub fn validate_builtin_payload(request:&BuiltinPreviewRequest,draft:&EncodedDraft)->Result<()>{
    crate::staging::validate_payload(&prepare_builtin_preview_set(request)?,draft)
}
pub fn stage_builtin_set(request:&BuiltinPreviewRequest,mut cancelled:impl FnMut()->bool)->Result<StagedBuiltinSet>{
    let plan=prepare_builtin_preview_set(request)?;
    let draft=crate::evaluate_admitted_source(&plan,&mut cancelled)?;
    Ok(StagedBuiltinSet{request:request.clone(),draft})
}
/// Existing draft transport delegates to the same checked staging path.
pub fn bake_builtin_draft(request:&BuiltinPreviewRequest,cancelled:impl FnMut()->bool)->Result<EncodedDraft>{
    Ok(stage_builtin_set(request,cancelled)?.into_draft())
}

/// Separate explicit production profile. Never used by the interactive preview commands.
pub fn prepare_builtin_production(request:&BuiltinPreviewRequest)->Result<crate::Plan>{
    let raw=crate::pcs::parse_candidate_json(source(&request.recipe_id)?)?;
    let outputs:Vec<String>=raw["outputs"].as_array().ok_or_else(||error("PT_SCHEMA","/outputs","missing outputs"))?.iter().map(|o|o["id"].as_str().map(str::to_owned).ok_or_else(||error("PT_SCHEMA","/outputs","invalid output ID"))).collect::<Result<_>>()?;
    if !outputs.contains(&request.output){return Err(error("PT_SCHEMA","/output","unknown output"));}
    plan_for_profile(request,&outputs,"rw.pt.cpu.production/1")
}
/// Live material demand: validate the exact recipe, but execute only connected outputs.
pub fn prepare_builtin_material_outputs(request:&BuiltinPreviewRequest,outputs:&[String])->Result<crate::Plan>{
    plan_for_profile(request,outputs,"rw.pt.cpu.production/1")
}
pub fn stage_builtin_production(request:&BuiltinPreviewRequest,mut cancelled:impl FnMut()->bool)->Result<StagedBuiltinSet>{
    let plan=prepare_builtin_production(request)?;
    let draft=crate::evaluate_admitted_source(&plan,&mut cancelled)?;
    Ok(StagedBuiltinSet{request:request.clone(),draft})
}

#[cfg(test)]
#[test]
fn new_artist_examples_are_admitted_separately_from_system_catalog(){
    let report=catalog_report(ARTIST_EXAMPLES,artist_example_row);
    assert_eq!(report["recipes"].as_array().unwrap().len(),11,"{:?}",report["rejected"]);
    assert!(report["rejected"].as_array().unwrap().is_empty());
    for (id,raw) in ARTIST_EXAMPLES {
        assert!(source(id).is_err());
        let key=format!("lesson_{}",id.to_ascii_lowercase());
        assert_eq!(authoring_source(&key).unwrap(),*raw);
        assert_eq!(source(&key).unwrap(),*raw);
    }
    let e08=authoring_source("lesson_e08").unwrap();
    assert_eq!(catalog_row("lesson_e08",e08).unwrap_err().code,"PT_BUDGET");
    assert!(catalog_row_at("lesson_e08",e08,256).is_ok());
    let report=builtin_catalog_report();
    assert_eq!(report["recipes"].as_array().unwrap().len(),34,"{:?}",report["rejected"]);
    assert_eq!(report["artistExamples"].as_array().unwrap().len(),11);
    assert!(report["systemModules"].as_array().unwrap().is_empty());
    assert!(authoring_source("checker").is_err());
    assert!(source("checker").is_ok()); // strict numerical corpus only
    for row in report["recipes"].as_array().unwrap(){
        let id=row["id"].as_str().unwrap();let recipe=authoring_interface(id).unwrap();
        assert_eq!(row["authoringSchema"],crate::pcs::RECIPE_CANDIDATE_SCHEMA);
        assert_eq!(row["previewAdmissionExtent"],if id=="lesson_e08"{256}else if id.starts_with("lesson_"){1024}else{128});
        assert_eq!(row["thumbnailIdentity"],crate::identity::sha256(authoring_source(id).unwrap().as_bytes()));
        let raw=crate::pcs::parse_candidate_json(authoring_source(id).unwrap()).unwrap();
        let expected:Vec<&Value>=raw["parameters"].as_array().unwrap().iter().filter(|p|p["visibility"]=="public").collect();
        assert_eq!(row["parameters"],json!(expected),"{id}");
        let q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:recipe.default_tile_mm,width:64,height:64,output:recipe.outputs[0].id.clone()};
        let plan=prepare_builtin_material_outputs(&q,&[q.output.clone()]).unwrap();
        let fields=crate::generate(&plan,||false).unwrap();assert_eq!(fields.outputs.len(),1);
    }
}

#[cfg(test)]
#[test]
fn pcs05_industrial_panel_catalog_public_preview_and_production(){
    let id="graph_aa5500aa5500aa5500aa5500aa5500aa";
    let raw=include_str!("../resources/pcs_candidates/COMPOSITE_INDUSTRIAL_PANEL.json");
    assert_eq!(authoring_source(id).unwrap(),raw);
    let row=catalog_row_at(id,raw,128).unwrap();
    assert_eq!(row["parameters"].as_array().unwrap().iter().map(|p|p["id"].as_str().unwrap()).collect::<Vec<_>>(),vec!["width","height"]);
    assert_eq!(row["outputs"],json!([{"id":"result","semantic":"mask","encoding":"data16.r"}]));
    let mut q=BuiltinPreviewRequest{recipe_id:id.into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.0,100.0],width:128,height:128,output:"result".into()};
    let pixels=|q:&BuiltinPreviewRequest,production:bool|{
        let plan=if production{prepare_builtin_material_outputs(q,&[q.output.clone()]).unwrap()}else{prepare_builtin_preview(q).unwrap()};
        crate::generate(&plan,||false).unwrap().outputs[0].pixels.as_ref().to_vec()
    };
    let before=pixels(&q,false);
    assert_eq!(before,pixels(&q,true));
    q.overrides.insert("width".into(),json!(70));
    let changed=pixels(&q,false);
    assert_ne!(before,changed);
    assert_eq!(changed,pixels(&q,true));
    q.overrides.insert("width".into(),json!(100));
    assert!(prepare_builtin_preview(&q).is_err());
    let mut outline=BuiltinPreviewRequest{recipe_id:"pcs_outline".into(),overrides:BTreeMap::new(),seed:0,tile_size_mm:[100.0,100.0],width:64,height:64,output:"result".into()};
    outline.output=authoring_interface("pcs_outline").unwrap().outputs[0].id.clone();
    outline.overrides.insert("border".into(),json!(8));
    assert!(prepare_builtin_preview(&outline).is_err());
}

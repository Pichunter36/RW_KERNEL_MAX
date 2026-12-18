//! Bounded native module transforms. No fallback to legacy graph mutations.
//! Scope-changing edits are deliberately fail-closed when preserving authored
//! controls, field fallback, or seeded execution identity cannot be proved.
use super::*;
use crate::{Plan,registry::Op,plan::Arg};

// The node is owned; only the revision borrows the immutable revision slice.
fn find_call<'a>(doc:&Value,node:&str,revisions:&'a [ResolvedPcsRecipeRevision])->Result<(Value,&'a ResolvedPcsRecipeRevision)> {
    let n=doc["nodes"].as_array().and_then(|a|a.iter().find(|n|n["id"]==node&&n["op"]==crate::COMPOSITE_CALL)).ok_or_else(||invalid("/module","exact module instance required"))?;
    let dep=n["inputs"]["recipe"]["dependency"].as_str().ok_or_else(||invalid("/module","missing pin"))?;
    let key=doc["dependencies"][dep]["ref"]["resourceUid"].as_str().and_then(|s|s.strip_prefix("workspace_recipe_revision_")).ok_or_else(||invalid("/module","invalid pin"))?;
    let revision=revisions.iter().find(|r|r.key()==key).ok_or_else(||invalid("/module","unresolved revision"))?;
    if doc["dependencies"][dep]!=json!({"kind":"RECIPE","ref":revision.local_pin()}){return Err(invalid("/module","noncanonical exact pin"));}
    Ok((n.clone(),revision))
}
pub(super) fn call_uniform_export(doc:&Value,node:&str,port:&str,revisions:&[ResolvedPcsRecipeRevision])->Result<Option<Value>>{
    let (_,revision)=find_call(doc,node,revisions)?;
    let raw:Value=parse(revision.recipe_json())?;
    Ok(recipe_candidate::uniform_boundary::declarations(&raw)?.into_iter().find(|e|e.id==port).map(|e|e.metadata))
}
fn install_pin(doc:&mut Value,key:&str)->Result<String>{
    let pin=json!({"kind":"RECIPE","ref":{"scope":"SELF","resourceUid":format!("workspace_recipe_revision_{key}"),"acceptedRevision":1}});
    let deps=object(&mut doc["dependencies"],"/dependencies")?;
    if let Some((id,_))=deps.iter().find(|(_,d)|*d==&pin){return Ok(id.clone());}
    let id=format!("d_{}",&sha256(key.as_bytes())[..62]);
    if deps.contains_key(&id){return Err(invalid("/dependencies","pin collision"));}
    deps.insert(id.clone(),pin);Ok(id)
}
// Copy a local alias only after checking the exact immutable revision. The
// destination project must have supplied this record through its own closure.
pub(super) fn transfer_pin(doc:&mut Value,source:&Value,dep:&str,revisions:&[ResolvedPcsRecipeRevision])->Result<String>{
    let pin=source["dependencies"].get(dep).ok_or_else(||invalid("/dependencies","unknown source pin"))?;
    let key=pin["ref"]["resourceUid"].as_str().and_then(|s|s.strip_prefix("workspace_recipe_revision_")).ok_or_else(||invalid("/dependencies","exact project pin required"))?;
    let revision=revisions.iter().find(|r|r.key()==key).ok_or_else(||invalid("/dependencies","unresolved exact pin"))?;
    if pin!=&json!({"kind":"RECIPE","ref":revision.local_pin()}){return Err(invalid("/dependencies","noncanonical source pin"));}
    install_pin(doc,key)
}
fn prune(doc:&mut Value)->Result<()> {
    let used=doc["nodes"].as_array().ok_or_else(||invalid("/nodes","array required"))?.iter().filter_map(|n|n["inputs"]["recipe"]["dependency"].as_str().map(str::to_owned)).collect::<BTreeSet<_>>();
    object(&mut doc["dependencies"],"/dependencies")?.retain(|k,_|used.contains(k));Ok(())
}
fn interface_contract(r:&ResolvedPcsRecipeRevision)->Result<Value>{
    let interface=r.composite_interface()?;
    let raw:Value=parse(r.recipe_json())?;
    let params=interface.parameters.iter().map(|p|json!({"id":p["id"],"type":p["type"],"quantity":p["quantity"],"unit":p["unit"],"min":p["min"],"max":p["max"]})).collect::<Vec<_>>();
    let outputs=raw["outputs"].as_array().ok_or_else(||invalid("/module","outputs required"))?.iter().map(|o|json!({"id":o["id"],"semantic":o["semantic"],"encoding":o["encoding"]})).collect::<Vec<_>>();
    Ok(json!({"tile":raw["tile"],"inputs":interface.inputs,"outputs":interface.outputs,"parameters":params,"ordinaryOutputs":outputs,"uniformExports":super::super::recipe_candidate::uniform_boundary::declarations(&raw)?.into_iter().map(|e|json!([e.id,e.metadata])).collect::<Vec<_>>()}))
}
pub(super) fn repin(doc:&mut Value,node:&str,old:&str,new:&str,revisions:&[ResolvedPcsRecipeRevision])->Result<()> {
    let (_,previous)=find_call(doc,node,revisions)?;
    let next=revisions.iter().find(|r|r.key()==new).ok_or_else(||invalid("/module","unresolved target revision"))?;
    if previous.key()!=old{return Err(error("PCS_EDIT_STALE","/module","instance pin changed"));}
    if previous.recipe_id()!=next.recipe_id()||interface_contract(previous)?!=interface_contract(next)?{
        return Err(error("PCS_MODULE_INTERFACE","/module","incompatible exact revision interface"));
    }
    if old==new{return Ok(());}
    let dep=install_pin(doc,new)?;
    let n=doc["nodes"].as_array_mut().unwrap().iter_mut().find(|n|n["id"]==node).unwrap();
    n["inputs"]["recipe"]=json!({"dependency":dep});prune(doc)
}
// Explicitly reviewed ID-independent executable operations. Everything else
// retains exact native step identity in the equivalence proof. No heuristic
// based on a string prefix, no pixel-only comparison, no cache-key changes.
fn independent(op:Op)->bool{
    use Op::*;
    matches!(op,CoordUv|CoordTransform|CoordWrap|CoordSplit|CoordCombine|
        FieldConstantFloat|FieldConstantVec2|FieldConstantVec3|FieldConstantColor3|FieldConstantColor4|
        PatternChecker|PatternStripe|PatternGrid|PatternGradient|PatternDot|
        MathAdd|MathSubtract|MathMultiply|MathDivide|MathMin|MathMax|MathAbs|MathOneMinus|MathScaleBias|MathClamp|MathMix|MathRemap|MathSmoothstep|MathThreshold|MathPow|MathNegate|MathFract|MathFloor|MathSqrt|
        VectorAdd2|VectorScale2|VectorLength2|ChannelPackData|ChannelSplitData|HeightFromScalar|HeightAdd|HeightMin|HeightMax|HeightBlend|HeightEncode|HeightNormal|SdfOffset|SdfOutline|InstanceVisualize|InstancesToShape|ColorMix|ColorMultiply|ColorScaleBias|ColorLuminance|ColorSaturation|ColorGamma|ColorRamp|ChannelSplitRGB|ChannelCombineRGB|ChannelWithAlpha|ChannelSplitRGBA|ColorOver|
        AnalyticCircle|AnalyticRectangle|AnalyticRoundedRect|AnalyticPolygon|AnalyticSlot|AnalyticRing|AnalyticChamferedRect|AnalyticEllipse|AnalyticLine|AnalyticArc|AnalyticSector|
        AnalyticUnion|AnalyticIntersection|AnalyticDifference|AnalyticCoverage|AnalyticDistance|SdfMask|MaskColorize|MaskToScalar|MaskFromScalar|MaskConstant|MaskThreshold|MaskUnion|MaskIntersection|MaskDifference|MaskXor|MaskMultiply|MaskAdd|MaskInvert)
}
fn movable(op:&str,expanding:bool)->bool{
    op.starts_with("control.")||Op::from_id(op).is_some_and(|o|independent(o)||expanding&&matches!(o,Op::PatternBrick|Op::NoiseValue|Op::NoiseFbm|Op::NoiseWorley|Op::NoiseGradient))
}
// A scope change cannot retain arbitrary seeded identities. Nested calls are
// eligible only when their entire exact closure is ID-independent. Admission
// of the original graph and the final strict proof remain mandatory.
fn movable_nested(doc:&Value,n:&Value,revisions:&[ResolvedPcsRecipeRevision],seen:&mut BTreeSet<String>,depth:usize)->Result<bool>{
    if n["op"]!=crate::COMPOSITE_CALL{return Ok(movable(n["op"].as_str().unwrap_or(""),false));}
    if depth>=8{return Err(invalid("/transform","nested scope budget"));}
    let (_,r)=find_call(doc,n["id"].as_str().ok_or_else(||invalid("/transform","missing call ID"))?,revisions)?;
    if !seen.insert(r.key().to_owned()){return Ok(true);}
    let child:Value=parse(r.recipe_json())?;
    for node in child["nodes"].as_array().ok_or_else(||invalid("/transform","missing child nodes"))?{if !movable_nested(&child,node,revisions,seen,depth+1)?{return Ok(false);}}
    Ok(true)
}
fn proof_keys(plan:&Plan)->Result<BTreeMap<String,Value>>{
    let mut fields=BTreeMap::<usize,String>::new();
    for step in &plan.steps{
        let mut args=serde_json::Map::new();
        for (port,arg) in &step.args{
            let value=match arg{
                Arg::Uniform(v)=>json!(["uniform",format!("{v:?}")]),
                Arg::Field(slot)=>json!(["field",fields.get(slot).ok_or_else(||invalid("/transform","missing proof field"))?]),
                Arg::Shape(s)=>json!(["shape",format!("{s:?}")]),
                // No IMAGE transforms. Unaffected image graphs are currently outside this PCS scope.
                Arg::Image(_)=>return Err(invalid("/transform","image proof pending")),
            };args.insert(port.clone(),value);
        }
        let key=crate::identity::hash_value(b"rw.pcs.module.transform/1",&json!([if independent(step.op){""}else{step.id.as_str()},format!("{:?}",step.op),args]));
        for (i,&slot) in step.slots.iter().enumerate(){fields.insert(slot,format!("{key}:{i}"));}
    }
    let mut result=BTreeMap::new();
    for o in &plan.outputs{result.insert(o.id.clone(),json!([o.semantic,o.encoding,o.ty,fields.get(&o.field).ok_or_else(||invalid("/transform","missing output proof"))?,o.height_range.map(|r|[r.min_mm.to_bits(),r.max_mm.to_bits()])]));}
    Ok(result)
}
pub(super) fn prove_outputs(a:&Plan,b:&Plan)->Result<()> {
    if a.outputs.is_empty()||a.width!=b.width||a.height!=b.height||a.tile!=b.tile||a.wrap!=b.wrap||a.seed!=b.seed||a.profile!=b.profile||proof_keys(a)?!=proof_keys(b)?{
        return Err(error("PCS_TRANSFORM_IDENTITY","/transform","native output closure changed; graph unchanged"));
    }Ok(())
}
fn remove_nodes(doc:&mut Value,ids:&BTreeSet<String>)->Result<()> {
    doc["nodes"].as_array_mut().ok_or_else(||invalid("/nodes","array required"))?.retain(|n|!ids.contains(n["id"].as_str().unwrap_or("")));
    for k in ["nodePositions","nodeLabels"]{if let Some(m)=doc.get_mut("presentation").and_then(|p|p.get_mut(k)).and_then(Value::as_object_mut){m.retain(|id,_|!ids.contains(id));}}
    prune(doc)
}
fn references(v:&Value)->Result<Remap<'static>>{
    // Use the shared typed reference grammar rather than recursively replacing
    // arbitrary strings, AST aliases or labels.
    static EMPTY:std::sync::OnceLock<BTreeMap<String,String>>=std::sync::OnceLock::new();
    let empty=EMPTY.get_or_init(BTreeMap::new);
    let mut r=Remap{nodes:empty,params:empty,used_params:BTreeSet::new(),retained:BTreeSet::new()};
    r.input(&mut v.clone())?;Ok(r)
}
fn field_type(doc:&Value,nodes:&[Value],node:&str,port:&str,revisions:&[ResolvedPcsRecipeRevision])->Result<&'static str>{
    let n=nodes.iter().find(|n|n["id"]==node).ok_or_else(||invalid("/extract","missing boundary node"))?;
    let op=n["op"].as_str().unwrap_or("");
    let ty=if op==crate::COMPOSITE_CALL{call_interface(doc,n,revisions)?.outputs.iter().find(|p|p.id==port).map(|p|p.ty.as_str())}else if port=="field"{control_ops::value_field(op).map(|(_,ty)|ty)}else{crate::authoring::authoring_registry().iter().find(|s|s.id==op).and_then(|s|s.outputs.iter().find(|p|p.id==port)).map(|p|p.ty.as_str())};
    ty.filter(|t|t.starts_with("F.")||matches!(*t,"S.shape2"|"S.instances2")).ok_or_else(||invalid("/extract","boundary must expose a Field or Shape"))
}
// An incoming Uniform boundary is an explicitly bound public parameter. Its
// declared default is the extraction-time value ONLY for an unbound instance;
// the live parent reference and the child's retained local control are kept.
struct UniformCut { declaration:Value, source:Value }
fn cut_reference(v:&mut Value,selected:&BTreeSet<String>,before:&CandidatePlan,names:&BTreeMap<String,String>,cuts:&mut BTreeMap<String,UniformCut>,occupied:&mut BTreeSet<String>)->Result<()> {
    let (kind,node,port,component)=match domain_projection::from_value::<Reference>(v.clone(),"/extract/reference")?{
        Reference::Param{..}=>return Ok(()),
        Reference::Input{node_id,port_id,component}=>("input",node_id,port_id,component),
        Reference::Edge{node_id,port_id,component}=>("edge",node_id,port_id,component),
    };
    if selected.contains(&node){return Ok(());}
    let id=format!("p_{}",&sha256(json!(["uniform-cut",kind,node,port]).to_string().as_bytes())[..62]);
    if !cuts.contains_key(&id){
        if !occupied.insert(id.clone()){return Err(invalid("/extract","Uniform boundary ID collision"));}
        let rows=if kind=="input"{"controls"}else{"outputs"};
        let row=before.editor_view[rows].as_array().and_then(|a|a.iter().find(|r|r["nodeId"]==node&&r["portId"]==port)).ok_or_else(||invalid("/extract","incoming reference must resolve to a native Uniform endpoint"))?;
        let quantity=row["quantity"].as_str().filter(|q|!q.is_empty()&&q.is_ascii()).ok_or_else(||invalid("/extract","missing native quantity"))?;
        let quantity=quantity[..1].to_ascii_lowercase()+&quantity[1..];
        let mut declaration=json!({"id":id,"type":row["type"],"quantity":quantity,"visibility":"public","default":row["effective"],"label":format!("{} · {port}",names.get(&node).map(String::as_str).unwrap_or(node.as_str())),"group":"Incoming Uniform"});
        for k in ["unit","min","max"]{if !row[k].is_null(){declaration[k]=row[k].clone();}}
        domain_projection::parameter(declaration.clone(),&BTreeMap::new())?;
        cuts.insert(id.clone(),UniformCut{declaration,source:json!({"kind":kind,"nodeId":node,"portId":port})});
    }
    *v=json!({"kind":"param","paramId":id});if let Some(c)=component{v["component"]=json!(c);}
    Ok(())
}
fn cut_source(v:&mut Value,selected:&BTreeSet<String>,before:&CandidatePlan,names:&BTreeMap<String,String>,cuts:&mut BTreeMap<String,UniformCut>,occupied:&mut BTreeSet<String>)->Result<()> {
    match domain_projection::from_value::<Source>(v.clone(),"/extract/source")?{
        Source::Param{..}|Source::Input{..}|Source::Edge{..}=>cut_reference(v,selected,before,names,cuts,occupied),
        Source::Expr{..}=>{for r in object(&mut v["refs"],"/extract/refs")?.values_mut(){cut_reference(r,selected,before,names,cuts,occupied)?;}Ok(())},
        Source::Components{..}=>{for r in object(&mut v["items"],"/extract/components")?.values_mut(){cut_source(r,selected,before,names,cuts,occupied)?;}Ok(())},
    }
}
// A Uniform output is an alias of the original typed slot, not a sampled value.
fn cut_outgoing(v:&mut Value,call:&str,selected:&BTreeSet<String>,before:&CandidatePlan,exports:&mut BTreeMap<String,Value>,occupied:&mut BTreeSet<String>)->Result<()> {
    match domain_projection::from_value::<Source>(v.clone(),"/extract/outgoing")? {
        Source::Expr{..}=>{for r in object(&mut v["refs"],"/extract/refs")?.values_mut(){cut_outgoing(r,call,selected,before,exports,occupied)?;}},
        Source::Components{..}=>{for r in object(&mut v["items"],"/extract/components")?.values_mut(){cut_outgoing(r,call,selected,before,exports,occupied)?;}},
        Source::Param{..}=>{},
        Source::Input{node_id,port_id,component}|Source::Edge{node_id,port_id,component}=>{
            if !selected.contains(&node_id){return Ok(());}
            let kind=v["kind"].as_str().unwrap();let key=format!("u_{}",&sha256(json!(["uniform-export",kind,node_id,port_id]).to_string().as_bytes())[..62]);
            if !exports.contains_key(&key){
                if !occupied.insert(key.clone()){return Err(invalid("/extract","Uniform export collision"));}
                let rows=if kind=="input"{"controls"}else{"outputs"};
                let row=before.editor_view[rows].as_array().and_then(|a|a.iter().find(|r|r["nodeId"]==node_id&&r["portId"]==port_id)).ok_or_else(||invalid("/extract","missing native Uniform endpoint"))?;
                let q=row["quantity"].as_str().filter(|q|!q.is_empty()&&q.is_ascii()).ok_or_else(||invalid("/extract","missing quantity"))?;
                let mut declaration=json!({"id":key,"type":row["type"],"quantity":q[..1].to_ascii_lowercase()+&q[1..],"source":{"kind":kind,"nodeId":node_id,"portId":port_id}});
                for k in ["unit","default","min","max"]{if !row[k].is_null(){declaration[k]=row[k].clone();}}
                exports.insert(key.clone(),declaration);
            }
            *v=json!({"kind":"edge","nodeId":call,"portId":key});if let Some(c)=component{v["component"]=json!(c);}
        }
    }Ok(())
}
fn uniform_preview(export:&Value,occupied:&mut BTreeSet<String>,nodes:&mut Vec<Value>)->Result<Option<Value>>{
    let (op,ty)=match (export["type"].as_str(),export["quantity"].as_str()){
        (Some("U.float"),Some("scalar"))=>("control.number@1","F.float"),
        (Some("U.float"),Some("coverage"))=>("control.mask@1","F.mask"),
        (Some("U.color3"),Some("linearColor"))=>("control.color@1","F.color3"),
        (Some("U.color4"),Some("linearColor"))=>("control.color4@1","F.color4"),
        (Some("U.vec2"),Some("scalar"))=>("control.vector2@1","F.vec2"),
        (Some("U.vec3"),Some("scalar"))=>("control.vector3@1","F.vec3"),
        _=>return Ok(None),
    };
    let key=id(export)?;let source=diagnostic_node(nodes,occupied,&key,"uniform",op,json!({"value":{"control":{"local":{"kind":"default"},"source":export["source"]}}}),"field")?;
    preview_for_export(&json!({"id":key,"type":ty,"source":source}),occupied,nodes)
}
fn remap_call_uniform(v:&mut Value,call:&str,links:&BTreeMap<String,Value>)->Result<()> {
    match domain_projection::from_value::<Source>(v.clone(),"/expand/uniform")?{
        Source::Expr{..}=>{for r in object(&mut v["refs"],"/expand/refs")?.values_mut(){remap_call_uniform(r,call,links)?;}},
        Source::Components{..}=>{for r in object(&mut v["items"],"/expand/components")?.values_mut(){remap_call_uniform(r,call,links)?;}},
        Source::Edge{node_id,port_id,component} if node_id==call=>{*v=links.get(&port_id).cloned().ok_or_else(||invalid("/expand","unknown Uniform export"))?;if let Some(c)=component{v["component"]=json!(c);}},
        _=>{}
    }Ok(())
}
// Extract may capture a closed, ID-independent upstream branch as an authored
// fallback. The parent keeps its original nodes and live Field connection.
// This is the existing compositeInputs contract, not a sampled field or new ABI.
struct SpatialCut { id:String, declaration:Value, source:Value }
fn retained_node(reference:&str)->Option<&str>{reference.strip_prefix("node:").and_then(|s|s.split_once(':')).map(|(node,_)|node)}
fn collect_fallback(doc:&Value,all:&[Value],node:&str,selected:&BTreeSet<String>,revisions:&[ResolvedPcsRecipeRevision],needed:&mut BTreeSet<String>,active:&mut BTreeSet<String>)->Result<()> {
    if selected.contains(node){return Err(invalid("/extract","fallback depends on selected node; choose a closed dependency cut"));}
    if needed.contains(node){return Ok(());}
    if !active.insert(node.to_owned())||active.len()>256{return Err(invalid("/extract","fallback cycle or budget"));}
    let n=all.iter().find(|n|n["id"]==node).ok_or_else(||invalid("/extract","missing fallback node"))?;
    if !movable_nested(doc,n,revisions,&mut BTreeSet::new(),0)?{return Err(invalid("/extract","fallback contains seeded or unreviewed operation"));}
    // Capture the complete authored upstream closure, including dormant
    // sources. These are copies inside the module's fallback; the parent
    // keeps its original live connection and its original stack. A dormant
    // edge into the selected region is just as non-convex as a live edge.
    let mut parents=BTreeSet::new();
    for input in n["inputs"].as_object().ok_or_else(||invalid("/extract","fallback inputs required"))?.values(){
        parents.extend(references(input)?.retained);
    }
    if let Some(stacks)=n.get("fieldFallbacks"){
        for stack in stacks.as_object().ok_or_else(||invalid("/extract","invalid retained stack map"))?.values(){
            for edge in stack.as_array().ok_or_else(||invalid("/extract","invalid retained stack"))?{
                parents.extend(references(edge)?.retained);
            }
        }
    }
    for r in &parents{if let Some(parent)=retained_node(r){collect_fallback(doc,all,parent,selected,revisions,needed,active)?;}}
    active.remove(node);needed.insert(node.to_owned());Ok(())
}
fn spatial_cuts(doc:&Value,all:&[Value],selected:&BTreeSet<String>,revisions:&[ResolvedPcsRecipeRevision])->Result<(Vec<SpatialCut>,BTreeSet<String>)>{
    let mut cuts=Vec::new();let mut fallback=BTreeSet::new();let mut ids=BTreeSet::new();
    for n in all.iter().filter(|n|selected.contains(n["id"].as_str().unwrap_or(""))){
        let target=id(n)?;let op=n["op"].as_str().unwrap_or("");
        for (port,v) in n["inputs"].as_object().ok_or_else(||invalid("/extract","inputs required"))?{
            let Some(from)=v["node"].as_str().filter(|id|!selected.contains(*id)) else{continue};
            // The original target retains its complete edge (including conversion
            // and local fallback) in the child. The external call only receives
            // the active edge, with the same conversion if required. The native
            // authoring lowering validates both before composite substitution.
            let from_port=v["port"].as_str().ok_or_else(||invalid("/extract","missing field source port"))?;
            let ty=field_type(doc,all,from,from_port,revisions)?;
            let target_ty=if op==crate::COMPOSITE_CALL{call_interface(doc,n,revisions)?.inputs.iter().find(|p|p.id==*port).map(|p|p.ty.as_str())}else{crate::registry::signature(op).and_then(|s|s.inputs.iter().find(|p|p.id==*port)).map(|p|p.ty.as_str())};
            let target_ty=target_ty.ok_or_else(||invalid("/extract","missing target type"))?;
            let conversion=v.get("conversion").map(|c|domain_projection::from_value::<crate::authoring::Conversion>(c.clone(),"/extract/conversion")).transpose()?;
            if !crate::authoring::connection_valid(ty,target_ty,conversion.as_ref()){return Err(invalid("/extract","incompatible typed spatial cut"));}
            if cuts.len()>=16{return Err(invalid("/extract","spatial input limit"));}
            let id=format!("f_{}",&sha256(json!(["spatial-cut",target,port]).to_string().as_bytes())[..62]);
            if !ids.insert(id.clone()){return Err(invalid("/extract","spatial cut ID collision"));}
            collect_fallback(doc,all,from,selected,revisions,&mut fallback,&mut BTreeSet::new())?;
            let mut source=v.clone();object(&mut source,"/extract/edge")?.remove("local");
            cuts.push(SpatialCut{id:id.clone(),declaration:json!({"id":id,"type":target_ty,"target":{"node":target,"port":port}}),source});
        }
    }
    Ok((cuts,fallback))
}
// A module selected in the middle of a graph may have only raw exports.
// Its independent preview must still be a real ordinary Texture Output.
// Only exact, non-ambiguous field encodings are admitted here.
// Use the very same native operator IDs as the existing PCS branch preview.
// Generated diagnostics are ordinary editable child nodes; the exported Field
// keeps its original type and source. No extra outputs enter the parent.
fn diagnostic_node(nodes:&mut Vec<Value>,occupied:&mut BTreeSet<String>,export:&str,role:&str,op:&str,inputs:Value,port:&str)->Result<Value>{
    let id=format!("v_{}",&sha256(json!(["module-preview",export,role]).to_string().as_bytes())[..62]);
    if !occupied.insert(id.clone()){return Err(invalid("/extract","preview node ID collision"));}
    nodes.push(json!({"id":id,"op":op,"inputs":inputs}));
    Ok(json!({"node":id,"port":port}))
}
fn preview_for_export(export:&Value,occupied:&mut BTreeSet<String>,nodes:&mut Vec<Value>)->Result<Option<Value>>{
    let export_id=id(export)?;
    let mut source=export["source"].clone();
    let mut ty=export["type"].as_str().unwrap_or("");
    if ty=="S.instances2"{source=diagnostic_node(nodes,occupied,&export_id,"instances","instance.toShape@1",json!({"instances":source}),"shape")?;ty="S.shape2";}
    if ty=="S.shape2"{source=diagnostic_node(nodes,occupied,&export_id,"coverage","shape2.coverage@1",json!({"shape":source}),"mask")?;ty="F.mask";}
    if ty=="F.sdf2"{source=diagnostic_node(nodes,occupied,&export_id,"distance","sdf.mask@1",json!({"sdf":source,"featherMm":{"control":{"local":{"kind":"literal","value":0}}}}),"mask")?;ty="F.mask";}
    if ty=="F.height"{source=diagnostic_node(nodes,occupied,&export_id,"normal","height.normal@1",json!({"height":source}),"out")?;ty="F.normalTS";}
    if ty=="F.id"{source=diagnostic_node(nodes,occupied,&export_id,"id","instance.visualize@1",json!({"id":source}),"out")?;ty="F.float";}
    if ty=="F.vec2"{
        let u=diagnostic_node(nodes,occupied,&export_id,"split","coord.split@1",json!({"uv":source}),"u")?;
        let v=json!({"node":u["node"],"port":"v"});
        let zero=diagnostic_node(nodes,occupied,&export_id,"zero","field.constant.float@1",json!({"value":{"control":{"local":{"kind":"literal","value":0}}}}),"out")?;
        source=diagnostic_node(nodes,occupied,&export_id,"pack","channel.packData@1",json!({"r":u,"g":v,"b":zero}),"out")?;ty="F.vec3";
    }
    let (semantic,encoding)=match ty{
        "F.float"=>("data","data8.r"),"F.mask"=>("mask","data8.r"),"F.color3"=>("color","srgb8.rgb"),"F.color4"=>("colorAlpha","srgb8.rgba"),
        "F.vec3"=>("packedData","data8.rgb"),"F.normalTS"=>("normalTS","normal8.rgb"),_=>return Ok(None),
    };
    let key=format!("o_{}",&sha256(json!(["module-preview",export_id]).to_string().as_bytes())[..62]);
    if !occupied.insert(key.clone()){return Err(invalid("/extract","preview output ID collision"));}
    Ok(Some(json!({"id":key,"semantic":semantic,"encoding":encoding,"source":source})))
}
// A parent module can forward its own raw exports through the extracted call.
// Share the exact same export for ordinary graph consumers and public exports.
fn cut_field_export(link:&mut Value,call:&str,selected:&BTreeSet<String>,interface_context:&Value,nodes:&[Value],revisions:&[ResolvedPcsRecipeRevision],map:&mut BTreeMap<(String,String),String>,exports:&mut Vec<Value>,occupied:&mut BTreeSet<String>)->Result<()> {
    let Some(from)=link["node"].as_str().filter(|id|selected.contains(*id)).map(str::to_owned) else{return Ok(());};
    let port=link["port"].as_str().ok_or_else(||invalid("/extract","missing field port"))?.to_owned();
    let key=(from.clone(),port.clone());
    let export=if let Some(id)=map.get(&key){id.clone()}else{
        let ty=field_type(interface_context,nodes,&from,&port,revisions)?;
        let id=format!("e_{}",&sha256(format!("{from}/{port}").as_bytes())[..62]);
        if !occupied.insert(id.clone()){return Err(invalid("/extract","export ID collision"));}
        exports.push(json!({"id":id,"type":ty,"source":{"node":from,"port":port}}));map.insert(key,id.clone());id
    };
    link["node"]=json!(call);link["port"]=json!(export);Ok(())
}
// Forward a public parent input only through a compatible new child Field
// input with a live fallback in the parent. Never turn a parent input into a
// frozen snapshot, or capture a different exposed input in a cloned branch.
fn forward_parent_inputs(doc:&mut Value,call:&str,selected:&BTreeSet<String>,fallback:&BTreeSet<String>,spatial:&[SpatialCut])->Result<()> {
    if let Some(rows)=doc.get_mut("compositeInputs").and_then(Value::as_array_mut){
        for row in rows {
            let target=row["target"]["node"].as_str().ok_or_else(||invalid("/extract","missing parent input target"))?;
            if fallback.contains(target){return Err(invalid("/extract","cannot clone a parent public input target into fallback"));}
            if !selected.contains(target){continue;}
            let cut=spatial.iter().find(|c|c.declaration["target"]==row["target"]&&c.declaration["type"]==row["type"])
                .ok_or_else(||invalid("/extract","parent input must retain an exact incoming Field boundary"))?;
            row["target"]=json!({"node":call,"port":format!("f.{}",cut.id)});
        }
    }
    Ok(())
}
// Strict root output proof alone does not cover an unused raw export or a
// parent input's authored fallback. Build independent transient diagnostic
// output plans for these branches, without changing the saved document or
// claiming equivalence from sampled/encoded pixels. The existing structural
// proof hashes the complete native dependency chain (including physical inputs).
fn interface_proof_document(raw:&str,direction:&str)->Result<Option<Value>>{
    let mut doc:Value=parse(raw)?;
    let key=if direction=="input"{"compositeInputs"}else{"compositeExports"};
    let Some(rows)=doc.get(key).and_then(Value::as_array).cloned()else{return Ok(None);};
    if rows.is_empty(){return Ok(None);}
    let mut occupied=BTreeSet::new();
    for k in ["nodes","parameters","outputs"]{for row in doc[k].as_array().ok_or_else(||invalid("/transform","array required"))?{occupied.insert(id(row)?);}}
    let mut nodes=doc["nodes"].as_array().ok_or_else(||invalid("/transform","nodes required"))?.clone();
    let mut outputs=Vec::new();
    for row in rows {
        let port=id(&row)?;
        let mut source=if direction=="input"{
            let target=&row["target"];
            nodes.iter().find(|n|n["id"]==target["node"]).and_then(|n|target["port"].as_str().and_then(|p|n["inputs"].get(p))).cloned().ok_or_else(||invalid("/transform","parent input fallback missing"))?
        }else{row["source"].clone()};
        object(&mut source,"/transform/interface source")?.remove("local");
        let export=json!({"id":format!("i_{}",&sha256(json!([direction,port]).to_string().as_bytes())[..62]),"type":row["type"],"source":source});
        let preview=preview_for_export(&export,&mut occupied,&mut nodes)?.ok_or_else(||invalid("/transform","parent interface proof has no exact diagnostic route"))?;
        outputs.push(preview);
    }
    doc["nodes"]=json!(nodes);doc["outputs"]=json!(outputs);
    // Only the transient proof replaces root texture outputs; remove the raw
    // declarations to avoid doubling the public output count. Input targets
    // and their fallback declarations remain fully validated by the planner.
    doc.as_object_mut().unwrap().remove("compositeExports");doc.as_object_mut().unwrap().remove("compositeUniformExports");
    Ok(Some(doc))
}
fn interface_identity(doc:&Value,key:&str)->Result<BTreeMap<String,Value>>{
    let mut result=BTreeMap::new();
    if let Some(rows)=doc.get(key).and_then(Value::as_array){for row in rows{if result.insert(id(row)?,row["type"].clone()).is_some(){return Err(invalid("/transform","duplicate interface ID"));}}}
    Ok(result)
}
pub(super) fn prove_parent_interface(before:&str,after:&str,context:&Instance,reference:&ResourceRef,old_revisions:&[ResolvedPcsRecipeRevision],new_revisions:&[ResolvedPcsRecipeRevision])->Result<()> {
    let a:Value=parse(before)?;let b:Value=parse(after)?;
    for (direction,key) in [("input","compositeInputs"),("export","compositeExports")] {
        if interface_identity(&a,key)?!=interface_identity(&b,key)?{return Err(error("PCS_TRANSFORM_IDENTITY","/transform/interface","parent public interface changed"));}
        if let Some(left)=interface_proof_document(before,direction)?{
            let right=interface_proof_document(after,direction)?.ok_or_else(||invalid("/transform","parent interface proof missing"))?;
            let mut proof_context=context.clone();proof_context.bake.outputs=left["outputs"].as_array().unwrap().iter().map(id).collect::<Result<Vec<_>>>()?;
            let old=prepare_recipe_candidate_with_revisions(&left.to_string(),&proof_context,reference,old_revisions)?;
            let new=prepare_recipe_candidate_with_revisions(&right.to_string(),&proof_context,reference,new_revisions)?;
            prove_outputs(&old.plan,&new.plan)?;
        }
    }
    Ok(())
}
// A Value's explicit Field port remains the exact existing spatial cut.
// Arithmetic Uniform results instead cross the existing typed Uniform
// interface. Generate a live Value adapter on the consumer side, not a
// sampled literal and not a new authored operator or interface schema.
// Share the adapter for fan-out; retain each consumer's own local fallback.
fn normalize_value_broadcast_cuts(doc:&mut Value,selected:&mut BTreeSet<String>,call:&str,before:&CandidatePlan)->Result<()> {
    let source_ops=doc["nodes"].as_array().ok_or_else(||invalid("/extract","nodes required"))?.iter()
        .filter_map(|n|Some((n["id"].as_str()?.to_owned(),n["op"].as_str()?.to_owned()))).collect::<BTreeMap<_,_>>();
    let mut bridges=BTreeMap::<(String,String,bool),(String,&'static str)>::new();
    for n in doc["nodes"].as_array_mut().unwrap(){
        let target=id(n)?;let op=n["op"].as_str().unwrap_or("").to_owned();
        let inside=selected.contains(&target);
        for (port,link) in object(&mut n["inputs"],"/extract/inputs")?{
            let Some(from)=link["node"].as_str().map(str::to_owned)else{continue;};
            if selected.contains(&from)==inside{continue;}
            let Some(source_port)=link["port"].as_str().map(str::to_owned)else{continue;};
            let Some(source_op)=source_ops.get(&from)else{continue;};
            let Some(source)=before.editor_view["outputs"].as_array().and_then(|rows|rows.iter().find(|r|r["nodeId"]==from&&r["portId"]==source_port))else{continue;};
            let ty=crate::registry::signature(&op).and_then(|s|s.inputs.iter().find(|p|p.id==*port)).map(|p|p.ty.as_str()).ok_or_else(||invalid("/extract","Uniform broadcast target required"))?;
            let target_desc=recipe_candidate::broadcast_descriptor(&op,port,ty,"/extract/broadcast")?;
            if source["type"].as_str()!=Some(generator_adapter::storage_type(target_desc.storage))||!source["quantity"].as_str().is_some_and(|q|q.eq_ignore_ascii_case(&format!("{:?}",target_desc.quantity)))||link.get("conversion").is_some(){return Err(invalid("/extract","incompatible typed Uniform broadcast cut"));}
            if control_ops::value_field(source_op).is_some_and(|(_,field)|field==ty){
                link["port"]=json!("field");continue;
            }
            // Exactly the same three native local Field kinds as ordinary
            // broadcast admission; no inferred cast, unit change or clamp.
            let value_op=match ty{"F.float"=>"control.number@1","F.color3"=>"control.color@1","F.mask"=>"control.mask@1",_=>return Err(invalid("/extract","no exact Value bridge"))};
            let (bridge,existing_op)=bridges.entry((from.clone(),source_port.clone(),inside)).or_insert_with(||{
                let key=if source_op.starts_with("control.")&&source_port=="out"{json!(["uniform-broadcast-cut",call,from,inside])}else{json!(["uniform-broadcast-cut",call,from,source_port,inside])};
                (format!("b_{}",&sha256(key.to_string().as_bytes())[..62]),value_op)
            });
            if *existing_op!=value_op{return Err(invalid("/extract","conflicting typed broadcast bridge"));}
            link["node"]=json!(bridge);link["port"]=json!("field");
        }
    }
    // A declared Output consuming a selected module Uniform must remain live
    // when the call is expanded or extracted. Reuse the consumer-side bridge.
    for row in doc["outputs"].as_array_mut().ok_or_else(||invalid("/transform","outputs required"))? {
        let link=&row["source"];
        let Some(from)=link["node"].as_str().map(str::to_owned) else{continue;};
        if !selected.contains(&from)||source_ops.get(&from).map(String::as_str)!=Some(crate::COMPOSITE_CALL){continue;}
        let Some(port)=link["port"].as_str().map(str::to_owned) else{continue;};
        let Some(source)=before.editor_view["outputs"].as_array().and_then(|rows|rows.iter().find(|r|r["nodeId"]==from&&r["portId"]==port)) else{continue;};
        let op=match source["type"].as_str(){Some("U.float")=>"control.number@1",Some("U.color3")=>"control.color@1",_=>return Err(invalid("/transform","unsupported Uniform Output"))};
        let (bridge,existing)=bridges.entry((from.clone(),port.clone(),false)).or_insert_with(||(format!("b_{}",&sha256(json!(["uniform-broadcast-cut",call,from,port,false]).to_string().as_bytes())[..62]),op));
        if *existing!=op{return Err(invalid("/transform","conflicting Output bridge"));}
        row["source"]=json!({"node":bridge,"port":"field"});
    }
    for ((source,source_port,inside),(bridge,op)) in bridges{
        if bridge==call||selected.contains(&bridge){return Err(invalid("/extract","broadcast bridge identity collision"));}
        let position=doc["presentation"]["nodePositions"][&source].as_array().and_then(|p|Some([p.first()?.as_f64()?,p.get(1)?.as_f64()?])).unwrap_or([0.,0.]);
        let position=[(position[0]+220.).min(10_000_000.),position[1]];
        insert_node(doc,&bridge,json!({"id":bridge,"op":op,"inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"edge","nodeId":source,"portId":source_port}}}}}),position)?;
        if inside{selected.insert(bridge);}
    }
    Ok(())
}
pub(super) fn extract(doc:&mut Value,ids:&[String],module_id:&str,name:&str,call:&str,position:[f64;2],revisions:&[ResolvedPcsRecipeRevision],before:&CandidatePlan)->Result<(Value,ResolvedPcsRecipeRevision)> {
    let mut selected=ids.iter().cloned().collect::<BTreeSet<_>>();
    if selected.is_empty()||selected.len()!=ids.len()||selected.contains(call)||doc["id"].as_str()==Some(module_id)||name.trim()!=name||name.is_empty()||name.chars().count()>160||name.chars().any(char::is_control){return Err(invalid("/extract","invalid extraction request"));}
    normalize_value_broadcast_cuts(doc,&mut selected,call,before)?;
    let all=doc["nodes"].as_array().ok_or_else(||invalid("/nodes","array required"))?.clone();
    let mut nodes=all.iter().filter(|n|selected.contains(n["id"].as_str().unwrap_or(""))).cloned().collect::<Vec<_>>();
    if nodes.len()!=selected.len(){return Err(invalid("/extract","unknown selected node"));}
    let mut seen=BTreeSet::new();for n in &nodes{if !movable_nested(doc,n,revisions,&mut seen,0)?{return Err(invalid("/extract","selection contains unreviewed or seeded operation"));}}
    for n in &nodes{if let Some(stacks)=n.get("fieldFallbacks").and_then(Value::as_object){for stack in stacks.values(){for edge in stack.as_array().ok_or_else(||invalid("/extract","invalid retained stack"))?{
        if !edge["node"].as_str().is_some_and(|id|selected.contains(id)){return Err(invalid("/extract","include retained Field sources in the selection"));}
    }}}}
    let (spatial,fallback)=spatial_cuts(doc,&all,&selected,revisions)?;
    forward_parent_inputs(doc,call,&selected,&fallback,&spatial)?;
    let scope=selected.union(&fallback).cloned().collect::<BTreeSet<_>>();
    nodes=all.iter().filter(|n|scope.contains(n["id"].as_str().unwrap_or(""))).cloned().collect();
    let source_dependencies=doc["dependencies"].clone();let interface_context=json!({"dependencies":source_dependencies});let mut module_dependencies=serde_json::Map::new();
    let names=all.iter().map(|n|{let key=id(n)?;let label=doc["presentation"]["nodeLabels"][key.as_str()].as_str().or_else(||n["op"].as_str()).unwrap_or(key.as_str()).chars().take(120).collect::<String>();Ok((key,label))}).collect::<Result<BTreeMap<_,_>>>()?;
    let mut used=BTreeSet::new();let mut cuts=BTreeMap::new();let mut occupied_cut_ids=BTreeSet::new();
    for k in ["nodes","parameters","outputs"]{for row in doc[k].as_array().ok_or_else(||invalid("/extract","array required"))?{occupied_cut_ids.insert(id(row)?);}}
    occupied_cut_ids.insert(call.to_owned());
    for n in &mut nodes{let original=selected.contains(n["id"].as_str().unwrap_or(""));for v in object(&mut n["inputs"],"/inputs")?.values_mut(){
        // Selected nodes still observe the original parent Uniform source, even
        // if a copy of that same source was captured for a Field fallback.
        if original{if let Some(source)=v.get_mut("control").and_then(|c|c.get_mut("source")){cut_source(source,&selected,before,&names,&mut cuts,&mut occupied_cut_ids)?;}}
        let r=references(v)?;used.extend(r.used_params);
        for retained in &r.retained{if let Some(dep)=retained.strip_prefix("dependency:"){
            let pin=source_dependencies.get(dep).ok_or_else(||invalid("/extract","missing exact pin"))?;module_dependencies.insert(dep.to_owned(),pin.clone());
        }else if retained.strip_prefix("node:").and_then(|s|s.split_once(':')).is_some_and(|(id,_)|!scope.contains(id)){return Err(invalid("/extract","unresolved captured fallback reference"));}}
    }}
    let mut params=doc["parameters"].as_array().ok_or_else(||invalid("/parameters","array required"))?.iter().filter(|p|used.contains(p["id"].as_str().unwrap_or(""))).cloned().collect::<Vec<_>>();
    for p in &mut params{p["visibility"]=json!("public");}
    params.extend(cuts.values().map(|c|c.declaration.clone()));
    let mut outputs=Vec::new();
    for o in doc["outputs"].as_array_mut().ok_or_else(||invalid("/outputs","array required"))?{
        if selected.contains(o["source"]["node"].as_str().unwrap_or("")){
            outputs.push(o.clone());let port=o["id"].clone();o["source"]=json!({"node":call,"port":port});
        }
    }
    let mut exports=Vec::new();let mut uniform_exports=BTreeMap::new();let mut map=BTreeMap::<(String,String),String>::new();
    let mut occupied=outputs.iter().map(id).collect::<Result<BTreeSet<_>>>()?;occupied.extend(scope.iter().cloned());occupied.extend(params.iter().map(id).collect::<Result<BTreeSet<_>>>()?);
    for n in doc["nodes"].as_array_mut().unwrap(){if selected.contains(n["id"].as_str().unwrap_or("")){continue;}
        for v in object(&mut n["inputs"],"/inputs")?.values_mut(){
            if v.get("control").is_some(){if let Some(source)=v["control"].get_mut("source"){cut_outgoing(source,call,&selected,before,&mut uniform_exports,&mut occupied)?;}continue;}
            cut_field_export(v,call,&selected,&interface_context,&nodes,revisions,&mut map,&mut exports,&mut occupied)?;
        }
        if let Some(stacks)=n.get_mut("fieldFallbacks"){for stack in object(stacks,"/fieldFallbacks")?.values_mut(){for edge in stack.as_array_mut().ok_or_else(||invalid("/extract","stack required"))?{
            cut_field_export(edge,call,&selected,&interface_context,&nodes,revisions,&mut map,&mut exports,&mut occupied)?;
        }}}
    }
    if let Some(rows)=doc.get_mut("compositeExports").and_then(Value::as_array_mut){
        for row in rows{cut_field_export(&mut row["source"],call,&selected,&interface_context,&nodes,revisions,&mut map,&mut exports,&mut occupied)?;}
    }
    if let Some(rows)=doc.get_mut("compositeUniformExports").and_then(Value::as_array_mut){for row in rows{cut_outgoing(&mut row["source"],call,&selected,before,&mut uniform_exports,&mut occupied)?;}}
    if outputs.is_empty(){
        for export in &exports{if let Some(preview)=preview_for_export(export,&mut occupied,&mut nodes)?{outputs.push(preview);break;}}
        if outputs.is_empty(){for export in uniform_exports.values(){if let Some(preview)=uniform_preview(export,&mut occupied,&mut nodes)?{outputs.push(preview);break;}}}
        if outputs.is_empty(){return Err(invalid("/extract","selection must expose an exact diagnostic-compatible output"));}
    }
    if outputs.len()+exports.len()+uniform_exports.len()>16{return Err(invalid("/extract","combined module output limit"));}
    let mut module=json!({"schema":RECIPE_CANDIDATE_SCHEMA,"domain":"texture2d","id":module_id,"tile":doc["tile"],"parameters":params,"dependencies":module_dependencies,"nodes":nodes,"outputs":outputs});
    if !spatial.is_empty(){module["compositeInputs"]=json!(spatial.iter().map(|c|c.declaration.clone()).collect::<Vec<_>>());}
    if !exports.is_empty(){module["compositeExports"]=json!(exports);}
    if !uniform_exports.is_empty(){module["compositeUniformExports"]=json!(uniform_exports.into_values().collect::<Vec<_>>());}
    let record=json!({"schema":"rw.texture.recipeRevision/1","name":name,"recipe":module});
    let text=record.to_string();let key=sha256(text.as_bytes());let revision=ResolvedPcsRecipeRevision::from_record(&key,&text)?;
    let dep=install_pin(doc,&key)?;
    let mut inputs=json!({"recipe":{"dependency":dep}});
    for p in &params{let id=p["id"].as_str().unwrap();let source=cuts.get(id).map(|c|c.source.clone()).unwrap_or_else(||json!({"kind":"param","paramId":id}));inputs[format!("p.{id}")]=json!({"control":{"local":{"kind":"default"},"source":source}});}
    for cut in &spatial{inputs[format!("f.{}",cut.id)]=cut.source.clone();}
    let mut positions=serde_json::Map::new();let mut labels=serde_json::Map::new();
    for (i,n) in nodes.iter().enumerate(){let id=n["id"].as_str().unwrap();positions.insert(id.into(),doc["presentation"]["nodePositions"].get(id).cloned().unwrap_or_else(||json!([i as f64*220.,0.])));if let Some(label)=doc["presentation"]["nodeLabels"].get(id){labels.insert(id.into(),label.clone());}}
    module["presentation"]=json!({"name":name,"nodePositions":positions,"nodeLabels":labels});
    // Insert first so pruning retains the new pin. No parent commit until the
    // exact persisted record is read back and a fresh proposal is admitted.
    insert_node(doc,call,json!({"id":call,"op":crate::COMPOSITE_CALL,"inputs":inputs}),position)?;
    remove_nodes(doc,&selected)?;
    Ok((module,revision))
}
fn remap_link(v:&mut Value,map:&BTreeMap<String,String>)->Result<()> {
    let old=v["node"].as_str().ok_or_else(||invalid("/expand","missing source"))?;
    v["node"]=json!(map.get(old).ok_or_else(||invalid("/expand","unresolved child source"))?);Ok(())
}
fn replace_link(v:&mut Value,call:&str,links:&BTreeMap<String,Value>)->Result<()> {
    if v["node"]!=call{return Ok(());}
    let link=links.get(v["port"].as_str().unwrap_or("")).ok_or_else(||invalid("/expand","unknown module output"))?;
    if v.get("conversion").is_some()&&link.get("conversion").is_some(){return Err(invalid("/expand","two conversion stages require explicit nodes"));}
    v["node"]=link["node"].clone();v["port"]=link["port"].clone();
    if let Some(c)=link.get("conversion"){v["conversion"]=c.clone();}Ok(())
}
// Preserve live module controls as ordinary typed Value nodes whenever their
// descriptor can be represented exactly by an existing identity operator.
// Exact authored bounds are carried by the identity Value node descriptor.
// Unrepresentable storage/quantity combinations remain explicit failures.
struct ExpandedControl { port:String, node:String, op:String, record:Value, label:String, descriptor:Option<Value> }
fn expanded_control(call:&str,port:&str,parameter:&Value,record:&Value,descriptor:&Descriptor)->Result<ExpandedControl>{
    let (op,target)=control_ops::CONTROL_OP_IDS.iter().filter_map(|op|{
        let inputs=control_ops::input_descriptors(op);
        if inputs.len()!=1||inputs[0].0!="value"{return None;}
        let d=&inputs[0].1;
        // Only identity operators: the output aliases the same typed input.
        if !matches!(*op,"control.number@1"|"control.length@1"|"control.angle@1"|"control.integer@1"|"control.boolean@1"|"control.vector2@1"|"control.vector3@1"|"control.color@1"|"control.color4@1"|"control.mask@1"){return None;}
        (d.storage==descriptor.storage&&d.quantity==descriptor.quantity).then(||((*op).to_owned(),(*d).clone()))
    }).next().ok_or_else(||invalid("/expand","live or observed public input has no exact Value node descriptor"))?;
    let record=if record.is_null(){json!({"control":{"local":{"kind":"default"}}})}else{record.clone()};
    let _:ControlRecord=domain_projection::from_value(record.clone(),"/expand/control")?;
    let authored_descriptor=if target.min!=descriptor.min||target.max!=descriptor.max||target.default!=descriptor.default {
        let mut d=json!({"default":descriptor.default.clone().ok_or_else(||invalid("/expand","module default missing"))?});
        if let Some(v)=&descriptor.min{d["min"]=v.clone();}
        if let Some(v)=&descriptor.max{d["max"]=v.clone();}
        Some(d)
    }else{None};
    let node=format!("a_{}",&sha256(format!("/{call}/public-input/{port}").as_bytes())[..62]);
    let label=parameter["label"].as_str().or_else(||parameter["id"].as_str()).unwrap_or("Module input").to_owned();
    Ok(ExpandedControl{port:port.to_owned(),node,op,record,label,descriptor:authored_descriptor})
}
// Change typed reference positions only, preserving AST aliases, expressions
// and component selectors. No textual replacement of arbitrary authored data.
fn rewrite_expand_reference(v:&mut Value,call:&str,inputs:&BTreeMap<String,String>,params:&BTreeMap<String,String>)->Result<()> {
    let reference:Reference=domain_projection::from_value(v.clone(),"/expand/reference")?;
    match reference {
        Reference::Param{param_id,component}=>if let Some(node)=params.get(&param_id){
            *v=json!({"kind":"edge","nodeId":node,"portId":"out"});if let Some(c)=component{v["component"]=json!(c);}
        },
        Reference::Input{node_id,port_id,component} if node_id==call=>{
            let node=inputs.get(&port_id).ok_or_else(||invalid("/expand","unmapped observed instance input"))?;
            *v=json!({"kind":"input","nodeId":node,"portId":"value"});if let Some(c)=component{v["component"]=json!(c);}
        },
        Reference::Edge{node_id,..} if node_id==call=>return Err(invalid("/expand","external Uniform output reference to instance")),
        _=>{}
    }Ok(())
}
fn rewrite_expand_source(v:&mut Value,call:&str,inputs:&BTreeMap<String,String>,params:&BTreeMap<String,String>)->Result<()> {
    match domain_projection::from_value::<Source>(v.clone(),"/expand/source")? {
        Source::Param{..}|Source::Input{..}|Source::Edge{..}=>rewrite_expand_reference(v,call,inputs,params),
        Source::Expr{..}=>{for r in object(&mut v["refs"],"/expand/refs")?.values_mut(){rewrite_expand_reference(r,call,inputs,params)?;}Ok(())},
        Source::Components{..}=>{for r in object(&mut v["items"],"/expand/components")?.values_mut(){rewrite_expand_source(r,call,inputs,params)?;}Ok(())},
    }
}
fn rewrite_expand_control(v:&mut Value,call:&str,inputs:&BTreeMap<String,String>,params:&BTreeMap<String,String>)->Result<()> {
    if let Some(s)=v.get_mut("control").and_then(|c|c.get_mut("source")){rewrite_expand_source(s,call,inputs,params)?;}Ok(())
}
pub(super) fn expand(doc:&mut Value,call:&str,revisions:&[ResolvedPcsRecipeRevision],before:&CandidatePlan)->Result<()> {
    // Normalize only links crossing this instance. Existing Uniform-reference
    // remapping then retains either an exported input or an output alias.
    let mut cut=BTreeSet::from([call.to_owned()]);
    normalize_value_broadcast_cuts(doc,&mut cut,call,before)?;
    let (n,revision)=find_call(doc,call,revisions)?;

    let child:Value=parse(revision.recipe_json())?;
    let nodes=child["nodes"].as_array().ok_or_else(||invalid("/expand","nodes required"))?;
    // An override on a call is not a replacement of the child's authored
    // fallback. Transfer it as the active edge and prepend its own retained
    // layers, followed by the child's original edge and existing layers.
    let mut incoming=BTreeMap::<(String,String),(Value,Vec<Value>)>::new();
    let mut field_targets=BTreeMap::<String,(String,String)>::new();
    if let Some(rows)=child.get("compositeInputs").and_then(Value::as_array){for row in rows {
        let port=format!("f.{}",id(row)?);
        let target=(row["target"]["node"].as_str().ok_or_else(||invalid("/expand","missing field target"))?.to_owned(),row["target"]["port"].as_str().ok_or_else(||invalid("/expand","missing field port"))?.to_owned());
        field_targets.insert(port.clone(),target.clone());
        if let Some(active)=n["inputs"].get(&port){
            let stack=n["fieldFallbacks"].get(&port).and_then(Value::as_array).cloned().unwrap_or_default();
            if incoming.insert(target,(active.clone(),stack)).is_some(){return Err(invalid("/expand","duplicate field target"));}
        }
    }}
    if n["inputs"].as_object().ok_or_else(||invalid("/expand","invalid call inputs"))?.keys().any(|k|k.starts_with("f.")&&!field_targets.contains_key(k)){return Err(invalid("/expand","unknown field input"));}
    let mut seen=BTreeSet::new();
    for node in nodes{if node["op"]==crate::COMPOSITE_CALL{if !movable_nested(&child,node,revisions,&mut seen,0)?{return Err(invalid("/expand","nested seeded or unreviewed operation"));}}else if !movable(node["op"].as_str().unwrap_or(""),true){return Err(invalid("/expand","unreviewed operation"));}}
    let selected=BTreeSet::from([call.to_owned()]);
    let map=nodes.iter().map(|n|{let old=id(n)?;let new=format!("c_{}",&sha256(format!("/{call}/{old}").as_bytes())[..62]);Ok((old,new))}).collect::<Result<BTreeMap<_,_>>>()?;
    // Preserve public parent inputs forwarded to the expanded child. The
    // current parent edge is still the target's active fallback for outer calls.
    if let Some(rows)=doc.get_mut("compositeInputs").and_then(Value::as_array_mut){for row in rows {
        if row["target"]["node"]!=call{continue;}
        let port=row["target"]["port"].as_str().ok_or_else(||invalid("/expand","missing parent port"))?;
        let (target,target_port)=field_targets.get(port).ok_or_else(||invalid("/expand","unknown forwarded field"))?;
        if !incoming.contains_key(&(target.clone(),target_port.clone())){return Err(invalid("/expand","forwarded field requires its active authored fallback"));}
        row["target"]=json!({"node":map.get(target).ok_or_else(||invalid("/expand","unmapped parent input target"))?,"port":target_port});
    }}
    let mut params=BTreeMap::new();let mut declarations=Vec::new();
    let mut aliases=Vec::new();let mut alias_params=BTreeMap::new();let mut alias_inputs=BTreeMap::new();
    let mut observed=BTreeSet::new();let prefix=format!("node:{call}:");
    for node in doc["nodes"].as_array().ok_or_else(||invalid("/expand","nodes required"))?{
        for v in node["inputs"].as_object().ok_or_else(||invalid("/expand","inputs required"))?.values(){
            if v.get("control").is_some(){for r in references(v)?.retained{
                if let Some(port)=r.strip_prefix(prefix.as_str()){observed.insert(port.to_owned());}
            }}
        }
    }
    if let Some(rows)=doc.get("compositeUniformExports").and_then(Value::as_array){for row in rows{if row["source"]["kind"]=="input"&&row["source"]["nodeId"]==call{if let Some(port)=row["source"]["portId"].as_str(){observed.insert(port.to_owned());}}}}
    for p in child["parameters"].as_array().ok_or_else(||invalid("/expand","parameters required"))?{
        let old=id(p)?;let new=format!("p_{}",&sha256(format!("/{call}/parameter/{old}").as_bytes())[..62]);
        let mut decl=p.clone();decl["id"]=json!(new);decl["visibility"]=json!("internal");
        if p["visibility"]=="public"{
            let port=format!("p.{old}");let record=&n["inputs"][port.as_str()];let c=&record["control"];
            if c.get("source").is_some()||observed.contains(&port){
                let descriptor=revision.public_descriptor(&old)?;
                let alias=expanded_control(call,&port,p,record,&descriptor)?;
                alias_params.insert(old,alias.node.clone());alias_inputs.insert(alias.port.clone(),alias.node.clone());aliases.push(alias);continue;
            }
            // Omitted public inputs use the exact revision default.
            if !record.is_null(){match c["local"]["kind"].as_str(){Some("default")=>{},Some("literal")=>decl["default"]=c["local"]["value"].clone(),_=>return Err(invalid("/expand","invalid public control"))}}
        }
        if ["nodes","parameters","outputs"].iter().any(|k|doc[*k].as_array().is_some_and(|a|a.iter().any(|n|n["id"]==new))){return Err(invalid("/expand","parameter identity collision"));}
        params.insert(old,new);declarations.push(decl);
    }
    let mut uniform_links=BTreeMap::new();
    if let Some(rows)=child.get("compositeUniformExports").and_then(Value::as_array){for row in rows{
        let mut source=row["source"].clone();let old=source["nodeId"].as_str().ok_or_else(||invalid("/expand","missing Uniform source"))?;
        source["nodeId"]=json!(map.get(old).ok_or_else(||invalid("/expand","unmapped Uniform source"))?);uniform_links.insert(id(row)?,source);
    }}
    let mut links=BTreeMap::new();
    // Direct Uniform recipe outputs lower to the same constant field operation
    // as an explicit Value field. For arithmetic, synthesize a live typed Value
    // bridge rather than snapshotting the resolved number. One bridge per source.
    let mut output_bridges=BTreeMap::<(String,String),(String,&'static str)>::new();
    for row in child["outputs"].as_array().unwrap().iter().chain(child.get("compositeExports").and_then(Value::as_array).into_iter().flatten()){
        let mut link=row["source"].clone();
        if link["port"]=="out" {
            if let Some(n)=nodes.iter().find(|n|n["id"]==link["node"]&&n["op"].as_str().is_some_and(|op|op.starts_with("control."))){
                let op=n["op"].as_str().unwrap();
                let field=control_ops::direct_output_field(op,row["semantic"].as_str().unwrap_or(""),row["encoding"].as_str().unwrap_or("")).ok_or_else(||invalid("/expand","unqualified direct Uniform output"))?;
                if control_ops::value_field(op).is_some_and(|(f,_)|f==field){link["port"]=json!("field");}
                else{
                    let value_op=match field{"field.constant.float@1"=>"control.number@1","field.constant.color3@1"=>"control.color@1",_=>return Err(invalid("/expand","no exact Uniform output bridge"))};
                    let old=id(n)?;let bridge=format!("u_{}",&sha256(format!("/{call}/uniform-output/{old}").as_bytes())[..62]);
                    output_bridges.insert((old,"out".into()),(bridge.clone(),value_op));
                    links.insert(id(row)?,json!({"node":bridge,"port":"field"}));continue;
                }
            }
        }
        if let Some(n)=nodes.iter().find(|n|n["id"]==link["node"]&&n["op"]==crate::COMPOSITE_CALL){
            let old=id(n)?;let port=link["port"].as_str().ok_or_else(||invalid("/expand","missing nested output port"))?;
            if let Some(export)=call_uniform_export(&child,&old,port,revisions)? {
                let value_op=match (export["type"].as_str(),export["quantity"].as_str()){
                    (Some("U.float"),Some("scalar"))=>"control.number@1",
                    (Some("U.color3"),Some("linearColor"))=>"control.color@1",
                    _=>return Err(invalid("/expand","unsupported nested Uniform Output")),
                };
                let bridge=format!("u_{}",&sha256(json!([call,"nested-uniform-output",old,port]).to_string().as_bytes())[..62]);
                output_bridges.insert((old,port.to_owned()),(bridge.clone(),value_op));
                links.insert(id(row)?,json!({"node":bridge,"port":"field"}));continue;
            }
        }
        remap_link(&mut link,&map)?;links.insert(id(row)?,link);
    }
    for node in doc["nodes"].as_array_mut().unwrap(){if node["id"]==call{continue;}
        for v in object(&mut node["inputs"],"/inputs")?.values_mut(){if v.get("control").is_some(){if let Some(source)=v["control"].get_mut("source"){remap_call_uniform(source,call,&uniform_links)?;}rewrite_expand_control(v,call,&alias_inputs,&BTreeMap::new())?;}else{replace_link(v,call,&links)?;}}
        if let Some(stacks)=node.get_mut("fieldFallbacks"){for stack in object(stacks,"/fieldFallbacks")?.values_mut(){for edge in stack.as_array_mut().ok_or_else(||invalid("/expand","stack required"))?{replace_link(edge,call,&links)?;}}}
    }
    for o in doc["outputs"].as_array_mut().unwrap(){replace_link(&mut o["source"],call,&links)?;}
    if let Some(rows)=doc.get_mut("compositeExports").and_then(Value::as_array_mut){for row in rows{replace_link(&mut row["source"],call,&links)?;}}
    if let Some(rows)=doc.get_mut("compositeUniformExports").and_then(Value::as_array_mut){for row in rows{remap_call_uniform(&mut row["source"],call,&uniform_links)?;rewrite_expand_reference(&mut row["source"],call,&alias_inputs,&BTreeMap::new())?;}}
    let pos=doc["presentation"]["nodePositions"][call].as_array().and_then(|p|Some([p.first()?.as_f64()?,p.get(1)?.as_f64()?])).unwrap_or([0.,0.]);
    for (i,alias) in aliases.iter_mut().enumerate(){
        if let Some(source)=alias.record["control"].get_mut("source"){remap_call_uniform(source,call,&uniform_links)?;}
        rewrite_expand_control(&mut alias.record,call,&alias_inputs,&BTreeMap::new())?;
        let mut node=json!({"id":alias.node,"op":alias.op,"inputs":{"value":alias.record}});
        if let Some(d)=&alias.descriptor{node["valueDescriptor"]=d.clone();}
        insert_node(doc,&alias.node,node,[pos[0]-220.,pos[1]+i as f64*160.])?;
        if doc["presentation"].get("nodeLabels").is_none(){doc["presentation"]["nodeLabels"]=json!({});}
        object(&mut doc["presentation"]["nodeLabels"],"/presentation/nodeLabels")?.insert(alias.node.clone(),json!(alias.label));
    }
    let mut remap_nodes=map.clone();
    for a in &aliases{if remap_nodes.insert(a.node.clone(),a.node.clone()).is_some(){return Err(invalid("/expand","alias identity collision"));}}
    let mut remap=Remap{nodes:&remap_nodes,params:&params,used_params:BTreeSet::new(),retained:BTreeSet::new()};
    for (i,original) in nodes.iter().enumerate(){let mut node=original.clone();let new=&map[&id(original)?];node["id"]=json!(new);
        for v in object(&mut node["inputs"],"/inputs")?.values_mut(){if let Some(dep)=v.get("dependency").and_then(Value::as_str){let alias=transfer_pin(doc,&child,dep,revisions)?;*v=json!({"dependency":alias});}else{rewrite_expand_control(v,"",&BTreeMap::new(),&alias_params)?;remap.input(v)?;}}
        remap.field_fallbacks(&mut node)?;
        let original_id=id(original)?;
        for ((_,port),(active,outer_stack)) in incoming.iter().filter(|((target,_),_)|target==&original_id){
            let old=node["inputs"].get(port).cloned().ok_or_else(||invalid("/expand","missing child field fallback"))?;
            if old.get("node").is_none(){return Err(invalid("/expand","child Field fallback must be a connected edge"));}
            let mut stack=outer_stack.clone();stack.push(old);
            if let Some(inner)=node["fieldFallbacks"].get(port).and_then(Value::as_array){stack.extend(inner.iter().cloned());}
            if stack.len()>8{return Err(invalid("/expand","retained Field stack budget"));}
            if node.get("fieldFallbacks").is_none(){node["fieldFallbacks"]=json!({});}
            node["fieldFallbacks"][port]=json!(stack);node["inputs"][port]=active.clone();
        }
        insert_node(doc,new,node,[pos[0]+(i%4) as f64*220.,pos[1]+(i/4) as f64*160.])?;
    }
    for (i,((old,port),(bridge,op))) in output_bridges.iter().enumerate(){
        let source=map.get(old).ok_or_else(||invalid("/expand","unmapped Uniform output"))?;
        insert_node(doc,bridge,json!({"id":bridge,"op":op,"inputs":{"value":{"control":{"local":{"kind":"default"},"source":{"kind":"edge","nodeId":source,"portId":port}}}}}),[pos[0]+880.,pos[1]+i as f64*160.])?;
    }
    if !remap.retained.is_empty(){return Err(invalid("/expand","unmapped child references"));}
    doc["parameters"].as_array_mut().unwrap().extend(declarations.iter().cloned());
    if let Some(order)=doc.get_mut("presentation").and_then(|p|p.get_mut("parameterOrder")).and_then(Value::as_array_mut){order.extend(declarations.iter().map(|p|p["id"].clone()));}
    remove_nodes(doc,&selected)
}

#[cfg(test)]
mod s182_reference_tests {
    use super::*;
    #[test]
    fn expand_preserves_expression_ast_and_component_selectors() {
        let ast=json!({"op":"add","args":[{"input":"x"},{"input":"y"}]});
        let mut source=json!({"kind":"components","items":{"x":{"kind":"expr","language":"rw.quantity.ast/1","ast":ast,"refs":{"x":{"kind":"param","paramId":"vector","component":"x"},"y":{"kind":"input","nodeId":"call","portId":"p.vector","component":"y"}}},"y":{"kind":"param","paramId":"unrelated","component":"y"}}});
        let inputs=BTreeMap::from([("p.vector".to_owned(),"parent_alias".to_owned())]);
        let params=BTreeMap::from([("vector".to_owned(),"child_alias".to_owned())]);
        rewrite_expand_source(&mut source,"call",&inputs,&params).unwrap();
        assert_eq!(source["items"]["x"]["ast"],ast);
        assert_eq!(source["items"]["x"]["refs"]["x"],json!({"kind":"edge","nodeId":"child_alias","portId":"out","component":"x"}));
        assert_eq!(source["items"]["x"]["refs"]["y"],json!({"kind":"input","nodeId":"parent_alias","portId":"value","component":"y"}));
        assert_eq!(source["items"]["y"],json!({"kind":"param","paramId":"unrelated","component":"y"}));
    }
}

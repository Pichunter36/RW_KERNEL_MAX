/** Bounded /0.4 editor integration. Presentation and IPC only, no PCS math.
 * The existing Generator session owns document and history. editorView is an
 * ephemeral native projection, never part of Recipe or any save request. */
import {UNIFORM_MATH_NAMES,uniformMathVariantLabel,operatorLibraryGroup,operatorAliases,operatorDescription,compareOperatorGroups,compareOperatorIds} from './operator_presentation.js';
import {prepareNativeEdit} from '../graph_ui/native_edit_receipt.js';
import {outputChoices,outputDefinition,outputEncodingChoices,defaultSemantic} from './outputs.js';
// Presentation list for the shared native dual-Shape policy, not a second registry.
export const shapeExampleRows=Object.freeze([
 ['circle','Circle'],['rectangle','Rectangle'],['roundedRect','Rounded Rectangle'],
 ['chamferedRect','Chamfered Rectangle'],['polygon','Polygon'],['slot','Slot / Capsule'],
 ['ring','Ring'],['ellipse','Ellipse'],['line','Line / Stroke'],['arc','Arc / Stroke'],['sector','Sector']
].map(([id,label])=>Object.freeze({id:'shape:shape2.'+id+'@1',label,category:'Shapes · Shape & Mask'})));
export const pcsExampleRows=Object.freeze([
 {id:'circleOutline',label:'Circle + Outline'}, {id:'rectangleCircle',label:'Rectangle + Circle'},
 {id:'stripeBroadcast',label:'Stripe Broadcast'}, {id:'perforatedPanel',label:'Perforated Panel'},
 {id:'radialPattern',label:'Radial Pattern'},
 {id:'scalarMath',label:'Scalar Math · Stripe Intensity'},
 {id:'scaledWasher',label:'Length Math · Scaled Washer'},
 {id:'anglePhase',label:'Angle Math · Polygon Phase'},
 {id:'brickStagger',label:'Boolean · Brick Stagger'},
 {id:'colorSwatch',label:'Color · Linear RGB Swatch'},...shapeExampleRows
].map(Object.freeze));
export const controlOperatorLabel=op=>op==='control.color4@1'?'Color · RGBA':op==='control.color@1'?'Color · RGB':op.replace(/^control\./,'').replace(/@1$/,'').split('.').map(s=>s[0].toUpperCase()+s.slice(1)).join(' · ');
/** Presentation grouping only: each row retains the exact native op ID. */
export function controlPaletteGroups(ids,query=''){
 const groups=new Map(),q=query.trim().toLowerCase(),math=UNIFORM_MATH_NAMES;
 for(const op of ids){const [,family,variant]=op.replace(/@1$/,'').split('.'),name=math[family],label=name?uniformMathVariantLabel(family,variant):controlOperatorLabel(op),group=name?'Math / '+name:'Values';
  if(q&&!`${group} ${label} ${op}`.toLowerCase().includes(q))continue;
  if(!groups.has(group))groups.set(group,[]);groups.get(group).push({op,label});
 }return [...groups].map(([label,rows])=>({label,rows}));
}
/** Unified palette presentation, exact native variants remain distinct. */
export function pcsMathPaletteGroups(ids,ops,query=''){
 const groups=controlPaletteGroups(ids),q=query.trim().toLowerCase(),used=new Set();
 const family={'Math / Add':'add','Math / Subtract':'subtract','Math / Multiply':'multiply','Math / Divide':'divide'};
 for(const g of groups){const f=family[g.label];g.rows=g.rows.map(r=>({...r,kind:'control',label:f?'Uniform · '+r.label:r.label}));if(!f)continue;
  for(const op of ops){if(op.artistFamily?.id!==f&&!(f==='divide'&&op.id==='math.divide@1'))continue;used.add(op.id);g.rows.push({op:op.id,kind:'spatial',label:'Field · '+(op.artistFamily?.variant??'Value')});}
 }
 return {groups:groups.map(g=>({...g,rows:g.rows.filter(r=>!q||`${g.label} ${r.label} ${r.op}`.toLowerCase().includes(q))})).filter(g=>g.rows.length),remaining:ops.filter(op=>!used.has(op.id))};
}
/** Single ordered workflow projection, used by the library and Add Node search. */
export function pcsOperatorLibraryGroups(ids,ops,labelFor,query=''){
 const palette=pcsMathPaletteGroups(ids,ops),groups=new Map(),byId=new Map(ops.map(o=>[o.id,o])),q=query.trim().toLowerCase();
 const add=(category,r)=>{const description=operatorDescription(r.op,byId.get(r.op));if(q&&!`${category} ${r.label} ${r.op} ${operatorAliases(r.op)} ${description}`.toLowerCase().includes(q))return;if(!groups.has(category))groups.set(category,[]);groups.get(category).push({...r,description});};
 for(const g of palette.groups)for(const r of g.rows)add(r.kind==='spatial'?operatorLibraryGroup(r.op):g.label.startsWith('Math / ')?'Math':g.label,g.label.startsWith('Math / ')?{...r,label:g.label.slice(7)+' · '+r.label}:r);
 for(const op of palette.remaining)add(operatorLibraryGroup(op.id),{op:op.id,label:labelFor(op),kind:'spatial'});
 return [...groups].sort(([a],[b])=>compareOperatorGroups(a,b)).map(([label,rows])=>({label,rows:rows.sort((a,b)=>compareOperatorIds(a.op,b.op))}));
}
export const pcsDraft=d=>d?.recipe?.schema==='rw.texture.recipe/0.4';
/** An empty, not-yet-admitted shell is not an editable native projection. */
export const pcsAwaitingAdmission=d=>pcsDraft(d)&&!d.pcsEditorView;
export const pcsMissingSpatial=d=>pcsDraft(d)?d.pcsEditorView?.missingSpatialInputs??[]:[];
/** Session clipboard: immutable authored Recipe only, never editorView or
 * effective values. Native owns dependency and reference remapping. */
// A scope filter, not migration proof. Unsupported legacy copies retain the
// original explicit legacy route; a failed native migration never falls back.
export function canProposeLegacyCopyMigration(recipe,draft={}){
 return recipe?.schema==='rw.texture.recipe/0.3'&&!Object.keys(recipe.dependencies??{}).length&&Array.isArray(recipe.nodes)&&Array.isArray(recipe.parameters)&&Array.isArray(recipe.outputs)&&recipe.outputs.length<=16&&(recipe.outputs.length>0||!recipe.nodes.length&&!recipe.parameters.length)&&!Object.keys(draft.graphAnnotations??{}).length&&!Object.keys(draft.graphRoutes??{}).length;
}
export function capturePcsClipboard(draft,ids){
 if(!pcsDraft(draft)||pcsAwaitingAdmission(draft)||!Array.isArray(ids)||!ids.length||ids.length>256||new Set(ids).size!==ids.length||ids.some(id=>!draft.recipe.nodes.some(n=>n.id===id)))throw Error('Select authored nodes only (no Texture Outputs).');
 // Frames are draft-level decorations; selection clipboard carries only authored nodes.
 return {recipe:structuredClone(draft.recipe),ids:ids.slice()};
}
export function pcsPasteCommand(clip,target,position,allocate){
 if(!clip||!pcsDraft(target)||pcsAwaitingAdmission(target)||!Array.isArray(position)||position.length!==2||position.some(v=>!Number.isFinite(v)||Math.abs(v)>10000000))throw Error('PCS_PASTE_CONTEXT');
 const nodeIds=Object.fromEntries(clip.ids.map(id=>[id,allocate()]));
 return {kind:'pasteSelection',sourceRecipe:structuredClone(clip.recipe),nodeIds,position:position.slice()};
}
const digest=x=>typeof x==='string'&&/^[a-f0-9]{64}$/.test(x);
export function admitEditorView(recipe,view){
 if(recipe?.schema!=='rw.texture.recipe/0.4'||view?.schema!=='rw.pcs.editorView/1'||!Array.isArray(view.controls)||!Array.isArray(view.outputs))throw Error('PCS_EDITOR_VIEW');
 if(view.controlOperators!==undefined&&(!Array.isArray(view.controlOperators)||view.controlOperators.length>64||new Set(view.controlOperators).size!==view.controlOperators.length||view.controlOperators.some(op=>typeof op!=='string'||!/^control\.[A-Za-z0-9.]+@1$/.test(op))))throw Error('PCS_EDITOR_CONTROL_CATALOG');
 if(view.spatialOperators!==undefined&&(!Array.isArray(view.spatialOperators)||view.spatialOperators.length>256||new Set(view.spatialOperators).size!==view.spatialOperators.length||view.spatialOperators.some(op=>typeof op!=='string'||!/^([A-Za-z0-9]+\.)+[A-Za-z0-9]+@[0-9]+$/.test(op))))throw Error('PCS_EDITOR_SPATIAL_CATALOG');
 const nodes=new Map(recipe.nodes.map(n=>[n.id,n]));
 if(view.missingSpatialInputs!==undefined){
  if(!Array.isArray(view.missingSpatialInputs)||view.missingSpatialInputs.length>1024)throw Error('PCS_EDITOR_SPATIAL_INPUTS');
  const seen=new Set();for(const r of view.missingSpatialInputs){const n=nodes.get(r?.nodeId),key=r?.nodeId+'\0'+r?.portId;if(!n||n.op.startsWith('control.')||typeof r.portId!=='string'||!r.portId.length||Object.hasOwn(n.inputs,r.portId)||seen.has(key)||typeof r.type!=='string'||!(r.type.startsWith('F.')||['S.shape2','S.instances2'].includes(r.type)))throw Error('PCS_EDITOR_SPATIAL_INPUT_ENDPOINT');seen.add(key);}
 }
 for(const [rows,isOutput] of [[view.controls,false],[view.outputs,true]]){
  const seen=new Set();for(const r of rows){const n=nodes.get(r.nodeId),key=r.nodeId+'\0'+r.portId;
   if(!n||seen.has(key)||typeof r.type!=='string'||!r.type.startsWith('U.')||typeof r.quantity!=='string'||!Array.isArray(r.components)||!Object.hasOwn(r,'effective')||(!isOutput&&!n.inputs[r.portId]?.control)||(isOutput&&!(n.op.startsWith('control.')&&r.portId==='out'||n.op==='recipe.call@1'&&/^[A-Za-z][A-Za-z0-9_.-]{0,63}$/.test(r.portId))))throw Error('PCS_EDITOR_VIEW_ENDPOINT');seen.add(key);
  }
 }
 // Exact authored boundary metadata must roundtrip independently of live values.
 const canonicalBoundary=x=>JSON.stringify(x,(_,v)=>v&&typeof v==='object'&&!Array.isArray(v)?Object.fromEntries(Object.keys(v).sort().map(k=>[k,v[k]])):v);
 const retained=recipe.nodes.flatMap(n=>Object.entries(n.fieldFallbacks??{}).map(([portId,edges])=>({nodeId:n.id,portId,edges})));
 const stackOrder=r=>r.nodeId+'\0'+r.portId;
 const sorted=(rows,key)=>[...rows].sort((a,b)=>key(a).localeCompare(key(b)));
 if(!Array.isArray(view.fieldFallbacks??[])||canonicalBoundary(sorted(retained,stackOrder))!==canonicalBoundary(sorted(view.fieldFallbacks??[],stackOrder)))throw Error('PCS_EDITOR_FIELD_FALLBACK_PROJECTION');
 const declarations=(recipe.compositeUniformExports??[]).map(({id,source,...descriptor})=>({id,descriptor}));
 if(!Array.isArray(view.uniformExports??[])||(view.uniformExports??[]).some(r=>!Object.hasOwn(r,'effective'))||canonicalBoundary(sorted(declarations,r=>r.id))!==canonicalBoundary(sorted((view.uniformExports??[]).map(({id,descriptor})=>({id,descriptor})),r=>r.id)))throw Error('PCS_EDITOR_UNIFORM_EXPORT_PROJECTION');
 // Expanded identity nodes retain authored default/bounds. Native is the
 // only admission/evaluation authority; the view must not misrepresent them.
 for(const n of nodes.values())if(Object.hasOwn(n,'valueDescriptor')){
  const d=n.valueDescriptor;
  if(!d||typeof d!=='object'||Array.isArray(d)||!Object.hasOwn(d,'default')||Object.keys(d).some(k=>!['default','min','max'].includes(k)))throw Error('PCS_EDITOR_VALUE_DESCRIPTOR');
  for(const [rows,port] of [[view.controls,'value'],[view.outputs,'out']]){
   const r=rows.find(r=>r.nodeId===n.id&&r.portId===port);
   if(!r||['default','min','max'].some(k=>JSON.stringify(r[k]??null)!==JSON.stringify(d[k]??null)))throw Error('PCS_EDITOR_VALUE_DESCRIPTOR_PROJECTION');
  }
 }
 // Native-provided Output offers are presentation data, not an evaluator.
 for(const r of view.outputs){if(r.broadcastSource!==undefined&&(r.broadcastSource!==true||!(r.portId==='out'&&nodes.get(r.nodeId)?.op.startsWith('control.')||nodes.get(r.nodeId)?.op==='recipe.call@1'&&(['scalar','coverage'].includes(r.quantity.toLowerCase())&&r.type==='U.float'||r.quantity.toLowerCase()==='linearcolor'&&r.type==='U.color3'))))throw Error('PCS_EDITOR_BROADCAST_SOURCE');if(r.directOutputs!==undefined){
  if(!Array.isArray(r.directOutputs)||r.directOutputs.length>16)throw Error('PCS_EDITOR_DIRECT_OUTPUT_CATALOG');
  const seen=new Set();for(const o of r.directOutputs){const def=outputDefinition(o.semantic),key=o.semantic+'\0'+o.encoding;if(!def||seen.has(key)||!outputEncodingChoices(o.semantic).includes(o.encoding)||!['U.float','U.color3'].includes(r.type)||def.type!=='F.'+r.type.slice(2))throw Error('PCS_EDITOR_DIRECT_OUTPUT_ENDPOINT');seen.add(key);}
 }}
 if(view.fieldOutputs!==undefined){
  if(!Array.isArray(view.fieldOutputs)||view.fieldOutputs.length>recipe.nodes.length)throw Error('PCS_EDITOR_VALUE_FIELD_CATALOG');
  const seen=new Set();for(const r of view.fieldOutputs){const n=nodes.get(r.nodeId),expected={'control.number@1':'F.float','control.color@1':'F.color3','control.vector2@1':'F.vec2','control.vector3@1':'F.vec3','control.color4@1':'F.color4','control.mask@1':'F.mask'}[n?.op];if(seen.has(r.nodeId)||r.portId!=='field'||!expected||r.type!==expected||!view.outputs.some(o=>o.nodeId===r.nodeId&&o.portId==='out'))throw Error('PCS_EDITOR_VALUE_FIELD_ENDPOINT');seen.add(r.nodeId);}
 }
 if(view.enumControls!==undefined){
  if(!Array.isArray(view.enumControls)||view.enumControls.length>1024)throw Error('PCS_EDITOR_ENUM_CATALOG');
  const seen=new Set();for(const r of view.enumControls){const key=r.nodeId+'\0'+r.portId,n=nodes.get(r.nodeId);if(seen.has(key)||!n?.inputs[r.portId]?.control||typeof r.hasDefault!=='boolean'||!Array.isArray(r.choices)||!r.choices.every(v=>typeof v==='string')||!r.choices.includes(r.effective))throw Error('PCS_EDITOR_ENUM_ENDPOINT');seen.add(key);}
 }
 for(const catalog of [view.insertPorts,view.insertOutputs])if(catalog!==undefined){
  if(!Array.isArray(catalog)||catalog.length>1024)throw Error('PCS_EDITOR_INSERT_PORT_CATALOG');
  const ops=new Set([...(view.controlOperators??[]),...(view.spatialOperators??[])]),seen=new Set();
  for(const p of catalog){const key=p.op+'\0'+p.portId;if(!ops.has(p.op)||typeof p.portId!=='string'||!p.portId.length||seen.has(key)||typeof p.type!=='string'||!(p.type.startsWith('F.')||['S.shape2','S.instances2'].includes(p.type)||p.type.startsWith('U.')&&typeof p.quantity==='string'))throw Error('PCS_EDITOR_INSERT_PORT');seen.add(key);
   if(p.broadcastSource!==undefined&&(catalog!==view.insertOutputs||p.broadcastSource!==true||p.portId!=='out'||!p.op.startsWith('control.')||!p.type.startsWith('U.')))throw Error('PCS_EDITOR_BROADCAST_SOURCE');
   if(p.broadcast!==undefined){
    const pairs={'F.float':['U.float','Scalar'],'F.mask':['U.float','Coverage'],'F.color3':['U.color3','LinearColor']},pair=pairs[p.type];
    if(catalog!==view.insertPorts||!pair||p.broadcast?.type!==pair[0]||p.broadcast?.quantity!==pair[1])throw Error('PCS_EDITOR_BROADCAST_TARGET');
   }
   if(p.directOutputs!==undefined){if(catalog!==view.insertOutputs||!Array.isArray(p.directOutputs)||p.directOutputs.length>16)throw Error('PCS_EDITOR_INSERT_OUTPUT_CATALOG');const offers=new Set();for(const o of p.directOutputs){const def=outputDefinition(o.semantic),k=o.semantic+'\0'+o.encoding;if(!def||offers.has(k)||!outputEncodingChoices(o.semantic).includes(o.encoding)||!['U.float','U.color3'].includes(p.type)||def.type!=='F.'+p.type.slice(2))throw Error('PCS_EDITOR_INSERT_OUTPUT_ENDPOINT');offers.add(k);}}
  }
 }
 if(view.rampControls!==undefined){
  if(!Array.isArray(view.rampControls)||view.rampControls.length>recipe.nodes.length)throw Error('PCS_EDITOR_RAMP_CATALOG');
  const seen=new Set();for(const r of view.rampControls){const n=nodes.get(r.nodeId);if(seen.has(r.nodeId)||n?.op!=='color.ramp@1'||r.portId!=='stops'||!n.inputs.stops?.control||r.hasDefault!==true||!Array.isArray(r.effective)||r.effective.length<2||r.effective.length>64||r.effective.some(s=>!Number.isFinite(s?.position)||!Array.isArray(s.color)||s.color.length!==3||!s.color.every(Number.isFinite)))throw Error('PCS_EDITOR_RAMP_ENDPOINT');seen.add(r.nodeId);}
 }
 return JSON.parse(JSON.stringify(view));
}
export function makePcsDraft(recipe,view,name){
 const r=JSON.parse(JSON.stringify(recipe));
 if(!Array.isArray(r.outputs)||!r.outputs.length||r.outputs.length>16||Object.keys(r.dependencies??{}).length||r.compositeInputs||r.compositeExports||r.compositeUniformExports)throw Error('PCS_EDITOR_SCOPE');
 r.presentation={name,nodePositions:Object.fromEntries(r.nodes.map((n,i)=>[n.id,[i%3*225,Math.floor(i/3)*190]])),nodeLabels:{}};
 return {schema:'rw.generator.graphDraft/1',authoring:{role:'GENERATOR',archived:false},recipe:r,settings:{width:512,height:512,seed:0},outputPositions:Object.fromEntries(r.outputs.map((o,i)=>[o.id,[720,190+i*110]])),autoOutputs:{},pcsEditorView:admitEditorView(r,view)};
}
export const pcsControl=(d,nodeId,portId)=>d.pcsEditorView?.controls.find(r=>r.nodeId===nodeId&&r.portId===portId);
export const pcsOutput=(d,nodeId,portId)=>d.pcsEditorView?.outputs.find(r=>r.nodeId===nodeId&&r.portId===portId);
/** Only display offers from the native control projection. Ordinary spatial
 * Output choices keep the existing semantic registry. */
export function pcsOutputChoices(d,nodeId,port,compatible=(a,b)=>a===b){
 if(!port.type.startsWith('U.'))return outputChoices().filter(o=>compatible(port.type,o.type));
 const row=pcsOutput(d,nodeId,port.id);
 return (row?.directOutputs??[]).filter(o=>outputDefinition(o.semantic)?.encoding===o.encoding).map(o=>({...outputDefinition(o.semantic),encoding:o.encoding}));
}
export function pcsDirectOutputTarget(d,source,target,port){
 if(port!=='source')return false;
 const out=d.recipe.outputs.find(o=>o.id===target),row=pcsOutput(d,source.node,source.port);
 return !!(out&&row?.directOutputs?.some(o=>o.semantic===out.semantic&&o.encoding===out.encoding));
}
export function pcsDeclaredOutputType(d,o){
 return o.source&&pcsDirectOutputTarget(d,o.source,o.id,'source')?pcsOutput(d,o.source.node,o.source.port).type:undefined;
}
/** Compatibility of declared endpoints only; native candidate admission remains final. */
export function pcsWireCompatible(source,target,compatible){
 if(!source?.type||!target?.type)return false;
 const su=source.type.startsWith('U.'),tu=target.type.startsWith('U.');
 if(target.semantic&&su)return !!source.directOutputs?.some(o=>o.semantic===target.semantic&&o.encoding===target.encoding);
 if(su&&!tu)return source.broadcastSource===true&&source.type===target.broadcast?.type&&typeof source.quantity==='string'&&source.quantity.toLowerCase()===target.broadcast?.quantity?.toLowerCase();
 if(su||tu)return su&&tu&&source.type===target.type&&typeof source.quantity==='string'&&typeof target.quantity==='string'&&source.quantity.toLowerCase()===target.quantity.toLowerCase();
 return compatible(source.type,target.type);
}
export function pcsInsertTargets(d,from,op,signature,compatible){
 const source=signature?.outputs.find(p=>p.id===from?.port);if(!source)return [];
 return (d.pcsEditorView?.insertPorts??[]).filter(p=>p.op===op&&pcsWireCompatible(source,p,compatible));
}
export function pcsWireDestination(d,to,signature){
 if(!to)return null;
 const out=d.recipe.outputs.find(o=>o.id===to.node);
 if(out&&to.port==='source'){const def=outputDefinition(out.semantic);return def?{type:def.type,semantic:out.semantic,encoding:out.encoding}:null;}
 const control=pcsControl(d,to.node,to.port);
 if(control)return control;
 const spatial=signature?.inputs.find(p=>p.id===to.port&&(p.type.startsWith('F.')||['S.shape2','S.instances2'].includes(p.type)));
 if(!spatial)return null;
 // Only native projection rows may offer a Uniform broadcast. Module ports,
 // missing metadata and retained Field stacks do not get implicit offers.
 const node=d.recipe.nodes?.find(n=>n.id===to.node);
 const row=(d.pcsEditorView?.insertPorts??[]).find(p=>p.op===node?.op&&p.portId===to.port&&p.type===spatial.type);
 return row?.broadcast&&!node?.fieldFallbacks?.[to.port]?.length?{...spatial,broadcast:row.broadcast}:spatial;
}
export function pcsInsertSources(d,to,op,target,compatible){
 if(!to||!target)return [];
 return (d.pcsEditorView?.insertOutputs??[]).filter(p=>p.op===op&&pcsWireCompatible(p,target,compatible));
}
export function pcsInsertionLink(origin,portId){
 if(!origin)return {};
 if(!portId)throw Error('Choose an exact compatible port.');
 return origin.direction==='in'?{connectTo:{targetNodeId:origin.node,targetPortId:origin.port,sourcePortId:portId}}:{connectFrom:{sourceNodeId:origin.node,sourcePortId:origin.port,targetPortId:portId}};
}
export const pcsConnect=(d,from,to,port)=>{const a=pcsOutput(d,from.node,from.port),b=pcsControl(d,to,port);return !!(a&&b&&a.nodeId!==b.nodeId&&a.type===b.type&&a.quantity===b.quantity);};
export {pcsExpression} from '../graph_ui/pcs_expression.js';
/** Execute through the existing native proposal API. The caller supplies a
 * monotonic scope/revision fence and the existing synchronous history commit. */
export async function proposePcsEdit({read,request,commit},command){
 const initial=read(),raw=JSON.stringify(initial.doc.recipe),context=JSON.stringify(initial.doc.settings);
 const still=()=>{const now=read();if(now.scope!==initial.scope||now.revision!==initial.revision||now.doc!==initial.doc||JSON.stringify(now.doc.settings)!==context||JSON.stringify(now.doc.recipe)!==raw)throw Error('PCS_EDIT_STALE');return now;};
 const admitted=await request(raw,null,initial.doc.settings);still();
 if(!digest(admitted?.documentSha256)||!digest(admitted?.effectiveSha256))throw Error('PCS_EDITOR_SNAPSHOT');
 admitEditorView(initial.doc.recipe,admitted.editorView);
 let projection;
 return prepareNativeEdit({readSnapshot:()=>{const now=still();return {scope:now.scope,revision:now.revision,contextKey:context,documentJson:raw,documentSha256:admitted.documentSha256};},requestNative:async(_before,req)=>{
  const receipt=await request(raw,req,initial.doc.settings);still();
  if(receipt?.effectiveBeforeSha256!==admitted.effectiveSha256)throw Error('PCS_EDIT_CONTEXT');
  const next=JSON.parse(receipt.documentJson);if(next.id!==initial.doc.recipe.id)throw Error('PCS_EDITOR_IDENTITY');
  projection=admitEditorView(next,receipt.editorView);return receipt;
 },commitExact:(_before,after)=>{still();return commit(JSON.parse(after.documentJson),projection,after);}},command);
}

/** A read-only extraction proposal is not an edit receipt to commit.
 * It must keep the exact parent bytes and effective identity unchanged. */
export function admitPcsExtractionProposal(raw,snapshot,proposal,moduleId){
 const extracted=proposal?.extractedModule;
 if(!digest(snapshot?.documentSha256)||!digest(snapshot?.effectiveSha256)||proposal?.beforeSha256!==snapshot.documentSha256||proposal.afterSha256!==snapshot.documentSha256||proposal.documentJson!==raw||proposal.effectiveBeforeSha256!==snapshot.effectiveSha256||proposal.effectiveAfterSha256!==snapshot.effectiveSha256||!digest(extracted?.revisionKey)||extracted.recipe?.id!==moduleId||extracted.recipe?.schema!=='rw.texture.recipe/0.4'||!Array.isArray(extracted.recipe.nodes)||!extracted.recipe.nodes.length||!Array.isArray(extracted.recipe.outputs)||!extracted.recipe.outputs.length||!extracted.recipe.presentation)throw Error('PCS_EXTRACTION_RECEIPT');
 return structuredClone(extracted);
}

/** Context changes are a candidate for the existing native snapshot admission,
 * never a JS evaluation or an unchecked edit of the derived editor view. */
export async function proposePcsContextEdit({read,request,commit},changes){
 const initial=read(),d=initial.doc;
 if(!pcsDraft(d)||pcsAwaitingAdmission(d))throw Error('PCS_CONTEXT_NOT_ADMITTED');
 const raw=JSON.stringify(d),next=structuredClone(d);
 if(!changes||typeof changes!=='object'||Array.isArray(changes)||!Object.keys(changes).length)throw Error('PCS_CONTEXT_FIELDS');
 for(const [key,value] of Object.entries(changes)){
  if(key==='tileSizeMm'){
   if(!Array.isArray(value)||value.length!==2||value.some(n=>typeof n!=='number'||!Number.isFinite(n)||n<.1||n>100000))throw Error('PCS_CONTEXT_TILE');
   next.recipe.tile.defaultSizeMm=value.slice();
  }else if(key==='boundary'){
   if(!['clamp','wrap'].includes(value))throw Error('PCS_CONTEXT_BOUNDARY');next.recipe.tile.boundary=value;
  }else if(['width','height','seed'].includes(key)){
   const min=key==='seed'?0:1,max=key==='seed'?4294967295:1024;
   if(!Number.isInteger(value)||value<min||value>max)throw Error('PCS_CONTEXT_RANGE');next.settings[key]=value;
  }else throw Error('PCS_CONTEXT_FIELDS');
 }
 const still=()=>{const now=read();if(now.scope!==initial.scope||now.revision!==initial.revision||now.doc!==d||JSON.stringify(now.doc)!==raw)throw Error('PCS_CONTEXT_STALE');};
 const receipt=await request(JSON.stringify(next.recipe),null,next.settings);still();
 if(!digest(receipt?.documentSha256)||!digest(receipt?.effectiveSha256))throw Error('PCS_CONTEXT_RECEIPT');
 next.pcsEditorView=admitEditorView(next.recipe,receipt.editorView);
 let used=false;return {commit(){still();if(used)throw Error('PCS_CONTEXT_USED');used=true;return commit(next);}};
}

/** Library rows are authoring examples, NOT assignable Generator revisions.
 * The existing native preview/edit IPC admits the full Recipe at use time. */
export async function loadPcsExampleCatalog(invoke){
 const results=await Promise.allSettled(pcsExampleRows.map(async row=>{
  const recipe=await invoke('rw_generator_graph_pcs_example',{id:row.id});
  if(recipe?.schema!=='rw.texture.recipe/0.4'||recipe.domain!=='texture2d'||typeof recipe.id!=='string'||!Array.isArray(recipe.nodes)||!Array.isArray(recipe.parameters)||recipe.outputs?.length!==1||!Array.isArray(recipe.tile?.defaultSizeMm)||recipe.tile.defaultSizeMm.length!==2||Object.keys(recipe.dependencies??{}).length||recipe.compositeInputs||recipe.compositeExports||recipe.compositeUniformExports)throw Error('PCS_EXAMPLE_SCOPE');
  const id='example:pcs:'+row.id,thumbnailRow={id,revision:1,tile:recipe.tile,thumbnailIdentity:JSON.stringify(recipe)};
  return {id,revision:1,pcsExampleRecipe:recipe,thumbnailRow,librarySection:'EXAMPLES',presentation:{name:row.label,category:row.category??'Parameters & Relationships',description:row.category?'Analytic Shape with demand-only Mask output':'Editable parameter and relationship example'},parameters:recipe.parameters.filter(p=>p.visibility==='public'),tile:recipe.tile,outputs:recipe.outputs,previewAdmissionExtent:512};
 }));
 return {rows:results.flatMap(r=>r.status==='fulfilled'?[r.value]:[]),warnings:results.flatMap((r,i)=>r.status==='rejected'?[pcsExampleRows[i].label+' · '+String(r.reason)]:[])};
}
/** Copy declarations for audition/handoff only. Native remains responsible for
 * validation and all effective values. Never rewrite source expressions. */
export function configurePcsExampleRecipe(row,{overrides={},tile=row.tile.defaultSizeMm}={}){
 if(!row.pcsExampleRecipe)throw Error('PCS_EXAMPLE_REQUIRED');
 const recipe=structuredClone(row.pcsExampleRecipe),publicIds=new Set(recipe.parameters.filter(p=>p.visibility==='public').map(p=>p.id));
 for(const id of Object.keys(overrides))if(!publicIds.has(id))throw Error('PCS_EXAMPLE_PRIVATE_OVERRIDE');
 for(const p of recipe.parameters)if(Object.hasOwn(overrides,p.id))p.default=structuredClone(overrides[p.id]);
 recipe.tile.defaultSizeMm=tile.slice();return recipe;
}

/** Presentation only: a native-admitted conversion preserves the draft shell,
 * output positions, settings and the original topology IDs. No JS migration. */
export function admitMigratedDraft(draft,receipt){
 const old=draft.recipe,next=receipt?.recipe;
 if(old.schema!=='rw.texture.recipe/0.3'||next?.schema!=='rw.texture.recipe/0.4'||next.id!==old.id||!digest(receipt.effectiveSha256))throw Error('PCS_MIGRATION_RECEIPT');
 const eq=(a,b)=>{const stable=v=>JSON.stringify(v,(_,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);return stable(a)===stable(b);};
 if(!eq(next.outputs,old.outputs)||!eq(next.tile,old.tile)||!eq(next.presentation,old.presentation)||!eq(next.dependencies,old.dependencies)||!eq(next.compositeInputs,old.compositeInputs)||!eq(next.compositeExports,old.compositeExports)||!eq(next.compositeUniformExports,old.compositeUniformExports)||!eq(next.nodes.map(n=>[n.id,n.op]),old.nodes.map(n=>[n.id,n.op])))throw Error('PCS_MIGRATION_TOPOLOGY');
 return {...structuredClone(draft),recipe:structuredClone(next),pcsEditorView:admitEditorView(next,receipt.editorView)};
}

/** Keep the entire authored dependency graph; only the requested transport
 * output is selected. No JS dependency traversal or effective-value baking. */
export function pcsPreviewRecipe(recipe,id){
 const r=structuredClone(recipe),o=r.outputs.find(o=>o.id===id);
 if(r.schema!=='rw.texture.recipe/0.4'||!o?.source)throw Error('PCS_PREVIEW_OUTPUT');
 r.outputs=[o];return r;
}
/** A selected native dual-Shape card can be auditioned without modifying its
 * authoring outputs. Only the transport declaration is synthesized in JS;
 * native preparation validates the actual port and computes coverage. */
export function pcsShapePreviewSource(draft,id,signature){
 const n=draft.recipe.nodes.find(n=>n.id===id);
 if(!pcsDraft(draft)||pcsMissingSpatial(draft).length||!n||signature?.id!==n.op||!signature.outputs?.some(p=>p.id==='shape'&&p.type==='S.shape2')||!signature.outputs?.some(p=>p.id==='mask'&&p.type==='F.mask'))return null;
 return {node:id,port:'mask'};
}
export function pcsShapePreviewRecipe(draft,id,signature){
 const source=pcsShapePreviewSource(draft,id,signature);if(!source)throw Error('PCS_SHAPE_PREVIEW_PORT');
 const recipe=structuredClone(draft.recipe),used=new Set([...recipe.nodes,...recipe.parameters,...recipe.outputs,...(recipe.compositeExports??[]),...(recipe.compositeUniformExports??[])].map(x=>x.id));
 let output='preview_shape';for(let i=1;used.has(output);i++)output='preview_shape_'+i;
 recipe.outputs=[{id:output,semantic:'mask',encoding:'data8.r',source}];return recipe;
}
/** Exact node-port offers from the native signature. Uniform values stay readouts;
 * previewing a Field is an explicit sampled diagnostic, not a document output. */
const diagnosticTypes=new Set(['S.shape2','S.instances2','F.sdf2','F.height','F.id','F.vec2']);
export function pcsNodePreviewOffers(draft,id,signature){
 if(!pcsDraft(draft)||pcsMissingSpatial(draft).length||!draft.recipe.nodes.some(n=>n.id===id&&n.op===signature?.id))return [];
 const rows=(signature.outputs??[]).filter(p=>defaultSemantic(p.type)||diagnosticTypes.has(p.type));
 // Prefer the canonical coverage port for dual Shape cards.
 return pcsShapePreviewSource(draft,id,signature)?[...rows.filter(p=>p.id==='mask'),...rows.filter(p=>p.id!=='mask')]:rows;
}
export function pcsNodePreviewSource(draft,id,signature,port=null){
 const offers=pcsNodePreviewOffers(draft,id,signature),p=port?offers.find(p=>p.id===port):offers[0];
 return p?{node:id,port:p.id}:null;
}
export function pcsNodePreviewRecipe(draft,id,signature,port=null){
 const source=pcsNodePreviewSource(draft,id,signature,port);
 if(!source)throw Error('PCS_NODE_PREVIEW_PORT');
 if(source.port==='mask'&&pcsShapePreviewSource(draft,id,signature))return pcsShapePreviewRecipe(draft,id,signature);
 const recipe=structuredClone(draft.recipe),used=new Set([...recipe.nodes,...recipe.parameters,...recipe.outputs,...(recipe.compositeExports??[]),...(recipe.compositeUniformExports??[])].map(x=>x.id));
 const fresh=base=>{let k=base;for(let i=1;used.has(k);i++)k=base+'_'+i;used.add(k);return k;};
 const insert=(op,inputs,port)=>{const id=fresh('preview_'+op.split('.')[0]);recipe.nodes.push({id,op,inputs});return {node:id,port};};
 let target=source,type=signature.outputs.find(p=>p.id===source.port).type;
 // Same existing native diagnostics as /0.3 branch preview; never change
 // authored inputs, parameters, pins, IDs or execution namespaces.
 if(type==='S.instances2'){target=insert('instance.toShape@1',{instances:target},'shape');type='S.shape2';}
 if(type==='S.shape2'){target=insert('shape2.coverage@1',{shape:target},'mask');type='F.mask';}
 if(type==='F.sdf2'){target=insert('sdf.mask@1',{sdf:target,featherMm:{control:{local:{kind:'literal',value:0}}}},'mask');type='F.mask';}
 if(type==='F.height'){target=insert('height.normal@1',{height:target},'out');type='F.normalTS';}
 if(type==='F.id'){target=insert('instance.visualize@1',{id:target},'out');type='F.float';}
 if(type==='F.vec2'){
  const split=insert('coord.split@1',{uv:target},'u'),zero=insert('field.constant.float@1',{value:{control:{local:{kind:'literal',value:0}}}},'out');
  target=insert('channel.packData@1',{r:split,g:{node:split.node,port:'v'},b:zero},'out');type='F.vec3';
 }
 const semantic=defaultSemantic(type),def=outputDefinition(semantic);
 if(!def||def.type!==type)throw Error('PCS_NODE_PREVIEW_TYPE');
 recipe.outputs=[{id:fresh('preview_result'),semantic,encoding:def.encoding,source:target}];return recipe;
}
export function pcsPreviewTarget(draft,requested,active,signatureFor){
 if(pcsMissingSpatial(draft).length)return undefined;
 const has=id=>!!(id&&(draft.recipe.outputs.some(o=>o.id===id)||pcsNodePreviewOffers(draft,id,signatureFor(id)).length));
 if(requested&&draft.recipe.nodes.some(n=>n.id===requested)&&!has(requested))return undefined;
 return has(requested)?requested:has(active)?active:draft.recipe.outputs[0]?.id;
}
export function pcsPreviewOutput(draft,requested,active){
 const outputs=draft.recipe.outputs;
 return outputs.find(o=>o.id===requested)?.id??outputs.find(o=>o.id===active)?.id??outputs[0]?.id;
}

/** Persist only authored draft data, never the native editor projection. */
export function pcsPersistentDraft(d){const next=structuredClone(d);delete next.pcsEditorView;return next;}
/** Output layout stays in the existing draft/history, not the native Recipe. */
export function applyPcsReceipt(d,recipe,projection,position=null){
 const before=d.recipe,previous=d.outputPositions??{};
 d.recipe=recipe;d.pcsEditorView=projection;
 const pos=position??[Math.max(0,...Object.values(recipe.presentation?.nodePositions??{}).map(p=>p[0]))+260,0];
 d.outputPositions=Object.fromEntries(recipe.outputs.map((o,i)=>[o.id,previous[o.id]??[pos[0],pos[1]+i*110]]));
 d.autoOutputs={};
 return before;
}

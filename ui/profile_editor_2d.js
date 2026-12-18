import {setPointBehavior,POINT_BEHAVIORS} from './profile2d_point_behaviors.js';
import {evaluateExpression} from './typed_expression.js';
import {calculateDimensionEdit} from './profile_dimension_edit.js';
// RW_KERNEL_MAX S3.9C.3 universal Profile2D editor. Authoring controls only;
// the owning Construction Document retains authoritative state, validation and Undo.
import {attachCanvasGestures} from './canvas_gestures.js';
import {frameProfile,profileToScreen,screenToProfile,zoomProfile,panProfile,projectPointToSegment,profileAxisLabelPositions} from './profile_camera.js';
import {PROFILE2D_CONTRACT,isProfile2DContract,defaultProfile2D,validateDefinition,resolveProfile2D,insertVertex,deleteVertex,moveVertex,isDrivenPoint,setElementOperation,setProfileElementEnabled,removeSelectedProfileElements} from './profile2d_model.js';
import {toggleElementMirror,toggleProfileMirror,setMirrorAxisOrCoordinate,mirrorAxisValue} from './profile2d_mirror.js';
import {setElementRepeat,setRepeatField,repeatFieldToText,parseRepeatField,resolveRepeatRule} from './profile2d_repeat.js';
import {profileSnapshotFromScene,pruneProfileSelection} from './profile_editor_sync.js';
import {profileSymbols,coordinateToText,parseCoordinate} from './profile2d_expressions.js';
import {toolbarIcon} from './toolbar_icons.js';
import {createProfileEditorChrome} from './profile_editor_chrome.js';
import {createDimensionAnnotations} from './profile_dimension_model.js';
import {renderDimensionOverlay} from './profile_dimension_overlay.js';
import {buildBatchBindingCandidate,buildBatchUnbindCandidate,coordinateReadout,formatReadout,selectedBindingTargets} from './profile_binding_model.js';
import {createProfileParametersView} from './profile_parameters_view.js';
import {createProfileQuickBind} from './profile_quick_bind.js';
import {createTWVEDQuickPicker} from './twved_quick_picker.js';
import {planProfileParameterEdit} from './twved_parameter_edit.js';
import {planRelationshipDrag} from './twved_relationship_drag.js';
import {describeVertexIntent,describeDimensionIntent} from './twved_intent.js';
import {shapeFields,shapeFieldDimension,resolveShapeProperties,convertShapeToPath} from './semantic_shape2d.js';
import {createSemanticShapeQuickPicker,planShapePropertyAutoBind,planShapePropertyBinding,planShapePropertyUnbind} from './semantic_shape_quick_bind.js';
import {createSemanticShapeDetailedBind,createLengthPropertyDetailedBind} from './semantic_shape_detailed_bind.js';
import {createBooleanDrawCandidate} from './semantic_boolean_authoring.js';
import {moveSemanticShape} from './semantic_shape_move.js';
import {matchingRuleSymbols,ruleFieldText,parseRuleField,evaluatedRuleField,setLocalRuleField,unbindLocalRuleField,repeatHandleGeometry,dragRepeatHandle} from './profile2d_rule_edit.js';
import {cornerValue} from './profile2d_corners.js';
import {cornerField,setCornerMode,setCornerSize,unbindCornerSize,bindCornerSize} from './profile2d_corner_edit.js';
import {moveSelectedElements,resizeSemanticElement,duplicateSelectedElements,alignSelectedElements,distributeSelectedElements,selectedElementBounds} from './profile2d_select_edit.js';
import {isPath2DContract} from './path2d_model.js';
import {attachPath2DWorkspace} from './path2d_workspace.js';
import {constrainOctilinear} from './angle_constraint.js';
import {setBooleanJunctionTreatment} from './profile2d_junctions.js';
import {createShared2D3DPreview} from './shared_2d_3d_preview.js';
import {createJunctionQuickBindPicker,junctionSizeMM} from './profile2d_junction_quick_bind.js';

const NS='http://www.w3.org/2000/svg';
const fmt=x=>Number.isFinite(x)?String(Number(x.toFixed(3))):'—';
const make=(tag,props={})=>{const n=document.createElementNS(NS,tag);for(const [k,v] of Object.entries(props))n.setAttribute(k,String(v));return n;};
const loops=p=>p.elements;
const clone=v=>structuredClone(v);
const empty=()=>document.createElement('div');
let uidSerial=0;
const newUid=(p,prefix)=>{const ids=new Set([p.profileUid,...loops(p).flatMap(l=>[l.elementUid,l.loopUid,...(l.shape?[l.shape.shapeUid]:[]),...l.points.map(x=>x.pointUid)])]);let uid;do{uid=prefix+'_'+Date.now().toString(36)+'_'+(++uidSerial).toString(36);}while(ids.has(uid));return uid;};
export function profileForNode(node){return isProfile2DContract(node?.parameters?.profile2d?.contract)?node.parameters.profile2d:isPath2DContract(node?.parameters?.path2d?.contract)?node.parameters.path2d:null;}
export function inputsForProfileNode(object,node){
 const g=object?.construction,env={};if(!g)return env;
 const dynamic=new Set((g.dynamicPorts||[]).filter(p=>p.nodeId===node.id).map(p=>p.portUid));
 for(const c of g.connections||[]){if(c.toNode!==node.id||!dynamic.has(c.toPort))continue;
  const src=g.nodes.find(n=>n.id===c.fromNode);
  if(src?.operationId!=='rw.operation.input.parameter')continue;
  const def=(g.interfaceParameters||[]).find(p=>p.uid===src.parameters?.parameterUid);
  if(!def||!['length','scalar','integer','angle'].includes(def.valueType))continue;
  const value=object.graphParameterValues?.[def.uid]??def.defaultValue;
  if(Number.isFinite(Number(value)))env[c.toPort]={type:def.valueType,value:Number(value)};
 }return env;
}
export function profileDisplay(profile,inputs={}){const p=resolveProfile2D(profile,inputs);return p.elements.map(l=>({loopUid:l.loopUid,points:l.points.map(pt=>[pt.u,pt.v]),ids:l.points.map(pt=>pt.pointUid)}));}

export function createProfileEditor2D({onCommit,onPathCommit,onParameterCommit,onRemovePathNode,onBack,message=()=>{},workspaceHost,previewViewport,previewRenderer}){
 if(!workspaceHost)throw Error('PROFILE2D_FOCUSED_WORKSPACE_REQUIRED');
 const {pane,outlinePanel,propertiesPanel,rail,updateToolbarOverflow}=createProfileEditorChrome();
 let lease=null;
 const svg=pane.querySelector('.rw-profile-svg'),canvas=pane.querySelector('.rw-profile-2d-body');
 const outline=outlinePanel.querySelector('.rw-profile-loops'),props=propertiesPanel.querySelector('.rw-profile-property-content');
 const note=pane.querySelector('.rw-profile-note'),status=pane.querySelector('.rw-profile-status-text');
 let objectId=null,nodeId=null,model=null,source=null,inputs={},cam={centerR:0,centerZ:0,scale:1};

 let selectedJunctionKey=null,junctionDetailed=false,junctionPicker=null;
 let visualEdit=false,showAllLinked=false,relationshipMode='offset',activeDimension=null,dimensionInput=null;
 let draftCursor=null;
 let symbols=[],bindingDraft=null,shapeBindingDraft=null,ruleBindingDraft=null,cornerBindingDraft=null,pointSizeBindingDraft=null,collapsedLoops=new Set(),selectedShapeCenter=null,elementSelection=new Set(),shapeClipboard=null,quickPicker=null,drawOperation='ADD',tool='vertex',selection=new Set(),activeLoop=null,edge=null,gesture=null,panStart=null,lastClick=null,drawPoints=[],busy=false,commitPromise=null,pendingScene=null,initialFrame=false,openToken=0,snap=false,snapStep=1;
 const pathSession=attachPath2DWorkspace({pane,svg,outline,props,canvas,workspaceHost,onCommit:onPathCommit,onParameterCommit,onRemoveSource:onRemovePathNode,onBack,inputsForNode:inputsForProfileNode,onPreviewFrame:()=>{if(preview.mode!=='3d')frame();if(preview.mode!=='2d')preview.frame3D()},message});
 const preview=createShared2D3DPreview({pane,body:canvas,svg,note,viewport:previewViewport,renderer:previewRenderer,on2DResize:()=>{if(pathSession.active){if(pathSession.needsFrame)pathSession.frame();else pathSession.draw();}else if(model&&!pane.classList.contains('hidden')){if(initialFrame)frame();else draw();}}});
 const size=()=>{const r=svg.getBoundingClientRect();return [Math.max(0,r.width),Math.max(0,r.height)]};
 const ready=()=>size().every(v=>v>=80);
 const local=e=>{const b=svg.getBoundingClientRect();return [e.clientX-b.left,e.clientY-b.top]};
 const world=e=>{const [x,y]=local(e),[w,h]=size();return screenToProfile(x,y,cam,w,h)};
 const setStatus=t=>{status.textContent=t||''};
 const setNote=t=>{note.textContent=t||'';note.classList.toggle('hidden',!t)};
 const snapVal=n=>snap?Math.round(n/snapStep)*snapStep:n;
 const snapPos=p=>p.map(snapVal);
 const dragDelta=(g,e)=>snapPos([world(e)[0]-g.startWorld[0],world(e)[1]-g.startWorld[1]]).map(n=>Number(n.toFixed(3)));
 const dragPlan=(g,e)=>{const [deltaU,deltaV]=dragDelta(g,e);return planRelationshipDrag(g.original,g.selection,inputs,{deltaU,deltaV,relationMode:g.relationMode||'offset'})};
 function closeJunctionPicker(){
  if(!junctionPicker)return;
  const current=junctionPicker;junctionPicker=null;
  document.removeEventListener('pointerdown',current.outside,true);current.root.remove();
 }
 function openJunctionPicker(anchor,event,size){
  closeJunctionPicker();selectedJunctionKey=event.key;
  const picker=createJunctionQuickBindPicker({value:size,symbols,inputs,
   onChoose:ast=>{closeJunctionPicker();commit(setBooleanJunctionTreatment(model,event,event.rule.kind,ast))},
   onMore:()=>{closeJunctionPicker();junctionDetailed=true;renderProperties()},
   onUnbind:()=>{closeJunctionPicker();commit(setBooleanJunctionTreatment(model,event,event.rule.kind,junctionSizeMM(size,inputs)))},
   onCancel:closeJunctionPicker});
  const root=picker.root;document.body.append(root);
  const r=anchor.getBoundingClientRect();root.style.left=Math.max(8,Math.min(window.innerWidth-root.offsetWidth-8,r.left))+'px';
  root.style.top=Math.max(8,Math.min(window.innerHeight-root.offsetHeight-8,r.bottom+5))+'px';
  const outside=e=>{if(!root.contains(e.target)&&e.target!==anchor)closeJunctionPicker()};
  junctionPicker={root,outside};document.addEventListener('pointerdown',outside,true);picker.focus();
 }
 const selected=key=>selection.has(key);
 const key=(l,p)=>l+':'+p;
 const authoredLoop=id=>loops(model).find(l=>l.loopUid===id);
 const authoredPoint=(l,id)=>authoredLoop(l)?.points.find(p=>p.pointUid===id);
 const resolved=profile=>profileDisplay(profile||model,inputs);
 const allPairs=ls=>ls.flatMap(l=>l.points);
 function frame(){if(pathSession.active){pathSession.frame();return;}if(!ready()){initialFrame=true;return;}try{const ls=resolved();const evaluated=resolveProfile2D(model,inputs);const points=[...allPairs(ls),...evaluated.regions.flatMap(r=>[r.outerLoop,...r.holes].flatMap(l=>l.points.map(p=>[p.u,p.v])))];cam=frameProfile(points,...size());initialFrame=false;setNote('')}catch(e){setNote('PROFILE2D · '+String(e.message||e));}draw()}
 function validatePreview(candidate){validateDefinition(candidate);resolveProfile2D(candidate,inputs);return candidate}
 // Read back the canonical snapshot on every scene change (including native Undo/Redo).
 // Never overwrite a gesture or an in-flight Document Command with a stale UI copy.
 function syncDocument(scene){
  if(pathSession.active)return pathSession.sync(scene);
  if(pane.classList.contains('hidden'))return false;
  if(busy){pendingScene=scene;return false;}
  const snapshot=profileSnapshotFromScene(scene,objectId,nodeId);
  if(!snapshot){hide();setStatus('PROFILE 2D · source removed');onBack();return false;}
  const newInputs=inputsForProfileNode(snapshot.object,snapshot.node);
  const changed=JSON.stringify(snapshot.profile)!==JSON.stringify(model);
  const inputsChanged=JSON.stringify(newInputs)!==JSON.stringify(inputs);
  const newSymbols=profileSymbols(snapshot.object,snapshot.node);
  const symbolsChanged=JSON.stringify(newSymbols)!==JSON.stringify(symbols);
  source=snapshot.object;symbols=newSymbols;
  if(!changed&&!inputsChanged&&!symbolsChanged)return false;
  if(gesture){try{svg.releasePointerCapture(gesture.pointerId)}catch{};gesture=null;}
  closeQuickPicker();clearDimensionIntent();drawPoints=[];draftCursor=null;lastClick=null;shapeBindingDraft=null;inputs=newInputs;
  if(changed){model=clone(snapshot.profile);bindingDraft=null;selection=pruneProfileSelection(selection,model);
   if(!loops(model).some(l=>l.loopUid===activeLoop))activeLoop=model.elements[0].loopUid;
   if(!loops(model).some(l=>l.loopUid===selectedShapeCenter&&l.shape))selectedShapeCenter=null;
   elementSelection=new Set([...elementSelection].filter(uid=>loops(model).some(l=>l.loopUid===uid)));}
  pane.querySelector('.rw-profile-label').textContent=(source?.name||objectId)+' / '+nodeId+' · '+(model.elements[0].shape?model.elements[0].shape.kind.toUpperCase():model.elements[0].points.length+' vertices');
  setStatus(changed?'PROFILE SYNCHRONIZED · DOCUMENT':symbolsChanged?'PROFILE PARAMETER LABELS UPDATED':'PROFILE INPUTS UPDATED');renderAll();return true;
 }
 function hide(){
  closeJunctionPicker();preview.detach();
  if(pathSession.active){pathSession.stop();pane.classList.add('hidden');return;}
  selectedShapeCenter=null;selectedJunctionKey=null;junctionDetailed=false;elementSelection.clear();shapeBindingDraft=null;closeQuickPicker();dismissDimensionInput();openToken++;
  if(gesture){try{svg.releasePointerCapture(gesture.pointerId)}catch{}}
  gesture=null;panStart=null;drawPoints=[];draftCursor=null;pendingScene=null;bindingDraft=null;
  pane.classList.add('hidden');
  canvasObserver?.disconnect();toolbarObserver?.disconnect();
  lease?.close();lease=null;
 }
 function commit(candidate,after){if(busy)return false;
  try{validatePreview(candidate)}catch(e){setStatus('INVALID PREVIEW · '+String(e.message||e));draw();return false}
  if(JSON.stringify(candidate)===JSON.stringify(model))return false;
  const previous=model;model=candidate;busy=true;renderAll();
  const token=openToken;
  commitPromise=Promise.resolve().then(()=>onCommit(objectId,nodeId,clone(candidate)))
   .then(result=>{if(result==null)throw Error('DOCUMENT_REJECTED');if(token===openToken){setStatus('PROFILE UPDATED');after?.();renderAll();}return result})
   .catch(e=>{if(token===openToken){model=previous;setStatus('REJECTED · '+String(e.message||e));renderAll();}return null})
   .then(result=>{busy=false;if(token===openToken){syncDocument(pendingScene||result);pendingScene=null;}return result})
   .finally(()=>{commitPromise=null;busy=false;});return true;
 }
 function clearDimensionIntent(){activeDimension=null;dismissDimensionInput();}
 function pickLoop(i){closeQuickPicker();clearDimensionIntent();activeLoop=i;selectedShapeCenter=authoredLoop(i)?.shape?i:null;elementSelection=new Set([i]);selection.clear();bindingDraft=null;shapeBindingDraft=null;cornerBindingDraft=null;ruleBindingDraft=null;renderAll()}
 function pointText(p,k){return coordinateToText(p[k],symbols)}
 // The compact picker is a transient overlay, not an additional Shell workspace.
 function closeQuickPicker(){
  if(!quickPicker)return;
  const session=quickPicker;quickPicker=null;
  document.removeEventListener('pointerdown',session.outside,true);
  const restoreFocus=session.root.contains(document.activeElement);
  session.root.remove();
  if(restoreFocus&&!pane.classList.contains('hidden'))pane.focus({preventScroll:true});
 }
 function openDetailedBind(axis,portUid=null,entry=null,count=1){
  closeQuickPicker();shapeBindingDraft=null;ruleBindingDraft=null;cornerBindingDraft=null;
  bindingDraft={axis,portUid,initialMultiplier:entry?.multiplier??1,
   initialOffsetMM:count===1?(entry?.offsetMM??0):0};
  renderProperties();
  setStatus('BIND EDITOR · manual multiplier and offset');
 }
 function startBind(axis,portUid=null,anchor=null){
  if(busy)return;
  const targets=selectedBindingTargets(model,selection,axis);
  if(!targets.length){setStatus('QUICK BIND · select a vertex first');return;}
  const valid=symbols.filter(s=>s.connected&&s.type==='length');
  if(!valid.length&&!targets.some(t=>typeof authoredPoint(t.loopUid,t.pointUid)?.[t.axis]!=='number')){setStatus('QUICK BIND · connect a Length Parameter in Construction');return;}
  closeQuickPicker();bindingDraft=null;shapeBindingDraft=null;ruleBindingDraft=null;cornerBindingDraft=null;
  const position=anchor?.getBoundingClientRect?.()||anchor||null;
  const picker=createTWVEDQuickPicker({profile:model,inputs,symbols,targets,
   onUnbind:()=>{if(unbind(axis,targets))closeQuickPicker()},
   onChoose:plan=>{
    if(busy)return;
    if(commit(plan.profile)){
     closeQuickPicker();
     setStatus('AUTO BIND · '+plan.entries.length+' coordinate'+(plan.entries.length===1?'':'s')+' · native commit');
    }
   },
   onMore:({portUid:uid,entry,count})=>openDetailedBind(axis,uid,entry,count),
   onCancel:()=>{closeQuickPicker();setStatus('QUICK BIND · cancelled')}
  });
  document.body.append(picker.root);
  // Fixed-position popover remains visible despite the narrow Outline scroller.
  const width=picker.root.getBoundingClientRect().width||294;
  const height=picker.root.getBoundingClientRect().height||200;
  const viewportWidth=window.innerWidth,viewportHeight=window.innerHeight;
  const left=Math.max(6,Math.min(viewportWidth-width-6,(position?.right??viewportWidth/2)+8));
  const top=Math.max(6,Math.min(viewportHeight-height-6,position?.top??viewportHeight/3));
  picker.root.style.left=left+'px';picker.root.style.top=top+'px';
  const outside=e=>{if(!picker.root.contains(e.target))closeQuickPicker()};
  quickPicker={root:picker.root,outside};
  document.addEventListener('pointerdown',outside,true);
  picker.focus();
 }
 function unbind(axis,targets){
  if(busy)return false;
  try{const candidate=buildBatchUnbindCandidate(model,targets,inputs);const ok=commit(candidate);if(ok){bindingDraft=null;setStatus('UNBIND · frozen current coordinates as mm literals')}return ok}
  catch(err){setStatus('UNBIND · '+String(err.message||err));return false}
 }
 function applyBind(ast,targets){
  try{const candidate=buildBatchBindingCandidate(model,targets,ast);
   if(!commit(candidate))return;
   bindingDraft=null;
  }catch(err){setStatus('QUICK BIND · '+String(err.message||err))}
 }
 function shapeFieldText(value,field){return field==='sides'?repeatFieldToText(value,'count',symbols):field==='rotation'?repeatFieldToText(value,'stepAngle',symbols):coordinateToText(value,symbols)}
 function parseShapeFieldText(text,field){return field==='sides'?parseRepeatField(text,'count',symbols,inputs):field==='rotation'?parseRepeatField(text,'stepAngle',symbols,inputs):parseCoordinate(text,symbols)}
 function setShapeField(loopUid,field,text){
  if(busy)return false;try{const value=parseShapeFieldText(text,field),next=clone(model),loop=loops(next).find(l=>l.loopUid===loopUid);
   if(!loop?.shape||!shapeFields(loop.shape).includes(field))throw Error('PROFILE2D_SHAPE_FIELD_MISSING');
   loop.shape[field]=value;return commit(next);
  }catch(error){setStatus('SHAPE PROPERTY · '+String(error.message||error));return false;}
 }
 function selectShapeCenter(loopUid){
  activeLoop=loopUid;selectedShapeCenter=loopUid;elementSelection=new Set([loopUid]);selection.clear();clearDimensionIntent();bindingDraft=null;
  if(!['select','vertex'].includes(tool))tool='select';renderAll();setStatus('CENTER · select or drag the center point · linked coordinates keep their local OFFSET');
 }
 function openShapeDetailedBind(loopUid,field){
  if(busy)return;const l=authoredLoop(loopUid);if(!l?.shape||!shapeFields(l.shape).includes(field))return;
  closeQuickPicker();activeLoop=loopUid;selectedShapeCenter=loopUid;selection.clear();bindingDraft=null;cornerBindingDraft=null;ruleBindingDraft=null;
  shapeBindingDraft={loopUid,field};renderAll();setStatus('BIND EDITOR · '+field.toUpperCase()+' · exact expression, AUTO or UNBIND');
 }
 function unbindShape(loopUid,field){
  if(busy)return false;
  try{const candidate=planShapePropertyUnbind(model,loopUid,field,inputs);
   if(commit(candidate)){shapeBindingDraft=null;closeQuickPicker();setStatus('UNBIND · '+field.toUpperCase()+' frozen at current value');return true}
   return false;
  }catch(error){setStatus('UNBIND · '+String(error.message||error));return false}
 }
 function bindShapeAst(loopUid,field,ast){
  try{const candidate=planShapePropertyBinding(model,loopUid,field,ast,inputs);
   if(commit(candidate)){shapeBindingDraft=null;setStatus('BIND · '+field.toUpperCase()+' updated');return true}return false;
  }catch(error){setStatus('BIND · '+String(error.message||error));return false}
 }
 function openShapeBind(loopUid,field,anchor){
  if(busy)return;const loop=authoredLoop(loopUid);if(!loop?.shape)return;closeQuickPicker();shapeBindingDraft=null;renderProperties();
  const picker=createSemanticShapeQuickPicker({loopUid,field,shape:loop.shape,inputs,symbols,
   onChoose:choice=>{try{const plan=planShapePropertyAutoBind(model,loopUid,field,choice.symbol,inputs);
    if(commit(plan.profile)){closeQuickPicker();setStatus('AUTO BIND · '+field+' → '+choice.symbol.name);}
   }catch(error){setStatus('AUTO BIND · '+String(error.message||error));}},
   onUnbind:()=>unbindShape(loopUid,field),
   onMore:()=>openShapeDetailedBind(loopUid,field),
   onCancel:()=>closeQuickPicker()});
  document.body.append(picker.root);const rect=anchor.getBoundingClientRect(),w=picker.root.getBoundingClientRect().width||294,h=picker.root.getBoundingClientRect().height||200;
  picker.root.style.left=Math.max(6,Math.min(window.innerWidth-w-6,rect.right+8))+'px';picker.root.style.top=Math.max(6,Math.min(window.innerHeight-h-6,rect.top))+'px';
  const outside=e=>{if(!picker.root.contains(e.target))closeQuickPicker()};quickPicker={root:picker.root,outside};document.addEventListener('pointerdown',outside,true);picker.focus();
 }
 function makeShapeFieldCell(loop,fieldName){
  const cell=empty();cell.className='rw-visual-coordinate-cell';
  const shape=loop.shape;
  const input=document.createElement('input');input.type='text';input.autocomplete='off';input.spellcheck=false;
  input.className='rw-profile-coordinate'+(typeof shape[fieldName]==='number'?'':' is-expression');
  input.value=shapeFieldText(shape[fieldName],fieldName);
  input.dataset.shapeLoopUid=loop.loopUid;input.dataset.shapeField=fieldName;
  input.setAttribute('aria-label',shape.kind+' '+fieldName+' coordinate, size or expression in mm');
  input.title='Enter a literal or typed expression · Click property name for exact Bind Editor';
  input.addEventListener('input',()=>{try{const candidate=clone(model);
   loops(candidate).find(l=>l.loopUid===loop.loopUid).shape[fieldName]=parseShapeFieldText(input.value,fieldName);
   validatePreview(candidate);draw(candidate);setStatus('SHAPE PROPERTY PREVIEW · '+fieldName.toUpperCase());
  }catch(error){draw();setStatus('SHAPE · '+String(error.message||error))}});
  input.addEventListener('change',()=>{if(!setShapeField(loop.loopUid,fieldName,input.value))input.value=shapeFieldText(shape[fieldName],fieldName)});
  input.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();input.blur()}if(e.key==='Escape'){e.stopPropagation();input.value=shapeFieldText(shape[fieldName],fieldName);input.blur();draw()}});
  cell.append(input);
  const bind=document.createElement('button');bind.type='button';bind.className='rw-visual-bind-coordinate';bind.innerHTML=toolbarIcon('bind');
  bind.title='QUICK BIND · '+fieldName+' · includes UNBIND when connected';
  bind.setAttribute('aria-label','Quick Bind '+shape.kind+' '+fieldName);
  bind.addEventListener('click',()=>openShapeBind(loop.loopUid,fieldName,bind));cell.append(bind);
  return cell;
 }
 function refreshCenterCoordinateFields(preview,loopUid){
  const semantic=loops(preview).find(l=>l.loopUid===loopUid)?.shape;
  if(!semantic)return;
  for(const input of outline.querySelectorAll('input[data-shape-loop-uid]')){
   if(input.dataset.shapeLoopUid!==loopUid||!['centerU','centerV'].includes(input.dataset.shapeField))continue;
   const field=input.dataset.shapeField;
   input.value=coordinateToText(semantic[field],symbols);
   input.title='CENTER '+field.slice(-1).toUpperCase()+' · '+coordinateReadout(semantic[field],symbols).label;
  }
 }
 function makePairFields(rows,parent,loop){
  for(const pair of rows){
   const row=empty();row.className='rw-p45-pair-row';
   for(const [label,field] of pair){
    const cell=empty();cell.className='rw-p45-pair-field';
    const name=document.createElement('button');name.type='button';name.className='rw-p45-field-label';name.textContent=label;
    name.title='Open detailed Bind Editor';name.addEventListener('click',()=>openShapeDetailedBind(loop.loopUid,field));
    cell.append(name,makeShapeFieldCell(loop,field));row.append(cell);
   }
   parent.append(row);
  }
 }
 function createShapeRows(loop,box){
  const shape=loop.shape;
  const center=document.createElement('div');center.className='rw-profile-vertex-row rw-semantic-center-row'+(selectedShapeCenter===loop.loopUid?' selected':'');
  const point=document.createElement('button');point.type='button';point.className='rw-profile-vertex-pick';point.textContent='Center';
  point.title='Select and drag center on Canvas';point.setAttribute('aria-pressed',String(selectedShapeCenter===loop.loopUid));
  point.addEventListener('click',()=>selectShapeCenter(loop.loopUid));center.append(point);
  center.append(makeShapeFieldCell(loop,'centerU'),makeShapeFieldCell(loop,'centerV'));box.append(center);
  if(shape.kind==='regularPolygon'){
   makePairFields([[['Sides','sides'],['Size','size']],[['Rotation','rotation']]],box,loop);
   const row=empty();row.className='rw-p5-size-modes';row.setAttribute('role','group');row.setAttribute('aria-label','Regular polygon size mode');
   for(const [mode,icon,label] of [['circumradius','size-circumradius','Circumradius · radius to vertex'],['inradius','size-inradius','Inradius · radius to side'],['edge','size-edge','Edge length'],['acrossFlats','size-flats','Across flats · even N only']]){
    const b=document.createElement('button');b.type='button';b.className='rw-p45-icon-button rw-p5-size-button';
    b.innerHTML=toolbarIcon(icon);b.title=label;b.setAttribute('aria-label',label);b.setAttribute('aria-pressed',String(shape.sizeMode===mode));
    try{b.disabled=mode==='acrossFlats'&&resolveShapeProperties(shape,inputs).sides%2!==0;}catch{b.disabled=mode==='acrossFlats'&&typeof shape.sides==='number'&&shape.sides%2!==0;}
    b.addEventListener('click',()=>{const next=clone(model);next.elements.find(e=>e.loopUid===loop.loopUid).shape.sizeMode=mode;
     try{if(!commit(next))renderOutline()}catch(error){setStatus('Size mode · '+String(error.message||error));renderOutline()}});
    row.append(b);
   }box.append(row);
  }
  else if(shape.kind==='rectangle')makePairFields([[['Width','width'],['Height','height']]],box,loop);
  else if(shape.kind==='ellipse')makePairFields([[['Radius U','radiusU'],['Radius V','radiusV']]],box,loop);
  else makePairFields([[['Radius','radius']]],box,loop);
  // Explicit conversion loses semantic shape intent. Keep it in small contextual action.
  const convert=document.createElement('button');convert.type='button';convert.className='rw-p45-convert';convert.innerHTML=toolbarIcon('convert-path');
  convert.title='CONVERT TO EDITABLE PATH · freeze semantic shape as vertices';convert.setAttribute('aria-label','Convert to editable path');
  convert.addEventListener('click',()=>{try{const next=clone(model),source=loops(next).find(l=>l.loopUid===loop.loopUid),path=convertShapeToPath(source,inputs);Object.assign(source,path);delete source.shape;commit(next,()=>{selection.clear();selectedShapeCenter=null;shapeBindingDraft=null;tool='vertex'});}catch(err){setStatus('Convert · '+String(err.message||err))}});
  const tools=empty();tools.className='rw-p45-figure-actions';tools.append(convert);box.append(tools);
 }
 function updateRuleField(elementUid,kind,field,value){
  try{const next=setLocalRuleField(model,elementUid,kind,field,value,inputs);if(commit(next))setStatus('Modifier · '+field+' updated');return true}
  catch(error){setStatus('Modifier · '+String(error.message||error));return false;}
 }
 function openRuleDetailedBind(loopUid,kind,field){closeQuickPicker();bindingDraft=null;shapeBindingDraft=null;cornerBindingDraft=null;ruleBindingDraft={loopUid,kind,field};renderProperties();}
 function openRuleQuickBind(loopUid,kind,field,anchor){
  const l=authoredLoop(loopUid),rule=l?.[kind];if(!rule||busy)return;
  closeQuickPicker();const root=document.createElement('section');root.className='rw-twved-picker';root.setAttribute('role','dialog');
  root.setAttribute('aria-label','Quick Bind '+kind+' '+field);
  const title=empty();title.className='rw-twved-picker-heading';title.textContent='Quick Bind · '+field;root.append(title);
  const list=empty();list.className='rw-twved-picker-list';root.append(list);
  for(const symbol of matchingRuleSymbols(symbols,kind,field)){
   const b=document.createElement('button');b.type='button';b.className='rw-twved-picker-choice';
   b.textContent=symbol.name+' · '+Number(symbol.value).toFixed(2);b.title='Bind modifier field to '+symbol.name;
   b.addEventListener('click',()=>{if(updateRuleField(l.elementUid,kind,field,{input:symbol.portUid}))closeQuickPicker()});list.append(b);
  }
  if(!list.children.length){const hint=empty();hint.className='rw-twved-picker-hint';hint.textContent='No connected parameter of the required dimension';list.append(hint)}
  const footer=empty();footer.className='rw-twved-picker-footer';
  if(typeof rule[field]!=='number'){
   const unbind=document.createElement('button');unbind.type='button';unbind.textContent='Unbind';unbind.addEventListener('click',()=>{
    try{if(commit(unbindLocalRuleField(model,l.elementUid,kind,field,inputs)))closeQuickPicker();}
    catch(error){setStatus('Unbind · '+String(error.message||error))}
   });footer.append(unbind);
  }
  const more=document.createElement('button');more.type='button';more.textContent='More…';more.addEventListener('click',()=>openRuleDetailedBind(loopUid,kind,field));footer.append(more);
  const close=document.createElement('button');close.type='button';close.textContent='Close';close.addEventListener('click',closeQuickPicker);footer.append(close);root.append(footer);
  document.body.append(root);const rect=anchor.getBoundingClientRect(),w=root.getBoundingClientRect().width||280,h=root.getBoundingClientRect().height||200;
  root.style.left=Math.max(6,Math.min(window.innerWidth-w-6,rect.right+6))+'px';root.style.top=Math.max(6,Math.min(window.innerHeight-h-6,rect.top))+'px';
  const outside=e=>{if(!root.contains(e.target))closeQuickPicker()};quickPicker={root,outside};document.addEventListener('pointerdown',outside,true);root.querySelector('button')?.focus({preventScroll:true});
 }
 function ruleFieldCell(loop,kind,field,label){
  const cell=empty();cell.className='rw-p45-pair-field';const name=document.createElement('button');name.type='button';name.className='rw-p45-field-label';name.textContent=label;
  name.title='Open exact formula editor';name.addEventListener('click',()=>openRuleDetailedBind(loop.loopUid,kind,field));cell.append(name);
  const value=empty();value.className='rw-visual-coordinate-cell';const input=document.createElement('input');input.type='text';input.className='rw-profile-coordinate';input.spellcheck=false;input.autocomplete='off';
  input.value=ruleFieldText(loop[kind][field],kind,field,symbols);input.title='Number or typed expression; original AST is preserved';
  input.setAttribute('aria-label',kind+' '+field+' parameter');input.addEventListener('change',()=>{
   try{const parsed=parseRuleField(input.value,kind,field,symbols,inputs);if(!updateRuleField(loop.elementUid,kind,field,parsed))input.value=ruleFieldText(loop[kind][field],kind,field,symbols)}
   catch(error){setStatus('Modifier · '+String(error.message||error));input.value=ruleFieldText(loop[kind][field],kind,field,symbols)}
  });input.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();input.blur()}if(e.key==='Escape'){e.stopPropagation();input.value=ruleFieldText(loop[kind][field],kind,field,symbols);input.blur()}});
  value.append(input);const bind=document.createElement('button');bind.type='button';bind.className='rw-visual-bind-coordinate';bind.innerHTML=toolbarIcon('bind');bind.title='Quick Bind · '+field;
  bind.addEventListener('click',()=>openRuleQuickBind(loop.loopUid,kind,field,bind));value.append(bind);cell.append(value);return cell;
 }
 function updateCornerMode(loop,kind){
  try{const p=setCornerMode(model,loop.elementUid,kind,inputs);if(commit(p))setStatus('Corners · '+kind)}
  catch(error){setStatus('Corners · '+String(error.message||error))}
 }
 function updateCornerSize(loop,text){
  try{const value=parseCoordinate(text,symbols),p=setCornerSize(model,loop.elementUid,value,inputs);
   if(!commit(p))renderOutline();return true;
  }catch(error){setStatus('Corners · '+String(error.message||error));renderOutline();return false;}
 }
 function openCornerDetailedBind(loopUid){closeQuickPicker();bindingDraft=null;shapeBindingDraft=null;ruleBindingDraft=null;cornerBindingDraft={loopUid};renderProperties();}
 function openCornerQuickBind(loop,anchor){
  if(!loop.cornerTreatment||busy)return;closeQuickPicker();
  const root=document.createElement('section');root.className='rw-twved-picker';root.setAttribute('role','dialog');root.setAttribute('aria-label','Quick Bind corner size');
  const title=empty();title.className='rw-twved-picker-heading';title.textContent='Quick Bind · '+loop.cornerTreatment.kind;root.append(title);
  const list=empty();list.className='rw-twved-picker-list';root.append(list);
  for(const symbol of symbols.filter(s=>s.connected&&s.type==='length')){
   const b=document.createElement('button');b.type='button';b.className='rw-twved-picker-choice';b.textContent=symbol.name+' · '+Number(symbol.value).toFixed(2)+' mm';
   b.addEventListener('click',()=>{try{if(commit(bindCornerSize(model,loop.elementUid,symbol,inputs)))closeQuickPicker();}catch(error){setStatus('Corner bind · '+String(error.message||error))}});list.append(b);
  }
  if(!list.children.length){const hint=empty();hint.className='rw-twved-picker-hint';hint.textContent='No connected length parameters';list.append(hint)}
  const footer=empty();footer.className='rw-twved-picker-footer';
  if(typeof loop.cornerTreatment[cornerField(loop.cornerTreatment)]!=='number'){
   const b=document.createElement('button');b.type='button';b.textContent='Unbind';b.addEventListener('click',()=>{try{if(commit(unbindCornerSize(model,loop.elementUid,inputs)))closeQuickPicker()}catch(error){setStatus('Unbind · '+String(error.message||error))}});footer.append(b);
  }
  const detail=document.createElement('button');detail.type='button';detail.textContent='More…';detail.addEventListener('click',()=>{closeQuickPicker();openCornerDetailedBind(loop.loopUid)});footer.append(detail);
  const close=document.createElement('button');close.type='button';close.textContent='Close';close.addEventListener('click',closeQuickPicker);footer.append(close);root.append(footer);document.body.append(root);
  const rect=anchor.getBoundingClientRect(),w=root.getBoundingClientRect().width||280,h=root.getBoundingClientRect().height||200;
  root.style.left=Math.max(6,Math.min(window.innerWidth-w-6,rect.right+6))+'px';root.style.top=Math.max(6,Math.min(window.innerHeight-h-6,rect.top))+'px';
  const outside=e=>{if(!root.contains(e.target))closeQuickPicker()};quickPicker={root,outside};document.addEventListener('pointerdown',outside,true);root.querySelector('button')?.focus({preventScroll:true});
 }
 function cornerRows(loop,box){
  if(loop.shape&&['circle','ellipse'].includes(loop.shape.kind))return;
  const section=empty();section.className='rw-p5-corners';const header=empty();header.className='rw-p5-corners-header';
  const title=empty();title.className='rw-p45-field-label';title.textContent='Corners';header.append(title);
  for(const [mode,icon,label] of [['none','corner-none','Sharp'],['fillet','corner-fillet','Fillet'],['chamfer','corner-chamfer','Chamfer']]){
   const b=document.createElement('button');b.type='button';b.className='rw-p45-icon-button';b.innerHTML=toolbarIcon(icon);
   b.title=label;b.setAttribute('aria-label',label+' all corners');b.setAttribute('aria-pressed',String((loop.cornerTreatment?.kind||'none')===mode));
   b.addEventListener('click',()=>updateCornerMode(loop,mode));header.append(b);
  }section.append(header);
  if(loop.cornerTreatment){const t=loop.cornerTreatment,field=cornerField(t);
   const row=empty();row.className='rw-visual-coordinate-cell rw-p5-corner-field';
   const name=document.createElement('button');name.type='button';name.className='rw-p45-field-label';name.textContent=t.kind==='fillet'?'Radius':'Distance';
   name.title='Open exact Bind Editor';name.addEventListener('click',()=>{openCornerDetailedBind(loop.loopUid)});row.append(name);
   const input=document.createElement('input');input.type='text';input.className='rw-profile-coordinate'+(typeof t[field]==='number'?'':' is-expression');input.value=coordinateToText(t[field],symbols);
   input.setAttribute('aria-label','Corner '+field+' or formula in mm');input.addEventListener('change',()=>updateCornerSize(loop,input.value));
   input.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();input.blur()}if(e.key==='Escape'){e.stopPropagation();input.value=coordinateToText(t[field],symbols);input.blur()}});row.append(input);
   const bind=document.createElement('button');bind.type='button';bind.className='rw-visual-bind-coordinate';bind.innerHTML=toolbarIcon('bind');bind.title='Quick Bind';
   bind.addEventListener('click',()=>openCornerQuickBind(loop,bind));row.append(bind);section.append(row);
  }box.append(section);
 }
 function modifierRows(loop,box){
  const section=empty();section.className='rw-p45-modifiers';
  const actions=empty();actions.className='rw-p45-modifier-actions';
  const localButtons=[['mirror','mirror','Mirror'],['linear','repeat-linear','Linear'],['radial','repeat-radial','Radial']];
  for(const [kind,icon,label] of localButtons){
   const button=document.createElement('button');button.type='button';button.className='rw-p45-icon-button';button.innerHTML=toolbarIcon(icon);button.title=label;button.setAttribute('aria-label',label+' this figure');
   const active=kind==='mirror'?loop.mirror?.enabled:loop.repeat?.enabled&&loop.repeat.kind===kind;
   button.setAttribute('aria-pressed',String(Boolean(active)));button.dataset.profileRepeat=kind!=='mirror'?kind:'';
   button.addEventListener('click',()=>kind==='mirror'?mirrorToggle('figure',loop.elementUid):repeatToggle(kind,loop.elementUid));actions.append(button);
  }
  section.append(actions);
  if(loop.mirror?.enabled){
   const rule=empty();rule.className='rw-p45-modifier-rule';
   const axis=empty();axis.className='rw-p45-rule-axis';
   for(const a of ['U','V']){const b=document.createElement('button');b.type='button';b.className='rw-p45-axis';b.textContent=a;b.setAttribute('aria-pressed',String(loop.mirror.axis===a));b.addEventListener('click',()=>updateMirrorField(loop.elementUid,'axis',a));axis.append(b)}
   rule.append(axis,ruleFieldCell(loop,'mirror','coordinate','Axis'));section.append(rule);
  }
  if(loop.repeat?.enabled){
   const rule=empty();rule.className='rw-p45-modifier-rule';
   if(loop.repeat.kind==='linear'){
    const axis=empty();axis.className='rw-p45-rule-axis';for(const a of ['U','V']){const b=document.createElement('button');b.type='button';b.className='rw-p45-axis';b.textContent=a;b.setAttribute('aria-pressed',String(loop.repeat.axis===a));b.addEventListener('click',()=>repeatUpdate(loop.elementUid,'axis',a));axis.append(b)}rule.append(axis);
    const pair=empty();pair.className='rw-p45-pair-row';pair.append(ruleFieldCell(loop,'repeat','count','Count'),ruleFieldCell(loop,'repeat','spacing','Spacing'));rule.append(pair);
   }else{
    const pair=empty();pair.className='rw-p45-pair-row';pair.append(ruleFieldCell(loop,'repeat','count','Count'),ruleFieldCell(loop,'repeat','stepAngle','Angle'));rule.append(pair);
    const center=empty();center.className='rw-p45-pair-row';center.append(ruleFieldCell(loop,'repeat','centerU','Center U'),ruleFieldCell(loop,'repeat','centerV','Center V'));rule.append(center);
   }
   section.append(rule);
  }
  box.append(section);
 }

 function coordinateLabel(p,axis){const info=coordinateReadout(p[axis],symbols);
  return info.label+(info.value==null?'':' = '+formatReadout(info.value)+' mm');}

 function editCoordinate(loopUid,pointUid,axis,text){
  if(busy)return false;
  try{
   const value=parseCoordinate(text,symbols);
   const next=clone(model),point=loops(next).find(l=>l.loopUid===loopUid)?.points.find(p=>p.pointUid===pointUid);
   if(!point)throw Error('PROFILE2D_POINT_NOT_FOUND');
   point[axis]=value;
   return commit(next);
  }catch(err){setStatus('EXPRESSION · '+String(err.message||err));return false;}
 }
 function makeCoordinateField(p,loopUid,axis){
  const field=document.createElement('input');field.type='text';field.spellcheck=false;field.autocomplete='off';field.className='rw-profile-coordinate'+(typeof p[axis]==='number'?'':' is-expression');
  field.setAttribute('aria-label',p.pointUid+' '+axis.toUpperCase()+' coordinate or expression');
  field.title=(typeof p[axis]==='number'?'Literal':'Typed expression')+' · '+pointText(p,axis);
  field.value=pointText(p,axis);
  field.addEventListener('input',()=>{
   try{
    const candidate=clone(model),vertex=loops(candidate).find(l=>l.loopUid===loopUid)?.points.find(x=>x.pointUid===p.pointUid);
    if(!vertex)throw Error('PROFILE2D_POINT_NOT_FOUND');
    vertex[axis]=parseCoordinate(field.value,symbols);
    validatePreview(candidate);
    setStatus('EXPRESSION PREVIEW · '+axis.toUpperCase()+' · valid');
    draw(candidate);
   }catch(err){draw();setStatus('EXPRESSION · '+String(err.message||err));}
  });
  field.addEventListener('change',()=>{if(!editCoordinate(loopUid,p.pointUid,axis,field.value))field.value=pointText(p,axis)});
  field.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();field.blur();}if(e.key==='Escape'){e.stopPropagation();e.preventDefault();field.value=pointText(p,axis);field.blur();}});
  return field;
 }
 function mirrorToggle(scope,elementUid=null){
  try{const next=scope==='profile'?toggleProfileMirror(model):toggleElementMirror(model,elementUid);
   if(commit(next))setStatus('MIRROR · '+scope.toUpperCase()+' · native Profile2D commit');
  }catch(error){setStatus('MIRROR · '+String(error.message||error))}
 }
 function updateMirrorField(elementUid,field,value){
  try{const next=setMirrorAxisOrCoordinate(model,elementUid,field,value);
   validatePreview(next);if(commit(next))setStatus('MIRROR · '+field.toUpperCase()+' updated');
  }catch(error){setStatus('MIRROR · '+String(error.message||error))}
 }
 function repeatToggle(kind,elementUid=null){
  const item=loops(model).find(e=>e.elementUid===(elementUid||authoredLoop(activeLoop)?.elementUid));
  if(!item){setStatus('REPEAT · select a figure first');return}
  try{const candidate=setElementRepeat(model,item.elementUid,kind);if(commit(candidate))setStatus('REPEAT · '+kind.toUpperCase()+' · native Profile2D commit')}
  catch(error){setStatus('REPEAT · '+String(error.message||error))}
 }
 function repeatUpdate(elementUid,field,text){
  try{const value=field==='axis'?text:parseRepeatField(text,field,symbols,inputs);
   const candidate=setRepeatField(model,elementUid,field,value);
   validatePreview(candidate);if(commit(candidate))setStatus('REPEAT · '+field.toUpperCase()+' updated');}
  catch(error){setStatus('REPEAT · '+String(error.message||error));renderProperties()}
 }
 function mirrorControl(holder,label,elementUid){
  const rule=holder.mirror;const section=empty();section.className='rw-visual-edit-settings';
  const heading=empty();heading.className='rw-visual-section-title';heading.textContent=label;section.append(heading);
  const toggle=document.createElement('button');toggle.type='button';toggle.className='rw-profile-side-action';
  toggle.textContent=rule?(rule.enabled?'Disable mirror':'Enable mirror'):'Add mirror';
  toggle.setAttribute('aria-pressed',String(Boolean(rule?.enabled)));
  toggle.addEventListener('click',()=>mirrorToggle(elementUid?'figure':'profile',elementUid));section.append(toggle);
  if(rule){
   const axes=empty();axes.className='rw-visual-coordinate-actions';
   for(const axis of ['U','V']){const b=document.createElement('button');b.type='button';b.className='rw-twved-relation-mode';b.textContent=axis+' = CONST';b.title=axis==='U'?'Mirror across vertical U = constant':'Mirror across horizontal V = constant';b.setAttribute('aria-pressed',String(rule.axis===axis));
    b.addEventListener('click',()=>updateMirrorField(elementUid,'axis',axis));axes.append(b)}section.append(axes);
   const row=empty();row.className='rw-profile-prop-row';const name=document.createElement('span');name.textContent=rule.axis+' axis · mm';
   const input=document.createElement('input');input.type='text';input.className='rw-profile-coordinate';input.spellcheck=false;input.autocomplete='off';input.value=coordinateToText(rule.coordinate,symbols);
   input.title='Mirror line coordinate · literal mm or typed expression';input.setAttribute('aria-label',label+' mirror axis coordinate');
   input.addEventListener('change',()=>{try{const value=parseCoordinate(input.value,symbols);updateMirrorField(elementUid,'coordinate',value)}catch(error){input.value=coordinateToText(rule.coordinate,symbols);setStatus('MIRROR · '+String(error.message||error))}});
   input.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();input.blur()}if(e.key==='Escape'){e.stopPropagation();input.value=coordinateToText(rule.coordinate,symbols);input.blur()}});
   row.append(name,input);section.append(row);
  }
  return section;
 }
 function updatePointMode(pointUid,mode,size){
  if(busy)return;
  try{const candidate=setPointBehavior(model,pointUid,mode,size);validatePreview(candidate);
   if(commit(candidate,()=>{setStatus('Point · '+mode);}))renderAll();
  }catch(error){setStatus('Point behavior · '+String(error.message||error));renderOutline()}
 }
 // P5.3: authored Polygon point size Bind shares the ordinary Length AST/Document path.
 function profilePointSizeValue(uid){
  const point=model.elements.flatMap(e=>e.points).find(p=>p.pointUid===uid);
  if(!point||!['fillet','chamfer'].includes(point.treatment?.kind))throw Error('PROFILE2D_POINT_SIZE_NOT_FOUND');
  const value=point.treatment.kind==='fillet'?point.treatment.radiusMm:point.treatment.setbackMm;
  const q=typeof value==='number'?{type:'length',value}:evaluateExpression(value,inputs);
  if(q.type!=='length'||!Number.isFinite(q.value)||q.value<=0)throw Error('PROFILE2D_POINT_SIZE_DIMENSION');
  return {point,value,resolved:q.value};
 }
 function setProfilePointSize(uid,value){try{const {point}=profilePointSizeValue(uid);updatePointMode(uid,point.treatment.kind,value)}catch(error){setStatus('Point size · '+String(error.message||error))}}
 function openPointSizeDetailedBind(uid){closeQuickPicker();pointSizeBindingDraft={uid};renderProperties()}
 function openPointSizeQuickBind(uid,anchor){
  if(busy)return;closeQuickPicker();const {value}=profilePointSizeValue(uid);
  const root=document.createElement('section');root.className='rw-twved-picker';root.setAttribute('role','dialog');root.setAttribute('aria-label','Quick Bind point size');
  const head=empty();head.className='rw-twved-picker-heading';head.textContent='Quick Bind · Point size';root.append(head);
  const choices=empty();choices.className='rw-twved-picker-list';root.append(choices);
  for(const sym of symbols.filter(s=>s.connected&&s.type==='length')){
   const b=document.createElement('button');b.type='button';b.className='rw-twved-picker-choice';b.textContent=sym.name+' · '+Number(sym.value).toFixed(2)+' mm';
   b.addEventListener('click',()=>{setProfilePointSize(uid,{input:sym.portUid});closeQuickPicker()});choices.append(b);
  }
  if(!choices.children.length){const hint=empty();hint.className='rw-twved-picker-hint';hint.textContent='No connected length parameters';choices.append(hint)}
  const footer=empty();footer.className='rw-twved-picker-footer';
  if(typeof value!=='number'){
   const b=document.createElement('button');b.type='button';b.textContent='Unbind';b.addEventListener('click',()=>{setProfilePointSize(uid,profilePointSizeValue(uid).resolved);closeQuickPicker()});footer.append(b);
  }
  const more=document.createElement('button');more.type='button';more.textContent='More…';more.addEventListener('click',()=>{closeQuickPicker();openPointSizeDetailedBind(uid)});footer.append(more);
  const dismiss=document.createElement('button');dismiss.type='button';dismiss.textContent='Close';dismiss.addEventListener('click',closeQuickPicker);footer.append(dismiss);root.append(footer);document.body.append(root);
  const rect=anchor.getBoundingClientRect(),w=root.getBoundingClientRect().width||280,h=root.getBoundingClientRect().height||200;
  root.style.left=Math.max(6,Math.min(window.innerWidth-w-6,rect.right+6))+'px';root.style.top=Math.max(6,Math.min(window.innerHeight-h-6,rect.top))+'px';
  const outside=e=>{if(!root.contains(e.target))closeQuickPicker()};quickPicker={root,outside};document.addEventListener('pointerdown',outside,true);root.querySelector('button')?.focus({preventScroll:true});
 }
 function pointBehaviorRows(loop,p,parent){
  const t=p.treatment||{kind:'corner'};
  const row=empty();row.className='rw-p52-point-mode-row';row.setAttribute('role','group');row.setAttribute('aria-label','Point '+p.pointUid+' curve behavior');
  const title=empty();title.className='rw-p52-point-mode-title';title.textContent='Point mode';row.append(title);
  for(const [kind,icon,label] of [['sharp','corner-none','Sharp'],['fillet','corner-fillet','Fillet'],['chamfer','corner-chamfer','Chamfer'],['smooth','point-smooth','Smooth']]){
   const b=document.createElement('button');b.type='button';b.className='rw-p45-icon-button';b.innerHTML=toolbarIcon(icon);
   b.setAttribute('aria-label',label+' '+p.pointUid);b.title=label+' · '+p.pointUid;
   b.setAttribute('aria-pressed',String((t.kind==='corner'?'sharp':t.kind)===kind));
   b.addEventListener('click',()=>updatePointMode(p.pointUid,kind));row.append(b);
  }
  if(loop.cornerTreatment){const reset=document.createElement('button');reset.type='button';reset.textContent='Inherit';reset.title='Use figure corner treatment';
   reset.className='rw-p52-point-inherit';reset.addEventListener('click',()=>{
    const candidate=structuredClone(model),target=candidate.elements.flatMap(e=>e.points).find(pt=>pt.pointUid===p.pointUid);
    if(!target)return;target.treatment={kind:'corner'};
    try{validatePreview(candidate);commit(candidate)}catch(error){setStatus('Point · '+String(error.message||error))}
   });row.append(reset);}
  parent.append(row);
  if(['fillet','chamfer'].includes(t.kind)){
   const sizeRow=empty();sizeRow.className='rw-p52-point-size';const label=document.createElement('label');label.textContent=t.kind==='fillet'?'Radius · mm':'Distance · mm';
   const sizeValue=t.kind==='fillet'?t.radiusMm:t.setbackMm;
   const input=document.createElement('input');input.type='text';input.className='rw-profile-coordinate'+(typeof sizeValue==='number'?'':' is-expression');input.value=coordinateToText(sizeValue,symbols);
   input.setAttribute('aria-label',label.textContent+' for '+p.pointUid);
   input.addEventListener('change',()=>{try{setProfilePointSize(p.pointUid,parseCoordinate(input.value,symbols))}catch(error){setStatus('Point size · '+String(error.message||error));input.value=coordinateToText(sizeValue,symbols)}});
   input.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();input.blur()}if(e.key==='Escape'){e.stopPropagation();input.value=coordinateToText(sizeValue,symbols);input.blur()}});
   const bind=document.createElement('button');bind.type='button';bind.className='rw-visual-bind-coordinate';bind.innerHTML=toolbarIcon('bind');bind.title='Quick Bind point '+t.kind+' size';bind.setAttribute('aria-label',bind.title);
   bind.addEventListener('click',()=>openPointSizeQuickBind(p.pointUid,bind));
   sizeRow.append(label,input,bind);parent.append(sizeRow);
  }
 }
 function renderOutline(){outline.replaceChildren();for(const l of loops(model)){
  const box=empty();box.className='rw-profile-loop-group rw-p45-figure'+(l.enabled===false?' is-disabled':'');
  const heading=empty();heading.className='rw-profile-loop-headrow';
  const expand=document.createElement('button');expand.type='button';expand.className='rw-p45-icon-button rw-p45-expand';
  const collapsed=collapsedLoops.has(l.loopUid);expand.innerHTML=toolbarIcon(collapsed?'chevron-right':'chevron-down');expand.title=collapsed?'Expand figure':'Collapse figure';
  expand.setAttribute('aria-expanded',String(!collapsed));expand.addEventListener('click',()=>{collapsed?collapsedLoops.delete(l.loopUid):collapsedLoops.add(l.loopUid);renderOutline()});heading.append(expand);
  const type=document.createElement('span');type.className='rw-p45-type';type.innerHTML=toolbarIcon(l.shape?.kind==='regularPolygon'?'regular-polygon':l.shape?.kind||'polygon');type.title=l.shape?.kind||'polygon';heading.append(type);
  const header=document.createElement('button');header.className='rw-profile-loop-button'+(elementSelection.has(l.loopUid)||l.loopUid===activeLoop?' active':'');
  header.textContent=l.shape?(l.shape.kind==='regularPolygon'?'Regular polygon':l.shape.kind[0].toUpperCase()+l.shape.kind.slice(1))+' '+l.loopUid.split('_').at(-1):'Polygon '+l.loopUid.split('_').at(-1);
  header.title=l.loopUid;header.addEventListener('click',e=>{if(e.shiftKey&&tool==='select'){elementSelection.has(l.loopUid)?elementSelection.delete(l.loopUid):elementSelection.add(l.loopUid);activeLoop=l.loopUid;renderAll()}else pickLoop(l.loopUid)});heading.append(header);
  const role=document.createElement('button');role.type='button';role.className='rw-profile-role-toggle rw-p45-icon-button';role.innerHTML=toolbarIcon(l.operation==='ADD'?'boolean-add':'boolean-subtract');
  role.title=l.operation==='ADD'?'Add · click to subtract':'Subtract · click to add';role.setAttribute('aria-label','Boolean '+l.operation);
  role.addEventListener('click',()=>{try{if(commit(setElementOperation(model,l.elementUid,l.operation==='ADD'?'SUBTRACT':'ADD')))setStatus('Boolean role · '+l.elementUid)}catch(err){setStatus('Boolean role · '+String(err.message||err))}});heading.append(role);
  const enabled=document.createElement('button');enabled.type='button';enabled.className='rw-p45-icon-button';enabled.innerHTML=toolbarIcon(l.enabled===false?'eye-off':'eye');
  enabled.title=l.enabled===false?'Enable figure':'Disable figure';enabled.setAttribute('aria-label',enabled.title);enabled.setAttribute('aria-pressed',String(l.enabled!==false));
  enabled.addEventListener('click',()=>{try{commit(setProfileElementEnabled(model,l.elementUid,l.enabled===false))}catch(error){setStatus('Visibility · '+String(error.message||error))}});heading.append(enabled);box.append(heading);
  if(!collapsed){
   const body=empty();body.className='rw-p45-figure-body';
   if(l.shape)createShapeRows(l,body);
   else for(const [i,p] of l.points.entries()){
    const row=document.createElement('div');row.className='rw-profile-vertex-row'+(selected(key(l.loopUid,p.pointUid))?' selected':'')+(isDrivenPoint(p)?' driven':'');
    const b=document.createElement('button');b.className='rw-profile-vertex-pick';b.setAttribute('aria-pressed',String(selected(key(l.loopUid,p.pointUid))));b.textContent='P'+(i+1);b.title=p.pointUid+(isDrivenPoint(p)?' · linked':'');
    b.addEventListener('click',e=>{activeLoop=l.loopUid;const k=key(l.loopUid,p.pointUid);if(e.shiftKey){selected(k)?selection.delete(k):selection.add(k)}else {selection=new Set([k])}clearDimensionIntent();tool='vertex';bindingDraft=null;renderAll()});row.append(b);
    for(const axis of ['u','v']){const cell=empty();cell.className='rw-visual-coordinate-cell';cell.dataset.profileBindTarget='';cell.dataset.bindLoopUid=l.loopUid;cell.dataset.bindPointUid=p.pointUid;cell.dataset.bindAxis=axis;
     const field=makeCoordinateField(p,l.loopUid,axis);field.title=coordinateLabel(p,axis);cell.append(field);
     const bind=document.createElement('button');bind.type='button';bind.className='rw-visual-bind-coordinate';bind.title='Quick Bind '+axis.toUpperCase();bind.setAttribute('aria-label','Quick Bind '+axis.toUpperCase());bind.innerHTML=toolbarIcon('bind');
     bind.addEventListener('click',()=>{const anchor=bind.getBoundingClientRect();activeLoop=l.loopUid;selection=new Set([key(l.loopUid,p.pointUid)]);renderAll();startBind(axis,null,anchor)});cell.append(bind);row.append(cell)}body.append(row);if(selected(key(l.loopUid,p.pointUid)))pointBehaviorRows(l,p,body);
   }
   cornerRows(l,body);
   modifierRows(l,body);
   box.append(body);
  }else{
   const summary=empty();summary.className='rw-p45-collapsed-summary';const badges=[];
   if(l.shape?.kind==='regularPolygon')badges.push('N = '+(typeof l.shape.sides==='number'?l.shape.sides:'bound'));
   if(l.mirror?.enabled)badges.push('Mirror');if(l.repeat?.enabled)badges.push(l.repeat.kind==='linear'?'Linear repeat':'Radial repeat');
   if(badges.length)summary.textContent=badges.join(' · ');if(badges.length)box.append(summary);
  }
  outline.append(box);
 }}

 function dismissDimensionInput(){if(dimensionInput){const el=dimensionInput;dimensionInput=null;el.remove();}}
 function openDimensionInput(annotation,position){
  dismissDimensionInput();if(!annotation.edit||busy)return;
  const input=document.createElement('input');input.type='number';input.step='any';input.className='rw-visual-dimension-inline';
  input.value=String(annotation.valueMM);input.setAttribute('aria-label','Edit dimension '+annotation.label+' in millimeters');
  input.title='Enter to apply · Esc to cancel · mm';
  const rect=canvas.getBoundingClientRect(),svgRect=svg.getBoundingClientRect();
  input.style.left=Math.min(rect.width-65,Math.max(65,position.x+svgRect.left-rect.left))+'px';
  input.style.top=Math.min(rect.height-22,Math.max(22,position.y+svgRect.top-rect.top))+'px';
  input.addEventListener('pointerdown',e=>e.stopPropagation());
  input.addEventListener('keydown',e=>{e.stopPropagation();
   if(e.key==='Escape'){e.preventDefault();dismissDimensionInput();svg.focus({preventScroll:true})}
   if(e.key==='Enter'){e.preventDefault();const requested=input.value;dismissDimensionInput();void applyDimensionEdit(annotation,requested)}
  });
  input.addEventListener('blur',()=>{if(dimensionInput===input)dismissDimensionInput()});
  canvas.append(input);dimensionInput=input;input.focus({preventScroll:true});input.select();
 }
 async function applyDimensionEdit(annotation,rawValue){
  if(busy)return;
  let command;
  try{const value=Number(rawValue);if(!String(rawValue).trim())throw Error('DIMENSION_VALUE_REQUIRED');
   command=calculateDimensionEdit(annotation.edit,value,model,inputs,symbols);
  }catch(e){setStatus('VISUAL EDIT · '+String(e.message||e));return;}
  if(command.kind==='profile'){commit(command.profile);return;}
  if(typeof onParameterCommit!=='function'){setStatus('VISUAL EDIT · PARAMETER_COMMAND_UNAVAILABLE');return;}
  const token=openToken;busy=true;
  setStatus('VISUAL EDIT · committing '+annotation.edit.name);
  commitPromise=Promise.resolve().then(()=>onParameterCommit(objectId,command.parameterUid,command.value))
   .then(result=>{if(!result?.objects)throw Error('DIMENSION_DOCUMENT_REJECTED');return result})
   .catch(e=>{if(token===openToken)setStatus('VISUAL EDIT · REJECTED · '+String(e.message||e));return null})
   .then(result=>{busy=false;if(token===openToken){if(pendingScene||result)syncDocument(pendingScene||result);pendingScene=null;
    if(result)setStatus('VISUAL EDIT · '+annotation.edit.name+' = '+command.value+' mm');}return result})
   .finally(()=>{busy=false;commitPromise=null});
 }
 async function applyLiveParameter(symbol,rawValue,field){
  if(busy){setStatus('PARAMETERS · document busy');return;}
  let plan;
  try{plan=planProfileParameterEdit(symbol,rawValue,model,inputs)}
  catch(error){if(field)field.value=String(symbol.value);setStatus('PARAMETERS · '+String(error.message||error));return;}
  if(plan.value===Number(symbol.value))return;
  if(typeof onParameterCommit!=='function'){setStatus('PARAMETERS · PARAMETER_COMMAND_UNAVAILABLE');return;}
  const token=openToken;busy=true;setStatus('PARAMETERS · committing '+symbol.name);
  commitPromise=Promise.resolve().then(()=>onParameterCommit(objectId,plan.parameterUid,plan.value))
   .then(result=>{if(!result?.objects)throw Error('PARAMETER_DOCUMENT_REJECTED');return result})
   .catch(error=>{if(token===openToken){if(field)field.value=String(symbol.value);setStatus('PARAMETERS · REJECTED · '+String(error.message||error));}return null})
   .then(result=>{busy=false;if(token===openToken){if(result||pendingScene)syncDocument(pendingScene||result);pendingScene=null;
     if(result)setStatus('PARAMETERS · '+symbol.name+' = '+plan.value+(symbol.type==='length'?' mm':''));}return result})
   .finally(()=>{busy=false;commitPromise=null});
  return commitPromise;
 }
 function renderProperties(){props.replaceChildren();
  const profileContent=empty(),globalContent=empty(),selectionContent=empty();
  profileContent.className='rw-profile-inspector-content';globalContent.className='rw-profile-inspector-content';selectionContent.className='rw-profile-inspector-content';if(visualEdit){const view=empty();view.className='rw-visual-edit-settings';const line=document.createElement('label');const cb=document.createElement('input');cb.type='checkbox';cb.checked=showAllLinked;cb.addEventListener('change',()=>{showAllLinked=cb.checked;draw()});line.append(cb,document.createTextNode(' SHOW ALL LINKED'));view.append(line);
  const annotation=activeDimension?createDimensionAnnotations(model,inputs,selection,symbols,{showAllLinked}).find(a=>a.id===activeDimension):null;
  if(annotation){const intent=describeDimensionIntent(annotation);const badge=empty();badge.className='rw-twved-intent';badge.setAttribute('role','status');
   const name=empty();name.className='rw-twved-intent-name';name.textContent=intent.operation;badge.append(name);
   const info=empty();info.className='rw-visual-help';info.textContent=intent.explanation;badge.append(info);view.append(badge);
  }else if(selection.size){const intent=describeVertexIntent(model,selection,inputs,relationshipMode);const badge=empty();badge.className='rw-twved-intent';badge.setAttribute('role','status');
   const name=empty();name.className='rw-twved-intent-name';name.textContent=intent.operation;badge.append(name);
   const info=empty();info.className='rw-visual-help';info.textContent=intent.explanation;badge.append(info);view.append(badge);
   if(intent.counts.affine>0){const mode=empty();mode.className='rw-twved-relation-modes';mode.setAttribute('role','group');mode.setAttribute('aria-label','Vertex relationship editing mode');
    for(const [id,label] of [['offset','OFFSET'],['scale','SCALE']]){const button=document.createElement('button');button.type='button';button.textContent=label;button.className='rw-twved-relation-mode';button.setAttribute('aria-pressed',String(relationshipMode===id));
     button.setAttribute('aria-label',id==='scale'?'Scale relationship coefficient':'Edit relationship local offset');button.title=id==='scale'?'Keep Offset and source parameter; modify coefficient':'Keep coefficient and source parameter; modify local Offset';
     button.disabled=id==='scale'&&!intent.canScale;button.addEventListener('click',()=>{if(gesture||busy)return;relationshipMode=id;renderProperties();setStatus(id==='scale'?'SCALE RELATIONSHIP · source value and local Offset preserved':'EDIT OFFSET · parameter and coefficient preserved')});mode.append(button)}
    view.append(mode);
   }
  }else{const help=empty();help.className='rw-visual-help';help.textContent='Select a vertex to edit its relationship, or choose a dimension to edit its source.';view.append(help)}
  const hint=document.createElement('div');hint.className='rw-visual-help';hint.textContent='Vertex drag: literal / OFFSET / explicit SCALE · Dimension: unique source Parameter or read-only';view.append(hint);
  if(activeDimension){try{
   const annotation=createDimensionAnnotations(model,inputs,selection,symbols,{showAllLinked}).find(a=>a.id===activeDimension);
   if(annotation){const section=empty();section.className='rw-visual-dimension-editor';
    const header=empty();header.className='rw-visual-section-title';header.textContent=annotation.label;section.append(header);
    if(annotation.edit){const source=empty();source.className='rw-visual-help';source.textContent=annotation.edit.kind==='parameter'?`EDIT PARAMETER · ${annotation.edit.name} · all dependent points update`:'EDIT COORDINATE · literal mm';section.append(source);
     const field=document.createElement('input');field.type='number';field.step='any';field.className='rw-visual-dimension-value';field.value=String(annotation.valueMM);field.setAttribute('aria-label','New dimension in millimeters');section.append(field);
     const apply=document.createElement('button');apply.type='button';apply.className='rw-profile-side-action';apply.textContent='APPLY DIMENSION';apply.addEventListener('click',()=>void applyDimensionEdit(annotation,field.value));section.append(apply);
     field.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();void applyDimensionEdit(annotation,field.value)}if(e.key==='Escape'){e.stopPropagation();activeDimension=null;renderProperties()}});
     field.addEventListener('input',()=>{try{const preview=calculateDimensionEdit(annotation.edit,Number(field.value),model,inputs,symbols);
      setStatus(preview.kind==='parameter'?`PREVIEW · ${annotation.edit.name} → ${preview.value} mm`:'PREVIEW · literal coordinate')}
      catch(err){setStatus('VISUAL EDIT · '+String(err.message||err))}});
    }else{const reason=empty();reason.className='rw-visual-help';reason.textContent='READ-ONLY · no unique editable parameter. Open source expression or use Quick Bind.';section.append(reason)}
    view.append(section);
   }
  }catch(e){setStatus('VISUAL EDIT · '+String(e.message||e))}}
  selectionContent.append(view)}const title=empty();title.className='rw-profile-prop-title';title.textContent=tool.toUpperCase();selectionContent.append(title);
  const add=(name,value)=>{const div=empty();div.className='rw-profile-prop-row';const a=document.createElement('span');a.textContent=name;const b=document.createElement('strong');b.textContent=String(value);div.append(a,b);selectionContent.append(div)};
  add('Loops',loops(model).length);add('Selected',selection.size);add('Snap',snap?snapStep+' mm':'Off');
  const focus=[...selection][0]?.split(':');if(focus&&selection.size===1){const p=authoredPoint(...focus);if(p){add('Vertex UID',p.pointUid);
   const advanced=document.createElement('details');advanced.className='rw-visual-advanced';
   const summary=document.createElement('summary');summary.textContent='ADVANCED · EDIT EXPRESSION';advanced.append(summary);
   for(const axis of ['u','v']){
    const label=empty();label.className='rw-profile-expression-label';label.textContent=axis.toUpperCase()+' · mm'+(typeof p[axis]==='number'?' · Literal':' · Expression');advanced.append(label);
    const input=makeCoordinateField(p,focus[0],axis);input.classList.add('rw-profile-expression-input');advanced.append(input);
   }
   selectionContent.append(advanced);
   add('Treatment',p.treatment?.kind||'corner');if(isDrivenPoint(p))add('Vertex drag',visualEdit?'Edits local '+(relationshipMode==='scale'?'SCALE':'OFFSET'):'Enable VISUAL EDIT to edit relationship')}
}
  // Semantic properties share the precise TW-VED authoring pattern with Polygon vertices.
  const activeShape=authoredLoop(activeLoop)?.shape;
  if(activeShape&&selectedShapeCenter===activeLoop){
   const heading=empty();heading.className='rw-visual-section-title';heading.textContent=activeShape.kind.toUpperCase()+' · CENTER POINT';selectionContent.append(heading);
   const tools=empty();tools.className='rw-visual-coordinate-actions';
   for(const [field,label] of [['centerU','U'],['centerV','V']]){
    const button=document.createElement('button');button.type='button';button.textContent='BIND CENTER '+label;
    button.setAttribute('aria-label','Edit center '+label+' exact binding');button.addEventListener('click',()=>openShapeDetailedBind(activeLoop,field));tools.append(button);
   }selectionContent.append(tools);
  }
  if(shapeBindingDraft){
   const {loopUid,field}=shapeBindingDraft;
   const edited=authoredLoop(loopUid)?.shape;
   if(edited&&shapeFields(edited).includes(field)){
    selectionContent.append(createSemanticShapeDetailedBind({shape:edited,field,symbols,inputs,
     onApply:ast=>bindShapeAst(loopUid,field,ast),onExpression:value=>{if(typeof value==='number'){if(setShapeField(loopUid,field,String(value)))shapeBindingDraft=null}else bindShapeAst(loopUid,field,value)},onUnbind:()=>unbindShape(loopUid,field),
     onCancel:()=>{shapeBindingDraft=null;renderProperties()}}));
   }
  }
  // P3: Mirror rules are semantic construction controls, not a second graph.
  if(model.mirror)globalContent.append(mirrorControl(model,'Profile symmetry',null));
  if(pointSizeBindingDraft){try{
   const {point,value,resolved}=profilePointSizeValue(pointSizeBindingDraft.uid);
   selectionContent.append(createLengthPropertyDetailedBind({label:'Point '+point.pointUid+' · '+point.treatment.kind+' size',value,current:resolved,symbols,inputs,
    onApply:ast=>{setProfilePointSize(point.pointUid,ast);pointSizeBindingDraft=null},
    onExpression:value=>{setProfilePointSize(point.pointUid,value);pointSizeBindingDraft=null},
    onUnbind:()=>{setProfilePointSize(point.pointUid,resolved);pointSizeBindingDraft=null},
    onCancel:()=>{pointSizeBindingDraft=null;renderProperties()}
   }));
  }catch(error){setStatus('Point size · '+String(error.message||error));pointSizeBindingDraft=null}}
  if(cornerBindingDraft){const l=authoredLoop(cornerBindingDraft.loopUid),t=l?.cornerTreatment;
   if(t){const field=cornerField(t);
    selectionContent.append(createLengthPropertyDetailedBind({
     label:'corner · '+(t.kind==='fillet'?'radius':'distance'),value:t[field],current:cornerValue(t,inputs),symbols,inputs,
     onApply:ast=>{try{if(commit(setCornerSize(model,l.elementUid,ast,inputs)))cornerBindingDraft=null;}catch(error){setStatus('Corner bind · '+String(error.message||error));}},
     onExpression:value=>{try{if(commit(setCornerSize(model,l.elementUid,value,inputs)))cornerBindingDraft=null;}catch(error){setStatus('Corner expression · '+String(error.message||error));}},
     onUnbind:()=>{try{if(commit(unbindCornerSize(model,l.elementUid,inputs)))cornerBindingDraft=null;}catch(error){setStatus('Corner unbind · '+String(error.message||error));}},
     onCancel:()=>{cornerBindingDraft=null;renderProperties()}
    }));
   }
  }
  if(ruleBindingDraft){
   const {loopUid,kind,field}=ruleBindingDraft,element=authoredLoop(loopUid),rule=element?.[kind];
   if(rule){const detail=empty();detail.className='rw-visual-edit-settings';
    const title=empty();title.className='rw-visual-section-title';title.textContent='Bind · '+kind+' · '+field;detail.append(title);
    const input=document.createElement('input');input.type='text';input.className='rw-profile-coordinate';input.value=ruleFieldText(rule[field],kind,field,symbols);
    input.setAttribute('aria-label','Exact expression for '+kind+' '+field);detail.append(input);
    const linked=matchingRuleSymbols(symbols,kind,field);
    if(linked.length){const choices=empty();choices.className='rw-visual-coordinate-actions';for(const s of linked){const b=document.createElement('button');b.type='button';b.className='rw-twved-relation-mode';b.textContent=s.name;b.addEventListener('click',()=>updateRuleField(element.elementUid,kind,field,{input:s.portUid}));choices.append(b)}detail.append(choices)}
    const actions=empty();actions.className='rw-visual-coordinate-actions';
    const apply=document.createElement('button');apply.type='button';apply.textContent='Apply expression';apply.addEventListener('click',()=>{try{if(updateRuleField(element.elementUid,kind,field,parseRuleField(input.value,kind,field,symbols,inputs)))ruleBindingDraft=null}catch(error){setStatus(String(error.message||error))}});actions.append(apply);
    if(typeof rule[field]!=='number'){const unbind=document.createElement('button');unbind.type='button';unbind.textContent='Unbind';unbind.addEventListener('click',()=>{try{if(commit(unbindLocalRuleField(model,element.elementUid,kind,field,inputs)))ruleBindingDraft=null}catch(error){setStatus(String(error.message||error))}});actions.append(unbind)}
    const close=document.createElement('button');close.type='button';close.textContent='Close';close.addEventListener('click',()=>{ruleBindingDraft=null;renderProperties()});actions.append(close);detail.append(actions);selectionContent.append(detail);
   }
  }
  // Local Mirror and Repeat are edited compactly inside their authored Outline figure.
  // The right pane remains the detailed Bind editor and GLOBAL Profile Symmetry.
  const titleParams=createProfileParametersView(symbols,{onChange:(s,raw,field)=>void applyLiveParameter(s,raw,field),
   onScrubPreview:(s,value)=>{try{const plan=planProfileParameterEdit(s,String(value),model,inputs);draw(model,plan.previewInputs);setStatus('PARAMETERS · '+s.name+' = '+value+' · preview');return true}catch(e){setStatus('PARAMETERS · '+String(e.message||e));return false}},
   onScrubCommit:(s,value)=>void applyLiveParameter(s,String(value),null),
   onScrubCancel:()=>{draw();setStatus('PARAMETERS · scrub cancelled')},busy});profileContent.append(titleParams);
  if(!model.mirror){const addSym=document.createElement('button');addSym.type='button';addSym.className='rw-profile-inspector-minor';addSym.textContent='+ Symmetry';addSym.title='Add a global symmetry rule';addSym.addEventListener('click',()=>mirrorToggle('profile'));profileContent.append(addSym);}
  if(selection.size){
   const coordinateTools=empty();coordinateTools.className='rw-visual-coordinate-actions';
   for(const axis of ['u','v']){const b=document.createElement('button');b.type='button';b.textContent='BIND '+axis.toUpperCase();b.setAttribute('aria-label','Bind selected '+axis.toUpperCase()+' coordinates');b.addEventListener('click',()=>startBind(axis,null,b));coordinateTools.append(b);const targets=selectedBindingTargets(model,selection,axis);if(targets.some(t=>typeof authoredPoint(t.loopUid,t.pointUid)?.[axis]!=='number')){const u=document.createElement('button');u.type='button';u.textContent='UNBIND '+axis.toUpperCase();u.setAttribute('aria-label','Unbind selected '+axis.toUpperCase()+' coordinates');u.addEventListener('click',()=>unbind(axis,targets));coordinateTools.append(u)}}
   selectionContent.append(coordinateTools);
   if(selection.size===1){const focus=[...selection][0]?.split(':'),point=authoredPoint(...focus);
    if(point){for(const axis of ['u','v']){const readout=empty();readout.className='rw-visual-coordinate-readout';const name=document.createElement('span');name.textContent=axis.toUpperCase();const result=document.createElement('strong');result.textContent=coordinateLabel(point,axis);readout.append(name,result);selectionContent.append(readout)}}
   }else{const summary=empty();summary.className='rw-visual-help';summary.textContent=`${selection.size} vertices selected · Quick Bind applies to all selected coordinates of one axis.`;selectionContent.append(summary)}
  }
  if(bindingDraft){
   const targets=selectedBindingTargets(model,selection,bindingDraft.axis);
   const replacing=targets.filter(t=>{const coord=authoredPoint(t.loopUid,t.pointUid)?.[t.axis];return typeof coord!=='number'}).length;
   selectionContent.append(createProfileQuickBind({symbols,axis:bindingDraft.axis,targets,initialPortUid:bindingDraft.portUid,initialMultiplier:bindingDraft.initialMultiplier,initialOffsetMM:bindingDraft.initialOffsetMM,replacing,profile:model,inputs,onApply:applyBind,onCancel:()=>{bindingDraft=null;renderProperties()}}));
  }

  const box=empty();box.className='rw-profile-prop-help';box.textContent=({select:visualEdit?'Drag a loop: each free coordinate moves; each connected coordinate updates its local OFFSET. Complex expressions are read-only.':'Click a loop to select it. Drag loop to move literal vertices.',vertex:visualEdit?'VISUAL EDIT · Drag point to edit local OFFSET (source parameter unchanged). Shift-click to select multiple vertices. Drag dimensions to edit source parameters.':'Click / Shift-click vertices. Drag free vertices. Driven points are locked until VISUAL EDIT is enabled. Double click vertex to delete, edge to insert.',insert:'Click any edge to insert a vertex.',polygon:'Click vertices. Enter / Finish to complete polygon with selected ADD / SUBTRACT operation.',rectangle:'Drag bounds; the rectangle retains its semantic parameters.',circle:'Click center and drag to set radius of semantic Circle.',ellipse:'Drag ellipse bounds; result remains a semantic Ellipse.',regularPolygon:'Click center and drag to choose size; edit Sides, Size mode and Rotation in the figure card.'})[tool]||'';selectionContent.append(box);
  const action=(label,handler)=>{const b=document.createElement('button');b.className='rw-profile-side-action';b.textContent=label;b.addEventListener('click',handler);selectionContent.append(b)};
  if(tool==='vertex'&&!authoredLoop(activeLoop)?.shape)action('DELETE SELECTED',removeSelection);
  if(tool==='select'&&elementSelection.size)action('Delete selected figures',deleteSelectedFigures);
  const section=(name,content,collapsible=false)=>{const root=document.createElement(collapsible?'details':'section');root.className='rw-profile-inspector-section';
   if(collapsible){const summary=document.createElement('summary');summary.textContent=name;root.append(summary);}else{const heading=document.createElement('div');heading.className='rw-profile-inspector-heading';heading.textContent=name;root.append(heading);}
   root.append(content);return root;};
  // P6.2 — compact single-line junction controls. Provenance remains a
  // source-edge pair; this row never edits Boolean-derived vertices.
  const junctionContent=empty();junctionContent.className='rw-profile-inspector-content';
  try{const result=resolveProfile2D(model,inputs),events=result.junctions||[];
   const visible=events.filter(e=>e.status==='ACTIVE'||e.rule);
   if(!visible.length){const blank=empty();blank.className='rw-visual-help';blank.textContent='No Boolean junctions';junctionContent.append(blank)}
   for(const [index,event] of events.entries()){
    if(event.status!=='ACTIVE'&&!event.rule)continue;
    const row=empty();row.className='rw-p6-junction-row';
    const pick=document.createElement('button');pick.type='button';pick.className='rw-p6-junction-pick';
    pick.textContent=(event.status==='ACTIVE'?'● ':'○ ')+(index+1);pick.title=event.status+' · '+event.key;
    pick.setAttribute('aria-pressed',String(selectedJunctionKey===event.key));
    pick.addEventListener('click',()=>{closeJunctionPicker();selectedJunctionKey=event.key;junctionDetailed=false;renderProperties();draw()});row.append(pick);
    for(const [kind,icon,label] of [['fillet','corner-fillet','Fillet'],['chamfer','corner-chamfer','Chamfer']]){
     const button=document.createElement('button');button.type='button';button.className='rw-p45-icon-button rw-p6-tool';
     button.innerHTML=toolbarIcon(icon);button.title=label+' junction';button.setAttribute('aria-label',label+' Boolean junction '+(index+1));
     button.setAttribute('aria-pressed',String(event.rule?.kind===kind));
     button.addEventListener('click',()=>{closeJunctionPicker();selectedJunctionKey=event.key;
      try{const size=event.rule?.kind===kind?(kind==='fillet'?event.rule.radiusMm:event.rule.setbackMm):2;commit(setBooleanJunctionTreatment(model,event,kind,size))}
      catch(e){setStatus('P6 · '+String(e.message||e))}});row.append(button);
    }
    const rule=event.rule,size=rule?(rule.kind==='fillet'?rule.radiusMm:rule.setbackMm):null;
    const field=document.createElement('input');field.type='text';field.className='rw-profile-coordinate rw-p6-size'+(size!==null&&typeof size!=='number'?' is-expression':'');
    field.value=size===null?'':coordinateToText(size,symbols);field.placeholder='mm';field.disabled=!rule;
    field.setAttribute('aria-label','Junction '+(index+1)+' radius / chamfer distance mm');field.title='Size, millimeters or typed Length expression';
    if(rule){field.addEventListener('change',()=>{try{commit(setBooleanJunctionTreatment(model,event,rule.kind,parseCoordinate(field.value,symbols)))}catch(e){setStatus('P6 · '+String(e.message||e))}});
     field.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter')field.blur();if(e.key==='Escape'){field.value=coordinateToText(size,symbols);field.blur()}})}row.append(field);
    const bind=document.createElement('button');bind.type='button';bind.className='rw-p45-icon-button rw-p6-tool';
    bind.innerHTML=toolbarIcon('bind');bind.title='Quick Bind size to Length Graph Parameter';bind.setAttribute('aria-label','Quick Bind Boolean junction '+(index+1));bind.disabled=!rule;
    bind.addEventListener('click',()=>{if(rule)openJunctionPicker(bind,event,size)});row.append(bind);
    const reset=document.createElement('button');reset.type='button';reset.className='rw-p45-icon-button rw-p6-tool';
    reset.innerHTML=toolbarIcon('reset');reset.title='Reset / remove junction treatment';reset.setAttribute('aria-label','Reset Boolean junction '+(index+1));reset.disabled=!rule;
    reset.addEventListener('click',()=>{closeJunctionPicker();commit(setBooleanJunctionTreatment(model,event,null))});row.append(reset);
    junctionContent.append(row);
    if(junctionDetailed&&selectedJunctionKey===event.key&&rule){
     const raw=typeof size==='number'?{type:'length',value:size}:evaluateExpression(size,inputs);
     junctionContent.append(createLengthPropertyDetailedBind({label:'Boolean Junction · '+rule.kind,value:size,current:raw.value,symbols,inputs,
      onApply:v=>{junctionDetailed=false;commit(setBooleanJunctionTreatment(model,event,rule.kind,v))},
      onExpression:v=>{junctionDetailed=false;commit(setBooleanJunctionTreatment(model,event,rule.kind,v))},
      onUnbind:()=>{junctionDetailed=false;commit(setBooleanJunctionTreatment(model,event,rule.kind,raw.value))},
      onCancel:()=>{junctionDetailed=false;renderProperties()}}));
    }
   }
  }catch(e){const note=empty();note.className='rw-visual-help';note.textContent='P6 · '+String(e.message||e);junctionContent.append(note)}
  props.append(section('Profile',profileContent));
  if(globalContent.children.length)props.append(section('Profile modifiers',globalContent));
  if(junctionContent.children.length){const junctionSection=section('Boolean junctions',junctionContent);junctionSection.classList.add('rw-p6-section');props.append(junctionSection);}
  props.append(section('Selection',selectionContent));
  const features=empty();features.className='rw-profile-inspector-content';
  const future=empty();future.className='rw-profile-prop-future';future.textContent='SVG import · Text to outline · More tools';features.append(future);
  props.append(section('Features',features,true));
 }
 function draw(preview=model,previewInputs=inputs){if(pathSession.active){pathSession.draw();return;}if(pane.classList.contains('hidden')||!ready())return;const [w,h]=size();svg.setAttribute('viewBox',`0 0 ${w} ${h}`);svg.setAttribute('preserveAspectRatio','none');svg.replaceChildren();let p6Hits=[];
  const uPerPx=1/cam.scale,desired=80*uPerPx,base=10**Math.floor(Math.log10(Math.max(1e-9,desired)));const step=[1,2,5,10].map(x=>x*base).find(x=>x>=desired)||base*10;
  const min=screenToProfile(0,h,cam,w,h),max=screenToProfile(w,0,cam,w,h);const grid=make('g',{stroke:'#373b3d','stroke-width':'.65','pointer-events':'none'});
  for(let u=Math.ceil(min[0]/step)*step,n=0;u<=max[0]&&n++<250;u+=step){let x=profileToScreen([u,0],cam,w,h)[0];grid.append(make('path',{d:`M${x} 0V${h}`}))}
  for(let v=Math.ceil(min[1]/step)*step,n=0;v<=max[1]&&n++<250;v+=step){let y=profileToScreen([0,v],cam,w,h)[1];grid.append(make('path',{d:`M0 ${y}H${w}`}))}svg.append(grid);
  const zero=profileToScreen([0,0],cam,w,h);svg.append(make('path',{d:`M${zero[0]} 0V${h}`,class:'rw-profile-axis-v','pointer-events':'none'}),make('path',{d:`M0 ${zero[1]}H${w}`,class:'rw-profile-axis-u','pointer-events':'none'}));
  const axisLegend=make('g',{class:'rw-profile-axis-legend','pointer-events':'none'});
  const labels=profileAxisLabelPositions(cam,w,h);
  if(labels.v){const v=make('text',{x:labels.v.x,y:labels.v.y});v.textContent='V';axisLegend.append(v)}
  if(labels.u){const u=make('text',{x:labels.u.x,y:labels.u.y,'text-anchor':'end'});u.textContent='U';axisLegend.append(u)}
  svg.append(axisLegend);
  try{const computed=resolveProfile2D(preview,previewInputs);
   const guides=[preview.mirror,...preview.elements.filter(el=>el.elementUid===authoredLoop(activeLoop)?.elementUid).map(el=>el.mirror)].filter(r=>r?.enabled);
   for(const rule of guides){const line=mirrorAxisValue(rule,previewInputs);const isU=rule.axis==='U';const [gx,gy]=profileToScreen(isU?[line,0]:[0,line],cam,w,h);
    svg.append(make('line',{x1:isU?gx:0,y1:isU?0:gy,x2:isU?gx:w,y2:isU?h:gy,stroke:'var(--rw-focus)','stroke-width':1.2,'stroke-dasharray':'5 5',opacity:.65,'pointer-events':'none'}));}
   for(const region of computed.regions){
    const paths=[region.outerLoop,...region.holes];
    const d=paths.map(l=>l.points.map((p,i)=>{const [x,y]=profileToScreen([p.u,p.v],cam,w,h);return (i?'L':'M')+x+' '+y}).join(' ')+' Z').join(' ');
    svg.append(make('path',{d,fill:'var(--rw-hover)','fill-rule':'evenodd',stroke:'var(--rw-focus)','stroke-width':1.2,'pointer-events':'none'}));
   }
   for(const event of computed.junctions||[]){if(event.status!=='ACTIVE')continue;
    const [x,y]=profileToScreen([event.u,event.v],cam,w,h);const active=selectedJunctionKey===event.key;
    const hit=make('circle',{cx:x,cy:y,r:active?9:7,fill:active?'var(--rw-focus)':'var(--rw-raised)',stroke:'var(--rw-focus)','stroke-width':1.4,
     'data-p6-junction':event.key,'pointer-events':tool==='select'||tool==='vertex'?'all':'none','aria-label':'Boolean junction '+(event.rule?.kind||'sharp')});
    const tip=make('title');tip.textContent='Boolean junction · select to set Fillet/Chamfer · '+event.key;hit.append(tip);p6Hits.push(hit);
   }
   const displayed=profileDisplay(preview,previewInputs);setNote('');for(const l of displayed){const pts=l.points.map(p=>profileToScreen(p,cam,w,h)),isHole=loops(preview).find(e=>e.loopUid===l.loopUid)?.operation==='SUBTRACT',isActive=elementSelection.has(l.loopUid)||l.loopUid===activeLoop;
   const d=pts.map((p,i)=>(i?'L':'M')+p.join(' ')).join(' ')+' Z';svg.append(make('path',{d,fill:isHole?'#1c2022':'#829c941e',stroke:isActive?'#d0b392':isHole?'#c19e74':'#9eaea7','stroke-width':isActive?2.2:1.6,'pointer-events':'none'}));if(tool==='select')svg.append(make('path',{d,fill:'transparent',
    ...(loops(preview).find(item=>item.loopUid===l.loopUid)?.shape?{'data-semantic-loop':l.loopUid}:{'data-loop-area':l.loopUid}),stroke:'none'}));
   const authoredElement=loops(preview).find(item=>item.loopUid===l.loopUid);
   const originalPoints=authoredElement&&!authoredElement.shape?authoredElement.points.map(p=>{
    const scalar=v=>typeof v==='number'?v:evaluateExpression(v,previewInputs).value;
    return profileToScreen([scalar(p.u),scalar(p.v)],cam,w,h);
   }):[];
   if(originalPoints.length)for(const [i,p] of originalPoints.entries()){
    const next=originalPoints[(i+1)%originalPoints.length];
    svg.append(make('path',{d:`M${p[0]} ${p[1]}L${next[0]} ${next[1]}`,stroke:'transparent','stroke-width':12,'data-edge-loop':l.loopUid,'data-edge-index':i,fill:'none'}));
   }
   if(originalPoints.length&&(tool==='vertex'||tool==='insert'||tool==='select'))for(const [i,p] of originalPoints.entries()){
    const uid=authoredElement.points[i].pointUid,authored=authoredElement.points[i],driven=isDrivenPoint(authored),keyId=key(l.loopUid,uid);
    // A selected vertex is indicated by its own highlighted marker, without a second ring.
        const hit=make('circle',{cx:p[0],cy:p[1],r:11,class:'rw-visual-point-hit','data-point-loop':l.loopUid,'data-point-uid':uid});
    const label=make('title');label.textContent=driven?(visualEdit?'Drag to edit relationship '+relationshipMode.toUpperCase():'Driven vertex · enable Visual Edit'): 'Free vertex · drag to move';hit.append(label);svg.append(hit);
    const visible=make(driven?'rect':'circle',driven?{x:p[0]-4,y:p[1]-4,width:8,height:8,class:'rw-visual-point rw-visual-point-driven'+(selected(keyId)?' is-selected':''),'pointer-events':'none'}:{cx:p[0],cy:p[1],r:selected(keyId)?5:4,class:'rw-visual-point rw-visual-point-free'+(selected(keyId)?' is-selected':''),'pointer-events':'none'});svg.append(visible);
   }
   const currentElement=loops(preview).find(item=>item.loopUid===l.loopUid);
   if(currentElement?.shape){
    const center=resolveShapeProperties(currentElement.shape,previewInputs);
    const [cx,cy]=profileToScreen([center.centerU,center.centerV],cam,w,h);
    const selectedCenter=selectedShapeCenter===l.loopUid;
    if(tool==='select'||tool==='vertex'){
     const hit=make('circle',{cx,cy,r:11,class:'rw-visual-point-hit',
      'data-shape-center':l.loopUid,'aria-label':currentElement.shape.kind+' center point'});
     const tip=make('title');tip.textContent='CENTER · drag point to move semantic shape; bound coordinates edit OFFSET';hit.append(tip);svg.append(hit);
    }
    const centerMarker=make('circle',{cx,cy,r:selectedCenter?5:4,
     class:'rw-visual-point rw-visual-point-free rw-semantic-center-marker'+(selectedCenter?' is-selected':''),
     'pointer-events':'none'});
    svg.append(centerMarker);
    if(tool==='select'&&elementSelection.has(l.loopUid)){
     const s=currentElement.shape;
     const markers=[];
     if(s.kind==='regularPolygon'){
      const radius=Math.hypot(l.points[0][0]-center.centerU,l.points[0][1]-center.centerV),theta=center.rotation*Math.PI/180;
      markers.push(['size',[center.centerU+radius*Math.cos(theta),center.centerV+radius*Math.sin(theta)]],
       ['rotation',[center.centerU+radius*1.2*Math.cos(theta+Math.PI/6),center.centerV+radius*1.2*Math.sin(theta+Math.PI/6)]]);
     }else if(s.kind==='rectangle'){
      markers.push(['left',[center.centerU-center.width/2,center.centerV]],['right',[center.centerU+center.width/2,center.centerV]],
       ['top',[center.centerU,center.centerV+center.height/2]],['bottom',[center.centerU,center.centerV-center.height/2]]);
     }else if(s.kind==='circle')markers.push(['radius',[center.centerU+center.radius,center.centerV]]);
     else if(s.kind==='ellipse')markers.push(['radiusU',[center.centerU+center.radiusU,center.centerV]],['radiusV',[center.centerU,center.centerV+center.radiusV]]);
     for(const [handle,pos] of markers){const [px,py]=profileToScreen(pos,cam,w,h);
      const hit=make('rect',{x:px-6,y:py-6,width:12,height:12,rx:1,fill:'var(--rw-raised)',stroke:'var(--rw-focus)','stroke-width':1.5,
       'data-semantic-resize':handle,'data-semantic-resize-loop':l.loopUid,'aria-label':'Resize '+handle});
      const tip=make('title');tip.textContent='Drag to edit '+handle.toUpperCase()+' · keep typed relationship';hit.append(tip);svg.append(hit);
     }
    }
   }
  }}catch(e){setNote('PROFILE2D · '+String(e.message||e))}
  // P4.5: lightweight repeat spacing/angle handles attached to the SOURCE figure.
  if(tool==='select')for(const el of preview.elements){if(!elementSelection.has(el.loopUid)||!el.repeat?.enabled||el.enabled===false)continue;
   try{const handle=repeatHandleGeometry(el,previewInputs),a=profileToScreen(handle.origin,cam,w,h),b=profileToScreen(handle.handle,cam,w,h);
    if(handle.kind==='radial'){const source=profileToScreen(handle.source,cam,w,h);
     svg.append(make('path',{d:`M${a[0]} ${a[1]}L${source[0]} ${source[1]} M${a[0]} ${a[1]}L${b[0]} ${b[1]}`,stroke:'var(--rw-dim)',
      'stroke-dasharray':'3 3',fill:'none','pointer-events':'none'}));
    }else svg.append(make('path',{d:`M${a[0]} ${a[1]}L${b[0]} ${b[1]}`,stroke:'var(--rw-dim)','stroke-dasharray':'3 3',fill:'none','pointer-events':'none'}));
    const knob=make('g',{'data-repeat-handle':el.loopUid,'aria-label':handle.kind==='linear'?'Drag Repeat spacing':'Drag Repeat angle'});
    knob.append(make('circle',{cx:b[0],cy:b[1],r:9,fill:'var(--rw-panel)',stroke:'var(--rw-focus)','stroke-width':1.3}));
    knob.append(make('circle',{cx:b[0],cy:b[1],r:2.2,fill:'var(--rw-focus)','pointer-events':'none'}));
    const tip=make('title');tip.textContent=handle.kind==='linear'?'Drag to change Spacing':'Drag around pivot to change Angle';knob.append(tip);svg.append(knob);
   }catch(error){setStatus('Repeat handle · '+String(error.message||error))}
  }
  if(tool==='select'&&elementSelection.size){try{
    const bounds=selectedElementBounds(preview,[...elementSelection],previewInputs);
    const [x,y]=profileToScreen([bounds.centerU,bounds.centerV],cam,w,h);
    const arrows=[['u',x+26,y,'M -7 0H7M2 -5L7 0L2 5'],['v',x,y-26,'M0 7V-7M-5 -2L0 -7L5 -2']];
    for(const [axis,ax,ay,path] of arrows){const group=make('g',{transform:`translate(${ax} ${ay})`,'data-select-axis':axis,
      'aria-label':'Move selected figures along '+axis.toUpperCase()});
     group.append(make('circle',{cx:0,cy:0,r:13,fill:'var(--rw-panel)',stroke:'var(--rw-line)','stroke-width':1}));
     group.append(make('path',{d:path,stroke:'var(--rw-focus)','stroke-width':1.5,fill:'none','pointer-events':'none'}));
     const tip=make('title');tip.textContent='Drag along '+axis.toUpperCase()+' only';group.append(tip);svg.append(group);
    }
   }catch{}}
  if(visualEdit){try{const annotations=createDimensionAnnotations(preview,previewInputs,selection,symbols,{showAllLinked});const layer=renderDimensionOverlay({annotations,cam,width:w,height:h,selectedId:activeDimension,onSelect:(a,position)=>{activeDimension=a.id;setStatus('DIMENSION · '+a.label+' · '+describeDimensionIntent(a).operation);renderProperties();draw();openDimensionInput(a,position)}});svg.append(layer)}catch(err){setNote('VISUAL EDIT · '+String(err.message||err))}}
  if(drawPoints.length){const pts=drawPoints.map(p=>profileToScreen(p,cam,w,h));if(tool==='circle'&&pts.length===2)svg.append(make('circle',{cx:pts[0][0],cy:pts[0][1],r:Math.hypot(pts[0][0]-pts[1][0],pts[0][1]-pts[1][1]),fill:'none',stroke:'var(--rw-focus)','stroke-dasharray':'4 3','pointer-events':'none'}));
   if(tool==='rectangle'&&pts.length===2)svg.append(make('rect',{x:Math.min(pts[0][0],pts[1][0]),y:Math.min(pts[0][1],pts[1][1]),width:Math.abs(pts[0][0]-pts[1][0]),height:Math.abs(pts[0][1]-pts[1][1]),fill:'var(--rw-hover)',stroke:'var(--rw-focus)','stroke-dasharray':'4 3','pointer-events':'none'}));
   if(tool==='regularPolygon'&&pts.length===2){const [x,y]=pts[0],r=Math.hypot(pts[1][0]-x,pts[1][1]-y);svg.append(make('polygon',{points:Array.from({length:6},(_,i)=>[x+r*Math.cos(i*Math.PI/3),y+r*Math.sin(i*Math.PI/3)].join(',')).join(' '),fill:'none',stroke:'var(--rw-focus)','stroke-dasharray':'4 3','pointer-events':'none'}));}
   if(tool==='ellipse'&&pts.length===2)svg.append(make('ellipse',{cx:(pts[0][0]+pts[1][0])/2,cy:(pts[0][1]+pts[1][1])/2,rx:Math.abs(pts[0][0]-pts[1][0])/2,ry:Math.abs(pts[0][1]-pts[1][1])/2,fill:'none',stroke:'var(--rw-focus)','stroke-dasharray':'4 3','pointer-events':'none'}));
   if(tool==='polygon'){
    svg.append(make('path',{d:pts.map((p,i)=>(i?'L':'M')+p.join(' ')).join(' '),stroke:'var(--rw-focus)','stroke-width':1.5,fill:'none','pointer-events':'none'}));
    if(draftCursor){const a=pts.at(-1),b=profileToScreen(draftCursor,cam,w,h);
     svg.append(make('line',{x1:a[0],y1:a[1],x2:b[0],y2:b[1],stroke:'var(--rw-focus)','stroke-width':1.5,'stroke-dasharray':'4 3','pointer-events':'none'}));
     svg.append(make('circle',{cx:b[0],cy:b[1],r:3,fill:'none',stroke:'var(--rw-focus)','pointer-events':'none'}));}
   }}
  if(tool==='select'&&activeLoop&&!authoredLoop(activeLoop)?.shape){try{const r=resolved(preview).find(l=>l.loopUid===activeLoop);if(r){const pp=r.points.map(p=>profileToScreen(p,cam,w,h)),minX=Math.min(...pp.map(p=>p[0]))-10,maxX=Math.max(...pp.map(p=>p[0]))+10,minY=Math.min(...pp.map(p=>p[1]))-10,maxY=Math.max(...pp.map(p=>p[1]))+10;
   svg.append(make('rect',{x:minX,y:minY,width:maxX-minX,height:maxY-minY,fill:'none',stroke:'#a4aab0','stroke-width':1,'stroke-dasharray':'5 3','pointer-events':'none'}));
   for(const [id,x,y] of [['nw',minX,minY],['n',(minX+maxX)/2,minY],['ne',maxX,minY],['e',maxX,(minY+maxY)/2],['se',maxX,maxY],['s',(minX+maxX)/2,maxY],['sw',minX,maxY],['w',minX,(minY+maxY)/2]])svg.append(make('rect',{x:x-5,y:y-5,width:10,height:10,fill:'#a7b1ad',stroke:'#1d2021','stroke-width':1,'data-transform-handle':id}));
   svg.append(make('path',{d:`M${(minX+maxX)/2} ${minY-5}V${minY-19}`,stroke:'#a7b1ad','pointer-events':'none'}));svg.append(make('circle',{cx:(minX+maxX)/2,cy:minY-24,r:6,fill:'#bda183',stroke:'#282b2c','data-transform-handle':'rotate'}));
  }}catch{}}
  for(const hit of p6Hits)svg.append(hit); // Junction handles must be above source selection hit areas.
  const t=make('text',{x:10,y:h-10,fill:'#969c99','font-size':10,'pointer-events':'none'});t.textContent=`Grid ${fmt(step)} mm · ${fmt(uPerPx)} mm/px`;svg.append(t);
 }
 const renderAll=()=>{if(pane.classList.contains('hidden'))return;
  pane.querySelectorAll('[data-profile-align]').forEach(b=>b.disabled=selection.size<2&&elementSelection.size<2);
  pane.querySelectorAll('[data-profile-distribute]').forEach(b=>b.disabled=selection.size<3&&elementSelection.size<3);
  pane.querySelector('[data-profile-finish]').disabled=tool!=='polygon'||drawPoints.length<3;
  pane.querySelector('[data-profile-tool="insert"]').disabled=Boolean(authoredLoop(activeLoop)?.shape);
  pane.querySelectorAll('[data-profile-operation]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.profileOperation===drawOperation)));pane.querySelectorAll('[data-profile-tool]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.profileTool===tool)));pane.querySelector('[data-profile-snap]').setAttribute('aria-pressed',String(snap));pane.querySelector('[data-profile-visual-edit]').setAttribute('aria-pressed',String(visualEdit));renderOutline();renderProperties();draw();};
 function deleteSelectedFigures(){
  if(busy||!elementSelection.size)return false;
  try{const candidate=removeSelectedProfileElements(model,[...elementSelection]);
   return commit(candidate,()=>{elementSelection.clear();selectedShapeCenter=null;activeLoop=candidate.elements[0].loopUid;selection.clear();});
  }catch(error){setStatus('Delete figures · '+String(error.message||error));return false;}
 }
 function removeSelection(){if(!selection.size||busy)return;try{let next=clone(model);for(const k of selection){const [,uid]=k.split(':');next=deleteVertex(next,uid);}commit(next,()=>selection.clear())}catch(e){setStatus(String(e.message||e))}}
 function finishPolygon(){if(tool!=='polygon'||drawPoints.length<3){setStatus('POLYGON · at least three vertices required');return}try{const uid=newUid(model,drawOperation==='ADD'?'add':'subtract');const next=createBooleanDrawCandidate(model,{kind:'polygon',operation:drawOperation,loopUid:uid,pointUids:drawPoints.map(()=>newUid(model,'point')),points:drawPoints});if(commit(next,()=>{selection.clear();activeLoop=uid;drawPoints=[];draftCursor=null;tool='select';})){drawPoints=[];draftCursor=null;tool='select';renderAll()}else setStatus('POLYGON · unable to commit; coordinates remain for correction')}catch(err){setStatus('BOOLEAN AUTHORING · '+String(err.message||err))}}
 function replaceShape(rect,kind){
  const [a,b]=rect;
  if(kind==='circle'?Math.hypot(a[0]-b[0],a[1]-b[1])<.005:Math.abs(a[0]-b[0])<.005||Math.abs(a[1]-b[1])<.005)return;
  try{
   const uid=newUid(model,drawOperation==='ADD'?'add':'subtract');
   const candidate=createBooleanDrawCandidate(model,{kind,operation:drawOperation,loopUid:uid,start:a,end:b});
   if(commit(candidate,()=>{selection.clear();activeLoop=uid}))setStatus('SHAPE '+drawOperation+' · '+kind.toUpperCase());
  }catch(err){setStatus('BOOLEAN AUTHORING · '+String(err.message||err))}
 }

 function align(axis){if(elementSelection.size>=2){try{commit(alignSelectedElements(model,[...elementSelection],axis,inputs))}catch(e){setStatus('ALIGN ELEMENTS · '+String(e.message||e))}return;}if(selection.size<2)return;try{const base=clone(model);const positions=resolved(),coords=[];
  for(const l of positions){for(let i=0;i<l.ids.length;i++)if(selected(key(l.loopUid,l.ids[i]))){const p=authoredPoint(l.loopUid,l.ids[i]);if(isDrivenPoint(p))throw Error('PROFILE2D_POINT_DRIVEN');coords.push(l.points[i][axis==='u'?0:1]);}}
  if(coords.length<2)return;const target=coords.reduce((a,b)=>a+b,0)/coords.length;
  for(const k of selection){const [l,uid]=k.split(':');const p=loops(base).find(x=>x.loopUid===l).points.find(x=>x.pointUid===uid);p[axis]=Number(target.toFixed(3));}commit(base);
 }catch(e){setStatus(String(e.message||e))}}
 function distribute(axis){if(elementSelection.size>=3){try{commit(distributeSelectedElements(model,[...elementSelection],axis,inputs))}catch(e){setStatus('DISTRIBUTE ELEMENTS · '+String(e.message||e))}return;}if(selection.size<3)return;try{
  const next=clone(model),source=resolved(),axisIndex=axis==='u'?0:1,entries=[];
  for(const lp of source)for(let i=0;i<lp.ids.length;i++)if(selected(key(lp.loopUid,lp.ids[i]))){const pt=authoredPoint(lp.loopUid,lp.ids[i]);if(isDrivenPoint(pt))throw Error('PROFILE2D_POINT_DRIVEN');entries.push({loopUid:lp.loopUid,uid:lp.ids[i],v:lp.points[i][axisIndex]});}
  if(entries.length<3)return;entries.sort((a,b)=>a.v-b.v);const step=(entries.at(-1).v-entries[0].v)/(entries.length-1);
  for(let i=1;i<entries.length-1;i++){const item=entries[i],p=loops(next).find(x=>x.loopUid===item.loopUid).points.find(x=>x.pointUid===item.uid);p[axis]=Number((entries[0].v+step*i).toFixed(3))}commit(next);
 }catch(e){setStatus(String(e.message||e))}}
 function esc(){if(pointSizeBindingDraft){pointSizeBindingDraft=null;renderProperties();return true}if(cornerBindingDraft){cornerBindingDraft=null;renderProperties();return true}if(ruleBindingDraft){ruleBindingDraft=null;renderProperties();return true}if(shapeBindingDraft){shapeBindingDraft=null;renderProperties();return true}if(quickPicker){closeQuickPicker();return true}if(shapeBindingDraft){shapeBindingDraft=null;renderProperties();return true}if(bindingDraft){bindingDraft=null;renderProperties();return true}if(dimensionInput){dismissDimensionInput();return true}if(activeDimension){activeDimension=null;renderProperties();draw();return true}if(gesture){const pointerId=gesture.pointerId;gesture=null;try{svg.releasePointerCapture(pointerId)}catch{}renderOutline();draw();setStatus('VERTEX DRAG · CANCELLED');return true}if(drawPoints.length){drawPoints=[];draftCursor=null;pane.querySelector('[data-profile-finish]').disabled=true;draw();return true}if(elementSelection.size){elementSelection.clear();renderAll();return true}if(selection.size){selection.clear();renderAll();return true}onBack();return true}
 function transformCandidate(g,event){const next=clone(g.original),p0=g.startWorld,p1=world(event);const pts=g.vertices;
  const out=pts.map(([l,uid,u,v])=>{if(g.handle==='rotate'){
    const c=g.center,a0=Math.atan2(p0[1]-c[1],p0[0]-c[0]),a1=Math.atan2(p1[1]-c[1],p1[0]-c[0]),t=a1-a0,du=u-c[0],dv=v-c[1];return [l,uid,c[0]+du*Math.cos(t)-dv*Math.sin(t),c[1]+du*Math.sin(t)+dv*Math.cos(t)]}
    const [ax,ay]=g.anchor;let sx=1,sy=1;if(/[ew]/.test(g.handle))sx=Math.max(.03,(p1[0]-ax)/(p0[0]-ax||1));if(/[ns]/.test(g.handle))sy=Math.max(.03,(p1[1]-ay)/(p0[1]-ay||1));return [l,uid,ax+(u-ax)*sx,ay+(v-ay)*sy];
  });for(const [l,uid,u,v] of out){const point=loops(next).find(x=>x.loopUid===l).points.find(x=>x.pointUid===uid);point.u=Number(u.toFixed(3));point.v=Number(v.toFixed(3))}return next;
 }
 function beginSelectGesture(e,uid,axis=null){
  if(busy)return;
  const wasSelected=elementSelection.has(uid);
  if(!e.shiftKey&&!wasSelected)elementSelection=new Set([uid]);
  if(e.shiftKey&&!wasSelected)elementSelection.add(uid);
  activeLoop=uid;selectedShapeCenter=authoredLoop(uid)?.shape?uid:null;
  selection.clear();clearDimensionIntent();shapeBindingDraft=null;
  gesture={kind:'select-element',pointerId:e.pointerId,primary:uid,startClient:[e.clientX,e.clientY],startWorld:world(e),
   original:clone(model),elements:[...elementSelection],axis,copy:e.shiftKey,wasSelected};
  svg.setPointerCapture(e.pointerId);renderAll();
 }
 function moveSelectPreview(g,e){
  const [u,v]=dragDelta(g,e),du=g.axis==='v'?0:u,dv=g.axis==='u'?0:v;
  if(g.copy)return duplicateSelectedElements(g.original,g.elements,inputs,du,dv);
  return {profile:moveSelectedElements(g.original,g.elements,du,dv,inputs),loopUids:g.elements};
 }
 function resizePreview(g,e){let target=snapPos(world(e));
  if(g.handle==='rotation'&&e.shiftKey){const shape=g.original.elements.find(item=>item.loopUid===g.loop)?.shape;
   if(shape?.kind==='regularPolygon'){const c=resolveShapeProperties(shape,inputs),r=Math.hypot(target[0]-c.centerU,target[1]-c.centerV),angle=Math.atan2(target[1]-c.centerV,target[0]-c.centerU)*180/Math.PI-30;
    const snapped=(Math.round(angle/15)*15+30)*Math.PI/180;target=[c.centerU+r*Math.cos(snapped),c.centerV+r*Math.sin(snapped)];}}
  return resizeSemanticElement(g.original,g.loop,g.handle,target,inputs)}
 function copySelected(){
  if(!elementSelection.size)return;
  shapeClipboard={profile:clone(model),elements:[...elementSelection]};setStatus('COPY · '+elementSelection.size+' figure(s)');
 }
 function pasteSelected(){
  if(busy||!shapeClipboard)return;
  try{
   // Clipboard contains authored elements, not a second live document. Clone UID namespace on paste.
   const next=clone(model);const sources=shapeClipboard.profile.elements.filter(x=>shapeClipboard.elements.includes(x.loopUid));
   if(!sources.length)return;
   const temporary=clone(next),tempIds=[];
   for(const item of sources){const e=clone(item);let n=1;while(temporary.elements.some(p=>p.loopUid==='paste_source_'+n))n++;
    e.loopUid='paste_source_'+n;e.elementUid='paste_element_'+n;
    if(e.shape)e.shape.shapeUid='paste_shape_'+n;
    if(e.mirror)e.mirror.ruleUid='paste_mirror_'+n;
    if(e.repeat)e.repeat.ruleUid='paste_repeat_'+n;
    for(let i=0;i<e.points.length;i++)e.points[i].pointUid='paste_point_'+n+'_'+i;
    temporary.elements.push(e);tempIds.push(e.loopUid);
   }
   const planned=duplicateSelectedElements(temporary,tempIds,inputs,10,-10);
   planned.profile.elements=planned.profile.elements.filter(e=>!tempIds.includes(e.loopUid));
   if(commit(planned.profile,()=>{elementSelection=new Set(planned.loopUids);renderAll()}))setStatus('PASTE · figures duplicated');
  }catch(error){setStatus('PASTE · '+String(error.message||error))}
 }
 function finish(e,cancel=false){const g=gesture;if(!g||g.pointerId!==e.pointerId)return;gesture=null;try{svg.releasePointerCapture(e.pointerId)}catch{}
  if(cancel){if(['semantic-move','select-element','semantic-resize','repeat-handle'].includes(g.kind))renderOutline();draw();return}const dist=Math.hypot(e.clientX-g.startClient[0],e.clientY-g.startClient[1]);
  if(g.kind==='repeat-handle'){
   if(dist>3){try{commit(g.lastValidProfile||dragRepeatHandle(g.original,g.elementUid,snapPos(world(e)),inputs))}catch(error){setStatus('Repeat handle · '+String(error.message||error))}}return;
  }
  if(g.kind==='select-element'){
   if(dist<=4){if(g.copy&&g.wasSelected)elementSelection.delete(g.primary);renderAll();return;}
   try{const result=g.lastValidResult||moveSelectPreview(g,e);
    if(commit(result.profile,()=>{elementSelection=new Set(result.loopUids);renderAll()}))setStatus(g.copy?'COPY DRAG · elements duplicated':'MOVE · elements updated');
   }catch(err){setStatus('SELECT · '+String(err.message||err))}
   return;
  }
  if(g.kind==='semantic-resize'){
   if(dist>3){try{commit(g.lastValidProfile||resizePreview(g,e))}catch(err){setStatus('RESIZE · '+String(err.message||err))}}
   return;
  }
  if(g.kind==='transform'&&dist>4){try{commit(transformCandidate(g,e))}catch(err){setStatus(String(err.message||err))}return;}
  if(['rectangle','ellipse','circle','regularPolygon'].includes(g.kind)){replaceShape([g.startWorld,snapPos(world(e))],g.kind);return}
  if(g.kind==='semantic-move'){if(dist>3){try{commit(g.lastValidProfile||moveSemanticShape(g.original,g.loop, ...dragDelta(g,e), inputs))}catch(err){setStatus('SHAPE MOVE · '+String(err.message||err))}}else selectShapeCenter(g.loop);return;}
  if(g.kind==='move'&&dist<=4)g.kind='vertex';
  if(g.kind==='move'&&dist>4){try{
    const plan=g.lastValidPlan||dragPlan(g,e);
    if(!g.visualEdit&&plan.drivenCount)throw Error('PROFILE2D_POINT_DRIVEN');
    if(plan.changed)commit(plan.profile,()=>setStatus(plan.drivenCount?(g.relationMode==='scale'?'SCALE RELATIONSHIP · COEFFICIENT UPDATED':'EDIT OFFSET · RELATIONSHIP UPDATED'):'VERTICES UPDATED'));
   }catch(err){setStatus('VERTEX DRAG · '+String(err.message||err))}return}
  if(g.kind==='vertex'||g.kind==='edge'){const k=g.kind+':'+g.loop+':'+(g.uid||g.index),now=performance.now(),twice=lastClick?.key===k&&now-lastClick.time<420&&Math.hypot(e.clientX-lastClick.x,e.clientY-lastClick.y)<7;lastClick={key:k,time:now,x:e.clientX,y:e.clientY};
    if(g.kind==='vertex'){clearDimensionIntent();const target=key(g.loop,g.uid);if(e.shiftKey)selected(target)?selection.delete(target):selection.add(target);else selection=new Set([target]);activeLoop=g.loop;
     if(twice&&tool==='vertex'){lastClick=null;try{commit(deleteVertex(model,g.uid),()=>selection.delete(target))}catch(err){setStatus(String(err.message||err))}}else renderAll();
    }else if(g.kind==='edge'&&(twice||tool==='insert')){lastClick=null;try{const displayed=resolved().find(l=>l.loopUid===g.loop);const a=displayed.points[g.index],b=displayed.points[(g.index+1)%displayed.points.length],project=projectPointToSegment(world(e),a,b);if(project.t>.02&&project.t<.98){commit(insertVertex(model,g.loop,g.index,...project.point))}else setStatus('INSERT · too near endpoint')}catch(err){setStatus(String(err.message||err))}}
  }
 }
 svg.addEventListener('pointerdown',e=>{if(e.button!==0||busy)return;
  const junction=e.target.closest('[data-p6-junction]');if(junction&&(tool==='select'||tool==='vertex')){e.preventDefault();e.stopPropagation();selectedJunctionKey=junction.dataset.p6Junction;junctionDetailed=false;renderProperties();draw();return;}
  const v=e.target.closest('[data-point-uid]'),ed=e.target.closest('[data-edge-index]');
  const repeatHandle=e.target.closest('[data-repeat-handle]');
  if(tool==='select'&&repeatHandle){const l=authoredLoop(repeatHandle.dataset.repeatHandle);if(!l?.repeat?.enabled)return;
   gesture={kind:'repeat-handle',elementUid:l.elementUid,pointerId:e.pointerId,startClient:[e.clientX,e.clientY],original:clone(model)};svg.setPointerCapture(e.pointerId);return;
  }
  const resizeHandle=e.target.closest('[data-semantic-resize]');
  if(tool==='select'&&resizeHandle){const uid=resizeHandle.dataset.semanticResizeLoop;
   elementSelection=new Set([uid]);activeLoop=uid;selectedShapeCenter=uid;
   gesture={kind:'semantic-resize',loop:uid,handle:resizeHandle.dataset.semanticResize,pointerId:e.pointerId,
    startClient:[e.clientX,e.clientY],original:clone(model)};
   svg.setPointerCapture(e.pointerId);renderAll();return;
  }
  const axisHandle=e.target.closest('[data-select-axis]');
  if(tool==='select'&&axisHandle&&elementSelection.size){beginSelectGesture(e,[...elementSelection][0],axisHandle.dataset.selectAxis);return;}
  const control=e.target.closest('[data-transform-handle]');if(tool==='select'&&control&&activeLoop){try{const r=resolved().find(l=>l.loopUid===activeLoop),us=r.points.map(p=>p[0]),vs=r.points.map(p=>p[1]);const minU=Math.min(...us),maxU=Math.max(...us),minV=Math.min(...vs),maxV=Math.max(...vs),handle=control.dataset.transformHandle;
    const anchor=[handle.includes('w')?maxU:handle.includes('e')?minU:(minU+maxU)/2,handle.includes('n')?minV:handle.includes('s')?maxV:(minV+maxV)/2];
    const vertices=r.ids.map((uid,i)=>[r.loopUid,uid,...r.points[i]]);if(vertices.some(([l,uid])=>isDrivenPoint(authoredPoint(l,uid)))){setStatus('TRANSFORM · driven points are locked');return}
    gesture={kind:'transform',handle,anchor,center:[(minU+maxU)/2,(minV+maxV)/2],vertices,original:clone(model),pointerId:e.pointerId,startClient:[e.clientX,e.clientY],startWorld:world(e)};svg.setPointerCapture(e.pointerId);return;
   }catch(err){setStatus(String(err.message||err));return}}
  const semanticHit=e.target.closest('[data-semantic-loop],[data-shape-center]');
  if((tool==='select'||tool==='vertex')&&semanticHit){const l=semanticHit.dataset.semanticLoop||semanticHit.dataset.shapeCenter;
   if(tool==='select'){beginSelectGesture(e,l);return;}
   activeLoop=l;selectedShapeCenter=l;elementSelection=new Set([l]);selection.clear();clearDimensionIntent();shapeBindingDraft=null;
   gesture={kind:'semantic-move',loop:l,pointerId:e.pointerId,startClient:[e.clientX,e.clientY],startWorld:world(e),original:clone(model)};
   svg.setPointerCapture(e.pointerId);renderAll();setStatus('MOVE CENTER · semantic figure centre U/V · relationships preserve their source and coefficient');return}

  if(tool==='polygon'){const at=snapPos(world(e));const constrained=drawPoints.length?constrainOctilinear(drawPoints.at(-1),at,e.ctrlKey):at;draftCursor=constrained;drawPoints.push(constrained);pane.querySelector('[data-profile-finish]').disabled=drawPoints.length<3;draw();return}
  if(['rectangle','ellipse','circle','regularPolygon'].includes(tool)){gesture={kind:tool,pointerId:e.pointerId,startClient:[e.clientX,e.clientY],startWorld:snapPos(world(e))};svg.setPointerCapture(e.pointerId);return}
  if(v&&tool==='select'){beginSelectGesture(e,v.dataset.pointLoop);return;}
  if(v){const id=v.dataset.pointUid,l=v.dataset.pointLoop,chosen=key(l,id);if(tool==='vertex'||tool==='select'){clearDimensionIntent();
    let moving=selection.has(chosen)?new Set(selection):new Set([chosen]);if(e.shiftKey)moving=new Set([chosen]);
    const gkind=!e.shiftKey&&tool==='vertex'&&(visualEdit||!isDrivenPoint(authoredPoint(l,id)))?'move':'vertex';
    gesture={kind:gkind,pointerId:e.pointerId,startClient:[e.clientX,e.clientY],startWorld:world(e),original:clone(model),selection:moving,visualEdit,relationMode:visualEdit?relationshipMode:'offset',loop:l,uid:id};svg.setPointerCapture(e.pointerId);return}}
  const area=e.target.closest('[data-loop-area]');if(area&&tool==='select'){beginSelectGesture(e,area.dataset.loopArea);return;}
  if(ed){if(tool==='select'){beginSelectGesture(e,ed.dataset.edgeLoop);return;}gesture={kind:'edge',pointerId:e.pointerId,startClient:[e.clientX,e.clientY],startWorld:world(e),loop:ed.dataset.edgeLoop,index:Number(ed.dataset.edgeIndex)};svg.setPointerCapture(e.pointerId);return}
  if(!e.shiftKey){clearDimensionIntent();selection.clear();elementSelection.clear();selectedShapeCenter=null;shapeBindingDraft=null;renderAll()}
 });
 svg.addEventListener('pointermove',e=>{const g=gesture;if(!g){if(tool==='polygon'&&drawPoints.length){draftCursor=constrainOctilinear(drawPoints.at(-1),snapPos(world(e)),e.ctrlKey);draw()}return;}if(g.pointerId!==e.pointerId)return;if(g.kind==='select-element'){
   try{g.lastValidResult=moveSelectPreview(g,e);draw(g.lastValidResult.profile);
    const [u,v]=dragDelta(g,e);setStatus((g.copy?'COPY DRAG':'MOVE GROUP')+' · U '+fmt(g.axis==='v'?0:u)+' mm · V '+fmt(g.axis==='u'?0:v)+' mm');
   }catch(error){g.lastValidResult=null;setStatus('SELECT · '+String(error.message||error));draw()}
  }
  if(g.kind==='repeat-handle'){
   try{g.lastValidProfile=dragRepeatHandle(g.original,g.elementUid,snapPos(world(e)),inputs);draw(g.lastValidProfile)}
   catch(error){g.lastValidProfile=null;setStatus('Repeat handle · '+String(error.message||error));draw()}
  }
  if(g.kind==='semantic-resize'){
   try{g.lastValidProfile=resizePreview(g,e);draw(g.lastValidProfile);setStatus('RESIZE · '+g.handle.toUpperCase());}
   catch(error){g.lastValidProfile=null;setStatus('RESIZE · '+String(error.message||error));draw()}
  }
  if(g.kind==='move'&&Math.hypot(e.clientX-g.startClient[0],e.clientY-g.startClient[1])>4){
   try{const plan=dragPlan(g,e);
    if(!g.visualEdit&&plan.drivenCount)throw Error('PROFILE2D_POINT_DRIVEN');
    g.lastValidPlan=plan; // commit exactly the last *displayed* valid preview on release
    const [du,dv]=dragDelta(g,e);
    setStatus(plan.drivenCount?(g.relationMode==='scale'?'SCALE RELATIONSHIP':'EDIT OFFSET')+' · ΔU '+fmt(du)+' mm · ΔV '+fmt(dv)+' mm · source parameters unchanged':'MOVE VERTICES');
    draw(plan.profile);
   }catch(err){g.lastValidPlan=null;setStatus('VERTEX DRAG · '+String(err.message||err));draw()}
  }
  if(g.kind==='semantic-move'){try{g.lastValidProfile=moveSemanticShape(g.original,g.loop,...dragDelta(g,e),inputs);refreshCenterCoordinateFields(g.lastValidProfile,g.loop);draw(g.lastValidProfile)}catch(err){g.lastValidProfile=null;refreshCenterCoordinateFields(model,g.loop);setStatus('SHAPE MOVE · '+String(err.message||err));draw()}}
  if(g.kind==='transform'){try{draw(transformCandidate(g,e))}catch(err){setStatus(String(err.message||err))}}
  if(['rectangle','ellipse','circle','regularPolygon'].includes(g.kind)){drawPoints=[g.startWorld,snapPos(world(e))];draw()}
 });
 svg.addEventListener('pointerleave',()=>{if(tool==='polygon'&&draftCursor){draftCursor=null;draw()}});
 svg.addEventListener('pointerup',e=>{const k=gesture?.kind;finish(e);if(['rectangle','ellipse','circle','regularPolygon'].includes(k))drawPoints=[];draw()});svg.addEventListener('pointercancel',e=>finish(e,true));
 svg.addEventListener('lostpointercapture',e=>{if(gesture?.pointerId===e.pointerId){gesture=null;drawPoints=[];renderOutline();draw()}});
 attachCanvasGestures(svg,{onWheel:(delta,e)=>{const [x,y]=local(e);cam=zoomProfile(cam,x,y,...size(),Math.exp(-delta*.002));draw()},onPan:(dx,dy)=>{panStart??={...cam};cam=panProfile(panStart,dx,dy);draw()},onPanEnd:()=>{panStart=null;draw()},onContext:()=>{}});
  pane.querySelectorAll('[data-profile-operation]').forEach(b=>b.addEventListener('click',()=>{drawOperation=b.dataset.profileOperation;renderAll();setStatus('COMPOSITION · '+drawOperation+(drawOperation==='ADD'?' (Boolean Region2D)' :' (Region2D subtraction)' ))}));
  pane.querySelectorAll('[data-profile-tool]').forEach(b=>b.addEventListener('click',()=>{clearDimensionIntent();tool=b.dataset.profileTool;selection.clear();elementSelection.clear();selectedShapeCenter=null;bindingDraft=null;shapeBindingDraft=null;ruleBindingDraft=null;cornerBindingDraft=null;drawPoints=[];draftCursor=null;renderAll()}));
 pane.querySelectorAll('[data-profile-mirror]').forEach(b=>b.addEventListener('click',()=>{if(b.dataset.profileMirror==='profile')mirrorToggle('profile');else{const l=authoredLoop(activeLoop);if(l)mirrorToggle('figure',l.elementUid);else setStatus('MIRROR · select a figure first')}}));
 pane.querySelectorAll('[data-profile-repeat]').forEach(b=>b.addEventListener('click',()=>repeatToggle(b.dataset.profileRepeat)));
 pane.querySelector('[data-profile-visual-edit]').addEventListener('click',()=>{visualEdit=!visualEdit;relationshipMode='offset';dismissDimensionInput();activeDimension=null;renderAll();setStatus(visualEdit?'VISUAL EDIT · drag driven points to edit OFFSET; edit dimensions to change parameters':'VISUAL EDIT OFF')});
 pane.querySelector('[data-profile-frame]').addEventListener('click',()=>{if(preview.mode!=='3d')frame();if(preview.mode!=='2d')preview.frame3D();});pane.querySelector('[data-profile-back]').addEventListener('click',onBack);
 pane.querySelector('[data-profile-finish]').addEventListener('click',finishPolygon);
 pane.querySelectorAll('[data-profile-align]').forEach(b=>b.addEventListener('click',()=>align(b.dataset.profileAlign)));
 pane.querySelectorAll('[data-profile-distribute]').forEach(b=>b.addEventListener('click',()=>distribute(b.dataset.profileDistribute)));
 pane.querySelector('[data-profile-snap]').addEventListener('click',()=>{snap=!snap;renderAll()});
 pane.querySelector('[data-profile-step]').addEventListener('change',e=>{snapStep=Math.min(1e5,Math.max(.001,Number(e.target.value)||1));e.target.value=fmt(snapStep)});
 pane.addEventListener('keydown',e=>{
  if(e.target.closest?.('.rw-v1-divider'))return;
  const isField=['INPUT','TEXTAREA','SELECT'].includes(e.target.tagName)||e.target.isContentEditable;
  if(!isField&&tool==='select'){
   if((e.ctrlKey||e.metaKey)&&!e.altKey&&e.key.toLowerCase()==='c'){
    e.preventDefault();e.stopPropagation();copySelected();return;
   }
   if((e.ctrlKey||e.metaKey)&&!e.altKey&&e.key.toLowerCase()==='v'){
    e.preventDefault();e.stopPropagation();pasteSelected();return;
   }
   if(elementSelection.size&&['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key)){
    e.preventDefault();e.stopPropagation();if(busy)return;
    const step=e.altKey?10:(e.ctrlKey||e.metaKey?0.1:1);
    const u=(e.key==='ArrowRight'?1:e.key==='ArrowLeft'?-1:0)*step;
    const v=(e.key==='ArrowUp'?1:e.key==='ArrowDown'?-1:0)*step;
    try{commit(moveSelectedElements(model,[...elementSelection],u,v,inputs))}catch(error){setStatus('NUDGE · '+String(error.message||error))}return;
   }
  }
  if(e.key==='Escape'){e.stopPropagation();e.preventDefault();esc()}else if(e.key==='f'&&e.target.tagName!=='INPUT'){if(preview.mode!=='3d')frame();if(preview.mode!=='2d')preview.frame3D();e.preventDefault()}else if(e.key==='Enter'&&tool==='polygon'){finishPolygon();e.preventDefault()}else if(['Delete','Backspace'].includes(e.key)&&!isField){if(tool==='vertex')removeSelection();else if(tool==='select')deleteSelectedFigures();e.stopPropagation();e.preventDefault()}});
 const canvasObserver=typeof ResizeObserver==='undefined'?null:new ResizeObserver(()=>{
  if(pane.classList.contains('hidden'))return;
  if(initialFrame)frame();else draw();
 });
 const toolbarObserver=typeof ResizeObserver==='undefined'?null:new ResizeObserver(updateToolbarOverflow);
 return {open({objectId:id,node,object}){if(isPath2DContract(node?.parameters?.path2d?.contract)){const opened=pathSession.start({objectId:id,node,obj:object});if(opened)preview.attach('path',id);return opened;}if(commitPromise){message('PROFILE2D · commit in progress',true);return false}const p=profileForNode(node);if(!p){message('PROFILE2D · choose a Profile 2D source node');return false}try{validateDefinition(p)}catch(e){message('PROFILE2D · '+String(e.message||e),true);return false}
   if(lease||workspaceHost.getActiveEditor()){message('FOCUSED_EDITOR_ALREADY_OPEN',true);return false;}
   let acquired;
   try{
    acquired=workspaceHost.open('PROFILE_2D');
    acquired.slots.left.append(outlinePanel);
    acquired.slots.center.append(pane);
    acquired.slots.right.append(propertiesPanel);
    lease=acquired;
   }catch(err){acquired?.close();message('PROFILE2D · '+String(err.message||err),true);return false;}
   pane.querySelector('.rw-profile-header strong').textContent='Profile 2D';
   visualEdit=false;showAllLinked=false;relationshipMode='offset';activeDimension=null;closeQuickPicker();dismissDimensionInput();objectId=id;nodeId=node.id;model=clone(p);source=object||null;inputs=inputsForProfileNode(object,node);symbols=profileSymbols(object,node);selection.clear();selectedShapeCenter=null;bindingDraft=null;shapeBindingDraft=null;ruleBindingDraft=null;cornerBindingDraft=null;collapsedLoops.clear();activeLoop=model.elements[0].loopUid;tool='vertex';lastClick=null;busy=false;pendingScene=null;initialFrame=true;openToken++;pane.classList.remove('hidden');preview.attach('profile',id);canvasObserver?.observe(canvas);toolbarObserver?.observe(rail);pane.querySelector('.rw-profile-label').textContent=(object?.name||id)+' / '+node.id+' · '+(model.elements[0].shape?model.elements[0].shape.kind.toUpperCase():model.elements[0].points.length+' vertices');renderAll();pane.focus({preventScroll:true});const token=openToken;requestAnimationFrame(()=>{if(token===openToken&&!pane.classList.contains('hidden')){frame();updateToolbarOverflow()}});return true;
  },syncDocument,whenIdle(){return pathSession.active?pathSession.whenIdle():commitPromise||Promise.resolve()},deleteSelection(){if(tool==='select'&&!pathSession.active&&elementSelection.size)return deleteSelectedFigures();if(!pathSession.active&&tool==='vertex'&&selection.size){removeSelection();return true}if(pathSession.active)return pathSession.deleteSelection();return false},setTool(id){if(pathSession.active)return pathSession.setTool(id);if(!['select','vertex','insert','polygon','rectangle','circle','ellipse','regularPolygon'].includes(id))return false;tool=id;selection.clear();drawPoints=[];draftCursor=null;renderAll();return true},hide,isOpen(){return !pane.classList.contains('hidden')},frameAll:()=>{if(preview.mode!=='3d')frame();if(preview.mode!=='2d')preview.frame3D()},escape:()=>pathSession.active?pathSession.escape():esc()};
}

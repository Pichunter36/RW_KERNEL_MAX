// C2 — Path2D mode in the EXISTING focused SVG Workspace. No second Canvas,
// geometry evaluator or document. All commits go through Construction Authority.
import {defaultPath2D,validatePath2D,evaluatePath2D,setPathPoint,setPathPointBehavior,setPathClosed,togglePathMirror,setPathMirrorAxis,setPathMirrorCoordinate,insertPathPoint,removePathPoint,offsetPathPoint,replacePathWithPrimitive,setPathShapeField,offsetPathShape} from './path2d_model.js';
import {profileToScreen,screenToProfile,frameProfile,zoomProfile,panProfile,projectPointToSegment} from './profile_camera.js';
import {profileSymbols,coordinateToText,parseCoordinate} from './profile2d_expressions.js';
import {createTWVEDQuickPicker} from './twved_quick_picker.js';
import {createLengthPropertyDetailedBind} from './semantic_shape_detailed_bind.js';
import {evaluateExpression} from './typed_expression.js';
import {toolbarIcon} from './toolbar_icons.js';
import {createProfileParametersView} from './profile_parameters_view.js';
import {validateParameter} from './graph_parameters.js';
import {constrainOctilinear} from './angle_constraint.js';
import {resolveShapeProperties} from './semantic_shape2d.js';

const NS='http://www.w3.org/2000/svg';
const svgEl=(tag,props={})=>{const el=document.createElementNS(NS,tag);for(const [k,v] of Object.entries(props))el.setAttribute(k,String(v));return el};
const clone=x=>structuredClone(x);
const two=x=>Number(x.toFixed(2)).toString();
let serial=0;
const uid=(path)=>{const used=new Set(path.points.map(p=>p.pointUid));let id;do{id='path_point_'+Date.now().toString(36)+'_'+(++serial).toString(36)}while(used.has(id));return id};

export function attachPath2DWorkspace({pane,svg,outline,props,canvas,workspaceHost,onCommit,onParameterCommit,onRemoveSource,onBack,inputsForNode,onPreviewFrame=()=>{},message=()=>{}}){
 let active=false,lease=null,objectId=null,nodeId=null,model=null,object=null,inputs={},symbols=[];
 let cam={centerR:0,centerZ:0,scale:1},mode='vertex',selectedUid=null,wholeSelected=false,drag=null,drawPoints=[],draftCursor=null,snap=false,step=1,clipboard=null;
 let busy=false,commitPromise=null,pendingScene=null,picker=null,detailed=null,openGeneration=0,primitiveDraft=null,didFrame=false;
 const note=pane.querySelector('.rw-profile-note'),status=pane.querySelector('.rw-profile-status-text'),toolbar=pane.querySelector('.rw-profile-toolbar');
 const btnFinish=pane.querySelector('[data-profile-finish]');
 const label=pane.querySelector('.rw-profile-label');
 const enabledTools=new Set(['select','vertex','polygon','insert','rectangle','circle','ellipse','regularPolygon']);
 const primitiveTools=new Set(['rectangle','circle','ellipse','regularPolygon']);
 const size=()=>{const r=svg.getBoundingClientRect();return [Math.max(0,r.width),Math.max(0,r.height)]};
 const world=e=>{const r=svg.getBoundingClientRect();return screenToProfile(e.clientX-r.left,e.clientY-r.top,cam,...size())};
 const snapPt=p=>snap?p.map(v=>Math.round(v/step)*step):p;
 const info=s=>{if(active)status.textContent=s};
 const find=p=>model.points.find(pt=>pt.pointUid===p);
 const currentInputs=()=>inputsForNode(object,object?.construction?.nodes?.find(n=>n.id===nodeId));
 function calc(candidate=model){return evaluatePath2D(candidate,inputs)}
 function toolbarVisibility(on){
  for(const b of toolbar.querySelectorAll('[data-profile-tool]')){
   const permitted=enabledTools.has(b.dataset.profileTool);
   b.hidden=on&&!permitted;
   if(b.dataset.profileTool==='polygon'){b.title=on?'Draw Path (click points, Finish)':'Draw editable polygon';b.setAttribute('aria-label',on?'Draw Path':'Draw polygon');b.innerHTML=toolbarIcon(on?'draw-path':'polygon')}
   if(on&&primitiveTools.has(b.dataset.profileTool))b.title='Create one closed '+b.dataset.profileTool+' trajectory (replaces current path)';
  }
  for(const sel of ['[data-profile-operation]','[data-profile-visual-edit]','[data-profile-align]','[data-profile-distribute]'])for(const el of toolbar.querySelectorAll(sel))el.hidden=on;
  btnFinish.querySelector('.rw-profile-tool-caption')?.replaceChildren(document.createTextNode('Finish'));
  btnFinish.title=on?(model?.closed?'Finish explicitly closed path':'Finish open path'):'Finish polygon (Enter)';
 }
 function draw(candidate=model,environment=inputs){
  if(!active||size().some(n=>n<80))return;
  const [w,h]=size();svg.setAttribute('viewBox',`0 0 ${w} ${h}`);svg.replaceChildren();
  const grid=svgEl('g',{stroke:'var(--rw-line)','stroke-width':'.75','pointer-events':'none'});
  const stepWorld=10**Math.floor(Math.log10(Math.max(1e-9,80/cam.scale)));
  const gridStep=[1,2,5,10].map(k=>k*stepWorld).find(x=>x*cam.scale>=60)||stepWorld*10;
  const mn=screenToProfile(0,h,cam,w,h),mx=screenToProfile(w,0,cam,w,h);
  for(let u=Math.ceil(mn[0]/gridStep)*gridStep,k=0;u<=mx[0]&&k++<200;u+=gridStep){const x=profileToScreen([u,0],cam,w,h)[0];grid.append(svgEl('path',{d:`M${x} 0V${h}`}))}
  for(let v=Math.ceil(mn[1]/gridStep)*gridStep,k=0;v<=mx[1]&&k++<200;v+=gridStep){const y=profileToScreen([0,v],cam,w,h)[1];grid.append(svgEl('path',{d:`M0 ${y}H${w}`}))}svg.append(grid);
  const zero=profileToScreen([0,0],cam,w,h);svg.append(svgEl('path',{d:`M${zero[0]} 0V${h}`,class:'rw-profile-axis-v','pointer-events':'none'}),svgEl('path',{d:`M0 ${zero[1]}H${w}`,class:'rw-profile-axis-u','pointer-events':'none'}));
  try{
   const result=evaluatePath2D(candidate,environment);const poly=result.points.map(p=>profileToScreen([p.u,p.v],cam,w,h));
   const semantic=candidate.shape?resolveShapeProperties(candidate.shape,environment):null;
   const center=semantic?profileToScreen([semantic.centerU,semantic.centerV],cam,w,h):null;
   const polyline=semantic?svgEl(candidate.shape.kind,{
     cx:center[0],cy:center[1],...(candidate.shape.kind==='circle'?{r:semantic.radius*cam.scale}:{rx:semantic.radiusU*cam.scale,ry:semantic.radiusV*cam.scale}),
     fill:'none',stroke:'var(--rw-active-hi)','stroke-width':2,'pointer-events':'stroke'
   }):svgEl('path',{d:poly.map(([x,y],i)=>(i?'L':'M')+x+' '+y).join(' ')+(candidate.closed?'Z':''),fill:'none',stroke:'var(--rw-active-hi)','stroke-width':2,'pointer-events':'stroke'});
   polyline.dataset.pathBody='true';svg.append(polyline);
   // Only AUTHOR points receive selection handles, never tessellation samples.
   for(const p of candidate.points){const coord=q=>typeof q==='number'?q:evaluateExpression(q,environment).value;
    const [x,y]=profileToScreen([coord(p.u),coord(p.v)],cam,w,h);
    const handle=svgEl('rect',{x:x-5,y:y-5,width:10,height:10,rx:p.treatment.kind==='smooth'?5:1,fill:p.pointUid===selectedUid?'var(--rw-active-hi)':'var(--rw-raised)',stroke:'var(--rw-text)','stroke-width':1.1,class:'rw-path-point'});
    handle.dataset.pathPoint=p.pointUid;handle.setAttribute('aria-label',p.pointUid);svg.append(handle);
   }
   if(candidate.shape){const v=resolveShapeProperties(candidate.shape,environment);const center=[v.centerU,v.centerV];
    const radial=[v.centerU+(candidate.shape.kind==='circle'?v.radius:v.radiusU),v.centerV];
    for(const [id,xy] of [['center',center],['radius',radial]]){const [x,y]=profileToScreen(xy,cam,w,h);
     const handle=svgEl(id==='center'?'rect':'circle',id==='center'?{x:x-5,y:y-5,width:10,height:10,fill:'var(--rw-raised)',stroke:'var(--rw-text)'}:{cx:x,cy:y,r:5,fill:'var(--rw-active-hi)',stroke:'var(--rw-text)'});
     handle.dataset.pathShapeHandle=id;handle.setAttribute('aria-label','Path '+candidate.shape.kind+' '+id);svg.append(handle);
    }
   }

  }catch(err){info('Path2D · '+String(err.message||err))}
  if(primitiveDraft){const {kind,start,end}=primitiveDraft;try{
   const preview=replacePathWithPrimitive(model,kind,start,end);const poly=evaluatePath2D(preview,environment).points.map(p=>profileToScreen([p.u,p.v],cam,w,h));
   const shape=preview.shape?resolveShapeProperties(preview.shape,environment):null;
   if(shape){const [cx,cy]=profileToScreen([shape.centerU,shape.centerV],cam,w,h);
    svg.append(svgEl(preview.shape.kind,{cx,cy,...(preview.shape.kind==='circle'?{r:shape.radius*cam.scale}:{rx:shape.radiusU*cam.scale,ry:shape.radiusV*cam.scale}),fill:'none',stroke:'var(--rw-active-hi)','stroke-width':1.5,'stroke-dasharray':'4 3','pointer-events':'none'}));
   }else svg.append(svgEl('path',{d:poly.map(([x,y],i)=>(i?'L':'M')+x+' '+y).join(' ')+'Z',fill:'none',stroke:'var(--rw-active-hi)','stroke-width':'1.5','stroke-dasharray':'4 3','pointer-events':'none'}));
  }catch{}}
  if(drawPoints.length){const coords=[...drawPoints];if(draftCursor)coords.push(draftCursor);
   const poly=svgEl('path',{d:coords.map((p,i)=>{const [x,y]=profileToScreen(p,cam,w,h);return(i?'L':'M')+x+' '+y}).join(' '),stroke:'var(--rw-active-hi)','stroke-width':1.4,'stroke-dasharray':'4 3',fill:'none','pointer-events':'none'});svg.append(poly);
   for(const p of drawPoints){const [x,y]=profileToScreen(p,cam,w,h);svg.append(svgEl('circle',{cx:x,cy:y,r:3,fill:'var(--rw-active-hi)','pointer-events':'none'}))}
  }
  btnFinish.disabled=mode!=='polygon'||drawPoints.length<(model?.closed?3:2);
  for(const b of toolbar.querySelectorAll('[data-profile-tool]'))b.classList.toggle('active',b.dataset.profileTool===mode);
  pane.querySelector('[data-profile-snap]')?.setAttribute('aria-pressed',String(snap));
 }
 function frame(){if(!active||size().some(v=>v<80))return;try{
  const r=calc();const pairs=[...r.points.map(p=>[p.u,p.v])];cam=frameProfile(pairs,...size());didFrame=true;draw();
 }catch(err){info('Path2D · '+String(err.message||err))}}
 function closePicker(){if(!picker)return;document.removeEventListener('pointerdown',picker.outside,true);picker.root.remove();picker=null;}
 function closeDetailed(){detailed=null;renderProperties()}
 function commit(candidate){if(busy)return false;
  try{evaluatePath2D(candidate,inputs)}catch(e){info('Invalid Path2D · '+String(e.message||e));draw();return false}
  if(JSON.stringify(candidate)===JSON.stringify(model))return false;
  const previous=model,token=openGeneration;model=candidate;busy=true;render();
  commitPromise=Promise.resolve().then(()=>onCommit(objectId,nodeId,clone(candidate)))
   .then(result=>{if(result==null)throw Error('DOCUMENT_REJECTED');if(active&&token===openGeneration)info('Path2D updated');return result})
   .catch(error=>{if(active&&token===openGeneration){model=previous;info('Path2D · '+String(error.message||error));render()}return null})
   .then(result=>{busy=false;if(active&&token===openGeneration){sync(pendingScene||result);pendingScene=null;render()}return result})
   .finally(()=>{busy=false;commitPromise=null;});return true;
 }
 function setField(id,field,value){try{const c=setPathPoint(model,id,field,value);commit(c)}catch(e){info(String(e.message||e))}}
 function setPointSize(uid,value){const pt=find(uid);if(!pt||!['fillet','chamfer'].includes(pt.treatment.kind))return;try{commit(setPathPointBehavior(model,uid,pt.treatment.kind,value))}catch(e){info(String(e.message||e))}}
 function resolvePointSize(uid){const t=find(uid)?.treatment;if(!t||!['fillet','chamfer'].includes(t.kind))throw Error('PATH2D_POINT_SIZE_MISSING');const value=t.kind==='fillet'?t.radiusMm:t.setbackMm;
  const q=typeof value==='number'?{value,type:'length'}:evaluateExpression(value,inputs);if(q.type!=='length'||!Number.isFinite(q.value)||q.value<=0)throw Error('PATH2D_POINT_SIZE_DIMENSION');return {value,resolved:q.value};}
 function openQuickSizeBind(uid,anchor){closePicker();const {value}=resolvePointSize(uid);
  const root=document.createElement('section');root.className='rw-twved-picker';root.setAttribute('role','dialog');root.setAttribute('aria-label','Quick Bind Path point size');
  const heading=document.createElement('div');heading.className='rw-twved-picker-heading';heading.textContent='Quick Bind · Point size';root.append(heading);
  const list=document.createElement('div');list.className='rw-twved-picker-list';root.append(list);
  for(const sym of symbols.filter(s=>s.connected&&s.type==='length')){const b=document.createElement('button');b.type='button';b.className='rw-twved-picker-choice';b.textContent=sym.name+' · '+Number(sym.value).toFixed(2)+' mm';b.addEventListener('click',()=>{setPointSize(uid,{input:sym.portUid});closePicker()});list.append(b)}
  if(!list.children.length){const hint=document.createElement('div');hint.className='rw-twved-picker-hint';hint.textContent='No connected length parameters';list.append(hint)}
  const footer=document.createElement('div');footer.className='rw-twved-picker-footer';
  if(typeof value!=='number'){const b=document.createElement('button');b.type='button';b.textContent='Unbind';b.addEventListener('click',()=>{setPointSize(uid,resolvePointSize(uid).resolved);closePicker()});footer.append(b)}
  const more=document.createElement('button');more.type='button';more.textContent='More…';more.addEventListener('click',()=>{closePicker();detailed={uid,field:'size'};renderProperties()});footer.append(more);
  const close=document.createElement('button');close.type='button';close.textContent='Close';close.addEventListener('click',closePicker);footer.append(close);root.append(footer);document.body.append(root);
  const r=anchor.getBoundingClientRect();root.style.position='fixed';root.style.left=Math.min(window.innerWidth-root.offsetWidth-12,Math.max(8,r.left))+'px';root.style.top=Math.max(8,Math.min(window.innerHeight-root.offsetHeight-12,r.bottom+5))+'px';
  const outside=e=>{if(!root.contains(e.target))closePicker()};picker={root,outside};document.addEventListener('pointerdown',outside,true);root.querySelector('button')?.focus({preventScroll:true});
 }
 function parameterPlan(symbol,raw){
  if(!symbol?.connected||symbol.editable!==true||!symbol.parameterUid||!symbol.portUid)throw Error('PATH2D_PARAMETER_NOT_EDITABLE');
  const value=Number(String(raw).trim());if(!String(raw).trim())throw Error('PATH2D_PARAMETER_VALUE_REQUIRED');
  validateParameter({valueType:symbol.type,min:symbol.min,max:symbol.max},value);
  const next={...inputs,[symbol.portUid]:{type:symbol.type,value}};
  evaluatePath2D(model,next);return {value,parameterUid:symbol.parameterUid,next};
 }
 function applyParameter(symbol,raw,field){if(busy)return;
  try{const plan=parameterPlan(symbol,raw);if(plan.value===Number(symbol.value))return;
   if(typeof onParameterCommit!=='function')throw Error('PATH2D_PARAMETER_COMMAND_UNAVAILABLE');
   const token=openGeneration;busy=true;
   commitPromise=Promise.resolve().then(()=>onParameterCommit(objectId,plan.parameterUid,plan.value))
    .then(result=>{if(!result?.objects)throw Error('PATH2D_PARAMETER_DOCUMENT_REJECTED');return result})
    .catch(err=>{if(active&&token===openGeneration){info('PARAMETERS · '+String(err.message||err));if(field)field.value=String(symbol.value)}return null})
    .then(result=>{busy=false;if(active&&token===openGeneration){sync(pendingScene||result);pendingScene=null;render()}return result})
    .finally(()=>{busy=false;commitPromise=null});
  }catch(e){if(field)field.value=String(symbol.value);info('PARAMETERS · '+String(e.message||e));}
 }
 function renderOutline(){
  outline.replaceChildren();
  const header=document.createElement('div');header.className='rw-profile-loop-group';
  const head=document.createElement('div');head.className='rw-profile-loop-headrow';
  const name=document.createElement('strong');name.style.flex='1';name.textContent='Path · '+(model.closed?'Closed':'Open');
  const toggle=document.createElement('button');toggle.className='rw-profile-side-action';toggle.type='button';toggle.textContent=model.closed?'Open path':'Close path';toggle.title='Toggle open / closed without changing point positions';
  toggle.disabled=!!model.mirror?.enabled||!!model.shape;toggle.title=model.shape?'Circle/Ellipse are always closed; draw a new polygon to edit vertices':model.mirror?.enabled?'Disable Symmetry before closing the path':toggle.title;
  toggle.addEventListener('click',()=>{try{commit(setPathClosed(model,!model.closed))}catch(e){info(String(e.message||e))}});head.append(name,toggle);
  header.append(head);outline.append(header);
  for(const [index,p] of model.points.entries()){
   const row=document.createElement('div');row.className='rw-profile-vertex-row'+(selectedUid===p.pointUid?' selected':'');
   const label=document.createElement('button');label.type='button';label.className='rw-profile-vertex-pick';label.textContent='P'+(index+1);label.title=p.pointUid;label.addEventListener('click',()=>{selectedUid=p.pointUid;mode='vertex';render()});row.append(label);
   for(const coord of ['u','v']){
    const cell=document.createElement('div');cell.className='rw-visual-coordinate-cell';cell.style.display='flex';cell.style.alignItems='center';cell.style.minWidth='0';
    const input=document.createElement('input');input.className='rw-profile-coordinate'+(typeof p[coord]==='number'?'':' is-expression');input.value=coordinateToText(p[coord],symbols);input.title='Coordinate '+coord.toUpperCase()+' · precise value or expression';
    input.addEventListener('change',()=>{try{setField(p.pointUid,coord,parseCoordinate(input.value,symbols))}catch(e){info(String(e.message||e));input.value=coordinateToText(p[coord],symbols)}});
    input.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter'){e.preventDefault();input.blur()}if(e.key==='Escape'){input.value=coordinateToText(p[coord],symbols);input.blur()}});
    cell.append(input);
    const bind=document.createElement('button');bind.type='button';bind.className='rw-p45-icon-button';bind.title='Quick Bind '+coord.toUpperCase();bind.setAttribute('aria-label',bind.title);bind.innerHTML=toolbarIcon('bind');
    bind.addEventListener('click',()=>openQuickBind(p.pointUid,coord,bind));cell.append(bind);row.append(cell);
   }
   outline.append(row);
   if(p.pointUid===selectedUid){const actions=document.createElement('div');actions.className='rw-p5-point-behavior';actions.style.display='flex';actions.style.gap='4px';actions.style.padding='3px 7px';
    const endpoint=!model.closed&&(index===0||index===model.points.length-1);
    for(const [kind,icon,label] of [['sharp','corner-none','Sharp'],['fillet','corner-fillet','Fillet'],['chamfer','corner-chamfer','Chamfer'],['smooth','point-smooth','Smooth']]){
     const btn=document.createElement('button');btn.type='button';btn.className='rw-p45-icon-button'+(p.treatment.kind===kind?' active':'');btn.title=endpoint&&['fillet','chamfer'].includes(kind)?label+' unavailable at open endpoints':label+' · '+p.pointUid;btn.setAttribute('aria-label',btn.title);btn.setAttribute('aria-pressed',String(p.treatment.kind===kind));btn.innerHTML=toolbarIcon(icon);
     btn.disabled=endpoint&&['fillet','chamfer'].includes(kind);
     btn.addEventListener('click',()=>{try{commit(setPathPointBehavior(model,p.pointUid,kind))}catch(e){info(String(e.message||e))}});actions.append(btn);
    }
    outline.append(actions);
    if(['fillet','chamfer'].includes(p.treatment.kind)){
     const row=document.createElement('div');row.className='rw-p52-point-size';
     const lbl=document.createElement('label');lbl.textContent=p.treatment.kind==='fillet'?'Radius · mm':'Distance · mm';
     const {value}=resolvePointSize(p.pointUid),input=document.createElement('input');input.type='text';input.className='rw-profile-coordinate'+(typeof value==='number'?'':' is-expression');input.value=coordinateToText(value,symbols);
     input.setAttribute('aria-label',lbl.textContent+' for '+p.pointUid);
     input.addEventListener('change',()=>{try{setPointSize(p.pointUid,parseCoordinate(input.value,symbols))}catch(e){info(String(e.message||e));input.value=coordinateToText(value,symbols)}});
     input.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter'){e.preventDefault();input.blur()}if(e.key==='Escape'){input.value=coordinateToText(value,symbols);input.blur()}});
     const bind=document.createElement('button');bind.type='button';bind.className='rw-visual-bind-coordinate';bind.title='Quick Bind point size';bind.innerHTML=toolbarIcon('bind');bind.addEventListener('click',()=>openQuickSizeBind(p.pointUid,bind));row.append(lbl,input,bind);outline.append(row);
    }
   }
  }
 }
 function renderProperties(){props.replaceChildren();const heading=document.createElement('div');heading.className='rw-visual-section-title';heading.textContent='Path 2D';props.append(heading);
  const help=document.createElement('div');help.className='rw-visual-help';help.textContent='One Path per source · Draw a new Path to replace the old. Delete does not remove Path2D. Circle/Ellipse remain semantic shapes (center + radii). Ctrl = 0/45/90°.';props.append(help);
  if(model.shape){
   const fieldValues=resolveShapeProperties(model.shape,inputs);
   const shapeHeader=document.createElement('div');shapeHeader.className='rw-visual-section-title';shapeHeader.textContent=model.shape.kind.toUpperCase()+' · SEMANTIC';props.append(shapeHeader);
   const fields=model.shape.kind==='circle'?['centerU','centerV','radius']:['centerU','centerV','radiusU','radiusV'];
   for(const field of fields){const r=document.createElement('div');r.className='rw-visual-coordinate-cell';
    const label=document.createElement('label');label.textContent=field==='centerU'?'Center U':field==='centerV'?'Center V':field==='radius'?'Radius':field==='radiusU'?'Radius U':'Radius V';
    const input=document.createElement('input');input.type='text';input.className='rw-profile-coordinate'+(typeof model.shape[field]==='number'?'':' is-expression');input.value=coordinateToText(model.shape[field],symbols);input.setAttribute('aria-label',label.textContent);
    input.addEventListener('change',()=>{try{commit(setPathShapeField(model,field,parseCoordinate(input.value,symbols)))}catch(e){info(String(e.message||e));input.value=coordinateToText(model.shape[field],symbols)}});
    input.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter')input.blur();if(e.key==='Escape'){input.value=coordinateToText(model.shape[field],symbols);input.blur()}});
    const bind=document.createElement('button');bind.type='button';bind.className='rw-visual-bind-coordinate';bind.innerHTML=toolbarIcon('bind');bind.title='Detailed Bind '+label.textContent;
    bind.addEventListener('click',()=>{detailed={shapeField:field};renderProperties()});r.append(label,input,bind);props.append(r);
   }
   if(detailed?.shapeField){const field=detailed.shapeField;props.append(createLengthPropertyDetailedBind({label:'Path shape · '+field,value:model.shape[field],current:fieldValues[field],symbols,inputs,
    onApply:v=>{detailed=null;commit(setPathShapeField(model,field,v))},onExpression:v=>{detailed=null;commit(setPathShapeField(model,field,v))},
    onUnbind:()=>{detailed=null;commit(setPathShapeField(model,field,fieldValues[field]))},onCancel:()=>{detailed=null;renderProperties()}}));}
  }
  props.append(createProfileParametersView(symbols,{onChange:(s,raw,field)=>applyParameter(s,raw,field),
   onScrubPreview:(s,value)=>{try{const plan=parameterPlan(s,String(value));const evaluated=evaluatePath2D(model,plan.next);draw(model,plan.next);return true}catch(e){info('PARAMETERS · '+String(e.message||e));return false}},
   onScrubCommit:(s,value)=>applyParameter(s,String(value),null),onScrubCancel:()=>draw(),busy}));
  const group=document.createElement('section');group.className='rw-profile-inspector-content';
  const headingMirror=document.createElement('div');headingMirror.className='rw-visual-section-title';headingMirror.textContent='SYMMETRY · Path';group.append(headingMirror);
  const toggleMirror=document.createElement('button');toggleMirror.type='button';toggleMirror.disabled=!!model.shape;toggleMirror.className='rw-profile-inspector-minor';toggleMirror.textContent=model.mirror?.enabled?'Disable Symmetry':'+ Symmetry';
  toggleMirror.title='Mirror joined continuation of ONE open path. The last authored point lies on the mirror axis.';
  toggleMirror.addEventListener('click',()=>{try{commit(togglePathMirror(model))}catch(e){info(String(e.message||e))}});group.append(toggleMirror);
  if(model.mirror?.enabled){
   const buttons=document.createElement('div');buttons.className='rw-visual-coordinate-actions';
   for(const axis of ['U','V']){const b=document.createElement('button');b.type='button';b.className='rw-p45-icon-button'+(model.mirror.axis===axis?' active':'');b.textContent=axis;b.setAttribute('aria-pressed',String(model.mirror.axis===axis));b.title='Mirror across '+axis+' = constant';b.addEventListener('click',()=>{try{commit(setPathMirrorAxis(model,axis))}catch(e){info(String(e.message||e))}});buttons.append(b)}group.append(buttons);
   const coordRow=document.createElement('div');coordRow.className='rw-visual-coordinate-cell';const label=document.createElement('label');label.textContent=model.mirror.axis+' axis (mm)';coordRow.append(label);
   const axisInput=document.createElement('input');axisInput.type='text';axisInput.className='rw-profile-coordinate';axisInput.value=coordinateToText(model.mirror.coordinate,symbols);
   axisInput.addEventListener('change',()=>{try{commit(setPathMirrorCoordinate(model,parseCoordinate(axisInput.value,symbols)))}catch(e){info(String(e.message||e));axisInput.value=coordinateToText(model.mirror.coordinate,symbols)}});
   axisInput.addEventListener('keydown',e=>{e.stopPropagation();if(e.key==='Enter')axisInput.blur()});coordRow.append(axisInput);group.append(coordRow);
   const guide=document.createElement('div');guide.className='rw-visual-help';guide.textContent='The last point is the mirror seam. Opposite points, their Fillet/Chamfer and offsets are derived, not authored.';group.append(guide);
  }props.append(group);
  if(selectedUid){const p=find(selectedUid);if(p){const current=document.createElement('div');current.className='rw-visual-section-title';current.textContent='Selected · '+p.pointUid;props.append(current);}}
  if(detailed){const p=find(detailed.uid);if(p){const isSize=detailed.field==='size',raw=isSize?resolvePointSize(detailed.uid):{value:p[detailed.axis],resolved:typeof p[detailed.axis]==='number'?p[detailed.axis]:evaluateExpression(p[detailed.axis],inputs).value};
   const apply=v=>{if(isSize)setPointSize(detailed.uid,v);else setField(detailed.uid,detailed.axis,v);detailed=null};
   props.append(createLengthPropertyDetailedBind({label:isSize?'Path point '+p.pointUid+' · '+p.treatment.kind+' size':'Path point '+detailed.axis.toUpperCase(),value:raw.value,current:raw.resolved,symbols,inputs,
    onApply:apply,onExpression:apply,onUnbind:()=>apply(raw.resolved),onCancel:closeDetailed}));}}
 }
 function render(){if(!active)return;renderOutline();renderProperties();draw()}
 function openQuickBind(uid,axis,anchor){closePicker();
  const fake={elements:[{loopUid:'path',points:model.points}]},target=[{loopUid:'path',pointUid:uid,axis}];
  const onMore=()=>{closePicker();detailed={uid,axis};renderProperties()};
  const onUnbind=()=>{const value=find(uid)[axis],val=typeof value==='number'?value:evaluateExpression(value,inputs).value;closePicker();setField(uid,axis,val)};
  const choices=createTWVEDQuickPicker({profile:fake,targets:target,symbols,inputs,
   onChoose:plan=>{closePicker();setField(uid,axis,plan.profile.elements[0].points.find(p=>p.pointUid===uid)[axis])},onMore,onUnbind,onCancel:closePicker});
  const root=choices.root;document.body.append(root);const r=anchor.getBoundingClientRect();root.style.position='fixed';root.style.left=Math.min(window.innerWidth-root.offsetWidth-12,Math.max(8,r.left))+'px';root.style.top=Math.max(8,Math.min(window.innerHeight-root.offsetHeight-12,r.bottom+5))+'px';
  const outside=e=>{if(!root.contains(e.target))closePicker()};picker={root,outside};document.addEventListener('pointerdown',outside,true);choices.focus();
 }
 function sync(scene){if(!active||!scene||busy){if(busy)pendingScene=scene;return false}
  const obj=scene.objects?.find(o=>o.id===objectId),node=obj?.construction?.nodes?.find(n=>n.id===nodeId),next=node?.parameters?.path2d;
  if(!next||!['RW_KERNEL_PATH2D_1.0','RW_KERNEL_PATH2D_1.1'].includes(next.contract)){stop();onBack();return false}
  const ni=inputsForNode(obj,node),changed=JSON.stringify(next)!==JSON.stringify(model),inputsChanged=JSON.stringify(ni)!==JSON.stringify(inputs);
  object=obj;inputs=ni;const previousSymbols=JSON.stringify(symbols);symbols=profileSymbols(obj,node);
  if(changed){model=clone(next);selectedUid=model.points.some(p=>p.pointUid===selectedUid)?selectedUid:null;drag=null;drawPoints=[];draftCursor=null;primitiveDraft=null;detailed=null;closePicker()}
  if(changed||inputsChanged||previousSymbols!==JSON.stringify(symbols)){render();return true}return false;
 }
 function stop(){if(!active)return;active=false;openGeneration++;closePicker();drag=null;drawPoints=[];draftCursor=null;primitiveDraft=null;detailed=null;pendingScene=null;
  toolbarVisibility(false);lease?.close();lease=null;}
 function start({objectId:id,node,obj}){
  const path=node?.parameters?.path2d;try{validatePath2D(path);evaluatePath2D(path,inputsForNode(obj,node))}catch(e){message('PATH2D · '+String(e.message||e),true);return false}
  if(active||workspaceHost.getActiveEditor()){message('FOCUSED_EDITOR_ALREADY_OPEN',true);return false}
  let acquired;try{acquired=workspaceHost.open('PROFILE_2D');acquired.slots.left.append(outline.parentElement);acquired.slots.center.append(pane);acquired.slots.right.append(props.parentElement);lease=acquired}
  catch(e){acquired?.close();message('PATH2D · '+String(e.message||e),true);return false}
  active=true;primitiveDraft=null;wholeSelected=false;objectId=id;nodeId=node.id;object=obj;model=clone(path);inputs=inputsForNode(obj,node);symbols=profileSymbols(obj,node);mode='vertex';selectedUid=null;drawPoints=[];draftCursor=null;busy=false;pendingScene=null;cam={centerR:0,centerZ:0,scale:1};didFrame=false;openGeneration++;
  pane.classList.remove('hidden');note.classList.add('hidden');pane.querySelector('.rw-profile-header strong').textContent='Path 2D';label.textContent=(obj?.name||id)+' / '+node.id+' · '+(path.closed?'closed':'open');toolbarVisibility(true);render();pane.focus({preventScroll:true});requestAnimationFrame(()=>{if(active)frame()});return true;
 }
 function finishDraw(){if(mode!=='polygon'||drawPoints.length<(model.closed?3:2)){info('Path · at least '+(model.closed?3:2)+' points required');return}
  const next=clone(model);next.contract='RW_KERNEL_PATH2D_1.0';delete next.shape;next.points=drawPoints.map(([u,v])=>({pointUid:uid(next),u,v,treatment:{kind:'sharp'}}));
  if(commit(next)){drawPoints=[];draftCursor=null;selectedUid=null;mode='vertex';render()}
 }
 async function removeSourceNode(){if(typeof onRemoveSource!=='function'){info('PATH2D_REMOVE_SOURCE_UNAVAILABLE');return false}
  if(busy)return false;busy=true;try{const result=await onRemoveSource(objectId,nodeId);if(!result?.objects)throw Error('PATH2D_REMOVE_SOURCE_REJECTED');onBack();return true}
  catch(e){info('PATH2D REMOVE · '+String(e.message||e));return false}finally{busy=false}}
 function removeSelected(){info('Path2D · Delete disabled. Draw a new path to replace the existing path.');return true}
 function onKey(e){if(!active)return;
  if(e.target.closest?.('.rw-v1-divider'))return;
  const field=['INPUT','SELECT','TEXTAREA'].includes(e.target.tagName)||e.target.isContentEditable;
  if(field)return;
  const ctrl=e.ctrlKey||e.metaKey;
  if(ctrl&&e.key.toLowerCase()==='c'&&selectedUid){clipboard=clone(find(selectedUid));e.preventDefault();e.stopImmediatePropagation();return}
  if(ctrl&&e.key.toLowerCase()==='v'&&clipboard){try{const p=clone(clipboard);p.pointUid=uid(model);const next=clone(model);next.points.push(p);const offset=offsetPathPoint(next,p.pointUid,10,10);if(commit(offset))selectedUid=p.pointUid;}catch(err){info(String(err.message||err))}e.preventDefault();e.stopImmediatePropagation();return}
  if(['ArrowLeft','ArrowRight','ArrowUp','ArrowDown'].includes(e.key)&&selectedUid){const amount=e.altKey?10:ctrl?.1:1;const u=(e.key==='ArrowRight'?1:e.key==='ArrowLeft'?-1:0)*amount,v=(e.key==='ArrowUp'?1:e.key==='ArrowDown'?-1:0)*amount;
   try{commit(offsetPathPoint(model,selectedUid,u,v))}catch(err){info(String(err.message||err))}e.preventDefault();e.stopImmediatePropagation();return}
  if(['Delete','Backspace'].includes(e.key)){removeSelected();e.preventDefault();e.stopImmediatePropagation();return}
  if(e.key==='Enter'&&mode==='polygon'){finishDraw();e.preventDefault();e.stopImmediatePropagation();return}
  if(e.key==='Escape'){if(wholeSelected){wholeSelected=false;render()}else if(drawPoints.length){drawPoints=[];draftCursor=null;draw()}else if(primitiveDraft){primitiveDraft=null;draw()}else if(drag){drag=null;draw()}else if(selectedUid){selectedUid=null;render()}else onBack();e.preventDefault();e.stopImmediatePropagation();return}
  if(e.key.toLowerCase()==='f'){onPreviewFrame();e.preventDefault();e.stopImmediatePropagation();return;}
  e.stopImmediatePropagation(); // The Profile2D key router must never edit Path2D.
 }
 // PathMode captures the same SVG/pane events BEFORE legacy Profile2D handlers.
 pane.addEventListener('click',e=>{if(!active)return;
  const b=e.target.closest('button');if(!b)return;
  if(b.hasAttribute('data-profile-back')){e.preventDefault();e.stopImmediatePropagation();onBack();return}
  if(b.hasAttribute('data-profile-frame')){e.preventDefault();e.stopImmediatePropagation();onPreviewFrame();return}
  if(b.hasAttribute('data-profile-finish')){e.preventDefault();e.stopImmediatePropagation();finishDraw();return}
  if(b.hasAttribute('data-profile-tool')){e.preventDefault();e.stopImmediatePropagation();mode=b.dataset.profileTool;wholeSelected=false;drawPoints=[];draftCursor=null;primitiveDraft=null;render();return}
  if(b.hasAttribute('data-profile-snap')){e.preventDefault();e.stopImmediatePropagation();snap=!snap;draw();return}
 },true);
 pane.addEventListener('keydown',onKey,true);
 svg.addEventListener('pointerdown',e=>{if(!active)return;e.stopImmediatePropagation();if(e.button===2){drag={kind:'pan',x:e.clientX,y:e.clientY,camera:cam,pointerId:e.pointerId};svg.setPointerCapture(e.pointerId);return}
  if(e.button!==0||busy)return;
  const w=snapPt(world(e));
  if(mode==='polygon'){wholeSelected=false;const p=drawPoints.length?constrainOctilinear(drawPoints.at(-1),w,e.ctrlKey):w;drawPoints.push(p);draftCursor=p;draw();return}
  if(primitiveTools.has(mode)){wholeSelected=false;primitiveDraft={kind:mode,start:w,end:w,pointerId:e.pointerId};svg.setPointerCapture(e.pointerId);draw();return}
  if(mode==='insert'&&model.shape){info('Circle/Ellipse: edit center/radius; draw a Polygon to edit vertices.');return;}
  if(mode==='insert'){try{const resolved=calc(),pts=model.points.map(p=>{const q=resolved.points.find(v=>v.pointUid===p.pointUid);return q?[q.u,q.v]:null});let best=null;
   for(let i=0;i<(model.closed?pts.length:pts.length-1);i++){const a=pts[i],b=pts[(i+1)%pts.length],q=projectPointToSegment(w,a,b),d=Math.hypot(q.point[0]-w[0],q.point[1]-w[1]);if(!best||d<best.d)best={d,i,q}}
   if(best&&best.d<12/cam.scale){const p={pointUid:uid(model),u:best.q.point[0],v:best.q.point[1],treatment:{kind:'sharp'}};if(commit(insertPathPoint(model,model.points[best.i].pointUid,p)))selectedUid=p.pointUid}
   else info('Insert · click close to an existing segment');
  }catch(err){info(String(err.message||err))}return}
  const shapeHandle=e.target.closest('[data-path-shape-handle]');if(shapeHandle&&model.shape){drag={kind:shapeHandle.dataset.pathShapeHandle==='center'?'shape-center':'shape-radius',pointerId:e.pointerId,start:w,original:clone(model),preview:null};svg.setPointerCapture(e.pointerId);return;}
  const handle=e.target.closest('[data-path-point]');if(handle){selectedUid=handle.dataset.pathPoint;drag={kind:'point',pointerId:e.pointerId,start:w,original:clone(model),uid:selectedUid,preview:null};svg.setPointerCapture(e.pointerId);render();return}
  const line=e.target.closest('[data-path-body]');if(line&&mode==='select'){
   selectedUid=null;wholeSelected=true;drag={kind:'all',pointerId:e.pointerId,start:w,original:clone(model),preview:null};svg.setPointerCapture(e.pointerId);render();return}
  selectedUid=null;wholeSelected=false;render();
 },true);
 svg.addEventListener('pointermove',e=>{if(!active)return;e.stopImmediatePropagation();if(primitiveDraft){if(e.pointerId===primitiveDraft.pointerId){primitiveDraft.end=snapPt(world(e));draw()}return}if(!drag){if(mode==='polygon'&&drawPoints.length){draftCursor=constrainOctilinear(drawPoints.at(-1),snapPt(world(e)),e.ctrlKey);draw()}return}
  if(drag.pointerId!==e.pointerId)return;
  if(drag.kind==='pan'){cam=panProfile(drag.camera,e.clientX-drag.x,e.clientY-drag.y);draw();return}
  const now=snapPt(world(e)),du=now[0]-drag.start[0],dv=now[1]-drag.start[1];try{
   let next=drag.original;if(drag.kind==='shape-center')next=offsetPathShape(next,du,dv);
   else if(drag.kind==='shape-radius'){const center=resolveShapeProperties(next.shape,inputs);const d=Math.hypot(now[0]-center.centerU,now[1]-center.centerV);next=setPathShapeField(next,next.shape.kind==='circle'?'radius':'radiusU',d);}
   else if(drag.kind==='point')next=offsetPathPoint(next,drag.uid,du,dv);
   else if(drag.kind==='all'){if(next.shape)next=offsetPathShape(next,du,dv);else for(const p of next.points)next=offsetPathPoint(next,p.pointUid,du,dv)}
   evaluatePath2D(next,inputs);drag.preview=next;draw(next);
  }catch(err){drag.preview=null;info('Path drag · '+String(err.message||err))}
 },true);
 svg.addEventListener('pointerup',e=>{if(!active)return;e.stopImmediatePropagation();if(primitiveDraft?.pointerId===e.pointerId){const item=primitiveDraft;primitiveDraft=null;try{svg.releasePointerCapture(e.pointerId)}catch{}try{if(commit(replacePathWithPrimitive(model,item.kind,item.start,snapPt(world(e))))){mode='vertex';selectedUid=null}}catch(err){info('Path shape · '+String(err.message||err))}draw();return}if(drag&&drag.pointerId===e.pointerId){const current=drag;drag=null;try{svg.releasePointerCapture(e.pointerId)}catch{}if(current.preview)commit(current.preview);else draw()}
 },true);
 svg.addEventListener('pointercancel',e=>{if(!active)return;e.stopImmediatePropagation();primitiveDraft=null;drag=null;draw()},true);
 svg.addEventListener('pointerleave',e=>{if(!active)return;if(mode==='polygon'&&drawPoints.length){draftCursor=null;draw()}},true);
 svg.addEventListener('wheel',e=>{if(!active)return;e.preventDefault();e.stopImmediatePropagation();const rect=svg.getBoundingClientRect();cam=zoomProfile(cam,e.clientX-rect.left,e.clientY-rect.top,...size(),Math.exp(-e.deltaY*.002));draw()}, {capture:true,passive:false});
 svg.addEventListener('contextmenu',e=>{if(active){e.preventDefault();e.stopImmediatePropagation()}},true);
 const resize=typeof ResizeObserver==='undefined'?null:new ResizeObserver(()=>{if(active)draw()});if(resize)resize.observe(canvas);
 pane.querySelector('[data-profile-step]')?.addEventListener('change',e=>{if(active){step=Math.min(100000,Math.max(.001,Number(e.target.value)||1));e.target.value=two(step)}});
 return {get active(){return active},get needsFrame(){return active&&!didFrame},start,stop,sync,render,frame,draw,whenIdle:()=>commitPromise||Promise.resolve(),escape:()=>{if(!active)return false;if(drawPoints.length){drawPoints=[];draftCursor=null;draw()}else if(selectedUid){selectedUid=null;render()}else onBack();return true},deleteSelection:removeSelected,setTool:id=>{if(!enabledTools.has(id))return false;mode=id;wholeSelected=false;drawPoints=[];draftCursor=null;render();return true}};
}

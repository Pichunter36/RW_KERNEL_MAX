import {authoredParameterValue,effectiveParameterValue,parameterNode,ownedPresentationLinks,isParameterDriven} from './owned_parameter.js';
// S3.4 Construction View: authoritative graph model, modular navigation, DOM-measured SVG wires.
// The canvas never assumes a specific node's size or port count.
import {bezierForPorts,graphToClientDelta} from './construction_geometry.js';
import {attachConstructionNavigation} from './construction_navigation.js';
import {dynamicPortsFor} from './construction_model.js';
import {createConstructionAddMenu} from './construction_add_menu.js';
import {copyGraphSelection} from './construction_editing.js';
import {parameterType} from './graph_parameters.js';
import {toolbarIcon} from './toolbar_icons.js';
import {composeCompactNode} from './construction_node_design.js';
const SVG_NS='http://www.w3.org/2000/svg';
// Preview is intentionally rounded; editable inputs always show the original value.
export const compactNumber=n=>{if(typeof n!=='number'||!Number.isFinite(n))return String(n);return String(Number(n.toFixed(2)))};
const editNumber=n=>n==null?'':String(n);
const escapeHtml=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));

export function createConstructionView(root,{dispatch,message,onClose,onTransfer,onOpen,onHide}={}){
 let catalog={operations:[]},object=null,selectedNodes=new Set(),pending=null,zoom=1;
 let onEnterProfile=null,clipboard=null,clipboardOwner=null,pasteSelecting=null;const expandedParameters=new Set();
 const body=root.querySelector('.construction-canvas'),head=root.querySelector('.construction-object');
 // J1 compact transfer menu is a UI action; file IO and authority remain outside this View.
 const transferHost=document.createElement('div');transferHost.className='construction-transfer';
 const transferButton=document.createElement('button');transferButton.type='button';transferButton.className='construction-transfer-button';
 transferButton.title='Import / Export Construction';transferButton.setAttribute('aria-label','Import / Export Construction');transferButton.setAttribute('aria-haspopup','menu');transferButton.setAttribute('aria-expanded','false');
 transferButton.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M4 17h16M8 3l-4 4 4 4M16 13l4 4-4 4"/></svg><span>IMPORT | EXPORT</span>';
 const transferMenu=document.createElement('div');transferMenu.className='construction-transfer-menu hidden';transferMenu.setAttribute('role','menu');
 for(const [id,label,svg] of [
  ['export-json','Export JSON','<path d="M12 3v12m-4-4 4 4 4-4M4 17v4h16v-4"/>'],
  ['import-json','Import JSON','<path d="M12 21V9m-4 4 4-4 4 4M4 7V3h16v4"/>'],
  ['export-glb','Export GLB','<path d="m12 3 9 5-9 5-9-5 9-5zm-9 5v9l9 5 9-5V8M12 13v9"/>']]){
  const button=document.createElement('button');button.type='button';button.dataset.constructionTransfer=id;button.setAttribute('role','menuitem');button.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true">${svg}</svg><span>${label}</span>`;transferMenu.append(button);
 }
 transferHost.append(transferButton,transferMenu);root.querySelector('.construction-actions').prepend(transferHost);
 const closeTransfer=()=>{transferMenu.classList.add('hidden');transferButton.setAttribute('aria-expanded','false')};
 transferButton.addEventListener('click',e=>{e.stopPropagation();if(!object?.construction)return;
  const next=transferMenu.classList.contains('hidden');closeTransfer();if(next){transferMenu.classList.remove('hidden');transferButton.setAttribute('aria-expanded','true')}});
 transferMenu.addEventListener('click',e=>{const cmd=e.target.closest('[data-construction-transfer]');if(!cmd||!object?.construction)return;
  e.stopPropagation();const action=cmd.dataset.constructionTransfer,id=object.id;closeTransfer();onTransfer?.({action,objectId:id,objectName:object.name});});
 document.addEventListener('pointerdown',e=>{if(!transferHost.contains(e.target))closeTransfer()});
 document.addEventListener('keydown',e=>{if(e.key==='Escape')closeTransfer()});

 const frameButton=document.createElement('button');frameButton.className='construction-frame';frameButton.title='Frame All (F)';frameButton.setAttribute('aria-label','Frame All');frameButton.innerHTML='<svg viewBox="0 0 24 24"><path d="M4 10V4h6M14 4h6v6M20 14v6h-6M10 20H4v-6"/></svg>';root.querySelector('.construction-actions').prepend(frameButton);frameButton.addEventListener('click',frameAll);
 let stage=null,content=null,svg=null,graph=null,wireRequest=0,selectedOwnedWire=null;
 let minimap=null;
 const operations=()=>catalog.operations.filter(op=>op.available!==false&&op.category!=='Outputs'&&op.operationId!=='rw.operation.object.geometry');
 const addButton=root.querySelector('.construction-add');addButton.remove();
 const categoryBar=document.createElement('div');categoryBar.className='rw-node-category-bar';categoryBar.setAttribute('role','toolbar');categoryBar.setAttribute('aria-label','Construction node categories');
 root.querySelector('.construction-actions').prepend(categoryBar);
 const addMenu=createConstructionAddMenu(root,{select:(operationId,position)=>{if(object)void dispatch('construction.add_node',object.id,{operationId,position})}});
 const graphInsertion=()=>[Math.round((body.scrollLeft+body.clientWidth*.5)/zoom),Math.round((body.scrollTop+body.clientHeight*.5)/zoom)];
 function renderCategoryBar(){categoryBar.replaceChildren();const list=addMenu.groupOperations();const names=[...new Set(['Input','Source','Generator','Modifier','Operations','Assembly','Utility',...list.map(x=>x[0])])];for(const name of names){
   const button=document.createElement('button');button.className='construction-node-category';button.textContent=name;button.disabled=false;
   button.addEventListener('click',()=>{if(!object?.construction){message('Select a Construction object first');return}if(addMenu.isOpen()){addMenu.close();return}const rect=button.getBoundingClientRect(),host=root.getBoundingClientRect();addMenu.show({x:rect.left-host.left,y:rect.bottom-host.top+2,catalog,initialCategory:name,position:graphInsertion()})});categoryBar.append(button);
 }}
 const spec=id=>catalog.operations.find(op=>op.operationId===id);
 const requestWires=()=>{if(wireRequest)cancelAnimationFrame(wireRequest);wireRequest=requestAnimationFrame(drawWires)};
 const center=(element,side)=>{
  const rect=element.getBoundingClientRect(),parent=content.getBoundingClientRect();
  return {x:((side==='output'?rect.right+3:rect.left-3)-parent.left)/zoom,y:(rect.top+rect.height*.5-parent.top)/zoom};
 };
 function drawWires(){wireRequest=0;if(!content||!svg||!graph)return;
  svg.replaceChildren();for(const link of graph.connections){
   let from=Array.from(content.querySelectorAll('[data-output-node]')).find(x=>x.dataset.outputNode===link.fromNode&&x.dataset.outputPort===link.fromPort);
   // Hidden owned reference keeps its real outgoing typed wires. Draw their
   // visual origin on the owning Primitive, not on the hidden parameter node.
   if(!from){
    const ref=graph.nodes.find(n=>n.id===link.fromNode&&n.hiddenInGraph&&n.operationId==='rw.operation.input.parameter');
    const owned=ref&&graph.interfaceParameters?.find(p=>p.uid===ref.parameters?.parameterUid&&p.owner);
    if(owned)from=Array.from(content.querySelectorAll('[data-owned-anchor]')).find(x=>x.dataset.ownerNode===owned.owner.nodeId&&x.dataset.ownerParameter===owned.owner.parameterId);
   }
   const to=Array.from(content.querySelectorAll('[data-input-node]')).find(x=>x.dataset.inputNode===link.toNode&&x.dataset.inputPort===link.toPort);
   if(!from||!to)continue;
   const curve=document.createElementNS(SVG_NS,'path');curve.setAttribute('d',bezierForPorts(center(from,'output'),center(to,'input')));curve.classList.add('construction-wire');curve.dataset.connectionToNode=link.toNode;curve.dataset.connectionToPort=link.toPort;curve.title='Ctrl+click to disconnect';curve.addEventListener('click',e=>{if((e.ctrlKey||e.metaKey)&&object){e.preventDefault();e.stopPropagation();void dispatch('construction.disconnect',object.id,{toNode:link.toNode,toPort:link.toPort})}});svg.appendChild(curve);
  }
  for(const link of ownedPresentationLinks(graph)){
   const from=Array.from(content.querySelectorAll('[data-output-node]')).find(x=>x.dataset.outputNode===link.fromNode&&x.dataset.outputPort==='value');
   const to=Array.from(content.querySelectorAll('[data-owned-anchor]')).find(x=>x.dataset.ownerNode===link.toNode&&x.dataset.ownerParameter===link.toParameter);
   if(!from||!to)continue;
   const curve=document.createElementNS(SVG_NS,'path');
   curve.setAttribute('d',bezierForPorts(center(from,'output'),center(to,'input')));
   curve.classList.add('construction-wire','rw-owned-presentation-wire');
   if(selectedOwnedWire===link.uid)curve.classList.add('is-selected');
   curve.dataset.ownedPresentationUid=link.uid;
   curve.title='Owned parameter reference · click to select, Delete or Ctrl+click to collapse';
   curve.addEventListener('click',e=>{
    e.preventDefault();e.stopPropagation();
    if((e.ctrlKey||e.metaKey)&&object){selectedOwnedWire=null;void dispatch('graph.remove_parameter',object.id,{parameterUid:link.uid});return;}
    selectedOwnedWire=link.uid;selectedNodes.clear();for(const line of svg.querySelectorAll('.rw-owned-presentation-wire'))line.classList.toggle('is-selected',line.dataset.ownedPresentationUid===link.uid);
   });svg.appendChild(curve);
  }
 }
 function updateScale(){if(!stage||!content)return;
  const w=Number(content.dataset.graphWidth)||920,h=Number(content.dataset.graphHeight)||320;
  stage.style.width=Math.max(body.clientWidth,w*zoom)+'px';stage.style.height=Math.max(body.clientHeight,h*zoom)+'px';
  content.style.transform=`scale(${zoom})`;requestWires();updateMinimap();
 }
 const nav=attachConstructionNavigation(root,body,{onZoom:z=>{zoom=z;updateScale()},onResize:()=>{updateScale()},onContext:e=>{
  if(e.target.closest('.construction-node'))return;
  const host=root.getBoundingClientRect(),rect=body.getBoundingClientRect();
  if(!object?.construction)return;
  addMenu.show({x:e.clientX-host.left,y:e.clientY-host.top,catalog,position:[Math.round((e.clientX-rect.left+body.scrollLeft)/zoom),Math.round((e.clientY-rect.top+body.scrollTop)/zoom)]});
 }});
 // The shared Dock Host owns height; Construction only recalculates its canvas
 // when the visible flex region changes. It never persists window layout itself.
 const canvasResize=typeof ResizeObserver!=='undefined'?new ResizeObserver(()=>{
  if(!root.classList.contains('hidden')&&stage)updateScale();
 }):null;
 canvasResize?.observe(body);
 function render(nextObject,registry){
  const oldId=object?.id;object=nextObject;catalog=registry||catalog;
  if(object?.id!==oldId){selectedNodes.clear();selectedOwnedWire=null;pending=null;body.scrollLeft=0;body.scrollTop=0;}
  head.textContent=object?.construction?`${object.name} · ${object.id}`:'SELECT GEOMETRY OBJECT';
  renderCategoryBar();


  root.querySelector('.construction-reset').disabled=!object?.construction;transferButton.disabled=!object?.construction;closeTransfer();
  categoryBar.title=operations().length?'Add Node by category':'No available operations';
  body.replaceChildren();stage=content=svg=graph=null;minimap=null;
  if(!object?.construction){body.innerHTML='<div class="construction-empty">Select a construction-enabled Object to edit its operation graph.</div>';return;}
  graph=object.construction;
  if(pasteSelecting){selectedNodes=new Set(graph.nodes.filter(n=>!pasteSelecting.has(n.id)&&n.id!==graph.outputNode).map(n=>n.id));pasteSelecting=null;}
  if(object.constructionError){const warn=document.createElement('div');warn.className='construction-warning';warn.textContent='GRAPH EVALUATION · '+object.constructionError;body.appendChild(warn);}
  if(pending){const note=document.createElement('div');note.className='construction-link-note';note.textContent=`CONNECT · ${pending.node}.${pending.port} → input port`;body.appendChild(note);}
  stage=document.createElement('div');stage.className='construction-stage';
  content=document.createElement('div');content.className='construction-content';
  const visible=graph.nodes.filter(n=>!n.hiddenInGraph);
  const maxX=Math.max(920,...visible.map(n=>n.position[0]+300)),maxY=Math.max(350,...visible.map(n=>n.position[1]+305));
  content.dataset.graphWidth=String(maxX);content.dataset.graphHeight=String(maxY);
  content.style.width=maxX+'px';content.style.height=maxY+'px';
  svg=document.createElementNS(SVG_NS,'svg');svg.classList.add('construction-wires');
  svg.setAttribute('width',String(maxX));svg.setAttribute('height',String(maxY));svg.setAttribute('viewBox',`0 0 ${maxX} ${maxY}`);content.appendChild(svg);
  for(const node of graph.nodes.filter(n=>!n.hiddenInGraph)){
    const op=spec(node.operationId),isMissing=!op||!op.available;
    const n=document.createElement('div');n.className='construction-node'+(selectedNodes.has(node.id)?' selected':'')+(isMissing?' missing':'');
    if(op?.parameters?.some(p=>p.kind==='profile'))n.classList.add('construction-node-profile');
    if(node.operationId==='rw.operation.input.parameter'&&expandedParameters.has(node.id))n.classList.add('rw-param-expanded');
    n.dataset.nodeId=node.id;n.style.left=node.position[0]+'px';n.style.top=node.position[1]+'px';
    const ownedRef=node.operationId==='rw.operation.input.parameter'?(graph.interfaceParameters||[]).find(p=>p.uid===node.parameters?.parameterUid&&p.owner):null;
    const hdr=document.createElement('div');hdr.className='construction-node-head';
    const isSource=op?.category==='Source';
    hdr.innerHTML=`<span>${escapeHtml(op?.label||node.operationId)}</span>${node.id!==graph.outputNode?(ownedRef?`<button data-hide-owned-param="${escapeHtml(ownedRef.uid)}" title="Collapse parameter into its owner" aria-label="Collapse parameter"><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>`:`<button data-remove-node="${escapeHtml(node.id)}" title="Remove node" aria-label="Remove node"><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>`):''}`;
    hdr.addEventListener('pointerdown',e=>beginDrag(e,n,node));n.appendChild(hdr);
    hdr.addEventListener('dblclick',e=>{e.stopPropagation();onEnterProfile?.({objectId:object.id,node,graph,object})});
    const ports=document.createElement('div');ports.className='construction-node-ports';
    const ins=document.createElement('div'),outs=document.createElement('div');ins.className='construction-input-ports';outs.className='construction-output-ports';
    let inputPorts=[...(op?.inputs||[]),...(op?.optionalInputs||[])];const dynamic=dynamicPortsFor(graph,node.id);
    for(const port of dynamic)inputPorts.push({id:port.portUid,typeId:'module-defined',label:port.label,dynamic:true});
    if(isMissing)for(const c of graph.connections.filter(c=>c.toNode===node.id))if(!inputPorts.some(p=>p.id===c.toPort))inputPorts.push({id:c.toPort,typeId:'unresolved'});
    for(const port of inputPorts){const b=document.createElement('button');b.className='construction-port input';b.dataset.inputNode=node.id;b.dataset.inputPort=port.id;b.title=`Input · ${port.typeId}`;
      b.dataset.n1Label=port.label||port.id;b.textContent=port.label||port.id;ins.appendChild(b);
      if(port.dynamic&&dynamic.length>1){const remove=document.createElement('button');remove.className='construction-disconnect';remove.title='Remove input';remove.textContent='×';remove.dataset.removePort=port.id;remove.dataset.removePortNode=node.id;ins.appendChild(remove)}
    }
    for(const group of op?.dynamicInputs||[]){const button=document.createElement('button');button.className='construction-add-port';button.textContent='+ '+(group.label||group.groupKey);button.dataset.portNode=node.id;button.dataset.portGroup=group.groupKey;
      button.disabled=dynamic.filter(p=>p.groupKey===group.groupKey).length>=group.maxCount;ins.appendChild(button);
    }
    const outputPorts=[...(op?.outputs||[])];
    if(isMissing)for(const c of graph.connections.filter(c=>c.fromNode===node.id))if(!outputPorts.some(p=>p.id===c.fromPort))outputPorts.push({id:c.fromPort,typeId:'unresolved'});
    for(const port of outputPorts){const b=document.createElement('button');b.className='construction-port output';b.dataset.outputNode=node.id;b.dataset.outputPort=port.id;b.title=`Output · ${port.typeId}`;b.textContent=port.id;outs.appendChild(b);b.addEventListener('pointerdown',e=>beginWireDrag(e,b));b.addEventListener('click',e=>e.stopPropagation());}
    ports.append(ins,outs);n.appendChild(ports);
    for(const p of op?.parameters||[]){
      if(p.kind==='parameter_ref'){
        const current=(graph.interfaceParameters||[]).find(x=>x.uid===node.parameters?.[p.id]);
        const wrap=document.createElement('div');wrap.className='rw-param-node-card';
        if(!current){wrap.innerHTML='<small class="construction-missing-label">UNRESOLVED PARAMETER UID</small>';n.append(wrap);continue;}
        const value=effectiveParameterValue(object,current);
        const summary=document.createElement('div');summary.className='rw-param-node-summary';
        const driven=isParameterDriven(graph,current);
        const numeric=['length','angle','scalar','integer'].includes(current.valueType);
        if(numeric){
         summary.dataset.scrubLabel='true';
         summary.innerHTML=`<span title="${escapeHtml(current.label)} · drag to adjust">${escapeHtml(current.label)}</span><input type="number" data-parameter-config="currentValue" data-parameter-uid="${escapeHtml(current.uid)}" step="${current.valueType==='integer'?'1':'0.05'}" ${current.min==null?'':`min="${current.min}"`} ${current.max==null?'':`max="${current.max}"`} value="${Number(value)}" ${current.editable===false||driven?'disabled':''} title="${driven?'External override · local value preserved':'Parameter value'}"><small>${escapeHtml(current.unit||'')}</small>`;
        }else summary.innerHTML=`<span title="${escapeHtml(current.label)}">${escapeHtml(current.label)}</span><strong>${escapeHtml(compactNumber(value))} ${escapeHtml(current.unit||'')}</strong>`;
        wrap.append(summary);
        const settings=document.createElement('button');settings.type='button';settings.className='rw-param-expand';settings.dataset.parameterExpand=node.id;
        settings.textContent=expandedParameters.has(node.id)?'▾ SETTINGS':'▸ SETTINGS';settings.setAttribute('aria-expanded',String(expandedParameters.has(node.id)));wrap.append(settings);
        if(expandedParameters.has(node.id)){
         const form=document.createElement('div');form.className='rw-param-node-settings';
         const add=(label,control)=>{const row=document.createElement('label');const title=document.createElement('span');title.textContent=label;row.append(title,control);form.append(row)};
         const fld=(key,value,type='text')=>{const i=document.createElement('input');i.type=type;if(type==='number')i.step='any';i.value=type==='number'?editNumber(value):(value??'');i.dataset.parameterConfig=key;i.dataset.parameterUid=current.uid;return i};
         add('Name',fld('label',current.label));
         const type=document.createElement('select');type.dataset.parameterConfig='valueType';type.disabled=Boolean(current.owner);type.dataset.parameterUid=current.uid;
         for(const t of ['scalar','length','angle','integer','boolean','vector3','color']){const o=document.createElement('option');o.value=t;o.textContent=t;o.selected=t===current.valueType;type.append(o)}add('Type',type);
         if(['length','angle','scalar','integer'].includes(current.valueType)){
          const active=fld('currentValue',value,'number');active.disabled=current.editable===false||driven;add('Value',active);
          if(!current.owner)add('Default',fld('defaultValue',current.defaultValue,'number'));
          add('Min',fld('min',current.min,'number'));add('Max',fld('max',current.max,'number'));
         }
         const visibility=document.createElement('div');visibility.className='rw-param-visibility';visibility.setAttribute('role','group');visibility.setAttribute('aria-label','Parameter visibility');
         for(const [v,label,paths] of [['public','Public','M4 5h16v14H4zM8 10h8M8 14h5'],['advanced','Advanced','M4 5h16v14H4zM8 10h8M8 14h5M17 14h1'],['internal','Internal','M3 12s4-6 9-6 9 6 9 6-4 6-9 6-9-6-9-6zM9 12a3 3 0 1 0 6 0 3 3 0 0 0-6 0z']]){
           const button=document.createElement('button');button.type='button';button.className='rw-param-visibility-button'+(v===(current.visibility||'public')?' is-active':'');button.dataset.parameterVisibility=v;button.dataset.parameterUid=current.uid;button.title='Visibility: '+label+(v===(current.visibility||'public')?' (active)':'');button.setAttribute('aria-label',label);button.setAttribute('aria-pressed',String(v===(current.visibility||'public')));button.innerHTML=`<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${paths}"/></svg><span>${label}</span>`;visibility.append(button);
         }add('Visibility',visibility);
         const editable=document.createElement('button');editable.type='button';editable.className='rw-param-editable';editable.dataset.parameterEditable='true';editable.dataset.parameterUid=current.uid;editable.setAttribute('role','checkbox');editable.setAttribute('aria-checked',String(current.editable!==false));editable.setAttribute('aria-label','Editable');editable.innerHTML='<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3 8l3 3 7-7"/></svg><span>Editable</span>';add('Access',editable);
         const remove=document.createElement('button');remove.className='rw-param-delete';remove.dataset.parameterDelete=current.uid;remove.textContent=current.owner?'HIDE IN GRAPH':'REMOVE PARAMETER';form.append(remove);
         wrap.append(form);
        }
        n.append(wrap);continue;
      }
      if(p.kind==='path2d'){const btn=document.createElement('button');btn.type='button';btn.className='construction-param rw-profile-edit-action';btn.dataset.profileOpen=node.id;btn.textContent='Edit Path 2D';btn.title='Open path in the shared 2D workspace';n.append(btn);continue;}
      if(p.kind==='profile2d'){const btn=document.createElement('button');btn.type='button';btn.className='construction-param rw-profile-edit-action';btn.dataset.profileOpen=node.id;btn.textContent='EDIT PROFILE 2D';btn.title='Open universal Profile2D authoring editor';n.append(btn);continue;}
      if(p.kind==='number'){
       const field=document.createElement('label');field.className='construction-param';field.textContent=p.label;
       const input=document.createElement('input');input.type='number';input.step=['segments','sides','subdivisions'].includes(p.id)?'1':'0.05';if(p.min!=null)input.min=String(p.min);if(p.max!=null)input.max=String(p.max);
       const wire=graph.connections.some(c=>c.toNode===node.id&&c.toPort===p.id);
       const owned=(graph.interfaceParameters||[]).find(pub=>pub.owner?.nodeId===node.id&&pub.owner?.parameterId===p.id);
       const exposed=(graph.interfaceParameters||[]).find(pub=>pub.bindings?.some(b=>b.nodeId===node.id&&b.parameterId===p.id));
       input.value=String(owned?authoredParameterValue(object,owned):exposed?authoredParameterValue(object,exposed):(node.parameters?.[p.id]??p.defaultValue));input.dataset.parameterNode=node.id;input.dataset.parameterId=p.id;
       if(exposed||wire){input.disabled=true;input.title='Driven by external typed connection · local value preserved';field.classList.add('rw-exposed-field');
        if(owned&&wire){input.value=String(effectiveParameterValue(object,owned));}
       }
       field.appendChild(input);
       if(owned){const anchor=document.createElement('span');anchor.className='rw-owned-anchor';anchor.dataset.ownedAnchor='true';anchor.dataset.ownerNode=node.id;anchor.dataset.ownerParameter=p.id;anchor.title='Internal parameter · Expose shows its reference without overriding input';field.appendChild(anchor);}
       if(!exposed&&!wire){const compatible=(graph.interfaceParameters||[]).filter(pub=>{
        return pub.valueType===parameterType(p);
       });
       if(compatible.length){const link=document.createElement('button');link.type='button';link.className='rw-expose-button';link.innerHTML=toolbarIcon('bind');link.title='Bind this input to an existing public Graph Parameter';link.setAttribute('aria-label',link.title);link.dataset.linkNode=node.id;link.dataset.linkParam=p.id;field.appendChild(link)}
       }
       if(owned||!exposed&&!wire){const expose=document.createElement('button');expose.type='button';expose.className='rw-expose-button';expose.innerHTML=toolbarIcon('expose');const visibleRef=owned?parameterNode(graph,owned.uid):null;expose.title=owned?(visibleRef&&!visibleRef.hiddenInGraph?'Hide parameter node in Graph':'Expose existing internal parameter'): 'Expose as public Graph Parameter';expose.dataset.exposeNode=node.id;expose.dataset.exposeParam=p.id;field.appendChild(expose)}
       if(wire||exposed){const linked=document.createElement('small');linked.className='rw-exposed-label';linked.innerHTML=wire?toolbarIcon('lock'):toolbarIcon('parameter');linked.title=wire?'External override · local value preserved':'Public parameter';linked.setAttribute('aria-label',linked.title);field.appendChild(linked)}
       n.appendChild(field);
      }else if(p.kind==='size_mode'){
       const row=document.createElement('div');row.className='rw-n1-size-mode';row.setAttribute('role','group');row.setAttribute('aria-label','Polygon size mode');
       const modes=[['circumradius','size-circumradius','Circumradius'],['inradius','size-inradius','Inradius'],['acrossFlats','size-flats','Across flats'],['edge','size-edge','Edge']];
       for(const [mode,icon,label] of modes){const b=document.createElement('button');b.type='button';b.dataset.sizeMode=mode;b.dataset.sizeModeNode=node.id;b.className='rw-n1-size-mode-button'+(node.parameters?.sizeMode===mode?' is-active':'');
        b.title=label;b.setAttribute('aria-label',label);b.setAttribute('aria-pressed',String(node.parameters?.sizeMode===mode));b.innerHTML=toolbarIcon(icon);row.append(b);}
       n.append(row);
      }else if(p.kind==='profile'){
       const wrap=document.createElement('div');wrap.className='construction-profile-editor';wrap.dataset.profileNode=node.id;wrap.dataset.profileParameter=p.id;
       const points=node.parameters?.[p.id]||p.defaultValue;
       wrap.innerHTML='<div class="construction-profile-caption"><span>PROFILE · R / Z · mm</span><button data-profile-add="true" title="Add point">+</button></div>';
       for(const pair of points){const line=document.createElement('div');line.className='construction-profile-row';
        for(const value of pair){const inp=document.createElement('input');inp.type='number';inp.step='0.5';inp.value=String(value);line.appendChild(inp)}
        const minus=document.createElement('button');minus.dataset.profileRemove='true';minus.textContent='−';minus.title='Remove point';line.appendChild(minus);wrap.appendChild(line);
       }n.appendChild(wrap);
      }
    }
    if(isMissing){const warning=document.createElement('small');warning.className='construction-missing-label';warning.textContent='OPERATION PROVIDER UNAVAILABLE';n.appendChild(warning);}
    n.addEventListener('click',e=>{if(e.target.closest('button,input,.construction-node-head'))return;chooseNode(node.id,e.ctrlKey||e.shiftKey)});
    composeCompactNode(n,op);
    content.appendChild(n);
  }
  stage.appendChild(content);body.appendChild(stage);updateScale();requestWires();installMinimap();
 }
 function chooseNode(id,add=false){selectedOwnedWire=null;if(!add)selectedNodes.clear();if(add&&selectedNodes.has(id))selectedNodes.delete(id);else selectedNodes.add(id);for(const el of body.querySelectorAll('.construction-node'))el.classList.toggle('selected',selectedNodes.has(el.dataset.nodeId));}
 function beginDrag(e,el,node){if(e.button!==0||e.target.closest('button'))return;e.preventDefault();
  if(!selectedNodes.has(node.id))chooseNode(node.id,e.ctrlKey||e.shiftKey);
  const copyDrag=e.shiftKey;const copied=copyDrag?copyGraphSelection(graph,selectedNodes):null;
  const handle=e.currentTarget,origin=[e.clientX,e.clientY],starts=new Map(graph.nodes.filter(n=>selectedNodes.has(n.id)).map(n=>[n.id,[...n.position]]));handle.setPointerCapture(e.pointerId);
  const ghosts=copyDrag?[...content.querySelectorAll('.construction-node')].filter(n=>selectedNodes.has(n.dataset.nodeId)).map(n=>{const c=n.cloneNode(true);c.classList.add('rw-node-ghost');c.removeAttribute('data-node-id');c.style.pointerEvents='none';content.append(c);return [c,graph.nodes.find(x=>x.id===n.dataset.nodeId).position] }):[];
  const move=event=>{const [dx,dy]=graphToClientDelta(event.clientX-origin[0],event.clientY-origin[1],zoom);
   if(copyDrag){for(const [g,pos] of ghosts){g.style.left=Math.max(0,pos[0]+dx)+'px';g.style.top=Math.max(0,pos[1]+dy)+'px'}return;}
   for(const [id,pos] of starts){const element=Array.from(content.querySelectorAll('.construction-node')).find(n=>n.dataset.nodeId===id);if(!element)continue;element.style.left=Math.max(0,pos[0]+dx)+'px';element.style.top=Math.max(0,pos[1]+dy)+'px';}requestWires();updateMinimap();};
  const finish=event=>{handle.removeEventListener('pointermove',move);handle.removeEventListener('pointercancel',finish);handle.removeEventListener('pointerup',finish);
   if(event.type==='pointercancel'){render(object,catalog);return;}
   if(copyDrag){const [dx,dy]=graphToClientDelta(event.clientX-origin[0],event.clientY-origin[1],zoom);for(const [g] of ghosts)g.remove();if(copied?.nodes.length&&(Math.abs(dx)>1||Math.abs(dy)>1)){pasteSelecting=new Set(graph.nodes.map(n=>n.id));void dispatch('construction.paste_nodes',object.id,{clipboard:copied,position:[Math.max(0,Math.round(Math.min(...copied.nodes.map(n=>n.position[0]))+dx)),Math.max(0,Math.round(Math.min(...copied.nodes.map(n=>n.position[1]))+dy))]});}return;}
   const [dx,dy]=graphToClientDelta(event.clientX-origin[0],event.clientY-origin[1],zoom);
   const items=[...starts].map(([nodeId,pos])=>({nodeId,position:[Math.round(Math.max(0,pos[0]+dx)),Math.round(Math.max(0,pos[1]+dy))]})).filter(item=>JSON.stringify(item.position)!==JSON.stringify(starts.get(item.nodeId)));
   if(items.length&&object)void dispatch('construction.move_nodes',object.id,{items});
  };
  handle.addEventListener('pointermove',move);handle.addEventListener('pointerup',finish);handle.addEventListener('pointercancel',finish);
 }
 function beginWireDrag(e,from){if(e.button!==0)return;e.stopPropagation();e.preventDefault();
  from.setPointerCapture(e.pointerId);const start=center(from,'output');let dragged=false;
  const preview=document.createElementNS(SVG_NS,'path');preview.classList.add('construction-wire','construction-wire-preview');svg.appendChild(preview);
  const move=ev=>{dragged=true;const rect=content.getBoundingClientRect();const end={x:(ev.clientX-rect.left)/zoom,y:(ev.clientY-rect.top)/zoom};preview.setAttribute('d',bezierForPorts(start,end));};
  const finish=ev=>{from.removeEventListener('pointermove',move);from.removeEventListener('pointerup',finish);from.removeEventListener('pointercancel',finish);preview.remove();
   if(ev.type==='pointercancel')return;
   if(!dragged){pending={node:from.dataset.outputNode,port:from.dataset.outputPort};message('CONNECT · choose input port');return;}
   const hit=document.elementFromPoint(ev.clientX,ev.clientY)?.closest('[data-input-node]');if(hit&&object)void dispatch('construction.connect',object.id,{fromNode:from.dataset.outputNode,fromPort:from.dataset.outputPort,toNode:hit.dataset.inputNode,toPort:hit.dataset.inputPort});
   else message('CONNECT · release over input port');
  };from.addEventListener('pointermove',move);from.addEventListener('pointerup',finish);from.addEventListener('pointercancel',finish);
 }
 function frameAll(){if(!graph||!stage||!content)return;
  const els=[...content.querySelectorAll('.construction-node')];if(!els.length)return;
  const x0=Math.min(...els.map(e=>parseFloat(e.style.left))),y0=Math.min(...els.map(e=>parseFloat(e.style.top)));
  const x1=Math.max(...els.map(e=>parseFloat(e.style.left)+e.offsetWidth)),y1=Math.max(...els.map(e=>parseFloat(e.style.top)+e.offsetHeight));
  const next=Math.max(.35,Math.min(2.5,(body.clientWidth-72)/Math.max(1,x1-x0),(body.clientHeight-50)/Math.max(1,y1-y0)));
  nav.setZoom(next);body.scrollLeft=Math.max(0,(x0+x1)*.5*next-body.clientWidth*.5);body.scrollTop=Math.max(0,(y0+y1)*.5*next-body.clientHeight*.5);updateMinimap();
 }
 function installMinimap(){minimap=document.createElement('div');minimap.className='rw-construction-minimap';minimap.title='Graph map · click to navigate';body.appendChild(minimap);updateMinimap();
  minimap.addEventListener('click',e=>{const rect=minimap.getBoundingClientRect();const w=Number(content.dataset.graphWidth)||1,h=Number(content.dataset.graphHeight)||1;
   body.scrollLeft=Math.max(0,(e.clientX-rect.left)/rect.width*w*zoom-body.clientWidth*.5);body.scrollTop=Math.max(0,(e.clientY-rect.top)/rect.height*h*zoom-body.clientHeight*.5);updateMinimap()});
 }
 function updateMinimap(){if(!minimap||!content||!graph)return;minimap.replaceChildren();const w=Number(content.dataset.graphWidth)||1,h=Number(content.dataset.graphHeight)||1;
  for(const node of graph.nodes){const el=Array.from(content.querySelectorAll('.construction-node')).find(e=>e.dataset.nodeId===node.id);if(!el)continue;
   const tile=document.createElement('span');tile.className='rw-map-node';tile.style.left=(parseFloat(el.style.left)/w*100)+'%';tile.style.top=(parseFloat(el.style.top)/h*100)+'%';tile.style.width=Math.max(3,el.offsetWidth/w*100)+'%';tile.style.height=Math.max(3,el.offsetHeight/h*100)+'%';minimap.appendChild(tile);}
  const view=document.createElement('span');view.className='rw-map-viewport';view.style.left=(body.scrollLeft/zoom/w*100)+'%';view.style.top=(body.scrollTop/zoom/h*100)+'%';view.style.width=Math.min(100,body.clientWidth/zoom/w*100)+'%';view.style.height=Math.min(100,body.clientHeight/zoom/h*100)+'%';minimap.appendChild(view);
 }
 body.addEventListener('scroll',updateMinimap,{passive:true});
 const commitProfile=wrap=>{
  const points=[...wrap.querySelectorAll('.construction-profile-row')].map(line=>[...line.querySelectorAll('input')].map(x=>Number(x.value)));
  if(points.length<3||points.length>256||points.some(p=>p.length!==2||p.some(v=>!Number.isFinite(v)))){message('PROFILE · invalid coordinates');return}
  if(object)void dispatch('construction.set_parameter',object.id,{nodeId:wrap.dataset.profileNode,parameter:wrap.dataset.profileParameter,value:points});
 };
 root.addEventListener('click',e=>{
  const editProfile=e.target.closest('[data-profile-open]');if(editProfile&&object){const node=graph.nodes.find(n=>n.id===editProfile.dataset.profileOpen);if(node)onEnterProfile?.({objectId:object.id,node,graph,object});return;}
  const expand=e.target.closest('[data-parameter-expand]');if(expand){const id=expand.dataset.parameterExpand;expandedParameters.has(id)?expandedParameters.delete(id):expandedParameters.add(id);render(object,catalog);return;}
  const visibility=e.target.closest('[data-parameter-visibility]');if(visibility&&object){void dispatch('graph.configure_parameter',object.id,{parameterUid:visibility.dataset.parameterUid,visibility:visibility.dataset.parameterVisibility});return;}
  const editableButton=e.target.closest('[data-parameter-editable]');if(editableButton&&object){void dispatch('graph.configure_parameter',object.id,{parameterUid:editableButton.dataset.parameterUid,editable:editableButton.getAttribute('aria-checked')!=='true'});return;}
  const hideOwned=e.target.closest('[data-hide-owned-param]');if(hideOwned&&object){void dispatch('graph.remove_parameter',object.id,{parameterUid:hideOwned.dataset.hideOwnedParam});return;}
  const removeParam=e.target.closest('[data-parameter-delete]');if(removeParam&&object){void dispatch('graph.remove_parameter',object.id,{parameterUid:removeParam.dataset.parameterDelete});return;}
  const choose=e.target.closest('[data-choose-parameter]');if(choose&&object){
    root.querySelector('.rw-param-pick')?.remove();const menu=document.createElement('div');menu.className='rw-param-pick';
    for(const param of graph.interfaceParameters||[]){
      if(!['length','angle','scalar','integer'].includes(param.valueType))continue;
      const item=document.createElement('button');item.type='button';item.textContent=param.label+' · '+param.valueType;
      item.addEventListener('click',()=>{menu.remove();void dispatch('construction.set_parameter',object.id,{nodeId:choose.dataset.chooseParameter,parameter:choose.dataset.chooseField,value:param.uid})});menu.append(item);
    }
    if(!menu.children.length){const empty=document.createElement('div');empty.textContent='Create a Graph Parameter in Inspector first';menu.append(empty)}
    choose.parentElement.append(menu);return;
  }
  const link=e.target.closest('[data-link-node]');if(link&&object){
   const existing=root.querySelector('.rw-param-pick');if(existing){existing.remove();return;}
   const menu=document.createElement('div');menu.className='rw-param-pick';menu.setAttribute('role','menu');
   const descriptor=spec(graph.nodes.find(n=>n.id===link.dataset.linkNode)?.operationId);
   const field=descriptor?.parameters.find(x=>x.id===link.dataset.linkParam);
   const type=parameterType(field);
   for(const param of graph.interfaceParameters||[]){if(param.valueType!==type)continue;
    const item=document.createElement('button');item.textContent=param.label+' · '+param.valueType;item.addEventListener('click',()=>{
      menu.remove();void dispatch('graph.bind_parameter',object.id,{parameterUid:param.uid,nodeId:link.dataset.linkNode,parameterId:link.dataset.linkParam});
    });menu.append(item);
   }
   if(menu.children.length){link.parentElement.append(menu)}return;
  }
  const exposed=e.target.closest('[data-expose-node]');if(exposed&&object){void dispatch('graph.expose_parameter',object.id,{nodeId:exposed.dataset.exposeNode,parameterId:exposed.dataset.exposeParam});return;}
  const addPort=e.target.closest('[data-port-group]');if(addPort&&object){void dispatch('construction.add_port',object.id,{nodeId:addPort.dataset.portNode,groupKey:addPort.dataset.portGroup});return;}
  const removePort=e.target.closest('[data-remove-port]');if(removePort&&object){void dispatch('construction.remove_port',object.id,{nodeId:removePort.dataset.removePortNode,portUid:removePort.dataset.removePort});return;}
  const disconnect=e.target.closest('[data-disconnect-input]');if(disconnect&&object){void dispatch('construction.disconnect',object.id,{toNode:disconnect.dataset.disconnectNode,toPort:disconnect.dataset.disconnectInput});return;}

  if(e.target.closest('.construction-reset')){if(object)void dispatch('construction.reset',object.id,{});return;}
  if(e.target.closest('.construction-close')){if(onClose)onClose();else root.classList.add('hidden');return;}
  const wrap=e.target.closest('[data-profile-node]');if(wrap){
   if(e.target.closest('[data-profile-add]')){const last=wrap.querySelector('.construction-profile-row:last-child');const values=last?[...last.querySelectorAll('input')].map(i=>Number(i.value)):[12,0];
    const row=document.createElement('div');row.className='construction-profile-row';for(const x of values){const input=document.createElement('input');input.type='number';input.step='0.5';input.value=String(x);row.appendChild(input)}
    const minus=document.createElement('button');minus.dataset.profileRemove='true';minus.textContent='−';row.appendChild(minus);wrap.appendChild(row);commitProfile(wrap);return;}
   if(e.target.closest('[data-profile-remove]')){e.target.closest('.construction-profile-row').remove();commitProfile(wrap);return;}
  }
  const sizeMode=e.target.closest('[data-size-mode]');if(sizeMode&&object){
   void dispatch('construction.set_parameter',object.id,{nodeId:sizeMode.dataset.sizeModeNode,parameter:'sizeMode',value:sizeMode.dataset.sizeMode});return;
  }
  const remove=e.target.closest('[data-remove-node]');if(remove&&object){void dispatch('construction.remove_node',object.id,{nodeId:remove.dataset.removeNode});return;}
  const output=e.target.closest('[data-output-node]');if(output){pending={node:output.dataset.outputNode,port:output.dataset.outputPort};render(object,catalog);return;}
  const input=e.target.closest('[data-input-node]');if(input&&object){if(pending){const wire={fromNode:pending.node,fromPort:pending.port,toNode:input.dataset.inputNode,toPort:input.dataset.inputPort};pending=null;void dispatch('construction.connect',object.id,wire);}else message('Select output port, then input port.');return;}
 });
 root.addEventListener('change',e=>{
  const config=e.target.closest('[data-parameter-config]');if(config&&object){const key=config.dataset.parameterConfig;
   let value=config.type==='checkbox'?config.checked:config.value;
   if(['min','max','defaultValue','currentValue'].includes(key)){
    if(value==='')value=['min','max'].includes(key)?null:NaN;
    else value=Number(value);
    if(value!==null&&!Number.isFinite(value)){message('PARAMETER · finite numeric value required');return;}
   }
   if(key==='currentValue'){void dispatch('graph.set_parameter',object.id,{parameterUid:config.dataset.parameterUid,value});return;}
   void dispatch('graph.configure_parameter',object.id,{parameterUid:config.dataset.parameterUid,[key]:value});return;
  }

  const wrap=e.target.closest('[data-profile-node]');if(wrap){commitProfile(wrap);return;}
  const input=e.target.closest('[data-parameter-node]');if(!input||!object)return;const value=Number(input.value);
  if(!Number.isFinite(value)){message('INVALID PARAMETER');return}void dispatch('construction.set_parameter',object.id,{nodeId:input.dataset.parameterNode,parameter:input.dataset.parameterId,value});
 });
 const deleteSelected=()=>{if(!object)return false;if(selectedOwnedWire){const uid=selectedOwnedWire;selectedOwnedWire=null;void dispatch('graph.remove_parameter',object.id,{parameterUid:uid});return true;}if(!selectedNodes.size)return false;const ids=[...selectedNodes].filter(id=>id!==graph?.outputNode);if(!ids.length)return false;selectedNodes.clear();void dispatch('construction.remove_nodes',object.id,{nodeIds:ids});return true;};
 const copySelected=()=>{if(!graph)return false;const copy=copyGraphSelection(graph,selectedNodes);if(!copy.nodes.length)return false;clipboard=copy;clipboardOwner=object.id;message('COPIED · '+copy.nodes.length+' nodes');return true;};
 const pasteClipboard=()=>{if(!object||!clipboard?.nodes.length)return false;if(clipboardOwner!==object.id){message('PASTE · cross-object Parameter UID remapping is not available');return false;}const x=Math.min(...clipboard.nodes.map(n=>n.position[0]))+40,y=Math.min(...clipboard.nodes.map(n=>n.position[1]))+40;pasteSelecting=new Set(graph.nodes.map(n=>n.id));void dispatch('construction.paste_nodes',object.id,{clipboard,position:[x,y]});return true;};
 return {render,deleteSelected,copySelected,pasteClipboard,show(){if(onOpen)onOpen();else root.classList.remove('hidden');render(object,catalog);},hide(){if(onHide)onHide();else root.classList.add('hidden')},frameAll,isOpen(){return !root.classList.contains('hidden')},setProfileHandler(fn){onEnterProfile=fn},setCatalog(next){catalog=next;render(object,catalog)}};
}

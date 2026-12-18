import {PHYSICAL_REFERENCE_FIELDS,physicalPreviewRange} from '../services/physical_field_preview.js';
/** Operator properties inside the existing Inspector. Only Host commits changes. */
import {el,labelled,note,segments,btn} from './property_controls.js';
import {CHANNELS,materialAuthoring,materialControlMetadata,materialPcsSlot,materialPcsQuantity,materialPcsType,materialPcsUnit,materialControlMeta,materialControlAuthoring,materialControlLocal,materialComponentOffers,uniformBundleDescriptors,uniformBundleDefault,uniformBundleValueValid,uniformBundleControlMetadata,bundleRouteCompatible,bundleRouteAuxiliaryBase} from '../../material_composition.js';
import {compactProperty} from '../../graph_ui/compact_property.js';
import {pcsExpression,pcsExpressionEditText} from '../../graph_ui/pcs_expression.js';
import {scalarDisplay} from '../../artist_semantics.js';
import {hexToLinear} from '../../preview_materials.js';
const toHex=c=>'#'+c.map(v=>Math.round(255*(v<=.0031308?v*12.92:1.055*v**(1/2.4)-.055)).toString(16).padStart(2,'0')).join('');
export function mountCompositionInspector(root,node,{disabled,commit,commitLocal,pcsDocument=null,commitPcs,resolvedValues=null,semanticOffers=[],isConnected=()=>false}){
 const op=node.operation,k=op.operator,descriptor=materialAuthoring(k),params=descriptor.parameters,change=patch=>void commit({...op,...patch});
 const choice=(label,value,options,onChange)=>{const current=options.find(([v])=>v===value)?.[1]??value;root.append(labelled(label,segments(options.map(([,t])=>t),current,t=>onChange(options.find(([,x])=>x===t)[0]),disabled)));};
 const number=(meta,value,fn,label=meta.label)=>{const display=scalarDisplay({...meta,label}),n=el('input');n.type='number';n.min=display.min;n.max=display.max;n.step=display.step;n.value=display.toDisplay(value);n.disabled=disabled;n.addEventListener('change',()=>{const v=display.fromDisplay(n.valueAsNumber);if(Number.isFinite(v)&&v>=meta.min&&v<=meta.max)fn(v);else n.value=display.toDisplay(value);});root.append(labelled(display.label,n));};
 const color=(value,fn,label)=>{const n=el('input');n.type='color';n.value=toHex(value);n.disabled=disabled;n.addEventListener('change',()=>fn(hexToLinear(n.value)));root.append(labelled(label,n));};
 const literal=(meta,value,fn,label=meta.label)=>{if(meta.type==='V.color3')color(value,fn,label);else if(meta.type==='V.normalTS'){const inputs=value.map((v,i)=>{const n=el('input');n.type='number';n.min=meta.min;n.max=meta.max;n.step=meta.step;n.value=v;n.disabled=disabled;root.append(labelled(label+' · '+['X','Y','Z'][i],n));return n;});for(const n of inputs)n.addEventListener('change',()=>{const v=inputs.map(x=>x.valueAsNumber),length=Math.hypot(...v);if(v.every(x=>Number.isFinite(x)&&x>=meta.min&&x<=meta.max)&&length>1e-6)fn(v.map(x=>x/length));else inputs.forEach((x,i)=>{x.value=value[i];});});}else number(meta,value,fn,label);};
 const semanticLabel=t=>({'V.scalar':'Value','V.color3':'Color','V.mask':'Mask','V.normalTS':'Normal','F.float':'Value','F.color3':'Color','F.mask':'Mask','F.normalTS':'Normal'})[t]??t;
 if(k==='source.geometryAttribute@1'){
  const s=op.selector,uid=el('input','rw-tg-text');uid.type='text';uid.value=s.uid;uid.disabled=disabled;
  uid.addEventListener('change',()=>{if(uid.value.length&&new TextEncoder().encode(uid.value).length<=256&&!/[\u0000-\u001f\u007f-\u009f\ud800-\udfff]/u.test(uid.value))change({selector:{...s,uid:uid.value}});else uid.value=s.uid;});root.append(labelled('Attribute UID',uid));
  choice('Domain',s.domain,['Point','Corner'].map(v=>[v,v]),domain=>change({selector:{...s,domain}}));
  const projection=el('select','rw-tg-text');projection.disabled=disabled;for(const p of ['Rgb','Red','Green','Blue','Alpha','Mask']){const o=el('option','',p);o.value=p;projection.append(o);}projection.value=s.projection;projection.addEventListener('change',()=>change({selector:{...s,projection:projection.value}}));root.append(labelled('Projection',projection));
  root.append(note('Requires a matching attribute on the assigned scene geometry. No standalone texture preview.'));
 }
 else if(k==='mapping.sample@1')choice(params.fieldType.label,op.fieldType,params.fieldType.values.map(t=>[t,semanticLabel(t)]),fieldType=>change({fieldType}));
 else if(k==='mapping.metric@1')choice(params.address.label,op.address,params.address.values.map(v=>[v,v]),address=>change({address}));
 else if(k==='value.parameter@1'){const variants=params.default.variants;choice('Type',op.default.type,Object.keys(variants).map(t=>[t,semanticLabel(t)]),type=>change({default:{type,value:structuredClone(variants[type].default)}}));literal(variants[op.default.type],op.default.value,value=>change({default:{type:op.default.type,value}}));}
 else if(k.startsWith('value.')&&!materialControlMetadata(op).value)literal(params.value,op.value,value=>change({value}));
 else if(k==='material.combine@1'){for(const c of params.channels.values){const n=el('input');n.type='checkbox';n.checked=op.channels.includes(c);n.disabled=disabled;n.addEventListener('change',()=>change({channels:CHANNELS.filter(x=>x===c?n.checked:op.channels.includes(x))}));root.append(labelled(params.channels.labels[c],n));}}
 else if(k==='bundle.uniform@1'){
  const add=el('select','rw-tg-text');add.disabled=disabled;const blank=el('option','','Add property…');blank.value='';add.append(blank);for(const [key,d] of Object.entries(uniformBundleDescriptors))if(!Object.hasOwn(op.properties,key)){const o=el('option','',d.group+' · '+key.replaceAll('_',' '));o.value=key;add.append(o);}add.addEventListener('change',()=>{if(add.value)change({properties:{...op.properties,[add.value]:uniformBundleDefault(add.value)}});});root.append(add);
  for(const [key,v] of Object.entries(op.properties)){const d=uniformBundleDescriptors[key],slot=materialPcsSlot(pcsDocument,node.id,key),title=key.replaceAll('_',' ');const row=el('div');const remove=el('button','','Remove '+title);remove.disabled=disabled||!!slot?.control.source;remove.addEventListener('click',()=>{const properties={...op.properties};delete properties[key];change({properties});});row.append(remove);root.append(row);if(slot&&commitPcs)continue;
   const apply=value=>{if(uniformBundleValueValid(key,value))change({properties:{...op.properties,[key]:value}});};
   if(d.kind==='Direction'){root.append(labelled(title+' · world direction',field({type:'U.vec3',min:-1,max:1},v.value,disabled,value=>{const len=Math.hypot(...value);if(len>1e-8)apply({frame:d.frame,value:value.map(x=>x/len)});})));}
   else{const meta=uniformBundleControlMetadata(key)??{type:Array.isArray(v)?'U.vec3':'U.float',min:0,...(Array.isArray(v)?{max:1}:{}),unit:d.unit};root.append(labelled(title+(d.unit==='1'?'':' · '+d.unit),field(meta,v,disabled,apply)));}
  }root.append(note('Only explicit properties are exported. Physical values retain their units. World directions bind as whole vectors in the explicit world frame.'));
 }
 else if(k==='bundle.physicalRange@1'){
  const f=PHYSICAL_REFERENCE_FIELDS.find(f=>f.id===op.semantic),pick=el('select','rw-tg-text');pick.disabled=disabled||['start','end'].some(port=>!!materialPcsSlot(pcsDocument,node.id,port)?.control.source);pick.setAttribute('aria-label','Physical semantic');
  for(const field of PHYSICAL_REFERENCE_FIELDS){const item=el('option','',field.label+' · '+field.unit);item.value=field.id;pick.append(item);}pick.value=f.id;
  pick.addEventListener('change',()=>{const next=PHYSICAL_REFERENCE_FIELDS.find(x=>x.id===pick.value);const endpoint=v=>Array.from({length:3},(_,i)=>i<next.channels?v:0);change({semantic:next.id,start:endpoint(next.start),end:endpoint(next.end)});});root.append(labelled('Semantic',pick));
  for(const key of ['start','end'])if(!(commitPcs&&materialPcsSlot(pcsDocument,node.id,key)))for(let i=0;i<f.channels;i++){const input=el('input');input.type='number';input.step='any';input.disabled=disabled;input.value=String(op[key][i]);input.addEventListener('change',()=>{const value=[...op[key]];value[i]=input.valueAsNumber;try{physicalPreviewRange(f.channels===3?'V.color3':'V.scalar',{...op,[key]:value,mode:'postSample',mip:0});change({[key]:value});}catch{input.value=String(op[key][i]);}});root.append(labelled(key+(f.channels===3?' '+['R','G','B'][i]:'')+' · '+f.unit,input));}
  root.append(note('Explicit normalized-to-physical range. Proved Uniform sources export the physical property; spatial sources are CPU reference only until production admission is implemented.'));
 }
 else if(k==='bundle.route@1'){
  const auxiliaryKeys=[...materialAuthoring('bundle.map@1').parameters.semantic.values,...semanticOffers,...Object.keys(op.routes),...Object.values(op.routes)].filter(bundleRouteAuxiliaryBase);
  const keys=[...new Set([...Object.keys(uniformBundleDescriptors),...auxiliaryKeys])],label=k=>Object.hasOwn(uniformBundleDescriptors,k)?uniformBundleDescriptors[k].group+' · '+k.replaceAll('_',' '):'Auxiliary · '+k;
  const picker=(name,values,current,fn)=>{const s=el('select','rw-tg-text');s.disabled=disabled;s.setAttribute('aria-label',name);for(const v of values){const o=el('option','',v?label(v):'Add destination…');o.value=v;s.append(o);}s.value=current;s.addEventListener('change',()=>{if(s.value)fn(s.value);});return s;};
  for(const [to,from] of Object.entries(op.routes)){
   root.append(labelled(label(to),btn('Remove route',()=>{const routes={...op.routes};delete routes[to];change({routes});},disabled,'trash')));
   root.append(labelled('Source',picker('Source for '+to,keys.filter(k=>bundleRouteCompatible(k,to)),from,source=>change({routes:{...op.routes,[to]:source}}))));
   const base=bundleRouteAuxiliaryBase(to);if(base){const role=el('input','rw-tg-text');role.type='text';role.disabled=disabled;role.value=to===base?'':to.slice(base.length+1);role.setAttribute('aria-label','Destination role for '+to);role.addEventListener('change',()=>{const next=role.value?base+':'+role.value:base;if(next===to)return;if(!bundleRouteCompatible(from,next)||Object.hasOwn(op.routes,next)){role.value=to===base?'':to.slice(base.length+1);return;}const routes={...op.routes};delete routes[to];routes[next]=from;change({routes});});root.append(labelled('Destination role',role));}
  }
  root.append(labelled('Destination',picker('Add route',['',...keys.filter(k=>!Object.hasOwn(op.routes,k))],'',to=>change({routes:{...op.routes,[to]:to}}))));
  root.append(note('Only selected properties and auxiliary roles are exported. Missing sources remain absent. Exact quantity, unit, frame and compatible rate policy are preserved; no implicit conversion.'));
 }
 else if(k==='bundle.map@1'||k==='bundle.filter@1'||k==='bundle.split@1'){
  const select=(label,values,current,fn)=>{const n=el('select','rw-tg-text');n.disabled=disabled;n.setAttribute('aria-label',label);for(const v of values){const o=el('option','',v?v.replaceAll('_',' '):'Add property…');o.value=v;n.append(o);}n.value=current;n.addEventListener('change',()=>{if(n.value)fn(n.value);});root.append(labelled(label,n));};
  if(k==='bundle.map@1'){
   select('Semantic',[...new Set([...params.semantic.values,...semanticOffers.filter(bundleRouteAuxiliaryBase),op.semantic])],op.semantic,semantic=>change({semantic}));
   const base=bundleRouteAuxiliaryBase(op.semantic);if(base){const role=el('input','rw-tg-text');role.type='text';role.disabled=disabled;role.value=op.semantic===base?'':op.semantic.slice(base.length+1);role.setAttribute('aria-label','Semantic role');role.addEventListener('change',()=>{const semantic=role.value?base+':'+role.value:base;if(!bundleRouteAuxiliaryBase(semantic)){role.value=op.semantic===base?'':op.semantic.slice(base.length+1);return;}change({semantic});});root.append(labelled('Role',role));}
  }
  else{if(k==='bundle.filter@1')choice('Filter',op.allow,[[false,'Exclude'],[true,'Keep only']],allow=>change({allow}));for(const key of op.keys)root.append(labelled(key.replaceAll('_',' '),btn('Remove property',()=>change({keys:op.keys.filter(v=>v!==key)}),disabled,'trash')));select('Properties',['',...[...new Set([...params.keys.values,...semanticOffers])].filter(v=>!op.keys.includes(v))],'',key=>change({keys:[...op.keys,key]}));}
 }
 else if(k==='material.overlay@1'){for(const c of CHANNELS){const mode=op.slotModes.find(m=>m.channel===c)?.mode??'off';choice(params.slotModes.labels[c],mode,params.slotModes.values[c].map(v=>[v,({off:'Keep base',replace:'Replace',multiply:'Multiply'})[v]]),v=>{const slotModes=op.slotModes.filter(m=>m.channel!==c);if(v!=='off')slotModes.push({channel:c,mode:v});if(slotModes.length)change({slotModes});});}}
 else if(!materialControlMetadata(op).value)root.append(note('Connect the typed input ports on Canvas.'));
 for(const [port,meta] of Object.entries(materialControlMetadata(op))){
  const slot=materialPcsSlot(pcsDocument,node.id,port),value=materialControlLocal(node,port);
  if(slot&&commitPcs){mountPcsField(root,{nodeId:node.id,port,meta,control:slot.control,parameters:pcsDocument.controls.parameters,pcsDocument,effective:resolvedValues?.[port],disabled,commitPcs});}
  else if(meta.type==='V.normalTS'||isConnected(port))literal(meta,value,v=>commitLocal?.(port,v),meta.label+(isConnected(port)?' · retained':''));
 }
 root.append(note('Type changes that would invalidate existing links are rejected. Disconnect incompatible links first.'));
}

// Compact shared control rows: authored values only. Effective values are
// not inferred by JS. A source badge never pretends to be a preview result.
function field(meta,value,disabled,apply){
 const type=materialPcsType(meta)??meta.type;
 if(type==='U.bool'){const n=el('input');n.type='checkbox';n.checked=value===true;n.disabled=disabled;n.addEventListener('change',()=>apply(n.checked));return n;}
 const make=(v,i)=>{const n=el('input','rw-tg-number');n.type='number';const bound=k=>Array.isArray(meta[k])?meta[k][i]:meta[k];
  const d=scalarDisplay({...meta,min:bound('min'),max:bound('max'),unit:type==='U.color4'&&i===3?'ratio':meta.unit??materialPcsUnit(materialPcsQuantity(meta),type)});
  if(Number.isFinite(d.min))n.min=d.min;if(Number.isFinite(d.max))n.max=d.max;n.step=['U.int','U.ivec2'].includes(type)?1:d.step??.01;n.value=d.toDisplay(v);n.disabled=disabled;n.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();n.value=d.toDisplay(v);n.blur();}});n.setAttribute('aria-label',(meta.label??'Value')+(i===undefined?'':' '+(type.startsWith('U.color')?['R','G','B','A']:['X','Y','Z'])[i]));
  n.addEventListener('change',()=>{const x=d.fromDisplay(n.valueAsNumber);if(!Number.isFinite(x)||Number.isFinite(bound('min'))&&x<bound('min')||Number.isFinite(bound('max'))&&x>bound('max')||['U.int','U.ivec2'].includes(type)&&!Number.isInteger(x)){n.value=d.toDisplay(v);return;}const next=i===undefined?x:value.map((a,j)=>j===i?x:a);if(materialPcsQuantity(meta)==='worldDirection'){const len=Math.hypot(...next);if(len<=1e-8){n.value=d.toDisplay(v);return;}apply(next.map(a=>a/len));}else if(['ior','abbeNumber'].includes(materialPcsQuantity(meta))&&next<=0){n.value=d.toDisplay(v);}else apply(next);});return n;};
 if(Array.isArray(value)){const box=el('div','rw-tg-vector');value.forEach((v,i)=>{const part=el('label','rw-compact-component');part.append(el('span','', (type.startsWith('U.color')?['R','G','B','A %']:['X','Y','Z'])[i]),make(v,i));box.append(part);});return box;}return make(value);
}
function parameterPicker(parameters,disabled,apply,label='Bind Parameter…'){
 const select=el('select','rw-tg-text');select.disabled=disabled||!parameters.length;select.setAttribute('aria-label',label);const blank=el('option','',label);blank.value='';select.append(blank);for(const p of parameters){const opt=el('option','',p.id);opt.value=p.id;select.append(opt);}select.addEventListener('change',()=>{if(select.value)apply(select.value);});return select;
}
export function mountPcsField(root,{nodeId,port,meta,control,parameters,pcsDocument,effective,disabled,commitPcs}){
 const target={nodeId,portId:port},source=control.source,local=control.local.kind==='literal'?control.local.value:meta.default,type=materialPcsType(meta),quantity=materialPcsQuantity(meta);
 const setLocal=value=>commitPcs({kind:'setLocal',...target,local:{kind:'literal',value}}),replaceSource=source=>commitPcs({kind:'replaceSource',...target,source});
 const compatible=parameters.filter(p=>p.type===type&&p.quantity===quantity),selected=source?.kind==='param'?compatible.find(p=>p.id===source.paramId):null;
 const sourceName=source?.kind==='param'?source.paramId:source?.kind==='expr'?'Expression':source?.kind==='components'?'Components':source?.kind==='edge'||source?.kind==='input'?source.nodeId+' · '+source.portId:'Linked';
 const unit=meta.unit??materialPcsUnit(quantity,type)??'';
 root.append(compactProperty({label:meta.label??port,unit:unit==='ratio'?'%':['deg','rad'].includes(unit)?'°':unit,linked:!!source,value:source?(effective!==undefined?field(meta,effective,true,()=>{}):el('span','rw-tg-linked-value',sourceName)):field(meta,local,disabled,setLocal),toggle:btn('Parameter control details',null,disabled,'more'),details:panel=>{
  if(source){panel.append(note('Active source · '+sourceName),compactProperty({label:'Retained local',value:field(meta,local,disabled,setLocal)}),btn('Disconnect · restore local',()=>commitPcs({kind:'disconnect',...target}),disabled),btn('Make local from current',()=>commitPcs({kind:'makeLocalCurrent',...target}),disabled));}
  panel.append(btn('Restore default',()=>commitPcs({kind:'setLocal',...target,local:{kind:'default'}}),disabled));
  if(selected){panel.append(compactProperty({label:'Parameter · '+selected.id,value:field({...meta,min:selected.min,max:selected.max},selected.default,disabled,value=>commitPcs({kind:'setParameterDefault',paramId:selected.id,value}))}));
   const name=el('input','rw-tg-text');name.value=selected.id;name.maxLength=64;name.disabled=disabled;name.setAttribute('aria-label','New parameter ID');
   const rename=btn('Rename Parameter ID',()=>{if(name.value.trim()!==selected.id)commitPcs({kind:'renameParameter',paramId:selected.id,newParamId:name.value.trim()});},disabled);panel.append(labelled('New parameter ID',name),rename);
  }
  panel.append(parameterPicker(compatible,disabled,paramId=>replaceSource({kind:'param',paramId})));
  if(!source)panel.append(btn('Expose Parameter',()=>commitPcs({kind:'exposeParameter',...target,paramId:(port.startsWith('parameter:')?'param_'+port.slice(10).replace(/[^A-Za-z0-9_-]/g,'_').slice(0,40):port)+'_'+Array.from(globalThis.crypto.getRandomValues(new Uint8Array(4)),x=>x.toString(16).padStart(2,'0')).join('')}),disabled));
  if(type==='U.float'&&['scalar','length','angle'].includes(quantity)){
   const text=el('input','rw-tg-text');text.placeholder='Expression · e.g. size * 2';text.disabled=disabled;const editable=pcsExpressionEditText(source,parameters);if(editable!==undefined)text.value=editable;else if(source?.kind==='expr')panel.append(note('Existing typed reference mapping is retained. Enter a new expression to replace it.'));const error=note('');
   const apply=()=>{try{replaceSource(pcsExpression(text.value,parameters));error.textContent='';}catch(e){error.textContent=String(e);}};
   const original=text.value;text.addEventListener('keydown',e=>{if(e.key==='Enter'){e.preventDefault();apply();}else if(e.key==='Escape'){e.preventDefault();e.stopPropagation();text.value=original;error.textContent='';text.blur();}});panel.append(compactProperty({label:'Expression',value:text}),error);
  }
  if(Array.isArray(local)&&quantity!=='worldDirection'){
   const names=type?.startsWith('U.color')?['r','g','b','a']:['x','y','z'];
   for(let i=0;i<local.length;i++){const component=names[i],offers=materialComponentOffers(pcsDocument,meta,component,nodeId),row=el('div','mp-detail-row'),pick=el('select','rw-tg-text');
    pick.disabled=disabled||!!source&&source.kind!=='components'||!offers.length;pick.setAttribute('aria-label','Bind '+component);const blank=el('option','','Bind component…');blank.value='';pick.append(blank);
    offers.forEach((o,j)=>{const option=el('option','',o.label);option.value=String(j);pick.append(option);});pick.addEventListener('change',()=>{if(pick.value!=='')replaceSource({kind:'components',items:{...(source?.items??{}),[component]:offers[Number(pick.value)].source}});});row.append(el('span','',component.toUpperCase()),pick);
    if(source?.kind==='components'&&Object.hasOwn(source.items,component))row.append(btn('Disconnect '+component,()=>commitPcs({kind:'disconnect',...target,component}),disabled,'unlink'));
    panel.append(row);
   }
  }
 }}));
}
export function mountUniformInspector(root,node,{disabled,pcsDocument,commitPcs,resolvedValues=null}){
 root.append(note('Uniform · evaluated by native PCS.'));
 const output=materialControlAuthoring(node)?.output;if(output&&resolvedValues&&Object.hasOwn(resolvedValues,'out'))mountResolvedValue(root,'Result',output,resolvedValues.out);
 for(const [port,record] of Object.entries(node.inputs)){const meta=materialControlMeta(node,port);if(meta)mountPcsField(root,{nodeId:node.id,port,meta,control:record.control,parameters:pcsDocument.controls.parameters,pcsDocument,effective:resolvedValues?.[port],disabled,commitPcs});}
}

/** Typed Uniform display; conversion is presentation only, no JS evaluation. */
export function mountResolvedValue(root,label,meta,value){
 const type=materialPcsType(meta),quantity=materialPcsQuantity(meta),unit=meta.unit??materialPcsUnit(quantity,type)??'';
 const row=field({...meta,unit},value,true,()=>{});root.append(compactProperty({label,unit:unit==='ratio'?'%':['deg','rad'].includes(unit)?'°':unit,value:row}));
 if((type==='U.color3'||type==='U.color4')&&value.slice(0,3).every(v=>v>=0&&v<=1)){
  const swatch=el('input');swatch.type='color';swatch.value=toHex(value.slice(0,3));swatch.disabled=true;swatch.setAttribute('aria-label','Linear RGB display swatch');root.append(compactProperty({label:'Swatch',value:swatch}));
 }
}

/** Same compact PCS control as operators and exact Generator parameters. */
export function mountModuleOverrideInspector(root,node,{disabled,pcsDocument,commitPcs,resolvedValues=null}){
 for(const p of node.interface.parameters){
  const port='parameter:'+p.id,slot=materialPcsSlot(pcsDocument,node.id,port);
  const control=slot?.control??{local:Object.hasOwn(node.call.overrides,p.id)?{kind:'literal',value:node.call.overrides[p.id]}:{kind:'default'}};
  mountPcsField(root,{nodeId:node.id,port,meta:{...p,label:node.interface.parameterLabels?.[p.id]??p.id},control,parameters:pcsDocument.controls.parameters,pcsDocument,effective:resolvedValues?.[port],disabled,commitPcs});
 }
}

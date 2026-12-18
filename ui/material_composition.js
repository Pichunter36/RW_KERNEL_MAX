import {PHYSICAL_REFERENCE_FIELDS,physicalPreviewRange} from './material_editor/services/physical_field_preview.js';
/** One scene-wide DAG. Material and Generator endpoints use their real scene IDs. */
import {validMaterialConnection,materialConversionChannels} from './artist_semantics.js';
import {MATERIAL_AUTHORING,PCS_CONTROL_AUTHORING,NAMED_SURFACE_INPUTS,SURFACE_PROPERTY_DESCRIPTORS} from './artist_semantic_rules.generated.js';
import {normalizeGeneratorSources,emptyGeneratorSources} from './scene_generator_sources.js';
import {BUILTIN_MATERIAL_CATALOG,RW_PBR_DEFAULTS} from './material_catalog.generated.js';
export const MATERIAL_PCS_SCHEMA='rw.scene.materialComposition/4';
export const COMPOSITION_SCHEMA=MATERIAL_PCS_SCHEMA;
export const isMaterialPcs=doc=>doc?.schema===MATERIAL_PCS_SCHEMA;
export const generatorControlPort=id=>'parameter:'+id;
export const generatorControlSlots=(doc,id)=>doc?.controls?.slots?.filter(s=>s.target.nodeId===id&&s.target.portId.startsWith('parameter:'))??[];
export const materialUsesGeneratorControls=(doc,sources,id)=>!!sources?.connections?.some(c=>c.materialId===id&&generatorControlSlots(doc,c.instanceId).length);
export const materialPcsSlot=(doc,node,port)=>doc?.controls?.slots?.find(s=>s.target.nodeId===node&&s.target.portId===port);
export const materialPcsQuantity=meta=>meta?.quantity??({'V.scalar':'scalar','V.mask':'coverage','V.color3':'linearColor'})[meta?.type];
export const materialPcsUnit=(quantity,type)=>({length:'mm',angle:'deg',coverage:'ratio',pixel:'px',cycles:'cycles',linearColor:type==='U.color4'?'linear RGBA':'linear RGB',luminance:'cd/m2',filmThickness:'um'})[quantity];
// Repin UI compares the complete semantic interface, including Uniform exports.
// This projection is advisory: the exact native revision remains the authority.
export function materialModuleCompatibilityProjection(ports){
 const spatial=rows=>rows.map(p=>({id:p.id,type:p.type,required:!!p.required}));
 return {inputs:spatial(ports.inputs),outputs:spatial(ports.outputs),parameters:ports.parameters,
  uniformOutputs:(ports.uniformOutputs??[]).map(p=>({id:p.id,type:p.type,quantity:p.quantity,default:p.default,
   ...(p.min!==undefined?{min:p.min}:{}),...(p.max!==undefined?{max:p.max}:{}),
   ...((p.unit??materialPcsUnit(p.quantity,p.type))!==undefined?{unit:p.unit??materialPcsUnit(p.quantity,p.type)}:{})}))};
}
export const materialPcsType=meta=>meta?.type?.startsWith('U.')?meta.type:({'V.scalar':'U.float','V.mask':'U.float','V.color3':'U.color3'})[meta?.type];
export const MATERIAL_ALIAS_OP='control.alias@1';
// Alias descriptor is a native-admitted parameter declaration without identity.
// This is UI metadata only, not a second descriptor validator/evaluator.
export const materialControlAuthoring=op=>{
 if(typeof op==='string')return PCS_CONTROL_AUTHORING[op];
 if(op?.op!==MATERIAL_ALIAS_OP)return PCS_CONTROL_AUTHORING[op?.op];
 const d=op.descriptor;if(!d||typeof d!=='object'||Array.isArray(d)||!['type','quantity','default'].every(k=>Object.hasOwn(d,k))||Object.keys(d).some(k=>!['type','quantity','default','min','max','unit'].includes(k)))return undefined;
 if(!['U.float','U.int','U.bool','U.vec2','U.vec3','U.ivec2','U.color3','U.color4'].includes(d.type)||typeof d.quantity!=='string')return undefined;
 return {inputs:{value:d},output:d};
};
export const materialControlPorts=op=>{const d=materialControlAuthoring(op);return d?{inputs:Object.entries(d.inputs).map(([id,m])=>({id,label:id==='value'?'Value':id.toUpperCase(),...m,pcsType:m.type})),outputs:[{id:'out',label:'Result',...d.output,pcsType:d.output.type}]}:{inputs:[],outputs:[]};};
export const materialControlMeta=(op,port)=>{const m=materialControlAuthoring(op)?.inputs[port];return m?{...m,label:port==='value'?'Value':port.toUpperCase(),unit:m.unit??materialPcsUnit(m.quantity,m.type),step:m.type==='U.int'?1:.01}:undefined;};
// Exact component sources: the Resolver still owns reference and cycle admission.
const componentsFor=type=>({'U.vec2':['x','y'],'U.vec3':['x','y','z'],'U.ivec2':['x','y'],'U.color3':['r','g','b'],'U.color4':['r','g','b','a']})[type]??[];
const componentType=(type,quantity,c)=>({type:type==='U.ivec2'?'U.int':'U.float',quantity:type==='U.color4'&&c==='a'?'coverage':type.startsWith('U.color')?'linearColorComponent':quantity});
export function materialComponentOffers(doc,meta,component,nodeId){
 const type=materialPcsType(meta),quantity=materialPcsQuantity(meta);if(quantity==='worldDirection'||!componentsFor(type).includes(component))return [];
 const target=componentType(type,quantity,component),offers=[];
 const add=(name,source,m)=>{if(m.quantity==='worldDirection')return;const cs=componentsFor(m.type);for(const c of cs.length?cs:[null]){const atom=c?componentType(m.type,m.quantity,c):m;if(atom.type===target.type&&atom.quantity===target.quantity)offers.push({label:name+(c?' · '+c.toUpperCase():''),source:{...source,...(c?{component:c}:{})}});}};
 for(const p of doc.controls.parameters)add(p.id,{kind:'param',paramId:p.id},p);
 for(const n of doc.controls.nodes)if(n.id!==nodeId){const m=materialControlAuthoring(n)?.output;if(m)add(n.id,{kind:'edge',nodeId:n.id,portId:'out'},m);}
 for(const c of doc.moduleCalls??[])if(c.id!==nodeId)for(const m of materialModuleInterface(doc,c).uniformOutputs??[])add(c.name+' · '+m.label,{kind:'edge',nodeId:c.id,portId:m.id},m);
 for(const n of doc.nodes)if(n.id!==nodeId)for(const [port,m] of Object.entries(materialControlMetadata(n.operation)))if((port==='value'||n.operation.operator==='bundle.uniform@1')&&materialPcsSlot(doc,n.id,port)&&materialPcsQuantity(m))add(n.id+' · '+port,{kind:'input',nodeId:n.id,portId:port},{type:materialPcsType(m),quantity:materialPcsQuantity(m)});
 return offers;
}
const newControlNode=(id,op)=>{const d=materialControlAuthoring(op);if(!d)fail('PCS_OPERATOR_PENDING');return {id,op,inputs:Object.fromEntries(Object.keys(d.inputs).map(p=>[p,{control:{local:{kind:'default'}}}]))};};
export const emptyComposition=()=>({schema:MATERIAL_PCS_SCHEMA,nodes:[],edges:[],controls:{parameters:[],nodes:[],slots:[]}});
const fail=(code)=>{throw Error(code)};
const exact=(v,keys)=>v&&typeof v==='object'&&!Array.isArray(v)&&Object.keys(v).length===keys.length&&keys.every(k=>Object.hasOwn(v,k));
const inRange=(v,a,b)=>Number.isFinite(v)&&v>=a&&v<=b;
const idOk=id=>typeof id==='string'&&/^[A-Za-z][A-Za-z0-9_-]{0,63}$/.test(id);
const outputId=id=>typeof id==='string'&&/^[A-Za-z][A-Za-z0-9_.-]{0,63}$/.test(id);
export const CHANNELS=Object.freeze(['baseColor','metalness','roughness','coatWeight','normal','emission']);
export const FIELD_TYPES=Object.freeze(['F.float','F.color3','F.mask','F.normalTS']);
export const VALUE_TYPES=Object.freeze(['V.scalar','V.color3','V.mask','V.normalTS']);
const channelType=c=>c==='normal'?'V.normalTS':c==='baseColor'||c==='emission'?'V.color3':'V.scalar';
const sampled=t=>VALUE_TYPES[FIELD_TYPES.indexOf(t)];
const unique=v=>new Set(v).size===v.length;
export function auxiliaryBundleSocket(key){if(typeof key!=='string')return null;const m=/^(rw\.generator\.(?:mask|color|normalTS|data|ao|emissionColor)\/1):[A-Za-z][A-Za-z0-9_.-]{0,63}$/.exec(key);return m?materialAuthoring('bundle.split@1').parameters.keys.sockets[m[1]]??null:null;}

const vec=(v,n,ok)=>Array.isArray(v)&&v.length===n&&v.every(ok);
const validValue=(type,value)=>type==='V.scalar'||type==='V.mask'?inRange(value,0,1):type==='V.color3'?vec(value,3,v=>inRange(v,0,1)):type==='V.normalTS'?vec(value,3,Number.isFinite)&&Math.abs(Math.hypot(...value)-1)<=1e-5:false;
export const uniformBundleDescriptors=SURFACE_PROPERTY_DESCRIPTORS;
// UI mirror of native route_compatible: no conversion or arithmetic here.
export function bundleRouteAuxiliaryBase(key){
 if(typeof key!=='string')return null;
 const m=/^(rw\.generator\.(?:mask|color|normalTS|data|ao|emissionColor)\/1)(?::[A-Za-z][A-Za-z0-9_.-]{0,63})?$/.exec(key);
 return m&&Object.hasOwn(MATERIAL_AUTHORING['bundle.map@1'].parameters.semantic.sockets,m[1])?m[1]:null;
}
export function bundleRouteCompatible(from,to){
 if(typeof from!=='string'||typeof to!=='string')return false;
 const x=bundleRouteAuxiliaryBase(from),y=bundleRouteAuxiliaryBase(to);if(x||y)return !!x&&x===y;
 if(!Object.hasOwn(uniformBundleDescriptors,from)||!Object.hasOwn(uniformBundleDescriptors,to))return false;
 const a=uniformBundleDescriptors[from],b=uniformBundleDescriptors[to];const sockets=MATERIAL_AUTHORING['bundle.map@1'].parameters.semantic.sockets;return ['kind','quantity','unit','frame'].every(k=>a[k]===b[k])&&sockets[from]===sockets[to]&&(a.ratePolicy===b.ratePolicy||!sockets[from]);
}
export function uniformBundleDefault(key){if(!Object.hasOwn(uniformBundleDescriptors,key))fail('MAT_GRAPH_PROPERTY');const d=uniformBundleDescriptors[key];return d.kind==='Direction'?{frame:d.frame,value:d.quantity==='tangent'?[1,0,0]:[0,0,1]}:structuredClone(RW_PBR_DEFAULTS[key]);}
export function uniformBundleValueValid(key,value){if(!Object.hasOwn(uniformBundleDescriptors,key))return false;const d=uniformBundleDescriptors[key];switch(d.kind){case 'Unit':return inRange(value,0,1);case 'Signed':return inRange(value,-1,1);case 'Positive':return Number.isFinite(value)&&value>0;case 'Nonnegative':return Number.isFinite(value)&&value>=0;case 'ReflectanceRgb':case 'NonnegativeRgb':return vec(value,3,v=>inRange(v,0,1));case 'HdrRgb':return vec(value,3,v=>Number.isFinite(v)&&v>=0);case 'Boolean':return typeof value==='boolean';case 'Direction':return exact(value,['frame','value'])&&value.frame===d.frame&&vec(value.value,3,Number.isFinite)&&Math.abs(value.value.reduce((a,x)=>a+x*x,0)-1)<=1e-8;default:return false;}}
export function uniformBundleControlMetadata(key){
 const d=Object.hasOwn(uniformBundleDescriptors,key)&&uniformBundleDescriptors[key];if(!d)return;
 const base={label:key.replaceAll('_',' '),default:uniformBundleDefault(key),step:.01};
 switch(d.kind){
  case 'Unit':return {...base,type:'U.float',quantity:key==='geometry_opacity'?'coverage':'scalar',min:0,max:1};
  case 'Signed':return {...base,type:'U.float',quantity:'scalar',min:-1,max:1};
  case 'Positive':if(d.quantity==='ior'||d.quantity==='abbe_number')return {...base,type:'U.float',quantity:d.quantity==='ior'?'ior':'abbeNumber'};break;
  case 'Nonnegative':{const quantity=({mm:'length','cd/m2':'luminance',um:'filmThickness'})[d.unit]??(key==='specular_weight'?'scalar':undefined);if(quantity)return {...base,type:'U.float',quantity,...(materialPcsUnit(quantity,'U.float')?{unit:materialPcsUnit(quantity,'U.float')}:{}),min:0};break;}
  case 'ReflectanceRgb':case 'HdrRgb':return {...base,type:'U.color3',quantity:'linearColor',min:[0,0,0],...(d.kind==='ReflectanceRgb'?{max:[1,1,1]}:{})};
  case 'NonnegativeRgb':{const quantity=({transmission_scatter:'transmissionScatter',subsurface_radius_scale:'radiusScale'})[key];if(quantity)return {...base,type:'U.vec3',quantity,min:[0,0,0],max:[1,1,1]};break;}
  case 'Boolean':return {...base,type:'U.bool',quantity:'boolean'};
  case 'Direction':return {...base,default:base.default.value,type:'U.vec3',quantity:'worldDirection'};
 }
}
const literalTypes={'value.float@1':'V.scalar','value.color@1':'V.color3','value.mask@1':'V.mask','value.normal@1':'V.normalTS'};
const masks=['mask.invert@1','mask.union@1','mask.intersect@1','mask.subtract@1','mask.multiply@1','mask.xor@1','mask.add@1'];
const defaults=Object.fromEntries(Object.entries(MATERIAL_AUTHORING).map(([id,d])=>[id,d.defaults]));
export const COMPOSITION_OPERATORS=Object.freeze(Object.keys(defaults));
export const materialAuthoring=operator=>MATERIAL_AUTHORING[operator];
export function createOperation(operator){if(!Object.hasOwn(defaults,operator))fail('MAT_GRAPH_OPERATOR');return {operator,...structuredClone(defaults[operator])};}
export function operationValid(op){
 if(!op||!Object.hasOwn(defaults,op.operator)||!exact(op,['operator',...Object.keys(defaults[op.operator])]))return false;
 const k=op.operator;
 if(k==='source.geometryAttribute@1'){const s=op.selector;return exact(s,['uid','domain','projection'])&&typeof s.uid==='string'&&s.uid.length>0&&new TextEncoder().encode(s.uid).length<=256&&!/[\u0000-\u001f\u007f-\u009f\ud800-\udfff]/u.test(s.uid)&&['Point','Corner'].includes(s.domain)&&['Rgb','Red','Green','Blue','Alpha','Mask'].includes(s.projection);}
 if(Object.hasOwn(literalTypes,k))return validValue(literalTypes[k],op.value);
 if(k==='value.parameter@1')return exact(op.default,['type','value'])&&validValue(op.default.type,op.default.value);
 if(k==='mapping.sample@1')return FIELD_TYPES.includes(op.fieldType);
 if(k==='mapping.metric@1')return vec(op.repeatMm,2,v=>inRange(v,1,10000))&&inRange(op.rotationDeg,-180,180)&&inRange(op.offsetU,-1,1)&&inRange(op.offsetV,-1,1)&&['wrap','clamp','mirror'].includes(op.address);
 if(k==='material.combine@1')return Array.isArray(op.channels)&&op.channels.every(c=>CHANNELS.includes(c))&&unique(op.channels);
 if(k==='bundle.physicalRange@1'){try{const f=PHYSICAL_REFERENCE_FIELDS.find(f=>f.id===op.semantic);if(!f)return false;physicalPreviewRange(f.channels===3?'V.color3':'V.scalar',{...op,mode:'postSample',mip:0});return true;}catch{return false;}}
 if(k==='bundle.route@1')return !!op.routes&&typeof op.routes==='object'&&!Array.isArray(op.routes)&&Object.keys(op.routes).length<=256&&Object.entries(op.routes).every(([to,from])=>bundleRouteCompatible(from,to));
 if(k==='bundle.uniform@1')return !!op.properties&&typeof op.properties==='object'&&!Array.isArray(op.properties)&&Object.keys(op.properties).length<=41&&Object.entries(op.properties).every(([key,v])=>uniformBundleValueValid(key,v));
 if(k==='bundle.map@1')return Object.hasOwn(materialAuthoring(k).parameters.semantic.sockets,op.semantic)||!!auxiliaryBundleSocket(op.semantic);
 if(k==='bundle.split@1'||k==='bundle.filter@1')return Array.isArray(op.keys)&&op.keys.length<=256&&unique(op.keys)&&op.keys.every(key=>materialAuthoring(k).parameters.keys.values.includes(key)||!!auxiliaryBundleSocket(key))&&(k!=='bundle.filter@1'||typeof op.allow==='boolean');
 if(k==='material.overlay@1')return Array.isArray(op.slotModes)&&op.slotModes.length>0&&op.slotModes.every(m=>exact(m,['channel','mode'])&&CHANNELS.includes(m.channel)&&['replace','multiply'].includes(m.mode)&&(m.channel!=='normal'||m.mode!=='multiply'))&&unique(op.slotModes.map(m=>m.channel));
 return true;
}
const bundle='B.material',mask='V.mask',normal='V.normalTS';
const socket=(id,type)=>({id,type,label:({baseColor:'Base Color',coatWeight:'Coat Weight',material:'Material',base:'Base',top:'Top',mask:'Mask',value:'Value',field:'Field',mapping:'Mapping',output:'Field',normal:'Normal',a:'A',b:'B',detail:'Detail'})[id]??(id[0].toUpperCase()+id.slice(1)).replaceAll('_',' ')});
export function operationPorts(op){
 if(!operationValid(op))fail('MAT_GRAPH_PARAMETER');
 let inputs=[],outputs=[];const k=op.operator,port=socket;
 if(Object.hasOwn(literalTypes,k))outputs=[port('value',literalTypes[k])];
 else if(k==='source.geometryAttribute@1')outputs=[port('value',op.selector.projection==='Rgb'?'V.color3':op.selector.projection==='Mask'?'V.mask':'V.scalar')];
 else if(k==='value.parameter@1')outputs=[port('value',op.default.type)];
 else if(k==='mapping.metric@1')outputs=[port('mapping','C.mapping')];
 else if(k==='mapping.sample@1'){inputs=[port('field',op.fieldType),port('mapping','C.mapping')];outputs=[port('value',sampled(op.fieldType))];}
 else if(k==='material.combine@1'){inputs=op.channels.map(c=>port(c,channelType(c)));outputs=[port('material',bundle)];}
 else if(k==='material.split@1'){inputs=[port('material',bundle)];outputs=CHANNELS.map(c=>port(c,channelType(c)));}
 else if(k==='material.blend@1'){inputs=[port('base',bundle),port('top',bundle),port('mask',mask)];outputs=[port('material',bundle)];}
 else if(k==='bundle.uniform@1')outputs=[port('material',bundle)];
 else if(k==='bundle.physicalRange@1'){inputs=[port('value',op.semantic==='emission_color'?'V.color3':'V.scalar')];outputs=[port('material',bundle)];}
 else if(k==='bundle.combine@1'){inputs=[port('a',bundle),port('b',bundle)];outputs=[port('material',bundle)];}
 else if(k==='bundle.override@1'){inputs=[port('base',bundle),port('detail',bundle)];outputs=[port('material',bundle)];}
 else if(k==='bundle.filter@1'||k==='bundle.route@1'){inputs=[port('material',bundle)];outputs=[port('material',bundle)];}
 else if(k==='bundle.map@1'){inputs=[port('value',materialAuthoring(k).parameters.semantic.sockets[op.semantic]??auxiliaryBundleSocket(op.semantic))];outputs=[port('material',bundle)];}
 else if(k==='bundle.split@1'){inputs=[port('material',bundle)];outputs=[...op.keys.map(key=>port(key,materialAuthoring(k).parameters.keys.sockets[key]??auxiliaryBundleSocket(key))),port('remaining',bundle)];}
 else if(k==='material.overlay@1'){inputs=[port('base',bundle),port('detail',bundle)];outputs=[port('material',bundle)];}
 else if(k==='scalar.multiply@1'||k==='scalar.mix@1'){inputs=[port('a','V.scalar'),port('b','V.scalar'),...(k==='scalar.mix@1'?[port('mask',mask)]:[])];outputs=[port('value','V.scalar')];}
 else if(k==='mask.mix@1'){inputs=[port('a',mask),port('b',mask),port('mask',mask)];outputs=[port('mask',mask)];}
 else if(k==='mask.colorize@1'){inputs=[port('background','V.color3'),port('foreground','V.color3'),port('mask',mask)];outputs=[port('color','V.color3')];}
 else if(k==='color.mix@1'){inputs=[port('a','V.color3'),port('b','V.color3'),port('mask',mask)];outputs=[port('color','V.color3')];}
 else if(k==='color.tint@1'){inputs=[port('color','V.color3'),port('tint','V.color3')];outputs=[port('color','V.color3')];}
 else if(k==='normal.blend@1'){inputs=[port('base',normal),port('top',normal),port('mask',mask)];outputs=[port('normal',normal)];}
 else if(k==='normal.combine@1'){inputs=[port('base',normal),port('detail',normal)];outputs=[port('normal',normal)];}
 else if(k==='scalar.fieldMultiply@1'||k==='scalar.fieldMix@1'){inputs=[port('a','F.float'),port('b','F.float'),...(k==='scalar.fieldMix@1'?[port('mask','F.mask')]:[])];outputs=[port('value','F.float')];}
 else if(k==='color.fieldMix@1'){inputs=[port('a','F.color3'),port('b','F.color3'),port('mask','F.mask')];outputs=[port('color','F.color3')];}
 else if(k==='color.fieldTint@1'){inputs=[port('color','F.color3'),port('tint','F.color3')];outputs=[port('color','F.color3')];}
 else if(k==='mask.fieldMix@1'||k==='mask.fieldMultiply@1'||k==='mask.fieldInvert@1'){inputs=[port('a','F.mask'),...(k==='mask.fieldInvert@1'?[]:[port('b','F.mask')]),...(k==='mask.fieldMix@1'?[port('mask','F.mask')]:[])];outputs=[port('mask','F.mask')];}
 else if(k==='normal.fieldCombine@1'){inputs=[port('base','F.normalTS'),port('detail','F.normalTS')];outputs=[port('normal','F.normalTS')];}
 else if(k==='normal.fieldBlend@1'){inputs=[port('base','F.normalTS'),port('top','F.normalTS'),port('mask','F.mask')];outputs=[port('normal','F.normalTS')];}
 else if(masks.includes(k)){inputs=[port('a',mask),...(k==='mask.invert@1'?[]:[port('b',mask)])];outputs=[port('mask',mask)];}
 return {inputs,outputs};
}
// Explicit Combine channels and mask inputs retain their typed local values.
// Bundle/field/mapping and Normal-composition operands remain required.
export function materialLocalMetadata(op){const locals=materialAuthoring(op.operator)?.locals??{};return Object.fromEntries(operationPorts(op).inputs.filter(p=>locals[p.id]?.type===p.type).map(p=>[p.id,locals[p.id]]));}
// Value parameters are PCS targets too, but are not spatial input sockets.
function rangeEndpointReferenced(value,id){if(!value||typeof value!=='object')return false;if(value.kind==='input'&&value.nodeId===id&&['start','end'].includes(value.portId))return true;return Object.values(value).some(v=>rangeEndpointReferenced(v,id));}
export function materialControlMetadata(op){const inputs=materialLocalMetadata(op),parameters=materialAuthoring(op.operator).parameters;
 if(['value.float@1','value.color@1','value.mask@1'].includes(op.operator))return {...inputs,value:parameters.value};
 if(op.operator==='bundle.uniform@1')return Object.fromEntries(Object.keys(op.properties).map(key=>[key,uniformBundleControlMetadata(key)]).filter(([,m])=>m));
 if(op.operator==='bundle.physicalRange@1'){const f=PHYSICAL_REFERENCE_FIELDS.find(x=>x.id===op.semantic),meta=uniformBundleControlMetadata(op.semantic);if(!f||!meta)return {};return Object.fromEntries(['start','end'].map(port=>[port,{...meta,label:port==='start'?'Range start':'Range end',default:f.channels===3?[f[port],f[port],f[port]]:f[port]}]));}
 if(op.operator==='mapping.metric@1')return {...inputs,...Object.fromEntries(['repeatMm','rotationDeg','offsetU','offsetV'].map(port=>[port,{...parameters[port],type:port==='repeatMm'?'U.vec2':'U.float',quantity:port==='repeatMm'?'length':port==='rotationDeg'?'angle':'cycles'}]))};
 return inputs;
}
export function materialControlLocal(node,port){const meta=materialControlMetadata(node.operation)[port],v=node.locals?.[port]?.value??(node.operation.operator==='bundle.uniform@1'?node.operation.properties[port]:node.operation[port]);return (meta?.quantity==='worldDirection'?v?.value:node.operation.operator==='bundle.physicalRange@1'&&meta?.type==='U.float'&&Array.isArray(v)?v[0]:v)??meta?.default;}
export function materialPcsOperatorPorts(op,slots=[]){const base=operationPorts(op),metadata=materialControlMetadata(op),declared=new Set(slots.map(s=>s.target.portId));
 const info=port=>{const m=metadata[port.id];return declared.has(port.id)&&materialPcsQuantity(m)?{...port,pcsType:materialPcsType(m),quantity:materialPcsQuantity(m),sourceActive:!!slots.find(s=>s.target.portId===port.id)?.control?.source}:port;};
 const inputs=base.inputs.map(info);for(const [id,m] of Object.entries(metadata))if(declared.has(id)&&materialPcsQuantity(m)&&!inputs.some(p=>p.id===id))inputs.push(info({id,label:m.label,type:materialPcsType(m)}));
 const outputs=base.outputs.map(p=>p.id==='value'&&declared.has('value')?info(p):p);if(op.operator==='bundle.uniform@1')for(const [id,m] of Object.entries(metadata))if(declared.has(id))outputs.push(info({id,label:m.label,type:materialPcsType(m)}));return {inputs,outputs};
}
// Only direct, visible PCS wires. Expression and component references stay in
// the Inspector until multi-source canvas presentation is implemented.
export function materialPcsEdges(doc){const nodes=new Map(doc.controls.nodes.map(n=>[n.id,n])),ops=new Map(doc.nodes.map(n=>[n.id,n]));const edges=[];
 const add=(node,port,source)=>{if(!source||source.component!==undefined)return;const from=source.nodeId,target=port.startsWith('parameter:')?(doc.moduleCalls?.some(c=>c.id===node)?moduleKey(node):'generator/'+node):compositionKey(node);
  const call=doc.moduleCalls?.find(c=>c.id===from),moduleOutput=source.kind==='edge'&&call&&materialModuleInterface(doc,call).uniformOutputs?.some(p=>p.id===source.portId);
  if(moduleOutput||source.kind==='edge'&&nodes.has(from)&&source.portId==='out'||source.kind==='input'&&ops.has(from)&&(source.portId==='value'||ops.get(from).operation.operator==='bundle.uniform@1')&&materialPcsSlot(doc,from,source.portId))edges.push({from:moduleOutput?moduleKey(from):compositionKey(from),to:target,output:source.portId,input:port,key:JSON.stringify([target,port]),composition:true,pcs:true});};
 for(const n of doc.controls.nodes)for(const [port,v] of Object.entries(n.inputs))add(n.id,port,v.control.source);
 for(const slot of doc.controls.slots)add(slot.target.nodeId,slot.target.portId,slot.control.source);
 return edges;
}
export function materialLocalDefaults(op){return Object.fromEntries(Object.entries(materialLocalMetadata(op)).map(([id,m])=>[id,{type:m.type,value:structuredClone(m.default)}]));}
const validLocals=(n)=>n.locals===undefined||n.locals&&typeof n.locals==='object'&&!Array.isArray(n.locals)&&Object.entries(n.locals).every(([id,v])=>exact(v,['type','value'])&&materialLocalDefaults(n.operation)[id]?.type===v.type&&validValue(v.type,v.value));
export const compositionKey=id=>`operator/${id}`;
export const materialKey=id=>`material/${id}`;
export const hasComposition=doc=>!!(doc?.nodes.length||doc?.edges.length||doc?.controls?.parameters?.length||doc?.controls?.nodes?.length||doc?.controls?.slots?.length||doc?.moduleCalls?.length);
export const isCompositionMaterial=(doc,id)=>!!doc?.edges.some(e=>e.to.node===materialKey(id));
export const SLOT_IDS=Object.freeze(['base_color','base_metalness','specular_roughness','coat_weight','geometry_normal','emission_color']);
export function materialPorts(editable){const ports=[{id:'bundle',type:bundle,label:'Bundle'},...SLOT_IDS.map((id,i)=>({id,type:channelType(CHANNELS[i]),label:({base_color:'Base Color',base_metalness:'Metalness',specular_roughness:'Roughness',coat_weight:'Coat Weight',geometry_normal:'Normal TS',emission_color:'Legacy Emission Color'})[id]}))];const named=Object.entries(NAMED_SURFACE_INPUTS).map(([key,type])=>({id:'property:'+key,type,label:key.replaceAll('_',' ').replace(/\b\w/g,c=>c.toUpperCase())}));return {inputs:editable?[...ports,...named]:[],outputs:ports};}
export const rawPort=(id,type)=>`raw:${type}:${id}`;
export const projectedPort=(id,component)=>`projected:${component}:${id}`;
export function generatorProjectionPorts(o){
 if(!o||!outputId(o.id))return [];
 const components=o.semantic==='colorAlpha'&&o.encoding==='srgb8.rgba'&&(!o.fieldType||o.fieldType==='F.color4')?['rgb','a']:o.semantic==='packedData'&&o.encoding==='data8.rgb'&&(!o.fieldType||o.fieldType==='F.vec3')?['r','g','b']:[];
 const ports=components.map(component=>({id:projectedPort(o.id,component),type:component==='rgb'?'F.color3':'F.float',component,outputId:o.id}));
 // A matched native interface supplies explicit projection metadata. Do not
 // display capabilities outside the exact declared output contract.
 if(o.projectionPorts!==undefined&&(!Array.isArray(o.projectionPorts)||o.projectionPorts.length!==ports.length||ports.some((p,i)=>Object.keys(p).some(k=>o.projectionPorts[i]?.[k]!==p[k]))))return [];
 return ports;
}
export function parseRawPort(port){if(typeof port!=='string')return null;const [tag,type,id,...rest]=port.split(':');if(rest.length||!outputId(id))return null;if(tag==='raw'&&FIELD_TYPES.includes(type))return {type,id};if(tag==='projected'&&['rgb','a','r','g','b'].includes(type))return {type:type==='rgb'?'F.color3':'F.float',id,projection:type};return null;}
function acyclic(ids,edges){const incoming=new Map(ids.map(i=>[i,0])),next=new Map(ids.map(i=>[i,[]]));for(const [a,b] of edges){incoming.set(b,incoming.get(b)+1);next.get(a).push(b);}const queue=ids.filter(i=>incoming.get(i)===0);let n=0;for(let i=0;i<queue.length;i++){const a=queue[i];n++;for(const b of next.get(a)){const c=incoming.get(b)-1;incoming.set(b,c);if(!c)queue.push(b);}}if(n!==ids.length)fail('MAT_GRAPH_CYCLE');}
// Exact scene snapshots are admitted by Rust. This projection only supplies
// artist-facing socket labels and local override descriptors, never execution.
const modulePin=r=>JSON.stringify([r.entryId,r.revision]);
export const moduleKey=id=>'module/'+id;
// Manifest shape only; the native Host owns object bytes, hashes, dependency
// closure and planner admission. Do not fetch or infer resources in JS.
function moduleObjectRefs(closure){
 const refs=closure?.objects;if(!exact(closure,['schema','kind','payloadContract','payload','objects'])||closure.schema!=='rw.projectLibrary.closure/1'||closure.kind!=='materialModule'||closure.payloadContract!=='rw.material.module/1'||!Array.isArray(refs)||refs.length>256)fail('MAT_MODULE_SCHEMA');
 const keys=new Map();let total=0;for(const r of refs){if(!exact(r,['kind','key','bytes'])||r.kind!=='recipeRevision'||typeof r.key!=='string'||!/^([a-f0-9]{64})$/.test(r.key)||!Number.isSafeInteger(r.bytes)||r.bytes<1||r.bytes>240*1024*1024||keys.has(r.kind+':'+r.key))fail('MAT_MODULE_SCHEMA');keys.set(r.kind+':'+r.key,r.bytes);total+=r.bytes;}
 if(total>512*1024*1024)fail('MAT_MODULE_SCHEMA');return keys;
}
function mapUniformSource(source,fn){
 if(!source)return source;
 if(source.kind==='expr')return {...source,refs:Object.fromEntries(Object.entries(source.refs).map(([k,v])=>[k,fn(v)]))};
 if(source.kind==='components')return {...source,items:Object.fromEntries(Object.entries(source.items).map(([k,v])=>[k,mapUniformSource(v,fn)]))};
 return fn(source);
}
function uniformControlOutputMeta(node){const d=materialControlAuthoring(node);return d&&{...d.output,default:d.inputs.value?.default??0,...(d.inputs.value??{})};}
// Only a projection of immutable native descriptor rows. The Host compares
// the complete declaration with the exact packaged SYSTEM or authorized PROJECT recipe before execution.
const generatorDescriptor=(graph,node,port)=>graph.generatorControlDescriptors?.find(r=>r.nodeId===node&&r.portId===port)?.descriptor;
function validateGeneratorDescriptorRows(graph){
 const rows=graph.generatorControlDescriptors??[],instances=graph.generatorSources?.instances??[],slots=graph.controls.slots??[];
 if(!Array.isArray(rows)||rows.length>1024||graph.generatorControlDescriptors!==undefined&&!rows.length)fail('MAT_MODULE_INTERFACE');
 const seen=new Set();for(const r of rows){
  const key=JSON.stringify([r.nodeId,r.portId]),d=r.descriptor;
  if(!exact(r,['nodeId','portId','descriptor'])||typeof r.portId!=='string'||!r.portId.startsWith('parameter:')||seen.has(key)||!instances.some(i=>i.id===r.nodeId)||!slots.some(s=>s.target.nodeId===r.nodeId&&s.target.portId===r.portId)||d?.id!=='descriptor'||d.visibility!=='internal')fail('MAT_MODULE_INTERFACE');
  const {id,visibility,...descriptor}=d;if(!materialControlAuthoring({op:MATERIAL_ALIAS_OP,descriptor}))fail('MAT_MODULE_INTERFACE');seen.add(key);
 }
 for(const s of slots)if(instances.some(i=>i.id===s.target.nodeId)&&!seen.has(JSON.stringify([s.target.nodeId,s.target.portId])))fail('MAT_MODULE_INTERFACE');
}
function uniformReferenceMeta(graph,reference,nested){
 if(!exact(reference,['kind','nodeId','portId'])||!['edge','input'].includes(reference.kind)||!idOk(reference.nodeId)||typeof reference.portId!=='string')fail('MAT_MODULE_INTERFACE');
 const control=graph.controls.nodes?.find(n=>n.id===reference.nodeId),op=graph.nodes.find(n=>n.id===reference.nodeId),call=graph.moduleCalls?.find(n=>n.id===reference.nodeId);
 let meta,label;
 if(control){meta=reference.kind==='edge'&&reference.portId==='out'?uniformControlOutputMeta(control):reference.kind==='input'?materialControlAuthoring(control)?.inputs[reference.portId]:undefined;label=control.op.replace(/^control\./,'').replace(/@\d+$/,'')+' · '+reference.portId;}
 else if(call&&reference.kind==='edge'){meta=nested.get(moduleKey(call.id))?.uniformOutputs?.find(p=>p.id===reference.portId);label=call.name+' · '+(meta?.label??reference.portId);}
 else if(call&&reference.kind==='input'&&materialPcsSlot(graph,call.id,reference.portId)){const child=nested.get(moduleKey(call.id));meta=child?.parameters?.find(p=>'parameter:'+p.id===reference.portId);label=call.name+' · '+(child?.parameterLabels?.[meta?.id]??meta?.id??reference.portId);}
 else if(op&&reference.kind==='input'&&materialPcsSlot(graph,op.id,reference.portId)){meta=materialControlMetadata(op.operation)[reference.portId];label=(materialAuthoring(op.operation.operator)?.name??op.operation.operator)+' · '+reference.portId;}
 else if(reference.kind==='input'&&materialPcsSlot(graph,reference.nodeId,reference.portId)){const instance=graph.generatorSources?.instances.find(i=>i.id===reference.nodeId);if(instance){meta=generatorDescriptor(graph,reference.nodeId,reference.portId);label=instance.name+' · '+reference.portId.slice(10);}}
 if(!meta||!materialPcsType(meta)||!materialPcsQuantity(meta)||meta.default===undefined)fail('MAT_MODULE_INTERFACE');
 const type=materialPcsType(meta),quantity=materialPcsQuantity(meta);
 return {type,quantity,default:meta.default,...(meta.min!==undefined?{min:meta.min}:{}),...(meta.max!==undefined?{max:meta.max}:{}),label,pcsType:type};
}
export function materialModuleInterface(doc,call){return moduleInterface(doc,call,0,new WeakMap());}
function moduleInterface(doc,call,depth,memo){
 if(depth>=8)fail('MAT_MODULE_INTERFACE');
 const r=doc.moduleRevisions?.find(r=>modulePin(r)===modulePin(call)),p=r?.closure?.payload;
 if(!p||!(exact(p,['schema','graph','inputs','outputs'])||exact(p,['schema','graph','inputs','outputs','uniformOutputs']))||p.schema!=='rw.material.module/1'||p.graph?.schema!==MATERIAL_PCS_SCHEMA||!Array.isArray(p.inputs)||!Array.isArray(p.outputs)||!Array.isArray(p.graph.nodes)||!Array.isArray(p.graph.controls?.parameters)||p.uniformOutputs!==undefined&&!Array.isArray(p.uniformOutputs)||p.inputs.length>16||p.outputs.length+(p.uniformOutputs?.length??0)<1||p.outputs.length+(p.uniformOutputs?.length??0)>16)fail('MAT_MODULE_INTERFACE');
 if(memo.has(r))return memo.get(r);
 const graph=p.graph,nested=new Map(),refs=moduleObjectRefs(r.closure);let hasProject=false;
 if(graph.generatorSources!==undefined){const src=normalizeGeneratorSources(graph.generatorSources,new Set());if(!src.instances.length||src.connections.length)fail('MAT_MODULE_INTERFACE');for(const i of src.instances)if(i.definition.kind==='project'){hasProject=true;if(!refs.has('recipeRevision:'+i.definition.revision))fail('MAT_MODULE_INTERFACE');}}
 validateGeneratorDescriptorRows(graph);
 if(graph.moduleCalls!==undefined||graph.moduleRevisions!==undefined){
  if(!Array.isArray(graph.moduleCalls)||!graph.moduleCalls.length||graph.moduleCalls.length>32||!Array.isArray(graph.moduleRevisions)||!graph.moduleRevisions.length||graph.moduleRevisions.length>32)fail('MAT_MODULE_INTERFACE');
  const pins=new Set(graph.moduleRevisions.map(modulePin)),used=new Set();if(pins.size!==graph.moduleRevisions.length)fail('MAT_MODULE_INTERFACE');
  for(const c of graph.moduleCalls){if(!idOk(c.id)||nested.has(moduleKey(c.id))||!pins.has(modulePin(c)))fail('MAT_MODULE_INTERFACE');nested.set(moduleKey(c.id),moduleInterface(graph,c,depth+1,memo));used.add(modulePin(c));}
  if(used.size!==pins.size)fail('MAT_MODULE_INTERFACE');
  for(const record of graph.moduleRevisions){const childRefs=moduleObjectRefs(record.closure);if(childRefs.size)hasProject=true;for(const [key,bytes] of childRefs)if(refs.get(key)!==bytes)fail('MAT_MODULE_INTERFACE');}
 }
 if(!hasProject&&refs.size)fail('MAT_MODULE_INTERFACE');
 const ports=(rows,side)=>rows.map(port=>{const ep=port.endpoint,n=graph.nodes.find(n=>compositionKey(n.id)===ep?.node),s=n?operationPorts(n.operation)[side].find(s=>s.id===ep.port):nested.get(ep?.node)?.[side].find(s=>s.id===ep.port);if(!idOk(port.id)||!s)fail('MAT_MODULE_INTERFACE');return {...s,id:port.id,label:port.id,required:side==='inputs'&&(n?!n.locals?.[ep.port]&&!materialLocalDefaults(n.operation)[ep.port]:s.required)};});
 const parameters=graph.controls.parameters.filter(p=>p.visibility==='public'),parameterLabels={};
 // The immutable ID remains the port identity. Project useful target labels
 // for generated cut parameters; never add display metadata to descriptors.
 const generated=new Set(parameters.filter(p=>/^m_[a-f0-9]{62}$/.test(p.id)).map(p=>p.id)),uses=new Map(),operators=new Map(graph.nodes.map(n=>[n.id,n])),calls=new Map((graph.moduleCalls??[]).map(c=>[c.id,c]));
 const observe=(source,label)=>{if(source?.kind==='param'&&source.component===undefined&&generated.has(source.paramId)){const names=uses.get(source.paramId)??[];names.push(label);uses.set(source.paramId,names);}else if(source?.kind==='expr'||source?.kind==='components'){for(const [id,child] of Object.entries(source.kind==='expr'?source.refs:source.items))observe(child,`${label} · ${id}`);}};
 for(const row of graph.controls.nodes??[])for(const [port,input] of Object.entries(row.inputs??{}))observe(input.control?.source,`${row.op===MATERIAL_ALIAS_OP?'Parameter Alias':row.op.replace(/^control\./,'').replace(/@\d+$/,'')} · ${materialControlMeta(row,port)?.label??port}`);
 for(const slot of graph.controls.slots??[]){const {nodeId,portId}=slot.target,op=operators.get(nodeId),call=calls.get(nodeId),child=call&&nested.get(moduleKey(call.id)),parameterId=portId.startsWith('parameter:')?portId.slice(10):null;
  const generator=graph.generatorSources?.instances.find(i=>i.id===nodeId);
  const label=op?`${materialAuthoring(op.operation.operator)?.name??op.operation.operator} · ${materialControlMetadata(op.operation)[portId]?.label??portId}`:call?`${call.name} · ${child?.parameterLabels?.[parameterId]??parameterId??portId}`:generator?`${generator.name} · ${parameterId??portId}`:portId;
  observe(slot.control?.source,label);
 }
 const counts=new Map(),ordinals=new Map();for(const names of uses.values())if(names.length===1)counts.set(names[0],(counts.get(names[0])??0)+1);
 for(const p of parameters){const names=uses.get(p.id);if(names?.length!==1)continue;const label=names[0],ordinal=(ordinals.get(label)??0)+1;ordinals.set(label,ordinal);parameterLabels[p.id]=counts.get(label)>1?`${label} · ${ordinal}`:label;}
 const embeddedSources=!!graph.generatorSources||[...nested.values()].some(p=>p.embeddedSources);
 const uniformOutputs=(p.uniformOutputs??[]).map(row=>{if(!exact(row,['id','reference'])||!idOk(row.id))fail('MAT_MODULE_INTERFACE');return {id:row.id,...uniformReferenceMeta(graph,row.reference,nested)};});
 if(!unique([...p.outputs.map(p=>p.id),...uniformOutputs.map(p=>p.id)]))fail('MAT_MODULE_INTERFACE');
 const result={inputs:ports(p.inputs,'inputs'),outputs:ports(p.outputs,'outputs'),parameters,...(uniformOutputs.length?{uniformOutputs}:{}),...(embeddedSources?{embeddedSources:true}:{}),...(Object.keys(parameterLabels).length?{parameterLabels}:{})};memo.set(r,result);return result;
}
// Typed Input references observe a local-only slot even if that slot has no
// active source. Mirror the native identity decision, never evaluate it.
function observedInputs(doc){
 const result=new Set(),visit=s=>{if(!s)return;if(s.kind==='input')result.add(JSON.stringify([s.nodeId,s.portId]));else if(s.kind==='expr')Object.values(s.refs).forEach(visit);else if(s.kind==='components')Object.values(s.items).forEach(visit);};
 for(const n of doc.controls.nodes)for(const r of Object.values(n.inputs))visit(r.control.source);
 for(const s of doc.controls.slots)visit(s.control.source);return result;
}
const needsParameterAlias=(s,observed)=>!!s.control.source||observed.has(JSON.stringify([s.target.nodeId,s.target.portId]));
// Identity-only projection for a native Expand receipt. Never resolves values,
// expressions or spatial data; Rust proves the actual authored graph parity.
const expandedGeneratorId=async(sha,call,id)=>'gi_'+(await sha('rw.material.module/1\0'+call+'\0generator\0'+id)).slice(0,32);
async function moduleExpandIdentity(graph,sha,depth=0,uniformOutputs=[]){
 if(depth>=8)fail('PCS_EDIT_RECEIPT');
 const result={uniformOutputs:structuredClone(uniformOutputs),generators:structuredClone(graph.generatorSources?.instances??[]),nodes:[...graph.nodes],edges:[...graph.edges],controls:{nodes:[...graph.controls.nodes],parameters:[...graph.controls.parameters],slots:[...graph.controls.slots]}};
 for(const c of graph.moduleCalls??[]){
  const payload=graph.moduleRevisions?.find(r=>modulePin(r)===modulePin(c))?.closure?.payload,child=payload?.graph;if(!child)fail('PCS_EDIT_RECEIPT');
  const flat=await moduleExpandIdentity(child,sha,depth+1,payload.uniformOutputs??[]),fresh=async(kind,id)=>'m_'+(await sha('rw.material.module/1\0'+c.id+'\0'+kind+'\0'+id)).slice(0,62);
  const targets=graph.controls.slots.filter(s=>s.target.nodeId===c.id),observed=observedInputs(graph);
  for(const port of result.uniformOutputs)if(port.reference.kind==='input'&&port.reference.nodeId===c.id)observed.add(JSON.stringify([c.id,port.reference.portId]));
  const active=new Set(targets.filter(s=>needsParameterAlias(s,observed)).map(s=>s.target.portId.slice(10)));
  result.controls.slots=result.controls.slots.filter(s=>s.target.nodeId!==c.id);
  for(const n of flat.nodes)result.nodes.push({...n,id:await fresh('node',n.id)});
  for(const n of flat.controls.nodes)result.controls.nodes.push({...n,id:await fresh('node',n.id)});
  for(const p of flat.controls.parameters){const id=await fresh('parameter',p.id);if(active.has(p.id))result.controls.nodes.push({id});else result.controls.parameters.push({...p,id});}
  const genMap=new Map();for(const i of flat.generators){const id=await expandedGeneratorId(sha,c.id,i.id);genMap.set(i.id,id);result.generators.push({...i,id});}
  for(const port of result.uniformOutputs)if(port.reference.nodeId===c.id){
   if(port.reference.kind==='edge'){const inner=flat.uniformOutputs.find(p=>p.id===port.reference.portId);if(!inner)fail('PCS_EDIT_RECEIPT');port.reference={...inner.reference,nodeId:genMap.get(inner.reference.nodeId)??await fresh('node',inner.reference.nodeId)};}
   else if(port.reference.kind==='input'){const id=port.reference.portId.slice(10);if(!port.reference.portId.startsWith('parameter:')||!active.has(id))fail('PCS_EDIT_RECEIPT');port.reference={kind:'edge',nodeId:await fresh('parameter',id),portId:'out'};}
  }
  for(const s of flat.controls.slots)result.controls.slots.push({...s,target:{...s.target,nodeId:genMap.get(s.target.nodeId)??await fresh('node',s.target.nodeId)}});
  result.edges.push(...flat.edges.map(e=>{const id=e.from.node.startsWith('generator/')&&genMap.get(e.from.node.slice(10));return id?{...e,from:{...e.from,node:'generator/'+id}}:e;})); // count and embedded Generator source identity only
  if(result.generators.length>128||result.nodes.length+result.controls.nodes.length>1024||result.controls.parameters.length>128||result.controls.slots.length>1024||result.edges.length>3072)fail('PCS_EDIT_RECEIPT');
 }
 return result;
}
import {validateOpticalProject} from "./material_optical_profile.js";
export function normalizeComposition(doc,project){
 if(!isMaterialPcs(doc)||!(exact(doc,['schema','nodes','edges','controls'])||exact(doc,['schema','nodes','edges','controls','moduleCalls','moduleRevisions']))||!exact(doc.controls,['parameters','nodes','slots'])||!['parameters','nodes','slots'].every(k=>Array.isArray(doc.controls[k]))||!Array.isArray(doc.nodes)||!Array.isArray(doc.edges)||doc.nodes.length>1024||doc.edges.length>3072||new TextEncoder().encode(JSON.stringify(doc)).length>512*1024)fail('MAT_GRAPH_SCHEMA');
 const users=new Set((project.userMaterials??[]).map(m=>m.id)),generators=new Set((project.generatorSources?.instances??[]).map(i=>i.id)),sockets=new Map();
 for(const id of users)sockets.set(materialKey(id),materialPorts(true));for(const m of BUILTIN_MATERIAL_CATALOG)sockets.set(materialKey(m.id),materialPorts(false));
 for(const n of doc.nodes){if(!(exact(n,['id','operation'])||exact(n,['id','operation','locals']))||!idOk(n.id)||!operationValid(n.operation)||!validLocals(n))fail('MAT_GRAPH_NODE');const key=compositionKey(n.id);if(sockets.has(key))fail('MAT_GRAPH_NODE');sockets.set(key,operationPorts(n.operation));}
 for(const n of doc.controls.nodes){const m=materialControlAuthoring(n);if(!m||!exact(n,n.op===MATERIAL_ALIAS_OP?['id','op','inputs','descriptor']:['id','op','inputs'])||!idOk(n.id)||!exact(n.inputs,Object.keys(m.inputs))||Object.values(n.inputs).some(v=>!exact(v,['control'])||!v.control?.local)||sockets.has(compositionKey(n.id)))fail('PCS_CONTROL_NODE');sockets.set(compositionKey(n.id),{inputs:[],outputs:[]});}
 for(const id of generators)sockets.set('generator/'+id,{inputs:[],outputs:[{id:'bundle',type:'B.material'}]});
 if(doc.moduleCalls!==undefined){
  const calls=doc.moduleCalls,records=doc.moduleRevisions,hex=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v),pin=r=>typeof r.entryId==='string'&&r.entryId.startsWith('le_')&&hex(r.entryId.slice(3))&&hex(r.revision);
  if(!Array.isArray(calls)||!calls.length||calls.length>32||!Array.isArray(records)||!records.length||records.length>32)fail('MAT_MODULE_SCHEMA');
  const keys=new Set();for(const r of records){if(!exact(r,['entryId','revision','closure'])||!pin(r)||r.closure?.schema!=='rw.projectLibrary.closure/1'||r.closure.kind!=='materialModule'||r.closure.payloadContract!=='rw.material.module/1'||!Array.isArray(r.closure.objects)||keys.has(modulePin(r)))fail('MAT_MODULE_SCHEMA');keys.add(modulePin(r));}
  const used=new Set();for(const c of calls){if(!exact(c,['id','name','entryId','revision','overrides'])||!idOk(c.id)||typeof c.name!=='string'||!c.name.trim()||[...c.name].length>64||!pin(c)||!keys.has(modulePin(c))||!c.overrides||typeof c.overrides!=='object'||Array.isArray(c.overrides)||sockets.has(moduleKey(c.id))||sockets.has(compositionKey(c.id))||generators.has(c.id)||doc.controls.parameters.some(p=>p.id===c.id))fail('MAT_MODULE_SCHEMA');const ports=materialModuleInterface(doc,c);if(!unique(ports.inputs.map(p=>p.id))||!(ports.outputs.length||ports.uniformOutputs?.length)||!unique([...ports.outputs,...ports.uniformOutputs??[]].map(p=>p.id))||Object.keys(c.overrides).some(id=>!ports.parameters.some(p=>p.id===id)))fail('MAT_MODULE_INTERFACE');used.add(modulePin(c));sockets.set(moduleKey(c.id),ports);}
  if(used.size!==keys.size)fail('MAT_MODULE_SCHEMA');
 }
 const occupied=new Set(),deps=[];for(const e of doc.edges){if(!(exact(e,['from','to'])||exact(e,['from','to','conversion']))||!exact(e.from,['node','port'])||!exact(e.to,['node','port'])||[e.from.node,e.from.port,e.to.node,e.to.port].some(v=>typeof v!=='string'))fail('MAT_GRAPH_EDGE');const a=sockets.get(e.from.node),b=sockets.get(e.to.node),raw=e.from.node.startsWith('generator/')&&a?parseRawPort(e.from.port):null;const at=raw?.type??a?.outputs.find(p=>p.id===e.from.port)?.type,bt=b?.inputs.find(p=>p.id===e.to.port)?.type,key=JSON.stringify([e.to.node,e.to.port]);const valid=validMaterialConnection(at,bt,raw?'generator':null,e.conversion);if(!valid||occupied.has(key))fail('MAT_GRAPH_TYPE');occupied.add(key);deps.push([e.from.node,e.to.node]);}
 validateOpticalProject(project,doc);
 acyclic([...sockets.keys()],deps);
 for(const c of doc.moduleCalls??[])for(const p of sockets.get(moduleKey(c.id)).inputs)if(p.required&&!occupied.has(JSON.stringify([moduleKey(c.id),p.id])))fail('MAT_MODULE_REQUIRED_INPUT');
 {
  // Transport/authoring shape fence only. Native resolver owns PCS validity.
  const targets=new Set();if(doc.controls.parameters.length>128||doc.nodes.length+doc.controls.nodes.length>1024||doc.controls.slots.length>1024)fail('PCS_BUDGET');
  for(const s of doc.controls.slots){if(!exact(s,['target','control'])||!exact(s.target,['nodeId','portId'])||!idOk(s.target.nodeId)||typeof s.target.portId!=='string'||!s.control||typeof s.control!=='object'||!s.control.local)fail('PCS_MATERIAL_SLOT');
   const n=doc.nodes.find(n=>n.id===s.target.nodeId),key=JSON.stringify([compositionKey(s.target.nodeId),s.target.portId]);
   const generator=generators.has(s.target.nodeId)&&/^parameter:[a-zA-Z][a-zA-Z0-9_.-]{0,63}$/.test(s.target.portId);
   const call=doc.moduleCalls?.find(c=>c.id===s.target.nodeId),module=call&&s.target.portId.startsWith('parameter:')&&sockets.get(moduleKey(call.id)).parameters.some(p=>'parameter:'+p.id===s.target.portId);
   if(!(generator||module||n&&materialPcsQuantity(materialControlMetadata(n.operation)[s.target.portId]))||targets.has(key)||occupied.has(key))fail('PCS_MATERIAL_SLOT');targets.add(key);
  }
  const check=ref=>{const call=doc.moduleCalls?.find(c=>c.id===ref?.nodeId);if(call&&ref.kind==='edge'&&!sockets.get(moduleKey(call.id)).uniformOutputs?.some(p=>p.id===ref.portId))fail('MAT_MODULE_INTERFACE');return ref;};
  for(const n of doc.controls.nodes)for(const input of Object.values(n.inputs))mapUniformSource(input.control.source,check);
  for(const s of doc.controls.slots)mapUniformSource(s.control.source,check);
 }
 // A complete assigned closure is structurally required; native admission additionally
 // checks exact field sources, IR route, frame semantics and packet budgets.
 const parents=new Map(doc.edges.map(e=>[JSON.stringify([e.to.node,e.to.port]),e.from]));
 const direct=new Set([...(project.textureDrafts?.bindings??[]),...(project.generatorSources?.connections??[])].map(b=>JSON.stringify([materialKey(b.materialId),b.input])));
 const done=new Set();
 function visit(ep,depth=0){if(depth>64)fail('MAT_GRAPH_EXPANSION_DEPTH');const key=JSON.stringify([ep.node,ep.port]);if(done.has(key))return;const parent=port=>parents.get(JSON.stringify([ep.node,port]));
  if(ep.node.startsWith('material/')){if(ep.port==='bundle'){for(const port of [...SLOT_IDS,...Object.keys(NAMED_SURFACE_INPUTS).map(k=>'property:'+k)])visit({node:ep.node,port},depth+1);}else{const source=parent(ep.port)??(!direct.has(key)?parent('bundle'):null);if(source)visit(source,depth+1);}}
  else if(ep.node.startsWith('module/')){for(const port of sockets.get(ep.node).inputs){const source=parent(port.id);if(source)visit(source,depth+1);}}
  else if(ep.node.startsWith('operator/')){for(const port of sockets.get(ep.node).inputs){const source=parent(port.id);if(source)visit(source,depth+1);else {const n=doc.nodes.find(n=>compositionKey(n.id)===ep.node);if(!n?.locals?.[port.id]&&!materialLocalDefaults(n.operation)[port.id])fail('MAT_GRAPH_INCOMPLETE_NOT_ASSIGNABLE');}}}
  done.add(key);
 }
 for(const a of project.assignments??[])if(isCompositionMaterial(doc,a.materialId))visit({node:materialKey(a.materialId),port:'bundle'});
 for(const b of [...(project.textureDrafts?.bindings??[]),...(project.generatorSources?.connections??[])])if(occupied.has(JSON.stringify([materialKey(b.materialId),b.input])))fail('MAT_GRAPH_DIRECT_BINDING_CONFLICT');
 return structuredClone(doc);
}
export function compositionAssignmentCandidate(project,ids,materialId){
 if(!(isCompositionMaterial(project.materialComposition,materialId)||materialUsesGeneratorControls(project.materialComposition,project.generatorSources,materialId))||!project.userMaterials.some(m=>m.id===materialId)||!Array.isArray(ids)||!ids.length||ids.some(id=>typeof id!=='string'||!id||id.length>256))fail('MAT_GRAPH_ASSIGNMENT_INVALID');
 const next=structuredClone(project),rows=new Map(next.assignments.map(a=>[a.objectId,a.materialId]));for(const id of ids)rows.set(id,materialId);
 if(rows.size>2048)fail('MATERIAL_EDITOR_ASSIGNMENT_LIMIT');next.assignments=[...rows].sort(([a],[b])=>a.localeCompare(b)).map(([objectId,materialId])=>({objectId,materialId}));normalizeComposition(next.materialComposition,next);return next;
}
export function hasAssignedComposition(project){return !!project?.assignments?.some(a=>isCompositionMaterial(project.materialComposition,a.materialId)||materialUsesGeneratorControls(project.materialComposition,project.generatorSources,a.materialId));}
const newId=prefix=>prefix+Array.from(globalThis.crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,'0')).join('');
function pcsEndpoint(doc,ep,output,project){
 if(output&&ep?.node?.startsWith('module/')){const id=ep.node.slice(7),call=doc.moduleCalls?.find(c=>c.id===id),meta=call&&materialModuleInterface(doc,call).uniformOutputs?.find(p=>p.id===ep.port);if(!meta)fail('PCS_ENDPOINT');return {meta,record:null,source:{kind:'edge',nodeId:id,portId:ep.port}};}
 if(!output&&ep?.node?.startsWith('module/')&&ep.port?.startsWith('parameter:')){
  const id=ep.node.slice(7),call=doc.moduleCalls?.find(c=>c.id===id),param=ep.port.slice(10),meta=call&&materialModuleInterface(doc,call).parameters.find(p=>p.id===param);
  if(!meta)fail('PCS_ENDPOINT');let slot=materialPcsSlot(doc,id,ep.port);
  if(!slot){const local=Object.hasOwn(call.overrides,param)?{kind:'literal',value:structuredClone(call.overrides[param])}:{kind:'default'};slot={target:{nodeId:id,portId:ep.port},control:{local}};doc.controls.slots.push(slot);}
  return {meta,record:slot.control};
 }
 if(!output&&ep?.node?.startsWith('generator/')&&/^parameter:[a-zA-Z][a-zA-Z0-9_.-]{0,63}$/.test(ep.port)){
  const id=ep.node.slice(10),instance=project.generatorSources?.instances.find(i=>i.id===id);if(!instance)fail('PCS_ENDPOINT');
  let slot=materialPcsSlot(doc,id,ep.port);if(!slot){const param=ep.port.slice(10),local=Object.hasOwn(instance.overrides,param)?{kind:'literal',value:structuredClone(instance.overrides[param])}:{kind:'default'};slot={target:{nodeId:id,portId:ep.port},control:{local}};doc.controls.slots.push(slot);}
  // Exact descriptor is resolved by Host, never accepted from a UI intent.
  return {meta:null,record:slot.control};
 }
 if(!exact(ep,['node','port'])||typeof ep.node!=='string'||!ep.node.startsWith('operator/')||typeof ep.port!=='string')fail('PCS_ENDPOINT');
 const id=ep.node.slice(9),control=doc.controls.nodes.find(n=>n.id===id);
 if(control){const m=materialControlAuthoring(control),meta=output&&ep.port==='out'?m.output:!output?m.inputs[ep.port]:null;if(!meta)fail('PCS_ENDPOINT');return {meta,record:output?null:control.inputs[ep.port].control,source:output?{kind:'edge',nodeId:id,portId:ep.port}:null};}
 const n=doc.nodes.find(n=>n.id===id),meta=n&&materialControlMetadata(n.operation)[ep.port];
 if(!meta||!materialPcsQuantity(meta)||output&&ep.port!=='value'&&n.operation.operator!=='bundle.uniform@1'||doc.edges.some(e=>e.to.node===ep.node&&e.to.port===ep.port))fail('PCS_ENDPOINT');
 let slot=materialPcsSlot(doc,id,ep.port);if(!slot){slot={target:{nodeId:id,portId:ep.port},control:{local:{kind:'literal',value:structuredClone(materialControlLocal(n,ep.port))}}};doc.controls.slots.push(slot);}
 return {meta,record:slot.control,source:output?{kind:'input',nodeId:id,portId:ep.port}:null};
}
// Host derives fresh IDs and layout; semantics are copied only by native PCS.
export function materialCopyIntent(project,action,{allocateId=newId}={}){
 const doc=normalizeComposition(project.materialComposition??emptyComposition(),project),nodeIds={},generatorIds={},placements=[],keys=new Set();
 const unique=Object.hasOwn(action,'uniqueMaterialId');
 if(!exact(action,unique?['kind','selection','uniqueMaterialId']:['kind','selection'])||action.kind!=='copySelection'||!Array.isArray(action.selection)||!action.selection.length||action.selection.length>1024)fail('PCS_COPY_INVALID');
 for(const row of action.selection){
  if(!exact(row,['key','position'])||typeof row.key!=='string'||keys.has(row.key)||!vec(row.position,2,v=>inRange(v,-1000000,1000000)))fail('PCS_COPY_INVALID');keys.add(row.key);
  const generator=row.key.startsWith('generator/'),id=row.key.slice(generator?10:9);
  if(generator?!project.generatorSources?.instances.some(n=>n.id===id):!row.key.startsWith('operator/')||![...doc.nodes,...doc.controls.nodes].some(n=>n.id===id))fail('PCS_COPY_INVALID');
  const fresh=allocateId(generator?'gi_':'node_');if(!idOk(fresh)||generator&&!/^gi_[a-f0-9]{32}$/.test(fresh))fail('PCS_COPY_INVALID');
  (generator?generatorIds:nodeIds)[id]=fresh;placements.push({key:generator?'generator/'+fresh:compositionKey(fresh),position:row.position});
 }
 const ids=[...Object.values(nodeIds),...Object.values(generatorIds)];if(new Set(ids).size!==ids.length||ids.some(id=>[...doc.nodes,...doc.controls.nodes,...doc.controls.parameters,...project.generatorSources?.instances??[]].some(n=>n.id===id)))fail('PCS_COPY_INVALID');
 if(unique&&(Object.keys(generatorIds).length!==1||Object.keys(nodeIds).length||!project.userMaterials.some(m=>m.id===action.uniqueMaterialId)))fail('PCS_COPY_INVALID');
 return {command:{kind:'copySelection',nodeIds,generatorIds,...(unique?{uniqueMaterialId:action.uniqueMaterialId}:{})},placements};
}
// Clipboard contains an immutable authored snapshot, not evaluated values.
// This helper projects only the selected typed identity positions for the
// receipt fence. Native PCS independently admits and remaps the actual paste.
function clipboardProjection(source,nodeIds,parameterIds,sourceGenerators=undefined){
 if(!isMaterialPcs(source)||!Array.isArray(source.nodes)||!Array.isArray(source.edges)||!Array.isArray(source.controls?.nodes)||!Array.isArray(source.controls?.slots)||!Array.isArray(source.controls?.parameters))fail('PCS_PASTE_INVALID');
 const picked=id=>Object.hasOwn(nodeIds,id),used=new Set();
 const mapped=(map,id)=>{if(!Object.hasOwn(map,id))fail('PCS_PASTE_EXTERNAL_REFERENCE');return map[id];};
 const ref=r=>{if(r.kind==='param'){used.add(r.paramId);return {...r,paramId:mapped(parameterIds,r.paramId)};}if(r.kind==='edge'||r.kind==='input')return {...r,nodeId:mapped(nodeIds,r.nodeId)};fail('PCS_PASTE_INVALID');};
 const rewrite=r=>r.kind==='expr'?{...r,refs:Object.fromEntries(Object.entries(r.refs).map(([k,v])=>[k,ref(v)]))}:r.kind==='components'?{...r,items:Object.fromEntries(Object.entries(r.items).map(([k,v])=>[k,rewrite(v)]))}:ref(r);
 const control=c=>c.source?{...c,source:rewrite(c.source)}:c;
 const cloneRow=r=>({...structuredClone(r),id:nodeIds[r.id]});
 const nodes=source.nodes.filter(n=>picked(n.id)).map(cloneRow),uniform=source.controls.nodes.filter(n=>picked(n.id)).map(n=>({...cloneRow(n),inputs:Object.fromEntries(Object.entries(n.inputs).map(([k,v])=>[k,{control:control(v.control)}]))}));
 const slots=source.controls.slots.filter(r=>picked(r.target.nodeId)).map(r=>({...r,target:{...r.target,nodeId:nodeIds[r.target.nodeId]},control:control(r.control)}));
 const calls=(source.moduleCalls??[]).filter(n=>picked(n.id)).map(cloneRow);
 const generators=sourceGenerators?normalizeGeneratorSources(sourceGenerators,new Set()):emptyGeneratorSources();
 if(generators.connections.length||sourceGenerators&&!generators.instances.length||generators.instances.some(i=>!picked(i.id)||!/^gi_[a-f0-9]{32}$/.test(nodeIds[i.id])))fail('PCS_PASTE_INVALID');
 if(nodes.length+uniform.length+calls.length+generators.instances.length!==Object.keys(nodeIds).length)fail('PCS_PASTE_INVALID');
 const parameters=source.controls.parameters.filter(r=>used.has(r.id)).map(r=>({...r,id:mapped(parameterIds,r.id)}));
 if(parameters.length!==used.size||used.size!==Object.keys(parameterIds).length)fail('PCS_PASTE_INVALID');
 const inside=ep=>typeof ep.node==='string'&&(ep.node.startsWith('operator/')&&picked(ep.node.slice(9))||ep.node.startsWith('module/')&&picked(ep.node.slice(7))||ep.node.startsWith('generator/')&&generators.instances.some(i=>i.id===ep.node.slice(10)));
 const endpoint=ep=>{if(!inside(ep))fail('PCS_PASTE_EXTERNAL_REFERENCE');const slash=ep.node.indexOf('/');return {...ep,node:ep.node.slice(0,slash+1)+nodeIds[ep.node.slice(slash+1)]};};
 const edges=source.edges.filter(e=>inside(e.to)).map(e=>({...e,from:endpoint(e.from),to:endpoint(e.to)}));
 const records=(source.moduleRevisions??[]).filter(r=>calls.some(c=>modulePin(c)===modulePin(r)));
 return {nodes,edges,controls:{nodes:uniform,slots,parameters},calls,records,generators:generators.instances.map(cloneRow)};
}
export function materialPasteIntent(project,action,{allocateId=newId}={}){
 if(!exact(action,['kind','sourceDocument','selection',...(action?.sourceGeneratorSources!==undefined?['sourceGeneratorSources']:[])])||action.kind!=='pasteSelection'||!isMaterialPcs(action.sourceDocument)||!Array.isArray(action.selection)||!action.selection.length||action.selection.length>256)fail('PCS_PASTE_INVALID');
 const source=action.sourceDocument;if(!Array.isArray(source.nodes)||!Array.isArray(source.edges)||!Array.isArray(source.controls?.nodes)||!Array.isArray(source.controls?.slots)||!Array.isArray(source.controls?.parameters)||new TextEncoder().encode(JSON.stringify(source)).length>512*1024)fail('PCS_PASTE_INVALID');
 const sourceGenerators=action.sourceGeneratorSources===undefined?undefined:normalizeGeneratorSources(action.sourceGeneratorSources,new Set());
 if(sourceGenerators&&(sourceGenerators.connections.length||!sourceGenerators.instances.length||new TextEncoder().encode(JSON.stringify(sourceGenerators)).length>512*1024))fail('PCS_PASTE_INVALID');
 const doc=normalizeComposition(project.materialComposition??emptyComposition(),project),nodeIds=Object.create(null),parameterIds=Object.create(null),placements=[],occupied=new Set([...doc.nodes,...doc.controls.nodes,...doc.controls.parameters,...doc.moduleCalls??[],...project.generatorSources?.instances??[]].map(n=>n.id));
 for(const r of [...source.nodes,...source.controls.nodes,...source.controls.parameters,...source.moduleCalls??[],...sourceGenerators?.instances??[]])occupied.add(r.id);
 const fresh=prefix=>{const id=allocateId(prefix);if(!idOk(id)||occupied.has(id))fail('PCS_PASTE_INVALID');occupied.add(id);return id;};
 for(const row of action.selection){if(!exact(row,['key','position'])||typeof row.key!=='string'||!vec(row.position,2,v=>inRange(v,-1000000,1000000)))fail('PCS_PASTE_INVALID');
  const module=row.key.startsWith('module/'),generator=row.key.startsWith('generator/'),id=row.key.slice(module?7:generator?10:9);
  if(Object.hasOwn(nodeIds,id)||(generator?!sourceGenerators?.instances.some(n=>n.id===id):module?!source.moduleCalls?.some(n=>n.id===id):!row.key.startsWith('operator/')||![...source.nodes,...source.controls.nodes].some(n=>n.id===id)))fail('PCS_PASTE_INVALID');
  const next=fresh(generator?'gi_':module?'mc_':'node_');nodeIds[id]=next;placements.push({key:generator?'generator/'+next:module?moduleKey(next):compositionKey(next),position:row.position});
 }
 const visit=r=>{if(!r)return;if(r.kind==='param'){if(!Object.hasOwn(parameterIds,r.paramId))parameterIds[r.paramId]=fresh('param_');}else if(r.kind==='expr')Object.values(r.refs).forEach(visit);else if(r.kind==='components')Object.values(r.items).forEach(visit);};
 for(const n of source.controls.nodes.filter(n=>Object.hasOwn(nodeIds,n.id)))for(const v of Object.values(n.inputs))visit(v.control.source);
 for(const s of source.controls.slots.filter(s=>Object.hasOwn(nodeIds,s.target.nodeId)))visit(s.control.source);
 clipboardProjection(source,nodeIds,parameterIds,sourceGenerators);
 return {command:{kind:'pasteSelection',sourceDocument:structuredClone(source),nodeIds,parameterIds,...(sourceGenerators?{sourceGeneratorSources:sourceGenerators}:{})},placements};
}
export function buildCompositionCandidate(project,action,{allocateId=newId}={}){
 const next=structuredClone(project),doc=normalizeComposition(next.materialComposition??emptyComposition(),next),placements=[];let createdNode=null;
 // A connected insert is one candidate, one Host admission and one history entry.
 // The two structural steps are never published independently. Native PCS admission
 // completes and validates the single /4 candidate before commit.
 if(action.kind==='insertPcsConnected'){
  if(!exact(action,['kind','operation','position','direction','origin','port'])||!['in','out'].includes(action.direction)||!exact(action.origin,['node','port'])||typeof action.port!=='string')fail('PCS_INSERT_CONNECTION');
  const operation=action.operation;
  const inserted=buildCompositionCandidate(project,materialControlAuthoring(operation?.operator)?{kind:'insertControl',op:operation.operator,position:action.position}:{kind:'insert',operation,position:action.position},{allocateId});
  const added={node:compositionKey(inserted.nodeId),port:action.port};
  const linked=buildCompositionCandidate(inserted.project,{kind:'connectControl',from:action.direction==='in'?added:action.origin,to:action.direction==='in'?action.origin:added},{allocateId});
  return {project:linked.project,nodeId:inserted.nodeId,placements:inserted.placements};
 }
 if(action.kind==='insertConnected'){
  if(!exact(action,['kind','operation','position','direction','origin','port','conversion'])||!['in','out'].includes(action.direction)||!exact(action.origin,['node','port'])||typeof action.origin.node!=='string'||typeof action.origin.port!=='string'||typeof action.port!=='string'||!(action.conversion===null||typeof action.conversion==='object'&&action.conversion!==null&&!Array.isArray(action.conversion)))fail('MAT_GRAPH_INSERT_CONNECTION');
  const inserted=buildCompositionCandidate(project,{kind:'insert',operation:action.operation,position:action.position},{allocateId});
  const added={node:compositionKey(inserted.nodeId),port:action.port};
  if(action.origin.node===added.node)fail('MAT_GRAPH_INSERT_CONNECTION');
  const edge={from:action.direction==='in'?added:action.origin,to:action.direction==='in'?action.origin:added,...(action.conversion===null?{}:{conversion:action.conversion})};
  const linked=buildCompositionCandidate(inserted.project,{kind:'connect',edge,replace:true},{allocateId});
  return {project:linked.project,nodeId:inserted.nodeId,placements:inserted.placements};
 }
 if(action.kind==='insertControl'){
  if(!exact(action,['kind','op','position'])||!materialControlAuthoring(action.op)||!vec(action.position,2,v=>inRange(v,-1000000,1000000)))fail('PCS_CONTROL_INSERT');
  const id=allocateId('node_');doc.controls.nodes.push(newControlNode(id,action.op));createdNode=id;placements.push({key:compositionKey(id),position:action.position});
 }else if(action.kind==='connectControl'){
  if(!exact(action,['kind','from','to'])||action.from?.node===action.to?.node)fail('PCS_CONNECTION');
  const a=pcsEndpoint(doc,action.from,true,next),b=pcsEndpoint(doc,action.to,false,next);
  if(b.meta&&(materialPcsType(a.meta)!==materialPcsType(b.meta)||materialPcsQuantity(a.meta)!==materialPcsQuantity(b.meta)))fail('PCS_QUANTITY_MISMATCH');
  b.record.source=a.source;
 }else if(action.kind==='deleteControl'){
  if(!exact(action,['kind','node'])||!doc.controls.nodes.some(n=>n.id===action.node))fail('PCS_CONTROL_NODE');
  // Native admission rejects any surviving reference. Never silently remove a source.
  doc.controls.nodes=doc.controls.nodes.filter(n=>n.id!==action.node);
 }else if(action.kind==='insert'){
  if(!exact(action,['kind','operation','position'])||!operationValid(action.operation)||!vec(action.position,2,v=>inRange(v,-1000000,1000000)))fail('MAT_GRAPH_INSERT');
  const node={id:allocateId('node_'),operation:structuredClone(action.operation)};const locals=materialLocalDefaults(node.operation);if(Object.keys(locals).length)node.locals=locals;doc.nodes.push(node);createdNode=node.id;placements.push({key:compositionKey(node.id),position:action.position});
 }else if(action.kind==='setOperation'){
  if(!exact(action,['kind','node','operation'])||!operationValid(action.operation))fail('MAT_GRAPH_EDIT');const n=doc.nodes.find(n=>n.id===action.node);if(!n||n.operation.operator!==action.operation.operator)fail('MAT_GRAPH_EDIT');if(n.operation.operator==='bundle.physicalRange@1'&&n.operation.semantic!==action.operation.semantic){const targets=doc.controls.slots.filter(s=>s.target.nodeId===n.id&&['start','end'].includes(s.target.portId));if(targets.some(s=>s.control.source)||rangeEndpointReferenced(doc.controls,n.id))fail('PCS_DISCONNECT_FIRST');doc.controls.slots=doc.controls.slots.filter(s=>!targets.includes(s));}for(const port of Object.keys(materialControlMetadata(n.operation)))if(materialPcsSlot(doc,n.id,port)&&(n.operation.operator==='bundle.uniform@1'?Object.hasOwn(action.operation.properties,port)&&JSON.stringify(n.operation.properties[port])!==JSON.stringify(action.operation.properties[port]):Object.hasOwn(n.operation,port)&&JSON.stringify(n.operation[port])!==JSON.stringify(action.operation[port])))fail('PCS_NATIVE_EDIT_REQUIRED');n.operation=structuredClone(action.operation);const allowed=materialLocalDefaults(n.operation);n.locals=Object.fromEntries(Object.entries(allowed).map(([k,v])=>{const local=materialPcsSlot(doc,n.id,k)?.control.local;return [k,n.locals?.[k]?.type===v.type?n.locals[k]:local?.kind==='literal'?{type:v.type,value:structuredClone(local.value)}:v];}));if(!Object.keys(n.locals).length)delete n.locals;
 }else if(action.kind==='setLocal'){
  if(!exact(action,['kind','node','port','value']))fail('MAT_GRAPH_LOCAL');if(materialPcsSlot(doc,action.node,action.port))fail('PCS_NATIVE_EDIT_REQUIRED');const n=doc.nodes.find(n=>n.id===action.node),type=n&&materialLocalDefaults(n.operation)[action.port]?.type;if(!type||!validValue(type,action.value))fail('MAT_GRAPH_LOCAL');n.locals={...n.locals,[action.port]:{type,value:structuredClone(action.value)}};
 }else if(action.kind==='connect'){
  if(!exact(action,['kind','edge','replace'])||typeof action.replace!=='boolean'||!(exact(action.edge,['from','to'])||exact(action.edge,['from','to','conversion']))||!exact(action.edge.from,['node','port'])||!exact(action.edge.to,['node','port']))fail('MAT_GRAPH_EDGE');const same=e=>e.to.node===action.edge.to.node&&e.to.port===action.edge.to.port;const target=action.edge.to,materialId=target.node.startsWith('material/')?target.node.slice(9):null;
  const sameBinding=b=>materialId!==null&&b.materialId===materialId&&b.input===target.port;
  const occupied=doc.edges.some(same)||next.generatorSources?.connections.some(sameBinding)||next.textureDrafts?.bindings.some(sameBinding);
  if(!action.replace&&occupied)fail('MAT_GRAPH_EDGE_OCCUPIED');
  if(next.generatorSources)next.generatorSources.connections=next.generatorSources.connections.filter(b=>!sameBinding(b));
  if(next.textureDrafts)next.textureDrafts.bindings=next.textureDrafts.bindings.filter(b=>!sameBinding(b));
  doc.edges=doc.edges.filter(e=>!same(e));doc.edges.push(structuredClone(action.edge));
 }else if(action.kind==='setConversionChannel'){
  if(!exact(action,['kind','edge','channel'])||!exact(action.edge,['from','to'])||!exact(action.edge.from,['node','port'])||!exact(action.edge.to,['node','port']))fail('MAT_GRAPH_EDGE');
  const e=doc.edges.find(e=>e.from.node===action.edge.from.node&&e.from.port===action.edge.from.port&&e.to.node===action.edge.to.node&&e.to.port===action.edge.to.port);
  if(!e||!materialConversionChannels(e.conversion).includes(action.channel))fail('MAT_GRAPH_CONVERSION');e.conversion={...e.conversion,channel:action.channel};
 }else if(action.kind==='disconnect'){
  if(!exact(action,['kind','edge']))fail('MAT_GRAPH_EDGE');const index=doc.edges.findIndex(e=>e.from.node===action.edge.from.node&&e.from.port===action.edge.from.port&&e.to.node===action.edge.to.node&&e.to.port===action.edge.to.port);if(index<0)fail('MAT_GRAPH_EDGE');doc.edges.splice(index,1);
 }else if(action.kind==='delete'){
  if(!exact(action,['kind','node'])||!doc.nodes.some(n=>n.id===action.node))fail('MAT_GRAPH_NODE');const key=compositionKey(action.node);doc.nodes=doc.nodes.filter(n=>n.id!==action.node);doc.edges=doc.edges.filter(e=>e.from.node!==key&&e.to.node!==key);
 }else fail('MAT_GRAPH_ACTION');
 {
  // An ordinary structural edit may retire an unused local declaration. Never
  // remove an active source implicitly: require a deliberate PCS disconnect.
  doc.controls.slots=doc.controls.slots.filter(s=>{if(s.target.portId.startsWith('parameter:'))return true;const n=doc.nodes.find(n=>n.id===s.target.nodeId),meta=n&&materialControlMetadata(n.operation)[s.target.portId],keep=materialPcsQuantity(meta)&&!doc.edges.some(e=>e.to.node===compositionKey(s.target.nodeId)&&e.to.port===s.target.portId);if(!keep&&s.control.source)fail('PCS_DISCONNECT_FIRST');if(!keep&&meta&&s.control.local.kind==='literal'){n.locals={...n.locals,[s.target.portId]:{type:meta.type,value:structuredClone(s.control.local.value)}};}return !!keep;});
 }
 const checked=normalizeComposition(doc,next);if(hasComposition(checked))next.materialComposition=checked;else delete next.materialComposition;return {project:next,nodeId:createdNode,placements};
}
export function removeCompositionMaterial(doc,id){const key=materialKey(id);if(doc.edges.some(e=>e.from.node===key))fail('MAT_GRAPH_MATERIAL_REFERENCED');return {...structuredClone(doc),edges:doc.edges.filter(e=>e.to.node!==key)};}
export function duplicateCompositionMaterial(doc,source,id){const next=structuredClone(doc);for(const e of doc.edges.filter(e=>e.to.node===materialKey(source)))next.edges.push({...structuredClone(e),to:{node:materialKey(id),port:e.to.port}});return next;}
export function fieldKindForOutput(o){if(!o)return null;if(o.semantic==='mask'&&['data8.r','data16.r'].includes(o.encoding))return 'F.mask';if(['baseColor','color','emissionColor'].includes(o.semantic)&&o.encoding==='srgb8.rgb')return 'F.color3';if(['roughness','metalness','coat','ao','data'].includes(o.semantic)&&['data8.r','data16.r'].includes(o.encoding))return 'F.float';if(o.semantic==='normalTS'&&o.encoding==='normal8.rgb')return 'F.normalTS';return null;}

/** Apply direct-source edits to the same project candidate. A direct channel
 * replacement owns exactly that slot, never the source asset or other wires. */
export function compositionAfterDirectEdit(project,sources,drafts,action){
 const next=structuredClone(project);next.generatorSources=structuredClone(sources);next.textureDrafts=structuredClone(drafts);
 const doc=next.materialComposition;if(!doc)return next;
 const slots=new Set();if(action.kind==='connectGenerator'&&action.mode==='replaceMatching')for(const link of action.links)slots.add(JSON.stringify([materialKey(action.materialId),link.input]));
 if(action.kind==='graphConnectTexture')slots.add(JSON.stringify([materialKey(action.materialId),action.input]));
 const removed=action.kind==='removeGenerator'?new Set([action.instanceId]):action.kind==='removeUnusedGenerators'?new Set(action.instanceIds):new Set();
 const references=e=>e.from.node.startsWith('generator/')&&removed.has(e.from.node.slice(10));
 if(doc.edges.some(references)&&(action.kind!=='removeGenerator'||!action.disconnect))fail('MG_GENERATOR_IN_USE');
 doc.edges=doc.edges.filter(e=>!slots.has(JSON.stringify([e.to.node,e.to.port]))&&!references(e));
 if(hasComposition(doc))normalizeComposition(doc,next);else delete next.materialComposition;
 return next;
}

/** Exact native receipt transport. No JS PCS computation. Host owns stale CAS. */
export async function materialPcsTransaction(invoke,project,action){
 const documentJson=JSON.stringify(project.materialComposition);
 const sha=async raw=>Array.from(new Uint8Array(await globalThis.crypto.subtle.digest('SHA-256',new TextEncoder().encode(raw))),x=>x.toString(16).padStart(2,'0')).join('');
 const expectedSha256=await sha(documentJson);
 const receipt=await invoke('rw_material_composition_pcs_transaction',{project,documentJson,expectedSha256,action});
 if(receipt?.schema!=='rw.materialComposition.pcsReceipt/1'||receipt.beforeSha256!==expectedSha256||typeof receipt.documentJson!=='string'||receipt.afterSha256!==await sha(receipt.documentJson)||!Array.isArray(receipt.retainedReferences)||receipt.retainedReferences.some(s=>typeof s!=='string'))fail('PCS_EDIT_RECEIPT');
 const doc=JSON.parse(receipt.documentJson);if(!isMaterialPcs(doc))fail('PCS_EDIT_RECEIPT');
 const joint=receipt.generatorSourcesJson!==undefined||receipt.generatorSourcesSha256!==undefined;let sources=project.generatorSources;
 const localEdit=action.kind==='edit'&&action.command?.kind==='setLocal'&&action.command.portId?.startsWith('parameter:')&&!project.materialComposition?.moduleCalls?.some(c=>c.id===action.command.nodeId);
 const copies=action.kind==='edit'&&action.command?.kind==='copySelection'?Object.entries(action.command.generatorIds??{}).sort(([a],[b])=>a<b?-1:a>b?1:0):[];
 const canonical=v=>Array.isArray(v)?v.map(canonical):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().filter(k=>!(k==='mappingOrigin'&&v[k]==='centered')).map(k=>[k,canonical(v[k])])):v;
 const equal=(a,b)=>JSON.stringify(canonical(a))===JSON.stringify(canonical(b));
 let expected=project.generatorSources;
 if(localEdit){expected=structuredClone(project.generatorSources);const i=expected?.instances.find(i=>i.id===action.command.nodeId),id=action.command.portId.slice(10);
  if(!i)fail('PCS_EDIT_RECEIPT');if(action.command.local.kind==='default')delete i.overrides[id];else i.overrides[id]=structuredClone(action.command.local.value);
 }
 if(copies.length){expected=structuredClone(project.generatorSources);if(!expected)fail('PCS_EDIT_RECEIPT');
  for(const [old,id] of copies){const i=expected.instances.find(i=>i.id===old);if(!i||expected.instances.some(i=>i.id===id))fail('PCS_EDIT_RECEIPT');expected.instances.push({...structuredClone(i),id,name:[...i.name].slice(0,155).join('')+' copy'});}
  if(action.command.uniqueMaterialId!==undefined){const [old,id]=copies[0];expected.connections=expected.connections.map(c=>c.instanceId===old&&c.materialId===action.command.uniqueMaterialId?{...c,instanceId:id}:c);}
 }
 const pasted=action.kind==='edit'&&action.command?.kind==='pasteSelection'?clipboardProjection(action.command.sourceDocument,action.command.nodeIds,action.command.parameterIds,action.command.sourceGeneratorSources):null;
 if(pasted?.generators.length){expected=structuredClone(project.generatorSources??emptyGeneratorSources());for(const i of pasted.generators){if(expected.instances.some(g=>g.id===i.id))fail('PCS_EDIT_RECEIPT');expected.instances.push(i);}if(!joint)fail('PCS_EDIT_RECEIPT');}
 const expanding=action.kind==='moduleEdit'&&action.command?.kind==='expand';
 let expandedChild;
 if(expanding){const before=project.materialComposition,c=action.command,prior=before.moduleCalls?.find(r=>r.id===c.callId),payload=prior&&before.moduleRevisions?.find(r=>modulePin(r)===modulePin(prior))?.closure?.payload,graph=payload?.graph;
  if(!graph)fail('PCS_EDIT_RECEIPT');expandedChild=await moduleExpandIdentity(graph,sha,0,payload.uniformOutputs??[]);
  if(expandedChild.generators.length){expected=structuredClone(project.generatorSources??emptyGeneratorSources());for(const i of expandedChild.generators){const id=await expandedGeneratorId(sha,c.callId,i.id);if(expected.instances.some(g=>g.id===id))fail('PCS_EDIT_RECEIPT');expected.instances.push({...i,id});}}
  if(joint!==!!expandedChild.generators.length)fail('PCS_EDIT_RECEIPT');
 }
 const extracting=action.kind==='moduleEdit'&&action.command?.kind==='extract';
 const extracted=extracting?(project.generatorSources?.instances??[]).filter(i=>action.command.selection.includes(i.id)):[];
 if(extracted.length){expected=structuredClone(project.generatorSources);const ids=new Set(extracted.map(i=>i.id));if(expected.connections.some(c=>ids.has(c.instanceId)))fail('PCS_EDIT_RECEIPT');expected.instances=expected.instances.filter(i=>!ids.has(i.id));if(!joint)fail('PCS_EDIT_RECEIPT');}
 if(joint){
  if(!(localEdit||copies.length||pasted?.generators.length||expanding||extracted.length)||typeof receipt.generatorSourcesJson!=='string'||receipt.generatorSourcesSha256!==await sha(receipt.generatorSourcesJson))fail('PCS_EDIT_RECEIPT');
  sources=normalizeGeneratorSources(JSON.parse(receipt.generatorSourcesJson),new Set(project.userMaterials.map(m=>m.id)),project.textureDrafts?.bindings??[]);
 }
 if(!equal(sources,expected))fail('PCS_EDIT_RECEIPT');
 const checked=normalizeComposition(doc,{...project,generatorSources:sources});
 const command=action.kind==='edit'?action.command:null,priorCall=project.materialComposition?.moduleCalls?.find(c=>c.id===command?.nodeId);
 if(priorCall&&command.portId?.startsWith('parameter:')){
  const before=project.materialComposition,port=command.portId,param=port.slice(10),calls=structuredClone(before.moduleCalls),call=calls.find(c=>c.id===priorCall.id);
  const slots=structuredClone(before.controls.slots);let slot=slots.find(s=>s.target.nodeId===call.id&&s.target.portId===port);
  if(!slot){slot={target:{nodeId:call.id,portId:port},control:{local:Object.hasOwn(call.overrides,param)?{kind:'literal',value:call.overrides[param]}:{kind:'default'}}};slots.push(slot);}
  if(command.kind==='setLocal'){slot.control.local=command.local;if(command.local.kind==='default')delete call.overrides[param];else call.overrides[param]=command.local.value;}
  else if(command.kind==='replaceSource')slot.control.source=command.source;
  else if(command.kind==='disconnect'){if(command.component===undefined)delete slot.control.source;else{delete slot.control.source.items[command.component];if(!Object.keys(slot.control.source.items).length)delete slot.control.source;}}
  else if(command.kind==='exposeParameter')slot.control.source={kind:'param',paramId:command.paramId};else fail('PCS_EDIT_RECEIPT');
  const parameters=checked.controls.parameters,originalParameters=before.controls.parameters;
  if(command.kind==='exposeParameter'){if(parameters.length!==originalParameters.length+1||!equal(parameters.slice(0,-1),originalParameters)||parameters.at(-1).id!==command.paramId)fail('PCS_EDIT_RECEIPT');}
  else if(!equal(parameters,originalParameters))fail('PCS_EDIT_RECEIPT');
  if(!equal(calls,checked.moduleCalls)||!equal(slots,checked.controls.slots)||!equal(before.moduleRevisions,checked.moduleRevisions)||!equal(before.nodes,checked.nodes)||!equal(before.edges,checked.edges)||!equal(before.controls.nodes,checked.controls.nodes))fail('PCS_EDIT_RECEIPT');
 }
 if(action.kind==='edit'&&action.command?.kind==='pasteSelection'){
  const before=project.materialComposition,p=pasted;
  const records=[...before.moduleRevisions??[]];for(const r of p.records){const existing=records.find(x=>modulePin(x)===modulePin(r));if(existing&&!equal(existing,r))fail('PCS_EDIT_RECEIPT');if(!existing)records.push(r);}
  if(!equal(checked.nodes,[...before.nodes,...p.nodes])||!equal(checked.edges,[...before.edges,...p.edges])||!equal(checked.controls.nodes,[...before.controls.nodes,...p.controls.nodes])||!equal(checked.controls.slots,[...before.controls.slots,...p.controls.slots])||!equal(checked.controls.parameters,[...before.controls.parameters,...p.controls.parameters])||!equal(checked.moduleCalls??[],[...before.moduleCalls??[],...p.calls])||!equal(checked.moduleRevisions??[],records)||receipt.retainedReferences.length)fail('PCS_EDIT_RECEIPT');
 }
 if(action.kind==='moduleEdit'){
  const before=project.materialComposition,c=action.command,old=before.moduleCalls??[],rows=checked.moduleCalls??[];
  if(c.kind==='extract'){
   const record=checked.moduleRevisions?.find(r=>modulePin(r)===modulePin(c.call)),payload=record?.closure?.payload,child=payload?.graph;
   if(!child||!equal(child.generatorSources,extracted.length?{...emptyGeneratorSources(),instances:extracted}:undefined)||!equal(c.call.overrides,{}))fail('PCS_EDIT_RECEIPT');
   validateGeneratorDescriptorRows(child);
   const selected=new Set(c.selection),picked=r=>selected.has(r.id),remaining=r=>!picked(r),params=new Set(child.controls.parameters.map(r=>r.id)),slot=s=>selected.has(s.target.nodeId);
   const captured=old.filter(picked),retained=old.filter(remaining),pinsFor=(calls,records)=>(records??[]).filter(r=>calls.some(c=>modulePin(c)===modulePin(r)));
   const kept=pinsFor(retained,before.moduleRevisions),newRecords=kept.some(r=>modulePin(r)===modulePin(record))?kept:[...kept,record];
   if(!equal(rows,[...retained,c.call])||!equal(child.moduleCalls??[],captured)||!equal(child.moduleRevisions??[],pinsFor(captured,before.moduleRevisions))||!equal(checked.moduleRevisions,newRecords))fail('PCS_EDIT_RECEIPT');
   // Only typed reference positions are visited. The native engine proves
   // alias equivalence; this fence verifies exact authored rows and sources.
   const outside=new Set(),insideParams=new Set(),cuts=[];
   const visit=(source,into,nodes)=>{if(!source)return;if(source.kind==='param')into.add(source.paramId);else if(source.kind==='edge'||source.kind==='input')nodes?.add(source.nodeId);else if(source.kind==='expr')for(const ref of Object.values(source.refs))visit(ref,into,nodes);else if(source.kind==='components')for(const ref of Object.values(source.items))visit(ref,into,nodes);};
   // Reconstruct only the authored boundary, not the value of the source.
   // The native resolver owns expression/quantity admission and parity.
   const externalMeta=ref=>{
    const node=before.controls.nodes.find(n=>n.id===ref.nodeId),op=before.nodes.find(n=>n.id===ref.nodeId),call=old.find(n=>n.id===ref.nodeId);let meta;
    if(node){const authoring=materialControlAuthoring(node);meta=ref.kind==='edge'&&ref.portId==='out'?{...authoring?.output,default:authoring?.inputs.value?.default??0,...(authoring?.inputs.value??{})}:ref.kind==='input'?authoring?.inputs[ref.portId]:undefined;}
    else if(ref.kind==='edge'&&call){meta=materialModuleInterface(before,call).uniformOutputs?.find(p=>p.id===ref.portId);}
    else if(ref.kind==='input'){if(!before.controls.slots.some(s=>s.target.nodeId===ref.nodeId&&s.target.portId===ref.portId))fail('PCS_EDIT_RECEIPT');meta=op?materialControlMetadata(op.operation)[ref.portId]:call?materialModuleInterface(before,call).parameters.find(p=>'parameter:'+p.id===ref.portId):generatorDescriptor(child,ref.nodeId,ref.portId);}
    if(!meta)fail('PCS_EDIT_RECEIPT');
    if(ref.component===undefined)return meta;
    const type=materialPcsType(meta),i=componentsFor(type).indexOf(ref.component);if(i<0)fail('PCS_EDIT_RECEIPT');
    const part=v=>Array.isArray(v)?v[i]??undefined:v;
    return {type:type==='U.ivec2'?'U.int':'U.float',quantity:componentType(type,materialPcsQuantity(meta),ref.component).quantity,default:part(meta.default),min:part(meta.min),max:part(meta.max)};
   };
   const cutControl=async(node,port,control,meta)=>{
    const refs=new Set(),parameters=new Set();visit(control.source,parameters,refs);
    if(![...refs].some(id=>!selected.has(id))){parameters.forEach(id=>insideParams.add(id));return;}
    const add=async(path,reference,descriptor,value)=>{
     const suffix=path.length?'\0'+path.join('\0'):'';
     const id='m_'+(await sha('rw.material.module/1\0uniformCut\0input\0'+node+'\0'+port+suffix)).slice(0,62);
     const type=materialPcsType(descriptor),quantity=materialPcsQuantity(descriptor);
     if(!type||!quantity||value===undefined)fail('PCS_EDIT_RECEIPT');
     const unit=materialPcsUnit(quantity,type);
     const count=componentsFor(type).length,bound=v=>count&&typeof v==='number'?Array(count).fill(v):v;
     const declaration={id,type,quantity,visibility:'public',default:structuredClone(value),...(unit?{unit}:{}),...(descriptor.min!==undefined?{min:bound(descriptor.min)}:{}),...(descriptor.max!==undefined?{max:bound(descriptor.max)}:{})};
     cuts.push({node,port,path,declaration,alias:{target:{nodeId:c.call.id,portId:'parameter:'+id},control:{local:{kind:'default'},source:structuredClone(reference)}}});
     let parent=control,key='source';for(const part of path){parent=parent[key];key=part;}parent[key]={kind:'param',paramId:id};
    };
    if(![...refs].some(id=>selected.has(id))){
     if(!meta)fail('PCS_EDIT_RECEIPT');parameters.forEach(id=>outside.add(id));
     await add([],control.source,meta,control.local.kind==='literal'?control.local.value:meta.default);return;
    }
    parameters.forEach(id=>insideParams.add(id));
    const leaves=async(ref,path)=>{
     if(ref.kind==='edge'||ref.kind==='input'){if(!selected.has(ref.nodeId)){const d=externalMeta(ref);await add(path,ref,d,d.default);}}
     else if(ref.kind==='expr'||ref.kind==='components'){const key=ref.kind==='expr'?'refs':'items';for(const [id,child] of Object.entries(ref[key]))await leaves(child,[...path,key,id]);}
    };
    await leaves(control.source,[]);
   };
   const expectedNodes=structuredClone(before.controls.nodes.filter(picked)),expectedSlots=structuredClone(before.controls.slots.filter(slot));
   const exported=new Map(),exportKey=r=>JSON.stringify([r.kind,r.nodeId,r.portId]);
   const addExport=async ref=>{const key=exportKey(ref);if(exported.has(key))return;const reference={kind:ref.kind,nodeId:ref.nodeId,portId:ref.portId};
    if(!['edge','input'].includes(reference.kind))fail('PCS_EDIT_RECEIPT');
    if(reference.kind==='input'&&old.some(c=>c.id===reference.nodeId))externalMeta(reference);
    const id='m_'+(await sha('rw.material.module/1\0uniformCut\0output\0'+reference.kind+'\0'+reference.nodeId+'\0'+reference.portId)).slice(0,62);exported.set(key,{id,reference});};
   const outsideControl=async source=>{visit(source,outside);const leaves=[];mapUniformSource(source,ref=>{if(selected.has(ref.nodeId))leaves.push(ref);return ref;});for(const ref of leaves)await addExport(ref);};
   for(const node of before.controls.nodes.filter(remaining))for(const input of Object.values(node.inputs))await outsideControl(input.control?.source);
   for(const row of before.controls.slots.filter(s=>!slot(s)))await outsideControl(row.control.source);
   if(!payload.outputs.length&&!exported.size){for(const node of expectedNodes)await addExport({kind:'edge',nodeId:node.id,portId:'out'});for(const call of captured)for(const port of materialModuleInterface(before,call).uniformOutputs??[])await addExport({kind:'edge',nodeId:call.id,portId:port.id});}
   const expectedExports=[...exported.values()].sort((a,b)=>a.id<b.id?-1:a.id>b.id?1:0);
   if(!equal(payload.uniformOutputs??[],expectedExports))fail('PCS_EDIT_RECEIPT');
   const rewriteOutside=ref=>{const port=exported.get(exportKey(ref));return port?{kind:'edge',nodeId:c.call.id,portId:port.id,...(ref.component!==undefined?{component:ref.component}:{})}:ref;};
   const rewriteControl=control=>control.source?{...control,source:mapUniformSource(control.source,rewriteOutside)}:control;
   const remainingNodes=before.controls.nodes.filter(remaining).map(n=>({...n,inputs:Object.fromEntries(Object.entries(n.inputs).map(([p,v])=>[p,{control:rewriteControl(v.control)}]))}));
   const remainingSlots=before.controls.slots.filter(s=>!slot(s)).map(s=>({...s,control:rewriteControl(s.control)}));
   for(const node of expectedNodes)for(const [port,input] of Object.entries(node.inputs))await cutControl(node.id,port,input.control,materialControlAuthoring(node)?.inputs[port]);
   for(const row of expectedSlots){const {nodeId,portId}=row.target,op=before.nodes.find(n=>n.id===nodeId),call=old.find(n=>n.id===nodeId);
    const meta=op?materialControlMetadata(op.operation)[portId]:call?materialModuleInterface(before,call).parameters.find(p=>'parameter:'+p.id===portId):generatorDescriptor(child,nodeId,portId);
    await cutControl(nodeId,portId,row.control,meta);
   }
   cuts.sort((a,b)=>{const akey=[a.node,a.port,...a.path].join('\0'),bkey=[b.node,b.port,...b.path].join('\0');return akey<bkey?-1:akey>bkey?1:0;});
   const declarations=before.controls.parameters.filter(r=>insideParams.has(r.id));
   if(before.controls.parameters.some(r=>r.visibility!=='internal'))fail('PCS_EDIT_RECEIPT');
   const shared=new Set(declarations.filter(r=>outside.has(r.id)).map(r=>r.id));
   const expectedParameters=[...declarations.map(r=>shared.has(r.id)?{...r,visibility:'public'}:r),...cuts.map(c=>c.declaration)];
   const aliases=[...[...shared].sort().map(id=>({target:{nodeId:c.call.id,portId:'parameter:'+id},control:{local:{kind:'default'},source:{kind:'param',paramId:id}}})),...cuts.map(c=>c.alias)];
   if(selected.size!==c.selection.length||child.nodes.length+child.controls.nodes.length+captured.length+extracted.length!==selected.size||!equal(child.nodes,before.nodes.filter(picked))||!equal(child.controls.nodes,expectedNodes)||!equal(child.controls.slots,expectedSlots)||!equal(child.controls.parameters,expectedParameters)||params.size!==insideParams.size+cuts.length)fail('PCS_EDIT_RECEIPT');
   if(!equal(checked.nodes,before.nodes.filter(remaining))||!equal(checked.controls.nodes,remainingNodes)||!equal(checked.controls.slots,[...remainingSlots,...aliases])||!equal(checked.controls.parameters,before.controls.parameters.filter(r=>!params.has(r.id)||shared.has(r.id))))fail('PCS_EDIT_RECEIPT');
   const inside=ep=>(ep.node.startsWith('operator/')&&selected.has(ep.node.slice(9)))||(ep.node.startsWith('module/')&&selected.has(ep.node.slice(7)))||(ep.node.startsWith('generator/')&&extracted.some(i=>i.id===ep.node.slice(10)));
   if(!equal(child.edges,before.edges.filter(e=>inside(e.from)&&inside(e.to))))fail('PCS_EDIT_RECEIPT');
   const edgePort=(ep,ports)=>{const port=ports.find(p=>equal(p.endpoint,ep));if(!port)fail('PCS_EDIT_RECEIPT');return {node:moduleKey(c.call.id),port:port.id};};
   const expectedEdges=before.edges.filter(e=>!inside(e.from)||!inside(e.to)).map(e=>({...e,from:inside(e.from)?edgePort(e.from,payload.outputs):e.from,to:inside(e.to)?edgePort(e.to,payload.inputs):e.to}));
   if(!equal(checked.edges,expectedEdges))fail('PCS_EDIT_RECEIPT');if(joint)project.generatorSources=sources;return checked;
  }
  if(c.kind==='expand'){
   const prior=old.find(r=>r.id===c.callId),record=prior&&before.moduleRevisions?.find(r=>modulePin(r)===modulePin(prior)),source=record?.closure?.payload?.graph;
   if(!source||!equal(rows,old.filter(r=>r.id!==c.callId)))fail('PCS_EDIT_RECEIPT');
   const child=expandedChild;
   const pinUsed=r=>rows.some(c=>modulePin(c)===modulePin(r));
   if(!equal(checked.moduleRevisions??[],before.moduleRevisions.filter(pinUsed)))fail('PCS_EDIT_RECEIPT');
   // Identity receipt fence only. Native expansion proves full graph parity;
   // the UI checks that unrelated authored rows are retained and only the
   // selected call's private namespace became editable.
   const fresh=async(kind,id)=>'m_'+(await sha('rw.material.module/1\0'+c.callId+'\0'+kind+'\0'+id)).slice(0,62);
   const append=async(a,b,source,kind,identity)=>{
    const expected=await Promise.all(source.map(r=>fresh(kind,identity(r))));
    if(b.length!==a.length+source.length||!equal(a,b.slice(0,a.length))||!equal(expected.sort(),b.slice(a.length).map(identity).sort()))fail('PCS_EDIT_RECEIPT');
   };
   const proxies=new Map(),proxyRows=[];
   const identityOps=['control.number@1','control.length@1','control.angle@1','control.integer@1','control.boolean@1','control.vector2@1','control.vector3@1','control.color@1','control.color4@1','control.mask@1'];
   const observed=observedInputs(before);
   for(const slot of before.controls.slots.filter(s=>s.target.nodeId===c.callId&&needsParameterAlias(s,observed))){
    const p=child.controls.parameters.find(p=>'parameter:'+p.id===slot.target.portId&&p.visibility==='public');
    const op=p&&identityOps.find(id=>{const d=materialControlAuthoring(id).inputs.value;return d.type===p.type&&d.quantity===p.quantity&&equal(d.default,p.default)&&equal(d.min,p.min)&&equal(d.max,p.max);});
    if(!p)fail('PCS_EDIT_RECEIPT');const id=await fresh('parameter',p.id),control=structuredClone(slot.control);
    let proxy;
    if(op){proxy={id,op,inputs:{value:{control}}};}
    else{const descriptor=Object.fromEntries(['type','quantity','default','min','max','unit'].filter(k=>Object.hasOwn(p,k)).map(k=>[k,structuredClone(p[k])]));proxy={id,op:MATERIAL_ALIAS_OP,descriptor,inputs:{value:{control}}};}
    proxies.set(slot.target.portId,{id,parameter:p.id});proxyRows.push(proxy);
   }
   const publicExports=new Map();for(const port of child.uniformOutputs){const node=port.reference.nodeId;publicExports.set(port.id,{...port.reference,nodeId:child.generators.some(i=>i.id===node)?await expandedGeneratorId(sha,c.callId,node):await fresh('node',node)});}
   const rewriteRef=r=>{if(r.kind==='edge'&&r.nodeId===c.callId){const ref=publicExports.get(r.portId);if(!ref)fail('PCS_EDIT_RECEIPT');return {...ref,...(r.component!==undefined?{component:r.component}:{})};}if(r.kind==='input'&&r.nodeId===c.callId&&proxies.has(r.portId)){const {id}=proxies.get(r.portId);return {kind:'edge',nodeId:id,portId:'out',...(r.component!==undefined?{component:r.component}:{})};}return r;};
   const rewriteSource=s=>s.kind==='expr'?{...s,refs:Object.fromEntries(Object.entries(s.refs).map(([k,r])=>[k,rewriteRef(r)]))}:s.kind==='components'?{...s,items:Object.fromEntries(Object.entries(s.items).map(([k,r])=>[k,rewriteSource(r)]))}:rewriteRef(s);
   const rewriteControl=c=>c.source?{...c,source:rewriteSource(c.source)}:c;
   const rewriteNode=n=>({...n,inputs:Object.fromEntries(Object.entries(n.inputs).map(([k,v])=>[k,{control:rewriteControl(v.control)}]))});
   await append(before.nodes,checked.nodes,child.nodes,'node',r=>r.id);
   const count=proxyRows.length,ordinary=checked.controls.nodes.slice(0,checked.controls.nodes.length-count);
   await append(before.controls.nodes.map(rewriteNode),ordinary,child.controls.nodes,'node',r=>r.id);
   if(!equal(checked.controls.nodes.slice(ordinary.length),proxyRows.map(rewriteNode)))fail('PCS_EDIT_RECEIPT');
   const moved=new Set([...proxies.values()].map(p=>p.parameter));
   await append(before.controls.parameters,checked.controls.parameters,child.controls.parameters.filter(p=>!moved.has(p.id)),'parameter',r=>r.id);
   const slots=checked.controls.slots,priorSlots=before.controls.slots.filter(s=>s.target.nodeId!==c.callId).map(s=>({...s,control:rewriteControl(s.control)}));
   const genIds=new Set(child.generators.map(i=>i.id));
   const expectedSlots=await Promise.all(child.controls.slots.map(async r=>JSON.stringify([genIds.has(r.target.nodeId)?await expandedGeneratorId(sha,c.callId,r.target.nodeId):await fresh('node',r.target.nodeId),r.target.portId])));
   if(slots.length!==priorSlots.length+expectedSlots.length||!equal(priorSlots,slots.slice(0,priorSlots.length))||!equal(expectedSlots.sort(),slots.slice(priorSlots.length).map(r=>JSON.stringify([r.target.nodeId,r.target.portId])).sort()))fail('PCS_EDIT_RECEIPT');
   const endpoint=moduleKey(c.callId),touch=e=>e.from.node===endpoint||e.to.node===endpoint;
   if(checked.edges.some(touch)||checked.edges.length!==before.edges.length+child.edges.length||before.edges.filter(e=>!touch(e)).some(e=>!checked.edges.some(x=>equal(e,x))))fail('PCS_EDIT_RECEIPT');
   if(child.generators.length){const ids=new Map();for(const i of child.generators)ids.set('generator/'+i.id,'generator/'+await expandedGeneratorId(sha,c.callId,i.id));
    const signature=(e,node)=>JSON.stringify(canonical({node,port:e.from.port,conversion:e.conversion}));
    const expectedEdges=child.edges.filter(e=>ids.has(e.from.node)).map(e=>signature(e,ids.get(e.from.node))).sort(),moved=new Set(ids.values());
    const receivedEdges=checked.edges.filter(e=>moved.has(e.from.node)).map(e=>signature(e,e.from.node)).sort();if(!equal(expectedEdges,receivedEdges))fail('PCS_EDIT_RECEIPT');
   }
   if(joint)project.generatorSources=sources;return checked;
  }
  if(!equal(before.nodes,checked.nodes)||!equal(before.controls.nodes,checked.controls.nodes)||!equal(before.controls.parameters,checked.controls.parameters))fail('PCS_EDIT_RECEIPT');
  const slots=before.controls.slots,afterSlots=checked.controls.slots;
  if(c.kind==='remove'){if(!equal(afterSlots,slots.filter(s=>s.target.nodeId!==c.callId)))fail('PCS_EDIT_RECEIPT');}
  else if(c.kind==='duplicate'){
   const source=slots.filter(s=>s.target.nodeId===c.callId),appended=afterSlots.slice(slots.length);
   if(!equal(slots,afterSlots.slice(0,slots.length))||appended.length!==source.length||appended.some((s,i)=>s.target.nodeId!==c.newId||s.target.portId!==source[i].target.portId||!equal(s.control.local,source[i].control.local)))fail('PCS_EDIT_RECEIPT');
  }else if(!equal(slots,afterSlots))fail('PCS_EDIT_RECEIPT');
  const changed=c.kind==='insert'?c.call.id:c.kind==='duplicate'?c.newId:c.callId;
  if(!equal(old.filter(r=>r.id!==changed),rows.filter(r=>r.id!==changed)))fail('PCS_EDIT_RECEIPT');
  const row=rows.find(r=>r.id===changed),prior=old.find(r=>r.id===c.callId);
  if(c.kind==='insert'&&!equal(row,c.call)||c.kind==='remove'&&row||c.kind==='duplicate'&&(!row||!prior||!equal({...row,id:prior.id,name:prior.name},prior))||c.kind==='setOverride'&&(!prior||!equal(row,{...prior,overrides:{...prior.overrides,[c.parameterId]:c.value}}))||c.kind==='resetOverride'&&(!prior||!equal(row,{...prior,overrides:Object.fromEntries(Object.entries(prior.overrides).filter(([id])=>id!==c.parameterId))}))||c.kind==='repin'&&(!prior||!equal(row,{...prior,revision:c.revision})))fail('PCS_EDIT_RECEIPT');
  const endpoint=moduleKey(changed),touch=e=>e.from.node===endpoint||e.to.node===endpoint;
  if(!equal(before.edges.filter(e=>!touch(e)),checked.edges.filter(e=>!touch(e))))fail('PCS_EDIT_RECEIPT');
  if(c.kind==='insert'&&!equal(checked.edges.filter(touch),c.edges)||c.kind==='remove'&&checked.edges.some(touch)||!['insert','duplicate','remove'].includes(c.kind)&&!equal(before.edges,checked.edges))fail('PCS_EDIT_RECEIPT');
  for(const record of before.moduleRevisions??[]){const retained=checked.moduleRevisions?.find(r=>modulePin(r)===modulePin(record));if(retained&&!equal(record,retained))fail('PCS_EDIT_RECEIPT');}
 }
 if(action.kind==='edit'&&action.command?.kind==='copySelection'){
  // Receipt is append-only for graph semantics. No mutation of original records.
  const before=project.materialComposition,nodes=action.command.nodeIds??{},params=action.command.internalParameterIds??{},gen=action.command.generatorIds??{},maps={...nodes,...gen};
  const verifyAppend=(old,next,expectedIds,identity)=>{if(next.length!==old.length+expectedIds.length||!equal(old,next.slice(0,old.length))||!equal(next.slice(old.length).map(identity).sort(),expectedIds.sort()))fail('PCS_EDIT_RECEIPT');};
  verifyAppend(before.nodes,checked.nodes,before.nodes.filter(n=>Object.hasOwn(nodes,n.id)).map(n=>nodes[n.id]),n=>n.id);
  verifyAppend(before.controls.nodes,checked.controls.nodes,before.controls.nodes.filter(n=>Object.hasOwn(nodes,n.id)).map(n=>nodes[n.id]),n=>n.id);
  verifyAppend(before.controls.parameters,checked.controls.parameters,Object.values(params),n=>n.id);
  const slotIdentity=s=>JSON.stringify([s.target.nodeId,s.target.portId]);
  verifyAppend(before.controls.slots,checked.controls.slots,before.controls.slots.filter(s=>Object.hasOwn(maps,s.target.nodeId)).map(s=>JSON.stringify([maps[s.target.nodeId],s.target.portId])),slotIdentity);
  const edgeIdentity=e=>JSON.stringify([e.to.node,e.to.port]);
  verifyAppend(before.edges,checked.edges,before.edges.filter(e=>e.to.node.startsWith('operator/')&&Object.hasOwn(nodes,e.to.node.slice(9))).map(e=>JSON.stringify(['operator/'+nodes[e.to.node.slice(9)],e.to.port])),edgeIdentity);
 }
 if(joint)project.generatorSources=sources;return checked;
}

/** Read-only selected-node PCS result. No graph mutation, raster or history. */
export async function materialPcsReadout(invoke,project,nodeId){
 const d=normalizeComposition(project.materialComposition,project),n=d.controls.nodes.find(n=>n.id===nodeId),op=d.nodes.find(n=>n.id===nodeId),slots=d.controls.slots.filter(s=>s.target.nodeId===nodeId);
 const call=d.moduleCalls?.find(c=>c.id===nodeId),params=call?materialModuleInterface(d,call).parameters:[];
 const expected=new Map(n?Object.entries(materialControlAuthoring(n).inputs):op?slots.map(s=>[s.target.portId,materialControlMetadata(op.operation)[s.target.portId]]):call?slots.map(s=>[s.target.portId,params.find(p=>'parameter:'+p.id===s.target.portId)]):[]);
 if(n)expected.set('out',materialControlAuthoring(n).output);
 if(call)for(const p of materialModuleInterface(d,call).uniformOutputs??[])expected.set(p.id,p);
 if(!expected.size)fail('PCS_READOUT_UNAVAILABLE');
 const documentJson=JSON.stringify(project.materialComposition),expectedSha256=Array.from(new Uint8Array(await globalThis.crypto.subtle.digest('SHA-256',new TextEncoder().encode(documentJson))),x=>x.toString(16).padStart(2,'0')).join('');
 const r=await invoke('rw_material_composition_pcs_transaction',{project,documentJson,expectedSha256,action:{kind:'inspect',nodeId}});
 const valueOk=(m,v)=>{const t=materialPcsType(m),count=({'U.vec2':2,'U.ivec2':2,'U.vec3':3,'U.color3':3,'U.color4':4})[t];return t==='U.bool'?typeof v==='boolean':count?vec(v,count,t==='U.ivec2'?Number.isSafeInteger:Number.isFinite):t==='U.int'?Number.isSafeInteger(v):t==='U.float'&&Number.isFinite(v);};
 if(r?.schema!=='rw.materialComposition.pcsReadout/1'||r.documentSha256!==expectedSha256||r.nodeId!==nodeId||!exact(r.values,[...expected.keys()])||[...expected].some(([port,m])=>!m||!valueOk(m,r.values[port])))fail('PCS_READOUT_RECEIPT');
 return structuredClone(r.values);
}

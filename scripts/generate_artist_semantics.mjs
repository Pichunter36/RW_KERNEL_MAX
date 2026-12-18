/** Read-only JS projection of the native rule table; --check in regression. */
import {readFileSync,writeFileSync} from 'node:fs';
const native=readFileSync(new URL('../engine/rw_texture_engine/src/authoring.rs',import.meta.url),'utf8');
const table=native.match(/const RULES:[^=]+=&\[(.*?)\];/s)?.[1];
if(!table)throw Error('Native semantic rule table missing');
const rules=[...table.matchAll(/\("([^"]+)","([^"]+)","([^"]+)",(true|false)\)/g)].map(([,from,to,policy,channels])=>({from,to,policy,channels:channels==='true'?['y','r','g','b']:[]}));
if(!rules.length||table.replace(/\("[^"]+","[^"]+","[^"]+",(?:true|false)\)/g,'').replace(/[,\s]/g,''))throw Error('Unrecognized native rule declaration');
const material=JSON.parse(readFileSync(new URL('../engine/rw_material_system/resources/RW_ARTIST_MATERIAL_METADATA_1.json',import.meta.url),'utf8'));
if(material.schema!=='rw.artist.materialMetadata/1')throw Error('Invalid Material metadata schema');
// Read the actual shared native Uniform signatures. No parallel UI math registry.
const controlsNative=readFileSync(new URL('../engine/rw_texture_engine/src/pcs/control_ops.rs',import.meta.url),'utf8');
const ids=[...controlsNative.match(/const CONTROL_OP_IDS:.*?= &\[(.*?)\];/s)[1].matchAll(/"([^"]+)"/g)].map(m=>m[1]);
const types={Float:'U.float',Integer:'U.int',Boolean:'U.bool',Vec2:'U.vec2',Vec3:'U.vec3',Color3:'U.color3',Color4:'U.color4'};
const quantity=q=>q[0].toLowerCase()+q.slice(1);
const spec=(storage,q,value)=>({type:types[storage],quantity:quantity(q),default:value});
const control={};
for(const [,id,q,value] of controlsNative.matchAll(/"(control\.[^"]+@1)" => scalar\(Q::(\w+), ([\d.]+)\),/g)){
 const p=spec('Float',q,Number(value));control[id]={inputs:{value:p},output:{type:p.type,quantity:p.quantity}};
}
for(const [,id,storage,q,value] of controlsNative.matchAll(/"(control\.[^"]+@1)" => desc\(S::(\w+), Q::(\w+), json!\((.*?)\)\),/g)){
 const p=spec(storage,q,JSON.parse(value));control[id]={inputs:{value:p},output:{type:p.type,quantity:p.quantity}};
}
for(const [,id,op,a,b,out] of controlsNative.matchAll(/"(control\.[^"]+@1)" => \("(add|sub|mul|div)", Q::(\w+), Q::(\w+), Q::(\w+)\),/g)){
 const v=['mul','div'].includes(op)?1:0;control[id]={inputs:{a:spec('Float',a,v),b:spec('Float',b,v)},output:{type:'U.float',quantity:quantity(out)}};
}
for(const [,id,op,rows,out] of controlsNative.matchAll(/"(control\.[^"]+@1)" => \("(\w+)", &\[(.*?)\], Q::(\w+)\),/g)){
 const inputs=Object.fromEntries([...rows.matchAll(/\("(\w+)", Q::(\w+), ([\d.]+)\)/g)].map(([,port,q,v])=>[port,spec('Float',q,Number(v))]));
 if(!Object.keys(inputs).length)throw Error('Missing extended math inputs: '+id);
 control[id]={inputs,output:{type:'U.float',quantity:quantity(out)}};
}
if(ids.length!==Object.keys(control).length||ids.some(id=>!control[id]))throw Error('Shared PCS control projection incomplete');
const pcsControl=Object.fromEntries(ids.map(id=>[id,control[id]]));
// Additional Surface input sockets are derived from the same native descriptor
// census and rate policy as named_surface_socket. Existing four canonical
// inputs and compatibility slots are deliberately not repeated.
const surfaceNative=readFileSync(new URL('../engine/rw_material_system/src/surface_profile.rs',import.meta.url),'utf8');
const rateNative=readFileSync(new URL('../engine/rw_material_system/src/smart_bundle.rs',import.meta.url),'utf8');
const medium=rateNative.match(/((?:"[^"\n]+"\|)*"[^"\n]+")=>RatePolicy::Medium/)?.[1];
if(!medium)throw Error('Missing native medium policy');
const mediumKeys=new Set([...medium.matchAll(/"([^"\n]+)"/g)].map(m=>m[1]));
const namedPorts={};for(const [,key,kind] of surfaceNative.matchAll(/p!\("([^"\n]+)","[^"\n]+",(\w+),/g)){
 if(mediumKeys.has(key)||['base_color','base_metalness','specular_roughness','coat_weight'].includes(key))continue;
 const type=kind==='Unit'||(kind==='Nonnegative'&&key==='specular_weight')?'V.scalar':['ReflectanceRgb','HdrRgb'].includes(kind)?'V.color3':null;
 if(type){if(material.operators['bundle.map@1'].parameters.semantic.sockets[key]!==type)throw Error('Surface input metadata mismatch: '+key);namedPorts[key]=type;}
}
if(!Object.keys(namedPorts).length)throw Error('Missing named Surface ports');
const descriptors={};
for(const [,id,group,kind,quantity,unit] of surfaceNative.matchAll(/p!\("([^"\n]+)","([^"\n]+)",(\w+),"([^"\n]+)","([^"\n]+)",/g))descriptors[id]={id,group,kind,quantity,unit};
for(const [,id,quantity] of surfaceNative.matchAll(/frame!\("([^"\n]+)","([^"\n]+)"\)/g))descriptors[id]={id,group:'Geometry',kind:'Direction',quantity,unit:'1',frame:'explicit-world-direction'};
if(Object.keys(descriptors).length!==41)throw Error('Incomplete canonical property projection');
for(const d of Object.values(descriptors))d.ratePolicy=d.kind==='Direction'?'Direction':d.kind==='Boolean'?'Structural':mediumKeys.has(d.id)?'Medium':'Surface';
const output='// Generated from native semantic rules and Material metadata. Do not edit.\nexport const SEMANTIC_RULES=Object.freeze('+JSON.stringify(rules,null,2)+');\nexport const MATERIAL_AUTHORING=Object.freeze('+JSON.stringify(material.operators,null,2)+');\nexport const PCS_CONTROL_AUTHORING=Object.freeze('+JSON.stringify(pcsControl,null,2)+');\nexport const NAMED_SURFACE_INPUTS=Object.freeze('+JSON.stringify(namedPorts,null,2)+');\nexport const SURFACE_PROPERTY_DESCRIPTORS=Object.freeze('+JSON.stringify(descriptors,null,2)+');\n';
const file=new URL('../ui/artist_semantic_rules.generated.js',import.meta.url);
if(process.argv.includes('--write'))writeFileSync(file,output);else if(readFileSync(file,'utf8')!==output)throw Error('Semantic rule projection is stale');

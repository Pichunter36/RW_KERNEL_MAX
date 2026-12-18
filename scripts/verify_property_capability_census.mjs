/** II-A.01 read-only source census. Not a runtime authority or GPU qualification. */
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {fileURLToPath} from 'node:url';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';
import {NAMED_SURFACE_INPUTS,SURFACE_PROPERTY_DESCRIPTORS} from '../ui/artist_semantic_rules.generated.js';
import {RW_PBR_DEFAULTS} from '../ui/material_catalog.generated.js';
const root=fileURLToPath(new URL('../',import.meta.url));
const read=p=>readFileSync(resolve(root,p),'utf8');
const paths={registry:'engine/rw_material_system/src/surface_profile.rs',bundle:'engine/rw_material_system/src/smart_bundle.rs',defaults:'engine/rw_material_system/resources/pbr_defaults_1_1_2.json',rust:'engine/rw_kernel_gpu/src/property_index_table.rs',cpp:'engine/rw_kernel_gpu/backends/shared/rw_property_index_table.h',hlsl:'engine/rw_kernel_gpu/backends/shared/rw_property_index_read.hlsli',physical:'sdk/rw_material_contracts_1_0/src/physical_field.rs',texture:'engine/rw_kernel_gpu/src/compiled_texture.rs',pin:'doc/references/openpbr_1_1_2/PIN.json',xml:'doc/references/openpbr_1_1_2/open_pbr_surface.mtlx',ui:'ui/artist_semantic_rules.generated.js',catalog:'ui/material_catalog.generated.js',graph:'engine/rw_material_system/src/material_graph.rs',compiler:'engine/rw_texture_compiler/src/authoring_graph.rs',vm:'engine/rw_kernel_gpu/src/material_execution.rs',raster:'engine/rw_kernel_gpu/backends/d3d12_raster/raster.hlsl',reflection:'engine/rw_kernel_gpu/backends/d3d12_raster/rw_beauty_reflection_maps.hlsli',rt:'engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_material_maps.hlsli',rtPath:'engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl',optical:'engine/rw_kernel_gpu/runtime/dcomp/rw_optical_scene_policy.h',ingress:'engine/rw_kernel_gpu/contracts/texture/rw_compiled_material_packet_v1.h',reference:'engine/rw_texture_compiler/src/physical_reference.rs',transport:'engine/rw_material_system/src/property_transport.rs',definition:'engine/rw_material_system/src/material_definition.rs',lowering:'engine/rw_material_system/src/material_ir/renderer_poc.rs',formats:'engine/rw_texture_compiler/src/material_fields.rs',pipeline:'engine/rw_material_system/src/property_pipeline.rs',owner:'src-tauri/src/material_workspace_compiled.rs',ownerPreparation:'engine/rw_texture_compiler/src/owner_preparation.rs',opticsRead:'engine/rw_kernel_gpu/backends/rt_beauty/rw_rt_optical_transport.hlsli'};
const sha=s=>createHash('sha256').update(s).digest('hex');
const nums=s=>s.split(',').map(x=>Number(x.trim()));
const unique=s=>[...new Set(s)].sort((a,b)=>a-b);
const id=s=>({BASE_WEIGHT:0,COAT_ROUGHNESS:23,COAT_IOR:25,NORMAL_TS:41,LEGACY_EMISSION_COLOR:42,normal_ts:41,legacy_emission_color:42}[s]??Number(s));
const keys=s=>s.split('|').map(id);
const domain=(k,key)=>({Unit:'[0,1]',Nonnegative:'[0,+inf)',Positive:'(0,+inf)',Signed:'[-1,1]',ReflectanceRgb:'RGB [0,1]',HdrRgb:'RGB [0,+inf)',NonnegativeRgb:['transmission_scatter','subsurface_radius_scale'].includes(key)?'RGB [0,1]':'RGB [0,+inf)',Boolean:'Bool',Direction:'unit vector; explicit frame'}[k]);
export function census(){
 const s=Object.fromEntries(Object.entries(paths).map(([k,p])=>[k,read(p)]));
 for(const target of [s.raster,s.reflection,s.rt])assert.match(target,/#include "\.\.\/shared\/rw_property_index_read\.hlsli"/);
 const pin=JSON.parse(s.pin),defaults=JSON.parse(s.defaults);assert.equal(sha(s.xml),pin.sha256);assert.deepEqual(defaults,RW_PBR_DEFAULTS);
 const block=s.registry.match(/pub const PROPERTIES:\[Descriptor;41\]=\[([\s\S]*?)\];/)[1];
 const descriptors=[...block.matchAll(/p!\("([^"]+)","([^"]+)",(\w+),"([^"]+)","([^"]+)",(true|false)\)|frame!\("([^"]+)","([^"]+)"\)/g)].map(m=>m[7]?{id:m[7],group:'Geometry',kind:'Direction',quantity:m[8],unit:'1',frame:'explicit-world-direction',reference:false}:{id:m[1],group:m[2],kind:m[3],quantity:m[4],unit:m[5],frame:null,reference:m[6]==='true'});
 assert.equal(descriptors.length,41);assert.equal(new Set(descriptors.map(d=>d.id)).size,41);
 const xmlBlock=s.xml.match(/<nodedef\b[^>]*name="ND_open_pbr_surface_surfaceshader"[\s\S]*?<\/nodedef>/)[0];
 const xmlNames=[...xmlBlock.matchAll(/<input\s+name="([^"]+)"/g)].map(m=>m[1]);
 assert.deepEqual(descriptors.map(d=>d.id).sort(),xmlNames.sort());assert.deepEqual(Object.keys(defaults).sort(),xmlNames);assert.deepEqual(Object.keys(SURFACE_PROPERTY_DESCRIPTORS).sort(),xmlNames);
 const rustKinds=nums(s.rust.match(/pub const KINDS:\[u32;PROPERTY_COUNT\]=\[([^\]]+)\]/)[1]);
 assert.equal(rustKinds.length,43);assert.deepEqual(rustKinds,nums(s.cpp.match(/kinds\[count\]=\{([^}]+)\}/)[1]));assert.deepEqual(rustKinds,nums(s.hlsl.match(/RW_INDEX_KINDS\[43\]=\{([^}]+)\}/)[1]));
 const legacy= s.rust.match(/LEGACY_LANES:\[usize;6\]=\[([^\]]+)\]/)[1].split(',').map(id);
 const target=unique(keys(s.rust.match(/pub fn target_spatial[^\n]+matches!\(id,([^)]*)\)/)[1]));assert(legacy.every(i=>target.includes(i)));
 const cppTarget=unique([...s.cpp.match(/inline bool target_spatial[^\n]+/)[0].matchAll(/case (\w+):/g)].map(m=>id(m[1])));assert.deepEqual(target,cppTarget);
 const role={};for(const m of s.rust.match(/Some\(match id\{([\s\S]*?)_=>return None\}/)[1].matchAll(/([\w|]+)=>S::(\w+)/g))for(const i of keys(m[1]))role[i]=m[2];
 const textureEnums=Object.fromEntries([...s.texture.match(/pub enum Semantic \{([\s\S]*?)\}/)[1].matchAll(/(\w+)\s*=\s*(\d+)/g)].map(m=>[m[1],+m[2]]));
 const cppRoles={};for(const m of s.cpp.match(/inline std::uint32_t fixed_artifact_semantic[\s\S]*?default:return 0;}}/)[0].matchAll(/((?:case \w+:)+)return (\d+);/g))for(const c of m[1].matchAll(/case (\w+):/g))cppRoles[id(c[1])]=+m[2];
 assert.deepEqual(Object.fromEntries(Object.entries(role).map(([i,v])=>[i,textureEnums[v]])),cppRoles);
 const staging=unique(Object.keys(role).map(Number));assert.deepEqual(staging,unique([...s.hlsl.match(/bool rwIndexedSpatial[\s\S]*?\}/)[0].matchAll(/id==(\d+)u/g)].map(m=>+m[1])));assert(target.every(i=>staging.includes(i)));
 // The policy is extracted from the native match arms, not from the UI labels.
 const rateBlock=s.bundle.match(/pub fn rate_policy[\s\S]*?RatePolicy::Surface}}/)[0];const rate={};for(const m of rateBlock.matchAll(/((?:"[^"]+"\|?)+)=>RatePolicy::(\w+)/g))for(const k of m[1].matchAll(/"([^"]+)"/g))rate[k[1]]=m[2];
 const physical=Object.fromEntries([...s.physical.match(/pub fn semantic\(self\)[\s\S]*?\n    }}/)[0].matchAll(/Self::(\w+)\s*=>\s*"([^"]+)"/g)].map(m=>[m[2],m[1]]));assert.equal(Object.keys(physical).length,7);
 const meta=Object.fromEntries(pin.inputs.map(x=>[x.name,x]));
 const constantIds=Object.fromEntries([...s.hlsl.matchAll(/(RW_INDEX_[A-Z_]+)=(\d+)u/g)].map(m=>[m[1],+m[2]]));
 const shaderRefs=(text,prefix)=>{
  const ids=[...text.matchAll(new RegExp(prefix+'IndexedEvaluate\\([^,]+,\\s*(\\d+u|RW_INDEX_[A-Z_]+),','g'))].map(m=>m[1].endsWith('u')?Number(m[1].slice(0,-1)):constantIds[m[1]]);
  if(/for\(uint fuzzId=27u;fuzzId<=29u;\+\+fuzzId\)/.test(text)&&new RegExp(prefix+'IndexedEvaluate\\([^,]+,fuzzId,').test(text))ids.push(27,28,29);
  if(prefix==='rwRt'&&/for\(uint i=0u;i<7u;\+\+i\)/.test(text)&&text.includes('semantic=i==0u?3u:i==1u?5u:i==2u?4u:i==3u?8u:23u+i;')&&text.includes('rwRtIndexedEvaluate(instance,semantic,f,value)'))ids.push(3,5,4,8,27,28,29);
  return unique(ids);
 };
 const readers={raster:shaderRefs(s.raster,'rwRaster'),beautyReflection:shaderRefs(s.reflection,'rwReflection'),rt:shaderRefs(s.rt+s.rtPath,'rwRt')};
 for(const a of Object.values(readers))assert(a.every(Number.isInteger));
 const expectedPorts={};const rows=descriptors.map((d,i)=>{
  const policy=rate[d.id]??'Surface';const ui=SURFACE_PROPERTY_DESCRIPTORS[d.id];for(const k of ['id','group','kind','quantity','unit'])assert.equal(ui[k],d[k]);assert.equal(ui.ratePolicy,policy);
  const sampled=d.kind==='Unit'||d.id==='specular_weight'?'V.scalar':['ReflectanceRgb','HdrRgb'].includes(d.kind)?'V.color3':null;
  const normalized=policy==='Surface'&&sampled?['U','F','D']:['U'];const port=policy==='Surface'&&sampled&&!legacy.slice(0,4).includes(i)?sampled:null;if(port)expectedPorts[d.id]=port;
  const fixed=role[i]??null;const vm=fixed?(i===8?5:i===25?4:rustKinds[i]===2?3:1):null;
  const p=physical[d.id]??null;const isPhysicalOrdinary=[4,8,25].includes(i);
  const ordinary=target.includes(i)?'FD_CANDIDATE':i===30?'U_ZERO_ONLY':i===31?'U_INACTIVE_EDF_ONLY':i===37?'CONTEXT_ONLY':i===38?'U_OR_CONTEXT':i===39?'CONTEXT_IF_COAT_ACTIVE':i===40?'U_OR_CONTEXT_IF_COAT_ACTIVE':'U_CONDITIONAL_NOT_SHADING_PROOF';
  const optical=i>=37?'CONTEXT_REQUIRED_FOR_ACTIVE_FRAME':i===8||i===25?'U_IOR_1_TO_3_ACTIVE':i===35?'U_RESTRICTED_COVERAGE':i===30?'U_ZERO_ONLY':i===31?'U_INACTIVE_EDF_ONLY':i>=9&&i<=20||i>=32&&i<=34?'U_RESTRICTED_RAW107':i===7||i===27?'U_ZERO_ONLY':i===28||i===29?'U_INACTIVE_FUZZ_ONLY':'U_CONDITIONAL_RAW107';
  const next=target.includes(i)?'II-A.05/A.07; II-B.03/B.04 physical qualification':i>=37?'II-B.03':i===35?'II-B.05':i===36||i>=9&&i<=15?'II-B.06':i>=16&&i<=20||i>=27&&i<=29||i>=32&&i<=34?'II-B.07':'II-B.08';
  const upstream=meta[d.id];assert(upstream);const referenceUi=Object.fromEntries(Object.entries(upstream).filter(([k])=>['value','defaultgeomprop','uimin','uimax','uisoftmin','uisoftmax','uniform'].includes(k)));
  return {...d,ordinal:i,packetKind:rustKinds[i],hardDomain:domain(d.kind,d.id),referenceUi,receiverDefault:defaults[d.id],ratePolicy:policy,normalizedSocket:sampled,normalizedDomain:sampled==='V.scalar'?'[0,1]':sampled==='V.color3'?'linear RGB [0,1]':null,normalizedPreparation:normalized,graphInput:legacy.slice(0,4).includes(i)?d.id:port?'property:'+d.id:null,context:d.kind==='Direction'?(i===37||i===39?'Nworld':'Tworld'):null,physicalRange:p?{field:p,format:i===31?'RGBA32_FLOAT':'R32_FLOAT',unit:d.unit,ordinaryAdmission:isPhysicalOrdinary?(i===4?'[0,1]':'[1,3]'):'REFERENCE_ONLY'}:null,fixedRole:fixed,fixedCarrier:fixed?(i===8||i===25?'R32Float / Physical':rustKinds[i]===2?'Rgba8Srgb|Bc7Srgb / color mip':'R8Unorm|Bc4Unorm / scalar mip')+(i===4?'; also R32Float / Physical':''):null,vmResultKind:vm,physicalTerminal:isPhysicalOrdinary?(i===4?'opcode 11 affine; result 1':'opcode 12; result '+vm):null,ordinaryAdmission:ordinary,ordinaryAuthoringGate:target.includes(i)?'conditional scene/owner admission; full row required':i===37||i===39?'context or inactive coat; no arbitrary world normal':i===38||i===40?'explicit world tangent or context; projected into shading frame':i===30?'active EDF rejected':i===31?'physical emission only with inactive luminance; spatial rejected':'non-neutral active value requires supported optical route or reject (project_simple)',ordinarySpatial:target.includes(i)?['F','D']:[],ordinaryDomain:i===4?'[0,1]':i===8?'[1,3]':i===25?'[1,3] if coat active':null,opticalAdmission:optical,shaderRead:{raster:readers.raster.includes(i)||[38,40].includes(i),beautyReflection:readers.beautyReflection.includes(i)||[38,40].includes(i),rt:readers.rt.includes(i)||[38,40].includes(i)},shaderReadScope:'direct indexed read or directional tangent call; false does not imply absence of geometric/RAW107 consumption',targetNotes:{preview:'ordinary raster path candidate; reduced views may exclude coat/legacy emission',beauty:'raster/reflection indexed candidate; full scene admission required',rt:'ordinary DXR indexed candidate; RAW107 separate conditional Uniform route',final:'not independently qualified; do not infer parity from shared readers'},final:'NOT_SEPARATELY_QUALIFIED',evidence:'SOURCE_CENSUS; GPU_NUMERIC_NOT_RUN',next};
 });
 assert.deepEqual(expectedPorts,NAMED_SURFACE_INPUTS);assert.equal(rows.filter(r=>r.normalizedPreparation.length===3).length,21);
 for(const [i,name,kind,carrier,vm] of [[41,'rw.generator.normalTS/1',5,'Rgba8Unorm XYZ|Bc5Unorm XY / normal mip',null],[42,'rw.generator.emissionColor/1',6,'Rgba8Srgb|Bc7Srgb / color mip',3]]){
  rows.push({ordinal:i,id:name,group:'Execution auxiliary',kind:i===41?'NormalTS':'LegacyEmissionRgb',quantity:i===41?'normal':'unitless legacy emission',unit:i===41?'1':'linear-srgb',packetKind:kind,hardDomain:i===41?'Uniform neutral [0,0,1]; encoded tangent normal':'RGB [0,1]',receiverDefault:null,normalizedPreparation:i===41?['U','F']:['U','F','D'],graphInput:i===41?'geometry_normal':'emission_color',fixedRole:role[i],fixedCarrier:carrier,vmResultKind:vm,ordinarySpatial:i===41?['F']:['F','D'],ordinaryAdmission:'AUX_COMPATIBILITY',opticalAdmission:'CONDITIONAL_LEGACY_ROUTE',shaderRead:{raster:i===41||readers.raster.includes(i),beautyReflection:i===41||readers.beautyReflection.includes(i),rt:i===41||readers.rt.includes(i)},final:'NOT_SEPARATELY_QUALIFIED',evidence:'SOURCE_CENSUS; GPU_NUMERIC_NOT_RUN',next:'II-A.07 / II-B.09'});
 }
 assert.equal(rows.length,43);assert.deepEqual(rows.map(r=>r.packetKind),rustKinds);assert.equal(rows.filter(r=>r.ordinarySpatial.length).length,20);
 return {schema:'rw.audit.propertyCapabilityCensus/1',scope:'STATIC_SOURCE_EVIDENCE_ONLY; NOT_RUNTIME_POLICY',sourceHashes:Object.fromEntries(Object.entries(paths).map(([k,p])=>[p,sha(s[k])])),summary:{canonical:41,auxiliary:2,normalizedPreparation:21,stagingFixed:staging.length,stagingDynamic:staging.length-1,ordinaryCanonicalSpatial:18,ordinaryAuxSpatial:2,stagingOnlyCanonicalSpatial:5,physicalRangeFields:7,physicalOrdinaryFields:3},legacy,rows};
}
const destination=resolve(root,'doc/references/PROPERTY_CAPABILITY_CENSUS.json');
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const result=JSON.stringify(census(),null,2)+'\n';if(process.argv.includes('--write'))writeFileSync(destination,result);else assert.equal(readFileSync(destination,'utf8'),result,'II-A.01 census drift; review and explicitly regenerate');console.log('[PASS] 41 canonical + 2 auxiliary rows; Rust/C++/HLSL role and kind parity; native/JS/NodeDef descriptor and graph port census');
}

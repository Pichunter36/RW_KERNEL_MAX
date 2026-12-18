import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {MAX_COMPILED_IMAGES,MAX_MATERIAL_CONNECTIONS} from '../ui/material_source_limits.js';
import {emptyGeneratorSources,connectGenerator,normalizeGeneratorSources,setGeneratorMapping,generatorMapping,setGeneratorMappingOrigin} from '../ui/scene_generator_sources.js';
import {nativePreviewRequest} from '../ui/native_material_preview_service.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const row={id:'panel',thumbnailIdentity:'a'.repeat(64),outputs:[{id:'color',semantic:'baseColor',encoding:'srgb8.rgb'},{id:'normal',semantic:'normalTS',encoding:'normal8.rgb'},{id:'rough',semantic:'roughness',encoding:'data8.r'},{id:'metal',semantic:'metalness',encoding:'data8.r'}]};
const config={overrides:{},seed:0,tile:[100,60]},id='gi_'+'a'.repeat(32);
const base=()=>connectGenerator(emptyGeneratorSources(),row,config,'user:1',id,512,307);
test('USS shared authoring connection ceiling independent of image count',()=>{
 for(const n of [10,50,100,128]){const d=base(),users=new Set(Array.from({length:n},(_,i)=>'user:'+(i+1)));d.connections=[...users].flatMap(materialId=>base().connections.map(c=>({...c,materialId})));assert.equal(normalizeGeneratorSources(d,users).connections.length,4*n);assert.equal(d.instances.length,1);}
 const d=base();assert.throws(()=>normalizeGeneratorSources(d,new Set(['user:1']),Array.from({length:MAX_MATERIAL_CONNECTIONS},()=>({materialId:'user:2',input:'base_color'}))),/BUDGET/);
});
test('mapping shares static transform semantics and preserves exact source, dimensions and parameters',()=>{
 const d=base(),m=generatorMapping(d.instances[0]);assert.deepEqual(m,{transform:{rotationDeg:0,offsetU:.5,offsetV:.5},address:'source'});const x=setGeneratorMapping(d,id,{rotationDeg:90,offsetU:0,offsetV:-.25},'mirror');assert.deepEqual(normalizeGeneratorSources(x,new Set(['user:1'])),x);assert.deepEqual(x.instances[0].definition,d.instances[0].definition);assert.deepEqual(x.instances[0].tileSizeMm,[100,60]);assert.deepEqual(x.connections,d.connections);assert.equal(generatorMapping(x.instances[0]).address,'mirror');assert.throws(()=>setGeneratorMapping(d,id,{rotationDeg:181,offsetU:0,offsetV:0},'source'),/MAPPING/);const reset=setGeneratorMappingOrigin(x,id,'uvOrigin');assert.equal(generatorMapping(reset.instances[0]).transform.offsetU,0);assert.equal(reset.instances[0].mappingTransform,undefined);
});
test('preview physical extent is optional independent of zoom and shape',()=>{
 const opts={material:{color:'#cccccc',metallic:.5,roughness:.5,clearcoat:0},lighting:DEFAULT_LIGHTING};assert.equal(nativePreviewRequest(opts).sampleSizeMm,undefined);for(const shape of ['plane','slab','box','cylinder','sphere','relay']){const r=nativePreviewRequest({...opts,shape,sampleSizeMm:100,zoom:1.5});assert.equal(r.sampleSizeMm,100);assert.equal(r.zoom,1.5);}for(const sampleSizeMm of [0,10001,NaN])assert.throws(()=>nativePreviewRequest({...opts,sampleSizeMm}),/INVALID/);
});
test('cross-language bounded resources and partial residency are wired to production path',()=>{
 assert.equal(MAX_COMPILED_IMAGES,112);assert.equal(MAX_MATERIAL_CONNECTIONS,768);const rust=read('engine/rw_kernel_gpu/src/compiled_material_packet.rs'),native=read('engine/rw_kernel_gpu/contracts/texture/rw_material_resource_limits.h'),raster=read('engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp'),prepare=read('src-tauri/src/material_workspace_compiled.rs');assert.match(rust,/MAX_IMAGES:usize=112/);assert.match(native,/image_limit=112u/);assert.match(native,/material_bindings=768u/);assert.match(raster,/rw_material_residency_plan::match\(old_keys,keys/);assert.match(raster,/if\(base_color_images\[i\]\)continue/);assert.match(prepare,/by_lane\.get\(&lane\)/);assert.match(prepare,/rw_texture_compiler::intern_prepared_artifact/);const bank=read('engine/rw_texture_compiler/src/owner_preparation.rs');assert.match(bank,/old\.descriptor\(\)!=artifact\.descriptor\(\)\|\|old\.payload\(\)!=artifact\.payload\(\)/);
});

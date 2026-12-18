import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createLightingModule,legacyLightingToDocument,STUDIO_PRESET_LEVELS,
 defaultLightingDocument} from '../ui/modules/rw-lighting/index.js';
import {createPreviewLightingStore} from '../ui/preview_lighting.js';
const source=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('existing Appearance 0.1 produces 3 stable protected Studio identities',()=>{
 const store=createPreviewLightingStore();
 const baseline=store.getLighting();
 const d=store.getLightingDocument();
 assert.equal(d.contract,'RW_LIGHTING_DOCUMENT_0.1');
 assert.deepEqual(d.lights.map(l=>l.lightUid),['studio:key','studio:fill','studio:rim']);
 assert.deepEqual(d.lights.map(l=>l.emission.intensity),[baseline.key,baseline.fill,baseline.rim]);
 assert.deepEqual(STUDIO_PRESET_LEVELS.Soft.key,1.35);
 store.setPreset('Soft');
 assert.equal(store.getLighting().key,1.35);
 assert.equal(store.getLightingDocument().lights[0].emission.intensity,1.35);
 assert.equal(store.getLighting().mode,baseline.mode);
});
test('module has immutable snapshots, commands, light ownership, and stable list IDs',()=>{
 const module=createLightingModule();
 let changes=0;const unsubscribe=module.subscribe(()=>changes++);
 const d=module.getDocument();d.lights[0].emission.intensity=99;
 assert.equal(module.getDocument().lights[0].emission.intensity,2.2);
 assert.throws(()=>module.dispatch({type:'REMOVE_LIGHT',payload:{lightUid:'studio:key'}}),/SYSTEM_LIGHT_PROTECTED/);
 const r=module.dispatch({type:'ADD_LIGHT',payload:{name:'My Softbox'}});
 assert.equal(r.lights[3].lightUid,'studio:user-0001');
 assert.equal(module.resolve().lights.length,4);
 module.dispatch({type:'UPDATE_LIGHT',payload:{lightUid:'studio:user-0001',patch:{enabled:false}}});
 assert.equal(module.resolve().lights.length,3);
 module.dispatch({type:'REMOVE_LIGHT',payload:{lightUid:'studio:user-0001'}});
 assert.equal(module.resolve().lights.length,3);
 assert.equal(changes,3);unsubscribe();
 assert.equal(defaultLightingDocument().lights.length,3);
});
test('Scene light list and environment are independent of Studio',()=>{
 const module=createLightingModule(legacyLightingToDocument({mode:'HDRI',key:1,fill:.5,rim:0}));
 assert.equal(module.resolve().environment.enabled,true);
 module.dispatch({type:'ADD_LIGHT',payload:{ownership:'SCENE',name:'Scene Area'}});
 module.dispatch({type:'SET_SOURCE',payload:{source:'SCENE'}});
 assert.deepEqual(module.resolve().lights.map(l=>l.lightUid),['scene:user-0001']);
 module.dispatch({type:'SET_ENVIRONMENT',payload:{enabled:false}});
 assert.equal(module.resolve().environment.enabled,false);
 assert.equal(module.getDocument().lights[0].lightUid,'studio:key');
});
test('DXR dynamic structured buffer is private additive t5/b3, 0 lights legal',()=>{
 const hlsl=source('engine/rw_kernel_gpu/backends/rt_beauty/rt6_studio_area.hlsli');
 const gpu=source('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
 const pod=source('engine/rw_kernel_gpu/lighting/rw_lighting_gpu_list.h');
 assert.match(hlsl,/StructuredBuffer<RWLightingRectGpu> RW_RT6_Lights : register\(t5\)/);
 assert.match(hlsl,/RW_RT6_LightCount/);
 assert.match(hlsl,/\[loop\] for\(uint j=0u;j<count;\+\+j\)/);
 assert.doesNotMatch(hlsl,/colors\[3\]/);
 assert.match(gpu,/NumParameters=rt3c2_frontend_\?11u/);
 assert.match(gpu,/SetComputeRootShaderResourceView\(10,rt6_lights_/);
 assert.match(gpu,/studio_to_gpu_list/);
 assert.match(pod,/static_assert\(sizeof\(RectLight\)==64/);
});

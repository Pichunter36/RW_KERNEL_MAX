import {test} from 'node:test';
import assert from 'node:assert/strict';
import {profileArguments,stageLabel,timeline} from '../scripts/profile_prepare.mjs';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
import {connectGenerator,emptyGeneratorSources,setGeneratorMappingOrigin} from '../ui/scene_generator_sources.js';
import {materialThumbnailJob} from '../ui/material_thumbnail_cache.js';
test('cleanup profiler preserves allowed build flags and reports actual marker intervals',()=>{
 assert.deepEqual(profileArguments(['--build','--offline']),['--build','--offline','--no-pause']);
 assert.throws(()=>profileArguments(['--unsafe']));
 assert.equal(stageLabel('[1/7] Validating source mode=dev...'),'[1/7] Validating source mode=dev...');
 assert.equal(stageLabel('Compiling rw_kernel'),null);
 assert.deepEqual(timeline([{elapsedMs:20,label:'a'},{elapsedMs:50,label:'b'}],75).map(e=>e.untilNextMs),[30,25]);
});
test('material thumbnail identity includes live source and shape, isolates unrelated material',()=>{
 const s=createPreviewMaterialStore(),m=s.createUser(s.resolve('builtin:steel-polished')),other=s.createUser(m);
 const job=(mat,shape='sphere')=>materialThumbnailJob(s.resolve(mat.id),s.sourceDrafts(),DEFAULT_LIGHTING,shape);
 const a=job(m).key,b=job(other).key;
 const fixture={id:'checker',thumbnailIdentity:'a'.repeat(64),presentation:{name:'Panel'},outputs:[{id:'color',semantic:'baseColor',encoding:'srgb8.rgb'}]};
 const doc=connectGenerator(emptyGeneratorSources(),fixture,{overrides:{},seed:3,tile:[100,200]},m.id,'gi_'+'b'.repeat(32),128,256);
 s.commitGeneratorSources(doc);
 const live=job(m).key;
 assert.notEqual(live,a);assert.equal(job(other).key,b);assert.notEqual(job(m,'box').key,live);
 s.commitGeneratorSources(setGeneratorMappingOrigin(doc,doc.instances[0].id,'uvOrigin'));
 assert.notEqual(job(m).key,live);assert.equal(job(other).key,b);
});

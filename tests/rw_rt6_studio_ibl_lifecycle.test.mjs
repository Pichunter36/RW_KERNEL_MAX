import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';

const source=readFileSync(new URL('../engine/rw_kernel_gpu/backends/d3d12_raster/raster_d3d12.cpp',import.meta.url),'utf8');

test('RT6 pure Studio + DXR prepares both full RWIB and dummy raster t0',()=>{
  const section=source.slice(source.indexOf('const bool needs_ibl=material_mode&&'),
    source.indexOf('// RC81-HF5: reuse the exact derived'));
  assert.match(section,/if\(needs_ibl\|\|[\s\S]*?ensure_studio_ibl\(\);/);
  assert.match(section,/\n        if\(material_mode&&!needs_ibl&&!empty_studio_ibl_gpu\)/);
  assert.match(section,/empty_studio_ibl_gpu=upload\(device\.Get\(\),zero,sizeof\(zero\)\)/);
  assert.doesNotMatch(section,/else if\(material_mode/);
});

test('native descriptor binding fails with a named diagnostic, never a null GetDesc',()=>{
  const start=source.indexOf('void configure_beauty_resources(bool needs_ibl,bool shadows)');
  const section=source.slice(start,source.indexOf('// RC54-HF2-F:',start));
  assert.ok(start>0);
  assert.match(section,/if\(!ibl\)throw std::runtime_error\("RW_RT6_STUDIO_IBL_BINDING_MISSING"\)/);
  assert.ok(section.indexOf('if(!ibl)')<section.indexOf('ibl->GetDesc()'));
});

test('Studio-only / HDRI / combined retain their original native mode mapping',()=>{
  assert.match(source,/beauty->lighting_mode!=1&&beauty->environment>0\.0f/);
  assert.match(source,/rt1b\.record\(list\.Get\(\)/);
});

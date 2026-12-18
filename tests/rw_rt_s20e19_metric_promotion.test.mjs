import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_ACTIVE_GROUPS,RT_DENOISE_VIEWS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';
const host=read(b+'rt1b_shared_device.h');
const pack=read(b+'rt3c2b_vendor_pack.hlsl');
const compose=read(b+'rt3c2b_compose.hlsl');
const temporal=read(b+'rt6_mean_temporal_policy.h');
const jitter=read(b+'rw_rt_subpixel_contract.h');
const smoke=read(b+'rt3d_smoke.cpp');

test('S20E_19A/B: QA000 and QA152 have identical metric spatial path but keep distinct diagnostic view identity',()=>{
 assert.match(host,/diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u\)\?84\.f/);
 assert.match(host,/frame\.relaxSpatialProbe=\(diagnosticView==0u \|\| diagnosticView==148u \|\| diagnosticView==152u \|\| diagnosticView==157u \|\| diagnosticView==158u \|\| diagnosticView==159u \|\| diagnosticView==160u \|\| diagnosticView==161u \|\| diagnosticView==163u\)\?9u/);
 assert.match(pack,/if\(DiagnosticQa==0u \|\| DiagnosticQa==157u \|\| DiagnosticQa==108u/);
 assert.match(pack,/hitScale=\(DiagnosticQa==0u \|\| DiagnosticQa==148u \|\| DiagnosticQa==152u \|\| DiagnosticQa==157u \|\| DiagnosticQa==158u \|\| DiagnosticQa==159u \|\| DiagnosticQa==160u \|\| DiagnosticQa==161u \|\| DiagnosticQa==163u\)\?0\.001f:1\.0f/);
 assert.match(temporal,/return diagnostic_view==0u \|\|/);
 assert.match(jitter,/return qa==0u \|\| qa==157u \|\| qa==158u \|\| qa==159u \|\| qa==160u \|\| qa==161u \|\| \(qa>=105u&&qa<=152u\)/);
 assert.match(host,/add\(&diagnosticView,sizeof\(diagnosticView\)\)/);
 assert.match(host,/displayOnlyExposure=diagnosticView==0u \|\|/);
 assert.match(host,/frame\.enableNrdValidation=\(\(diagnosticView>=80u/);
 assert.doesNotMatch(read(b+'rt3c2_pathtrace.hlsl'),/#include\s*["<]NRD/);
});

test('S20E_19A: sky and mixed identity bypass zero vendor sky without bypassing tone mapping',()=>{
 const fn=compose.slice(compose.indexOf('float3 rwReconstructionLinear(int2 p){'),compose.indexOf('float4 rwS20E16MetricAtlas'));
 const special=fn.indexOf('if(DebugView==0u || DebugView==152u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==160u)');
 assert(special>=0);
 const sky=fn.indexOf('CanonicalInstance.Load(int3(p,0))==0xffffffffu',special);
 const physical=fn.indexOf('return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f)',special);
 const opaque=fn.indexOf('return rwRelaxLinear(p)',special);
 const others=fn.indexOf('if(DebugView>=134u && DebugView<=152u)',special);
 assert(sky>special && physical>sky && opaque>physical && others>opaque);
 assert(fn.includes('coverage.x>0.000001f && coverage.x<0.999999f'));
 assert(fn.includes('coverage.y<0.999999f'));
 const sample=compose.slice(compose.indexOf('float4 sampleComposed(int2 p){'));
 assert(sample.includes('if(DebugView==0u || DebugView==157u || DebugView==158u || DebugView==159u || DebugView==163u || (DebugView>=105u && DebugView<=152u))'));
 assert.match(sample,/return float4\(encode\(rwReconstructionLinear\(p\)\),1\.0f\)/);
 assert.match(compose,/if\(DebugView==0u \|\| DebugView==157u \|\| DebugView==158u \|\| DebugView==159u \|\| DebugView==163u \|\| \(DebugView>=105u && DebugView<=152u\)\)\{[\s\S]*?CanonicalInstance\.Load\(int3\(q,0\)\)!=centerId/);
 assert.match(compose,/if\(DebugView>=148u && DebugView<=151u\)return rwS20E16MetricAtlas\(p\)/);
});

test('S20E_19B: RT3D proof cannot force incompatible internal shader 0 and validates physical GPU output',()=>{
 assert.doesNotMatch(smoke,/SetEnvironmentVariableW\(L"RW_GPU_RT3C2_QA_VIEW",L"0"\)/);
 assert.match(smoke,/SetEnvironmentVariableW\(L"RW_GPU_RT3C2_QA_VIEW",nullptr\)/);
 assert.match(smoke,/RC83_RT3D_INTERNAL_SHADER_OVERRIDE_FORBIDDEN/);
 assert.match(smoke,/expectedNrdFrames\[8\]=\{0,1,2,0,0,0,1,0\}/);
 assert.match(smoke,/expectedNrdResets\[8\]=\{1,0,0,1,1,1,0,1\}/);
 assert.match(smoke,/nrdGpuDispatches=/);
 assert.match(smoke,/RC83_RT3D_OPAQUE_BLACK_GPU_OUTPUT/);
 assert.match(smoke,/rt3d_black_gpu_frame\.ppm/);
 assert.match(smoke,/RC83_RT3D_NO_RELAX_GPU_IMAGE_CHANGE/);
});

test('S20E_19C: four artist backends only, archived QA remains addressable and native-only is vendor-free',()=>{
 assert.deepEqual(RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(v=>v.id)),[158,105,106,107]);
 assert.deepEqual(RT_DENOISE_VIEWS.map(v=>v[0]),Array.from({length:164},(_,i)=>i));
 for(const id of [125,126,132,133,134,148,149,150,151,152])assert(validDenoiseView(id));
 const panel=read('ui/modules/rw-rt-quality/panel.js');
 assert.match(panel,/nativeOnly&&!\(\[106,107,125,126,132\]\.includes\(id\)\)/);
 assert.match(panel,/if\(nativeOnly\)return;nativeOnly=true;debugView=106/);
 assert.doesNotMatch(panel,/S20E17 QA148-151: four-panel/);
 assert.doesNotMatch(panel,/btn\.append\(el\('span','rw-rt-quality-diag-number'/);
 assert.doesNotMatch(panel,/storage\?\.setItem\([^,]+,\s*debugView/);
 const recon=read(b+'rw_rt_reconstruction_contract.h');
 assert.match(recon,/view==kRwSpatialView\?Backend::RwSpatial/);
 assert.match(recon,/view==kRawFp32View\?Backend::RawFp32/);
});

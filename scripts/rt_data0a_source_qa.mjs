/** GPU-only executable Render Data Contract + source census; does not measure RTX pixels. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const ROOT=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=(p)=>readFileSync(join(ROOT,p),'utf8');
const b='engine/rw_kernel_gpu/backends/rt_beauty/';
export function sourceQa(){
 const contract=JSON.parse(read('engine/rw_kernel_gpu/contracts/rt_data_contract_0_1.json'));
 const integrator=read(b+'rt1b_shared_device.h');
 const raygen=read(b+'rt3c2_pathtrace.hlsl');
 const adapter=read(b+'rt3c2b_vendor_pack.hlsl');
 const compose=read(b+'rt3c2b_compose.hlsl');
 const profile=read(b+'rw_rt_interactive_policy.h');
 const memory=read('engine/rw_kernel_gpu/backends/d3d12_raster/rw_s20f0b_memory_telemetry.h');
 const named=new Map([...integrator.matchAll(/emit\("([^"]+)"/g)].map(x=>[x[1],true]));
 // Loop-enumerated resources use const char* local names rather than emit literal.
 for(const x of integrator.matchAll(/"(rt\.(?:aov|sample|canonical)\d)"/g)) named.set(x[1],true);
 const signals=contract.logicalSignals.map(s=>({id:s.id,exists:!!s.resource&&named.has(s.resource),evidence:s.evidence}));
 const missing=[];
 const test=(id,ok)=>{if(!ok)missing.push(id);return {id,pass:!!ok};};
 const checks=[
  test('GPU_ONLY_CONTRACT',contract.scope==='RW_KERNEL_GPU_ONLY'&&contract.aliasingApproved===false),
  test('KNOWN_AOVS_ENUMERATED',signals.filter(s=>s.evidence.startsWith('SOURCE_VERIFIED')).every(s=>s.exists)),
  test('UNIMPLEMENTED_FEATURES_NOT_INVENTED',signals.filter(s=>s.evidence==='NOT_IMPLEMENTED').every(s=>!s.exists)),
  test('METRIC_DEPTH_GUIDE',raygen.includes('if(rt6Qa==86u)RW_RT3B_ViewZ[pixel]=physicalViewZ*0.001f')),
  test('DIRECT_CURRENT_SAMPLE_NRDS',adapter.includes('DiagnosticQa==153u')&&adapter.includes('d.xyz=DiffuseMean.Load')&&profile.includes('kInteractiveVendorPackQa=153u')),
  test('NO_PROGRESSIVE_INTERACTIVE_HDR_BLEND',raygen.includes('rwRt3bQaView()==86u')&&raygen.includes('LinearHDRAccum[pixel]=float4(radiance,1.0f)')),
  test('NRD_PREV_FRAME_REPROJECTION',integrator.includes('nrd_temporal_.plan(staticContentHash')&&integrator.includes('on_gpu_fence_completed()')),
  test('FENCE_COMMITTED_INTERACTIVE_CLOCK',integrator.includes('if(pending_interactive_)')&&integrator.includes('++interactive_frame_index_')),
  test('GPU_ONLY_PROFILE_OPT_IN',integrator.includes('RW_GPU_RT_RENDER_PROFILE')&&profile.includes('Profile::Interactive')),
  test('GPU_PROFILE_CAPTURE_JSON',memory.includes('INTERACTIVE_RT')&&memory.includes('stochasticSampleIndex')&&memory.includes('nrdHistoryReset')),
  test('COMPOSITOR_PRESENT_REUSED',compose.includes('rwReconstructionLinear(int2 p)')&&integrator.includes('finalColor=relax_composed_.Get()')),
  test('NO_PHYSICAL_ALIASING',!integrator.includes('CreatePlacedResource')&&!integrator.includes('D3D12_RESOURCE_BARRIER_TYPE_ALIASING')),
  test('NOT_UNSAFE_ASSERTION',contract.pixelParityVerified===false&&!contract.logicalSignals.some(s=>s.id==='DLSS_RR_COMPLETE_GUIDES'&&s.evidence==='SOURCE_VERIFIED')),
 ];
 return {contract:'RW_KERNEL_GPU_RT_DATA_0A_SOURCE_QA_0.1',status:missing.length?'FAIL':'PASS',
  sourceOnly:true,windowsRtxVerified:false,pixelParityVerified:false,aliasingApproved:false,
  total:checks.length,passed:checks.length-missing.length,failed:missing.length,errors:missing,checks,
  signals:signals.map(s=>({...s,exists:s.exists}))};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const q=sourceQa(),path=join(ROOT,'build','rt_data0a_source_qa.json');
 mkdirSync(dirname(path),{recursive:true});writeFileSync(path,JSON.stringify(q,null,2)+'\n');
 console.log(`[${q.status}] RT_DATA_0A ${q.passed}/${q.total} -> ${path}`);
 if(q.status!=='PASS'){for(const e of q.errors)console.error('[FAIL] '+e);process.exitCode=1;}
}

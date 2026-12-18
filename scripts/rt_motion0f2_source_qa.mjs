/** RT_MOTION_0F-2 source-only gates; never substitute for DXC/RTX acceptance. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function checks({host,ray,panel,bridge,reference}) {
 const cases=[
 ['MAIN_PROMOTED_50PCT',ray.includes('matchedIdentityWeight>=0.5f')&&ray.includes('const bool acceptedIdentity=')],
 ['OLD_ANY_TAP_SOURCE_AVAILABLE',ray.includes('#if defined(RW_RT_MOTION_0E_ANY_TAP_ROLLBACK)')&&ray.includes('const bool acceptedIdentity=reprojectedIdentity;')],
 ['TEST_GENERIC_BUTTON',panel.includes("'TEST'")&&!panel.includes('TEST MOTION')],
 ['PROMOTED_DEPTH_IN_MAIN',ray.includes('reprojectedIdentity=acceptedIdentity && matchedDepthWeight>=0.5f;')&&ray.includes('RW_RT_MOTION_0F1_NO_DEPTH_ROLLBACK')],
 ['PREVIOUS_DEPTH_METRES',ray.includes('const float expectedPreviousZ=currentViewZ+motion.z;')&&ray.includes('RW_RT3B_ViewZ[pixel]')],
 ['DEPTH_TOLERANCE_FINITE',ray.includes('const float depthTolerance=max(0.025f,0.01f*expectedPreviousZ);')&&ray.includes('isfinite(storedPreviousZ)')],
 ['DEPTH_MATCH_ONLY_SAME_INSTANCE',ray.indexOf('matchedDepthWeight+=wx*wy')>ray.indexOf('if(candidateId==currentId)')],
 ['T8_TYPED_SRV',ray.includes('RW_RT6_PreviousViewZ : register(t8)')&&host.includes('depthSrv.Format=DXGI_FORMAT_R32_FLOAT;')],
 ['NO_EXTRA_ROOT_DWORDS',host.includes('ranges[1].NumDescriptors=6u;')&&host.includes('p[8].Constants.Num32BitValues=rt3c2b_enabled_?24u:20u;')],
 ['DEPTH_ALLOCATED_INTERACTIVE_ONLY',host.includes('if(depthHistoryLane && !rt6_previous_viewz_)')&&host.includes('device_->CreateShaderResourceView(nullptr,&depthSrv,h);')],
 ['PREVIOUS_DEPTH_COPIED_AFTER_RAYS',host.indexOf('list->CopyResource(rt6_previous_viewz_.Get(),rt3b_aov_[3].Get())')>host.indexOf('list->DispatchRays(&rays);')],
 ['FENCED_DEPTH_READY',host.includes('if(pending_test_depth_)test_depth_ready_=true;')&&host.includes('(!depthHistoryLane || test_depth_ready_)')],
 ['NO_GEOMETRY_AS_CONFIDENCE',!host.includes('matchedIdentityWeight')&&!bridge.includes('matchedIdentityWeight')&&!bridge.includes('matchedDepthWeight')],
 ['AA_OFF_SHARES_MAIN_COMPOSE',host.includes('(interactive_active_ && (diagnosticView>=153u && diagnosticView<=156u ||')&&host.includes('rw_rt_int2::candidate(diagnosticView))))?0u:')],
 ['HDRI_RADIUS_PROFILE_PARITY',(host.match(/diagnosticView>=153u && diagnosticView<=156u/g)||[]).length>=5],
 ['AA_INDEPENDENT',panel.includes("['OFF','OFF',true")&&panel.includes("['ADAPTIVE','ADAPTIVE · LEGACY',true")],
 ['REFERENCE_MATH_PARITY',reference.includes('0.025f,0.01f*expected')&&reference.includes('depthWeight>=0.5f')],
 ];
 return cases.map(([id,ok])=>({id,status:ok?'PASS':'FAIL'}));
}
export function run(){const dir='engine/rw_kernel_gpu/backends/rt_beauty/';const data={
 host:read(dir+'rt1b_shared_device.h'),ray:read(dir+'rt3c2_pathtrace.hlsl'),
 panel:read('ui/modules/rw-rt-quality/panel.js'),
 bridge:read(dir+'rt3c2b_nrd_bridge.cpp'),
 reference:read(dir+'rt_motion0f2_depth_contract.h')};
 const cases=checks(data);return {contract:'RW_GPU_RT_MOTION0F2_0.1',status:cases.every(c=>c.status==='PASS')?'PASS':'FAIL',
 sourceOnly:true,windowsDxcVerified:false,windowsRtxVerified:false,passed:cases.filter(c=>c.status==='PASS').length,tests:cases.length,cases};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=run();console.log(`[${report.status}] RT_MOTION_0F-2 source ${report.passed}/${report.tests}`);
 for(const c of report.cases)if(c.status!=='PASS')console.error('[FAIL]',c.id);
 if(report.status!=='PASS')process.exitCode=1;
}

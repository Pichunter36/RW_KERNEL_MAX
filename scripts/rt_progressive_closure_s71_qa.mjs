/** S20F71: Progressive user-facing closure and REBLUR/Spatial source invariants.
 * This test is source-only; hardware/DXC acceptance remains open.
 */
import {readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const read=p=>readFileSync(join(root,p),'utf8');
export function sources(){return {
 ui:read('ui/modules/rw-rt-quality/policy.js'),panel:read('ui/modules/rw-rt-quality/panel.js'),
 host:read(base+'rt1b_shared_device.h'),pack:read(base+'rt3c2b_vendor_pack.hlsl'),
 compose:read(base+'rt3c2b_compose.hlsl'),ray:read(base+'rt3c2_pathtrace.hlsl'),
 recon:read(base+'rw_rt_reconstruction_contract.h'),
 };}
export function checks(x){
 const active=x.ui.slice(x.ui.indexOf('export const RT_DENOISE_ACTIVE_GROUPS='));
 const meanIf=x.pack.slice(x.pack.indexOf('if(DiagnosticQa==0u'),x.pack.indexOf('    if(DiagnosticQa==162u)'));
 const spatial=x.compose.slice(x.compose.indexOf('float3 rwReconstructMean('),x.compose.indexOf('float rwRelaxEdgeReliability('));
 const cases=[
  ['PROGRESSIVE_PUBLIC_FOUR',active.includes("id:158,label:'NVIDIA RELAX'")&&active.includes("id:105,label:'NVIDIA REBLUR'")&&active.includes("id:106,label:'RW Spatial'")&&active.includes("id:107,label:'RAW FP32'")&&[0,152,157,159,160,161,162,163].every(id=>!active.includes(`id:${id},label:`))],
  ['DEFAULT_158',x.panel.includes('advancedOpen=false,debugView=158,nativeOnly=false')&&x.panel.includes('progressiveDebugView=158')],
  ['INTERACTIVE_QA0_STAYS',x.ui.includes('RT_INTERACTIVE_LANES=INT0_QA')&&x.panel.includes("if(id==='INTERACTIVE_RT'){progressiveDebugView=debugView;debugView=0")],
  ['REBLUR_SAMPLE_RGB_NOT_MEAN',x.pack.includes('float4 d=SampleDiffuse.Load(int3(p,0))')&&x.pack.includes('float4 s=SampleSpecular.Load(int3(p,0))')&&!meanIf.includes('DiagnosticQa==105u')&&meanIf.includes('DiagnosticQa==108u')],
  ['REBLUR_PAIRED_MM',x.pack.includes('REBLUR_FrontEnd_GetNormHitDist(max(s.w,0.0f)')&&x.pack.includes('REBLUR_FrontEnd_PackRadianceAndNormHitDist(s.xyz,sh,true)')],
  ['MATCHED_ESTIMATOR',x.host.includes('(diagnosticView==105u || diagnosticView==106u || diagnosticView==157u || diagnosticView==158u || diagnosticView==159u || diagnosticView==160u)?84.25f:')&&x.ray.includes('specHitT=rwRt6ProgressiveVndfStudioCandidate()?dedicatedSpecHitT:pathHitT;')],
  ['OLD_RAW_STAYS',x.host.includes('(diagnosticView==107u)?56.f:')||x.host.includes('(diagnosticView==107u)?56.f')],
  ['SPATIAL_GEOMETRIC_GATES',spatial.includes('CanonicalInstance.Load(int3(q,0))!=centerId')&&spatial.includes('IdentityAnchor.Load(int3(q,0))!=IdentityAnchor.Load(int3(p,0))')&&spatial.includes('if(dot(centerFace,normalize(geometry.xyz))<0.65f)continue;')],
  ['SPATIAL_EXCLUDE_CENTER_AND_HIGH_NEIGHBOR',spatial.includes('if((x!=0 || y!=0) && all(isfinite(raw)))')&&spatial.includes('(otherLumSum-otherLumMax)/float(otherCount-1u)')],
  ['SPATIAL_BOUNDED_GUARD',spatial.includes('otherCount>=4u && comparableBrightCount<=1u')&&spatial.includes('const float trigger=0.06f+1.75f*baseline;')&&spatial.includes('const float limit=0.05f+1.45f*baseline;')],
  ['NO_CROSS_INSTANCE_FALLBACK',spatial.includes('centerCoverage.y<0.999999f)return center;')&&x.compose.includes('return max(PhysicalMeanHDR.Load(int3(p,0)).rgb,0.0f);')],
  ['QA159_HYBRID_UNCHANGED',x.compose.includes('return lerp(nrdSpec,stableMean,weight);')&&x.compose.includes('const float weight=0.72f*polish*settled*settled*(3.0f-2.0f*settled);')],
  ['RAW_NO_SPATIAL',x.compose.includes('const bool filter=(DebugView==106u);')],
  ['ABI_UNMODIFIED',x.recon.includes('kReblurView=105, kRwSpatialView=106, kRawFp32View=107')],
 ];
 return cases.map(([id,ok])=>({id,ok}));
}
export function run(x=sources()){const a=checks(x);for(const v of a)if(!v.ok)console.error('[FAIL] CLOSURE',v.id);
 console.log(`[CLOSURE] ${a.filter(v=>v.ok).length}/${a.length}`);return a.every(v=>v.ok);}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))if(!run())process.exitCode=1;

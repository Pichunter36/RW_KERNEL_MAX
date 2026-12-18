/** S20F72 final Progressive QA158/REBLUR/RW Spatial test, source-only. */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rd=path=>readFileSync(join(root,path),'utf8');
export const sources=()=>({
 policy:rd('ui/modules/rw-rt-quality/policy.js'),panel:rd('ui/modules/rw-rt-quality/panel.js'),
 compose:rd('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_compose.hlsl'),
 pack:rd('engine/rw_kernel_gpu/backends/rt_beauty/rt3c2b_vendor_pack.hlsl')
});
export const checks=s=>{
 const active=s.policy.slice(s.policy.indexOf('export const RT_DENOISE_ACTIVE_GROUPS='));
 const reblur=s.compose.slice(s.compose.indexOf('float3 rwReblurSpecularPinholeGuard('),s.compose.indexOf('float3 rwReconstructionLinear('));
 const spatial=s.compose.slice(s.compose.indexOf('float3 rwReconstructMean('),s.compose.indexOf('float rwRelaxEdgeReliability('));
 const cases=[
  ['PUBLIC_QA158_ONLY',active.includes("id:158,label:'NVIDIA RELAX'")&&!active.includes("id:159,label:'NVIDIA RELAX'")&&[105,106,107].every(id=>active.includes(`id:${id},label:`))],
  ['DEFAULT_QA158',s.panel.includes('advancedOpen=false,debugView=158,nativeOnly=false')&&s.panel.includes('progressiveDebugView=158')],
  ['NO_HYBRID_IN_QA158',s.compose.includes('if(DebugView==159u || DebugView==160u)')&&s.compose.includes('return rwRelaxLinear(p)+rwPrimaryEmission(p);')&&s.compose.includes('return lerp(nrdSpec,stableMean,weight);')],
  ['REBLUR_NO_GLOBAL_BLUR',reblur.includes('brightCount<6u')&&reblur.includes('return denoised;')&&reblur.includes('return lerp(denoised,brightSum/float(brightCount),0.65f);')],
  ['REBLUR_REQUIRES_RAW_EVIDENCE',reblur.includes('AccumulatedSpecularFP32.Load(int3(p,0))')&&reblur.includes('rawLum<max(0.20f,centerLum*1.70f)')],
  ['REBLUR_REQUIRES_STABLE_GUIDES',reblur.includes('CanonicalInstance.Load(int3(q,0))!=id')&&reblur.includes('IdentityAnchor.Load(int3(q,0))!=anchor')&&reblur.includes('dot(n,normalize(guide.xyz))<0.965f')],
  ['REBLUR_QA105_ONLY',s.compose.includes('(DebugView==105u ? rwReblurSpecularPinholeGuard(p) :')],
  ['SPATIAL_INDEPENDENT_NEIGHBOR',spatial.includes('otherLumSum-otherLumMax')&&spatial.includes('comparableBrightCount+=(lum>=0.60f*centerLum)?1u:0u;')],
  ['SPATIAL_STRONG_ISOLATION',spatial.includes('otherCount>=4u && comparableBrightCount<=1u')&&spatial.includes('0.06f+1.75f*baseline')&&spatial.includes('0.05f+1.45f*baseline')],
  ['SPATIAL_NO_CROSS_OBJECT',spatial.includes('CanonicalInstance.Load(int3(q,0))!=centerId')&&spatial.includes('centerCoverage.y<0.999999f)return center')],
  ['RAW_STAYS',s.compose.includes('const bool filter=(DebugView==106u);')],
  ['REBLUR_PAIRED_SAMPLES',!s.pack.includes('DiagnosticQa==105u || DiagnosticQa==108u')],
 ];return cases.map(([id,ok])=>({id,ok}));
};
export const run=(s=sources())=>{const a=checks(s);for(const x of a)if(!x.ok)console.error('[FAIL] S72',x.id);
 console.log(`[S72] ${a.filter(x=>x.ok).length}/${a.length}`);return a.every(x=>x.ok);};
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))if(!run())process.exitCode=1;

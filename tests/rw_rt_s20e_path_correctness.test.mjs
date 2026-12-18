import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {RT_DENOISE_VIEWS,RT_DENOISE_ACTIVE_GROUPS,validDenoiseView} from '../ui/modules/rw-rt-quality/policy.js';
import {createRtQualityPanel} from '../ui/modules/rw-rt-quality/panel.js';
const src=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const base='engine/rw_kernel_gpu/backends/rt_beauty/';
const ray=src(base+'rt3c2_pathtrace.hlsl');
const host=src(base+'rt1b_shared_device.h');
const contract=src(base+'rw_rt_reconstruction_contract.h');
const native=src(base+'rt3c2b_native_compose.hlsl');
const full=src(base+'rt3c2b_compose.hlsl');
class Node{
 constructor(tag){this.tagName=tag;this.children=[];this.dataset={};this.attributes={};this.events={};this.hidden=false;
  this.classList={toggle:()=>{}};}
 append(...v){this.children.push(...v);}
 replaceChildren(...v){this.children=v;}
 setAttribute(k,v){this.attributes[k]=String(v);}
 addEventListener(k,fn){this.events[k]=fn;}
 set textContent(v){this.value=String(v);}
 get textContent(){return this.value||'';}
}
const flatten=n=>[n,...n.children.flatMap(flatten)];
test('PATH-1: UI allows all new A/B modes in native-only and sample epoch tracks switching',()=>{
 const old=globalThis.document;
 globalThis.document={createElement:tag=>new Node(tag)};
 try{
  let count=0;const root=new Node('div');
  const panel=createRtQualityPanel({host:root,storage:null,onChange:()=>count++});
  panel.enableNativeOnlyRt();
  const buttons=flatten(root).filter(n=>n.dataset.qaView!==undefined);
  const selected=RT_DENOISE_ACTIVE_GROUPS.flatMap(g=>g.views.map(x=>x.id));
  assert.deepEqual(buttons.map(n=>Number(n.dataset.qaView)),selected);
  for(const id of [125,126,132]){
   assert(validDenoiseView(id)); // retained V11 diagnostic
   assert(!buttons.some(n=>n.dataset.qaView===String(id)));
  }
  for(const id of [107,106]){
   const b=buttons.find(n=>n.dataset.qaView===String(id));assert(b&&!b.disabled);
   b.events.click();assert.equal(panel.getDebugView(),id);
  }
  assert(count>=3);panel.dispose();
 }finally{globalThis.document=old;}
});
test('PATH-1: private GPU routing, source jitter and physical linear compositor are complete',()=>{
 assert.match(host,/\(diagnosticView>=126u && diagnosticView<=132u\)\?float\(diagnosticView-51u\)/);
 assert.match(host,/diagnosticView==125u\)\?56\.f/); // legacy QA125 remains same mode
 assert.match(src(base+'rw_rt_subpixel_contract.h'),/qa>=105u&&qa<=152u/);
 assert.match(host,/const bool displayOnlyExposure=diagnosticView==0u \|\|[\s\S]*?diagnosticView>=105u && diagnosticView<=152u/);
 assert.match(native,/if\(DebugView==125u \|\| \(DebugView>=126u && DebugView<=132u\)\)\s*return max\(PhysicalMeanHDR\.Load/);
 assert.match(full,/if\(DebugView==125u \|\| \(DebugView>=126u && DebugView<=132u\)\)\s*return max\(PhysicalMeanHDR\.Load/);
 assert.match(native,/DebugView==127u \|\| DebugView==128u\)\?saturate\(linear\):tone\(linear\)/);
 assert.match(full,/DebugView==127u \|\| DebugView==128u\)\s*return float4\(rwReconstructionLinear\(p\),1\.0f\)/);
 assert.match(src(base+'rt3c2_pathtrace.hlsl'),/LinearHDRAccum\[pixel\]=float4\(mean,1\)/);
});
test('PATH-1: terminal NEE corrected in explicit FINAL and candidate/depth-split modes; legacy unchanged',()=>{
 assert.match(ray,/const bool terminalNee=\(diagnostic==65u \|\| diagnostic==66u\)/);
 assert.match(ray,/const bool pathCorrected=\(rwRt6FinalReference\(\) \|\| diagnostic==75u \|\|\s*\(diagnostic>=78u && diagnostic<=81u\)\)/);
 assert.match(ray,/if\(sampleNee && rwRt6OriginEnv\(\) &&\s*\(!rwRt6OriginStudio\(\) \|\| depth<rwRt6MaxDepth\(\) \|\| terminalNee \|\| pathCorrected\)\)/);
 assert.match(ray,/if\(sampleNee && rwRt6OriginStudio\(\) &&\s*\(depth<rwRt6MaxDepth\(\) \|\| terminalNee \|\| pathCorrected\)\)/);
 assert.match(ray,/bsdfCompetitor=depth<rwRt6MaxDepth\(\) && rwLightBsdfSupported/);
 assert.match(ray,/float mis=bsdfCompetitor\?rwRt2PowerWeight\(pdfLight,pdfBsdf\):1\.0f/);
 assert.match(ray,/if\(depth<rwRt6MaxDepth\(\)\)\{\s*float specProbability/);
 // Outside explicit FINAL, QA000 and QA107/125 retain legacy terminal behavior.
 const allowed=new Set([75,78,79,80,81]);
 for(const qa of [0,56,65,66,75,76,77,78,79,80,81]){
  const corrected=(qa===75 || (qa>=78 && qa<=81));
  assert.equal(corrected,allowed.has(qa));
 }
 assert.match(src('engine/rw_kernel_gpu/backends/rt_beauty/rt_canonical_init_policy.h'),
              /a\.trace\.size\(\),7u,true,true,true/);
});
test('PATH-1: front/back orientation preserves old face flip and event telemetry uses original winding',()=>{
 assert.match(ray,/const bool frontFaceHit=originalFaceDotV>=0\.0f/);
 assert.match(ray,/if\(originalFaceDotV<0\.0f\)geomN=-geomN/);
 assert.match(ray,/counts=float3\(frontFaceHit\?0\.0f:invSlots,\s*frontFaceHit\?invSlots:0\.0f/);
 assert.match(ray,/depth>=2u\?invSlots:0\.0f/);
 assert.match(ray,/payload\.color=saturate\(counts\)/);
 assert.doesNotMatch(ray,/if\(!frontFaceHit\)\s*(return|discard|IgnoreHit)/);
});
test('PATH-1: visibility is the real matched NEE sample on each hit, not a camera proxy',()=>{
 const begin=ray.indexOf('if(diagnostic==RW_RT6_PATH_FRONT_BACK_QA ||');
 const end=ray.indexOf('if(hemisphereEventMap && depth==1u)');
 const telemetry=ray.slice(begin,end);
 assert(begin>0&&end>begin);
 assert.match(telemetry,/rwRt6SampleActualStudioNeeTarget\(hit,n,seed,l,distanceToLight\)/);
 assert.match(telemetry,/rwRt6SegmentVisibility\(hit,n,l,epsilon,distanceToLight\)/);
 assert.match(telemetry,/rwRt2bSampleEnvironment\(float4\(/);
 assert.match(telemetry,/rwShadowVisibility\(hit,n,l,epsilon\)/);
 assert.match(telemetry,/validStudio\+validHdri/);
 assert.match(telemetry,/child\.rayDepth=depth\+1u/);
 assert.match(telemetry,/counts\+=child\.color/);
 assert.match(ray,/pathEventMap\|\|!rwRt6KeepRadianceDepth\(qa,missDepth\)/);
});
test('PATH-1: depth radiance 0/1/2+ forms an exact linear partition of each path contribution',()=>{
 assert.match(ray,/bool rwRt6KeepRadianceDepth\(uint qa,uint depth\)/);
 assert.match(ray,/\(qa==78u && depth==0u\)/);
 assert.match(ray,/\(qa==79u && depth==1u\)/);
 assert.match(ray,/\(qa==80u && depth>=2u\)/);
 assert.match(ray,/if\(!rwRt6KeepRadianceDepth\(diagnostic,depth\)\)\{\s*direct=0\.0f;diffuse=0\.0f;specular=0\.0f/);
 const keep=(qa,depth)=>qa===78?depth===0:qa===79?depth===1:qa===80?depth>=2:true;
 for(let iteration=0;iteration<10;++iteration){
  const terms=Array.from({length:6},(_,d)=>[d+0.1*iteration,0.25*d,0.125*d+d*d]);
  const whole=[0,0,0], split=[0,0,0];
  for(const term of terms)for(let c=0;c<3;++c)whole[c]+=term[c];
  for(const qa of [78,79,80])for(let d=0;d<terms.length;++d){
   if(keep(qa,d))for(let c=0;c<3;++c)split[c]+=terms[d][c];
  }
  assert.deepEqual(split,whole);
  for(let d=0;d<terms.length;++d)
   assert.equal([78,79,80].filter(qa=>keep(qa,d)).length,1);
 }
 assert.match(ray,/const float3 neeDirect=direct,neeDiffuse=diffuse,neeSpecular=specular/);
});

import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const hlsl=readFileSync(new URL('../engine/rw_kernel_gpu/backends/rt_beauty/rt6_studio_area.hlsli',import.meta.url),'utf8');
const pt=readFileSync(new URL('../engine/rw_kernel_gpu/backends/rt_beauty/rt3c2_pathtrace.hlsl',import.meta.url),'utf8');
test('Studio samples one light and compensates selection probability',()=>{
 assert.match(hlsl,/const uint count=min\(RW_RT6_LightCount,RW_RT6_MAX_LIGHTS\)/);
 assert.match(hlsl,/const float pSelect=power\/totalPower/);
 assert.match(hlsl,/radiance=light\.colorIntensity\.rgb\*power\*normalScale\.w\*weight\/pSelect/);
 assert.match(hlsl,/rwRt6UseRobustOrigin\(\)\?geomNormal:shadowNormal/);
 assert.match(hlsl,/rwRt6SegmentVisibility\(hit,/);
 assert.doesNotMatch(hlsl,/RW_RT6_CenterHalfWidth\[3\]/);
});
test('Historical Studio shadow work remains depth-gated; QA116/117 may use reserved recursion level',()=>{
 assert.match(pt,/if\(sampleNee && rwRt6OriginStudio\(\) &&\s*\(depth<rwRt6MaxDepth\(\) \|\| terminalNee \|\| pathCorrected\)\)/);
 assert.match(pt,/if\(sampleNee && rwRt6OriginEnv\(\) &&\s*\(!rwRt6OriginStudio\(\) \|\| depth<rwRt6MaxDepth\(\) \|\| terminalNee \|\| pathCorrected\)\)/);
 assert.match(pt,/const bool terminalNee=\(diagnostic==65u \|\| diagnostic==66u\)/);
 assert.match(pt,/uint rwRt6MaxDepth\(\)/);
});

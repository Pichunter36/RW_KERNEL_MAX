import test from 'node:test';
import assert from 'node:assert/strict';
import {run,checks} from '../scripts/rt_motion0f2_source_qa.mjs';
test('RT_MOTION_0F-2 gates reject missing depth comparisons, invalid compositing and rollback loss',async()=>{
 const fs=await import('node:fs');
 const root=new URL('../',import.meta.url);
 const read=p=>fs.readFileSync(new URL(p,root),'utf8');
 const dir='engine/rw_kernel_gpu/backends/rt_beauty/';
 const data={host:read(dir+'rt1b_shared_device.h'),ray:read(dir+'rt3c2_pathtrace.hlsl'),
  panel:read('ui/modules/rw-rt-quality/panel.js'),bridge:read(dir+'rt3c2b_nrd_bridge.cpp'),
  reference:read(dir+'rt_motion0f2_depth_contract.h')};
 for(const [field,needle] of [['ray','matchedDepthWeight+=wx*wy;'],
  ['ray','RW_RT_MOTION_0E_ANY_TAP_ROLLBACK'],
  ['host','(interactive_active_ && (diagnosticView>=153u && diagnosticView<=156u ||'],
  ['host','if(pending_test_depth_)test_depth_ready_=true;']]){
  const mutated={...data,[field]:data[field].replaceAll(needle,'REMOVED_BY_TEST')};
  assert(checks(mutated).some(c=>c.status==='FAIL'),field+'/'+needle);
 }
});

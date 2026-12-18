import test from 'node:test';
import assert from 'node:assert/strict';
import {sources,checks,run} from '../scripts/rt_specular_firefly0a3_source_qa.mjs';
const s=sources();
const status=(src,id)=>checks(src).find(c=>c.id===id)?.status;
for(const [title,key,from,to,id] of [
 ['main must use anti-firefly','policy','return interactive ? kTestAntiFireflyProbe : normalProbe;','return interactive ? kProductionMotionProbe : normalProbe;','MAIN_ACCEPTED'],
 ['not progressive','policy','return interactive ?','return !interactive ?','PROGRESSIVE_ISOLATED'],
 ['both lanes relay 14','host','rw_rt_specular_firefly0a3::select_probe(true,diagnosticView,frame.relaxSpatialProbe)','rw_rt_specular_firefly0a3::kProductionMotionProbe','BOTH_LANES_TRANSPORT_14'],
 ['do not bypass validation','bridge','if(!rw_rt6_relax_spatial_probe::valid(frame->relaxSpatialProbe))','if(false)','FAIL_CLOSED_INVALID_PROBE'],
 ['preserve NRD motion','bridge','rw_rt6_nrd_camera_motion::apply(settings,frame->relaxSpatialProbe,frame->width,frame->height)','rw_rt6_nrd_camera_motion::apply(settings,requestedProbe,frame->width,frame->height)','ORIGINAL_NRDMOTION_PRESERVED'],
 ['actual vendor flag','bridge','relax.enableAntiFirefly=requestedAntiFirefly;','relax.enableAntiFirefly=false;','VENDOR_ANTIFIREFLY_WRITE'],
 ['no hardwired flag','policy','!enable_antifirefly(13u) && enable_antifirefly(14u)','enable_antifirefly(13u) && enable_antifirefly(14u)','NO_TEST_FLAG_FOR_BASE'],
 ['settings before dispatch','bridge','b.integration.SetDenoiserSettings(kRelaxId,&relax)','b.integration.SetDenoiserSettings(kRelaxId,nullptr)','SET_SETTINGS_AFTER_WRITE'],
 ['do not reenable moving edge','aa','kEnableMovingEdgeExperiment=false;','kEnableMovingEdgeExperiment=true;','MOVING_EDGE_DORMANT_AB_ONLY'],
 ['preserve temporal main id','int0','MAIN_TEMPORAL:153,TEST_OFF:155,TEST_TEMPORAL:156','MAIN_TEMPORAL:156,TEST_OFF:155,TEST_TEMPORAL:156','TEST_TRANSPORT_STILL_156'],
 ['do not break abi','vendor','kAbi=0x83c2b00cu;','kAbi=0x83c2b00du;','PRIVATE_ABI_PINNED'],
 ])test('negative: '+title,()=>{
 assert.ok(s[key].includes(from),`fixture missing: ${title}`);
 assert.equal(status({...s,[key]:s[key].replace(from,to)},id),'FAIL',title);
});

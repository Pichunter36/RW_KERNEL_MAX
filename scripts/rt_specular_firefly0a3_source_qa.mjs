/** S20F50 / RT_SPECULAR_FIREFLY_0A-3 source proof, not Windows DXC/RTX. */
import {readFileSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const rt='engine/rw_kernel_gpu/backends/rt_beauty/';
const read=x=>readFileSync(join(root,x),'utf8');
export function sources(){return {
 policy:read(rt+'rt_specular_firefly0a3_policy.h'),
 probe:read(rt+'rt6_relax_spatial_probe.h'),
 bridge:read(rt+'rt3c2b_nrd_bridge.cpp'),
 host:read(rt+'rt1b_shared_device.h'),
 aa:read(rt+'rt_aa0e3_lane_policy.h'),
 panel:read('ui/modules/rw-rt-quality/panel.js'),
 modes:read('ui/modules/rw-rt-quality/policy.js'),int0:read('ui/modules/rw-rt-quality/interactive_int0.js'),
 vendor:read(rt+'rt3c2b_private_bridge.h'),
 };
}
export function checks(s){const {policy,probe,bridge,host,aa,panel,modes,int0,vendor}=s;
 return [
 ['MAIN_ACCEPTED',policy.includes('return interactive ? kTestAntiFireflyProbe : normalProbe;')&&policy.includes('select_probe(true,153u,0u)==14u')],
 ['PROGRESSIVE_ISOLATED',policy.includes('return interactive ?')&&policy.includes('select_probe(false,156u,9u)==9u')],
 ['ONLY_TEST_155_156',policy.includes('is_test_qa(155u) && is_test_qa(156u)')],
 ['BASE_PROBE_13_IDENTICAL',policy.includes('baseline_probe(14u)==13u')&&policy.includes('baseline_probe(13u)==13u')],
 ['NO_TEST_FLAG_FOR_BASE',policy.includes('!enable_antifirefly(13u) && enable_antifirefly(14u)')],
 ['PRIVATE_14_VALID',probe.includes('mode==kInteractive25DMotion')&&probe.includes('mode==14u')],
 ['RETAIN_METRIC_13_MAIN',(host.includes('if(interactive)frame.relaxSpatialProbe=')&&host.includes('rw_rt_specular_firefly0a3::select_probe(true,diagnosticView,frame.relaxSpatialProbe);'))&&policy.includes('baseline_probe(14u)==13u')],
 ['BOTH_LANES_TRANSPORT_14',(host.includes('if(interactive)frame.relaxSpatialProbe=')&&host.includes('rw_rt_specular_firefly0a3::select_probe(true,diagnosticView,frame.relaxSpatialProbe);'))&&policy.includes('select_probe(true,155u,0u)==14u')],
 ['PRIVATE_ABI_PINNED',vendor.includes('kAbi=0x83c2b00cu;')&&!vendor.includes('enableAntiFirefly')],
 ['FAIL_CLOSED_INVALID_PROBE',bridge.includes('if(!rw_rt6_relax_spatial_probe::valid(frame->relaxSpatialProbe))')],
 ['FRAME_LOCAL_COPY',bridge.includes('rw_rt3c2b::FrameDesc normalizedFrame=*frame;')&&bridge.includes('frame=&normalizedFrame;')],
 ['ORIGINAL_TEST_STATE_CAPTURE',bridge.includes('const bool requestedAntiFirefly=rw_rt_specular_firefly0a3::enable_antifirefly(requestedProbe);')],
 ['NORMALIZED_BEFORE_METRIC',bridge.indexOf('frame=&normalizedFrame;')<bridge.indexOf('rw_rt6_nrd_metric_space::metric_matrices(frame->relaxSpatialProbe)')],
 ['ORIGINAL_NRDMOTION_PRESERVED',bridge.includes('rw_rt6_nrd_camera_motion::apply(settings,frame->relaxSpatialProbe,frame->width,frame->height)')],
 ['ORIGINAL_NRDSCALE_PRESERVED',bridge.includes('rw_rt6_nrd_metric_space::denoising_range(frame->relaxSpatialProbe)')],
 ['ORIGINAL_VENDOR_DEFAULTS',bridge.includes('nrd::RelaxSettings relax{};')&&bridge.includes('rw_rt6_relax_spatial_probe::apply(frame->relaxSpatialProbe,relax);')],
 ['VENDOR_ANTIFIREFLY_WRITE',bridge.includes('relax.enableAntiFirefly=requestedAntiFirefly;')],
 ['SET_SETTINGS_AFTER_WRITE',bridge.indexOf('relax.enableAntiFirefly=requestedAntiFirefly;')<bridge.indexOf('b.integration.SetDenoiserSettings(kRelaxId,&relax)')],
 ['REBLUR_UNCHANGED',bridge.includes('if(reblur){')&&bridge.includes('b.integration.SetDenoiserSettings(kReblurId,&reblurSettings)')],
 ['ONE_LOG_ON_TRANSITION',bridge.includes('if(b.lastAntiFireflyLogged!=antiFirefly ||')&&bridge.includes('RW_RT_SPECULAR_FIREFLY_0A3_NRD_ENABLE=')],
 ['MOVING_EDGE_DORMANT_AB_ONLY',aa.includes('kEnableMovingEdgeExperiment=false;')&&aa.includes('return qa==kTestMovingEdge && kEnableMovingEdgeExperiment;')],
 ['ACCEPTED_HDR_TEMPORAL_SAME_BOTH',aa.includes('return qa==kMainAccepted || qa==kTestMovingEdge;')&&host.includes('rw_rt_aa0e3::candidate(diagnosticView)')],
 ['BOTH_LANES_ACCEPTED_UI',panel.includes("motionTest.title='Experimental Adaptive Primary-Ray AA")&&panel.includes("'NVIDIA RELAX · '+")&&!panel.includes("el('button','rw-rt-quality-diag-button','MAIN'")],
 ['TEST_TRANSPORT_STILL_156',modes.includes('RT_INTERACTIVE_LANES=INT0_QA')&&int0.includes('MAIN_TEMPORAL:153,TEST_OFF:155,TEST_TEMPORAL:156')],
 ['NO_RTX_CLAIMS',!panel.includes('RTX verified fireflies')],
 ].map(([id,ok])=>({id,status:ok?'PASS':'FAIL'}));
}
export function run(){const cases=checks(sources());return {status:cases.every(c=>c.status==='PASS')?'PASS':'FAIL',passed:cases.filter(c=>c.status==='PASS').length,total:cases.length,cases,windowsRtxVerified:false};}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const result=run();console.log(`[${result.status}] RT_SPECULAR_FIREFLY_0A-3 SOURCE ${result.passed}/${result.total}`);
 for(const c of result.cases)if(c.status==='FAIL')console.error('[FAIL]',c.id);
 if(result.status==='FAIL')process.exitCode=1;
}

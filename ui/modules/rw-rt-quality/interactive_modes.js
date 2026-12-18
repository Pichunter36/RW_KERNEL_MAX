/** S20F90: two independent artist-facing RT technology selectors.
 * Internal QA is a private transport adapter, NOT a UI concept or GPU proof.
 * No empty experimental TEST controls appear in the artist-facing UI.
 */
export const INTERACTIVE_RECONSTRUCTION=Object.freeze(['NVIDIA_RELAX','NVIDIA_REBLUR']);
// TEST (QA171/172) is an archived internal diagnostic route, not an artist button.
export const INTERACTIVE_AA=Object.freeze(['OFF','ADAPTIVE','TEMPORAL','DLAA','PRIMARY','TEST','EDGE_TEST']);
export const INTERACTIVE_QA=Object.freeze({
 NVIDIA_RELAX:Object.freeze({OFF:154,ADAPTIVE:0,TEMPORAL:153,DLAA:169,PRIMARY:164,TEST:171}),
 NVIDIA_REBLUR:Object.freeze({OFF:166,ADAPTIVE:167,TEMPORAL:165,DLAA:170,PRIMARY:168,TEST:172}),
});
export const RECONSTRUCTION_TEST_CANDIDATE=null;
export const AA_TEST_CANDIDATE='NVIDIA_DLAA_STATIC_COVERAGE_JITTER_GATED';
export function resolveInteractiveRequest(reconstruction='NVIDIA_RELAX',aa='TEMPORAL'){
 if(!INTERACTIVE_RECONSTRUCTION.includes(reconstruction))throw Error('RT_RECONSTRUCTION_UNAVAILABLE');
 if(!INTERACTIVE_AA.includes(aa))throw Error('RT_AA_UNAVAILABLE');
 // AA-3 experiment is independent of archived QA171/172 Streamline TEST.
 const qa=aa==='EDGE_TEST'?(reconstruction==='NVIDIA_RELAX'?173:174):INTERACTIVE_QA[reconstruction][aa];
 if(!Number.isInteger(qa))throw Error('RT_INTERACTIVE_QA_MAPPING_MISSING');
 return Object.freeze({profile:'INTERACTIVE_RT',reconstruction,aa,
  qa,aaCandidate:aa==='EDGE_TEST'?'AA3_COVERAGE_AWARE_ISOLATED_V4':aa==='TEST'?AA_TEST_CANDIDATE:null,
  reconstructionCandidate:RECONSTRUCTION_TEST_CANDIDATE,
  temporal:aa==='TEMPORAL'?'ACCEPTED_HDR_TEMPORAL':(aa==='DLAA'||aa==='TEST')?'NVIDIA_DLAA_HISTORY':(aa==='PRIMARY'||aa==='EDGE_TEST')?'OFF_PHYSICAL_PRIMARY_ONLY':'OFF',
  proof:'REQUESTED_ONLY_NOT_GPU_FENCED'});
}
export function interactiveCaptureContext(request){
 const matched=resolveInteractiveRequest(request?.reconstruction,request?.aa);
 if(!request||request.qa!==matched.qa)throw Error('RT_INTERACTIVE_STALE_REQUEST');
 return Object.freeze({contract:'RW_INTERACTIVE_CAPTURE_CONTEXT_0.2',
  captureTruth:'REQUESTED_NOT_FENCED',profile:matched.profile,
  reconstruction:matched.reconstruction,aa:matched.aa,
  qaRequested:matched.qa,aaCandidate:matched.aaCandidate,
  reconstructionCandidate:matched.reconstructionCandidate,temporal:matched.temporal});
}

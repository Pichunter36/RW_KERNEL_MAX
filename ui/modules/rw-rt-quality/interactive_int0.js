/** INT-0 / S20F88: Interactive MAIN/TEST semantic contract.
 * This module describes the *requested* QA state, never GPU attestation.
 * It does not serialize, allocate GPU resources or change RT pipeline policy.
 */
export const INT0_CONTRACT='RW_INTERACTIVE_MAIN_TEST_0.1';
export const INT0_LANES=Object.freeze(['MAIN','TEST']);
export const INT0_MAIN_AA=Object.freeze(['OFF','TEMPORAL','ADAPTIVE']);
export const INT0_TEST_AA=Object.freeze(['OFF','TEMPORAL']);
// Existing private V11 QA IDs. Do not renumber, repurpose, or persist.
export const INT0_QA=Object.freeze({
 MAIN_ADAPTIVE:0,MAIN_OFF:154,MAIN_TEMPORAL:153,TEST_OFF:155,TEST_TEMPORAL:156,
});
export const INT0_DEFAULT=Object.freeze({lane:'MAIN',aa:'TEMPORAL'});
export const INT0_CANDIDATE='NONE'; // INT-1 installs exactly one separately gated candidate.
/** Requested/selected state, not a claim that a given GPU frame used this lane. */
export function interactiveInt0Intent(lane='MAIN',aa='TEMPORAL'){
 if(!INT0_LANES.includes(lane))throw Error('INT0_LANE_INVALID');
 if(!(lane==='TEST'?INT0_TEST_AA:INT0_MAIN_AA).includes(aa))
  throw Error('INT0_AA_UNAVAILABLE');
 const qa=INT0_QA[`${lane}_${aa}`];
 if(!Number.isInteger(qa))throw Error('INT0_QA_MAPPING_MISSING');
 return Object.freeze({contract:INT0_CONTRACT,profile:'INTERACTIVE_RT',
  lane,aa,qa,denoiser:'NVIDIA_RELAX',antiFirefly:'ACCEPTED_BOTH_LANES_S20F52',
  temporal:aa==='TEMPORAL'?'S20F48_ACCEPTED_HDR_TEMPORAL':aa==='OFF'?'OFF':'LEGACY_ADAPTIVE',
  testCandidate:INT0_CANDIDATE,attestation:'REQUESTED_ONLY_NOT_GPU_FRAME_PROOF'});
}
/** Explicit lane transitions reset AA to the accepted, matched TEMPORAL path. */
export function interactiveInt0SwitchLane(previous,lane){
 interactiveInt0Intent(previous?.lane??'MAIN',previous?.aa??'TEMPORAL');
 if(!INT0_LANES.includes(lane))throw Error('INT0_LANE_INVALID');
 return interactiveInt0Intent(lane,'TEMPORAL');
}
/** Export only user-requested intent; never mislabel it as a GPU receipt. */
export function interactiveInt0CaptureContext(intent){
 const verified=interactiveInt0Intent(intent?.lane,intent?.aa);
 if(intent?.qa!==verified.qa)throw Error('INT0_STALE_QA_INTENT');
 return Object.freeze({contract:'RW_INTERACTIVE_CAPTURE_CONTEXT_0.1',
  captureTruth:'REQUESTED_NOT_FENCED',profile:verified.profile,lane:verified.lane,
  aa:verified.aa,qaRequested:verified.qa,testCandidate:verified.testCandidate,
  reconstruction:verified.denoiser,antiFirefly:verified.antiFirefly,
  temporal:verified.temporal});
}

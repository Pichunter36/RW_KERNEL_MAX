/** INT-2 / S20F89: the only active TEST candidate. Transient, never Document state. */
import {interactiveInt0Intent,interactiveInt0CaptureContext} from './interactive_int0.js';
export const INT2_TEST_QA=164;
export const INT2_TEST_CANDIDATE='ADAPTIVE_PRIMARY_RAY_AA_2X2_HDR';
export function interactiveInt2Request(testEnabled=false,workingAa='TEMPORAL'){
 const working=interactiveInt0Intent('MAIN',workingAa);
 if(!testEnabled)return working;
 return Object.freeze({...working,lane:'TEST',aa:'PRIMARY_RAY',qa:INT2_TEST_QA,
  temporal:'OFF_NO_STACKED_TAA',testCandidate:INT2_TEST_CANDIDATE,
  attestation:'REQUESTED_ONLY_NOT_GPU_FRAME_PROOF'});
}
export function interactiveInt2CaptureContext(request){
 const expected=interactiveInt2Request(request?.lane==='TEST',
  request?.lane==='TEST'?'TEMPORAL':request?.aa);
 if(request?.qa!==expected.qa || request?.testCandidate!==expected.testCandidate)
  throw Error('INT2_STALE_OR_INVALID_CANDIDATE');
 if(request.lane!=='TEST')return interactiveInt0CaptureContext(request);
 return Object.freeze({contract:'RW_INTERACTIVE_CAPTURE_CONTEXT_0.1',
  captureTruth:'REQUESTED_NOT_FENCED',profile:'INTERACTIVE_RT',lane:'TEST',
  aa:'PRIMARY_RAY',qaRequested:INT2_TEST_QA,testCandidate:INT2_TEST_CANDIDATE,
  reconstruction:'NVIDIA_RELAX',antiFirefly:'ACCEPTED_BOTH_LANES_S20F52',
  temporal:'OFF_NO_STACKED_TAA'});
}

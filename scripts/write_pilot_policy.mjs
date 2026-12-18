/** Publish the verified source-matched native-Wry policy for Pilot launch.
 * The release family is validated structurally, not pinned to a past RC number.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {checkSourceIdentity} from './verify_source_identity.mjs';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
// Mirrors the release-stage suffix supported by SOURCE_IDENTITY (S4C_2, S4C_3).
// Do not weaken the SHA-256 source identity gate to accept newer stages.
export const isSupportedPilotPolicyBuild=build=>
 typeof build==='string' && /^\S+\/R8-RC[1-9][0-9]*(?:-(?:HF[1-9][0-9]*|S[1-9][0-9]*[A-Z]?)(?:_[1-9][0-9]*)?)?$/.test(build);

export function verifyPilotPolicyPublishable(base=root){
 const id=JSON.parse(readFileSync(join(base,'SOURCE_IDENTITY.json'),'utf8'));
 if(!isSupportedPilotPolicyBuild(id.build))
  throw Error('PILOT_POLICY_SOURCE_BUILD_UNSUPPORTED: '+String(id.build));
 const errors=checkSourceIdentity(base,id);
 if(errors.length)throw Error('PILOT_POLICY_SOURCE_IDENTITY_INVALID: '+errors.slice(0,3).join('; '));
 return id;
}

export function publishPilotPolicy(base=root){
 const id=verifyPilotPolicyPublishable(base);
 mkdirSync(join(base,'bin'),{recursive:true});
 writeFileSync(join(base,'bin/RW_KERNEL_MAX.presentation.json'),JSON.stringify({
  contract:'RW_KERNEL_MAX_PILOT_PRESENTATION_0.1',mode:'wry-native',build:id.build
 },null,2)+'\n');
 return id.build;
}

if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  if(process.argv.includes('--check')){
   console.log('[PASS] RW_PILOT policy build and source identity publishable: '+verifyPilotPolicyPublishable().build);
  }else{
   console.log('[PASS] RW_PILOT Wry native policy published: '+publishPilotPolicy());
  }
 }catch(error){console.error('[ERROR] '+error.message);process.exitCode=1;}
}

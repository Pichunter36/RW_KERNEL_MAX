/** No-argument launch guard for the verified RW_PILOT managed process. */
import {existsSync,readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {checkBinaryProvenance} from './binary_provenance.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export function validatePilotMode(rootDir=root){
 const path=join(rootDir,'bin','RW_KERNEL_MAX.presentation.json');
 if(!existsSync(path))throw Error('RC18_WRY_PILOT_POLICY_MISSING');
 const policy=JSON.parse(readFileSync(path,'utf8'));
 const identity=JSON.parse(readFileSync(join(rootDir,'SOURCE_IDENTITY.json'),'utf8'));
 if(policy.contract!=='RW_KERNEL_MAX_PILOT_PRESENTATION_0.1'||policy.mode!=='wry-native'||policy.build!==identity.build)
  throw Error('RC18_WRY_PILOT_POLICY_MISMATCH');
 return policy;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{
  validatePilotMode(root);
  await checkBinaryProvenance(root);
  console.log('[PASS] RC18_WRY_PILOT_VERIFIED_ENTRY');
 }catch(error){console.error('[RC18][ERROR] '+error.message);process.exitCode=1;}
}

/** Native/ui build compatibility guard. No hardcoded release labels here. */
import {EXPECTED_SOURCE_BUILD,EXPECTED_APP_VERSION} from './runtime_build_identity.generated.js';

export function verifyCompiledSourceIdentity(proof){
 if(proof?.contract!=='RW_KERNEL_MAX_COMPILED_SOURCE_0.1'||
    proof.version!==EXPECTED_APP_VERSION||
    proof.sourceIdentity?.contract!=='RW_KERNEL_MAX_SOURCE_IDENTITY_0.1'||
    proof.sourceIdentity?.build!==EXPECTED_SOURCE_BUILD||
    typeof proof.sourceIdentity?.files?.['ui/app.js']!=='string')
  throw Error('COMPILED_SOURCE_IDENTITY_MISMATCH');
 return EXPECTED_SOURCE_BUILD;
}

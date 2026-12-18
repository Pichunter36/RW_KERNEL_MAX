/** VS3-HF2: verify the mode-scoped effects accepted by the presented native frame.
 * This receipt is NOT a CPU pixel readback and does not measure visual strength.
 */
import {normalizeModeEffects} from '../viewport_effects.js';
const numeric=['aoStrength','aoRadius','contactStrength','shadowStrength','reflectionStrength','reflectionDistance','reflectionRoughness','reflectionQuality'];
export function verifyNativeEffectReceipt(mode,requested,receipt){
 const expected=normalizeModeEffects(mode,requested);
 if(!receipt||typeof receipt!=='object'||Array.isArray(receipt))throw Error('RW_VS3_GPU_EFFECT_RECEIPT_MISSING');
 for(const key of ['aa','dlaa','dlssSr','ao','contact','shadows','reflections'])if(receipt[key]!==expected[key])
  throw Error(`RW_VS3_GPU_EFFECT_RECEIPT_MISMATCH:${key}`);
 for(const key of numeric)if(typeof receipt[key]!=='number'||!Number.isFinite(receipt[key])||
  Math.abs(receipt[key]-expected[key])>0.0001)
   throw Error(`RW_VS3_GPU_EFFECT_RECEIPT_MISMATCH:${key}`);
 return Object.freeze({...expected});
}
export function describeAppliedEffects(receipt){
 if(!receipt)return 'Awaiting native GPU frame';
 const active=[receipt.dlaa&&'NVIDIA DLAA',receipt.dlssSr&&'NVIDIA DLSS SR Quality',receipt.aa&&'MSAA 4×',receipt.ao&&'3D AO',receipt.shadows&&'Cast Shadows',receipt.reflections&&'Scene Reflections' ].filter(Boolean);
 return active.length?active.join(' · '):'All effects OFF';
}

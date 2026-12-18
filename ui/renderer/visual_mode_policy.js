/** RW_VISUAL_SYSTEM_0.1 — one policy for native GPU view modes.
 * Policy describes permitted presentation work, never authored geometry.
 * Not a claim that deferred lighting/RT capabilities are implemented.
 */
import {EFFECT_MODES} from '../viewport_effects.js';
const materialAwareIds=['solid','solid-wire','solid-feature','beauty','beauty-progressive'];
const MODE_CLASS=Object.freeze({
 solid:'WORKING', 'solid-wire':'WORKING','solid-feature':'WORKING',clay:'WORKING',
 wire:'TECHNICAL',depth:'TECHNICAL','hidden-line':'TECHNICAL',
 'x-ray':'TECHNICAL',ghost:'TECHNICAL',beauty:'RENDER','beauty-progressive':'RENDER',
});
export const MATERIAL_AWARE_MODES=Object.freeze([...materialAwareIds]);
export const isMaterialAwareMode=mode=>MATERIAL_AWARE_MODES.includes(mode);
export function nativeVisualModePolicy(mode){
 const family=MODE_CLASS[mode];
 if(!family)throw Error('RW_VISUAL_MODE_UNSUPPORTED');
 const material=isMaterialAwareMode(mode);
 return Object.freeze({id:mode,family,
  materialPbr:material,studioLighting:material||mode==='clay',
  sceneLighting:false,hdriTexture:false,rayTracing:false,castShadows:EFFECT_MODES[mode]?.includes('shadows')??false,
  screenSpaceAO:EFFECT_MODES[mode]?.includes('ao')??false,
  contactShadows:EFFECT_MODES[mode]?.includes('contact')??false,
  fastAA:EFFECT_MODES[mode]?.includes('aa')??false,
  geometryOverlay:mode==='solid-wire'?'TRIANGLE':
    ['solid-feature','hidden-line','x-ray'].includes(mode)?'FEATURE':'NONE',
  alphaDiagnostic:mode==='x-ray'||mode==='ghost',
 });
}

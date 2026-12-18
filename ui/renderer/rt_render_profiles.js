/** S20F_0A: product-level RT profiles, not native GPU mode/ABI aliases.
 * Never advertise a renderer profile until its own hardware acceptance exists.
 */
export const RT_RENDER_PROFILES=Object.freeze([
 Object.freeze({id:'INTERACTIVE_RT',label:'INTERACTIVE RT',state:'EXPERIMENTAL',reason:'RTX-tested Interactive 1 SPP/frame · NVIDIA RELAX (temporal quality refinement pending)'}),
 Object.freeze({id:'PROGRESSIVE_RT',label:'PROGRESSIVE RT',state:'SUPPORTED',reason:'S20E_19 metric NVIDIA RELAX progressive accumulation'}),
 Object.freeze({id:'FINAL_RENDER',label:'FINAL RENDER',state:'JOB',reason:'Independent offscreen Final Render job; not a viewport profile'}),
]);
export const RT_PRODUCTION_PROFILE='PROGRESSIVE_RT';
export const RT_NATIVE_VIEW_MODE='beauty-progressive';
export function rtProfileCanActivate(id){return RT_RENDER_PROFILES.some(p=>p.id===id&&(p.state==='SUPPORTED'||p.state==='EXPERIMENTAL'));}
export function rtProfileForNativeMode(mode){return mode===RT_NATIVE_VIEW_MODE?RT_PRODUCTION_PROFILE:null;}

/** Presentation-only mapping onto frozen Appearance 0.1 mode enum. */
export function lightingSourceFlags(mode){
 if(!['STUDIO','STUDIO_HDRI','HDRI'].includes(mode))throw Error('RW_LIGHTING_LEGACY_MODE_UNKNOWN');
 return {studio:mode!=='HDRI',hdri:mode!=='STUDIO'};
}
export function nextLegacyLightingMode(mode,action){
 const {studio,hdri}=lightingSourceFlags(mode);
 if(action==='TOGGLE_STUDIO'){
  if(studio&&!hdri)return mode; // no unlit legacy mode, no false success
  return studio?'HDRI':'STUDIO_HDRI';
 }
 if(action==='TOGGLE_HDRI'){
  if(hdri&&!studio)return mode;
  return hdri?'STUDIO':'STUDIO_HDRI';
 }
 throw Error('RW_LIGHTING_SOURCE_ACTION_UNKNOWN');
}
export function presetMatches(settings,presets){
 // Preset keys (not manually adjusted geometry/rig) determine CUSTOM.
 for(const [name,values] of Object.entries(presets)){
  if(['key','fill','rim','ambient'].every(key=>Math.abs(settings[key]-values[key])<=1e-5))return name;
 }
 return 'CUSTOM';
}

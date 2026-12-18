/** ONE MATERIAL CONTRACT. The authoring Surface is the authority.
 * Existing renderer/scene DTO fields are generated projections, not independent
 * material models. The temporary carrier is intentionally bounded to the old
 * four uniform properties; general U/F/D lowering is still an II-A gate. */
import {normalizeOpticalProfile,SMART_SURFACE_CONTRACT} from './material_optical_profile.js';
import {RW_PBR_DEFAULTS} from './material_catalog.generated.js';
export const emptySurface=()=>({contract:SMART_SURFACE_CONTRACT,properties:{},groupModes:{}});
export function surfaceDefinition(value){if(value?.contract!==SMART_SURFACE_CONTRACT)throw Error('RW_PBR_SURFACE_REQUIRED');const p=normalizeOpticalProfile(value);for(const k of Object.keys(p.properties))if(!Object.hasOwn(RW_PBR_DEFAULTS,k))throw Error('RW_PBR_SURFACE_PROPERTY_UNKNOWN');return p;}
export function srgbHexToLinear(hex){if(typeof hex!=='string'||!/^#[0-9a-f]{6}$/i.test(hex))throw Error('RW_PBR_DISPLAY_COLOR_INVALID');return [1,3,5].map(i=>{const x=parseInt(hex.slice(i,i+2),16)/255;return x<=.04045?x/12.92:((x+.055)/1.055)**2.4;});}
export function linearToDisplayHex(c){if(!Array.isArray(c)||c.length!==3||c.some(x=>!Number.isFinite(x)||x<0||x>1))throw Error('RW_PBR_BASE_COLOR_INVALID');return '#'+c.map(x=>Math.round(255*(x<=.0031308?12.92*x:1.055*x**(1/2.4)-.055)).toString(16).padStart(2,'0')).join('');}
const gates={Transmission:'transmission_weight',Subsurface:'subsurface_weight',Coat:'coat_weight',Fuzz:'fuzz_weight',Emission:'emission_luminance','Thin Film':'thin_film_weight'};
const group=k=>k.startsWith('geometry_coat_')?'Coat':k.startsWith('thin_film_')?'Thin Film':Object.keys(gates).find(g=>k.startsWith(g.toLowerCase()+'_'));
export const surfacePropertyGroup=k=>group(k);
export const surfacePropertyMode=(surface,k)=>surface?.groupModes?.['property:'+k]??(Object.hasOwn(surface?.properties??{},k)||gates[group(k)]===k&&surface?.groupModes?.[group(k)]==='ON'?'ON':'AUTO');
export const surfacePropertyOff=(surface,k)=>surface?.groupModes?.[group(k)]==='OFF'||surface?.groupModes?.['property:'+k]==='OFF';
export function surfacePropertyAvailability(surface,k,linked=false){const mode=surfacePropertyMode(surface,k),off=surfacePropertyOff(surface,k);return {mode,off,active:!off&&(linked||mode==='ON'),linked};}
const ordered=v=>Array.isArray(v)?v.map(ordered):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().map(k=>[k,ordered(v[k])])):v;
const eq=(a,b)=>JSON.stringify(ordered(a))===JSON.stringify(ordered(b));
const simpleKeys=new Set(['base_weight','base_color','base_metalness','base_diffuse_roughness','specular_weight','specular_color','specular_ior','specular_roughness','coat_weight','coat_roughness','coat_ior','coat_color','coat_darkening','specular_roughness_anisotropy','coat_roughness_anisotropy','geometry_tangent','geometry_coat_tangent','fuzz_weight','fuzz_color','fuzz_roughness']);
// Generated defaults are the pinned native resource, never an independent UI table.
// This synchronous projection is checked again by the native admission boundary.
export function projectSurface(value){const surface=surfaceDefinition(value),p=surface.properties,mode=surface.groupModes;
 const effective=k=>{const g=group(k);return surfacePropertyOff(surface,k)?(gates[g]===k?0:RW_PBR_DEFAULTS[k]):(Object.hasOwn(p,k)&&mode['property:'+k]!=='AUTO'?p[k]:RW_PBR_DEFAULTS[k]);};
 const active=g=>effective(gates[g])!==0;
 let simple=true;for(const k of Object.keys(RW_PBR_DEFAULTS)){if(simpleKeys.has(k))continue;const g=group(k);if(g&&!active(g))continue;if(!eq(effective(k),RW_PBR_DEFAULTS[k])){simple=false;break;}}
 const base=effective('base_color'),metallic=effective('base_metalness'),roughness=effective('specular_roughness'),coat=effective('coat_weight');
 if(![metallic,roughness,coat].every(x=>typeof x==='number'&&Number.isFinite(x)&&x>=0&&x<=1))throw Error('RW_PBR_SURFACE_RANGE');
 if(roughness<.04||effective('specular_weight')<0||effective('specular_weight')>1||effective('specular_ior')<1||effective('specular_ior')>3||(coat>0&&(effective('coat_ior')<1||effective('coat_ior')>3)))simple=false;
 const color=linearToDisplayHex(base);
 return {surface,baseColorLinear:structuredClone(base),color,metallic:simple?metallic:0,roughness:simple?roughness:Math.max(.04,roughness),clearcoat:simple?coat:0,...(simple?{}:{opticalProfile:structuredClone(surface)}),target:simple?'BASE_CARRIER':'RAW107'};
}
const legacyKeys={color:'base_color',metallic:'base_metalness',roughness:'specular_roughness',clearcoat:'coat_weight'};
// Current synchronous callers may still issue a six-slot edit. Translate the
// edit into the canonical Surface before deriving the DTO. No saved-scene migration.
export function patchSurface(value,change){const p=surfaceDefinition(value);for(const [field,key] of Object.entries(legacyKeys))if(Object.hasOwn(change,field)){const v=field==='color'?srgbHexToLinear(change[field]):change[field];p.properties[key]=v;}return p;}
export function surfaceFromCarrierInput(input){return patchSurface(emptySurface(),input);}
export function canonicalCarrier(row){const p=projectSurface(row.surface);return {id:row.id,name:row.name,category:row.category,color:p.color,metallic:p.metallic,roughness:p.roughness,clearcoat:p.clearcoat,surface:p.surface,...(p.opticalProfile?{opticalProfile:p.opticalProfile}:{})};}
export function assertCanonicalCarrier(row){if(!row.surface)return;const p=canonicalCarrier(row);if(Object.keys(row).every(k=>['id','name','category','surface'].includes(k)))return;for(const k of ['color','metallic','roughness','clearcoat','opticalProfile'])if(!eq(p[k],row[k]))throw Error('RW_PBR_CARRIER_MISMATCH '+k);if(Object.hasOwn(row,'emissionStrength')||Object.hasOwn(row,'emissionColor'))throw Error('RW_PBR_LEGACY_EMISSION_NOT_SURFACE');}
export function materialBaseColorLinear(row){return row.surface?projectSurface(row.surface).baseColorLinear:srgbHexToLinear(row.color);}

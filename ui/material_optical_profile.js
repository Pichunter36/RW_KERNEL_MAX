// Authoring shape only. The native registry and RAW107 admission are authoritative.
import {NAMED_SURFACE_INPUTS,SURFACE_PROPERTY_DESCRIPTORS} from './artist_semantic_rules.generated.js';
export const SMART_SURFACE_CONTRACT='rw.pbr.surface/2';
export const OPTICAL_PROFILE_CONTRACT='rw.pbr.surface/1';
const fail=()=>{throw Error('RW_PBR_OPTICAL_PROFILE_INVALID');};
const range=(v,a,b)=>typeof v==='number'&&Number.isFinite(v)&&v>=a&&v<=b&&(v===0||Math.fround(v)!==0)&&Number.isFinite(Math.fround(v));
const exact=(v,keys)=>v&&typeof v==='object'&&!Array.isArray(v)&&Object.keys(v).length===keys.length&&keys.every(k=>Object.hasOwn(v,k));
const keys=['base_weight','base_metalness','specular_weight','specular_color','specular_roughness','specular_ior','transmission_weight','transmission_color','transmission_depth','geometry_opacity','geometry_thin_walled'];
const rgb=(v,a,b)=>Array.isArray(v)&&v.length===3&&v.every(x=>range(x,a,b));
// Explicit, atomic groups: an absent group and an authored zero remain distinct.
export const ADVANCED_OPTICS_GROUPS=Object.freeze({
 SCATTER:Object.freeze({transmission_scatter:Object.freeze([.1,.1,.1]),transmission_scatter_anisotropy:0}),
 DISPERSION:Object.freeze({transmission_dispersion_scale:1,transmission_dispersion_abbe_number:20}),
 FILM:Object.freeze({thin_film_weight:1,thin_film_thickness:.5,thin_film_ior:1.4}),
 COAT:Object.freeze({coat_weight:1,coat_color:Object.freeze([1,1,1]),coat_roughness:0,coat_roughness_anisotropy:0,coat_ior:1.6,coat_darkening:1})
});
export function hasAdvancedOptics(p,group){return Object.keys(ADVANCED_OPTICS_GROUPS[group]).every(k=>Object.hasOwn(p,k));}
export function setAdvancedOptics(profile,group,enabled){if(!Object.hasOwn(ADVANCED_OPTICS_GROUPS,group)||opticalKind(profile)!=='SURFACE')fail();const next=structuredClone(profile);for(const [k,v] of Object.entries(ADVANCED_OPTICS_GROUPS[group])){if(enabled){if(!Object.hasOwn(next.properties,k))next.properties[k]=structuredClone(v);}else delete next.properties[k];}return normalizeOpticalProfile(next);}
function validGlassKeys(v,base=keys){const allowed=[...base];for(const g of Object.keys(ADVANCED_OPTICS_GROUPS)){const ks=Object.keys(ADVANCED_OPTICS_GROUPS[g]);if(ks.some(k=>Object.hasOwn(v,k))){if(!hasAdvancedOptics(v,g))return false;allowed.push(...ks);}}return exact(v,allowed);}
function validateAdvanced(v){const groups=Object.keys(ADVANCED_OPTICS_GROUPS).filter(g=>hasAdvancedOptics(v,g));if(v.geometry_thin_walled&&groups.length)fail();
 if(groups.includes('SCATTER')&&(!rgb(v.transmission_scatter,0,1)||!range(v.transmission_scatter_anisotropy,-.95,.95)||v.transmission_depth<.001||v.transmission_color.some(x=>Math.fround(x)<1.1754943508222875e-38)))fail();
 if(groups.includes('DISPERSION')){const scale=v.transmission_dispersion_scale,abbe=v.transmission_dispersion_abbe_number;if(!range(scale,0,1)||!range(abbe,9,91))fail();const inv=w=>1/(w*w);const ior=Math.fround(v.specular_ior);const b=(ior-1)*Math.fround(scale)/(Math.fround(abbe)*(inv(486.1)-inv(656.3)));if([656.3,587.6,486.1].some(w=>!range(Math.fround(ior+b*(inv(w)-inv(587.6))),1,3)))fail();}
 if(groups.includes('FILM')&&(v.specular_roughness!==0||!range(v.thin_film_weight,0,1)||!range(v.thin_film_thickness,0,5)||!range(v.thin_film_ior,1,3)))fail();
}
export const selectableSurfaceProperty=k=>Object.hasOwn(SURFACE_PROPERTY_DESCRIPTORS,k)&&!['base_color','base_metalness','specular_roughness','specular_ior','coat_weight'].includes(k);
const surfaceKeys=[...keys,'base_color','base_diffuse_roughness','subsurface_weight','subsurface_color','subsurface_radius','subsurface_radius_scale','subsurface_scatter_anisotropy'];
export const opticalKind=p=>p?'SURFACE':'OPAQUE';
export function normalizeOpticalProfile(p){
 if(p?.contract===SMART_SURFACE_CONTRACT){
  const object=v=>v&&typeof v==='object'&&!Array.isArray(v);
  const finite=v=>typeof v==='number'&&Number.isFinite(v);
  const vector=v=>Array.isArray(v)&&v.length===3&&v.every(finite);
  if(!exact(p,['contract','properties','groupModes'])||!object(p.properties)||!object(p.groupModes)||Object.keys(p.properties).length>41||Object.keys(p.groupModes).length>42)fail();
  for(const [k,v] of Object.entries(p.properties)){if(!/^[a-z][a-z0-9_]{0,80}$/.test(k)||!(finite(v)||typeof v==='boolean'||vector(v)||(exact(v,['frame','value'])&&typeof v.frame==='string'&&vector(v.value))))fail();}
  for(const [k,v] of Object.entries(p.groupModes))if(!['AUTO','ON','OFF'].includes(v)||!['Transmission','Subsurface','Coat','Fuzz','Emission','Thin Film'].includes(k)&&!(k.startsWith('property:')&&selectableSurfaceProperty(k.slice(9))))fail();
  return structuredClone(p);
 }

 if(!exact(p,['contract','properties'])||p.contract!==OPTICAL_PROFILE_CONTRACT||!validGlassKeys(p.properties,surfaceKeys))fail();const v=p.properties;
 const m=Math.fround(v.base_metalness),t=Math.fround(v.transmission_weight),ss=Math.fround(v.subsurface_weight);
 const diffuse=m<1&&t<1&&ss<1,volume=m<1&&(t>0||ss>0),thin=v.geometry_thin_walled;
 const pureDiffuse=m===0&&t===0&&ss===0,metal=m===1;
 if(!range(v.base_weight,0,1)||!range(v.base_metalness,0,1)||!range(v.specular_weight,0,1)||!rgb(v.specular_color,0,1)||!range(v.base_diffuse_roughness,0,1)||!rgb(v.base_color,0,1)||!range(v.transmission_weight,0,1)||!range(v.subsurface_weight,0,1)||!range(v.specular_ior,1,3)||!range(v.specular_roughness,0,1)||(v.specular_roughness>0&&(v.specular_roughness<.04||diffuse))||!rgb(v.transmission_color,0,1)||v.transmission_color.some(x=>x<=0)||!range(v.transmission_depth,0,Number.MAX_VALUE)||v.transmission_depth<=0||!rgb(v.subsurface_color,0,1)||!range(v.subsurface_radius,.01,1000)||!rgb(v.subsurface_radius_scale,0,1)||v.subsurface_radius_scale.some(s=>Math.fround(Math.fround(v.subsurface_radius)*Math.fround(s))<Math.fround(.01))||!range(v.subsurface_scatter_anisotropy,-.95,.95)||!range(v.geometry_opacity,0,1)||typeof thin!=='boolean')fail();
 if(!metal&&( !rgb(v.specular_color,1,1)||!(v.specular_weight===1||(pureDiffuse&&v.specular_weight===0))))fail();
 if(v.base_diffuse_roughness>0&&diffuse&&!(pureDiffuse&&v.specular_weight===0))fail();
 if(pureDiffuse&&v.specular_weight===0&&v.specular_roughness!==0)fail();
 if(hasAdvancedOptics(v,'COAT')){if(!range(v.coat_weight,0,1)||!rgb(v.coat_color,1,1)||v.coat_roughness!==0||v.coat_roughness_anisotropy!==0||!range(v.coat_ior,1,3)||v.coat_darkening!==1)fail();if(v.coat_weight>0&&!(pureDiffuse&&v.specular_weight===0&&v.base_diffuse_roughness===0))fail();}
 if(thin&&(m!==0||t!==1||ss!==0||v.specular_roughness!==0||!rgb(v.transmission_color,1,1)))fail();
 if(!thin&&volume&&v.geometry_opacity!==1)fail();
 validateAdvanced(v);
 if(diffuse&&((hasAdvancedOptics(v,'DISPERSION')&&v.transmission_dispersion_scale>0)||(hasAdvancedOptics(v,'FILM')&&v.thin_film_weight>0&&v.thin_film_thickness>0)))fail();
 return structuredClone(p);
}
// Explicit initial Surface values. No runtime profile discriminator or migration.
export function createSurface(){return normalizeOpticalProfile({contract:OPTICAL_PROFILE_CONTRACT,properties:{base_weight:1,base_color:[.6,.6,.6],base_diffuse_roughness:0,base_metalness:0,specular_weight:1,specular_color:[1,1,1],specular_roughness:0,specular_ior:1.5,transmission_weight:0,transmission_color:[1,1,1],transmission_depth:10,subsurface_weight:0,subsurface_color:[.8,.8,.8],subsurface_radius:10,subsurface_radius_scale:[1,.5,.25],subsurface_scatter_anisotropy:0,geometry_opacity:1,geometry_thin_walled:false}});}
export function validateOpticalMaterial(m){if(!m.opticalProfile)return;const p=normalizeOpticalProfile(m.opticalProfile);if(!m.id.startsWith('user:'))throw Error('RW_PBR_USER_ONLY');if((m.metallic!==0||m.clearcoat!==0||(m.emissionStrength??0)!==0||m.emissionColor!=null))throw Error('RW_PBR_DIELECTRIC_REQUIRES_NEUTRAL_LEGACY_LOBES');}
export function validateOpticalProject(project,doc=project.materialComposition){for(const m of project.userMaterials??[]){validateOpticalMaterial(m);if(!m.opticalProfile)continue;const key='material/'+m.id;if([...(project.textureDrafts?.bindings??[]),...(project.generatorSources?.connections??[])].some(r=>r.materialId===m.id))throw Error('RW_PBR_OPTICAL_DIRECT_BINDING_UNSUPPORTED');if((doc?.edges??[]).some(e=>(e.from.node===key&&!(m.opticalProfile.contract==='rw.pbr.surface/2'&&e.from.port==='bundle'))||(e.to.node===key&&!['base_color','base_metalness','specular_roughness',...(m.opticalProfile.contract==='rw.pbr.surface/2'?['bundle',...Object.keys(NAMED_SURFACE_INPUTS).map(k=>'property:'+k)]:[])].includes(e.to.port))))throw Error('RW_PBR_OPTICAL_GRAPH_PORT_UNSUPPORTED');}}

// Explicit smooth preset for current bounded target; not a normative default.
export const createSmartSurface=()=>normalizeOpticalProfile({contract:SMART_SURFACE_CONTRACT,properties:{specular_roughness:0},groupModes:{}});

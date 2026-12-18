import {workspaceSceneChannels} from './workspace_textures.js';
/** Canonical property metadata and texture interpretation. */
const scalar=(id,label,key=null,value=0,min=0,max=1,step=.01,map=false)=>({id,label,key,value,min,max,step,map,type:'scalar'});
const color=(id,label,key=null,value='#ffffff',map=false)=>({id,label,key,value,map,type:'color'});
const flag=(id,label)=>({id,label,value:false,type:'flag'});
export const PROPERTY_GROUPS=[
 ['BASE',[scalar('base_weight','Weight',null,1),color('base_color','Color','color','#b9bdc1',true),scalar('base_metalness','Metalness','metallic',0,0,1,.01,true),scalar('base_diffuse_roughness','Diffuse rough.')]],
 ['SPECULAR',[scalar('specular_weight','Weight',null,1),scalar('specular_roughness','Roughness','roughness',.45,.04,1,.01,true),color('specular_color','Color'),scalar('specular_ior','IOR',null,1.5,1,3,.01),scalar('specular_roughness_anisotropy','Anisotropy'),scalar('specular_rotation','Rotation')]],
 ['COAT',[scalar('coat_weight','Weight','clearcoat',0,0,1,.01,true),color('coat_color','Color'),scalar('coat_roughness','Roughness',null,.1),scalar('coat_ior','IOR',null,1.5,1,3,.01),scalar('coat_roughness_anisotropy','Anisotropy'),scalar('coat_normal','Normal strength')]],
 ['NORMAL / BUMP',[scalar('geometry_normal','Normal strength',null,1,0,2,.01,true),scalar('bump_strength','Bump strength'),scalar('height','Height · mm',null,0,0,100,.1)]],
 ['TRANSMISSION',[scalar('transmission_weight','Weight'),color('transmission_color','Color'),scalar('transmission_depth','Depth · mm',null,10,0,1000,.1),scalar('transmission_scatter','Scatter'),scalar('transmission_dispersion','Dispersion')]],
 ['EMISSION',[scalar('legacy_emission','Strength','emissionStrength',0,0,16,.1),color('emission_color','Color','emissionColor','#ffffff',true),scalar('emission_luminance','Luminance',null,0,0,10000,1)]],
 ['GEOMETRY',[scalar('geometry_opacity','Opacity',null,1),flag('geometry_thin_walled','Thin-walled')]],
 ['SUBSURFACE',[scalar('subsurface_weight','Weight'),color('subsurface_color','Color'),scalar('subsurface_radius','Radius · mm',null,1,0,100,.1)]],
 ['FUZZ',[scalar('fuzz_weight','Weight'),color('fuzz_color','Color'),scalar('fuzz_roughness','Roughness',null,.5)]],
 ['THIN FILM',[scalar('thin_film_weight','Weight'),scalar('thin_film_thickness','Thickness · nm',null,400,0,2000,1),scalar('thin_film_ior','IOR',null,1.5,1,3,.01)]]
];
export const MAP_INPUTS=PROPERTY_GROUPS.flatMap(([,p])=>p).filter(p=>p.map);
export const isScalarMap=id=>['base_metalness','specular_roughness','coat_weight'].includes(id);
export const mapEncoding=id=>['base_color','emission_color'].includes(id)?'srgb':'data';
export const compatibleAssets=(drafts,id)=>drafts.assets.filter(a=>a.descriptor.colorEncoding===mapEncoding(id)&&(!a.workspaceSource||workspaceSceneChannels(a.workspaceSource,id).length>0));

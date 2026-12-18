/** R8-RC36-HF1: stage the EXACT native D3D12 runtime shader payload.
 * The raster build emits DXIL and Studio RWIB in the build directory, while
 * Native::shader_directory() resolves <running-exe>/rw08_shaders. Never stage
 * only *.dxil: all material-aware modes need the RWIB at first draw.
 * This is a developer/Windows QA staging utility, not an editor data store.
 */
import {createHash} from 'node:crypto';
import {readFileSync,copyFileSync,mkdirSync,statSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';

export const RW08_D3D12_DXIL=Object.freeze([
 'rw_raster_vs.dxil','rw_raster_solid.dxil','rw_raster_wire.dxil',
 'rw_raster_depth.dxil','rw_raster_xray.dxil','rw_raster_ghost.dxil',
 'rw_raster_clay.dxil','rw_raster_beauty.dxil','rw_raster_beauty_hdr.dxil',
 // RC54-HF2 opt-in native diagnostic PSOs must have their shaders beside the EXE.
 'rw_raster_beauty_hdr_diag_constant.dxil',
 'rw_raster_beauty_hdr_diag_diffuse.dxil',
 'rw_raster_beauty_hdr_diag_specular.dxil',
 'rw_raster_beauty_hdr_diag_finite.dxil',
 'rw_raster_beauty_hdr_diag_spec_const.dxil',
 'rw_raster_beauty_hdr_diag_mip4.dxil',
 'rw_raster_beauty_hdr_diag_mip8.dxil',
 'rw_raster_beauty_hdr_diag_f0_const.dxil',
 'rw_raster_beauty_hdr_diag_fixed_nv.dxil',
 'rw_raster_beauty_hdr_diag_facing_map.dxil',
 'rw_raster_beauty_hdr_diag_centroid.dxil',
 'rw_raster_beauty_hdr_diag_sample4.dxil',
 'rw_raster_beauty_hdr_diag_abs_nv.dxil',
 'rw_raster_beauty_hdr_diag_geo_nv.dxil',
 'rw_raster_beauty_hdr_diag_face_class.dxil',
 'rw_raster_beauty_hdr_diag_legacy_nv.dxil',
 'rw_raster_beauty_hdr_diag_face_probe.dxil',
 'rw_raster_velocity_vs.dxil','rw_raster_velocity_ps.dxil',
 'rw_raster_velocity_msaa_ps.dxil','rw_raster_velocity_resolve_ps.dxil',
 'rw_raster_temporal_reproject_ps.dxil','rw_raster_temporal_reconstruct_ps.dxil',
 'rw_raster_temporal_reconstruct_stable_ps.dxil',
 'rw_raster_post_vs.dxil','rw_raster_post_ps.dxil','rw_raster_post_dxr_ps.dxil',
 'rw_raster_post_hdr_ps.dxil','rw_raster_post_hdr_dxr_ps.dxil',
 'rw_raster_beauty_edge_aa_ps.dxil','rw_raster_msaa_depth_ps.dxil',
 'rw_raster_unified_ray_cs.dxil',
 'rw_raster_grid_vs.dxil','rw_raster_grid_ps.dxil',
 'rw_raster_overlay_vs.dxil','rw_raster_overlay_ps.dxil',
]);
export const RW08_STUDIO_IBL='rw_kernel_gpu_raster_studio_ibl.rwib';
export const RW08_REQUIRED_SHADER_ASSETS=Object.freeze([...RW08_D3D12_DXIL,RW08_STUDIO_IBL]);
const digest=bytes=>createHash('sha256').update(bytes).digest('hex');
function err(code){throw Error(code);}
export function validateStudioRwib(bytes){
 if(bytes.length!==353656)err('RW08_VS2_STUDIO_IBL_SIZE_INVALID');
 if(bytes.toString('ascii',0,4)!=='RWIB'||
    [1,256,128,9,32,16,349528].some((value,i)=>bytes.readUInt32LE(4+4*i)!==value))
  err('RW08_VS2_STUDIO_IBL_HEADER_INVALID');
 return bytes;
}
export function stageRw08ShaderAssets({sourceDir,targetDir}){
 if(!sourceDir||!targetDir)err('RW08_VS2_SHADER_STAGE_PATH_INVALID');
 const src=resolve(sourceDir),dest=resolve(targetDir);
 if(src===dest)err('RW08_VS2_SHADER_STAGE_SAME_DIRECTORY');
 // Validate the complete source before touching the target. This prevents a
 // missing RWIB from yielding an apparently accepted DXIL-only deployment.
 const inputs=RW08_REQUIRED_SHADER_ASSETS.map(name=>{
  let bytes;
  try{bytes=readFileSync(join(src,name));}
  catch{err(`RW08_VS2_SHADER_STAGE_SOURCE_MISSING:${name}`);}
  if(bytes.length===0)err(`RW08_VS2_SHADER_STAGE_SOURCE_EMPTY:${name}`);
  if(name===RW08_STUDIO_IBL)validateStudioRwib(bytes);
  return {name,bytes,sha256:digest(bytes)};
 });
 mkdirSync(dest,{recursive:true});
 for(const {name,bytes,sha256} of inputs){
  const target=join(dest,name);
  copyFileSync(join(src,name),target);
  if(statSync(target).size!==bytes.length||digest(readFileSync(target))!==sha256)
    err(`RW08_VS2_SHADER_STAGE_CONTENT_MISMATCH:${name}`);
 }
 return {stagedFiles:inputs.length,studioIbl:RW08_STUDIO_IBL,
         studioIblSha256:inputs.at(-1).sha256};
}
const main=process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url);
if(main){
 try{
  if(process.argv.length!==4)err('RW08_VS2_SHADER_STAGE_USAGE: node stage_rw08_shader_assets.mjs <build-dir> <exe-dir\\rw08_shaders>');
  const result=stageRw08ShaderAssets({sourceDir:process.argv[2],targetDir:process.argv[3]});
  console.log(`[PASS] RW08_VS2_NATIVE_SHADER_PAYLOAD_STAGED files=${result.stagedFiles} studioIblSha256=${result.studioIblSha256}`);
 }catch(e){console.error('[FAIL] '+(e?.message||e));process.exitCode=1;}
}

/** RT_INTERACTIVE_0B: GPU-only object motion / NRD epoch source acceptance.
 * Source and simulated receipts are NOT Windows/DXC/RTX or pixel parity proof.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const ROOT=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(ROOT,p),'utf8');
export function rtInteractive0bSourceQa(){
 const base='engine/rw_kernel_gpu/backends/';
 const host=read(base+'rt_beauty/rt1b_shared_device.h');
 const ray=read(base+'rt_beauty/rt3c2_pathtrace.hlsl');
 const raster=read(base+'d3d12_raster/raster_d3d12.cpp');
 const metadata=read(base+'d3d12_raster/rw_raster_temporal_metadata.h');
 const report=read(base+'d3d12_raster/rw_s20f0b_memory_telemetry.h');
 const contract=JSON.parse(read('engine/rw_kernel_gpu/contracts/rt_data_contract_0_1.json'));
 const checks=[
  ['GPU_TEMPORAL_METADATA_VERIFIED',metadata.includes('instance_uid_hash')&&metadata.includes('mesh_uid_hash')&&metadata.includes('RW08_AA1BB_INSTANCE_ORDER_OR_DATA_INVALID')],
  ['PASSED_TO_RT_NO_EDITOR_INTEGRATION',raster.includes('prepared_temporal?&*prepared_temporal:nullptr')&&host.includes('const rw_raster_temporal_metadata::Packet* temporalPacket=nullptr')],
  ['NO_SCENE_REVISION_NRD_RESET_ON_OBJECT_MOTION',host.includes('if(interactive)hash=mix(hash,&draw.scene_revision')&&host.includes('if(interactive)hash=mix(hash,inst.model_column_major')],
  ['STABLE_OBJECT_UID_AND_MESH_REQUIRED',host.includes('meta.instance_uid_hash')&&host.includes('meta.mesh_uid_hash')&&host.includes('meta.history_valid')],
  ['PREVIOUS_MODEL_GPU_STRUCT_80_BYTES',host.includes('static_assert(sizeof(PreviousInstanceGpu)==80')&&ray.includes('StructuredBuffer<RW_RT_PreviousInstance> RW_RT_PreviousInstances : register(t6)')],
  ['NO_EXTRA_ROOT_DWORD',host.includes('D3D12_ROOT_PARAMETER p[11]')&&host.includes('rd.NumParameters=rt3c2_frontend_?11u')&&host.includes('OffsetInDescriptorsFromTableStart=24u')&&host.includes('hd.NumDescriptors=rt3c2b_enabled_?rw_rt_material_maps::heap_count')&&host.includes('ranges[1].NumDescriptors=6u;')],
  ['ROOT_TABLE_SRV_RANGES',host.includes('p[1].DescriptorTable.NumDescriptorRanges=rt3c2b_enabled_?6u:1u')&&host.includes('previousDesc.Buffer.StructureByteStride=sizeof(PreviousInstanceGpu)')],
  ['LOCAL_TO_PREVIOUS_WORLD_MOTION',ray.includes('WorldToObject3x4()')&&ray.includes('mul(prior.previousModel,float4(objectLocal,1.0f))')&&ray.includes('mul(RW_RT3B_PreviousWorldToClip,oldWorld)')],
  ['REPROJECTED_IDENTITY_FETCH',ray.includes('const float2 previousPixel=float2(pixel)+0.5f+RW_RT3B_CurrentJitter+motion.xy')&&ray.includes('RW_RT6_IdentityAnchor[uint2(samplePixel)]')],
  ['NO_RAYGEN_READ_WRITE_RACE',ray.includes('if(!realtime)RW_RT6_IdentityAnchor[pixel]=anchor')&&host.includes('list->CopyResource(rt6_identity_anchor_.Get(),rt6_canonical_[2].Get())')],
  ['COPY_WITH_EXPLICIT_STATE_TRANSITIONS',host.includes('D3D12_RESOURCE_STATE_COPY_SOURCE')&&host.includes('D3D12_RESOURCE_STATE_COPY_DEST')&&host.includes('if(interactive){\n            // Read-only previous-ID atlas')],
  ['PROGRESSIVE_CONVERGENCE_UNCHANGED',host.includes('!rw_rt_interactive::bypasses_target_spp(requestedProfile)')&&ray.includes('rwRt3bMotionPixels(hit,motionValid)')],
  ['POST_FENCE_MOTION_JSON',raster.indexOf('s20f0b_memory.sample(')>raster.indexOf('        submit();')&&report.includes('objectMotionFrames')&&report.includes('objectMotionNrdResets')],
  ['UNPROVEN_GPU_AND_PIXEL_GATES',contract.pixelParityVerified===false&&contract.aliasingApproved===false],
  ['NO_ALIASING_OR_ALLOC_OPTIMIZATION',!host.includes('CreatePlacedResource')&&!host.includes('D3D12_RESOURCE_BARRIER_TYPE_ALIASING')],
 ].map(([id,ok])=>({id,status:ok?'PASS':'FAIL'}));
 const failed=checks.filter(c=>c.status!=='PASS');
 return {contract:'RW_KERNEL_GPU_RT_INTERACTIVE_0B_MOTION_SOURCE_QA_0.1',status:failed.length?'FAIL':'PASS',
    sourceOnly:true,windowsMsvcRtxVerified:false,dxilShaderCompiled:false,
    pixelParityVerified:false,motionPixelCorrectnessVerified:false,aliasingApproved:false,
    tests:checks.length,passed:checks.length-failed.length,failed:failed.length,
    errors:failed.map(c=>c.id),checks};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const r=rtInteractive0bSourceQa(),file=join(ROOT,'build/rt_interactive0b_source_qa.json');
 mkdirSync(dirname(file),{recursive:true});writeFileSync(file,JSON.stringify(r,null,2)+'\n');
 console.log(`[${r.status}] RT_INTERACTIVE_0B GPU motion source ${r.passed}/${r.tests}`);
 for(const e of r.errors)console.error('[FAIL] '+e);
 if(r.status!=='PASS')process.exitCode=1;
}

/** S20F_0A: read-only resource estimate from exact S20E_19 SharedIntegrator source.
 * This is NOT runtime DXGI allocation / residency telemetry.
 */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const sourceRelative='engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h';
const originalText=readFileSync(resolve(root,sourceRelative),'utf8');
const bytes={RGBA8:4,RGBA16F:8,RGBA32F:16,R32F:4,R32_UINT:4,RG32F:8};
const resources=Object.freeze([
 {name:'output_',count:1,format:'RGBA8',role:'RT output'},
 {name:'hdr_',count:1,format:'RGBA32F',role:'Physical accumulation'},
 {name:'rt3b_aov_0_1',count:2,format:'RGBA16F',role:'Vendor AOV'},
 {name:'rt3b_aov_2',count:1,format:'RGBA32F',role:'Vendor normal guide',conditionalFormat:'RGBA16F'},
 {name:'rt3b_aov_3',count:1,format:'R32F',role:'ViewZ'},
 {name:'rt3b_aov_4_6',count:3,format:'RGBA16F',role:'Vendor AOV'},
 {name:'rt3b_aov_7',count:1,format:'RGBA32F',role:'Reference normal / diagnostic'},
 {name:'rt6_radiance_mean_',count:2,format:'RGBA32F',role:'Progressive FP32 mean'},
 {name:'rt6_canonical_',count:2,format:'RGBA32F',role:'Canonical geometry/color'},
 {name:'rt6_canonical_2',count:1,format:'R32_UINT',role:'Canonical InstanceID'},
 {name:'rt6_canonical_3',count:1,format:'RG32F',role:'Canonical guide'},
 {name:'rt6_samples_',count:3,format:'RGBA32F',role:'Per-dispatch sample AOV'},
 {name:'rt6_coverage_',count:1,format:'RG32F',role:'Coverage'},
 {name:'rt6_identity_anchor_',count:1,format:'R32_UINT',role:'Identity anchor'},
 {name:'relax_diffuse_',count:1,format:'RGBA16F',role:'Reconstruction output'},
 {name:'relax_specular_',count:1,format:'RGBA16F',role:'Reconstruction output'},
 {name:'relax_validation_',count:1,format:'RGBA8',role:'Diagnostic validation'},
 {name:'relax_composed_',count:1,format:'RGBA8',role:'Present output',size:'present'},
]);
const mustHave=[
 ['ensure_image',/void ensure_image\(uint32_t width,uint32_t height,uint32_t presentW,uint32_t presentH/],
 ['committed_resource',/CreateCommittedResource\(&h,D3D12_HEAP_FLAG_NONE/],
 ['8_aov',/const DXGI_FORMAT formats\[8\]/],
 ['2_fp32_mean',/for\(UINT i=0;i<2u;\+\+i\)\{\s*rt6_radiance_mean_\[i\]/],
 ['4_canonical',/const DXGI_FORMAT canonicalFormats\[4\]/],
 ['3_samples',/for\(UINT i=0;i<3u;\+\+i\)\{\s*rt6_samples_\[i\]/],
 ['relax_validation',/relax_validation_=create\(/],
 ['relax_composed',/image_desc\(presentW,presentH,DXGI_FORMAT_R8G8B8A8_UNORM\)/],
 ['nrd_bridge_conditional',/if\(rt3c2b_enabled_\)/],
];
export function generateS20F0ACensus({timestamp=new Date().toISOString()}={}){
 const cases=mustHave.map(([id,pattern])=>({id,status:pattern.test(originalText)?'PASS':'FAIL'}));
 const count=resources.reduce((n,v)=>n+v.count,0);
 const bppMax=resources.filter(r=>r.size!=='present').reduce((n,r)=>n+r.count*bytes[r.format],0);
 const bppMin=resources.filter(r=>r.size!=='present').reduce((n,r)=>n+r.count*bytes[r.conditionalFormat??r.format],0);
 cases.push({id:'texture_count_25',status:count===25?'PASS':'FAIL'});
 cases.push({id:'pixel_stride_range_244_252',status:bppMin===244&&bppMax===252?'PASS':'FAIL'});
 const resolutions=[{label:'1080p',width:1920,height:1080},{label:'1440p',width:2560,height:1440},{label:'4K',width:3840,height:2160}];
 const estimates=resolutions.flatMap(({label,width,height})=>[50,75,100].map(scalePercent=>{
   const internalWidth=Math.max(1,Math.ceil(width*scalePercent/100));
   const internalHeight=Math.max(1,Math.ceil(height*scalePercent/100));
   const outputBytes=width*height*4;
   const logicalMinBytes=internalWidth*internalHeight*bppMin+outputBytes;
   const logicalMaxBytes=internalWidth*internalHeight*bppMax+outputBytes;
   return {resolution:label,width,height,renderScalePercent:scalePercent,internalWidth,internalHeight,
    logicalMinBytes,logicalMaxBytes,logicalMinMiB:+(logicalMinBytes/1048576).toFixed(2),
    logicalMaxMiB:+(logicalMaxBytes/1048576).toFixed(2)};
 }));
 const build=JSON.parse(readFileSync(resolve(root,'SOURCE_IDENTITY.json'),'utf8')).build;
 const ok=cases.every(c=>c.status==='PASS');
 return {contract:'RW_GPU_S20F0A_SOURCE_RESOURCE_CENSUS_0.1',timestamp,sourceBuild:build,
  status:ok?'PASS':'FAIL',measurementKind:'SOURCE_MODEL_ESTIMATE',gpuRuntimeMeasured:false,
  source:{path:sourceRelative,sha256:createHash('sha256').update(originalText).digest('hex')},
  notes:['Formats are inferred from the source and may use 8 or 16 bytes for normal guide.',
    'Estimates exclude D3D12 heap alignment, NRD internal pools, raster, geometry, HDRI, upload/readback and residency.',
    'These are maximum-path texture allocations at a given viewport resolution, not per-backend measured usage.'],
  textureCount:count,logicalInternalBytesPerPixel:{minimum:bppMin,maximum:bppMax},
  resources,estimates,cases};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=generateS20F0ACensus();
 const out=process.argv.find(a=>a.startsWith('--out='))?.slice(6)||resolve(root,'build','s20f0a_source_resource_census.json');
 mkdirSync(dirname(resolve(out)),{recursive:true});writeFileSync(resolve(out),JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] S20F_0A source resource census ${report.textureCount} textures; JSON: ${out}`);
 if(report.status!=='PASS')process.exitCode=1;
}

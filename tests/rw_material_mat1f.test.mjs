import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {PROPERTY_GROUPS,MAP_INPUTS,compatibleAssets,isScalarMap,mapEncoding} from '../ui/material_properties.js';
import {TEXTURE_INPUTS} from '../ui/material_texture_drafts.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
test('property registry covers all approved groups, exactly existing maps and active legacy edits',()=>{
 assert.deepEqual(PROPERTY_GROUPS.map(([g])=>g),['BASE','SPECULAR','COAT','NORMAL / BUMP','TRANSMISSION','EMISSION','GEOMETRY','SUBSURFACE','FUZZ','THIN FILM']);
 const all=PROPERTY_GROUPS.flatMap(([,ps])=>ps);assert.equal(new Set(all.map(p=>p.id)).size,all.length);
 assert.deepEqual(MAP_INPUTS.map(p=>p.id).sort(),TEXTURE_INPUTS.map(p=>p[0]).sort());
 assert.deepEqual(all.filter(p=>p.key).map(p=>p.key).sort(),['clearcoat','color','emissionColor','emissionStrength','metallic','roughness']);
 assert.equal(all.find(p=>p.id==='specular_roughness').min,.04);
 assert.equal(all.find(p=>p.id==='geometry_normal').key,null);
});
test('picker only offers assets with matching interpretation; scalar map channels explicit',()=>{
 const d={assets:[{id:'c',descriptor:{colorEncoding:'srgb'}},{id:'d',descriptor:{colorEncoding:'data'}}]};
 for(const p of MAP_INPUTS){const color=['base_color','emission_color'].includes(p.id);assert.equal(mapEncoding(p.id),color?'srgb':'data');assert.deepEqual(compatibleAssets(d,p.id).map(a=>a.id),[color?'c':'d']);assert.equal(isScalarMap(p.id),['base_metalness','specular_roughness','coat_weight'].includes(p.id));}
});
test('property and workspace UI share authoritative transport, migrated resource actions and read-only graph',async()=>{
 const ui=read('ui/material_properties.js'),editor=read('ui/material_editor/parameters_workspace.js');assert.match(editor,/createMaterialProperties\(fields,/);assert.match(editor,/changeTexture:performRemote/);const shell=read('ui/material_editor/shell.js'),tex=read('ui/material_editor/textures_workspace.js'),graph=read('ui/material_editor/graph_workspace.js');assert.doesNotMatch(ui,/mp-tabs|drawTex\(|drawGraph\(/);assert.match(shell,/PROPERTY_ICONS\[def.icon\]/);assert.match(shell,/icon:'param'/);assert.match(shell,/icon:'slot'/);assert.match(shell,/icon:'graph'/);const imp=read('ui/material_editor/components/texture_import_dialog.js');assert.match(tex,/openTextureImport\(importHost,/);assert.match(imp,/await importSelectedTexture\(selected.path,invoke,slot,lane,true,selected.sha256\)/);assert.match(imp,/!capture\(\)\|\|!dialog.open/);assert.match(tex,/deleteTextureAsset/);assert.match(tex,/importTextureAsset/);assert.match(graph,/createGraphCanvas\(canvasHost,/);assert.match(ui,/revealTexture\(a.id\)/);assert.match(ui,/aria-expanded/);assert.match(ui,/openTextureImport\(panel,/);assert.match(ui,/!capture\(\)\|\|!host.contains\(panel\)/);assert.doesNotMatch(ui,/rw_material_texture_preview/);assert.match(graph,/No graph evaluator/);assert.match(ui,/Standard Beauty \/ Preview \/ Progressive \/ Interactive \/ RR \/ FINAL/);assert.match(ui,/input.disabled=!active/);assert.match(tex,/\['MATERIAL','SCENE','LIBRARY'\]/);assert.match(read('ui/shell.css'),/\.mp-row\{display:grid/);
 assert.match(shell,/onHistory\(kind\)/);assert.match(shell,/setHistory\(history/);assert.doesNotMatch(editor,/Undo material operation/);
 const {createTextureBindingActions,TEXTURE_DRAG}=await import('../ui/material_editor/texture_binding_actions.js');
 let valid=true;const calls=[],errors=[],handlers=new Map(),target={addEventListener:(key,fn)=>handlers.set(key,fn),classList:{add(){},remove(){}}};
 const actions=createTextureBindingActions({guard:()=>()=>valid,report:e=>errors.push(e),changeTexture:(kind,args)=>calls.push({kind,...args})});
 const p=MAP_INPUTS.find(x=>x.id==='base_color'),m={id:'user:m'},a={id:'tex_color',workspaceSource:{bundleKey:'a'.repeat(64),output:'image',semantic:'importColor',encoding:'png8.c3'},descriptor:{colorEncoding:'srgb'}},d={assets:[a,{id:'tex_data',descriptor:{colorEncoding:'data'}}]};
 actions.bindDrop(target,m,p,d,{repeatMm:125});const drop=id=>handlers.get('drop')({preventDefault(){},dataTransfer:{types:[TEXTURE_DRAG],getData:()=>id}});
 drop(a.id);assert.deepEqual(calls,[{kind:'assignTextureAsset',input:'base_color',channels:'rgb',repeatMm:125,assetId:a.id}]);drop('tex_data');valid=false;drop(a.id);assert.equal(calls.length,1);assert.deepEqual(errors,['Error: MATERIAL_TEXTURE_INTERPRETATION_MISMATCH','Error: MATERIAL_EDITOR_STALE_STATE']);

});

test('MAT-1G range control shares tokenized square track and thumb, no browser accent',()=>{const css=read('ui/styles/50-viewport-appearance.css');for(const part of ['::-webkit-slider-runnable-track','::-webkit-slider-thumb','::-moz-range-track','::-moz-range-thumb'])assert.ok(css.includes(':is(.rw-app-slider,.mp-row) input[type=range]'+part));assert.doesNotMatch(css,/\.mp-row input\[type=range\]\{[^}]*accent-color/);assert.doesNotMatch(css,/\.mp-[^{}]*\{[^{}]*#879aa8/);assert.match(read('ui/material_editor/texture_binding_actions.js'),/application\/x-rw-texture-id/);});

test('WS.2A fit, anchored zoom, tile hit coordinates and display channel matrices',async()=>{
 const {fitTextureScale,textureViewRect,texturePixelAt,zoomTextureAt,textureChannelMatrix}=await import('../ui/material_editor/components/texture_viewer.js');
 assert.equal(fitTextureScale(420,220,200,100),2);assert.equal(fitTextureScale(620,320,200,100,true),1);
 const r=textureViewRect(620,320,200,100,1,0,0,true);assert.deepEqual(r,{x:10,y:10,w:200,h:100,n:3});
 assert.deepEqual(texturePixelAt(r,210,110,200,100),{x:0,y:0,tileX:0,tileY:0});
 assert.deepEqual(texturePixelAt(r,609,309,200,100),{x:199,y:99,tileX:1,tileY:1});
 assert.equal(texturePixelAt(r,610,310,200,100),null);assert.equal(texturePixelAt(r,9,10,200,100),null);
 const before=textureViewRect(400,200,100,50,2,8,-4),point={x:173,y:91};const z=zoomTextureAt(2,4,8,-4,point.x,point.y,400,200),after=textureViewRect(400,200,100,50,z.scale,z.panX,z.panY);
 assert.deepEqual(texturePixelAt(before,point.x,point.y,100,50),texturePixelAt(after,point.x,point.y,100,50));
 assert.equal(textureChannelMatrix('RGB'),null);for(const [index,c] of ['R','G','B','A'].entries()){const values=textureChannelMatrix(c).split(' ').map(Number);assert.equal(values.length,20);for(let i=0;i<3;i++)assert.equal(values[i*5+index],1);assert.deepEqual(values.slice(15),[0,0,0,0,1]);}
});
test('WS.2A texture scope and type filters use real bindings, including unassigned resources',async()=>{
 const {filterTextureAssets}=await import('../ui/material_editor/textures_workspace.js');
 const a=(id,colorEncoding)=>({id,descriptor:{colorEncoding,width:128,height:64}}),d={assets:[a('color','srgb'),a('normal','data'),a('unused','data')],bindings:[{assetId:'color',materialId:'m',input:'base_color'},{assetId:'normal',materialId:'other',input:'geometry_normal'}]};
 const ids=(scope,kind,filter='')=>filterTextureAssets(d,'m',{scope,kind,filter}).map(x=>x.id);
 assert.deepEqual(ids('MATERIAL','ALL'),['color']);assert.deepEqual(ids('SCENE','DATA'),['normal','unused']);assert.deepEqual(ids('SCENE','NORMAL'),['normal']);assert.deepEqual(ids('SCENE','UNUSED'),['unused']);assert.deepEqual(ids('SCENE','COLOR','128x64'),['color']);assert.deepEqual(ids('LIBRARY','ALL'),[]);
});

test('PT.2A preview dimensions and binary PNG transport fail closed',async()=>{
 const {previewDimensions,validatePreviewPng}=await import('../ui/material_editor/components/procedural_preview.js');
 assert.deepEqual(previewDimensions([600,300]),[512,256]);assert.deepEqual(previewDimensions([50,100],128),[64,128]);assert.deepEqual(previewDimensions([.1,100000],64),[1,64]);assert.throws(()=>previewDimensions([0,100]));assert.deepEqual(previewDimensions([100,100],512),[512,512]);assert.deepEqual(previewDimensions([100,50],1024),[1024,512]);assert.throws(()=>previewDimensions([100,100],2048));
 const bytes=new Uint8Array(33);bytes.set([137,80,78,71,13,10,26,10]);const h=new DataView(bytes.buffer);h.setUint32(8,13);h.setUint32(12,0x49484452);h.setUint32(16,256);h.setUint32(20,128);assert.equal(validatePreviewPng(bytes,256,128),bytes);assert.throws(()=>validatePreviewPng(bytes,128,256));assert.throws(()=>validatePreviewPng('base64',256,128));
 const bridge=read('src-tauri/src/procedural_texture_preview.rs');assert.match(bridge,/window.label\(\)!="material-editor"/);assert.match(bridge,/spawn_blocking/);assert.match(bridge,/Response::new\(bytes\)/);assert.match(bridge,/PT_BUSY/);assert.doesNotMatch(bridge,/rw_kernel_gpu|rw_pilot|write_file|data_base64/);
});

test('PT.2B draft set binary receipt is complete, typed, bounded and rejects malformed maps',async()=>{
 const {validateDraftSet}=await import('../ui/material_editor/components/procedural_preview.js');
 const recipe={id:'test',outputs:[{id:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb'},{id:'height',semantic:'height',encoding:'data16.r'}]};
 const hash='a'.repeat(64),channel={min:0,max:1,clipped:0};
 const receipt={schema:'rw.pt.draftTransport/1',recipeId:recipe.id,width:64,height:32,profile:'rw.pt.cpu.preview/1',identity:{scheme:'rw.pt.semantic.local/1',recipeSha256:hash,generationSha256:hash},outputs:recipe.outputs.map((o,i)=>({...o,sha256:hash,offset:i*33,length:33,channels:Array(i?1:3).fill(channel)}))};
 const png=(depth,type)=>{const b=new Uint8Array(33),h=new DataView(b.buffer);b.set([137,80,78,71,13,10,26,10]);h.setUint32(8,13);h.setUint32(12,0x49484452);h.setUint32(16,64);h.setUint32(20,32);b[24]=depth;b[25]=type;return b;};
 const pack=(r=receipt,maps=[png(8,2),png(16,0)])=>{const h=new TextEncoder().encode(JSON.stringify(r)),p=new Uint8Array(4+h.length+maps.reduce((n,m)=>n+m.length,0));new DataView(p.buffer).setUint32(0,h.length,true);p.set(h,4);let k=4+h.length;for(const m of maps){p.set(m,k);k+=m.length;}return p;};
 const parsed=validateDraftSet(pack(),recipe,64,32);assert.equal(parsed.maps.size,2);assert.equal(parsed.maps.get('height').png[24],16);assert.equal(parsed.receipt.identity.generationSha256,hash);
 for(const change of [r=>r.outputs.pop(),r=>r.outputs[1].offset=0,r=>r.outputs[1].length=99,r=>r.outputs[1].id='baseColor',r=>r.outputs[0].channels[0].clipped=1,r=>r.outputs[0].sha256='bad',r=>r.width=63,r=>r.identity.scheme='unknown',r=>r.recipeId='other']){const r=structuredClone(receipt);change(r);assert.throws(()=>validateDraftSet(pack(r),recipe,64,32));}
 assert.throws(()=>validateDraftSet(pack(receipt,[png(8,2),png(8,0)]),recipe,64,32));assert.throws(()=>validateDraftSet(pack().subarray(0,-1),recipe,64,32));assert.throws(()=>validateDraftSet(pack(receipt,[png(8,2),png(16,0),new Uint8Array(1)]),recipe,64,32));
 const bridge=read('src-tauri/src/procedural_texture_preview.rs');assert.match(bridge,/run_draft\(window,job_id,request_json,true\)/);assert.match(bridge,/run_draft\(window,job_id,request_json,false\)/);assert.match(bridge,/bake_builtin_draft\(&request/);assert.match(read('src-tauri/src/main.rs'),/procedural_texture_preview::rw_pt_bake_draft/);
});

test('PT.2B all 48 bundled recipe DAGs use exact typed executable registry signatures',()=>{
 const base='engine/rw_texture_engine/',registry=JSON.parse(read(base+'resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json')).operators;
 const ids=['checker','grid','stripes','gradient','dots','perforation','brick','concrete','brushed_metal','powder_coating','rubber','fabric','tread_plate','shape_composition','mask_composition','rounded_slot_panel','hex_nut_outline','mask_panel_outline','mask_distance_feather','chamfered_panel_ellipse','arc_gauge_mark','sdf_panel_frame','sdf_smooth_connector','sdf_chamfer_connector','sdf_redistance_outline','linear_vent_panel','rectangular_perforation','radial_flange','staggered_perforation','concentric_slots','mirror_corner_panel','border_fastener_panel','corner_mount_panel','scatter_instance_variation','path_slot_panel','suppressed_fastener_panel','raised_beveled_panel','recessed_slot_profile','v_groove_panel','u_groove_seal','raised_rim_panel','countersink_fastener','stepped_relief_panel','layered_round_panel','radial_fastener_recess','custom_terraced_panel','custom_contour_channel','custom_signed_rim'];
 const builtin=read(base+'src/builtin.rs');assert.deepEqual([...builtin.matchAll(/\("([a-z_]+)",include_str!\("\.\.\/resources\/recipes\/([a-z_]+)\.json"\)\)/g)].map(m=>{assert.equal(m[1],m[2]);return m[1];}),ids);
 const ops=new Map(registry.filter(o=>['PT.1A','PT.1B','SC-0','SC-0b','SC-0c','SC-1a','SC-1b','SC-2a','SC-2b','SC-3a','SC-3b','SC-3c1','SC-3c2','SC-4a','SC-4b1','SC-4b2'].includes(o.stage)).map(o=>[o.id,o]));
 const encTypes={'srgb8.rgb':'F.color3','srgb8.rgba':'F.color4','data8.r':'F.float','data16.r':'F.float','data8.rgb':'F.vec3','normal8.rgb':'F.normalTS'};
 for(const id of ids){const r=JSON.parse(read(base+'resources/recipes/'+id+'.json'));assert.equal(r.id,id);assert.equal(r.schema,'rw.texture.recipe/0.2');assert.deepEqual(r.dependencies,{});const params=new Map(r.parameters.map(p=>[p.id,p.type])),nodes=new Map(r.nodes.map(n=>[n.id,n]));assert.equal(params.size,r.parameters.length);assert.equal(nodes.size,r.nodes.length);
  const seen=new Set(),visiting=new Set();const field=(node,port)=>{const n=nodes.get(node);assert.ok(n,id+': missing node '+node);const sig=ops.get(n.op);assert.ok(sig,id+': unsupported '+n.op);const p=sig.outputs.find(p=>p.id===port);assert.ok(p,id+': missing port '+port);return p.type;};
  const visit=n=>{if(seen.has(n.id))return;assert.ok(!visiting.has(n.id),id+': cycle');visiting.add(n.id);const sig=ops.get(n.op);assert.ok(sig,n.op);assert.deepEqual(Object.keys(n.inputs).sort(),sig.inputs.map(p=>p.id).sort());for(const p of sig.inputs){const x=n.inputs[p.id];if('node' in x){assert.equal(field(x.node,x.port),p.type);visit(nodes.get(x.node));}else if('param' in x){assert.equal(params.get(x.param),p.type);}else{assert.ok(Object.hasOwn(x,'value')&&p.type.startsWith('U.'),id+': wrong literal carrier');}}visiting.delete(n.id);seen.add(n.id);};
  for(const n of r.nodes)visit(n);assert.equal(new Set(r.outputs.map(o=>o.id)).size,r.outputs.length);for(const o of r.outputs)assert.equal(field(o.source.node,o.source.port),o.semantic==='mask'?'F.mask':encTypes[o.encoding]);
 }
});

test('PT.2C high-resolution draft transport and live lifecycle guards',async()=>{
 const {validatePreviewPng,previewDimensions}=await import('../ui/material_editor/components/procedural_preview.js');
 assert.deepEqual(previewDimensions([100,100]),[512,512]);assert.deepEqual(previewDimensions([20,40],1024),[512,1024]);
 const png=new Uint8Array(4*1024*1024),h=new DataView(png.buffer);png.set([137,80,78,71,13,10,26,10]);h.setUint32(8,13);h.setUint32(12,0x49484452);h.setUint32(16,1024);h.setUint32(20,1024);assert.equal(validatePreviewPng(png,1024,1024),png);assert.throws(()=>validatePreviewPng(new Uint8Array(5*1024*1024+1),1024,1024));
 const ui=read('ui/material_editor/components/procedural_preview.js');assert.match(ui,/addEventListener\('input'/);assert.match(ui,/setTimeout\(\(\)=>\{timer=null;drain\(\);\},300\)/);assert.match(ui,/!pendingGuard\?\.\(\)/);assert.match(ui,/token!==version\|\|!capture\(\)/);assert.match(ui,/invalidFields\.size/);assert.match(ui,/syncStatus\(\);drain\(\)/);assert.match(ui,/live=true/);
 const host=read('src-tauri/src/procedural_texture_preview.rs');assert.match(host,/len>5\*1024\*1024/);assert.match(host,/>32\*1024\*1024/);
 const builtin=read('engine/rw_texture_engine/src/builtin.rs');assert.match(builtin,/catalog_row_at\(id,raw,1024\)/);assert.match(builtin,/width:extent,height:extent/);assert.match(builtin,/if \*lesson=="E08"\{256\}else\{1024\}/);assert.match(builtin,/stage_builtin_set\(request,cancelled\)\?\.into_draft/);assert.match(builtin,/evaluate_admitted_source\(&plan,&mut cancelled\)/);assert.match(read('engine/rw_texture_engine/src/generator_interface.rs'),/validate_generated_payload\(plan,&draft\)/);
});

test('PT.3B.1 production extent and receipt are independent of preview, and save owns no client bytes/path',async()=>{
 const {productionDimensions,previewDimensions,validateProductionReceipt}=await import('../ui/material_editor/components/procedural_preview.js');
 assert.deepEqual(previewDimensions([200,100]),[512,256]);assert.deepEqual(productionDimensions([200,100]),[2048,1024]);assert.deepEqual(productionDimensions([100,200],4096),[2048,4096]);assert.throws(()=>previewDimensions([100,100],4096));assert.throws(()=>productionDimensions([100,100],8192));
 const h='a'.repeat(64),recipe={id:'checker',outputs:[{},{}]},r={schema:'rw.pt.productionReceipt/0.1',stageId:'pt-1',recipeId:'checker',width:2048,height:1024,count:2,generationSha256:h,contentHash:'sha256:'+h,byteLength:123,path:'textures/production/'+h+'.rwptset'};
 assert.equal(validateProductionReceipt(r,recipe,2048,1024,'pt-1'),r);
 for(const patch of [{stageId:'old'},{width:512},{count:1},{path:'../file'},{contentHash:'bad'},{byteLength:240*1024*1024+1}])assert.throws(()=>validateProductionReceipt({...r,...patch},recipe,2048,1024,'pt-1'));
 const native=read('src-tauri/src/procedural_texture_production.rs');assert.match(native,/acquire_job\(job_id.clone\(\)\)/);assert.match(native,/stage_builtin_production\(&request/);assert.match(native,/commit_source\(pilot,&compiler,key,&stage.bytes\)/);const storage=read('src-tauri/src/material_texture_storage.rs');assert.match(storage,/p.put_file\(path,bytes,expected\)/);assert.match(storage,/p.get_file\(path\)/);assert.match(native,/PT_SAVE_UNCERTAIN/);assert.doesNotMatch(native,/publish_resource|base64|rw_kernel_gpu/);
 const ui=read('ui/texture_graph/unified_output.js');assert.match(ui,/source.draft\?'DOCUMENT':'2048'/);assert.match(ui,/rw_pt_production_save',\{stageId:r.receipt.stageId\}/);assert.match(ui,/rw_pt_production_discard/);
});

test('PT compact inspector palette preserves linear RGB semantics and bounded UI steps',async()=>{
 const {linearRGBHex,hexLinearRGB,parameterStep}=await import('../ui/material_editor/components/property_controls.js');
 assert.equal(linearRGBHex([0,1,.5]),'#00ffbc');assert.equal(linearRGBHex([.035,.055,.075]),'#35424d');
 assert.deepEqual(hexLinearRGB('#0000ff'),[0,0,1]);assert.ok(Math.abs(hexLinearRGB('#808080')[0]-.21586)<.00001);assert.throws(()=>hexLinearRGB('red'));
 for(let i=0;i<256;i++){const hex='#'+i.toString(16).padStart(2,'0').repeat(3);assert.equal(linearRGBHex(hexLinearRGB(hex)),hex);}
 assert.equal(parameterStep({min:0,max:1}),.01);assert.equal(parameterStep({min:2,max:48,step:2,integer:true}),2);assert.equal(parameterStep({integer:true}),1);
 const ui=read('ui/material_editor/components/procedural_preview.js');assert.match(ui,/bindNumericLabelScrub\(name,n/);assert.match(ui,/c.type='color'/);assert.match(ui,/hexLinearRGB\(c.value\)/);assert.match(ui,/range.type='range'/);assert.match(read('ui/scrub_fields.js'),/lostpointercapture/);
});
test('PT.3B.2a saved image transport is bounded and rejects wrong bundle/output/PNG metadata',async()=>{
 const {parseSavedImage}=await import('../ui/material_editor/components/saved_production.js');const key='a'.repeat(64),other='b'.repeat(64);
 const png=new Uint8Array(33);png.set([137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82]);const v=new DataView(png.buffer);v.setUint32(16,4096);v.setUint32(20,2048);png[24]=8;png[25]=2;
 const r={schema:'rw.pt.savedImage/0.1',key,recipeId:'checker',width:4096,height:2048,tileSizeMm:[200,100],seed:0,identity:{generationSha256:other},outputs:[{id:'baseColor',length:33,sha256:other,encoding:'srgb8.rgb'}],selected:'baseColor',byteLength:1024};
 const pack=(receipt,bytes=png)=>{const header=new TextEncoder().encode(JSON.stringify(receipt)),result=new Uint8Array(4+header.length+bytes.length);new DataView(result.buffer).setUint32(0,header.length,true);result.set(header,4);result.set(bytes,4+header.length);return result;};
 assert.equal(parseSavedImage(pack(r),key).receipt.width,4096);assert.throws(()=>parseSavedImage(pack(r),other));assert.throws(()=>parseSavedImage(pack(r),key,'normal'));
 for(const patch of [{width:4097},{height:1024},{selected:'other'},{outputs:[]},{byteLength:240*1024*1024+1}])assert.throws(()=>parseSavedImage(pack({...r,...patch}),key));
 const broken=png.slice();broken[25]=6;assert.throws(()=>parseSavedImage(pack(r,broken),key));
 const host=read('src-tauri/src/procedural_texture_production.rs');assert.match(host,/pilot.list_files\(Some\("textures\/production"\)\)/);assert.match(host,/saved_image\(&bytes,&key,output\)/);assert.match(host,/read_bundle\(bytes,key\)/);assert.match(host,/bundle_key\(path\)/);assert.match(host,/hash\(png\)/);const browser=read('ui/material_editor/textures_workspace.js');assert.match(browser,/saved\?\.renderCards\(grid/);assert.doesNotMatch(browser,/\['IMAGES','PROCEDURAL','SAVED SETS'\]/);
});

 test('PT.3B.2b named resource catalog validates identities and exact revisions',async()=>{
 const {parseRegistryRows}=await import('../ui/material_editor/components/saved_production.js');const h='a'.repeat(64),r={uid:'res_pt_'+h,revision:2,name:'Fabric',contentHash:'sha256:'+h};assert.deepEqual(parseRegistryRows([r]),[r]);
 for(const patch of [{uid:'../x'},{revision:0},{revision:1.5},{name:''},{contentHash:'bad'}])assert.throws(()=>parseRegistryRows([{...r,...patch}]));assert.throws(()=>parseRegistryRows([r,r]));
 const host=read('src-tauri/src/procedural_texture_registry.rs');assert.match(host,/pilot.publish_resource\(d,expected_revision,"RPKG",&bytes\)/);assert.match(host,/pilot.materialize_resource\(reference\(uid,Some\(rev\)\)\)/);assert.match(host,/PT_PUBLISH_UNCERTAIN/);assert.match(host,/permissions.resource_write/);assert.match(host,/package\(uid,bundle\)\?\.as_slice\(\)!=bytes/);assert.match(host,/PT_REVISION_CONFLICT/);assert.match(read('rw_tool.manifest.json'),/RESOURCE_PROVIDER/);
 });

test('PT.2F production dimensions include small sizes; LIVE control belongs to viewer not inspector',async()=>{
 const {productionDimensions,previewDimensions}=await import('../ui/material_editor/components/procedural_preview.js');
 for(const n of [64,128,256,512,1024,2048,4096])assert.deepEqual(productionDimensions([100,50],n),[n,n/2]);
 assert.deepEqual(previewDimensions([100,50]),[512,256]);assert.throws(()=>productionDimensions([100,50],32));
 const ui=read('ui/material_editor/components/procedural_preview.js'),viewer=read('ui/material_editor/components/texture_viewer.js');
 assert.doesNotMatch(ui,/labelled\('Live update'/);assert.match(ui,/automaticJob&&job/);assert.match(ui,/generate\(true\)/);assert.doesNotMatch(ui,/rw_pt_production_bake|mountUnifiedOutput/);assert.match(ui,/viewer.setLiveControl/);assert.match(viewer,/liveButton.hidden=!liveControl/);assert.match(viewer,/liveButton\.disabled=!running\|\|busy/);assert.match(viewer,/aria-pressed.*liveControl/);
});
test('PT.3B.2b.2a standalone image Resource typed catalog and exact binary receipt',async()=>{
 const {parseImageRows,imageType,parsePublishedImage}=await import('../ui/material_editor/components/saved_production.js');
 const h='a'.repeat(64),j='b'.repeat(64),k='c'.repeat(64),c={schema:'rw.pt.imageResource/0.1',source:{scope:'SELF',resourceUid:'res_pt_'+h,acceptedRevision:2},sourceContentHash:'sha256:'+j,output:'normal',semantic:'normalTS',encoding:'normal8.rgb',width:64,height:32,tileSizeMm:[100,50],pngSha256:'sha256:'+k};
 const r={uid:'res_ptimg_'+k,revision:1,name:'Normal',contentHash:'sha256:'+h,catalog:c};
 assert.deepEqual(parseImageRows([r]),[r]);assert.equal(imageType(c),'NORMAL');assert.equal(imageType({...c,semantic:'baseColor',encoding:'srgb8.rgb'}),'COLOR');assert.equal(imageType({...c,semantic:'height',encoding:'data16.r'}),'DATA');
 for(const patch of [{revision:2},{uid:'res_pt_'+k},{catalog:{...c,encoding:'srgb8.rgb'}},{catalog:{...c,source:{...c.source,acceptedRevision:0}}},{catalog:{...c,width:0}},{catalog:{...c,pngSha256:'bad'}}])assert.throws(()=>parseImageRows([{...r,...patch}]));assert.throws(()=>parseImageRows([r,r]));
 const png=new Uint8Array(33);png.set([137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82]);const v=new DataView(png.buffer);v.setUint32(16,64);v.setUint32(20,32);png[24]=8;png[25]=2;
 const pack=(row,bytes=png)=>{const head=new TextEncoder().encode(JSON.stringify({schema:'rw.pt.imageView/0.1',resource:row})),out=new Uint8Array(4+head.length+bytes.length);new DataView(out.buffer).setUint32(0,head.length,true);out.set(head,4);out.set(bytes,4+head.length);return out;};
 assert.equal(parsePublishedImage(pack(r),r).row.uid,r.uid);assert.throws(()=>parsePublishedImage(pack(r),{...r,contentHash:'sha256:'+j}));assert.throws(()=>parsePublishedImage(pack({...r,catalog:{...c,width:128}}),r));
 const bad=png.slice();bad[24]=16;assert.throws(()=>parsePublishedImage(pack(r,bad),r));
 const host=read('src-tauri/src/procedural_texture_registry.rs');assert.match(host,/image_from_set\(&set,&uid,revision,&output\)/);assert.match(host,/pilot.publish_resource\(d,0,"RPKG",&bytes\)/);assert.match(host,/image_pinned\(pilot,&image_uid,&h\)/);assert.match(host,/image_package\(uid,&m,png\)\?\.as_slice\(\)!=bytes/);assert.match(host,/output_format\(/);assert.doesNotMatch(read('src-tauri/src/main.rs'),/procedural_texture_registry::rw_pt_image_open/);
});

test('PT.3B.2b.2b typed candidate selection pins scope, revision and hash without assignment',async()=>{
 const {parseImageRows,parsePublishedImage,imageReference,imageOpenArgs,imageKey,compatiblePublishedImage}=await import('../ui/material_editor/image_resources.js');
 const h='a'.repeat(64),c={schema:'rw.pt.imageResource/0.1',source:{scope:'SELF',resourceUid:'res_pt_'+h,acceptedRevision:2},sourceContentHash:'sha256:'+h,output:'normal',semantic:'normalTS',encoding:'normal8.rgb',width:64,height:32,tileSizeMm:[100,50],pngSha256:'sha256:'+h};
 const r={uid:'res_ptimg_'+h,revision:1,name:'Normal',contentHash:'sha256:'+h,catalog:c},lib={...r,libraryUid:'lib_example'};
 assert.deepEqual(parseImageRows([r,lib]),[r,lib]);assert.notEqual(imageKey(r),imageKey(lib));assert.throws(()=>parseImageRows([lib,lib]));for(const libraryUid of ['',null,'lib_','prj_a','lib_../x'])assert.throws(()=>parseImageRows([{...r,libraryUid}]));
 assert.deepEqual(imageReference(r),{scope:'SELF',resourceUid:r.uid,acceptedRevision:1});assert.deepEqual(imageReference(lib),{scope:'LIBRARY',libraryUid:'lib_example',resourceUid:r.uid,acceptedRevision:1});assert.deepEqual(imageOpenArgs(lib,'job'),{jobId:'job',uid:r.uid,contentHash:r.contentHash,libraryUid:'lib_example'});
 assert.equal(compatiblePublishedImage(lib,'geometry_normal'),true);assert.equal(compatiblePublishedImage(lib,'specular_roughness'),false);assert.equal(compatiblePublishedImage({...r,catalog:{...c,semantic:'roughness',encoding:'data8.r'}},'specular_roughness'),true);assert.equal(compatiblePublishedImage({...r,catalog:{...c,semantic:'roughness',encoding:'data16.r'}},'specular_roughness'),false);assert.equal(compatiblePublishedImage({...r,catalog:{...c,semantic:'baseColor',encoding:'srgb8.rgb'}},'base_color'),true);
 const png=new Uint8Array(33);png.set([137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82]);const v=new DataView(png.buffer);v.setUint32(16,64);v.setUint32(20,32);png[24]=8;png[25]=2;
 const pack=row=>{const head=new TextEncoder().encode(JSON.stringify({schema:'rw.pt.imageView/0.1',resource:row})),out=new Uint8Array(4+head.length+png.length);new DataView(out.buffer).setUint32(0,head.length,true);out.set(head,4);out.set(png,4+head.length);return out;};
 assert.deepEqual(parsePublishedImage(pack(lib),lib).row,lib);assert.throws(()=>parsePublishedImage(pack(r),lib));assert.throws(()=>parsePublishedImage(pack(lib),r));
 const host=read('src-tauri/src/procedural_texture_registry.rs');assert.match(host,/image_pinned_ref\(pilot,&uid,library_uid.as_deref\(\),&content_hash\)/);assert.match(host,/meta\["reference"\]!=requested/);assert.match(host,/Some\("LIBRARY"\)/);
 const picker=read('ui/material_editor/components/published_image_picker.js');assert.match(picker,/compatiblePublishedImage\(result.row,input\)/);assert.match(picker,/isMounted\(\)/);assert.match(picker,/URL.revokeObjectURL/);assert.doesNotMatch(picker,/assignTextureAsset|attachTexture|dataBase64/);assert.match(read('ui/material_properties.js'),/publishedPicker=createWorkspaceTexturePicker/);assert.match(read('ui/material_editor/parameters_workspace.js'),/suspend\(\)\{closeProjectLibrary\(root\);stopInstance\(\);closeEditorDialog\(root\);properties\.suspend\(\)/);
});

test('PT.3C.1 byte-free binding candidate and CPU proof receipt preserve scope, physical axes and channels',async()=>{
 const {revisionBindingCandidate,validateBindingCheck}=await import('../ui/material_editor/image_resources.js');
 const h='a'.repeat(64),j='b'.repeat(64),r={uid:'res_ptimg_'+h,revision:1,libraryUid:'lib_fixture',name:'Packed',contentHash:'sha256:'+h,catalog:{schema:'rw.pt.imageResource/0.1',source:{scope:'SELF',resourceUid:'res_pt_'+h,acceptedRevision:2},sourceContentHash:'sha256:'+h,output:'packed',semantic:'packedData',encoding:'data8.rgb',width:64,height:32,tileSizeMm:[100,50],pngSha256:'sha256:'+j}};
 const b=revisionBindingCandidate(r,'specular_roughness','g');assert.deepEqual(b.reference,{scope:'LIBRARY',libraryUid:'lib_fixture',resourceUid:r.uid,acceptedRevision:1});assert.deepEqual(b.repeatSizeMm,[100,50]);assert.equal(b.channels,'g');assert.equal(b.pngSha256,'sha256:'+j);assert.ok(!JSON.stringify(b).includes('dataBase64'));
 assert.throws(()=>revisionBindingCandidate(r,'base_color','rgb'));assert.throws(()=>revisionBindingCandidate(r,'specular_roughness','a'));assert.throws(()=>revisionBindingCandidate({...r,catalog:{...r.catalog,encoding:'data16.r',semantic:'roughness'}},'specular_roughness','r'));
 const receipt={schema:'rw.pt.materialInputCheck/0.1',binding:b,fingerprint:h,mipCount:7,retainedMipBytes:(2048+512+128+32+8+2+1)*16};assert.equal(validateBindingCheck(receipt,b),receipt);
 for(const patch of [{mipCount:6},{fingerprint:'bad'},{retainedMipBytes:16},{binding:{...b,channels:'b'}},{binding:{...b,reference:{...b.reference,libraryUid:'lib_other'}}},{binding:{...b,repeatSizeMm:[50,100]}}])assert.throws(()=>validateBindingCheck({...receipt,...patch},b));
 const native=read('src-tauri/src/procedural_texture_registry.rs'),core=read('engine/rw_material_system/src/revision_binding.rs');assert.match(native,/binding\.prepare\(provider\)/);assert.match(native,/image_pinned_ref\(pilot,&r\.resource_uid,r\.library_uid\.as_deref\(\),&binding\.content_hash\)/);assert.match(native,/rw_pt_image_check_binding/);assert.match(core,/prepare_inputs\(&m,&checked,ENCODED_BUDGET,DECODED_BUDGET\)/);assert.match(core,/p\.descriptor_content_hash!=self\.binding\.content_hash/);assert.doesNotMatch(read('src-tauri/src/main.rs'),/procedural_texture_registry::rw_pt_image_check_binding/);
});

test('T3.1 shared SCENE browser filters saved sources independently of usage',async()=>{
 const {filterSourceRows}=await import('../ui/material_editor/textures_workspace.js');
 const d={assets:[{id:'a',workspaceSource:{bundleKey:'k'}}],bindings:[{assetId:'a'}]};
 const rows=[{key:'k',name:'Steel',outputs:[{id:'image',semantic:'importColor',encoding:'png8.c3'}]},{key:'s',name:'PBR',outputs:[{id:'baseColor',semantic:'baseColor',encoding:'srgb8.rgb'},{id:'normal',semantic:'normalTS',encoding:'normal8.rgb'}]},{key:'z',name:'Archived',archived:true,outputs:[{id:'image',semantic:'importData',encoding:'png8.c1'}]}];
 const keys=options=>filterSourceRows(rows,d,options).map(r=>r.key);
 assert.deepEqual(keys({kind:'ALL'}),['k','s']);assert.deepEqual(keys({unused:true}),['s']);assert.deepEqual(keys({kind:'SET'}),['s']);assert.deepEqual(keys({filter:'steel'}),['k']);assert.deepEqual(keys({archived:true}),['k','s','z']);
});

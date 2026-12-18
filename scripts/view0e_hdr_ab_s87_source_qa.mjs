/** S20F87: Render Viewer HDR/SDR A/B integration, no GPU/native changes. */
import {readFileSync} from 'node:fs';
import {resolve,join,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function verifyView0E(reader=read){
 const faults=[],check=(ok,id)=>{if(!ok)faults.push(id)};
 const ui=reader('ui/render_viewer/main.js'),canvas=reader('ui/render_viewer/compare.js');
 const codec=reader('ui/render_viewer/codec.js'),html=reader('ui/render-viewer.html');
 const s85=reader('scripts/view0d2_hdr_preview_s85_source_qa.mjs');
 check(/function compareReady\(\)\{[^\n]+matchingResolution\(frame\(pairA\),frame\(pairB\)\)/.test(ui)&&
   !/!isHdr\(frame\(pairA\)\)|!isHdr\(frame\(pairB\)\)/.test(ui),'AB_ACCEPTS_REAL_HDR_AND_SDR');
 check(/assignA.disabled=!selected\|\|busy;assignB.disabled=!selected\|\|busy/.test(ui)&&
   !/assign[AB]\.disabled=[^;]+isHdr\(selected\)/.test(ui),'HDR_TOOLBAR_ASSIGN_ENABLED');
 check(/async function setPair\(slot,id\)\{if\(!frame\(id\)\)throw/.test(ui)&&
   !ui.includes('VIEW0C_ASSIGN_SDR_ONLY'),'HDR_ASSIGN_ALLOWED');
 check(/function openMenu\(id,x,y\)/.test(ui)&&
   /for\(const el of menu.querySelectorAll\('\[data-action\]'\)\)el.hidden=false/.test(ui)&&
   !/\[data-action="a"\]\S*hidden=true|\[data-action="b"\]\S*hidden=true/.test(ui)&&
   /data-action="a"/.test(html)&&/data-action="b"/.test(html),'HDR_CONTEXT_MENU_AB_VISIBLE');
 check(/async function selectFrame\(id\)/.test(ui)&&
   !ui.includes("if(isHdr(next)&&mode!=='single'){mode='single'")&&
   /persistPair\(\)/.test(ui),'AB_PAIR_SURVIVES_SELECTION');
 check(/hdr\.filter\(isValidHdrFullReceipt\)/.test(ui)&&
   /FULL_INTERNAL_DXR_PROGRESSIVE_PHYSICAL_HDR/.test(codec)&&
   /FULL_INTERNAL_DXR_PROGRESSIVE_BEAUTY_HDR/.test(codec)&&
   /scene-linear-FP32/.test(codec)&&/histogram\.length===64/.test(codec),'HISTORY_VALIDATES_BOTH_EXR_VARIANTS');
 check(/view\.setPair\(a\.img,b\.img,\{width:a\.meta\.width,height:a\.meta\.height\}\)/.test(ui)&&
   /this\.pairExtent\?validExtent\(this\.pairExtent\)/.test(canvas)&&
   /const extent=this\.mode==='single'\?source:this\.pairExtent\|\|source/.test(canvas)&&
   /fitScale\(\)\{const img=this\.activeExtent\(\)/.test(canvas),'NATIVE_PIXEL_ALIGNMENT_DESPITE_BOUNDED_PREVIEW');
 check(/compareHasHdr\(\)/.test(ui)&&
   /exposureControl\.disabled=busy\|\|!\(isHdr\(selected\)\|\|compareHasHdr\(\)\)/.test(ui)&&
   /if\(isHdr\(selected\)\|\|compareHasHdr\(\)\)void display\(\)/.test(ui),'COMMON_HDR_PREVIEW_EV');
 check(/if\(mode!=='single'&&compareReady\(\)\)\{\s*const surface=boundedComparisonCanvas\(\)/.test(ui)&&
   /storeCanvas\(surface,'VIEWER_COMPARISON_SDR',\{selectStored:false\}\)/.test(ui)&&
   /if\(isHdr\(selected\)\)\{const path=await call\('rw_render_viewer_export_hdr_full'/.test(ui),'COMPARE_SAVE_IS_VISIBLE_PNG_ORIGINAL_EXR_UNMODIFIED');
 check(/canvas\.width\/4096/.test(ui)&&/canvas\.height\/4096/.test(ui)&&
   /Math\.sqrt\(canvas\.width\*canvas\.height\/8400000\)/.test(ui),'PNG_EXPORT_BOUNDED');
 check(/rw_render_viewer_export_hdr_full/.test(ui)&&/rw_render_viewer_inspect_hdr_full/.test(ui)&&
   /rw_render_viewer_delete_hdr_full/.test(ui)&&/rw_render_viewer_preview_hdr_full/.test(ui),'ORIGINAL_EXR_PATH_PRESERVED');
 check(/HDR_SELECTION_PRESERVES_AB/.test(s85)&&
   !/HDR_SELECTION_EXITS_SDR_COMPARE/.test(s85),'OBSOLETE_S85_GATE_MIGRATED');
 check(/SDR display previews with the same EV for HDR sources/.test(html)&&
   /not FP32 HDR difference/.test(html)&&/Matching dimensions do not guarantee camera\/time registration/.test(html),
   'NO_FAKE_FP32_OR_TEMPORAL_REGISTRATION');
 check(!/new GpuSession|new WebviewWindow|rw_gpu_managed_capture/.test(ui+canvas+codec),'NO_SECOND_GPU_SESSION');
 return faults;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const issues=verifyView0E();for(const v of issues)console.error('[FAIL]',v);
 console.log(`[${issues.length?'FAIL':'PASS'}] S20F87 HDR/SDR A-B: ${13-issues.length}/13`);
 if(issues.length)process.exitCode=1;
}

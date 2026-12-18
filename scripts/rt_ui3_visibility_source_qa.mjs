/** RT_UI_3 screenshot regression gate: CSS must respect hidden profile rows. */
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
export function rtUi3VisibilityQa(){
 const css=read('ui/styles/50-viewport-appearance.css'),bundle=read('ui/shell.css');
 const panel=read('ui/modules/rw-rt-quality/panel.js');
 const lighting=read('ui/lighting_panel.js');
 const hidden=/\.rw-rt-quality\s+\[hidden\]\s*\{\s*display:none\s*!important\s*\}/;
 const checks=[
  ['SOURCE_CSS_HIDDEN_OVERRIDE',hidden.test(css)],
  ['BUNDLED_RUNTIME_CSS_HIDDEN_OVERRIDE',hidden.test(bundle)],
  ['GRID_RULE_STILL_PRESENT',css.includes('.rw-rt-quality-options{display:grid')],
  ['PROFILE_SPECIFIC_VISIBLE_ROWS',panel.includes('row.hidden=interactive;interactiveRow.hidden=!interactive')],
  ['FOREIGN_ROWS_INERT',panel.includes('row.inert=interactive;interactiveRow.inert=!interactive')],
  ['PROGRESSIVE_CLICK_GUARDED',panel.includes("if(activeProfile!=='PROGRESSIVE_RT'||preset===name")],
  ['INTERACTIVE_CLICK_GUARDED',panel.includes("if(activeProfile!=='INTERACTIVE_RT'||interactivePreset===name")],
  ['CONTEXT_RECONSTRUCTION',panel.includes('interactiveReconstructionPane.hidden=!interactive;reconstruction.hidden=interactive')],
  ['CONTEXT_ADVANCED',panel.includes('advanced.hidden=interactive')],
  ['ONE_SHARED_LIGHTING',lighting.includes("group('LIGHTING · SHARED')")],
 ];
 const errors=checks.filter(([,ok])=>!ok).map(([name])=>name);
 return {contract:'RW_KERNEL_GPU_RT_UI3_PROFILE_VISIBILITY_SOURCE_0.1',status:errors.length?'FAIL':'PASS',sourceOnly:true,
  windowsRtxVerified:false,tests:checks.length,passed:checks.length-errors.length,errors,
  checks:checks.map(([name,ok])=>({name,status:ok?'PASS':'FAIL'}))};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const report=rtUi3VisibilityQa(),out=join(root,'build/rt_ui3_visibility_source_qa.json');
 mkdirSync(dirname(out),{recursive:true});writeFileSync(out,JSON.stringify(report,null,2)+'\n');
 console.log(`[${report.status}] RT_UI_3 CSS visibility gate ${report.passed}/${report.tests}`);
 for(const e of report.errors)console.error('[FAIL] '+e);
 if(report.status!=='PASS')process.exitCode=1;
}

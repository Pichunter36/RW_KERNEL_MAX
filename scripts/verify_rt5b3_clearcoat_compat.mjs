/** RT5-B3 source-level gate: transient Progressive base-PBR path, no authored mutation.
 * NOT an MSVC/DXR acceptance test.
 */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=path=>readFileSync(join(root,path),'utf8');
const rust=read('src-tauri/src/rw_gpu_scene_pod.rs');
const gpu=read('engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h');
const dcomp=read('engine/rw_kernel_gpu/runtime/dcomp/rw_gpu_dcomp_session.cpp');
const ui=read('ui/app.js');
const checks=[
 [rust,/if mode==11 \{2\}else\{0\}/,'explicit managed FINAL coat transport'],
 [dcomp,/rw_final_material::extract_coat\(m.clearcoat,rw_rt5::progressive\(d.mode\),hasFinalCoat,coat\)/,'mode-limited live isolation'],
 [rust,/clearcoat:picked\.clearcoat/,'transient Beauty POD emission'],
 [rust,/let picked=appearance\.assignments\.get\(&inst\.id\)/,'authored appearance read-only lookup'],
 [rust,/lighting_mode:match l\.mode\.as_str\(\)/,'RT6 Studio lighting preserves authored mode'],
 [gpu,/if\(!allowCoat&&beauty\.materials\[i\]\.clearcoat>0\.0f\)\s*throw std::runtime_error\("RC83_RT3C2_CLEARCOAT_DEMODULATION_PENDING"\)/,'fail closed if unhandled coated material reaches NRD'],
 [ui,/RT6 STUDIO AREA \(CAMERA FOLLOW\) · COAT: RELAX \/ REBLUR \/ RR \/ RW SPATIAL \/ RAW FP32 \/ FINAL · OTHER RT OFF/,'visible first-stage Studio and clearcoat limitation'],
 [ui,/RT5 WAITING FOR FIRST DXR PRESENT · COAT: RELAX \/ REBLUR \/ RR \/ RW SPATIAL \/ RAW FP32 \/ FINAL · OTHER RT OFF/,'visible limitation while RT pending'],
];
for(const [source,re,reason] of checks)if(!re.test(source))throw Error('RT5_B3_CLEARCOAT_GATE_FAILED: '+reason);
if(/picked\.clearcoat\s*=|appearance\.materials\[.*\]\.clearcoat\s*=/.test(rust))throw Error('RT5_B3_AUTHORED_MATERIAL_MUTATION');
console.log('[PASS] RT5-B3 transient clearcoat compatibility, Native NRD guard, UI warning');

/** VSM-01 source gate: prevent mode battery returning and check unique-owner binding. */
import {readFileSync} from 'node:fs';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(resolve(root,p),'utf8');
const app=read('ui/app.js'),html=read('ui/index.html'),sun=read('ui/renderer/viewport_sun_modes.js'),
 shortcut=read('ui/visual_settings_shortcut.js'),toolbar=read('ui/renderer/viewport_toolbar_ui.js'),
 state=read('ui/renderer/viewport_toolbar_state.js'),css=read('ui/styles/50-viewport-appearance.css');
const checks=[
 ['no toolbar mode battery',!html.includes('id="rw-native-modes"')],
 ['no legacy mode-button factory',!toolbar.includes('data-native-mode')],
 ['no legacy more/popover click path',!toolbar.includes('data-native-menu')&&!toolbar.includes('rw-toolbar-popover')],
 ['all other toolbar actions retained',toolbar.includes('data-native-grid')&&toolbar.includes('data-native-projection')&&toolbar.includes('data-construction-open')],
 ['sun helper imported',app.includes("from './renderer/viewport_sun_modes.js'")],
 ['single sun trigger reused',app.includes('trigger:visualSettingsShortcut.element')],
 ['one authoritative mode descriptor import',sun.includes("from './viewport_toolbar_state.js'")],
 ['mode selected via toolbar state',sun.includes('toolbar.setMode(choice.dataset.sunMode)')],
 ['no new native provider in chooser',!sun.includes('setNativeMode(')&&!sun.includes('gpu_session')],
 ['sun click retains original settings host',shortcut.includes('onToggle()')&&app.includes('viewportSettingsHost.open()')],
 ['hover opens labels',sun.includes("trigger.addEventListener('pointerenter',onEnter)")],
 ['text no cards',css.includes('.rw-sun-mode-option')&&css.includes('text-shadow:')&&css.includes('background:transparent!important')],
 ['left anchored sun',css.includes('.rw-sun-modes{position:absolute;left:12px;top:8px;')],
 ['sun strengthened shadow for light background',css.includes('drop-shadow(0 1px 1px rgba(0,0,0,.95))')],
 ['escape and keyboard menu',sun.includes("e.key==='Escape'")&&sun.includes("e.key==='ArrowDown'")],
 ['settings window state distinct from menu aria',shortcut.includes("trigger.setAttribute('aria-pressed'")&&sun.includes("trigger.setAttribute('aria-expanded'" )],
 ['provider capability enforced',sun.includes('sunModeProjection(snapshot)')&&sun.includes('disabled:!snapshot?.nativeReady')],
 ['responsive narrow viewport',sun.includes('sunModeLayout(space.width,space.height)')],
 ['hotkeys mode descriptors untouched',state.includes("key:'0',primary:false")],
 ['viewport native overlay intact',html.includes('id="viewport"')],
];
let failed=0;for(const [label,ok] of checks){if(!ok){failed++;console.error('[FAIL] '+label);}}
console.log(`[${failed?'FAIL':'PASS'}] VSM-01 source gate: ${checks.length-failed}/${checks.length}`);
if(failed)process.exitCode=1;

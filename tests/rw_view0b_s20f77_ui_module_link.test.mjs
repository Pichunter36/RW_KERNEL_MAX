import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join,dirname,resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {verifyViewerModuleLink} from '../scripts/view0b_ui_module_link_s77_qa.mjs';
import {viewerIcon} from '../ui/render_viewer/icons.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');

test('VIEW-0B1 toolbar ESM imports resolve against actual module exports',async()=>{
 assert.deepEqual(await verifyViewerModuleLink(),[]);
});
test('VIEW-0B1 rejects the S20F76 broken toolbarIcon import',async()=>{
 const broken=p=>p==='ui/render_viewer/main.js'
  ?read(p).replace("import {viewerIcon} from './icons.js';","import {toolbarIcon} from './icons.js';") :read(p);
 const issues=await verifyViewerModuleLink(broken);
 assert(issues.includes('VIEWER_UNRESOLVED_ESM_EXPORT:icons.js:toolbarIcon'));
 assert(issues.includes('VIEWER_ICON_PROVIDER_NOT_BOUND'));
});
test('VIEW-0B1 all toolbar and empty-state icons use isolated SVG factory',()=>{
 const html=read('ui/render-viewer.html');
 const ids=[...html.matchAll(/(?:data-icon|data-empty-icon)=["']([^"']+)["']/g)].map(x=>x[1]);
 assert(ids.length>=10);
 for(const id of ids){assert.match(viewerIcon(id),/^<svg[^>]*>/);}
 assert.throws(()=>viewerIcon('missing-icon'),/VIEWER_UNKNOWN_ICON/);
});
test('VIEW-0B1 detects missing SVG icon and broken UI entrypoint',async()=>{
 const badIcon=p=>p==='ui/render-viewer.html' ?read(p).replace('data-icon="rv-capture"','data-icon="missing-icon"'):read(p);
 assert((await verifyViewerModuleLink(badIcon)).includes('VIEWER_ICON_NOT_FOUND:missing-icon'));
 const badEntry=p=>p==='ui/render-viewer.html'?read(p).replace('src="render_viewer/main.js"','src="broken-viewer.js"'):read(p);
 assert((await verifyViewerModuleLink(badEntry)).includes('VIEWER_MODULE_ENTRY_MISSING'));
});

/** VIEW-0B1 S20F77: verify real ESM named imports and complete SVG toolbar wiring.
 * Prevents a valid-looking HTML skeleton with a failed module (S20F76 failure).
 */
import {readFileSync} from 'node:fs';
import {dirname,resolve,join} from 'node:path';
import {fileURLToPath,pathToFileURL} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');

export async function verifyViewerModuleLink(readSource=read,loadModule=async relativePath=>import(pathToFileURL(join(root,'ui/render_viewer',relativePath)).href)){
 const issues=[];
 const entry=readSource('ui/render_viewer/main.js');
 const html=readSource('ui/render-viewer.html');
 if(!/src=["']render_viewer\/main\.js["']/.test(html))issues.push('VIEWER_MODULE_ENTRY_MISSING');
 const imports=[...entry.matchAll(/^import\s*\{([^}]+)\}\s*from\s*['"]\.\/([^'"]+)['"]/gm)];
 if(imports.length<2)issues.push('VIEWER_ESM_IMPORT_GRAPH_MISSING');
 const byFile=new Map();
 for(const [,names,file] of imports){
  if(!/^[a-z0-9_./-]+\.js$/i.test(file)||file.includes('..')){issues.push('VIEWER_IMPORT_OUTSIDE_MODULE:'+file);continue;}
  let exports=byFile.get(file);
  if(!exports){
   try{exports=await loadModule(file);byFile.set(file,exports);}
   catch(e){issues.push('VIEWER_MODULE_LOAD_FAILED:'+file+':'+e.message);continue;}
  }
  for(const name of names.split(',').map(s=>s.trim()).filter(Boolean)){
   if(!/^[a-z_$][\w$]*$/i.test(name)||typeof exports[name]==='undefined')issues.push('VIEWER_UNRESOLVED_ESM_EXPORT:'+file+':'+name);
  }
 }
 const iconImport=imports.find(([,names,file])=>file==='icons.js'&&names.split(',').some(x=>x.trim()==='viewerIcon'));
 if(!iconImport)issues.push('VIEWER_ICON_PROVIDER_NOT_BOUND');
 const icons=byFile.get('icons.js');
 if(icons&&typeof icons.viewerIcon==='function'){
  const iconIds=[...html.matchAll(/(?:data-icon|data-empty-icon)=["']([^"']+)["']/g)].map(x=>x[1]);
  if(iconIds.length<10)issues.push('VIEWER_TOOLBAR_ICON_CENSUS_INCOMPLETE');
  for(const id of iconIds){
   try{if(!icons.viewerIcon(id).startsWith('<svg'))issues.push('VIEWER_ICON_NOT_SVG:'+id);}
   catch{issues.push('VIEWER_ICON_NOT_FOUND:'+id);}
  }
 }else issues.push('VIEWER_SVG_FACTORY_UNAVAILABLE');
 return issues;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const issues=await verifyViewerModuleLink();
 for(const issue of issues)console.error('[FAIL]',issue);
 console.log(`[${issues.length?'FAIL':'PASS'}] VIEW-0B1 ESM module link / SVG toolbar S20F77: ${issues.length?'FAIL':'PASS'}`);
 if(issues.length)process.exitCode=1;
}

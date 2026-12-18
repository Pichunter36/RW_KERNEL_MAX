/** Pre-DXC check for HLSL-only reserved interpolation / storage identifiers.
 * DXC treats `linear`/`point` as interpolation modifiers, not valid variable names.
 * Primitive topology keywords are likewise reserved as identifiers.
 * This intentionally complements (not replaces) real Windows DXC compilation.
 */
import {readFileSync,readdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const shaderDirs=Object.freeze([
 'engine/rw_kernel_gpu/backends/dxr',
 'engine/rw_kernel_gpu/backends/d3d12_raster',
 'engine/rw_kernel_gpu/backends/rt_beauty',
 'engine/rw_kernel_gpu/backends/shared',
]);
const reserved=Object.freeze(['point','linear','centroid','noperspective','nointerpolation','sample',
  'row_major','column_major','precise','groupshared','globallycoherent','triangle','line','triangleadj','lineadj']);

// Keep offset and newline positions stable while removing comments and strings.
export function stripCommentsAndStrings(source){
 return source.replace(/\/\/[^\r\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/g,
  match=>match.replace(/[^\r\n]/g,' '));
}
export function findReservedHlslIdentifiers(source,keywords=reserved){
 const cleaned=stripCommentsAndStrings(source);
 const issues=[];
 const tokens=keywords.join('|');
 // `float3 linear,` or `float3 linear)` is a parameter or variable named after
 // an HLSL interpolation/storage keyword. `linear float3` is not flagged.
 const declaration=new RegExp('\\b[A-Za-z_][A-Za-z0-9_<>]*\\s+('+tokens+')\\b(?=\\s*[,);=:\\[{])','g');
 // Also catch member access and comma-separated declarators. A legitimate
 // geometry shader modifier (e.g. triangle Vertex input[3]) is not flagged.
 const additional=new RegExp('(?:\\.\\s*('+tokens+')\\b|,\\s*('+tokens+')\\b(?=\\s*[,);=:\\[{]))','g');
 const offsets=new Set();
 for(const match of [...cleaned.matchAll(declaration),...cleaned.matchAll(additional)]){
  const keyword=match[1]??match[2];
  const offset=match.index+match[0].lastIndexOf(keyword);
  if(offsets.has(offset))continue;
  offsets.add(offset);
  const before=cleaned.slice(0,offset), line=before.split(/\r\n|\n|\r/).length;
  issues.push({keyword,line,column:offset-before.lastIndexOf('\n')});
 }
 issues.sort((a,b)=>a.line-b.line||a.column-b.column);
 return issues;
}

function shaderFiles(dir){
 return readdirSync(dir,{withFileTypes:true}).flatMap(entry=>{
  const path=join(dir,entry.name);
  return entry.isDirectory()?shaderFiles(path):/\.hlsli?$/.test(entry.name)?[path]:[];
 }).sort();
}
export function scanHlslIdentifiers(base=root){
 let files=0;const issues=[];
 for(const path of shaderDirs){
  const names=shaderFiles(join(base,path));
  if(!names.length)throw Error('RW_GPU_HLSL_FILES_MISSING: '+path);
  for(const name of names){
   files++;
   // Preserve the established raster sample-name exception. It also applies
   // to the shared includes and RT path consumed by that renderer.
   const identifiers=path.endsWith('/dxr')?reserved:reserved.filter(x=>x!=='sample');
   const source=readFileSync(name,'utf8'),lines=source.split(/\r\n|\n|\r/);
   for(const issue of findReservedHlslIdentifiers(source,identifiers)){
    // DEV_56's pinned DXC compiled this exact historical RT compose function.
    // Keep its source/bytecode pin; do not extend the exception to other sites.
    if(path.endsWith('/rt_beauty')&&name===join(base,path,'rt3c2b_native_compose.hlsl')&&issue.keyword==='linear'&&lines[issue.line-1]?.trim()==='float3 displayColor(float3 linear){')continue;
    issues.push({...issue,file:name});
   }
  }
 }
 return {files,issues};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const {files,issues}=scanHlslIdentifiers();
 for(const issue of issues)console.error(`[ERROR] RW_GPU_HLSL_RESERVED_IDENTIFIER: ${issue.file}:${issue.line} '${issue.keyword}'`);
 if(issues.length)process.exitCode=1;
 else console.log(`[PASS] GPU HLSL reserved-identifier preflight: ${files}/${files} shader sources/includes`);
}

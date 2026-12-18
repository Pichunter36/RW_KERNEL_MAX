/** Pre-Cargo lexical delimiter gate for project-owned Rust files.
 * Detects missing/extra/mismatched (), [] and {} across modules after source
 * extraction/refactoring. Ignores tokens in comments, strings and char literals.
 * This is NOT a substitute for rustc's parser/type checker on Windows.
 */
import {readFileSync} from 'node:fs';
import {resolve,dirname,relative} from 'node:path';
import {fileURLToPath} from 'node:url';
import {rustSourceFiles} from './verify_rust_numeric_literals.mjs';

const openers=new Set(['(', '[', '{']);
const closerToOpener={')':'(', ']':'[', '}':'{'};
function location(source,index){
 const left=source.slice(0,index),line=left.split('\n').length;
 return {line,column:index-left.lastIndexOf('\n')};
}
export function rustDelimiters(source){
 const stack=[],errors=[],len=source.length;
 let i=0;
 while(i<len){
  if(source.startsWith('//',i)){while(i<len&&source[i]!=='\n')i++;continue;}
  if(source.startsWith('/*',i)){
   const start=i;let depth=1;i+=2;
   while(i<len&&depth){
    if(source.startsWith('/*',i)){depth++;i+=2;}
    else if(source.startsWith('*/',i)){depth--;i+=2;}
    else i++;
   }
   if(depth)errors.push({...location(source,start),issue:'UNCLOSED_BLOCK_COMMENT'});
   continue;
  }
  // Embedded raw strings r"...", r#"..."#, br##"..."## etc.
  const raw=source.slice(i).match(/^(?:br|r)(#{0,16})"/);
  if(raw){
   const start=i,stop='"'+raw[1];i+=raw[0].length;
   const end=source.indexOf(stop,i);
   if(end<0){errors.push({...location(source,start),issue:'UNCLOSED_RAW_STRING'});i=len;}
   else i=end+stop.length;
   continue;
  }
  if(source[i]==='"'){
   const start=i++;let closed=false;
   while(i<len){
    if(source[i]==='\\'){i+=2;continue;}
    if(source[i++]==='"'){closed=true;break;}
   }
   if(!closed)errors.push({...location(source,start),issue:'UNCLOSED_STRING'});
   continue;
  }
  // Distinguish actual Rust char literals from lifetimes ('a, 'static, '_).
  if(source[i]==="'"){
   const ch=source.slice(i).match(/^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^'\\\n])'/);
   if(ch){i+=ch[0].length;continue;}
  }
  const c=source[i];
  if(openers.has(c))stack.push({symbol:c,index:i});
  else if(Object.hasOwn(closerToOpener,c)){
   if(!stack.length||stack.at(-1).symbol!==closerToOpener[c]){
    errors.push({...location(source,i),issue:`MISMATCHED_CLOSER ${c}`});
    // Recover gracefully to report the actual unmatched prefix too.
   }else stack.pop();
  }
  i++;
 }
 for(const item of stack)errors.push({...location(source,item.index),issue:`UNCLOSED_DELIMITER ${item.symbol}`});
 return errors.sort((a,b)=>a.line-b.line||a.column-b.column);
}
export function verifyRustDelimiters(root){
 const files=rustSourceFiles(root),errors=[];
 for(const name of files){
  for(const e of rustDelimiters(readFileSync(name,'utf8'))){
   errors.push(`${relative(root,name).replaceAll('\\','/')}:${e.line}:${e.column}: ${e.issue}`);
  }
 }
 return {files:files.length,errors};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
 const result=verifyRustDelimiters(root);
 if(result.errors.length){for(const e of result.errors)console.error('[ERROR] '+e);process.exitCode=1;}
 else console.log(`[PASS] Rust delimiter gate: ${result.files}/${result.files} source files`);
}

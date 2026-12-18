/** RC41/S20F65: lexical guard for JavaScript-style comma-chained Rust
 * `let` declarations, with or without a preceding `?` operator.
 * This specifically catches S20F64 `let cw=f(w),ch=f(h);`.
 * NOT a substitute for `cargo check` or a complete Rust parser.
 */
import {readdirSync,readFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';

export function findCommaChainedRustLets(source){
 const matches=[];
 const letPattern=/\blet\s+(?:mut\s+)?[A-Za-z_][A-Za-z_0-9]*\s*=/g;
 for(const binding of source.matchAll(letPattern)){
  let stack=[],inString=false,inChar=false;
  const start=binding.index, body=start+binding[0].length;
  for(let i=body;i<source.length;i++){
   const c=source[i];
   if(inString){if(c==='\\'){++i;continue;}if(c==='"')inString=false;continue;}
   if(inChar){if(c==='\\'){++i;continue;}if(c==="'")inChar=false;continue;}
   if(source.startsWith('//',i)){
    const at=source.indexOf('\n',i);if(at<0)break;i=at;continue;
   }
   if(source.startsWith('/*',i)){
    const at=source.indexOf('*/',i+2);if(at<0)break;i=at+1;continue;
   }
   if(c==='"'){inString=true;continue;}
   if(c==="'" && source[i+2]==="'"){inChar=true;continue;}
   if(c==='('||c==='['||c==='{'){stack.push(c);continue;}
   if(c===')'||c===']'||c==='}'){
    if(stack.length)stack.pop();else break;
    continue;
   }
   if(c===';'&&!stack.length)break;
   if(c===','&&!stack.length){
    const next=source.slice(i+1).match(/^\s*([A-Za-z_][A-Za-z_0-9]*)\s*=(?!=|>)/);
    if(next){
     const line=source.slice(0,start).split('\n').length;
     matches.push({line,text:source.slice(start,Math.min(i+1+next[0].length,source.length)).trim()});
     break;
    }
   }
  }
 }
 return matches;
}
export function findRustBindingErrors(root){
 const errors=[];
 function scan(dir){
  for(const entry of readdirSync(dir,{withFileTypes:true})){
   const name=join(dir,entry.name);
   if(entry.isDirectory())scan(name);
   else if(entry.isFile()&&entry.name.endsWith('.rs')){
    const source=readFileSync(name,'utf8');
    for(const item of findCommaChainedRustLets(source))
     errors.push(`${name}:${item.line}: ${item.text}`);
   }
  }
 }
 scan(join(root,'src-tauri','src'));
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
 const errors=findRustBindingErrors(root);
 if(errors.length){for(const error of errors)console.error('[ERROR] RUST_COMMA_CHAINED_LET '+error);
  process.exitCode=1;
 }else console.log('[PASS] Rust comma-chained let guard: no JavaScript-style declarations');
}

/** Pre-Cargo Rust numeric literal gate.
 * JS accepts `.5`; Rust requires a leading integer digit (`0.5`).
 * Rust also rejects `1.e-5` (use `1.0e-5`).
 * Scans app-owned engine, SDK crates, and Tauri host; avoids vendor tuple-field false positives.
 * Ignores Rust comments/string literals and valid tuple field access `x.0`.
 */
import {readFileSync,readdirSync} from 'node:fs';
import {join,resolve,dirname,relative} from 'node:path';
import {fileURLToPath} from 'node:url';

function maskedRustCode(source){
 const out=source.split(''),len=source.length;
 const blank=(a,b)=>{for(let k=a;k<b;k++)if(source[k]!=='\n')out[k]=' ';};
 let i=0;
 while(i<len){
  if(source.startsWith('//',i)){
   const start=i;while(i<len&&source[i]!=='\n')i++;blank(start,i);continue;
  }
  if(source.startsWith('/*',i)){
   const start=i;let depth=1;i+=2;
   while(i<len&&depth){if(source.startsWith('/*',i)){depth++;i+=2;}else if(source.startsWith('*/',i)){depth--;i+=2;}else i++;}
   blank(start,i);continue;
  }
  // Rust raw strings: r#"..."#, br##"..."##, r"...".
  const raw=source.slice(i).match(/^(?:br|r)(#{0,16})"/);
  if(raw){const start=i,terminator='"'+raw[1];i+=raw[0].length;
   const end=source.indexOf(terminator,i);i=end<0?len:end+terminator.length;blank(start,i);continue;
  }
  if(source[i]==='"'){
   const start=i++;while(i<len){if(source[i]==='\\'){i+=2;continue;}if(source[i++]==='"')break;}
   blank(start,Math.min(len,i));continue;
  }
  // A Rust character literal contains exactly one character or escape.
  // Do not treat lifetimes such as 'a, 'static as quoted text.
  if(source[i]==="'"){
   const character=source.slice(i).match(/^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^'\\\n])'/);
   if(character){blank(i,i+character[0].length);i+=character[0].length;continue;}
  }
  i++;
 }
 return out.join('');
}
export function invalidRustLeadingDotFloats(source){
 const code=maskedRustCode(source),issues=[];
 // The previous significant token must permit an expression to begin.
 // For example `x.0` and `tuple().0` are legal field accesses, not floats.
 const pattern=/(^|[=+\-*\/%!,:;(\[{|&<>?])\s*(\.\d[\d_]*(?:[eE][+\-]?\d+)?(?:f(?:32|64))?)/gm;
 for(const match of code.matchAll(pattern)){
  const index=match.index+match[1].length+match[0].slice(match[1].length).indexOf('.');
  issues.push({line:source.slice(0,index).split('\n').length,column:index-source.lastIndexOf('\n',index-1),literal:match[2]});
 }
 const keywords=/\b(?:return|break|yield)\s+(\.\d[\d_]*(?:[eE][+\-]?\d+)?(?:f(?:32|64))?)/g;
 for(const match of code.matchAll(keywords)){
  const index=match.index+match[0].lastIndexOf('.');
  if(!issues.some(item=>item.line===source.slice(0,index).split('\n').length&&item.column===index-source.lastIndexOf('\n',index-1)))
   issues.push({line:source.slice(0,index).split('\n').length,column:index-source.lastIndexOf('\n',index-1),literal:match[1]});
 }
 return issues.sort((a,b)=>a.line-b.line||a.column-b.column);
}
/** Rust `1.e-5` is parsed as integer field access and fails with E0610.
 * Require at least one fractional digit before scientific `e`/`E`.
 * Comment, string and character regions are masked by the same lexical gate.
 */
export function invalidRustExponentFloats(source){
 const code=maskedRustCode(source),issues=[];
 const pattern=/(?<![\w.])\d[\d_]*\.[eE][+\-]?\d[\d_]*(?:f(?:32|64))?(?![\w])/g;
 for(const match of code.matchAll(pattern)){
  const index=match.index;
  issues.push({line:source.slice(0,index).split('\n').length,
   column:index-source.lastIndexOf('\n',index-1),literal:match[0]});
 }
 return issues;
}
/** Narrow regression guard for direct numeric repeat arrays, not a Rust parser. */
export function invalidJsonMacroRepeatArrays(source){
 const code=maskedRustCode(source),issues=[];
 const pattern=/\bjson\s*!\s*[(\[{]\s*\[\s*[-+]?\s*\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d[\d_]*)?(?:f32|f64|[iu](?:8|16|32|64|128|size))?\s*;\s*\d[\d_]*\s*\]/g;
 for(const match of code.matchAll(pattern)){
  const index=match.index;
  issues.push({line:source.slice(0,index).split('\n').length,column:index-source.lastIndexOf('\n',index-1)});
 }
 return issues;
}
/** Rust reserves `<-`; a comparison against a negative operand needs separation.
 * This project has no `<-` macro DSL;
 * the guard rejects adjacent tokens only in unmasked app-owned source.
 */
export function invalidRustLeftArrow(source){
 const code=maskedRustCode(source);
 return [...code.matchAll(/<-/g)].map(({index})=>({line:source.slice(0,index).split('\n').length,column:index-source.lastIndexOf('\n',index-1)}));
}
export function rustSourceFiles(root){
 const files=[];
 function visit(dir){for(const item of readdirSync(dir,{withFileTypes:true})){
  const name=join(dir,item.name);
  if(item.isDirectory())visit(name);else if(item.isFile()&&item.name.endsWith('.rs'))files.push(name);
 }}
 for(const dir of ['engine','sdk','src-tauri'])visit(join(root,dir));
 return files.sort();
}
export function checkRustNumericLiterals(root){
 const files=rustSourceFiles(root),errors=[];
 for(const name of files){
  for(const issue of invalidRustLeftArrow(readFileSync(name,'utf8'))){
   errors.push(`${relative(root,name).replaceAll('\\','/')}:${issue.line}:${issue.column}: RUST_LEFT_ARROW_TOKEN separate < and -`);
  }
  for(const issue of invalidRustLeadingDotFloats(readFileSync(name,'utf8'))){
   errors.push(`${relative(root,name).replaceAll('\\','/')}:${issue.line}:${issue.column}: RUST_FLOAT_NEEDS_INTEGER_PART ${issue.literal} -> 0${issue.literal}`);
  }
  for(const issue of invalidJsonMacroRepeatArrays(readFileSync(name,'utf8'))){
   errors.push(`${relative(root,name).replaceAll('\\','/')}:${issue.line}:${issue.column}: RUST_JSON_MACRO_REPEAT_ARRAY use explicit JSON elements or a Rust array expression`);
  }
  for(const issue of invalidRustExponentFloats(readFileSync(name,'utf8'))){
   const fixed=issue.literal.replace(/\.([eE])/,'.0$1');
   errors.push(`${relative(root,name).replaceAll('\\','/')}:${issue.line}:${issue.column}: RUST_FLOAT_EXPONENT_NEEDS_FRACTION ${issue.literal} -> ${fixed}`);
  }
 }
 return {files:files.length,errors};
}
const self=fileURLToPath(import.meta.url);
if(process.argv[1]&&resolve(process.argv[1])===self){
 const root=resolve(dirname(self),'..'),result=checkRustNumericLiterals(root);
 if(result.errors.length){for(const item of result.errors)console.error('[ERROR] '+item);process.exitCode=1;}
 else console.log(`[PASS] Rust numeric literals: ${result.files}/${result.files} source files; numeric literals, left-arrow token and direct json! numeric repeat-array guard`);
}

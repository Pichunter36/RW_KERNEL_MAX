/**
 * Fast development guard for E0560 on native BodyRecord struct literals.
 * Checks that named fields in current Rust constructors exist in the native
 * BodyRecord declaration. This is a source-level guard, NOT Rust compilation.
 */
import {readFileSync, readdirSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';

const STRUCT_NAME='BodyRecord';
const START_LITERAL=/\bBodyRecord\s*\{/g;

function structFields(source) {
  const match=/\bpub\s+struct\s+BodyRecord\s*\{([\s\S]*?)\}/.exec(source);
  if (!match) throw new Error('BODY_RECORD_DECLARATION_MISSING');
  return new Set([...match[1].matchAll(/\bpub\s+([A-Za-z_][\w]*)\s*:/g)].map(m=>m[1]));
}

/** Return named top-level fields of each literal; braces in nested values are ignored. */
function literalFields(source, start) {
  let curly=1, square=0, paren=0, quote=false, escaped=false;
  let segmentStart=start;
  const segments=[];
  for(let i=start;i<source.length;i++){
    const ch=source[i];
    if(quote){if(escaped)escaped=false;else if(ch==='\\')escaped=true;else if(ch==='"')quote=false;continue;}
    if(ch==='"'){quote=true;continue;}
    if(ch==='{')curly++;
    else if(ch==='}'){
      curly--;
      if(curly===0){segments.push(source.slice(segmentStart,i));break;}
    }else if(ch==='[')square++;
    else if(ch===']')square--;
    else if(ch==='(')paren++;
    else if(ch===')')paren--;
    else if(ch===','&&curly===1&&square===0&&paren===0){
      segments.push(source.slice(segmentStart,i));segmentStart=i+1;
    }
  }
  if(curly!==0)throw new Error('BODY_RECORD_LITERAL_UNCLOSED');
  return segments.map(s=>s.trim()).filter(Boolean).map(s=>{
    const match=/^([A-Za-z_][\w]*)\s*(?::|$)/.exec(s);
    return match?.[1]??null;
  }).filter(Boolean);
}

export function checkBodyRecordFields(bodySetSource, rustSources) {
  const allowed=structFields(bodySetSource), problems=[];
  for(const {path,content} of rustSources){
    START_LITERAL.lastIndex=0;
    for(const match of content.matchAll(START_LITERAL)){
      // Definition: `pub struct BodyRecord {...}` is not an initializer.
      if(/\bstruct\s*$/.test(content.slice(Math.max(0,match.index-20),match.index)))continue;
      const line=content.slice(0,match.index).split('\n').length;
      for(const field of literalFields(content,match.index+match[0].length)){
        if(!allowed.has(field))problems.push(`${path}:${line} ${STRUCT_NAME} has no field '${field}'`);
      }
    }
  }
  return problems;
}

function rustFiles(dir,base){
  const result=[];
  for(const entry of readdirSync(dir,{withFileTypes:true})){
    const abs=join(dir,entry.name);
    if(entry.isDirectory())result.push(...rustFiles(abs,base));
    else if(entry.isFile()&&entry.name.endsWith('.rs'))result.push({path:abs.slice(base.length+1).replaceAll('\\','/'),content:readFileSync(abs,'utf8')});
  }
  return result;
}

export function verifyBodyRecordFields(root){
  const code=readFileSync(join(root,'engine/rw_kernel/src/body_set.rs'),'utf8');
  return checkBodyRecordFields(code,[...rustFiles(join(root,'engine/rw_kernel/src'),root),...rustFiles(join(root,'src-tauri/src'),root)]);
}

const self=fileURLToPath(import.meta.url);
if(process.argv[1]&&resolve(process.argv[1])===self){
  const errors=verifyBodyRecordFields(resolve(dirname(self),'..'));
  if(errors.length){for(const error of errors)console.error('[FAIL] Rust BodyRecord field coherence: '+error);process.exitCode=1;}
  else console.log('[PASS] Rust BodyRecord constructor fields match the native struct declaration');
}

/**
 * RC84-HF3: portable lexical gate for the Windows-only NRD vendor smoke source.
 * The actual MSVC build with pinned vendor headers remains the authority.
 * This prevents C2001 regression from accidentally materialized line breaks
 * inside C++ diagnostic string literals before shipping a release ZIP.
 */
import {readFileSync,existsSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const SOURCE='engine/rw_kernel_gpu/backends/rt_beauty/rt3c_vendor_smoke.cpp';
const POLICY='engine/rw_kernel_gpu/backends/rt_beauty/tests/rt3c_runtime_gate_portable.cpp';

/** Find raw physical line feeds inside ordinary C++ quoted literals. */
export function findBrokenQuotedLiterals(source){
  const errors=[];
  let mode='code',line=1,startLine=1;
  for(let i=0;i<source.length;i++){
    const c=source[i], next=source[i+1]??'';
    if(mode==='code'){
      if(c==='/' && next==='/'){mode='line-comment';i++;}
      else if(c==='/' && next==='*'){mode='block-comment';i++;}
      else if(c==='"'){mode='string';startLine=line;}
      else if(c==="'"){mode='char';startLine=line;}
    }else if(mode==='line-comment'){
      if(c==='\n')mode='code';
    }else if(mode==='block-comment'){
      if(c==='*'&&next==='/'){mode='code';i++;}
    }else if(mode==='string'||mode==='char'){
      if(c==='\\'&&next!=='\n'&&next!=='\r')i++;
      else if(c==='\n'||c==='\r'){
        errors.push(`CXX_QUOTED_LITERAL_NEWLINE: starts at line ${startLine}`);
        mode='code';
      }else if(c===(mode==='string'?'"':"'"))mode='code';
    }
    if(c==='\n')line++;
  }
  if(mode==='string'||mode==='char')errors.push(`CXX_UNTERMINATED_LITERAL: line ${startLine}`);
  return errors;
}

export function validateVendorSmoke(base=root){
  const errors=[];
  for(const name of [SOURCE,POLICY])if(!existsSync(join(base,name)))errors.push('RT3C_CPP_SOURCE_MISSING: '+name);
  if(errors.length)return errors;
  const cpp=readFileSync(join(base,SOURCE),'utf8');
  errors.push(...findBrokenQuotedLiterals(cpp));
  if((cpp.match(/std::fputs\(\s*"\[FAIL\]/g)||[]).length!==6)
    errors.push('RT3C_VENDOR_DIAGNOSTIC_COUNT_UNEXPECTED');
  if((cpp.match(/\\n"\s*,\s*stderr\s*\)/g)||[]).length!==6)
    errors.push('RT3C_VENDOR_DIAGNOSTIC_NEWLINE_INVALID');
  if(!cpp.includes('nrd::CreateInstance(')||!cpp.includes('nrd::DestroyInstance('))
    errors.push('RT3C_VENDOR_SMOKE_API_PROOF_MISSING');
  return errors;
}

if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  const errors=validateVendorSmoke();
  for(const e of errors)console.error('[ERROR] '+e);
  if(errors.length)process.exitCode=1;
  else console.log('[PASS] RT3C vendor smoke: source complete / C++ diagnostics lexically intact');
}

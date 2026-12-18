/** S20F91: source-extracted native compositor expression; catches C2187/C2059 before Windows build. */
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {runPortableCppQa} from '../scripts/portable_cpp_qa.mjs';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const header='engine/rw_kernel_gpu/backends/rt_beauty/rt1b_shared_device.h';
const source=readFileSync(resolve(root,header),'utf8');

function readCompose(src){
 const anchor='const uint32_t composeDebug=';
 const start=src.indexOf(anchor);
 assert(start>=0,'composeDebug expression missing');
 assert.equal(src.indexOf(anchor,start+anchor.length),-1,'ambiguous composeDebug declaration');
 const end=src.indexOf(';',start);
 assert(end>start,'composeDebug declaration not terminated');
 return src.slice(start,end+1);
}
function assertBalanced(expr){
 let nesting=0;
 for(const character of expr){
  if(character==='(')nesting++;
  if(character===')'){
   nesting--;
   assert(nesting>=0,'MSVC_C2187_COMPOSE_EXTRA_CLOSE_PAREN');
  }
 }
 assert.equal(nesting,0,'MSVC_COMPOSE_UNCLOSED_PAREN');
}
const expression=readCompose(source);

// Compile the exact expression extracted from the header, not a hand-copied rewrite.
function cppProbe(){
 return `#include <cstdint>\nnamespace rw_rt6_scale_sample {bool valid(uint32_t q){return q==84u;}}\nnamespace rw_rt_int2 {bool candidate(uint32_t q){return q==164u||q==168u||q==173u||q==174u;}}\nnamespace rw_rt_modes {constexpr uint32_t kRelaxDlaa=169u,kRelaxDlaaTest=171u;bool reblur(uint32_t q){return q==168u||q==174u;}}\nuint32_t compose(bool interactive_active_,uint32_t diagnosticView){\n${expression}\nreturn composeDebug;}\nint main(){\nreturn (compose(true,153u)==0u && compose(true,156u)==0u &&\n        compose(true,164u)==0u && compose(true,173u)==0u && compose(true,174u)==174u && compose(true,165u)==165u &&\n        compose(true,168u)==168u && compose(true,169u)==0u &&\n        compose(true,170u)==170u && compose(true,171u)==0u && compose(true,172u)==172u && compose(false,164u)==164u &&\n        compose(false,84u)==0u)?0:1;}\n`;
}
test('actual HDR compositor composeDebug has valid balanced C++ parentheses',()=>{
 assertBalanced(expression);
 assert.match(expression,/rw_rt_int2::candidate\(diagnosticView\) &&/);
 assert.match(expression,/!rw_rt_modes::reblur\(diagnosticView\)/);
 assert.match(expression,/diagnosticView>=10u\?diagnosticView/);
});
test('mutation: S20F90 extra closing parenthesis is rejected',()=>{
 const broken=expression.replace('!rw_rt_modes::reblur(diagnosticView)))))?0u:', '!rw_rt_modes::reblur(diagnosticView))))))?0u:');
 assert.notEqual(broken,expression);
 assert.throws(()=>assertBalanced(broken),/MSVC_C2187_COMPOSE_EXTRA_CLOSE_PAREN/);
});
test('native C++ expression probe compiles and preserves QA selection where portable compiler exists',t=>{
 const dir=mkdtempSync(join(tmpdir(),'rw-s20f91-compose-'));
 try{
  const file=join(dir,'compose-probe.cpp');writeFileSync(file,cppProbe());
  const result=runPortableCppQa({root,source:file,label:'S20F91 exact compositor expression'});
  if(result==='UNVERIFIED')t.diagnostic('No portable C++ compiler; actual MSVC is still required');
 }finally{rmSync(dir,{recursive:true,force:true});}
});

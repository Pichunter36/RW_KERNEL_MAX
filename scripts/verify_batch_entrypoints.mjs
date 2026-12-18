/** Source-level Windows BAT gate. Detects LF-only batch scripts and broken
 * GOTO references before expensive MSVC/DXC and Cargo steps.
 * Windows cmd.exe execution remains the authoritative runtime check.
 */
import {readFileSync,readdirSync} from 'node:fs';
import {join,resolve,relative,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
// Two production routes and one developer qualification route. Keep the
// exact root inventory strict; QA is not a second application launcher.
export const ROOT_BATCH_ROLES=Object.freeze({
 'PREPARE_FOR_RW_PILOT.bat':'prepare',
 'RUN_CHECKPOINT_QA.bat':'qualification',
 'STANDALONE_RUN.BAT':'launch',
});
export function rootBatchIssues(names){
 const actual=names.filter(n=>/\.(?:bat|cmd)$/i.test(n)).sort();
 const expected=Object.keys(ROOT_BATCH_ROLES).sort();
 return JSON.stringify(actual)===JSON.stringify(expected)?[]:[`ROOT_BATCH_INVENTORY: ${actual.join(', ')} != ${expected.join(', ')}`];
}
export function batchFiles(root){
 const result=[];
 function walk(dir){
  for(const item of readdirSync(dir,{withFileTypes:true})){
   if(['.git','target','node_modules','bin','logs','third_party'].includes(item.name))continue;
   const path=join(dir,item.name);
   if(item.isDirectory())walk(path);
   else if(item.isFile()&&/\.(?:bat|cmd)$/i.test(item.name))result.push(path);
  }
 }
 walk(root);return result.sort();
}
export function batchIssues(data){
 const errors=[],buffer=Buffer.isBuffer(data)?data:Buffer.from(data);
 const source=buffer.toString('utf8');
 const crlf=(source.match(/\r\n/g)||[]).length;
 const bareLf=(source.match(/(?<!\r)\n/g)||[]).length;
 if(bareLf||!crlf)errors.push(`INVALID_LINE_ENDINGS: CRLF=${crlf}; LF_ONLY=${bareLf}`);
 const labels=new Set();
 for(const line of source.split(/\r?\n/)){
  const label=line.match(/^:([\w.-]+)(?:\s|$)/);
  if(label)labels.add(label[1].toLowerCase());
 }
 const references=[...source.matchAll(/\bgoto\s+:?([\w.-]+)/gi)];
 for(const ref of references){
  const target=ref[1].toLowerCase();
  if(target==='eof')continue;
  if(!labels.has(target))errors.push(`MISSING_GOTO_LABEL: ${ref[1]}`);
 }
 return errors;
}
export function verifyBatchEntrypoints(root){
 const files=batchFiles(root),errors=rootBatchIssues(readdirSync(root));
 for(const file of files){
  for(const issue of batchIssues(readFileSync(file))){
   errors.push(`${relative(root,file).replaceAll('\\','/')}: ${issue}`);
  }
 }
 return {files:files.length,errors};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
 const result=verifyBatchEntrypoints(root);
 if(result.errors.length){for(const e of result.errors)console.error('[ERROR] '+e);process.exitCode=1;}
 else console.log(`[PASS] Windows batch entrypoints: ${result.files}/${result.files}; CRLF, labels consistent`);
}

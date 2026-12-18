/** Local derived artifact store. A receipt is not a release or publisher proof.
 * Validate bytes before copying; publish receipt last. Concurrent writers can
 * cause a miss, never an accepted partial artifact. No implicit cache eviction.
 */
import {createHash,randomBytes} from 'node:crypto';
import {existsSync,readFileSync,writeFileSync,mkdirSync,renameSync,rmSync,lstatSync} from 'node:fs';
import {join,dirname} from 'node:path';
export const artifactSha=bytes=>createHash('sha256').update(bytes).digest('hex');
const KEY=/^[a-f0-9]{64}$/;
const CONTRACT='rw.build.derivedArtifact/1';
function paths(root,key,ext){
 if(!root||!KEY.test(key)||!/^[a-z0-9]+$/.test(ext))throw Error('BD_ARTIFACT_ID_INVALID');
 const blob=join(root,`${key}.${ext}`);return {blob,receipt:blob+'.json'};
}
function readBounded(path,max){const st=lstatSync(path);if(!st.isFile()||st.isSymbolicLink()||st.size<=0||st.size>max)throw Error('BD_ARTIFACT_FILE_INVALID');const bytes=readFileSync(path);if(bytes.length!==st.size)throw Error('BD_ARTIFACT_SIZE_CHANGED');return bytes;}
export function atomicBytes(path,bytes){
 const tmp=join(dirname(path),`.bd-${process.pid}-${randomBytes(8).toString('hex')}.tmp`);
 try{writeFileSync(tmp,bytes,{flag:'wx'});renameSync(tmp,path);}finally{rmSync(tmp,{force:true});}
}
export function restoreArtifact({root,key,ext,dest,maxBytes,valid}){
 const {blob,receipt}=paths(root,key,ext);
 if(!existsSync(blob)||!existsSync(receipt))return {hit:false,reason:'NOT_FOUND'};
 try{
  const r=JSON.parse(readBounded(receipt,4096).toString('utf8'));
  if(r.contract!==CONTRACT||r.key!==key||r.ext!==ext||!KEY.test(r.sha256)||!Number.isSafeInteger(r.bytes)||r.bytes<=0||r.bytes>maxBytes)throw Error('RECEIPT_INVALID');
  const bytes=readBounded(blob,maxBytes);
  if(bytes.length!==r.bytes||artifactSha(bytes)!==r.sha256||!valid(bytes))throw Error('CONTENT_INVALID');
  atomicBytes(dest,bytes);
  if(artifactSha(readBounded(dest,maxBytes))!==r.sha256)throw Error('RESTORE_INVALID');
  return {hit:true,bytes:r.bytes};
 }catch(e){return {hit:false,reason:e.code||e.message};}
}
export function publishArtifact({root,key,ext,source,maxBytes,valid}){
 const {blob,receipt}=paths(root,key,ext);
 try{
  const bytes=readBounded(source,maxBytes);if(!valid(bytes))throw Error('CONTENT_INVALID');
  mkdirSync(root,{recursive:true});
  const r={contract:CONTRACT,key,ext,bytes:bytes.length,sha256:artifactSha(bytes)};
  atomicBytes(blob,bytes);atomicBytes(receipt,Buffer.from(JSON.stringify(r)+'\n'));
  return {stored:true,bytes:r.bytes};
 }catch(e){return {stored:false,reason:e.code||e.message};}
}

/** UI asset mirror is generated from independent RW_RENDER_CONTRACTS SDK. */
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const source='sdk/rw_render_contracts_0_8/protocol.mjs';
const output='ui/renderer/render_contracts.generated.js';
export function desiredRendererContractAsset(read){
 const raw=read(source);const digest=createHash('sha256').update(raw).digest('hex');
 return `/* GENERATED from ${source}; SHA256: ${digest}. DO NOT EDIT. */\n`+raw;
}
export function isRendererContractAssetCurrent(read){return read(output)===desiredRendererContractAsset(read);}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const read=p=>readFileSync(join(root,p),'utf8');
 if(process.argv.includes('--write')){writeFileSync(join(root,output),desiredRendererContractAsset(read));console.log('[WRITE] Renderer SDK -> UI copy');}
 else if(process.argv.includes('--check')){
  if(!isRendererContractAssetCurrent(read))throw Error('RW_RENDER_CONTRACTS_08_UI_COPY_STALE');
  console.log('[PASS] RW_RENDER_CONTRACTS_08 SDK/UI parity');
 }else throw Error('Use --write or --check');
}

/**
 * RW_KERNEL_MAX 0.8 consolidated source identity.
 * The 0.1 wire contract is preserved for existing build and provenance consumers.
 * Every shipped file is inventoried; old static RC-specific whitelists are retired.
 * This is a source integrity guard, not a Rust/Cargo or GPU runtime acceptance test.
 */
import {createHash} from 'node:crypto';
import {readdirSync,readFileSync,writeFileSync} from 'node:fs';
import {join,relative,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';

const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const SKIP_DIRS=new Set(['.git','target','node_modules','dist','build','logs','__pycache__','third_party','.idea','.vscode']);
const SKIP_FILES=new Set(['SOURCE_IDENTITY.json','.DS_Store','Thumbs.db']);
// Transient MSVC products may be left in the checkout by older build scripts.
// Do not treat them as source inputs. Never exclude real .cpp/.h/.rs/.js files.
const GENERATED_NATIVE_INTERMEDIATE=/\.(?:obj|pdb|idb|ilk|exp|pch|tlog|lastbuildstate)$/i;
// Tauri 2 build.rs rewrites `src-tauri/gen/schemas/*` during Cargo builds.
// These are generated *tooling schemas*, NOT the authoring capability policies.
// Protect src-tauri/capabilities/*.json and src-tauri/tauri.conf.json as sources.
export const isGeneratedTauriSchemaPath=path=>{
 const normalized=norm(path);
 return normalized==='src-tauri/gen/schemas'||normalized.startsWith('src-tauri/gen/schemas/');
};
export const isIgnoredSourceDirectory=name=>SKIP_DIRS.has(name);
export const isIgnoredSourceFile=name=>SKIP_FILES.has(name)||name.endsWith('.tmp')||name.endsWith('.pyc')||GENERATED_NATIVE_INTERMEDIATE.test(name);
const norm=p=>p.replaceAll('\\','/');
const hash=data=>createHash('sha256').update(data).digest('hex');

export function inventorySourceFiles(base=root){
 const result=[];
 function walk(folder){
  for(const item of readdirSync(folder,{withFileTypes:true})){
   const file=join(folder,item.name);
   if(item.isDirectory()){
    if(!isIgnoredSourceDirectory(item.name) && !(item.name==='bin' && folder===base) && !isGeneratedTauriSchemaPath(norm(relative(base,file))))walk(file);
   }else if(item.isFile() && !isIgnoredSourceFile(item.name)){
    result.push(norm(relative(base,file)));
   }
  }
 }
 walk(base);
 return result.sort();
}
export const IDENTITY_FILES=Object.freeze(inventorySourceFiles());
export function createSourceIdentity(base,build=JSON.parse(readFileSync(join(base,'SOURCE_IDENTITY.json'),'utf8')).build){
 if(!build||typeof build!=='string')throw Error('SOURCE_BUILD_ID_INVALID');
 return {contract:'RW_KERNEL_MAX_SOURCE_IDENTITY_0.1',build,
  files:Object.fromEntries(inventorySourceFiles(base).map(p=>[p,hash(readFileSync(join(base,p)))]))};
}
// Source integrity alone cannot detect an internally consistent but stale frame policy.
// This no-write check is shared by the earliest CLI gate and the linked GPU runner.
export function readCurrentFramePolicy(base,expectedBuild){
 const policy=JSON.parse(readFileSync(join(base,'doc/references/CURRENT_FRAME_POLICY.json'),'utf8'));
 if(policy.schema!=='rw.currentGatePolicy/1'||policy.sourceBuild!==expectedBuild||typeof policy.frameReference!=='string'||!/^[-A-Za-z0-9_]+\.json$/.test(policy.frameReference)||!['EXACT_UNCHANGED','SOURCE_MATCHED_CHANGED_RAY_EXACT_IMAGES'].includes(policy.frameExpectation))throw Error('CURRENT_FRAME_POLICY_MISMATCH');
 const referenceBytes=readFileSync(join(base,'doc/references',policy.frameReference));
 if(policy.referenceSHA256!==hash(referenceBytes))throw Error('CURRENT_FRAME_REFERENCE_MISMATCH');
 return {...JSON.parse(referenceBytes),frameExpectation:policy.frameExpectation};
}
export function checkSourceIdentity(base,identity){
 const errors=[];
 const host=readFileSync(join(base,'src-tauri/Cargo.toml'),'utf8');
 const version=host.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
 if(identity?.contract!=='RW_KERNEL_MAX_SOURCE_IDENTITY_0.1'||!version||
    !identity.build?.startsWith(version+'/')||!/^[^\s]+\/R\d+-(?:RC\d+(?:-(?:HF|P|S)\d+[A-Z]?(?:_\d+)?)?|FINAL)$/.test(identity.build))
  errors.push('INVALID_SOURCE_IDENTITY_HEADER');
 const actual=inventorySourceFiles(base),provided=identity?.files??{};
 for(const path of actual){
  if(!Object.hasOwn(provided,path))errors.push('UNTRACKED_SOURCE_FILE: '+path);
  else if(hash(readFileSync(join(base,path)))!==provided[path])errors.push('SOURCE_IDENTITY_MISMATCH: '+path);
 }
 const actualSet=new Set(actual);
 for(const path of Object.keys(provided))if(!actualSet.has(path))errors.push('SOURCE_FILE_MISSING: '+path);
 const provider=readFileSync(join(base,'engine/rw_kernel/src/provider_registry.rs'),'utf8');
 if(/assert_eq!\s*\(\s*snapshot\.types\.len\(\)\s*,\s*expected\.len\(\)/.test(provider))
  errors.push('R2_RC1_STALE_PROVIDER_TEST: hardcoded provider count');
 return errors;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 const output=join(root,'SOURCE_IDENTITY.json');
 if(process.argv.includes('--write')){
  const requested=process.argv.find(arg=>arg.startsWith('--build='))?.slice('--build='.length);
  writeFileSync(output,JSON.stringify(createSourceIdentity(root,requested),null,2)+'\n');
  console.log('[WRITE] Source inventory: '+IDENTITY_FILES.length+' files');
 }else{
  let id;
  try{id=JSON.parse(readFileSync(output,'utf8'));}catch{console.error('[ERROR] SOURCE_IDENTITY.json missing');process.exit(1);}
  const errors=checkSourceIdentity(root,id);
  try{readCurrentFramePolicy(root,id.build);}catch(e){errors.push(e.message);}
  for(const e of errors)console.error('[ERROR] '+e);
  if(errors.length){console.error('[HINT] Extract into an EMPTY folder; do not overlay different RCs.');process.exitCode=1;}
  else console.log('[PASS] SOURCE_IDENTITY '+id.build+' / '+IDENTITY_FILES.length+' complete source files');
 }
}

/** Validate the Windows Cargo-generated root lockfile against workspace manifests.
 * No dependency resolution or network access; --locked Cargo remains the native gate.
 */
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
export function lockWorkspacePackages(text){
 const packages=new Map();
 for(const section of text.split(/^\[\[package\]\]\s*$/m).slice(1)){
  const name=section.match(/^name\s*=\s*"([^"]+)"/m)?.[1];
  const version=section.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  if(!name||!version)throw Error('WORKSPACE_LOCK_PACKAGE_MALFORMED');
  const key=name+'@'+version;
  if(packages.has(key))throw Error('WORKSPACE_LOCK_DUPLICATE_PACKAGE: '+key);
  packages.set(key,{name,version,section});
 }
 return packages;
}
export function verifyWorkspaceLock(read=(name)=>readFileSync(join(root,name),'utf8')){
 const workspace=read('Cargo.toml');
 // I5-HF1: Cargo automatically enrolls in-tree path dependencies. Explicitly
 // declare the SDK as a member and prohibit a second nested [workspace] root.
 // The detached SDK remains a regular independent Rust package when shipped
 // outside this source tree; it does not import MAX, RW_KERNEL, or GPU.
 const memberList=workspace.match(/^members\s*=\s*\[([^\]]+)\]/m)?.[1];
 const actualMembers=memberList ? [...memberList.matchAll(/"([^"]+)"/g)].map(m=>m[1]) : [];
 const expectedMembers=['engine/rw_kernel','engine/rw_kernel_gpu',
     'sdk/rw_render_contracts_0_8/rust','sdk/rw-pilot-client','src-tauri','sdk/rw_material_contracts_1_0','engine/rw_material_system','engine/rw_texture_engine','engine/rw_texture_compiler','engine/rw_expression_core'];
 if(actualMembers.length!==expectedMembers.length ||
    expectedMembers.some((name,i)=>name!==actualMembers[i]))throw Error('WORKSPACE_MEMBERS_MISMATCH');
 const pilotSdk=read('sdk/rw-pilot-client/Cargo.toml');
 if(!/^name\s*=\s*"rw-pilot-client"\s*$/m.test(pilotSdk))throw Error('PILOT_SDK_MANIFEST_MISSING');
 const sdkManifest=read('sdk/rw_render_contracts_0_8/rust/Cargo.toml');
 if(/^\[workspace\]\s*$/m.test(sdkManifest)||
    /^\s*workspace\s*=\s*\{/m.test(sdkManifest))throw Error('NESTED_WORKSPACE_ROOT_FORBIDDEN');
 if(!/^name\s*=\s*"rw_render_contracts"\s*$/m.test(sdkManifest))throw Error('RENDER_CONTRACTS_PACKAGE_MISSING');
 const raw=read('Cargo.lock');
 if(!/^version\s*=\s*4\s*$/m.test(raw)||!raw.includes('[[package]]'))throw Error('WORKSPACE_LOCK_INVALID_FORMAT');
 const pkgs=lockWorkspacePackages(raw);
 for(const [manifestPath,name] of [['engine/rw_kernel/Cargo.toml','rw_kernel'],['engine/rw_kernel_gpu/Cargo.toml','rw_kernel_gpu'],['src-tauri/Cargo.toml','rw_kernel_max']]){
  const manifest=read(manifestPath);
  const match=manifest.match(/^version\s*=\s*"([^"]+)"/m);
  if(!match)throw Error('WORKSPACE_MANIFEST_VERSION_MISSING: '+name);
  if(!pkgs.has(name+'@'+match[1]))throw Error('WORKSPACE_LOCK_VERSION_MISMATCH: '+name);
 }
 const hostPkg=pkgs.get('rw_kernel_max@'+read('src-tauri/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)[1]);
 const gpuPkg=pkgs.get('rw_kernel_gpu@'+read('engine/rw_kernel_gpu/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)[1]);
 if(!hostPkg?.section.includes('"rw_kernel"')||!hostPkg.section.includes('"rw_kernel_gpu"')
     ||!hostPkg.section.includes('"rw_render_contracts"')
     ||!gpuPkg?.section.includes('"rw_render_contracts"')
     ||gpuPkg.section.includes('"rw_kernel"'))throw Error('WORKSPACE_LOCK_LOCAL_DEPENDENCY_MISSING');
 const pilotPkg=pkgs.get('rw-pilot-client@0.2.2');
 if(!pilotPkg?.section.includes('\"sha2\"')||!pilotPkg.section.includes('\"base64 0.23.1\"')||!hostPkg.section.includes('\"rw-pilot-client\"'))
  throw Error('PILOT_SDK_LOCK_MISSING');
 const sdkPkg=pkgs.get('rw_render_contracts@0.8.0-alpha.1');
 if(!sdkPkg?.section.includes('\"serde\"')||!sdkPkg.section.includes('\"serde_json\"'))throw Error('RW_RENDER_CONTRACTS_LOCK_MISSING');
 if(!hostPkg.section.includes('"rw_material_system"')||!pkgs.get('rw_material_system@1.0.0-alpha.1')?.section.includes('"rw_material_contracts"') || !pkgs.has('rw_material_contracts@1.0.0-alpha.1')) throw Error('MATERIAL_MODULE_LOCK_MISSING');
 const textureManifest=read('engine/rw_texture_engine/Cargo.toml');
 const textureVersion=textureManifest.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
 const texturePkg=pkgs.get('rw_texture_engine@'+textureVersion);
 if(!hostPkg.section.includes('"rw_texture_engine"')||!texturePkg||!['serde','serde_json','sha2','png'].every(name=>texturePkg.section.includes('"'+name+'"')))throw Error('TEXTURE_ENGINE_LOCK_MISSING');
 const compilerManifest=read('engine/rw_texture_compiler/Cargo.toml');
 const compilerVersion=compilerManifest.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
 const compilerPkg=pkgs.get('rw_texture_compiler@'+compilerVersion);
 if(!compilerPkg||!['rw_kernel_gpu','rw_material_system','serde','serde_json','png'].every(name=>compilerPkg.section.includes('"'+name+'"')))throw Error('TEXTURE_COMPILER_LOCK_MISSING');
 const expressionPkg=pkgs.get('rw_expression_core@0.1.0');
 if(!expressionPkg?.section.includes('"serde_json"')||!pkgs.get('rw_kernel@'+read('engine/rw_kernel/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)[1])?.section.includes('"rw_expression_core"')||!texturePkg.section.includes('"rw_expression_core"'))throw Error('PCS_EXPRESSION_CORE_LOCK_MISSING');
 if(pkgs.size<20)throw Error('WORKSPACE_LOCK_INCOMPLETE');
 return {packageCount:pkgs.size,kernel:read('engine/rw_kernel/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)[1],host:read('src-tauri/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)[1],gpu:read('engine/rw_kernel_gpu/Cargo.toml').match(/^version\s*=\s*"([^"]+)"/m)[1]};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try {const value=verifyWorkspaceLock();console.log(`[PASS] Workspace lockfile: ${value.packageCount} packages, kernel=${value.kernel}, gpu=${value.gpu}, host=${value.host}`)}
 catch(error){console.error('[ERROR] '+error.message);process.exitCode=1;}
}

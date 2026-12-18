import {readFileSync} from 'node:fs';
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const gen=spawnSync(process.execPath,[resolve(root,'scripts/generate_typed_texture_formats.mjs'),'--check'],{cwd:root,stdio:'inherit'});
if(gen.error||gen.status!==0)throw Error('TX1_GENERATED_REGISTRY_MISMATCH');
runPortableCppQa({root,source:resolve(root,'tests/native/rw_typed_texture_carrier_portable.cpp'),label:'TX.1A candidate typed texture layout'});
runPortableCppQa({root,source:resolve(root,'tests/native/rw_typed_texture_upload_portable.cpp'),label:'TX.1B portable upload layout and row copy'});
runPortableCppQa({root,source:resolve(root,'tests/native/rw_bc45_probe_tolerance_portable.cpp'),label:'TX.3A BC45 hardware probe tolerance'});
runPortableCppQa({root,source:resolve(root,'tests/native/rw_bc7_probe_fixture_portable.cpp'),label:'TX.3B.1 BC7 fixed wire fixtures'});
runPortableCppQa({root,source:resolve(root,'tests/native/rw_bc7_external_contract_portable.cpp'),label:'TX.3B.2a external BC7 ABI admission'});
runPortableCppQa({root,source:resolve(root,'tests/native/rw_bc7_corpus_fixture_portable.cpp'),label:'TX.3B.2b corpus fixture wire admission'});
const registry=JSON.parse(readFileSync(resolve(root,'engine/rw_kernel_gpu/contracts/texture/typed_formats_v1.json'),'utf8'));
const native=readFileSync(resolve(root,'engine/rw_kernel_gpu/backends/d3d12_raster/typed_texture/rw_d3d12_typed_texture.h'),'utf8');
const pairs=[...native.matchAll(/case TextureFormat::(\w+): return DXGI_FORMAT_(\w+);/g)].map(m=>[m[1],m[2]]);
if(JSON.stringify(pairs)!==JSON.stringify(registry.formats.map(f=>[f.name,f.dxgi])))throw Error('TX1B_DXGI_MAPPING_MISMATCH');
console.log('[PASS] TX.1B DXGI mapping matches all registry entries (source check only)');

// The native probe is not compiled on non-Windows preflight. Guard the
// ComPtr-to-raw boundary in its entrypoint (RC235-HF1 regression).
const probe=readFileSync(resolve(root,'engine/rw_kernel_gpu/backends/d3d12_raster/typed_texture/typed_texture_probe.cpp'),'utf8');
const entry=probe.slice(probe.indexOf('int wmain('));
const calls=[...entry.matchAll(/\brun_(?:uploaded|case)\s*\(([^;]+)\);/g)];
if(!entry.startsWith('int wmain(')||calls.length!==8||calls.some(m=>!/^dev\.Get\(\)\s*,\s*queue\.Get\(\)\s*,\s*root\.Get\(\)\s*,\s*pso\.Get\(\)\s*,/.test(m[1])))throw Error('TX_PROBE_COM_PTR_RAW_BOUNDARY');
console.log('[PASS] TX probe entrypoint explicit COM raw pointers (8 calls; source guard only)');

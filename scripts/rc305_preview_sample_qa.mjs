import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {runPortableCppQa} from './portable_cpp_qa.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
runPortableCppQa({root,source:resolve(root,'engine/rw_kernel_gpu/backends/d3d12_raster/tests/rw_rc305_preview_sample_portable.cpp'),label:'RC305 authored metric preview sample',checkShadowing:true});

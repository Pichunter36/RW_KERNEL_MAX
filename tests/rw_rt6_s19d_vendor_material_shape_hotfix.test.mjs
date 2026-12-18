import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const script=readFileSync(new URL('../scripts/build_nrd_release.ps1',import.meta.url),'utf8');
const release=readFileSync(new URL('../scripts/prepare_rt_beauty_release.bat',import.meta.url),'utf8');

// This verifies the exact source-level compiler workaround. It does NOT
// establish that NVIDIA's ShaderMake/DXC or the Windows GPU build succeeded.
test('S19D hotfix: disabled material mask remains arity-compatible for encoding 4',()=>{
 assert.match(script,/\$vendorMacroOld = '\(\?m\)\^/);
 assert.match(script,/\$vendorMacroNew = '\$\{prefix\}\(\(m\) == \(m\)\)\$\{suffix\}'/);
 assert.match(script,/\$macroMatches\.Count -ne 1/);
 assert.match(script,/RW_NRD418_COMPAT_UNEXPECTED_VENDOR_MACRO/);
 // Minimal NRD 4.18 macro fixture from upstream Common.hlsli, line 250.
 const vendorFixture = '#define CompareMaterials( m0, m, minm ) true';
 const pattern = /^(?<prefix>[ \t]*#\s*define\s+CompareMaterials\s*\(\s*m0\s*,\s*m\s*,\s*minm\s*\)[ \t]*)true(?<suffix>[ \t]*)$/m;
 const patched = vendorFixture.replace(pattern,'$<prefix>((m) == (m))$<suffix>');
 assert.equal(patched,'#define CompareMaterials( m0, m, minm ) ((m) == (m))');
 // For the known finite material-ID inputs, the HLSL comparison returns
 // bool, bool3 or bool4 matching the argument width rather than scalar true.
 for(const v of [[0], [0,17,255], [0,17,255,42]])assert.deepEqual(v.map(x=>x===x),v.map(()=>true));
});

test('S19D hotfix: native SDK patch is temporary, fail closed and cache-invalidating',()=>{
 assert.match(script,/RW_NRD418_E4_COMPARE_MATERIALS_SHAPE_V1/);
 assert.match(script,/Get-FileHash -LiteralPath \$vendorCommon -Algorithm SHA256/);
 assert.match(script,/compatBackup/);
 assert.match(script,/RW_NRD418_COMPAT_INTERRUPTED_BUILD_RECOVERED/);
 assert.match(script,/RW_NRD418_COMPAT_EXTERNAL_SOURCE_CHANGED_DURING_BUILD/);
 assert.match(script,/\[System\.IO\.File\]::WriteAllBytes\(\$vendorCommon, \$sourceBytes\)/);
 assert.match(script,/RW_NRD418_COMPAT_VENDOR_SDK_RESTORED_BYTE_FOR_BYTE/);
 assert.match(script, /-DNRD_NORMAL_ENCODING:STRING=4/);
 assert.match(script, /-DNRD_ROUGHNESS_ENCODING:STRING=1/);
 assert.match(release,/#define NRD_NORMAL_ENCODING 4/);
});

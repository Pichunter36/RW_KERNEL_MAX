import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {census} from '../scripts/verify_property_capability_census.mjs';
const frozen=JSON.parse(readFileSync(new URL('../doc/references/PROPERTY_CAPABILITY_CENSUS.json',import.meta.url),'utf8'));
test('II-A.01 exact source census is reproducible and pinned, not runtime authority',()=>{
 const actual=census();assert.deepEqual(actual,frozen);assert.equal(actual.rows.length,43);assert.equal(actual.summary.canonical,41);assert.equal(actual.summary.auxiliary,2);assert.equal(actual.summary.stagingFixed,25);assert.equal(actual.summary.stagingDynamic,24);assert.equal(actual.summary.ordinaryCanonicalSpatial,18);assert.equal(actual.summary.stagingOnlyCanonicalSpatial,5);
});
test('II-A.01 separate normalized, physical, context, and target policy',()=>{
 const rows=census().rows;const by=id=>rows.find(r=>r.id===id);
 assert.deepEqual(by('specular_ior').normalizedPreparation,['U']);assert.equal(by('specular_ior').physicalRange.ordinaryAdmission,'[1,3]');assert.equal(by('specular_ior').vmResultKind,5);
 assert.equal(by('coat_ior').vmResultKind,4);assert.equal(by('emission_luminance').ordinaryAdmission,'U_ZERO_ONLY');assert.equal(by('emission_color').physicalRange.ordinaryAdmission,'REFERENCE_ONLY');
 assert.equal(by('geometry_tangent').ordinaryAdmission,'U_OR_CONTEXT');assert.equal(by('geometry_normal').ordinaryAdmission,'CONTEXT_ONLY');assert.equal(by('geometry_tangent').opticalAdmission,'CONTEXT_REQUIRED_FOR_ACTIVE_FRAME');
 assert.equal(by('geometry_opacity').fixedRole,'Opacity');assert.deepEqual(by('geometry_opacity').ordinarySpatial,[]);assert.deepEqual(rows[41].ordinarySpatial,['F']);assert.equal(rows[41].vmResultKind,null);assert.notEqual(rows[42].id,'emission_color');
 assert(rows.every(r=>r.final==='NOT_SEPARATELY_QUALIFIED'&&r.evidence.includes('GPU_NUMERIC_NOT_RUN')));
});

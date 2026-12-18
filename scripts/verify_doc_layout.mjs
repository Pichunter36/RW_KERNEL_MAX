/** Current documentation and live QA fixture gate. */
import {existsSync,readdirSync,readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {inventorySourceFiles} from './verify_source_identity.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const doc=join(root,'doc'),errors=[];
const expected=['standards/RW_UI_design.md','README.md','architecture/MASTER_PLAN.md','architecture/ARTIST_GRAPH_CHANGE_BOUNDARY.md','architecture/RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md','current/HANDOFF.md','current/BUILD.md','current/QUALIFICATION.md'];
for(const f of expected)if(!existsSync(join(doc,f)))errors.push('MISSING_CANONICAL_DOC:'+f);
for(const p of ['docs','doc/rollback','doc/reference','doc/history'])if(existsSync(join(root,p)))errors.push('HISTORY_NOT_ALLOWED:'+p);
for(const name of readdirSync(root))if(name.endsWith('.md')&&name!=='README.md')errors.push('ROOT_STAGE_DOC:'+name);
const current=readdirSync(join(doc,'current')).sort();if(current.join(',')!=='BUILD.md,CONTRACT_INDEX.md,HANDOFF.md,IB_PCS_IMPLEMENTATION.md,QUALIFICATION.md')errors.push('DUPLICATE_CURRENT_DOCS');
const contracts=readdirSync(join(doc,'contracts/artist_graph')).filter(x=>x.endsWith('.md')).sort();if(contracts.length!==10||contracts.some((n,i)=>!n.startsWith(String(i+1).padStart(2,'0')+'_')))errors.push('ARTIST_CONTRACT_SET');
const materialContracts=readdirSync(join(doc,'contracts/material_geometry')).filter(x=>x.endsWith('.md')).sort();if(materialContracts.length!==11||materialContracts.some((n,i)=>!n.startsWith(String(i+1).padStart(2,'0')+'_')))errors.push('MATERIAL_GEOMETRY_CONTRACT_SET');
const registers=readdirSync(join(doc,'registers')).filter(x=>x.endsWith('.json')).sort();if(registers.join(',')!=='ACCEPTANCE_MATRIX.json,CONVERSION_POLICY.json,LESSON_PROGRAM.json,MATERIAL_GEOMETRY_CAPABILITY_PLAN.json,OPERATOR_REVIEW.json,SOURCE_LIBRARY_REVIEW.json')errors.push('ARTIST_REGISTER_SET');
for(const n of registers)JSON.parse(readFileSync(join(doc,'registers',n),'utf8'));
const fixtures=join(doc,'EXAMPLES');if(!existsSync(fixtures)||readdirSync(fixtures).filter(x=>x.endsWith('.json')).length<19)errors.push('GEOMETRY_FIXTURES_MISSING');
const build=JSON.parse(readFileSync(join(root,'SOURCE_IDENTITY.json'),'utf8')).build;
// Owner policy: one current documentation set, no cumulative WB diary and
// no previous delivery archives/logs in the inventoried source package.
const liveDocs=['README.md','doc/README.md','doc/architecture/MASTER_PLAN.md','doc/references/PROPERTY_ADAPTER_CENSUS_RU.md',...current.map(f=>'doc/current/'+f)];
for(const f of liveDocs){
 if(!existsSync(join(root,f))){errors.push('MISSING_CANONICAL_DOC:'+f);continue;}
 const text=readFileSync(join(root,f),'utf8');
 const header=text.match(/^\*\*Source build:\*\* `([^`]+)`/m)?.[1];
 if(header!==build)errors.push('DOC_BUILD_STAMP:'+f);
 if(/^## (?:Historical (?:source|version-specific) records|S\d{3}\s*[—–-]|WB\d+\b)/m.test(text))errors.push('HISTORICAL_STAGE_RECORD:'+f);
}
for(const f of inventorySourceFiles(root)){
 if(/\.(?:log|zip|7z|rar|tar\.gz|tgz)$/i.test(f))errors.push('HISTORICAL_DELIVERY_FILE:'+f);
}
if(errors.length){for(const e of errors)console.error('[FAIL]',e);process.exitCode=1;}else console.log('[PASS] One current roadmap, current handoff/build/qualification, 10 Artist + 11 Material/Geometry contracts, 6 exact registers, live fixtures');

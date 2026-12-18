import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {resolve,dirname,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {createPreviewMaterialStore} from '../ui/preview_materials.js';
import {createPreviewLightingStore,DEFAULT_LIGHTING} from '../ui/preview_lighting.js';
import {normalizeProjectAppearance,exportProjectAppearance,PROJECT_APPEARANCE_CONTRACT} from '../ui/project_appearance.js';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const read=p=>readFileSync(join(root,p),'utf8');
const storage=()=>{const data=new Map();return {getItem:k=>data.get(k)||null,setItem:(k,v)=>data.set(k,v),get data(){return data}}};

test('RC78: user PBR definition and stable object assignment roundtrip in Pilot appearance',()=>{
 const db=storage(),m=createPreviewMaterialStore(db),l=createPreviewLightingStore(db);
 const material=m.createUser({name:'Bronze',color:'#c08340',metallic:0.82,roughness:.24,clearcoat:.15});
 m.assign(['body-1'],material.id);m.assign(['body-2'],'builtin:steel-polished');
 l.setLighting({exposure:1.6,environmentRotationDeg:123});
 const expected=exportProjectAppearance(m,l,[{id:'body-1'},{id:'body-2'}]);
 assert.equal(expected.contract,PROJECT_APPEARANCE_CONTRACT);
 const m2=createPreviewMaterialStore(storage()),l2=createPreviewLightingStore(storage());
 m2.loadProjectState(expected);l2.loadProjectState(expected.lighting);
 assert.deepEqual(exportProjectAppearance(m2,l2,[{id:'body-1'},{id:'body-2'}]),expected);
 assert.equal(m2.materialFor('body-1').roughness,.24);
 assert.equal(m2.materialFor('body-2').metallic,1);
 assert.equal(l2.getLighting().exposure,1.6);
});

test('RC78: projects are isolated from global localStorage, legacy document has defaults',()=>{
 const db=storage(),a=createPreviewMaterialStore(db),light=createPreviewLightingStore(db);
 a.createUser({name:'Old local material',color:'#aabbcc'});
 const defaults=normalizeProjectAppearance(null,['body-1']);
 a.loadProjectState(defaults);light.loadProjectState(defaults.lighting);
 assert.equal(a.list().filter(m=>m.id.startsWith('user:')).length,0);
 assert.deepEqual(light.getLighting(),DEFAULT_LIGHTING);
 const before=[...db.data];a.createUser({name:'Pilot-only',color:'#123456'});light.setLighting({exposure:2});
 assert.deepEqual([...db.data],before,'managed changes must not alter standalone prefs');
});

test('RC78: invalid and foreign material assignments fail atomically',()=>{
 const m=createPreviewMaterialStore(null),l=createPreviewLightingStore(null);
 const good=exportProjectAppearance(m,l,[{id:'one'}]);
 for(const bad of [
  {...good,assignments:[{objectId:'other',materialId:'builtin:steel-satin'}]},
  {...good,assignments:[{objectId:'one',materialId:'user:unknown'}]},
  {...good,assignments:[{objectId:'one',materialId:'builtin:steel-satin'},{objectId:'one',materialId:'builtin:steel-satin'}]},
  {...good,userMaterials:[{id:'user:test',name:'X',color:'#aabbcc',metallic:.5,roughness:.4,clearcoat:.0},{id:'user:test',name:'X',color:'#aabbcc',metallic:.5,roughness:.4,clearcoat:.0}]},
 ])assert.throws(()=>normalizeProjectAppearance(bad,['one']));
 assert.equal(m.getAssignments().size,0);
});

test('RC78: Rust Domain File IO saves an atomic envelope and migrates legacy documents',()=>{
 const rust=read('src-tauri/src/rw_pilot_session.rs');const app=read('ui/app.js');
 assert.match(rust,/let \(document_raw,project_appearance\)=if raw\.get\("contract"\)\.is_some\(\)/);
 assert.match(rust,/document\.import_authoritative_document\(document_raw\)/);
 assert.match(rust,/validate_project_appearance_context\(&appearance,&raw,Some\(&mut \*client\)\)/);
 assert.match(rust,/"contract":PROJECT_CONTRACT,"document":raw,"appearance":appearance/);
 assert.match(rust,/client\.put_file\(DOCUMENT_PATH,&bytes,hash_guard\.as_deref\(\)\)/);
 assert.match(app,/invoke\('rw_pilot_document_save',\{appearance\}\)/);
 assert.match(app,/materialStore\.loadProjectState\(appearance\)/);
 assert.match(app,/lightingStore\.loadProjectState\(appearance\.lighting\)/);
 assert.ok(app.indexOf('materialStore.loadProjectState(appearance)')<app.indexOf('renderAll();\n if(invoke){\n  const rw08Status'));
});

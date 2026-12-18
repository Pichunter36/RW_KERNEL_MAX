import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {evaluateExpression,validateExpressionAst} from '../ui/typed_expression.js';
const read=p=>readFileSync(new URL('../'+p,import.meta.url),'utf8');
const vectors=JSON.parse(read('engine/rw_expression_core/resources/quantity_v1_vectors.json'));
for(const vector of vectors){test('PCS quantity v1 preview: '+vector.id,()=>{
  const original=JSON.stringify(vector.ast);
  validateExpressionAst(vector.ast);
  if(vector.error)assert.throws(()=>evaluateExpression(vector.ast,vector.inputs),{message:vector.error});
  else assert.deepEqual(evaluateExpression(vector.ast,vector.inputs),vector.expected);
  assert.equal(JSON.stringify(vector.ast),original);
});}
test('PCS math is an independent leaf and Construction keeps its facade',()=>{
  const leaf=read('engine/rw_expression_core/Cargo.toml');
  assert.match(leaf,/serde_json = "1"/);
  assert.doesNotMatch(leaf,/rw_kernel|rw_texture|rw_material|tauri|pilot|path\s*=/i);
  assert.match(read('engine/rw_kernel/src/expression.rs'),/pub use rw_expression_core::\{Dimension, Quantity, evaluate, validate_ast\}/);
  assert.doesNotMatch(read('engine/rw_kernel/src/expression.rs'),/fn evaluate/);
});
test('PCS keeps native storage schemas separate from candidate authoring',()=>{
  assert.match(read('engine/rw_texture_engine/src/authoring.rs'),/AUTHORING_SCHEMA:&str="rw\.texture\.recipe\/0\.3"/);
  assert.doesNotMatch(read('engine/rw_texture_engine/src/contract.rs'),/rw\.texture\.recipe\/0\.4/);
  const materialHost=read('src-tauri/src/material_composition_host.rs').split('#[cfg(test)]')[0];
  assert.match(materialHost,/prepare_material_candidate_with_generator_closure\(&v.to_string\(\),&users,&systems,&s,revisions,closure\)/);
  assert.doesNotMatch(materialHost,/serde_json::from_value\(v.clone\(\)\).map_err\(\|_\|"MAT_GRAPH_SCHEMA"\)/);
  assert.match(read('engine/rw_material_system/src/material_graph.rs'),/rw\.material\.resolvedGraph\/1/);
});

test('D16 mandatory architecture standard and current plan reference',()=>{
  const doc=read('doc/architecture/RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md');
  assert.match(doc,/Native-first, not Native-only/);
  assert.match(doc,/No new parallel JS PCS evaluator/);
  for(const path of ['doc/architecture/MASTER_PLAN.md','doc/current/CONTRACT_INDEX.md','doc/architecture/ARTIST_GRAPH_AUTHORING_CONTRACT.md','doc/contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md'])assert.match(read(path),/RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU\.md/);
});
test('PCS native Generator projection matches exact current registry metadata (source census only)',()=>{
  const source=read('engine/rw_texture_engine/src/pcs/generator_adapter.rs');
  const registry=JSON.parse(read('engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json')).operators;
  const meta=JSON.parse(read('engine/rw_texture_engine/resources/RW_ARTIST_PORT_METADATA_1.json')).operators;
  const storage={Float:'U.float',Integer:'U.int',Boolean:'U.bool',Vec2:'U.vec2',Vec3:'U.vec3',IVec2:'U.ivec2',Color3:'U.color3',Color4:'U.color4'};
  const rows=[...source.matchAll(/\("([^"\n]+)","([^"\n]+)",Storage::(\w+),QuantityKind::(\w+),(None|Some\("([^"\n]+)"\))\),/g)];
  assert.equal(rows.length,244);assert.equal(new Set(rows.map(r=>r[1]+':'+r[2])).size,244);
  for(const [,op,port,type,quantity,unit,unitValue] of rows){
    const p=registry.find(r=>r.id===op)?.inputs.find(p=>p.id===port);
    assert.equal(p?.type,storage[type],op+':'+port);
    assert.equal(meta[op][port].inputRole,'uniform');assert.equal(meta[op][port].unit,unit==='None'?undefined:unitValue);
    assert.notEqual(meta[op][port].default,undefined);
    assert.ok(!op.startsWith('maskShape.'));
    if(quantity==='Length')assert.equal(unitValue,'mm');
    if(quantity==='Angle')assert.ok(['rad','deg'].includes(unitValue));
  }
});
test('PCS bridge delegates to native resolver and existing planner, no production entrypoint switch',()=>{
  const source=read('engine/rw_texture_engine/src/pcs/generator_adapter.rs');
  assert.match(source,/graph\.resolve\(overrides,remaining\)/);
  assert.match(source,/crate::prepare\(&lowered,instance,reference\)/);
  assert.match(source,/1024usize\.checked_sub\(spatial\)/);
  assert.match(source,/n\.to_radians\(\)/);
  assert.doesNotMatch(read('engine/rw_texture_engine/src/plan.rs'),/prepare_projected/);
  assert.doesNotMatch(read('engine/rw_texture_engine/src/lib.rs'),/prepare_projected/);
});

// The candidate reader is deliberately not the production reader. These are
// source/fixture consistency checks, not execution of Rust or pixel oracles.
test('PCS candidate registry has exact typed control variants and no duplicate evaluator',()=>{
  const src=read('engine/rw_texture_engine/src/pcs/control_ops.rs');
  const variants=src.slice(src.indexOf("fn identity("),src.indexOf("// Stable catalog"));
  const ids=[...variants.matchAll(/"(control\.[^"]+@1)"\s*=>/g)].map(m=>m[1]);
  const catalog=[...src.slice(src.indexOf("const CONTROL_OP_IDS"),src.indexOf("fn arithmetic_input")).matchAll(/"(control\.[^"]+@1)"/g)].map(m=>m[1]);
  assert.deepEqual(new Set(catalog),new Set(ids));assert.equal(catalog.length,55);
  assert.equal(ids.length,55);assert.equal(new Set(ids).size,55);
  assert.match(src,/rw\.quantity\.ast\/1/);assert.match(src,/Source::Expr/);
  assert.doesNotMatch(src,/fn evaluate/);
});
test('PCS candidate reader uses strict native parse, exact endpoint guard and aggregate budgets',()=>{
  const src=read('engine/rw_texture_engine/src/pcs/recipe_candidate.rs');
  assert.match(src,/let mut dto:Value=parse\(raw\)/);
  const boundary=read('engine/rw_texture_engine/src/pcs/recipe_candidate/uniform_boundary.rs');
  assert.match(src,/uniform_boundary::attach_scopes\(&authored,&mut graph,&visible,&calls,session,/);
  assert.match(boundary,/source_allowed\(s,visible,&outputs,&params\)/);
  assert.match(boundary,/Reference::Input\{node_id,port_id,\.\.\}=>inputs\.contains/);
  assert.match(boundary,/Reference::Edge\{node_id,port_id,\.\.\}=>outputs\.contains/);
  assert.match(boundary,/Reference::Param\{param_id,\.\.\}=>params\.contains/);
  assert.match(boundary,/reference is outside the declared local scope/);
  assert.match(src,/graph\.resolve_counted\(overrides,session\.remaining_edges\(\)\)/);
  assert.match(src,/session\.reserve_scope\(nodes\.len\(\),parameters\.len\(\)\)/);
  assert.match(src,/session\.charge\(lowered\.nodes\.len\(\)\.saturating_sub\(recipe\.nodes\.len\(\)\),spatial_edges\(&lowered\)\)/);
  assert.match(src,/crate::prepare\(&lowered,&native_instance,reference\)/);
  assert.match(src,/native_instance\.overrides\.clear\(\)/);
  assert.match(src,/PCS_BROADCAST_PENDING/);
  for(const p of ['src-tauri/src/generator_storage.rs','src-tauri/src/live_generator_runtime.rs','engine/rw_texture_engine/src/plan.rs','engine/rw_texture_engine/src/composite.rs'])assert.doesNotMatch(read(p),/prepare_recipe_candidate/);
});
for(const name of ['CIRCLE_OUTLINE','RECTANGLE_CIRCLE','STRIPE_BROADCAST','PERFORATED_PANEL','RADIAL_PATTERN','SCALAR_MATH','SCALED_WASHER','ANGLE_PHASE','BRICK_STAGGER','COLOR_SWATCH','COMPOSITE_INDUSTRIAL_PANEL'])test('PCS /0.4 complete fixture consistency: '+name,()=>{
  const d=JSON.parse(read('engine/rw_texture_engine/resources/pcs_candidates/'+name+'.json'));
  const registry=JSON.parse(read('engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json')).operators;
  assert.equal(d.schema,'rw.texture.recipe/0.4');assert.equal(d.domain,'texture2d');assert.deepEqual(d.dependencies,{});
  const ids=new Set(d.nodes.map(n=>n.id));assert.equal(ids.size,d.nodes.length);
  const params=new Set(d.parameters.map(p=>p.id));assert.equal(params.size,d.parameters.length);
  for(const p of d.parameters)assert.ok(['public','internal'].includes(p.visibility));
  for(const n of d.nodes){
    const sig=registry.find(r=>r.id===n.op);
    if(n.op.startsWith('control.'))assert.ok(Object.values(n.inputs).every(v=>v.control?.local));
    else for(const port of sig.inputs.filter(p=>p.type.startsWith('U.')))assert.ok(n.inputs[port.id]?.control?.local,n.op+':'+port.id);
    for(const v of Object.values(n.inputs))if(v.node)assert.ok(ids.has(v.node));
  }
  for(const o of d.outputs)assert.ok(ids.has(o.source.node)&&!ids.has(o.id));
});

test('PCS Material /4 candidate reuses exact shared native parser, nodes and resolver',()=>{
 const s=read('engine/rw_material_system/src/material_graph/pcs_candidate.rs');
 const common=read('engine/rw_texture_engine/src/pcs/domain_projection.rs');
 for(const f of ['parse_candidate_json','insert_candidate_parameter','insert_candidate_control_node','resolve_candidate_projection'])assert.match(s,new RegExp('pcs::'+f+'\\('));
 assert.match(common,/control_ops::insert/);assert.match(common,/graph\.resolve_counted/);assert.match(common,/check_source\(source, visible\)/);
 assert.match(read('engine/rw_texture_engine/src/pcs/recipe_candidate.rs'),/domain_projection::\{schema, from_value, parameter\}/);
 assert.match(s,/spatial\.validate\(users, systems, generators\)/);assert.match(s,/material_local_default\(op, port\)/);
 assert.match(s,/retained local mirror differs/);assert.match(s,/existing spatial edge competes/);
 assert.match(s,/normal frame semantics not admitted/);
 assert.doesNotMatch(s,/fn evaluate/);
 assert.match(read('src-tauri/src/material_composition_host.rs').split('#[cfg(test)]')[0],/prepare_material_candidate_with_generator_closure\(&v.to_string\(\),&users,&systems,&s,revisions,closure\)/);
 for(const p of ['src-tauri/src/live_generator_runtime.rs','src-tauri/src/material_workspace_persistence.rs'])assert.doesNotMatch(read(p).split('#[cfg(test)]')[0],/prepare_material_candidate|materialComposition\/4/);
});
test('PCS Material exact normalized locals metadata census (source only)',()=>{
 const table=JSON.parse(read('engine/rw_material_system/resources/RW_ARTIST_MATERIAL_METADATA_1.json')).operators;
 const locals=Object.values(table).flatMap(r=>Object.values(r.locals));
 assert.equal(locals.length,37);
 assert.equal(locals.filter(r=>r.type==='V.normalTS').length,1);
 const admitted=locals.filter(r=>['V.scalar','V.mask','V.color3'].includes(r.type));
 assert.equal(admitted.length,36);for(const p of admitted){assert.equal(p.min,0);assert.equal(p.max,1);}
});
test('PCS Material /4 complete fixture has exact local mirrors and internal controls',()=>{
 const d=JSON.parse(read('engine/rw_material_system/resources/pcs_candidates/SHARED_MATERIAL_BLEND.json'));
 assert.equal(d.schema,'rw.scene.materialComposition/4');
 assert.ok(d.controls.parameters.every(p=>p.visibility==='internal'));
 const ids=new Set([...d.nodes,...d.controls.nodes].map(n=>n.id));assert.equal(ids.size,d.nodes.length+d.controls.nodes.length);
 const table=JSON.parse(read('engine/rw_material_system/resources/RW_ARTIST_MATERIAL_METADATA_1.json')).operators;
 for(const s of d.controls.slots){const n=d.nodes.find(n=>n.id===s.target.nodeId);assert.ok(n);const p=s.target.portId;assert.ok(table[n.operation.operator].locals[p]);if(n.locals?.[p])assert.deepEqual(n.locals[p].value,s.control.local.value);assert.ok(!d.edges.some(e=>e.to.node==='operator/'+n.id&&e.to.port===p));}
 assert.equal(d.controls.slots.length,4);
});

test('PCS candidate identity uses native output closure and separate domain hash, not whole legacy recipe key',()=>{
 const s=read('engine/rw_texture_engine/src/pcs/effective_identity.rs');
 assert.match(s,/step\.cache_key/);assert.match(s,/rw\.artist\.pcs\.effective\.candidate\/1/);assert.match(s,/rw\.artist\.pcs\.authoring\.candidate\/1/);
 assert.match(s,/rw_expression_core\/src\/lib\.rs/);assert.doesNotMatch(s,/\.selected_output_execution_key\(/);
 const recipe=read('engine/rw_texture_engine/src/pcs/recipe_candidate.rs');assert.match(recipe,/super::effective_identity::candidate_plan\(plan,&authored,public_parameters,editor_view\)/);
 assert.ok(recipe.indexOf('remove("presentation")')<recipe.indexOf('dto["parameters"]=json!([])'));
});
test('PCS exact internal Generator revision projection is independent of Pilot registry',()=>{
 const s=read('engine/rw_texture_engine/src/pcs/revision_candidate.rs');
 assert.match(s,/rw\.texture\.recipeRevision\/1/);assert.match(s,/sha256\(&canonical\)!=key/);assert.match(s,/key==id&&p\.public/);
 assert.match(s,/workspace_recipe_revision_/);assert.doesNotMatch(s,/PilotClient|registerResource|register_resource|std::fs/);
 const m=read('engine/rw_material_system/src/material_graph/pcs_candidate.rs');assert.match(m,/strip_prefix\("parameter:"\)/);assert.match(m,/generator_public_descriptor\(instance,revisions,closure,parameter_id\)/);assert.match(m,/SourceKind::Project=>revision_for_instance\(instance,revisions,closure\)\?\.public_descriptor\(parameter\)/);assert.match(m,/SourceKind::System=>rw_texture_engine::builtin_public_descriptor\(&instance.definition.id,&instance.definition.revision,parameter\)/);assert.match(m,/instance\.definition\.revision!=revision\.key\(\)/);assert.match(m,/effective_sources=sources\.cloned\(\)/);assert.match(m,/retained Generator override mirror differs/);assert.match(m,/revision\.prepare\(&request\)/);
});
test('Publish Model boundary and internal Save Revision terminology',()=>{
 const contract=read('doc/contracts/artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md');assert.match(contract,/Publish = только явная публикация готовой модели/);assert.match(contract,/Save Revision/);assert.match(contract,/application-domain IO\/CAS/);
 const plan=read('doc/architecture/MASTER_PLAN.md');assert.match(plan,/Граница Publish Model \/ Save Revision/);
 const ui=read('ui/texture_graph/workspace.js');assert.match(ui,/Save Revision and replace selection/);assert.match(ui,/rw_generator_recipe_publish/);assert.doesNotMatch(ui,/action\('Publish/);
});

test('PCS nested closure is exact, project-owned and bounded across scopes (source checks)',()=>{
 const s=read('engine/rw_texture_engine/src/pcs/composite_candidate.rs');
 assert.match(s,/r\.scope!="SELF"\|\|r\.accepted_revision!=1/);assert.match(s,/self\.records\.get\(key\)/);assert.match(s,/duplicate exact revision/);
 assert.match(s,/self\.active\.insert\(child\.key\(\)\.to_owned\(\)\)/);assert.match(s,/depth>8\|\|self\.calls>64/);
 assert.match(s,/self\.nodes>256\|\|self\.edges>1024/);assert.match(s,/self\.parameters>128/);assert.match(s,/self\.bytes>4\*1024\*1024/);
 assert.match(s,/ResolvedRecipeRevision::from_record\(&key,&text\)/);assert.doesNotMatch(s,/std::fs|PilotClient|register_resource|fn evaluate/);
 const r=read('engine/rw_texture_engine/src/pcs/recipe_candidate.rs');assert.match(r,/child\.public_descriptor\(id\)/);assert.match(r,/session\.project_call\(&child,&values,depth\+1\)/);assert.match(r,/crate::prepare_with_recipes\(&lowered,&native_instance,reference,&records\)/);
 assert.match(r,/used_deps\.len\(\)!=dependencies\.len\(\)/);assert.match(r,/only exact project Recipe dependencies admitted/);
});
test('Material candidate passes explicit nested closure through the authenticated Host',()=>{
 const s=read('engine/rw_material_system/src/material_graph/pcs_candidate.rs');assert.match(s,/prepare_material_candidate_with_generator_closure/);assert.match(s,/revision\.prepare_with_revisions\(&request,closure\)/);
 const r=read('engine/rw_texture_engine/src/pcs/revision_candidate.rs');assert.match(r,/prepare_recipe_candidate_with_revisions\(&self\.recipe_json,instance,&reference,revisions\)/);
 const host=read('src-tauri/src/material_composition_host.rs');assert.match(host,/read_exact_pcs_record\(pilot,key\)/);assert.match(host,/collect_pcs_revisions\(&crate::texture_recipe_catalog::deps\(&record\)\?,&mut fetch/);assert.match(host,/cache.read\(key,\|key\|crate::generator_storage::read_exact_pcs_record\(pilot,key\)/);assert.match(host,/prepare_material_candidate_with_generator_closure\(/);
 for(const path of ['src-tauri/src/generator_storage.rs','src-tauri/src/live_generator_runtime.rs'])assert.doesNotMatch(read(path).split('#[cfg(test)]')[0],/prepare_recipe_candidate_with_revisions|prepare_material_candidate_with_generator_closure/);
});
test('PCS exact project preview resolves immutable records before native plan and cache (source checks)',()=>{
 const host=read('src-tauri/src/texture_composite_host.rs');
 const storage=read('src-tauri/src/generator_storage.rs');
 const graph=read('src-tauri/src/texture_graph.rs');
 const slice=host.slice(host.indexOf('pub(crate) fn collect_pcs_revisions'),host.indexOf('/// Same canonical preparation key'));
 assert.match(slice,/recipe_locator\(dep\).filter\(\|_\|!system_pin\(dep\)\)/);
 assert.match(slice,/ResolvedPcsRecipeRevision::from_record\(key,&raw\)/);
 for(const guard of ['MAX_RECORDS','MAX_BYTES','PT_CANCELLED','depth>=8','active.contains(key)','heights.get(key)','depth+cached>8'])assert.ok(slice.includes(guard));
 assert.match(slice,/read_exact_pcs_record\(p,key\)/);assert.doesNotMatch(slice,/active_generator_head|registerResource|std::fs/);
 const reader=storage.slice(storage.indexOf('pub(crate) fn read_exact_pcs_record'),storage.indexOf('// One immutable revision'));
 assert.match(reader,/item_path\(ROOT,"revisions",key\)/);assert.match(reader,/read_verified\(p,&path,ITEM_LIMIT\)/);assert.match(reader,/parse_candidate_json\(raw\)/);
 const preview=graph.slice(graph.indexOf('pub async fn rw_generator_graph_preview'),graph.indexOf('/// Shared exact image resolution'));
 assert.ok(preview.indexOf('resolve_pcs_preview_revisions')<preview.indexOf('FIELD_CACHE.get_or_init'));
 assert.match(graph,/fn pcs_generator_editor_exact_preview_closure/);
 assert.match(graph,/PCS_EXECUTION_DEPENDENCY_PENDING/);assert.match(graph,/PCS_EDITOR_DEPENDENCY_PENDING/);
});
test('PCS nested compute identity includes exact closure implementation, not Pilot authority',()=>{
 const s=read('engine/rw_texture_engine/src/pcs/effective_identity.rs');for(const f of ['revision_candidate.rs','composite_candidate.rs','../composite.rs'])assert.ok(s.includes(`include_bytes!("${f}")`));
 const r=read('engine/rw_texture_engine/src/pcs/revision_candidate.rs');assert.match(r,/record_bytes:canonical\.len\(\)/);
});

test('PCS authoring candidate remaps only typed relation endpoints and keeps exact native admission (source checks)',()=>{
 const s=read('engine/rw_texture_engine/src/pcs/authoring_candidate.rs');
 assert.match(s,/let r:Reference=domain_projection::from_value/);assert.match(s,/let s:Source=domain_projection::from_value/);
 assert.match(s,/p\["visibility"\]\.as_str\(\)!=Some\("internal"\)/);
 assert.match(s,/remap\.used_params\.contains\(&old\)/);assert.match(s,/selection contains composite interface target/);
 assert.match(s,/before\.identity\.output_sha256!=after\.identity\.output_sha256/);
 assert.match(s,/context\.bake\.outputs=/);assert.equal((s.match(/recipe_candidate::prepare_edit_plan\(/g)||[]).length,4);assert.match(s,/let after=recipe_candidate::prepare_edit_plan/);
 assert.match(s,/expected_document_sha256!=before_sha256/);assert.doesNotMatch(s,/std::fs|PilotClient|fn evaluate/);
});

test('both domains delegate control mutation and typed remapping to the same Rust implementation (source checks)',()=>{
 const common=read('engine/rw_texture_engine/src/pcs/authoring_candidate.rs');
 const mat=read('engine/rw_material_system/src/material_graph/pcs_candidate/edit.rs');
 for(const name of ['mutate_candidate_control','set_candidate_parameter_default','remap_candidate_control']){
  assert.match(common,new RegExp('pub fn '+name));assert.match(mat,new RegExp('pcs::'+name));
 }
 assert.match(mat,/let mut authored_sources=sources.cloned\(\)/);assert.match(mat,/i.overrides.insert\(id.to_owned\(\),value\)/);
 assert.match(mat,/let before=prepare\(raw,sources,revisions\)\?/);assert.match(mat,/let after=prepare\(&document_json,authored_sources.as_ref\(\),&after_revisions\)\?/);
 assert.match(mat,/expected_document_sha256!=before_sha256/);
 assert.match(mat,/Only incoming edges to copied operator nodes/);assert.match(mat,/copy changed original resolved value/);assert.match(mat,/copy changed cloned Generator plan/);
 assert.doesNotMatch(mat,/fn evaluate|std::fs|PilotClient/);
 const host=read('src-tauri/src/material_composition_host.rs');
 assert.match(host,/fn pcs_material_copy_and_disconnect_preserve_existing_host_ir_contract/);
 assert.match(host.split('mod unified_lower_tests')[0],/prepare_material_edit_candidate\(raw,&request/);
 assert.match(host,/verify_candidate\(&candidate,pilot,&app,&mut cache\)\?/);
});
test('native PCS QA uses exact locked source and isolated target without installation (source check)',()=>{
 const source=read('scripts/run_pcs_native_qa.mjs');
 for(const p of ['rw_expression_core','rw_kernel','rw_texture_engine','rw_material_system','rw_kernel_max'])assert.ok(source.includes("'"+p+"'"));
 assert.match(source,/verify\('pcs-qa-before'\)/);assert.match(source,/verify\('pcs-qa-after'\)/);
 assert.match(source,/mkdtempSync\(join\(parent,'run-'\)\)/);assert.match(source,/'--locked'/);assert.match(source,/'--no-fail-fast'/);
 assert.doesNotMatch(source,/rmSync|PREPARE_FOR_RW_PILOT\.bat|--write/);
});

 test('PCS Generator editor ingress shares exact project dependency closure and native edit receipts (source checks)',()=>{
 const host=read('src-tauri/src/texture_graph.rs'),main=read('src-tauri/src/main.rs');
 assert.match(host,/fn pcs_editor_context/);assert.match(host,/pcs::parse_candidate_json\(raw\)/);
 assert.match(host,/PCS_EDITOR_DEPENDENCY_PENDING/);assert.match(host,/PCS_EDITOR_COMPOSITE_PENDING/);
 assert.match(host,/pcs_preview_context\(&recipe_json,width,height,seed\)/);
 assert.match(host,/resolve_pcs_preview_revisions\(&deps,client.as_ref\(\),cancel\)/);
 assert.match(host,/pcs_preview_plan_with_revisions\(&recipe_json,&instance,&resolved,&revisions\)/);
 assert.match(host,/pcs::prepare_recipe_candidate_with_revisions\(raw,instance,reference,revisions\)/);
 assert.doesNotMatch(host.slice(host.indexOf("pub async fn rw_generator_graph_preview"),host.indexOf("pub(crate) fn resolve_images")),/inputs.prepare\(&recipe/);
 assert.match(host,/pcs::prepare_recipe_edit_candidate\(raw,request,&instance,&reference,revisions\)/);assert.match(host,/pcs::candidate_editor_snapshot_with_revisions\(raw,&instance,&reference,revisions\)/);
 assert.match(main,/texture_graph::rw_generator_graph_pcs_edit/);
 for(const command of ['rw_generator_graph_pcs_edit','rw_generator_graph_preview']){
  const start=host.indexOf('fn '+command),end=host.indexOf('\n}',start);const body=host.slice(start,end);
  assert.match(body,/editor\(&window\)/);assert.match(body,/acquire_job\(job_id\)/);assert.match(body,/cancelled.load/);
 }
 const start=host.indexOf('fn require_current_recipe'),end=host.indexOf('\n}',start);
 assert.match(host.slice(start,end),/AUTHORING_SCHEMA/);
 assert.match(read('scripts/run_pcs_native_qa.mjs'),/'pcs_generator_editor'/);
 });

test('native migration compares admitted output closure and preserves ordinary graph data before edit (source checks)',()=>{
 const s=read('engine/rw_texture_engine/src/pcs/migration.rs');assert.match(s,/crate\.prepare\(&legacy,&context,reference\)|crate::prepare\(&legacy,&context,reference\)/);assert.match(s,/before\.identity\.output_sha256!=after\.identity\.output_sha256/);assert.match(s,/before\.plan\.distance_quality\(\)!=after\.plan\.distance_quality\(\)/);assert.match(s,/migrate_recipe_candidate/);assert.doesNotMatch(s,/std::fs|PilotClient|fn evaluate/);
 const h=read('src-tauri/src/texture_graph.rs');assert.doesNotMatch(h,/fn rw_generator_graph_pcs_migrate/);assert.match(h,/#\[cfg\(test\)\]\s*fn pcs_migration_receipt/);assert.match(h,/pcs::migrate_recipe_candidate\(raw,&instance,&reference\)/);
 const w=read('ui/texture_graph/workspace.js');assert.doesNotMatch(w,/rw_generator_graph_pcs_migrate|openLegacyPcsCopy/);assert.match(w,/Retired authoring Recipe: create a new Generator \/0\.4/);assert.match(w,/enumControls/);
});

test('D20 Value nodes expose exact native Uniform and Field ports, with one swatch',async()=>{
 const {admitEditorView}=await import('../ui/texture_graph/pcs_editor.js');
 const {nodeSignature}=await import('../ui/texture_graph/composite_interface.js');
 const {generatorCanvasAdapter,uniformNodePreview}=await import('../ui/texture_graph/canvas.js');
 const recipe=JSON.parse(read('engine/rw_texture_engine/resources/pcs_candidates/COLOR_SWATCH.json'));
 const native={schema:'rw.pcs.editorView/1',controls:[{nodeId:'color',portId:'value',type:'U.color3',quantity:'LinearColor',components:['r','g','b'],effective:[.18,.4,.7]}],outputs:[{nodeId:'color',portId:'out',type:'U.color3',quantity:'LinearColor',components:['r','g','b'],effective:[.18,.4,.7]}],fieldOutputs:[{nodeId:'color',portId:'field',type:'F.color3'}]};
 assert.equal(recipe.nodes.length,1);assert.equal(recipe.outputs[0].source.port,'field');
 const d={recipe:{...recipe,presentation:{nodePositions:{color:[0,0]}}},outputPositions:{result:[250,0]},autoOutputs:{},pcsEditorView:admitEditorView(recipe,native)};
 const sig=nodeSignature(d,new Map(),recipe.nodes[0]);assert.deepEqual(sig.outputs.map(p=>[p.id,p.type]),[['out','U.color3'],['field','F.color3']]);
 const adapter=generatorCanvasAdapter(()=>new Map());assert.equal(adapter.canConnect(d,{node:'color',port:'field'},'result','source'),true);assert.equal(adapter.canConnect(d,{node:'color',port:'out'},'result','source'),false);
 assert.deepEqual(uniformNodePreview(d,recipe.nodes[0]),{text:'0.18 / 0.4 / 0.7',swatch:'#76aada'});
 const wrong=structuredClone(native);wrong.fieldOutputs[0].type='F.float';assert.throws(()=>admitEditorView(recipe,wrong),/PCS_EDITOR_VALUE_FIELD_ENDPOINT/);
 wrong.fieldOutputs[0].type='F.color3';wrong.fieldOutputs[0].portId='out';assert.throws(()=>admitEditorView(recipe,wrong),/PCS_EDITOR_VALUE_FIELD_ENDPOINT/);
});
test('D20 palette grouping preserves exact variants and supports search',async()=>{
 const {controlPaletteGroups}=await import('../ui/texture_graph/pcs_editor.js');const ids=['control.number@1','control.color@1','control.mul.scalar@1','control.mul.lengthScalar@1','control.add.length@1'];
 const groups=controlPaletteGroups(ids);assert.deepEqual(groups.flatMap(g=>g.rows.map(r=>r.op)),ids);assert.deepEqual(groups.map(g=>g.label),['Values','Math / Multiply','Math / Add']);
 assert.deepEqual(controlPaletteGroups(ids,'length').flatMap(g=>g.rows.map(r=>r.op)),['control.mul.lengthScalar@1','control.add.length@1']);
});

test('D20 constant preview proof uses admitted native producer before raster cache',()=>{
 const proof=read('engine/rw_texture_engine/src/constant_output.rs'),host=read('src-tauri/src/texture_graph.rs');
 assert.match(proof,/self\.outputs\.iter\(\)\.find/);assert.match(proof,/s\.slots\.contains\(&output\.field\)/);
 assert.match(proof,/FieldConstantFloat[\s\S]*FieldConstantColor3/);assert.doesNotMatch(proof,/generate\(|evaluate_admitted|pixels\[/);
 const route=host.split('pub(crate) fn transient_graph_bundle')[1].split('#[cfg(test)]')[0];
 assert.match(route,/make_plan\(&r,key,q,true,false[\s\S]*make_plan\(&r,key,q,true,true[\s\S]*uniform_pbr_outputs[\s\S]*GraphPbrSource::Uniform[\s\S]*get_or_build[\s\S]*evaluate_admitted_source/);
 assert.match(host,/set_slots_manifest[\s\S]*if generator_material_constant\(plan,id\).is_none\(\)\{return Ok\(None\)/);
});
test('D20 constant PBR preview shares exact resident source cache and sends native material values',()=>{
 const host=read('src-tauri/src/rw08_material_preview.rs'),ui=read('ui/material_editor/components/texture_pbr_preview.js');
 assert.match(host,/enum PreparedPreviewSource[\s\S]*Uniform\(\[Option<rw_material_system::material_ir::Constant>;6\]\)/);
 assert.match(host,/PreparedPreviewSource::Uniform\(values\)=>\{[\s\S]*apply_uniform_pbr_preview\(&mut input,values\)\?[\s\S]*native::render\(input,selected\)\?[\s\S]*source_representation=Some\("Uniform"\)/);
 const carrier=read('src-tauri/src/material_workspace_compiled.rs');
 assert.match(host,/fn apply_uniform_pbr_preview[\s\S]*apply_uniform_row\(&values,&mut material\)[\s\S]*input\.set_native_material\(material\)/);
 assert.match(carrier,/\(0,Constant::Color\(v\)\)=>material\.base_color_linear=v/);assert.match(carrier,/material\.roughness=v\.max\(0\.04\)/);assert.match(host,/fn set_native_material[\s\S]*self\.validate\(\)/);
 assert.match(ui,/frame\.sourceRepresentation/);
});

test('D21 shared material constant classification precedes raster demand in Composition and Preview',()=>{
 const ir=read('engine/rw_material_system/src/material_ir/mod.rs'),source=read('src-tauri/src/live_generator_runtime.rs'),host=read('src-tauri/src/material_composition_host.rs'),preview=read('src-tauri/src/texture_graph.rs');
 assert.match(ir,/pub fn generator_material_constant[\s\S]*semantic=="height"[\s\S]*ConstantOutput::Float[\s\S]*ConstantOutput::Color3[\s\S]*ConstantOutput::Mask[\s\S]*ConstantOutput::FlatNormal[\s\S]*value\.valid\(\)/);
 assert.match(source,/fn classify_composition_source[\s\S]*metric_offset_axes[\s\S]*generator_material_constant\(plan,output\)/);
 assert.match(source,/fn composition_binding\(pilot[\s\S]*resolve_outputs[\s\S]*classify_composition_binding\(&r.plan/);
 assert.match(source,/fn classify_composition_binding[\s\S]*direct_binding_constant\(plan,i,c\)[\s\S]*composition_binding_projection[\s\S]*classify_composition_source/);
 assert.match(source,/fn composition_sampling\(pilot[\s\S]*resolve_outputs[\s\S]*classify_composition_source/);
 const raw=host.split('fn input_source(')[1].split('fn local(')[0];
 assert.match(raw,/constant_sample\(kind,&mapping\)[\s\S]*return Ok\(Some\(Endpoint::new[\s\S]*let source=self.resolve\(&edge.from,depth\+1\)\?;[\s\S]*Operator::Sample/);
 const direct=host.split('fn sampled_binding(')[1].split('fn resolve(')[0];
 assert.match(direct,/constant_sample\(kind,&mapping\)[\s\S]*return Ok\(Endpoint::new[\s\S]*Operator::Generator/);
 assert.match(preview,/if allow_uniform \{[\s\S]*uniform_pbr_outputs/);
 assert.match(host,/fn compile_rows[\s\S]*lower_batch[\s\S]*demand\(&doc\)[\s\S]*compile_authored_surfaces/);
});

test('D20 direct Output offers use native projection and retain typed wire in canvas',async()=>{
 const {admitEditorView,pcsOutputChoices,pcsDeclaredOutputType}=await import('../ui/texture_graph/pcs_editor.js');
 const {generatorCanvasAdapter}=await import('../ui/texture_graph/canvas.js');
 const {nodeSignature}=await import('../ui/texture_graph/composite_interface.js');
 const recipe=JSON.parse(read('engine/rw_texture_engine/resources/pcs_candidates/COLOR_SWATCH.json'));
 recipe.presentation={nodePositions:{color:[0,0]}};
 recipe.outputs[0].source.port='out';recipe.outputs[0].semantic='baseColor';
 const native={schema:'rw.pcs.editorView/1',controls:[{nodeId:'color',portId:'value',type:'U.color3',quantity:'LinearColor',components:['r','g','b'],effective:[.18,.4,.7]}],outputs:[{nodeId:'color',portId:'out',type:'U.color3',quantity:'LinearColor',components:['r','g','b'],effective:[.18,.4,.7],directOutputs:[{semantic:'baseColor',encoding:'srgb8.rgb'},{semantic:'color',encoding:'srgb8.rgb'}]}],fieldOutputs:[{nodeId:'color',portId:'field',type:'F.color3'}]};
 const d={recipe,outputPositions:{result:[250,0]},autoOutputs:{},pcsEditorView:admitEditorView(recipe,native)};
 const [value,field]=nodeSignature(d,new Map(),recipe.nodes[0]).outputs;
 assert.deepEqual(pcsOutputChoices(d,'color',value).map(o=>o.semantic),['baseColor','color']);
 assert.equal(pcsDeclaredOutputType(d,recipe.outputs[0]),'U.color3');
 const adapter=generatorCanvasAdapter(()=>new Map());
 assert.equal(adapter.index(d).nodes.get('result').ins[0].type,'U.color3');
 assert.equal(adapter.canConnect(d,{node:'color',port:'out'},'result','source'),true);
 assert.equal(adapter.canConnect(d,{node:'color',port:'field'},'result','source'),true);
 assert.equal(adapter.targets(d,{node:'color',port:'out'},adapter.index(d)).has(JSON.stringify(['result','source'])),true);
 assert.ok(pcsOutputChoices(d,'color',field).some(o=>o.semantic==='emissionColor'));
 const invalid=structuredClone(native);invalid.outputs[0].directOutputs.push({semantic:'roughness',encoding:'data8.r'});assert.throws(()=>admitEditorView(recipe,invalid),/PCS_EDITOR_DIRECT_OUTPUT_ENDPOINT/);
 recipe.outputs[0].semantic='roughness';recipe.outputs[0].encoding='data8.r';assert.equal(adapter.canConnect(d,{node:'color',port:'out'},'result','source'),false);
});


test('D21 ordinary Generator bindings and mixed scenes consume one prepared Uniform/Field packet',()=>{
 const runtime=read('src-tauri/src/live_generator_runtime.rs'),carrier=read('src-tauri/src/material_workspace_compiled.rs'),preview=read('src-tauri/src/rw08_material_preview.rs'),scene=read('src-tauri/src/rw_gpu_managed_viewport.rs'),composition=read('src-tauri/src/material_composition_host.rs'),ir=read('engine/rw_material_system/src/material_ir/mod.rs');
 const route=runtime.split('pub(crate) fn prepare_for_owners')[1].split('pub(crate) fn prepare_combined')[0];
 assert.match(route,/validate_ports[\s\S]*direct_binding_constant\(&r\.plan,i,c\)\?\{builder\.bind_uniform\(c,value\)\?;uniform_bindings\+=1;continue;\}[\s\S]*spatial_uses\.push\(c\)[\s\S]*compile_material_lanes[\s\S]*for c in spatial_uses/);
 assert.match(runtime,/fn direct_binding_constant[\s\S]*supports_material_input[\s\S]*metric_offset_axes[\s\S]*generator_material_binding_constant/);
 assert.match(ir,/fn generator_material_binding_constant[\s\S]*supports_material_input[\s\S]*generator_material_constant[\s\S]*FieldProjection::from_binding[\s\S]*projection.constant\(plan,id\)/);
 assert.match(ir,/pub fn constant\(self,plan:[\s\S]*ConstantOutput::Color4[\s\S]*ConstantOutput::Vec3/);
 assert.match(carrier,/fn validate_prepared[\s\S]*maps\.slots\[slot\]!=MaterialMap::NONE[\s\S]*exec::NONE[\s\S]*if self\.has_gpu_packet\(\)\{self\.packet\(\)\?;/);
 assert.match(carrier,/fn merge_scene_packets[\s\S]*a\.uniforms[\s\S]*zip\(b\.uniforms\)[\s\S]*USS_CONNECTION_INVALID_OR_OCCUPIED[\s\S]*result\.validate_prepared\(\)\?/);
 assert.match(carrier,/fn apply_uniform_row[\s\S]*material\.emission_color_linear=Some\(v\)/);
 const row=carrier.split('fn apply_uniform_row')[1].split('pub(crate) const BUDGET')[0];assert.doesNotMatch(row,/material\.emission_strength\s*=/);
 assert.match(preview,/input\.apply_prepared_uniforms\(scene\)\?[\s\S]*if scene\.has_gpu_packet\(\)[\s\S]*render_resident[\s\S]*else\{native::render\(input,selected\)/);
 assert.match(preview,/input\.apply_prepared_uniforms\(&prepared\)\?[\s\S]*if prepared\.has_gpu_packet\(\)[\s\S]*render_compiled[\s\S]*else\{native::render\(input,selected\)/);
 assert.match(scene,/c\.apply_scene_uniforms[\s\S]*compiled\.filter\(\|c\|c\.has_gpu_packet\(\)\)[\s\S]*scene_to_draw_materials[\s\S]*submit_scene/);
 assert.match(composition,/fn resolved_properties[\s\S]*apply_uniform_row\(&values,&mut material\)/);
 assert.match(scene,/fn final_start[\s\S]*FINAL_SCENE_RESTORE_PENDING[\s\S]*session\.module\.start_final/);
});
test('D21 mixed material lanes evaluate only the requested sealed output closure',()=>{
 const compiler=read('engine/rw_texture_compiler/src/material_fields.rs'),plan=read('engine/rw_texture_engine/src/plan.rs'),admission=read('engine/rw_texture_engine/src/field_admission.rs');
 assert.match(compiler,/let demanded=lanes\.iter\(\)\.map[\s\S]*BTreeSet[\s\S]*evaluate_admitted_fields_cached_for_outputs\(plan,&demanded[\s\S]*evaluate_admitted_fields_for_outputs\(plan,&demanded/);
 assert.match(plan,/fn select_output_subset[\s\S]*invalid admitted output subset[\s\S]*for o in &outputs\{uses\[o\.field\]\+=1;\}[\s\S]*enumerate\(\)\.rev\(\)[\s\S]*Arg::Field[\s\S]*admittedSubset\/1[\s\S]*bytes:self\.bytes,work:self\.work/);
 assert.match(admission,/fn evaluate_admitted_fields_for_outputs[\s\S]*plan\.select_output_subset\(ids\)\?[\s\S]*evaluate_admitted_fields\(&subset/);
 assert.match(admission,/fn evaluate_admitted_fields_cached_for_outputs[\s\S]*plan\.select_output_subset\(ids\)\?[\s\S]*evaluate_admitted_fields_cached\(&subset/);
});

test('PCS cross-document paste and nested transforms use native exact pin transfer and output guards',()=>{
 const s=read('engine/rw_texture_engine/src/pcs/authoring_candidate.rs'),t=read('engine/rw_texture_engine/src/pcs/authoring_candidate/module_transform.rs'),h=read('src-tauri/src/texture_graph.rs'),w=read('ui/texture_graph/workspace.js');
 assert.match(s,/Command::PasteSelection\{source_recipe,node_ids,position\}=>paste_selection/);assert.match(s,/prepare_edit_plan\(&source.to_string\(\),&source_context/);assert.match(s,/selection has external node references/);assert.match(s,/transfer_pin\(doc,source,dep,revisions\)/);assert.match(t,/fn movable_nested/);assert.match(t,/let mut stack=outer_stack\.clone\(\);stack\.push\(old\)/);assert.match(t,/stack\.extend\(inner\.iter\(\)\.cloned\(\)\)/);assert.match(t,/retained Field stack budget/);assert.match(t,/node\["fieldFallbacks"\]\[port\]=json!\(stack\);node\["inputs"\]\[port\]=active\.clone\(\)/);assert.match(t,/fn find_call<'a>\(doc:&Value,node:&str,revisions:&'a/);assert.match(t,/transfer_pin\(doc,&child,dep,revisions\)/);assert.match(h,/source\["dependencies"\].as_object\(\)/);assert.match(w,/await resolveGraphInterfaces\(JSON.parse\(receipt.documentJson\),invoke\)/);assert.match(w,/void pastePcs\(\)/);assert.doesNotMatch(w,/canProposeLegacyCopyMigration/);
});

test('DEV33 native evidence accounts for all Cargo targets, rejects stale, truncated and contradictory logs',async()=>{
 const {summarizePcsNativeLog}=await import('../scripts/run_pcs_native_qa.mjs');
 const stamp='test-stamp',names=['expression core','Construction regression','Generator native','Material native','Texture compiler native','Generator Editor PCS','Material Host PCS'];
 const targets=[3,1,7,4,3,1,1];const text=['RW_KERNEL_MAX PCS native QA',stamp,'date',...names.flatMap((n,i)=>['[SUITE] '+n,'test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0s',...Array(targets[i]-1).fill('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0s'),'[PASS] '+n]),'[PASS] PCS native suite commands completed; inspect test counts in log. NOT Windows/GPU acceptance.'].join('\n');
 const report=summarizePcsNativeLog(text,stamp);assert.equal(report.passed,true);assert.deepEqual(report.totals,{passed:27,failed:0,ignored:7});assert.equal(report.groups.length,7);assert.equal(report.groups[3].targets,4);
 for(const bad of [text.replace(stamp,'old'),text.slice(0,text.lastIndexOf('[PASS]')),text.replace('[SUITE] Material native','[SUITE] Generator native'),text.replace('test result: ok. 2 passed; 0 failed','test result: FAILED. 1 passed; 1 failed'),text.replace('[PASS] Material native','[FAIL] Material native: 101'),text.replace('test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0s\n','')])assert.equal(summarizePcsNativeLog(bad,stamp).passed,false);
});

test('F1 live preparation reuses exact records but not instance evaluations',()=>{
 const host=read('src-tauri/src/texture_composite_host.rs'),runtime=read('src-tauri/src/live_generator_runtime.rs'),composition=read('src-tauri/src/material_composition_host.rs');
 assert.match(host,/struct PcsReadCache[\s\S]*cached_pcs_record[\s\S]*pcs_inputs_from/);
 assert.match(runtime,/fn resolve_outputs[\s\S]*cache.read\(key,[\s\S]*read_exact_pcs_record[\s\S]*cache.project_inputs[\s\S]*i.overrides.clone\(\)/);
 assert.match(runtime,/fn prepare_for_owners[\s\S]*cache:&mut PcsReadCache[\s\S]*resolve_outputs\(pilot,i,Some\(&demand\),cache,cancel\)/);
 assert.match(composition,/fn pcs_material_f1_exact_revision_transaction_cache[\s\S]*fresh.inputs_from[\s\S]*reads\[&child_key\],2/);
});


test('F1 scene authorization and mixed owner preparation retain one exact record scope',()=>{
 const host=read('src-tauri/src/material_composition_host.rs'),runtime=read('src-tauri/src/live_generator_runtime.rs');
 const authority=host.split('fn validate_authorized_cached(')[1].split('pub(crate) fn verify(')[0];
 assert.ok(authority.indexOf('verify_module_snapshots(pilot,doc)')<authority.indexOf('generator_context_cached(p,pilot,None,cache)'));
 assert.match(authority,/lower_generator_bundles\(doc,&live,pilot,cache\)/);
 const owner=host.split('fn prepare_owner_batch(')[1].split('#[cfg(all(windows')[0];
 assert.match(owner,/compile_rows\(project,graph,&composed,live,pilot,service,cache\)/);
 assert.match(owner,/prepare_combined_cached\(service,pilot,&ordinary_live,drafts.as_ref\(\),&users,&ordinary,cache\)/);
 assert.doesNotMatch(owner,/PcsReadCache::default/);
 const compiler=host.split('fn compile_rows(')[1].split('fn ')[0];
 assert.doesNotMatch(compiler,/PcsReadCache::default/);
 const candidate=host.split('fn verify_candidate(')[1].split('/// Local authoring inspection')[0];
 assert.match(candidate,/verify_cached\(project,pilot,cache\)/);
 assert.doesNotMatch(candidate,/validate_authorized\(|prepare_scene\(/);
 assert.match(runtime,/fn prepare_combined_cached[\s\S]*prepare_for_owners\(service,pilot,d,users,owners,static_drafts.map_or\(&\[\]\[.\.\],\|s\|s.bindings.as_slice\(\)\),cache\)/);
});

test('F1 Material edit verifies the new document using the same immutable record scope',()=>{
 const h=read('src-tauri/src/material_composition_host.rs');
 const tx=h.split('pub async fn rw_material_composition_pcs_transaction(')[1].split('fn hex(')[0];
 assert.match(tx,/generator_context_cached\(context.as_ref\(\).unwrap_or\(&project\),pilot,extra,&mut cache\)/);
 assert.match(tx,/verify_candidate\(&candidate,pilot,&app,&mut cache\)/);
 assert.ok(tx.indexOf('verify_module_snapshots')<tx.indexOf('generator_context_cached('));
 assert.ok(tx.indexOf('candidate["materialComposition"]')<tx.indexOf('verify_candidate(&candidate'));
});

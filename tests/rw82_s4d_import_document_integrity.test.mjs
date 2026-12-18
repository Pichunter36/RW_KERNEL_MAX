/** RC82-S4D: import validation is fail-closed and precedes document replacement.
 * Source/API guard only; six Rust unit tests exercise the real implementation
 * during Cargo test on Windows. Do not claim JS tests substitute for Rust tests.
 */
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read=path=>readFileSync(new URL('../'+path,import.meta.url),'utf8');
const editor=read('src-tauri/src/editor_document.rs');

test('RW_PILOT and standalone bridge both use the canonical document importer',()=>{
 assert.match(read('src-tauri/src/rw_pilot_session.rs'),/document\.import_authoritative_document\(document_raw\)\?/);
 assert.match(read('src-tauri/src/bin/rw_kernel_document_bridge.rs'),/self\.document\.import_authoritative_document\(raw\)\?/);
});

test('import validates candidate BEFORE revision, swap, selection, Undo/Redo, or cache mutation',()=>{
 const begin=editor.indexOf('pub fn import_authoritative_document(');
 const end=editor.indexOf('\n    }',begin);
 assert.ok(begin>0&&end>begin);
 const body=editor.slice(begin,end);
 const validation=body.indexOf('validate_imported_object_document(&next)?');
 const cache=body.indexOf('let mut cache=self.snapshot_cache.lock()');
 const revision=body.indexOf('next.revision=');
 const swap=body.indexOf('self.data.document=next;');
 const clearUndo=body.indexOf('self.undo.clear()');
 const clearCache=body.indexOf('cache.projection=None;');
 assert.ok(validation>0 && validation<cache && cache<revision && revision<swap && swap<clearUndo && clearUndo<clearCache);
});

test('parent graph validated with cycle detection and no silent missing-parent healing',()=>{
 const helper=editor.slice(editor.indexOf('fn validate_imported_object_document('),editor.indexOf('// Re-export the exact Tauri command API'));
 for(const marker of ['RC15_PARENT_CYCLE','RC15_INVALID_PARENT','Some(1)=>return Err','Some(2)=>break','marks.insert(id,1)','marks.insert(id,2)'])
  assert.ok(helper.includes(marker),'missing parent-cycle guard '+marker);
 assert.match(helper,/parents\.contains_key\(parent\)/);
});

test('nextId gate protects the canonical obj_#### allocator and overflow',()=>{
 const helper=editor.slice(editor.indexOf('fn validate_imported_object_document('),editor.indexOf('// Re-export the exact Tauri command API'));
 assert.match(read('engine/rw_kernel/src/universal_object.rs'),/format!\("obj_\{:04\}",self\.next_id\)/);
 for(const marker of ['RC15_NEXT_ID_CONFLICT','RC15_NEXT_ID_EXHAUSTED','n>next.next_id','object.id==format!("obj_{:04}",n)'])
  assert.ok(helper.includes(marker),'missing canonical-ID guard '+marker);
});

test('behavioral Rust test coverage includes failure atomicity and successful import/insert',()=>{
 const testModule=editor.slice(editor.indexOf('mod import_integrity_tests {'),editor.indexOf('mod authored_topology_persistence_tests {'));
 const cases=[
  'import_rejects_two_object_parent_cycle_without_mutating_current_document',
  'import_rejects_self_parent_and_three_object_cycle',
  'import_rejects_stale_next_id_and_exhausted_counter',
  'import_rejects_missing_parent_without_state_change',
  'import_accepts_valid_chain_and_next_insert_uses_new_unique_id',
  'import_preserves_custom_ids_and_counter_gaps_without_renumbering',
 ];
 for(const name of cases) assert.ok(testModule.includes('fn '+name+'('),'missing Rust test '+name);
 assert.match(testModule,/assert_eq!\(state\.export_authoritative_document\(\),before/);
 assert.match(testModule,/assert_eq!\(state\.undo\.len\(\),1\)/);
 assert.match(testModule,/assert_eq!\(state\.redo\.len\(\),1\)/);
});

test('standalone document bridge and optional native preview share matching crate roots and feature gates',()=>{
 const cargo=read('src-tauri/Cargo.toml'),root=read('src-tauri/src/document_bridge_main.rs'),bridge=read('src-tauri/src/bin/rw_kernel_document_bridge.rs'),main=read('src-tauri/src/main.rs'),graph=read('src-tauri/src/texture_graph.rs');
 assert.match(cargo,/autobins = false/);assert.match(cargo,/name = "RW_KERNEL_DOCUMENT_BRIDGE"\s*path = "src\/document_bridge_main.rs"/);
 assert.match(root,/mod editor_document;\s*mod render_scene_adapter;/);assert.match(bridge,/use crate::editor_document;/);
 assert.match(main,/#\[cfg\(all\(windows,feature="native-composition-wry"\)\)\]\s*let commands: fn\(tauri::ipc::Invoke<tauri::Wry>\) -> bool = commands!\(rw08_material_preview::/);
 assert.match(main,/#\[cfg\(not\(all\(windows,feature="native-composition-wry"\)\)\)\]\s*let commands: fn\(tauri::ipc::Invoke<tauri::Wry>\) -> bool = commands!\(\);/);
 assert.match(graph,/#\[cfg\(all\(windows,feature="native-composition-wry"\)\)\]\s*pub\(crate\) fn transient_graph_bundle/);
 assert.match(read('src-tauri/src/live_generator_runtime.rs'),/#\[cfg\(all\(windows,feature="native-composition-wry"\)\)\]\s*pub\(crate\) fn prepare_cached_graph_preview[^\n]*root:&std::path::Path,/);
 assert.doesNotMatch(read('engine/rw_texture_engine/src/authoring.rs'),/fn expand_spatial_draft\(/);
});

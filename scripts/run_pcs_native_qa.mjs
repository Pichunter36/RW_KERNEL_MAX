/** Native PCS evidence, no install, no Pilot session, no source stamp writes.
 * Same locked workspace and existing Cargo targets. Each run has a private
 * target directory to avoid mixing accepted RC358 and development artifacts. */
import {mkdirSync,mkdtempSync,openSync,closeSync,readFileSync,writeFileSync} from 'node:fs';
import {join,resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawnSync} from 'node:child_process';
import {checkSourceIdentity} from './verify_source_identity.mjs';
import {verifyPinnedCargoLock} from './verify_pinned_cargo_lock.mjs';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const logdir=join(root,'logs','pcs_native');
const suites=[
 ['expression core',['-p','rw_expression_core']],
 ['Construction regression',['-p','rw_kernel','--lib']],
 ['Generator native',['-p','rw_texture_engine']],
 ['Material native',['-p','rw_material_system']],
 ['Texture compiler native',['-p','rw_texture_compiler']],
 ['Generator Editor PCS',['-p','rw_kernel_max','--features','native-composition-wry','--bin','RW_KERNEL_MAX','pcs_generator_editor']],
 ['Material Host PCS',['-p','rw_kernel_max','--features','native-composition-wry','--bin','RW_KERNEL_MAX','pcs_material']],
];
export const requiredCheckpointTests = {
  "Construction regression": ["s197_four_body_producer_roles_preserve_exact_ranges_and_retessellation","s198_normal_ts_and_metric_height_reference"],
  "expression core": [
    "s180_ast_validation_and_evaluation_share_strict_shape",
    "s180_public_input_environment_cannot_bypass_quantity_domain"
  ],
  "Generator native": [
    "s181_make_local_current_freezes_all_components_without_changing_shared_source",
    "s181_every_extended_control_has_nondefault_numerical_oracle",
    "s182_expand_live_public_binding_and_observed_input_preserve_fallback_and_future_edits",
    "s182_expand_live_nested_binding_preserves_exact_leaf_and_future_parent_changes",
    "s182_expand_live_expression_preserves_ast_and_future_driver_edits",
    "expand_preserves_expression_ast_and_component_selectors",
    "s183_extract_incoming_uniform_edges_and_input_refs_remain_live_after_roundtrip",
    "s183_expand_direct_uniform_arithmetic_output_preserves_field_consumers_and_live_driver",
    "s183_independent_copy_in_same_document_clones_public_parameter_as_private",
    "s184_extract_spatial_cut_keeps_live_field_and_authored_fallback",
    "s184_extract_middle_of_graph_adds_diagnostic_preview_not_parent_output",
    "s184_shared_fallback_branch_is_captured_once_for_two_field_ports",
    "s184_seeded_external_fallback_is_not_silently_copied",
    "s184_nonconvex_spatial_cut_fails_without_parent_change",
    "s184_editable_scalar_field_math_has_independent_numeric_oracles",
    "s184_editable_scalar_field_math_rejects_undefined_real_domains",
    "s185_extract_converted_field_keeps_channel_and_inner_local",
    "s185_raw_uv_export_has_editable_diagnostic_and_roundtrip",
    "s185_raw_shape_and_physical_height_use_typed_preview",
    "s185_interface_rename_preserves_endpoint_and_old_revision",
    "s186_parent_export_survives_nested_extract_expand_and_remains_typed",
    "s186_parent_field_input_forwarding_preserves_live_outer_override_and_fallback",
    "s186_parent_interface_proof_rejects_changed_unused_export_and_fallback_capture",
    "artist_defaults_pass_existing_uniform_and_metric_validators",
    "builtin_catalog_report_admits_new_authoring_sources_only",
    "s187_public_port_namespace_preserves_maximum_declaration_id",
    "s187_generator_rename_parameter_preserves_expression_and_live_values",
    "extraction_proposes_without_parent_mutation_then_requires_exact_readback",
    "s188_bounded_expand_expression_default_reset_and_future_rejection",
    "s188_bounded_vector_expand_preserves_component_control_and_copy",
    "s188_value_descriptor_strict_scope_and_invalid_bounds",
    "s188_vector_and_channel_field_math_numeric_oracles",
    "s188_color_field_math_numeric_oracles",
    "s188_mask_field_math_numeric_oracles",
    "s188_whole_lattice_normalize_uses_global_extrema_and_constant_zero",
    "s189_field_stack_order_copy_and_dormant_cycle_rejection",
    "s189_outgoing_uniform_extract_expand_preserves_live_driver_and_expression",
    "s190_coordinate_transform_wrap_displace_numeric_oracle",
    "s190_masked_blend_and_tone_numeric_oracles",
    "s190_filter_boundary_and_resample_numeric_oracles",
    "s190_metric_height_normal_and_rnm_numeric_oracles",
    "s191_extract_captures_complete_upstream_retained_closure",
    "s191_uniform_vector_and_rgba_modules_keep_exact_live_export_and_preview",
    "f1_generator_broadcast_catalog_and_normal_edit",
    "f1_generator_broadcast_live_values_and_retained_local",
    "f1_generator_broadcast_arithmetic_module_cuts",
    "f1_generator_broadcast_exact_module_export",
    "f1_generator_broadcast_numeric_oracles",
    "f1_generator_pattern_noise_numeric_oracles",
    "s191_every_offered_spatial_operator_enters_ordinary_native_draft",
    "s191_all_retired_mask_primitives_match_editable_pcs_at_nondefault_metric_context"
  ],
  "Material native": [
    "s181_material_make_local_current_preserves_active_ir_and_shared_parameter",
    "material_authoring_metadata_matches_native_operations_and_local_sockets",
    "d27_sparse_bundle_and_receiver_defaults",
    "s187_material_rename_parameter_preserves_ir_and_live_values",
    "pcs_material_module_project_library_historical_exact_pin",
    "s192_presence_precedence_all_canonical_properties",
    "s192_absence_and_override_group_availability",
    "s192_sparse_bundle_set_operations_and_selection_budget",
    "s192_partial_receipt_never_exports_unread_fallback_or_effective_hash",
    "s193_exact_blend_endpoints_keep_selected_semantic_and_sparse_union",
    "s203_thin_sheet_closure_mixture_keeps_measures_and_identities"
  ],
  "Texture compiler native": ["f1_shared_prepared_artifact_bank_atomic_budget_and_conflict","s154_normalized_property_preparation_matrix","s170_physical_coat_ior_authored_owner_packet","s195_semantic_physical_bank_ufd_matrix","s195_fixed_root_reuse_and_owner_mapping_isolation","s195_batch_preflight_and_uniform_projection_parity"],
  "Generator Editor PCS": ["pcs_generator_editor_exact_preview_closure","pcs_generator_editor_s190_boundary_draft_roundtrip","pcs_generator_editor_module_field_input_and_fallback"],
  "Material Host PCS": ["pcs_material_f1_exact_revision_transaction_cache","pcs_material_library_project_module_transitive_exact_object_closure","pcs_material_f1_auxiliary_blend_selective_typed_roots","pcs_material_f1_physical_uniform_spatial_blends","pcs_material_f1_physical_rgb_independent_ranges","pcs_material_f1_physical_split_normalized_consumers","pcs_material_f1_explicit_ior_parameter_blend","pcs_material_f1_thin_film_ior_reference_blend","pcs_material_constant_source_admission_and_shared_lowering","pcs_material_s192_split_absence_retains_connection_and_restores_authority","pcs_material_s193_literal_blend_endpoints_skip_discarded_generator","pcs_material_s193_shared_physical_range_blend_preserves_typed_root","pcs_material_s194_physical_envelope_preserves_range_and_rejects_loss","pcs_material_s194_exact_source_plan_demand_for_images_and_generators","pcs_material_s196_ordinary_off_projection_preserves_authored_sources","pcs_material_s196_canonical_owner_completion_preview_scene_parity","pcs_material_s196_uniform_owner_projection_is_atomic","pcs_material_s197_staged_context_exact_demand_and_corner_uv","pcs_material_s198_staged_frame_corner_sign_and_missing","pcs_material_diagnostic_model_variants_and_isolation"]
};
// A suite exit code alone is not evidence that tests ran. Keep the report
// bound to the exact source stamp and account for every Cargo test target.
// This is evidence accounting, not an acceptance-matrix promotion or signature.
export function summarizePcsNativeLog(raw,expectedBuild,requiredTests={}){
 const lines=String(raw).split(/\r?\n/),build=lines[1]??'',errors=[],groups=[];
 const names=suites.map(([name])=>name);
 // Current locked workspace: unit/integration/doc targets. Additional targets are allowed.
 const minimumTargets=[3,1,7,4,3,1,1];let active=null,terminal=null;
 if(lines[0]!=='RW_KERNEL_MAX PCS native QA'||build!==expectedBuild)errors.push('SOURCE_STAMP_MISMATCH');
 const totals={passed:0,failed:0,ignored:0};
 const receipts=new Map();
 for(const line of lines.slice(2)){
  if(line.startsWith('[SUITE] ')){
   const name=line.slice(8);if(active||terminal||names[groups.length]!==name)errors.push('SUITE_ORDER_OR_DUPLICATE: '+name);
   active={name,passed:0,failed:0,ignored:0,targets:0,status:'incomplete'};groups.push(active);continue;
  }
  const receipt=line.match(/^test (\S+) \.\.\. (ok|FAILED|ignored)(?:$|,.*$)/);
  if(receipt&&active){const name=receipt[1].split('::').at(-1);const key=active.name+'\0'+name;const list=receipts.get(key)??[];list.push(receipt[2]);receipts.set(key,list);}
  const result=line.match(/^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;/);
  if(result){if(!active){errors.push('UNSCOPED_TEST_RESULT');continue;}
   for(const [i,key] of ['passed','failed','ignored'].entries()){const n=Number(result[i+2]);if(!Number.isSafeInteger(n))errors.push('INVALID_COUNT');active[key]+=n;totals[key]+=n;}
   active.targets++;if((result[1]==='ok')!==(Number(result[3])===0))errors.push('CONTRADICTORY_TEST_RESULT');continue;
  }
  if(line.startsWith('[PASS] PCS native suite commands completed;')||line==='[FAIL] PCS native QA incomplete'){
   if(terminal||active)errors.push('INCOMPLETE_OR_DUPLICATE_TERMINAL');terminal=line.startsWith('[PASS]')?'pass':'fail';continue;
  }
  if(line.startsWith('[PASS] ')||line.startsWith('[FAIL] ')){
   if(active&&(line==='[PASS] '+active.name||line.startsWith('[FAIL] '+active.name+': '))){active.status=line.startsWith('[PASS]')?'pass':'fail';if(active.status==='pass'&&(!active.passed||active.failed))errors.push('INVALID_PASS: '+active.name);active=null;}
   else errors.push('UNSCOPED_QA_STATUS: '+line);
  }
 }
 if(active||groups.length!==names.length||groups.some((g,i)=>g.name!==names[i]||g.status==='incomplete'||g.targets<minimumTargets[i]))errors.push('SUITES_INCOMPLETE');
 if(terminal!=='pass'||groups.some(g=>g.status!=='pass')||totals.failed)errors.push('NATIVE_GATE_NOT_PASSED');
 const required=[];
 for(const [group,tests] of Object.entries(requiredTests))for(const name of tests){const statuses=receipts.get(group+'\0'+name)??[];const passed=statuses.length===1&&statuses[0]==='ok';required.push({group,name,statuses,passed});if(!passed)errors.push('REQUIRED_NATIVE_TEST_NOT_PASSED: '+group+' / '+name);}
 return {required,schema:'rw.pcs.nativeQaSummary/1',build,expectedBuild,groups,totals,errors,passed:errors.length===0,scope:'Native test evidence only; not Windows/Pilot/GPU acceptance.'};
}
export function runPcsNativeQa({base=process.env.CARGO_TARGET_DIR,run=spawnSync,output=console.log}={}){
 if(!base)throw Error('PCS_QA_CARGO_TARGET_DIR_REQUIRED');
 mkdirSync(logdir,{recursive:true});
 const logfile=join(logdir,'NATIVE_QA.log');
 const identity=JSON.parse(readFileSync(join(root,'SOURCE_IDENTITY.json'),'utf8'));
 writeFileSync(logfile,`RW_KERNEL_MAX PCS native QA\n${identity.build}\n${new Date().toISOString()}\n`);
 const append=line=>{const fd=openSync(logfile,'a');try{writeFileSync(fd,line+'\n');}finally{closeSync(fd);}output(line);};
 const verify=phase=>{const errors=checkSourceIdentity(root,identity);if(errors.length)throw Error(errors.join('\n'));verifyPinnedCargoLock(root,phase);};
 let failed=false;
 try{
  verify('pcs-qa-before');
  const parent=join(resolve(base),'rw-pcs-native-qa');mkdirSync(parent,{recursive:true});
  const target=mkdtempSync(join(parent,'run-'));
  append('[QA] Fresh isolated Cargo target: '+target);
  const env={...process.env,CARGO_TARGET_DIR:target,CARGO_BUILD_BUILD_DIR:target,CARGO_INCREMENTAL:'0',CARGO_TERM_COLOR:'never'};
  const invoke=(exe,args)=>{const fd=openSync(logfile,'a');try{return run(exe,args,{cwd:root,env,stdio:['ignore',fd,fd],windowsHide:true});}finally{closeSync(fd);}};
  for(const exe of ['cargo','rustc']){const result=invoke(exe,['--version']);if(result.error||result.status!==0)throw Error(`${exe} unavailable: ${result.error?.message??result.status}`);}
  for(const [name,args] of suites){
   append('[SUITE] '+name);
   // Preserve suite failure while collecting all integration binaries, even
   // if a library test fails (R26 otherwise skipped the Material IR tests).
   const result=invoke('cargo',['test','--locked','--no-fail-fast','--profile','dev-fast','--target-dir',target,'--manifest-path',join(root,'Cargo.toml'),...args]);
   if(result.error||result.status!==0){append('[FAIL] '+name+': '+(result.error?.message??result.status??result.signal));failed=true;}else append('[PASS] '+name);
  }
  verify('pcs-qa-after');
  // Intentionally retain the private target for diagnosis; never delete the
  // normal PREPARE cache or user files. It is outside shipped source inventory.
 }catch(e){append('[FAIL] '+e.message);failed=true;}
 append(failed?'[FAIL] PCS native QA incomplete':'[PASS] PCS native suite commands completed; inspect test counts in log. NOT Windows/GPU acceptance.');
 append('Log: '+logfile);
 const summary=summarizePcsNativeLog(readFileSync(logfile,'utf8'),identity.build,requiredCheckpointTests);
 const summaryPath=join(logdir,'NATIVE_QA_SUMMARY.json');writeFileSync(summaryPath,JSON.stringify(summary,null,2)+'\n');
 output('Summary: '+summaryPath+' · '+summary.totals.passed+' PASS / '+summary.totals.failed+' FAIL / '+summary.totals.ignored+' IGNORED');
 for(const item of summary.errors)output('[FAIL] '+item);
 return !failed&&summary.passed;
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{if(!runPcsNativeQa())process.exitCode=1;}catch(e){console.error('[FAIL] '+e.message);process.exitCode=1;}
}

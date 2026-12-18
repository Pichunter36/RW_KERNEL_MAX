/** Current source gates. No historical QA route. */
import {spawnSync} from 'node:child_process';
import {resolve,dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const root=resolve(dirname(fileURLToPath(import.meta.url)),'..');
const checks=[
 {"label":"Current unified execution and owner projection","file":"s217_reintegration_qa.mjs","args":[],"dev":true},
 {
  "label": "source identity",
  "file": "verify_source_identity.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "Material diagnostic Cargo isolation",
  "file": "material_native_cargo_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "A1.5a private material execution layout and oracle",
  "file": "material_execution_poc_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "RC305 authored metric preview geometry",
  "file": "rc305_preview_sample_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TA.2e compiled scene runtime",
  "file": "ta2e_compiled_scene_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TA.2d source-only compiled Material Preview",
  "file": "ta2d_compiled_preview_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TA.2c compiled material packet and double click",
  "file": "ta2c_compiled_material_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TA.2a workspace picker and scene assignment",
  "file": "ta2a_workspace_assignment_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TA.1 workspace texture authoring",
  "file": "tx5b2b_published_preview_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.5B.2a typed preview",
  "file": "tx5b2_typed_preview_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.5B.1 artifact FFI",
  "file": "tx5b_artifact_ffi_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.5A artifact staging",
  "file": "tx5a_artifact_staging_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.4D compiler service identity oracle",
  "file": "tx4d_compiler_service_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.4C CAS independent filesystem protocol",
  "file": "tx4c_cas_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.4B DDS DX10 wire fixture audit",
  "file": "tx4b_dds_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.4A canonical artifact key fixture and version parity",
  "file": "tx4a_compiled_texture_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "TX.1A/B typed registry, carrier and upload layout",
  "file": "tx1_typed_texture_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "MAT-1H native Beauty six map source and portable QA",
  "file": "mat139_native_base_color_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "MAT-1A generated material catalog parity",
  "file": "generate_material_catalog.mjs",
  "args": [
   "--check"
  ],
  "dev": true
 },
 {
  "label": "VIEW-0A native viewer window source contract",
  "file": "view0a_native_window_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "WINDOWS-1 detached Viewport / Render Settings source contract",
  "file": "windows1_detached_settings_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VIEW-0B2 GPU SDR capture native ABI and Viewer integration",
  "file": "view0b2_gpu_capture_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VIEW-0B2 Rust crate module path and sized buffer S80",
  "file": "view0b2_rust_module_path_s80_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VIEW-0C A/B compare, pan/zoom and context delete",
  "file": "view0c_compare_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VIEW-0D1 true HDR ROI EXR and SDR scopes",
  "file": "view0d1_hdr_roi_scopes_s83_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VIEW-0D2 full scene-linear HDR EXR and D3D12 readback repair",
  "file": "view0d2_hdr_full_s84_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F85 HDR full viewer preview, toolbar grouping, EXR-safe deletion",
  "file": "view0d2_hdr_preview_s85_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VIEW-0D3 separated HDR RAW and post-RELAX BEAUTY",
  "file": "view0d3_hdr_raw_beauty_s86_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VIEW-0E HDR/SDR A-B, common EV and native-extent compare",
  "file": "view0e_hdr_ab_s87_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "INT-2 physical Adaptive Primary-Ray AA TEST / QA164 source gates",
  "file": "int2_adaptive_primary_s89_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "Interactive REBLUR R-1 and separated reconstruction/AA S20F90",
  "file": "interactive_reblur_s90_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F91 compositor C2187/C2059 MSVC source-extracted syntax guard",
  "file": "s20f91_msvc_compose_syntax_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F92 Windows-reported Interactive REBLUR/RELAX routing fix",
  "file": "s20f92_interactive_rt_runtime_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "INT-1 RT native HDR -> NVIDIA DLAA via Streamline S20F93",
  "file": "rt_int1_dlaa_s93_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F94 accepted NVIDIA DLAA & motion-gated TEST / Progressive SPP",
  "file": "rt_dlaa_accept_s94_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F95 DLAA jitter+motion + authoritative Progressive receipt",
  "file": "dlaa_input_prog_spp_s95_source_qa.mjs",
  "args": ["--source-only"],
  "dev": false
 },
 {
  "label": "S20F99 AA-2 permanent physical Primary-Ray AA + hidden TEST buttons",
  "file": "primary_ray_s99_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RR-1A NVIDIA Streamline plugin/cache and accepted AA UI",
  "file": "rr1a_s106_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RR-1B coherent GPU primary-hit guides, isolated opt-in pass",
  "file": "rr1b_s107_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RR-1D live low-res DXR to native RR output opt-in source gate",
  "file": "rr1d_s109_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RR-1E pilot QA175 switching and AA gating source gate",
  "file": "rr1e_s110_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F117 RR edge / debug buffer wiring",
  "file": "rr_s117_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F118 bounded RR guide binding and fenced validity census",
  "file": "rr_s118_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F119 RR row-vector camera packet",
  "file": "rr_s119_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F120 RR temporal capture",
  "file": "rr_s120_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F122 adaptive perspective and RT profile UI",
  "file": "rr_s122_projection_ui_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F123 exclusive Final Render job",
  "file": "final_s123_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RR-1F pilot startup env/lane fail-closed source gate",
  "file": "rr1f_s111_pilot_startup_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "VSM-01 sun hover modes and toolbar consolidation",
  "file": "viewport_sun_modes_s82_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F76 Rust Tauri command macro and HWND Send guard",
  "file": "view0b_rust_compile_boundary_s76_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F77 Viewer UI ESM import/export and SVG boot gate",
  "file": "view0b_ui_module_link_s77_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F74 Tauri generated-schema integrity",
  "file": "view0a_generated_schema_identity_s74_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "Pilot publication policy (no-write)",
  "file": "write_pilot_policy.mjs",
  "args": [
   "--check"
  ],
  "dev": true
 },
 {
  "label": "runtime build identity",
  "file": "generate_runtime_build_identity.mjs",
  "args": [
   "--check"
  ],
  "dev": true
 },
 {
  "label": "Cargo workspace lock",
  "file": "verify_workspace_lock.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "Cargo.lock exact SHA-256 pin",
  "file": "verify_pinned_cargo_lock.mjs",
  "args": [
   "--phase=preflight"
  ],
  "dev": true
 },
 {
  "label": "Rust numeric literals (engine/SDK/Tauri)",
  "file": "verify_rust_numeric_literals.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "Rust delimiter integrity",
  "file": "verify_rust_delimiters.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "Rust comma-chained let declaration guard (S20F65)",
  "file": "verify_rust_let_bindings.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "Windows batch labels and CRLF",
  "file": "verify_batch_entrypoints.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "S20F66 BPO single-pass native build source gate",
  "file": "bpo_build_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F67 DEV build fast/release route contract",
  "file": "bpo_dev_mode_source_qa.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "generated primitive registry",
  "file": "generate_primitive_registry.mjs",
  "args": [
   "--check"
  ],
  "dev": true
 },
 {
  "label": "CSS bundle parity",
  "file": "build_stylesheet.mjs",
  "args": [
   "--check"
  ],
  "dev": true
 },
 {
  "label": "renderer-neutral SDK",
  "file": "verify_rw_render_sdk_08.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "UI / script ESM syntax",
  "file": "verify_ui_syntax.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "NRD vendor smoke C++ lexical integrity",
  "file": "verify_rt_vendor_smoke_cpp.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT5-B3 transient clearcoat compatibility",
  "file": "verify_rt5b3_clearcoat_compat.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "live integration tests",
  "file": "run_smoke_js_tests.mjs",
  "args": [
   "--full"
  ],
  "dev": true
 },
 {
  "label": "S20F_0B memory telemetry source QA",
  "file": "s20f0b_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F_1 GPU resource lifetime source QA",
  "file": "s20f1_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F_2A conditional GPU validation source QA",
  "file": "s20f2_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT_DATA_0A GPU-only Render Data source QA",
  "file": "rt_data0a_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT_INTERACTIVE_0A-HF1 quality preset regression QA",
  "file": "rt_interactive0a_hf1_quality_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT_INTERACTIVE_0B object motion source QA",
  "file": "rt_interactive0b_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT_UI_1 GPU profile transport and shared-lighting source QA",
  "file": "rt_ui1_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT_UI_2 contextual controls and stable-pixel source QA",
  "file": "rt_ui2_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT_UI_3 profile visibility CSS and interactivity QA",
  "file": "rt_ui3_visibility_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "RT_INTERACTIVE_0D motion 2.5D metric source QA",
  "file": "rt_interactive0d_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F69 PFC2D managed scene HDR ROI routing gate",
  "file": "rt_progressive_foundation_pfc2d_managed_capture_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F70 PFC-3 Studio/Other reconstruction source gate",
  "file": "rt_progressive_foundation_pfc3_source_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F71 Progressive closure production guard",
  "file": "rt_progressive_closure_s71_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "S20F72 Progressive QA158/REBLUR/Spatial stabilization source gate",
  "file": "rt_progressive_stabilization_s72_qa.mjs",
  "args": [],
  "dev": false
 },
 {
  "label": "clean-source documentation and QA reference layout",
  "file": "verify_doc_layout.mjs",
  "args": [],
  "dev": true
 },
 {
  "label": "Native BodyRecord fields",
  "file": "verify_rust_body_record_fields.mjs",
  "args": [],
  "dev": false
 }
];
const mode=process.argv.includes('--fast')?'fast':'full';
if(process.argv.slice(2).some(x=>!['--fast','--full'].includes(x)))throw Error('UNKNOWN_PREFLIGHT_MODE');
const integrationFiles=new Set(["s217_reintegration_qa.mjs","verify_source_identity.mjs", "generate_material_catalog.mjs", "generate_runtime_build_identity.mjs", "verify_workspace_lock.mjs", "verify_pinned_cargo_lock.mjs", "verify_rust_numeric_literals.mjs", "verify_rust_delimiters.mjs", "verify_rust_let_bindings.mjs", "verify_batch_entrypoints.mjs", "generate_primitive_registry.mjs", "verify_rw_render_sdk_08.mjs", "verify_ui_syntax.mjs", "verify_rt5b3_clearcoat_compat.mjs", "verify_rt_vendor_smoke_cpp.mjs", "verify_doc_layout.mjs", "verify_rust_body_record_fields.mjs", "write_pilot_policy.mjs", "bpo_build_source_qa.mjs", "bpo_dev_mode_source_qa.mjs", "build_stylesheet.mjs", "run_smoke_js_tests.mjs"]);
const selected=checks.filter(x=>mode==='full'||integrationFiles.has(x.file));
for(const {label,file,args:defaults} of selected){
 const args=file==='s217_reintegration_qa.mjs'?(mode==='full'?['--full']:[]):file==='run_smoke_js_tests.mjs'?[mode==='fast'?'--dev':'--full']:file==='verify_ui_syntax.mjs'&&mode==='fast'&&process.env.RW_BD_INCREMENTAL==='1'?['--cache']:defaults;
 console.log('[PRECHECK] '+label);
 const result=spawnSync(process.execPath,[resolve(root,'scripts',file),...args],{cwd:root,stdio:'inherit'});
 if(result.error||result.status!==0){console.error('[FAIL] SOURCE_PREFLIGHT: '+file);process.exit(1);}
}
console.log(`[PASS] RW_KERNEL_MAX production ${mode} preflight: ${selected.length}/${selected.length}`);

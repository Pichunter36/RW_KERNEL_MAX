# II-A.01 — Capability & Adapter Census (current debt ledger)

**Source build:** `0.7.0-dev.17/R8-RC358-S236_103` · DEV_103 · S236 · F1 authoring preparation scope. DEV_89 targeted engineering/GPU checkpoint PASS; DEV_90 ordinary installation confirmed by owner report. D1–D27, SDK, public ABI, authored formats, Cargo.lock and 110 formal cases unchanged (5 confirmed / 105 NOT_RUN).

Current physical composition: explicit Thin Film IOR range Blend is target-neutral CPU/UMP/Inspector only; reversed HDR endpoints use the existing private RGB endpoint rebase when common affine loses precision. Ordinary target admission and scalar precision guards unchanged.

## 1. Слои и результаты

| Слой | Подтверждённое состояние | Не означает |
|---|---|---|
| 41 canonical properties | Rust `surface_profile::PROPERTIES`, hard domains, pinned defaults, OpenPBR 1.1.2 NodeDef, generated JS descriptors; 9 групп | Полная физическая реализация |
| 21 canonical normalized U/F/D preparation | `smart_bundle::sampled_capability`, 17 named graph ports + 4 legacy canonical ports | Поддержку каждого пространственного source на GPU |
| Indexed staging ABI 0x00020002 | 43 записи; 25 Fixed (23 canonical + 2 aux), 24 Dynamic (23 canonical + 1 aux); 4 Context | Target admission |
| Ordinary spatial admission | 15 canonical + 2 aux; NormalTS только F, остальные F/D с ограничениями | Любой scene/profile, GPU pixel PASS |
| Physical Range | 7 полей: 3 ordinary bounded carriers, 4 reference-only; 4 Uniform-pair spatial blend candidates | Spatial medium или production EDF |
| RAW107 | Ограниченный Uniform optical subset с точными atomic masks; не общий материал | Паритет Preview/BEAUTY/RT/FINAL |

### Как читать строки

`normalizedSocket` — тип, а не разрешение rate; `normalizedPreparation` — допустимый маршрут. `fixedRole`/`vmResultKind` описывают staging, `ordinarySpatial` — узкое target fence, `shaderRead` — наличие непосредственного indexed consumer в source (не исключает другие geometric/optical consumption). `physicalRange` отдельно; авторитет `PhysicalField`, `PhysicalRange`, `Entry::map_physical_range`. `referenceUi` — upstream метаданные, не hard range. `receiverDefault` — resolved default, не значение, которое нужно сохранить в sparse authored Surface. `targetNotes` — область кандидата, не гарантия вызова. Все 43 `FINAL` — NOT_SEPARATELY_QUALIFIED; ни одного нового `user_confirmed` в 110 acceptance cases. Aux 41/42 — только execution records, не два дополнительных свойства OpenPBR и не полный набор шести Smart Bundle auxiliaries.

## 2. Producer → consumer map

| Boundary | Producer / source | Consumer / validation |
|---|---|---|
| Generator `rw.texture.recipe/0.4` | `ui/texture_graph/generator_authoring.js`, `composite_interface.js`; engine `rw_texture_engine`; exact module revisions | `rw_material_system/src/generator_sources.rs`, `material_graph.rs::generator_field_port`, material composition Host exact closure. Field + projection kind explicit; no silent latest. |
| Material `rw.scene.materialComposition/4` | `ui/material_composition.js`, generated `artist_semantic_rules.generated.js`; PCS controls | `rw_material_system/src/material_graph.rs`, `material_graph/pcs_candidate.rs`; resolvedGraph/1 internal only. Typed edge and occupied target validation. |
| Surface `rw.pbr.surface/2` | sparse authored properties/groupModes + explicit Bundle/PCS inputs | `smart_bundle.rs::authored_inputs`, `resolve_surface`; `material_definition.rs::validate_row`, `hydrate_appearance`, `sparse_appearance`. Defaults receiver-owned. |
| Resolver → Material IR | `smart_bundle::Entry` sealed roots, `material_ir` planner / root_route | `property_pipeline.rs::prepare_surface_with_physical_ranges`, `PreparedSurface::from_resolved`; exact semantic/quantity/type/rate; no separate persisted material DTO. |
| UMP / prepared resources | `rw_texture_compiler/src/authoring_graph.rs::prepare_property_resources_impl`; `fixed_material.rs`, `physical_material.rs`, `material_ir/renderer_poc.rs` | `IndexedPropertyTable::new`, `validate_resource_bank`, `validate_projection`; `CompiledMaterialPacket`; actual image role, program span/result, owner count and budget. |
| Host scene owner ingress | `src-tauri/src/material_composition_host.rs` → `material_workspace_compiled.rs::complete_indexed_owners` → common UMP `owner_preparation.rs::complete_owner_table` (S222 integrated; owner PASS); preview `rw08_material_preview.rs` | C++ `contracts/texture/rw_compiled_material_packet_v1.h::HostIngress`, `admit`; `runtime/dcomp/rw_owned_compiled_material.h`; exact packet indices, no fallback on malformed bound row. |
| Native shading | `backends/shared/rw_property_index_table.h`, `rw_property_index_read.hlsli` | primary `d3d12_raster/raster.hlsl`, reflection `rw_beauty_reflection_maps.hlsli`, DXR `rt_beauty/rw_rt_material_maps.hlsli` + `rt3c2_pathtrace.hlsl`; raw optical policy separately `runtime/dcomp/rw_optical_scene_policy.h`. |

### Key exceptions, verified against source

- 8 staging-only canonical F/D lanes: 9 transmission_weight, 16 subsurface_weight, 27 fuzz_weight, 28 fuzz_color, 29 fuzz_roughness, 31 emission_color, 32 thin_film_weight, 35 geometry_opacity. Ordinary compiler checks `target_spatial` before allocating; C++ ingress rejects F/D outside mask; do not extend mask until corresponding physical semantics pass.
- `specular_weight` hard domain nonnegative; ordinary U/F/D [0,1]. Normalized scalar carrier or explicit physical R32Float (Physical mip; exact channel/factor/bias); Dynamic physical uses OP_AFFINE 11 / scalar kind 1.
- `specular_ior` and `coat_ior` hard positive, ordinary [1,3], physical R32Float and separate terminal OP_PHYSICAL_IOR 12, kinds 5 and 4 respectively. Generic normalized sockets not permitted; `specular_ior` Medium classification exception only for explicit physical Range surface execution. Inactive coat IOR is not ordinary active gate. RAW107 requires Uniform IOR and restricted context.
- `emission_luminance` hard nonnegative cd/m²; ordinary indexed `legacy_sources` + C++ `target_emission_admitted` require Uniform zero. Canonical emission_color is HDR linear RGB; normalized sampling subset does not make it legacy emission. Physical EDF S173–177 is CPU reference, exact U/F/D paired samples, no production GPU light transport. Thin film thickness/IOR also reference-only physical Range.
- 37 base normal Context; 39 coat normal Context if active. 38/40 tangents can be explicit world Uniform or Context for ordinary opaque; HLSL projects tangent into shading frame. RAW107 full optics requires base and active coat Context, not explicit tangents, no F/D optics. `project_raw107` rejects nonzero fuzz_weight, emission_luminance and specular anisotropy; active subsurface/dispersion/scatter/film are **restricted** candidates, not absent. Coating in RAW107 has narrow mask and neutral color/roughness/anisotropy/darkening requirements. Thin-walled is Uniform Bool. Coverage-only mask is separate. All constraints in `property_transport::admit_raw107` and C++ decode remain authoritative.
- NormalTS auxiliary: neutral U [0,0,1], F Rgba8Unorm XYZ or Bc5Unorm XY; no Dynamic program kind. Base/coat world directions are not normal maps. Legacy emission auxiliary is unitless RGB; no automatic migration to luminance.
- Uniform rows may be serializable but active non-neutral lobes must pass `material_definition::project_simple` or `project_raw107`; direct staging does not authorize the scene. Roughness ordinary floor 0.04 is a target policy, not hard descriptor domain. Reduced packet view excludes coat group and legacy emission by explicit mask, not a second material. GPU numeric parity per target still open.

## 3. Adapter register — removal conditions (do not delete now)

| ID | Adapter / exact implementation and production call sites | Class / reason | Replacement & removal gate | Regression evidence / next |
|---|---|---|---|---|
| AD01 | `property_index_table.rs::LEGACY_LANES`, `legacy_sources`, `validate_projection`; compiler `authoring_graph.rs` + `tests/support/native_material_integration.rs` | Temporary six-slot projection, compatibility for existing target consumers | Canonical indexed owner row direct resource binding; remove only II-A.07 after all affected owner/slot paths proven | `legacy_projection_distinguishes_unbound_and_unsupported`, `exact_projection_and_image_rebase`, compiled packet QA; mixed owners and no stale slot |
| AD02 | `material_graph.rs::MATERIAL_PORTS`, `ui/material_composition.js::SLOT_IDS`, `authoring_graph.rs::SURFACE_LANES`, `material_fields.rs::material_lane_settings`; `fixed_material.rs`, `execution_poc.rs`, `material_workspace_compiled.rs` | Compatibility graph sinks, V8 slots and old field role transport; aux semantic names differ | II-A.07 canonical property roots/typed carriers, keep explicit aux adapter until II-B.09 physical EDF | `RW_TX_PROPERTY_BINDING_PARITY`, exact root identity; no loss on save/reopen, mixed F/D, NormalTS, legacy emission distinction |
| AD03 | `engine/rw_texture_compiler/src/owner_preparation.rs::complete_owner_table`; Host `material_workspace_compiled.rs::complete_indexed_owners` delegates; callers `material_composition_host.rs`, `rw08_material_preview.rs` | INTEGRATED_BASELINE_QA_PASS: old Host row-building body removed from source, packet assembly/validation wrapper retained | II-A.06/.07/CLOS-I3: all rows and source precedence in common preparation; keep wrapper only as consumer/lifetime boundary | `s222_owner_preparation*` (U/F/D, exact existing rows, Arc reuse, absent, optical, OFF and owner count), existing Host tests and real scene/Preview parity; Windows S222 Rust 3/3 + integration PASS; end-to-end owner parity open |
| AD04 | `rw_compiled_material_packet_v1.h::HostIngress`; `rw_owned_compiled_material.h`, `rw08_viewport_host.cpp` | Temporary indexed→six slot normalization plus mandatory validation | II-A.07 native canonical-only ingress; preserve validation, lifetime, budget | `rw_rc305_preview_sample_portable.cpp` canonical/mixed/reject fixtures; hardware owner/fence parity |
| AD05 | `rw_owned_compiled_material.h` / `rw_property_index_table.h::reduced_exclusions`, `select_resources`, `project_resources` | Active target resource projection; not authoring authority | Retain resource projection as implementation strategy; remove V8 duplication II-A.07; explicit target semantics at II-C.01 | portable exact remap, neutral exclusions, no new exclusion without contract |
| AD06 | Regional V2/V3: `runtime/dcomp/rw_owned_regional_material.h`, `rw_gpu_dcomp_session_v1.h`/`.cpp`; `adapters/raster_dcomp/rw08_viewport_host_abi.h`/`.cpp`; `d3d12_raster/rw_raster_backend_abi.h`, `raster_d3d12.cpp`, `rt_beauty/rw_rt_regional_surfaces.h` | Active regional ABI; V3 carries optical rows, V2 scene view; not duplicate authoring models | II-B.09 unify shading carrier, II-C.03/06 regional interchange and retire old ABI only versioned with consumer proof | regional smoke/owner remap, topology and optical mask tests; no ABI redefinition |
| AD07 | `property_transport.rs::authored_bundle` accepts /1; `ui/material_optical_profile.js::OPTICAL_PROFILE_CONTRACT`; `opticalProfile` in `rw_pilot_session.rs`, `material_composition_host.rs`, `rw08_material_preview.rs`, `project_library.rs`, `live_generator_runtime.rs`; UI hydration/preview | Active temporary legacy engineering ingress, not canonical storage | II-B.09/C.06 explicit /2 authoring cutover, no silent migration; reject old files or explicit supported import | `authored_optical_profile_exact_and_neutral`, `sparse_roundtrip_removes_derived_fields`; validate/save/restore and target parity |
| AD08 | `material_definition.rs::project_simple`, `catalog_carriers`, `hydrate_row`, `sparse_appearance`; host `material_workspace_compiled.rs`, `material_composition_host.rs`; UI `material_definition.js::projectSurface/canonicalCarrier` | Derived compatibility view, not second persisted Surface | II-A.07 remove duplicate projections once all owners canonical; II-C.06 audit builtin/system resources | `source_selects_target_not_presence`, `canonical_opaque_base_specular_parameters_keep_simple_projection`, builtin catalog 44, exact save/load |
| AD09 | `rw_opaque_base_specular.hlsli::rwLegacyBaseSpec`; `raster.hlsl`, `raster_post.hlsl`, `rt3c2_pathtrace.hlsl`, `rw_rt_material_maps.hlsli` | Active old shading defaults for absent rows; bound invalid rows must fail | II-B.09 full native semantic cutover; keep only valid unbound policy until replaced | ordinary/mixed row parity, pixel and reflection evidence, no silent fallback |
| AD10 | `property_transport.rs::admit_raw107`, `smart_bundle.rs::project_raw107`; `rw_optical_scene_policy.h::indexed_row/indexed_scope/decode` | Active restricted optical path; atomic masks and Uniform fence | II-B.05–09 full coverage/media/optics + unified physical Mix/Layer; explicit new ABI if required | existing glass/SSS/film/dispersion native fixtures, MG02S; mixed/coverage/closed-shell tests |
| AD11 | `ui/material_editor/components/optical_profile_editor.js` delegates to smart_surface_editor; former literal `Initialize Surface` absent in scanned engine/Host/UI source | Old separate editor action removed; wrapper remains | II-C.05/06 verify all UI call sites before removing wrapper; do not revive action | `rw_smart_bundle.test.mjs` native registry UI test; owner workflow |
| AD12 | `rw.pbr.opticalProfile/1` literal in `property_transport.rs` tests / internal historical fixture, not accepted as authoring contract by `authored_bundle` | Test-only old mask evidence | Retain tests until II-B.09 replacement numerically proved, then rewrite fixtures against canonical wire | explicit /1 and /2 negative/positive tests; never reintroduce legacy reader |

## 3a. Current S236 debt status — обязательный накопительный учёт

Не новая capability authority и не отдельная дорожная карта. S223 integration PASS, S224 VM_ONLY predeploy PASS and source cutover; linked integration PASS (S224). Следующие этапы должны последовательно закрывать архитектурные долги, а не обходить их добавлением новых возможностей. Каждую строку закрывать по реальным callers, replacement evidence и указанным CLOS gates. Не считать общий ABI или общую математику доказательством всех target paths.

| ID | Активен / перенесён / временно / удалён | Причина сохранения и проверка для окончательного удаления |
|---|---|---|
| AD01 | ACTIVE_TEMPORARY, 6 слотов; S227A admission separated, canonical reduced projection; S228 canonical resource admission; S229 native semantic source policy; S230 neutral GPU compatibility Fixed/VM rows for bound owners; S231 canonical sample mapping without V8 fallback; S232 sparse snapshot retains only unbound legacy rows; S233 Host U/F/D appearance from one admitted table, compatibility Uniform array lazy | Indexed owner direct binding в каждом target, exact mixed U/F/D + no stale slot; CLOS-1/4/6/7. |
| AD02 | ACTIVE_TEMPORARY | Legacy graph sinks/aux names: canonical roots, save/reopen, mask + NormalTS/EDF distinction; CLOS-1/4/6/7. |
| AD03 | INTEGRATED_BASELINE_QA_PASS | Host row-building body removed from S222 source; UMP implementation integrated; owner Rust 3/3 and integration PASS; wrapper and post-merge invocation retained as consumer orchestration. AD03 is not fully retired. Three compiler tests PASS; remaining Host packet validation and real Preview/scene/owner parity; CLOS-1/4/6/7. |
| AD04 | ACTIVE_TEMPORARY; S227A one native projection for ingress/validation/reduced view; S228 canonical Rust Fixed liveness; S229 unified native mixed/canonical admission; S230 common GPU binding view; S231 mapped rows derived from canonical bank; S232 full/reduced View derives bound rows from indexed bank; S233 producer appearance no longer reads independent V8 mask | Native six-slot normalization still needed at renderer boundary; exact canonical ingress, invalid owner/resource bank negative, fence/lifetime parity; CLOS-1/4/6/7. |
| AD05 | ACTIVE_NECESSARY + transitional V8 | S228/S229 remove bound-owner V8 liveness authority in Rust/native admission; S230 removes active V8 GPU bindings for bound owners while retaining checked Host projection; S232 removes retained bound-owner snapshot rows/slots, keeps checked ABI View. S233 retains checked dense merge/FFI transport; target resource projection itself is useful; remove V8 duplication only after canonical resources/exclusions exact, preserve admission; CLOS-1/6/7. |
| AD06 | ACTIVE_TEMPORARY | S234 qualified multi-body primitive semantic targets reach existing RegionalScenePlan; S235 private per-instance demanded context shares existing GAS bank and EDF CPU sampler; Regional V2/V3 carriers remain; S236 WB3 unified UMP texture/GAS resource preparation, private canonical packet and scene-bound native staging, opt-in DXR hit and D3D12 binding candidate, independent CPU frames WIP; arbitrary GAS GPU admission fenced; exact owner/MAS/GAS/SC AOV, regional/optical parity, explicit versioned ABI review; CLOS-3/4/6/7. |
| AD07 | ACTIVE_TEMPORARY | Legacy Surface /1 ingress, explicit /2 authoring cutover, no silent migration, save/reopen and targets; CLOS-3/6/7. |
| AD08 | ACTIVE_TEMPORARY | Simple Material derived projection; replace compatibility consumers, catalog/default neutral/roundtrip/owner parity; CLOS-1/2/6/7. |
| AD09 | ACTIVE_TEMPORARY | Legacy shading defaults/formula; common canonical Eval/Sample/PDF and actual target AOV, unbound vs invalid; CLOS-1/2/6/7. |
| AD10 | ACTIVE_RESTRICTED | RAW107 optics; current restriction is deliberate, integrate transport ordering, event/medium/coverage, all admitted target parity; CLOS-3/5/6/7. |
| AD11 | ACTIVE_UI_WRAPPER | Initialize Surface action previously removed; wrapper remains; UI caller audit/manual authoring proof before removal. |
| AD12 | QA_ONLY | Historical fixtures preserved as independent tests, not production admission. |

**Owner-approved stop boundary (2026-12-15):** S226–S233 GPU/property/owner authority consolidation slice within CLOS-I3 is integration-confirmed. G01/G02/G03 integrated. AD01/04/05 reduced, not fully retired. No additional isolated optimization of temporary six-slot compatibility carriers. Keep existing checked dense merge/FFI and Regional V2/V3 carriers until corresponding semantic consumers are replaced; final removal remains II-A.07 / II-B.09 / II-C.06 / CLOS-I7. Preserve exact projection, source admission and fail-closed behavior; full CLOS-I3 acceptance still OPEN.

**Current delivery boundary:** One native prepared-artifact insertion authority now serves Fixed UMP, VM rebasing, direct Workspace preview and Host scene merge: exact compile key plus descriptor/payload equality, stable ordinals, unique insertion cost and atomic aggregate tight/copy budgets. Existing Fixed indices and all target/packet admission remain. Workspace mapping and structural receipt admission are shared with persisted binding validation; direct/preview and all assigned scene owners preflight repeat, transform, strength and shared mapping before first resource read; malformed receipt metadata rejects without acquisition. Unassigned sources remain deferred. Unbound canonical owner completion rejects competing Uniform/Fixed/Dynamic compatibility sources. Source authorization remains separate from artifact equality; conservative compile-work budgets remain. No new public wire or renderer changes.  F1 selective auxiliary routing and dimensional composition (CPU independent RGB, explicit range + normalized source); F1–F6 owner-approved grouping in MASTER_PLAN §13.1. AD01/04/05 and V2/V3 remain until replacement evidence; actual FINAL secondary and live Pilot remain open. No new adapter retirement.

### GPU reconciliation — source unified, linked S226 PASS (not additional AD groups)

| Component | Canonical route | State / required proof |
|---|---|---|
| G01 Property Index Reader | `shared/rw_property_index_read.hlsli` (original R2; all 3 targets) | Duplicate removed in S226; linked 8/8 and 21 exact BMP PASS. Mixed U/F/D, invalid ingress and remaining CLOS-4/6/7 full qualification open. |
| G02 Dynamic VM | `d3d12_raster/material_execution/rw_material_execution_dynamic.hlsli` | S224/S225 linked baseline; malformed W=0, recursive diagnostics remain open. |
| G03 Normal Frame | `d3d12_raster/rw_material_normal_frame.hlsli` | S223 linked baseline; independent base+coat and full NormalTS/geometry AOV open. |

No rejected shader workaround restored. Different integrator strategies are permitted, independent physical authority is not. S235 is the integration-confirmed rollback for S236. Do not claim full hardware qualification from bounded smoke.

**Counts:** 9 active AD groups + AD03 integrated with wrapper + AD11 UI + AD12 QA. Separately 6 legacy slots and 0 duplicate implementations among G01–G03 in S226 source. No additional fully qualified AD retirement. Preserve independent QA and all required replacement evidence.

### Native descriptor source contract

| Sites in S225 | Source repair in S226 |
|---|---|
| Material common (3) | CPU-only IBL/shadow source heap; shader-visible targets only |
| Post/HDR (5) | CPU-only SRV staging; active ranges published to separate visible target tables |
| RT compose/reconstruction (3) | CPU-only SRV mirror; derived tables copied from legal source |
| Material QA (1) | CPU-only descriptor construction and full table publication |

All 12 original sites addressed in source; S226 integrated smoke PASS. Comprehensive Windows D3D12 validation and lifetime/performance remain open. Existing #989/#1477/#1328 warnings not claimed fixed.

## 4. Remaining work routed by meaning, not by ordinal

| Work | Property ordinals | Owner stage |
|---|---|---|
| Transport completion, exact carriers, fixed/dynamic bank and fail-closed validation (all 43) | 0–42; 8 staging-only spatial, 4 physical reference-only | II-A.04/.05/.06/.07; no premature admission |
| Base/coat direction frame and NormalTS | 37–41, 7/24 | II-B.03 |
| Opaque BSDF / bounded base and coat | 0–8, 21–26 | II-B.04 |
| Coverage and ray traversal | 35 | II-B.05 |
| Transmission/homogeneous/structural | 9–13,36 | II-B.06 |
| SSS/fuzz/dispersion/film | 14–20,27–29,32–34 | II-B.07 |
| Physical emission and legacy separation | 30–31,42 | II-B.08/.09 |
| Preview/BEAUTY/RT/FINAL parity, reduced views, GPU limits | All 43 | II-C.01/.02; FINAL production VI |

No new approximation or numeric threshold proposed. `O01/O02`, `B13`, `R05` mapped in Master Plan remain open as parent cases until their full criteria pass. Source evidence can move the workflow to II-A.02; hardware gates not waived.

## 5. Existing executable evidence paths (not newly claimed runs)

- Native Rust `surface_profile`/`smart_bundle` (`s158_canonical_uniform_bundle_all_properties_and_sparse_resolution`, rate/physical candidate tests), `property_pipeline::all_defaults_and_contexts_are_typed`: all 41 typed U + Context/default and explicit physical type/range validation.
- Native indexed tests `context_target_admission_is_not_staging_admission`, `opaque_world_tangents_are_independent_but_normals_remain_context`, `coat_ior_target_bounds_and_spatial_roughness`, `s160_specular_weight_spatial_and_uniform_domain`, `s173_physical_emission_cannot_fall_into_legacy_projection`, `s171_physical_ior_requires_exact_terminal_kind_and_bounds`; `compiled_material_packet` tests. Exact per-test Windows results not supplied.
- C++ `tests/native/rw_property_index_table_portable.cpp`, `backends/d3d12_raster/tests/rw_rc305_preview_sample_portable.cpp` — staging/ordinary/optical policy, resources, malformed ingress, mixed rows. No actual GPU proof from portable tests.
- S173–177 references remain preserved: `physical_reference.rs`, `photometric_emitters.rs`, `texture_compiler_service` nine paired U/F/D cases. These are future II-B.08 proof inputs.
- S179 new JS census: reproducibility, cross-language kinds/role/target spatial mask, native vs generated UI defaults/descriptors/ports, pin hash; negative policy expectations for staging-only, Context, normal and physical emission. This is a source audit, not a new native implementation or proof of arbitrary F/D data execution.

# 09 — SOURCE TRACE & CHANGE BOUNDARY 5.0

## 1. Evidence

Source baseline RC356 `19c87e863e74c37288a3ba1b51d450829202dd246d1e51fc4667037d6f3c8e0d`. Source files below inspected in baseline archive; inventory counts in registers come from 4.0 source audit RC355-HF1, whose provenance is preserved. This revision is documentation, no executable edits or native qualification. S13 user-reported viewport/assignment errors justify stopping its branch, not changing the baseline infrastructure. 4.0 references/audit reports are not copied as current normative plans; practical tasks retained in registers and contracts. Other project infrastructure contracts remain in force.

## 2. Allowed implementation seams (relative to RW_KERNEL_MAX/)

| File / area | Existing responsibility | Allowed authoring redesign; infrastructure retained |
|---|---|---|
| `ui/texture_graph/model.js` | `newDraft`, `uniformDefault`, `choices`, `canConnect`, `connect`, `disconnect`, `setOutputSemantic`, local recipe, session/history | I: metadata/compatibility/default resolution and local fallback; retain document/session lifecycle; revise authoring node readers/writers locally as needed; no legacy compatibility. Native validation required, no independent JS policy. |
| `ui/texture_graph/outputs.js`, `composite_interface.js`, `custom_node_browser.js` | semantic outputs and resource/module interface | I–II: map to shared descriptor and direct projections, qualify domain behavior, preserve mathematical meaning/encodings; redesign authoring output IDs if needed. |
| `ui/texture_graph/graph_layout.js`, `workspace.js`, `canvas.js`, `operator_presentation.js` | current workspace/Canvas, node presentation and port UX | I: labels, semantic colors, defaults, connected/local Inspector, existing gestures; III groups/browser. No new editor. |
| `ui/material_composition.js` | `rw.scene.materialComposition/2`, `operationPorts`, `materialPorts`, `operationValid`, `normalizeComposition`, `buildCompositionCandidate` | I–II: project common descriptor, use same resolver, preserve composition entity and commands. |
| `ui/material_editor/services/scene_material_graph.js` | `projectMaterialGraph`, `buildGraphCandidate`, `buildGraphMaterialCandidate`, texture/generator/composition edge projection | I–II: common semantic wire policy and direct source projection through existing candidate paths. Preserve real IDs, existing assignments and storage. |
| `ui/scene_generator_sources.js`, `engine/rw_material_system/src/generator_sources.rs` | `rw.scene.generatorSources/1`, exact instances, source connections, mapping | I–II: qualify output→input projection, mapping, actual capabilities; retain instance/connection format and independence. |
| `ui/material_editor/services/material_node_registry.js`, `ui/material_editor/components/node_browser.js`, `ui/material_editor/components/composition_inspector.js`, `ui/material_editor/services/material_graph_view.js` | palette, Inspector, existing common Canvas projection | I–III: same semantic labels, units, colors, compatible port behavior; retain shell. |
| `engine/rw_texture_engine/src/registry.rs`, `contract.rs`, `plan.rs`, `resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json` | strict typed recipe validation/plan and signatures | I: shared semantic metadata policy + qualified implicit lowering using current native kernel signatures; no new authoring engine. |
| `engine/rw_material_system/src/material_graph.rs`, `material_ir/` | native material graph/IR and typed execution | I–II: extend existing semantic lowering only as required; preserve representation and math. |
| `src-tauri/src/material_composition_host.rs`, `live_generator_runtime.rs`, `material_workspace_compiled.rs`, `material_gpu_admission.rs` | existing source resolution, compilation and runtime admission | I–II: local source/projection/type integration at existing entrypoint. Not new Host, not change main lifecycle. |
| `engine/rw_texture_compiler/src/`, `engine/rw_kernel_gpu/src/material_execution.rs` | compiled artifacts and dynamic execution | II only: qualified typed sampling / approved GPU capacity design; existing renderer retained. |
| `engine/rw_texture_engine/resources/recipes/`, `engine/rw_texture_engine/resources/system_library/` | actual source catalog | I–II new fixtures and node revisions; III full new professional and learning library; remove all old shipped Generator recipes, families, modules, presets and catalog entries after dependency review. Existing storage infrastructure retained. |

Paths are review seams, not permission for bulk edits. Before coding verify exact file location and consumers. No file-wide removal on basis of a legacy name.

## 3. Protected areas and diff gate

`src-tauri/src/material_workspace_persistence.rs`, `rw_pilot_session.rs`, `ui/app.js` (main lifecycle), Pilot/session/SDK, geometry, lighting, Viewport/Viewer lifecycle, default material and assignment authority, Cargo.lock, vendor, BAT and launch/install infrastructure: no change by default. Existing `rw_gpu_managed_viewport.rs` ingress/lifecycle protected; if II's approved descriptor strategy needs an admission transport adjustment, document exact minimal producer/consumer diff. Math kernels (`ops`, `surface_shape`, `surface_distance`, `surface_array`, `surface_mask`, `surface_profile`, `image_sample`) retained; actual mathematical defect needs separate evidence and review. GPU packet ABI frozen in I. Existing build identity/source manifest updates allowed for normal release bookkeeping, not behavior change. Every diff outside allowed seams requires explicit change request with scenario, proof, alternatives and regression. R01–R05 required after every block.

## 4. First implementation slice (after baseline gate)

1. In original Generator Editor create Stripe and Noise without UV boilerplate; actual native default UV (same tile explicit UV numeric comparison). Add Multiply with B local .5; disconnect restores local. Rotation 45° UI, native expected unit exactly once.
2. In original Generator Editor connect Stripe/Noise to compatible Color/Mask/Value nodes; use one resolver and native typed lowering; verify linear Y, clamp and negative invalid case. Use existing document save/open/undo.
3. Open original Material Editor, add/reveal actual saved Generator resource through existing path, use a qualified output directly in a material slot/Blend mask; actual native renderer output on Box. Confirm unassigned Box/ordinary SYSTEM unchanged. No extra renderer or graph authority.
4. Add semantic colors in existing shared Canvas, Inspector metadata and source diagnostics, test drag cancel. Expand remaining active catalog only after this slice works in ordinary Windows/Pilot. No new IPC suite, proof Workspace or unrelated migration.

## 5. Scope decisions from 4.0

Retain: type/quantity/domain distinctions, conversion policy, metadata, visual standards, E01–E36, 8 families, operator/library inventory, exact pins, independent resource copies, GPU II. Supersede: universal authoring model, blanket replacement of domain persistence and its infrastructure readers, new lifecycle/Host, canonical edge replacement of existing domain bindings. Retain the mandatory rebuild of the shipped Generator library and reject unsupported legacy authoring without migration. Review current source facts where 4.0 was speculative. Retain historical archive outside active source tree; don't import S13 docs or results.

## 6. Трассировка исходного workflow audit (G01–G18)

Фактические findings из RC355-HF1 audit 1.0, не повторный прогон RC356. Все перепроверяются на baseline. Исходные probes подтверждали exact port equality, Missing input uv, rotationRad label и запрет fixed-domain module; они не были GPU tests.

| Finding | Что исправляем без замены модели | Gate |
|---|---|---|
| G01 | Exact `F.mask/F.float` equality → semantic resolver + typed native lowering, включая highlight | A03/A11 |
| G02 | Missing UV → opt-in default texel centers, explicit override | A02 |
| G03 | rotationRad label → degrees display/expose/instance, keep wire meaning | A04 |
| G04 | RGB image sampling vs DATA-only scalar chooser → one source UX, real Y/R/G/B/A | B02 |
| G05 | Defaults/enums by port name → per-operation metadata, expose transfers units/ranges | A04/A12 |
| G06 | Field inputs require constant node → local number/color and broadcast; no F→U structural cast | A04/A07 |
| G07 | Output exact type gate → qualified projection and preserved output ID | A03/A11 |
| G08 | Fixed module tile mismatch → explicit domain diagnostic/qualified independent sample; not forced stretch | A08/B07 |
| G09 | Shape clamp / integer periodic repeats / staggered even rows remain constraints with actionable repair | A07/C02 |
| G10 | Trailing preview and parameter commit → existing editor coalescing, measured latency, one history; no global scheduler rewrite | A04/B07/E03 |
| G11 | Single click inserts in Generator vs Material select → shared gesture policy | A01/A09 |
| G12 | List/Visual → Compact/Detailed/Visual and shared SVG | C01/C05 |
| G13 | First output preview, Graph/2D/3D → explicit pinned output, keep legitimate views | C01/C02 |
| G14 | Modal resource/expose routine → actual source drag, inline expose, real import dialog allowed | A09/B02 |
| G15 | Whole recipe validation vs branch preview → valid reachable output, draft remains; strict invalid structures rejected | A08 |
| G16 | Frames/reroutes/minimap exist; improve visual group membership/collapse | C01 |
| G17 | Insert picks first compatible input → only unique exact pair, otherwise artist chooses | A09 |
| G18 | Inactive RGBA helpers, normalized vs physical Height → no fake active entries, explicit semantics | B02/B04/B08 |

Audit native math identified existing MaskToScalar, MaskFromScalar and ColorLuminance kernels; use them where exact semantics agree, qualify actual planner. Do not implement duplicate evaluator. Five inactive baseline declarations (`field.resample.color4@1`, `color.over@1`, `channel.withAlpha@1`, `channel.splitRGBA@1`, `filter.normalize@1`) were not assumed runnable in the baseline. Current source candidate implements all five formerly inactive IDs, including global `filter.normalize@1`; native numerical acceptance remains open. Dynamic `recipe.call@1` stays existing module execution path; authoring interface reviewed. Baseline authoring/plan limits (including 256 nodes/128 params/16 outputs/64 dependencies/1024 edges) verify from source before any lowering expansion, bound transient operations as well as authoring; no surprise implicit budget bypass. Existing native sample constraints and device limits remain valid.

All 178 Generator declarations and 55 Material rows: review source signatures, preserve mathematical kernels and exact test oracles, revise all non-math authoring nodes, remove obsolete authoring aliases and selectors. A13/B13; III adds complete new Examples/Generators/Modules/Reference, C02/C03/C06. No change to Pilot, lighting, renderer lifecycle, existing assignments or Default Neutral for this work.

## 7. Design gate I

RC356 Restore Baseline подтверждена пользователем. Дополнительный audit 10 и `authoringProposal` в OPERATOR_REVIEW уточняют disposition всех строк. Направление multi-output authoring принято. Аудит конкретных Input/Link, Save/Publish/Open/Module readers и native lowering завершён в 10 D5; versioned local-input/edge record предложен к отдельному согласованию. Не менять protected subsystem. Внутренний vertical slice не является отдельной поставкой. Только обычный PREPARE → Pilot.

## Master Plan 5.1 — разрешённые изменения по функциональным блокам

I-A: existing `ui/texture_graph/canvas.js`, `workspace.js`, `operator_presentation.js`, `graph_layout.js`, Material `graph_workspace.js`, `services/material_graph_view.js`, `components/node_browser.js`, browser/Inspector controls, `editor_runtime.js` exact source navigation/dirty guard; canonical CSS and bundle generator. Разрешено извлечь существующие presentation/interaction seams в нейтральный shared graph UI; no new host, store, editor shell. Thumbnail scope: `recipe_thumbnail_cache.js`, `recipe_browser.js`, `procedural_preview.js`, Generator browser, existing source preview service and `src-tauri/src/recipe_thumbnail.rs` (локальный derived preview seam, existing authorized resolver and lease). Доступ к working draft preview только через existing authorized snapshot, no new persistence/publication. Existing Pilot/session/CAS, renderer/geometry remain protected.

I-B: new leaf `engine/rw_expression_core` with std/serde/serde_json; narrow exception to `engine/rw_kernel/src/expression.rs` re-export and `Cargo.toml`/`Cargo.lock` for exact dependency graph, unchanged Construction wire/oracles. No other kernel edits. Existing `rw_texture_engine` authoring/contract/plan/identity/composite, registry metadata, material composition/compiler adapters, matching existing native draft/publish/library/preview readers and JS domain commands permitted only for versioned PCS contract 09. No new IPC by default; exact blocker review if current endpoint cannot carry required data. `engine_source_sha256` includes leaf and policy. Existing protected files list remains; any exceptions record exact path/diff, proof, scope. Renderer packet ABI and GPU capacity II only. No changes in documentation-only delivery. I-A and I-B gates per U/P + existing R/A. See 09/10.

## RC358 — I-A blocker correction, 2026-12-07

Request: user reports preview lag and Generator material absent in RT. Targeted exception to protected shader/preview boundary: `rw_rt_material_maps.hlsli` and shared `rw_material_execution_dynamic.hlsli` only for dynamic-owner footprint admission; exact existing descriptor layout and UV math retained. `src-tauri/src/rw08_material_preview.rs`, `live_generator_runtime.rs` reuse existing prepared/resident preview seam; `ui/material_preview_renderer.js`, `material_editor/components/material_preview.js` foreground retry and existing timing receipt. Tests: `rw_material_execution_perf.test.mjs`, `rw_material_live205.test.mjs`, new Rust cache test. Alternatives rejected: GPU scheduler rewrite, forced bake, reduced material quality, additional renderer, ABI/limit changes, new authoring contract. Explicitly no changes to `rw_kernel`, texture math/compiler, Pilot/SDK, renderer lifecycle, geometry, default material, assignment, build scripts or lock. See HANDOFF/QUALIFICATION/BUILD for real Windows proof gates; shader code source-level correction not hardware acceptance.

## Master Plan 5.3 — phase-specific scope delta (D11–D15)

RC358 accepted working baseline; preserve I-A source changes. Earlier boundary tables are historical for their baseline; these additions permit target scope, NOT unrestricted file edits. Before actual native work record exact producer/consumer diff, reason, version, parity/negative tests, rollback and approval for any protected-area exception.

| Block | Target seam to review before coding | Must remain unchanged |
|---|---|---|
| I-B | Existing texture/material native authoring, shared descriptors, domain adapters, narrow expression leaf extraction; existing recipe/composition readers/writers and identity | GPU ABI, geometry except exact expression facade, Pilot/save authority, renderer lifecycle |
| II UMP | `engine/rw_material_system`, `engine/rw_texture_compiler`, `src-tauri/src/{material_composition_host,material_workspace_compiled,live_generator_runtime,rw08_material_preview,rw_gpu_managed_viewport,material_gpu_admission}.rs` and traced consumers | no new Material Host, no duplicate CAS/persistence |
| II MAS/GAS/SC | `engine/rw_kernel/src/{body_set,geometry_builders,semantic_topology,topology_provenance,evaluation}.rs`, `sdk/rw_render_contracts_0_8`, scene assignment adapter, GPU material mesh/export, existing native command/validation seams | no unrelated geometry operations, selection/transform rewrite or new scene envelope |
| II optics/capacity | `material_ir`, `authoring_graph.rs`, GPU packet Rust/C++/HLSL, existing DXR/raster material evaluation/AS visibility, reconstruction guides and snapshot payload; exact ABI reviewed together | camera/lighting/Viewer/DComp lifecycle, launch, no renderer replacement |
| III | existing library/examples/index/resource reuse and graph UI presentation | no new persistence, no old active authored assets |
| IV | qualified geometry attribute producer/paint/reprojection, existing DIRECT/commands in minimal approved scope | no general remesh rewrite, no silent rebinding |
| V | material registry-driven facade, asset library, slot UX and instances | no new optical core or duplicated compilation |
| VI | actual existing RT/FINAL integrator/reconstruction/quality and resource/perf seams | renderer ownership/lifecycle, ordinary PREPARE, detached Viewer, exact snapshots |

Source trace list is starting audit, not exhaustively approved file list. Existing Pilot SDK/session/CAS unchanged; if necessary render SDK revision, do not confuse with Pilot SDK. No S1–S13 transfer. See [Master Plan](MASTER_PLAN.md), [material source audit](../contracts/material_geometry/06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU.md), [RT production](../contracts/material_geometry/10_RW_RT_FINAL_PRODUCTION_CONTRACT_1_0_RU.md).

## D16 — Native-first scope clarification

[Обязательный стандарт](RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md) не расширяет разрешённый scope. I-B internal native PCS projection may use existing `rw_texture_engine` registry, metadata and planner; no new native/JS parallel math, IPC, storage or renderer. No activation of `/0.4` or `/4` before coordinated native/domain qualification; current U/R entry gate remains open. Existing Construction JS math remains a named legacy interaction exception; do not rewrite it under this decision. WASM/toolchain changes require separate measured justification and approval.

**Обязательное уточнение Publish Model (2026-12-07):** внутренние графы и версии — Save Draft / Save Revision / Save to Library, не Pilot Resource publication. См. [07](../contracts/artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md). Не менять Pilot SDK, generic domain IO или CAS.

## D17 scoped implementation boundary

В I-B разрешён переход всех применимых существующих authoring descriptors и обеих UI facades на общий PCS и компактный Inspector, перенос Examples в existing GENERATOR workspace, удаление временных graph example paths и superseded authoring orchestration после parity. Нельзя менять native math ради layout, переносить Construction domain ownership, менять 2D Editor lifecycle, создавать отдельный Host/registry/storage или затрагивать Pilot model publication, GPU ABI и renderer. I-B не присваивает себе новые optical/geometry capabilities II. Документировать exact consumer map, сохранять rollback до cutover; не удалять пользовательские данные. См. [MASTER_PLAN](MASTER_PLAN.md) и [04](../contracts/artist_graph/04_SHARED_WORKSPACE_UX_AND_SVG_RU.md).

D18 допускает и требует полный визуальный refresh существующего Material Editor по [RW_UI_design](../standards/RW_UI_design.md); не разрешает смену владельца документа, математики, Pilot/renderer или lifecycle.


## D26/D27 — coordinated cutover in Block II (Master Plan 5.5)

Approved seams extend to shared native semantic registry/Bundle/Resolver, 41-property Surface authoring, ordinary native persistence schema (not Pilot CAS), Material IR/UMP and coordinated GPU owner ABI/shading in II-A/B/C. Exact producer/consumer review and native/ABI/Windows gates remain mandatory. No new Graph Host/scene authority, no change to Pilot session/storage/SDK, install, geometry ownership or Viewer/DComp lifecycle. Remove replaced code only after tested end-to-end replacement; no legacy scene reader/migration. D24 independent preview controls allowed in existing lifecycle. See [RW Smart Bundle System 1.0](../standards/RW_SMART_BUNDLE_SYSTEM_1_0_RU.md) · [RW Smart Property Resolver 1.0](../standards/RW_SMART_PROPERTY_RESOLVER_1_0_RU.md) · [RW_PBR Universal Surface 1.0](../standards/RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md).

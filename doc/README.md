# RW_KERNEL_MAX — current documentation

Only roadmap: [MASTER_PLAN 5.5 / execution revision 2](architecture/MASTER_PLAN.md). [Change boundary map](architecture/ARTIST_GRAPH_CHANGE_BOUNDARY.md). [BUILD](current/BUILD.md) · [HANDOFF](current/HANDOFF.md) · [QUALIFICATION](current/QUALIFICATION.md).

**Source build:** `0.7.0-dev.17/R8-RC358-S236_103` · DEV_103 · S236 · F1 authoring preparation scope. DEV_89 targeted engineering/GPU checkpoint PASS; DEV_90 ordinary installation confirmed by owner report. D1–D27, SDK, public ABI, authored formats, Cargo.lock and 110 formal cases unchanged (5 confirmed / 105 NOT_RUN).

Current qualification evidence and pending gates: [QUALIFICATION](current/QUALIFICATION.md). Owner-approved F0–F6 and delivery policy: [MASTER_PLAN §13.1](architecture/MASTER_PLAN.md).

[RW Smart Bundle System 1.0](standards/RW_SMART_BUNDLE_SYSTEM_1_0_RU.md) · [RW Smart Property Resolver 1.0](standards/RW_SMART_PROPERTY_RESOLVER_1_0_RU.md) · [RW_PBR Universal Surface 1.0](standards/RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md) — нормативные D27 стандарты. [ONE MATERIAL CONTRACT 1.0](standards/RW_ONE_MATERIAL_CONTRACT_1_0_RU.md) — обязательное уточнение D26/D27.

[RW_PBR Surface & Material Graph 1.0 (D22)](standards/RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md) — approved Material Graph standard.

## Artist Graph — normative design contracts (5.4)

- [01_SHARED_SEMANTIC_ARCHITECTURE_RU](contracts/artist_graph/01_SHARED_SEMANTIC_ARCHITECTURE_RU.md)
- [02_UNIVERSAL_DATA_AND_CONNECTION_CONTRACT_RU](contracts/artist_graph/02_UNIVERSAL_DATA_AND_CONNECTION_CONTRACT_RU.md)
- [03_PARAMETER_AND_LANGUAGE_CONTRACT_RU](contracts/artist_graph/03_PARAMETER_AND_LANGUAGE_CONTRACT_RU.md)
- [04_SHARED_WORKSPACE_UX_AND_SVG_RU](contracts/artist_graph/04_SHARED_WORKSPACE_UX_AND_SVG_RU.md)
- [05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU](contracts/artist_graph/05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU.md)
- [06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU](contracts/artist_graph/06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU.md)
- [07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU](contracts/artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md)
- [08_SCOPE_CONTROL_AND_QUALIFICATION_RU](contracts/artist_graph/08_SCOPE_CONTROL_AND_QUALIFICATION_RU.md)

- [09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU](contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md)
- [10_GRAPH_WORKSPACE_FOUNDATION_RU](contracts/artist_graph/10_GRAPH_WORKSPACE_FOUNDATION_RU.md)

`registers/` — current planned acceptance/conversion/lesson/review matrices. No runtime configuration. Existing native/wire, geometry, renderer, SDK and build contracts below apply to unchanged implementation; they do not introduce alternative Artist Graph authoring plans. For current implementation, source and wire validators are authoritative. For new authoring, Master Plan 5.5, Artist Graph 01–10 and Material Geometry 01–11 take precedence: two existing editors, shared semantics, no legacy authoring compatibility, a completely new Generator library. `EXAMPLES/` and `test_assets/` are executable QA fixtures kept at existing paths, not historical reports.

## Material & Geometry Foundation — approved standards and execution specifications

- [01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU](contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md)
- [02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU](contracts/material_geometry/02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU.md)
- [03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU](contracts/material_geometry/03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU.md)
- [04_RW_SHADING_CONTEXT_1_0_RU](contracts/material_geometry/04_RW_SHADING_CONTEXT_1_0_RU.md)
- [05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU](contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md)
- [06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU](contracts/material_geometry/06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU.md)
- [07_ACCEPTANCE_ORACLES_RU](contracts/material_geometry/07_ACCEPTANCE_ORACLES_RU.md)
- [08_RW_PROFESSIONAL_SURFACE_TOOLS_1_0_RU](contracts/material_geometry/08_RW_PROFESSIONAL_SURFACE_TOOLS_1_0_RU.md)
- [09_RW_PROFESSIONAL_MATERIAL_1_0_RU](contracts/material_geometry/09_RW_PROFESSIONAL_MATERIAL_1_0_RU.md)
- [10_RW_RT_FINAL_PRODUCTION_CONTRACT_1_0_RU](contracts/material_geometry/10_RW_RT_FINAL_PRODUCTION_CONTRACT_1_0_RU.md)
- [11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU](contracts/material_geometry/11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU.md)

[Contract index by block](current/CONTRACT_INDEX.md) · [Material capability plan](registers/MATERIAL_GEOMETRY_CAPABILITY_PLAN.json) · [Acceptance matrix](registers/ACCEPTANCE_MATRIX.json).

## Technical contracts / module reference

- [RW_BUILD_DELIVERY_FOUNDATION_1_0_RU](architecture/RW_BUILD_DELIVERY_FOUNDATION_1_0_RU.md)
- [RW_BUILD_TOOLCHAIN_1_0_RU](architecture/RW_BUILD_TOOLCHAIN_1_0_RU.md)
- [RW_IMAGE_TOOLS_1_0_RU](architecture/RW_IMAGE_TOOLS_1_0_RU.md)
- [RW_KERNEL_GPU_RECONSTRUCTION_CONTRACT_1_0_RU](architecture/RW_KERNEL_GPU_RECONSTRUCTION_CONTRACT_1_0_RU.md)
- [RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU](architecture/RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU.md)
- [RW_KERNEL_MAX_BODY3D_CONSTRUCT_1_0_RU](architecture/RW_KERNEL_MAX_BODY3D_CONSTRUCT_1_0_RU.md)
- [RW_SURFACE_COMPOSITE_CONTRACT_0_1_RU](architecture/RW_SURFACE_COMPOSITE_CONTRACT_0_1_RU.md)
- [RW_SURFACE_CONSTRUCTION_1_0_RU](architecture/RW_SURFACE_CONSTRUCTION_1_0_RU.md)
- [RW_SURFACE_NATIVE_IMPLEMENTATION_CONTRACTS_1_0_RU](architecture/RW_SURFACE_NATIVE_IMPLEMENTATION_CONTRACTS_1_0_RU.md)
- [RW_TEXTURE_IMPLEMENTATION_CONTRACTS_1_0_RU](architecture/RW_TEXTURE_IMPLEMENTATION_CONTRACTS_1_0_RU.md)
- [RW_TEXTURE_SYSTEM_1_1_RU](architecture/RW_TEXTURE_SYSTEM_1_1_RU.md)
- [CAD_UID_ENGINEERING_PLAN_AND_CONTRACT_1_0_RU](contracts/CAD_UID_ENGINEERING_PLAN_AND_CONTRACT_1_0_RU.md)
- [RW_GPU_TEXTURE_RESIDENCY_1_0](contracts/RW_GPU_TEXTURE_RESIDENCY_1_0.md)
- [RW_GPU_TYPED_TEXTURE_CARRIER_CANDIDATE_0_1](contracts/RW_GPU_TYPED_TEXTURE_CARRIER_CANDIDATE_0_1.md)
- [RW_GPU_TYPED_TEXTURE_D3D12_UPLOAD_CANDIDATE_0_1](contracts/RW_GPU_TYPED_TEXTURE_D3D12_UPLOAD_CANDIDATE_0_1.md)
- [RW_MATERIAL_TEXTURE_REFERENCE_CANDIDATE_0_1_RU](contracts/RW_MATERIAL_TEXTURE_REFERENCE_CANDIDATE_0_1_RU.md)
- [RW_PROCEDURAL_TEXTURE_CONTRACT_0_1_RU](contracts/RW_PROCEDURAL_TEXTURE_CONTRACT_0_1_RU.md)
- [RW_TEXTURE_ACCEPTANCE_1_0](contracts/RW_TEXTURE_ACCEPTANCE_1_0.md)
- [RW_TEXTURE_ADVANCED_MIP_POLICIES_CANDIDATE_0_1](contracts/RW_TEXTURE_ADVANCED_MIP_POLICIES_CANDIDATE_0_1.md)
- [RW_TEXTURE_BC45_COMPILER_CANDIDATE_0_1](contracts/RW_TEXTURE_BC45_COMPILER_CANDIDATE_0_1.md)
- [RW_TEXTURE_BC7_EXTERNAL_CODEC_CANDIDATE_0_1](contracts/RW_TEXTURE_BC7_EXTERNAL_CODEC_CANDIDATE_0_1.md)
- [RW_TEXTURE_BC7_REFERENCE_COMPILER_CANDIDATE_0_1](contracts/RW_TEXTURE_BC7_REFERENCE_COMPILER_CANDIDATE_0_1.md)
- [RW_TEXTURE_COMPILED_ARTIFACT_CANDIDATE_0_1](contracts/RW_TEXTURE_COMPILED_ARTIFACT_CANDIDATE_0_1.md)
- [RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU](contracts/RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md)
- [RW_TEXTURE_COMPILED_SCENE_RUNTIME_0_1_RU](contracts/RW_TEXTURE_COMPILED_SCENE_RUNTIME_0_1_RU.md)
- [RW_TEXTURE_COMPILER_1_0](contracts/RW_TEXTURE_COMPILER_1_0.md)
- [RW_TEXTURE_COMPILER_SERVICE_CANDIDATE_0_1](contracts/RW_TEXTURE_COMPILER_SERVICE_CANDIDATE_0_1.md)
- [RW_TEXTURE_COMPRESSION_1_0](contracts/RW_TEXTURE_COMPRESSION_1_0.md)
- [RW_TEXTURE_DDS_CONTAINER_CANDIDATE_0_1](contracts/RW_TEXTURE_DDS_CONTAINER_CANDIDATE_0_1.md)
- [RW_TEXTURE_FORMAT_REGISTRY_1_0](contracts/RW_TEXTURE_FORMAT_REGISTRY_1_0.md)
- [RW_TEXTURE_MIP_POLICY_1_0](contracts/RW_TEXTURE_MIP_POLICY_1_0.md)
- [RW_TEXTURE_NATIVE_ARTIFACT_STAGING_CANDIDATE_0_1](contracts/RW_TEXTURE_NATIVE_ARTIFACT_STAGING_CANDIDATE_0_1.md)
- [RW_TEXTURE_PERSISTENT_CAS_CANDIDATE_0_1](contracts/RW_TEXTURE_PERSISTENT_CAS_CANDIDATE_0_1.md)
- [RW_TEXTURE_PROJECT_STORAGE_1_0_RU](contracts/RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md)
- [RW_TEXTURE_PUBLISHED_PREVIEW_CANDIDATE_0_1](contracts/RW_TEXTURE_PUBLISHED_PREVIEW_CANDIDATE_0_1.md)
- [RW_TEXTURE_RASTER_ARTIFACT_FFI_CANDIDATE_0_1](contracts/RW_TEXTURE_RASTER_ARTIFACT_FFI_CANDIDATE_0_1.md)
- [RW_TEXTURE_RESOURCE_1_0](contracts/RW_TEXTURE_RESOURCE_1_0.md)
- [RW_TEXTURE_SEMANTICS_1_0](contracts/RW_TEXTURE_SEMANTICS_1_0.md)
- [RW_TEXTURE_SEMANTIC_MIP_COMPILER_CANDIDATE_0_1](contracts/RW_TEXTURE_SEMANTIC_MIP_COMPILER_CANDIDATE_0_1.md)
- [RW_TEXTURE_TARGET_PROFILES_1_0](contracts/RW_TEXTURE_TARGET_PROFILES_1_0.md)
- [RW_TEXTURE_TYPED_PREVIEW_CANDIDATE_0_1](contracts/RW_TEXTURE_TYPED_PREVIEW_CANDIDATE_0_1.md)
- [VIEWPORT_TOOLBAR_STATE_CONTRACT_1_0_RU](contracts/VIEWPORT_TOOLBAR_STATE_CONTRACT_1_0_RU.md)
- [RW_KERNEL_GPU_D3D12_RASTER](modules/RW_KERNEL_GPU_D3D12_RASTER.md)
- [RW_KERNEL_GPU_PRESENTATION_WIN32_DXGI](modules/RW_KERNEL_GPU_PRESENTATION_WIN32_DXGI.md)
- [RW_KERNEL_GPU_PRESENTATION_WRY_DCOMP](modules/RW_KERNEL_GPU_PRESENTATION_WRY_DCOMP.md)
- [RW_KERNEL_GPU_RASTER_DCOMP_ADAPTER](modules/RW_KERNEL_GPU_RASTER_DCOMP_ADAPTER.md)
- [RW_KERNEL_GPU_RT_BEAUTY](modules/RW_KERNEL_GPU_RT_BEAUTY.md)
- [RW_KERNEL_GPU_RUNTIME](modules/RW_KERNEL_GPU_RUNTIME.md)
- [RW_KERNEL_MAX_RENDER_VIEWER_COMPARE_MODULE_0_1_RU](modules/RW_KERNEL_MAX_RENDER_VIEWER_COMPARE_MODULE_0_1_RU.md)
- [RW_KERNEL_MAX_RENDER_VIEWER_MODULE_BOUNDARY_0_1_RU](modules/RW_KERNEL_MAX_RENDER_VIEWER_MODULE_BOUNDARY_0_1_RU.md)
- [RW_MATERIAL_SYSTEM_1_0_RU](modules/RW_MATERIAL_SYSTEM_1_0_RU.md)
- [RW_RENDER_CONTRACTS_0_8](modules/RW_RENDER_CONTRACTS_0_8.md)
- [ORIENTATION_NAVIGATOR_1_0_RU](guides/ORIENTATION_NAVIGATOR_1_0_RU.md)

## Cross-project reference

- [RW_SHARED_MODULE_SYSTEM 0.2 — G4 reference snapshot](references/README.md)

## Native-first (D16)

[RW Native-first Computation Standard 1.0](architecture/RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md) — обязательный сквозной стандарт Master Plan 5.5, все модули и блоки, не отдельный roadmap.

## Standards

- [RW_UI_design — обязательный стандарт верстки и UI](standards/RW_UI_design.md)

- [RW_NODE_design — стандарт авторских нод (D19)](standards/RW_NODE_design.md)

## D20 — типизированные данные и ревизия нод

**Generator — это генератор данных, а не просто генератор изображений. Текстура является лишь одним из возможных представлений его результата.**

[Поимённая ревизия Generator/Material/PCS/Outputs](architecture/RW_AUTHORING_NODE_REVIEW_D20_RU.md) — проектные решения по текущим реестрам DEV_17, не новый runtime. Direct Uniform transport, exact descriptors и qualification остаются задачами реализации. Сохранять D17–D19 и текущий build stamp.

[PCS/Graph source census](references/PCS_GRAPH_SOURCE_CENSUS.json) · [Current PCS implementation and remaining tasks](current/IB_PCS_IMPLEMENTATION.md). Cumulative checkpoint runner: see [BUILD](current/BUILD.md).

Confirmed S201 automated baseline; current S205 accumulation: shared closure measures, thin-sheet CPU Mix reference, common GGX VNDF sampler; see current QUALIFICATION and MASTER_PLAN II-B.08–09.

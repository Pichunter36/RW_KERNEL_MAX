# CONTRACT INDEX — Master Plan 5.5 / execution revision 2

**Source build:** `0.7.0-dev.17/R8-RC358-S236_103` · DEV_103 · S236 · F1 authoring preparation scope. DEV_89 targeted engineering/GPU checkpoint PASS; DEV_90 ordinary installation confirmed by owner report. D1–D27, SDK, public ABI, authored formats, Cargo.lock and 110 formal cases unchanged (5 confirmed / 105 NOT_RUN).

Current physical composition: explicit Thin Film IOR range Blend is target-neutral CPU/UMP/Inspector only; reversed HDR endpoints use the existing private RGB endpoint rebase when common affine loses precision. Ordinary target admission and scalar precision guards unchanged.

Only execution roadmap: [MASTER_PLAN](../architecture/MASTER_PLAN.md), §13.1 and original detailed stages; see [HANDOFF](HANDOFF.md) and [QUALIFICATION](QUALIFICATION.md).

## GeometryAttribute authoring (S236) (OWNER APPROVED)

Owner explicitly approved the additive registered operator in existing `rw.scene.materialComposition/4`. No implicit migration, no new scene schema or second source authority. Older readers reject the unknown operator.

```json
{"operator":"source.geometryAttribute@1","selector":{"uid":"paint","domain":"Corner","projection":"Red"}}
```

Exact nonempty UTF-8 UID up to 256 bytes without control characters; `Point`/`Corner`; `Rgb`/`Red`/`Green`/`Blue`/`Alpha`/`Mask`. The `value` output is Dynamic typed Color/Scalar/Mask. Selector rejects extra keys. Persisted geometry attributes remain in `materialGeometry/1`, with exact revision, payload hash, geometry, domain and semantic. No material-local payload, GPU address, texture substitute, guessed instance, latest fallback or missing-value default. Public wire addition is limited to this operator. Existing Material /4, Generator and SDK structures unchanged.

Current implementation uses the existing authorized managed UMP, immutable native scene/bank and shared per-hit context. Assigned Preview, Raster, RAW107, Reflection and bounded FINAL are source-connected with previous focused hardware evidence. Actual FINAL secondary AOV, full per-target/context coverage and live Pilot lifecycle remain open. No new wire or authoring authority in DEV_99. Prepared artifact equality is not authorization; shared compiler insertion and native mapping preflight preserve source/owner boundaries. Private RGB rebase is CPU/IR only; unqualified renderer execution rejects.

## D27 — normative standards (read first for II-A/II-B/II-C)

- [RW Smart Bundle System 1.0](../standards/RW_SMART_BUNDLE_SYSTEM_1_0_RU.md)
- [RW Smart Property Resolver 1.0](../standards/RW_SMART_PROPERTY_RESOLVER_1_0_RU.md)
- [RW_PBR Universal Surface 1.0](../standards/RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md)

- [RW ONE MATERIAL CONTRACT 1.0](../standards/RW_ONE_MATERIAL_CONTRACT_1_0_RU.md)

These supersede fixed-six and explicit-only target semantics, not prior source evidence. See [Master Plan 5.5](../architecture/MASTER_PLAN.md).

## Artist Graph contracts (I-A/I-B/II/III)
- [01_SHARED_SEMANTIC_ARCHITECTURE_RU](../contracts/artist_graph/01_SHARED_SEMANTIC_ARCHITECTURE_RU.md)
- [02_UNIVERSAL_DATA_AND_CONNECTION_CONTRACT_RU](../contracts/artist_graph/02_UNIVERSAL_DATA_AND_CONNECTION_CONTRACT_RU.md)
- [03_PARAMETER_AND_LANGUAGE_CONTRACT_RU](../contracts/artist_graph/03_PARAMETER_AND_LANGUAGE_CONTRACT_RU.md)
- [04_SHARED_WORKSPACE_UX_AND_SVG_RU](../contracts/artist_graph/04_SHARED_WORKSPACE_UX_AND_SVG_RU.md)
- [05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU](../contracts/artist_graph/05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU.md)
- [06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU](../contracts/artist_graph/06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU.md)
- [07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU](../contracts/artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md)
- [08_SCOPE_CONTROL_AND_QUALIFICATION_RU](../contracts/artist_graph/08_SCOPE_CONTROL_AND_QUALIFICATION_RU.md)
- [09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md)
- [10_GRAPH_WORKSPACE_FOUNDATION_RU](../contracts/artist_graph/10_GRAPH_WORKSPACE_FOUNDATION_RU.md)

## Material Geometry contracts (II–VI)
- [01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU](../contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md)
- [02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU](../contracts/material_geometry/02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU.md)
- [03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU](../contracts/material_geometry/03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU.md)
- [04_RW_SHADING_CONTEXT_1_0_RU](../contracts/material_geometry/04_RW_SHADING_CONTEXT_1_0_RU.md)
- [05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU](../contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md)
- [06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU](../contracts/material_geometry/06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU.md)
- [07_ACCEPTANCE_ORACLES_RU](../contracts/material_geometry/07_ACCEPTANCE_ORACLES_RU.md)
- [08_RW_PROFESSIONAL_SURFACE_TOOLS_1_0_RU](../contracts/material_geometry/08_RW_PROFESSIONAL_SURFACE_TOOLS_1_0_RU.md)
- [09_RW_PROFESSIONAL_MATERIAL_1_0_RU](../contracts/material_geometry/09_RW_PROFESSIONAL_MATERIAL_1_0_RU.md)
- [10_RW_RT_FINAL_PRODUCTION_CONTRACT_1_0_RU](../contracts/material_geometry/10_RW_RT_FINAL_PRODUCTION_CONTRACT_1_0_RU.md)
- [11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU](../contracts/material_geometry/11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU.md)

## Existing infrastructure and specifications (retain current source semantics)
- [Full doc inventory](../README.md)
- [Change boundary](../architecture/ARTIST_GRAPH_CHANGE_BOUNDARY.md)
- [Decision register](../architecture/ARTIST_GRAPH_AUTHORING_CONTRACT.md)
- [RW_BUILD_DELIVERY_FOUNDATION_1_0_RU](../architecture/RW_BUILD_DELIVERY_FOUNDATION_1_0_RU.md)
- [RW_BUILD_TOOLCHAIN_1_0_RU](../architecture/RW_BUILD_TOOLCHAIN_1_0_RU.md)
- [RW_KERNEL_GPU_RECONSTRUCTION_CONTRACT_1_0_RU](../architecture/RW_KERNEL_GPU_RECONSTRUCTION_CONTRACT_1_0_RU.md)
- [RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU](../architecture/RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU.md)
- [RW_KERNEL_MAX_BODY3D_CONSTRUCT_1_0_RU](../architecture/RW_KERNEL_MAX_BODY3D_CONSTRUCT_1_0_RU.md)
- [RW_SURFACE_COMPOSITE_CONTRACT_0_1_RU](../architecture/RW_SURFACE_COMPOSITE_CONTRACT_0_1_RU.md)
- [RW_SURFACE_CONSTRUCTION_1_0_RU](../architecture/RW_SURFACE_CONSTRUCTION_1_0_RU.md)
- [RW_SURFACE_NATIVE_IMPLEMENTATION_CONTRACTS_1_0_RU](../architecture/RW_SURFACE_NATIVE_IMPLEMENTATION_CONTRACTS_1_0_RU.md)
- [RW_TEXTURE_IMPLEMENTATION_CONTRACTS_1_0_RU](../architecture/RW_TEXTURE_IMPLEMENTATION_CONTRACTS_1_0_RU.md)
- [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md)
- [CAD_UID_ENGINEERING_PLAN_AND_CONTRACT_1_0_RU](../contracts/CAD_UID_ENGINEERING_PLAN_AND_CONTRACT_1_0_RU.md)
- [RW_TEXTURE_SEMANTICS_1_0](../contracts/RW_TEXTURE_SEMANTICS_1_0.md)
- [RW_TEXTURE_MIP_POLICY_1_0](../contracts/RW_TEXTURE_MIP_POLICY_1_0.md)
- [RW_TEXTURE_COMPILER_1_0](../contracts/RW_TEXTURE_COMPILER_1_0.md)
- [RW_TEXTURE_COMPILED_ARTIFACT_CANDIDATE_0_1](../contracts/RW_TEXTURE_COMPILED_ARTIFACT_CANDIDATE_0_1.md)
- [RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU](../contracts/RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md)
- [RW_TEXTURE_COMPILED_SCENE_RUNTIME_0_1_RU](../contracts/RW_TEXTURE_COMPILED_SCENE_RUNTIME_0_1_RU.md)
- [RW_GPU_TEXTURE_RESIDENCY_1_0](../contracts/RW_GPU_TEXTURE_RESIDENCY_1_0.md)
- [RW_TEXTURE_PROJECT_STORAGE_1_0_RU](../contracts/RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md)
- [RW_MATERIAL_SYSTEM_1_0_RU](../modules/RW_MATERIAL_SYSTEM_1_0_RU.md)
- [RW_RENDER_CONTRACTS_0_8](../modules/RW_RENDER_CONTRACTS_0_8.md)
- [RW_KERNEL_GPU_D3D12_RASTER](../modules/RW_KERNEL_GPU_D3D12_RASTER.md)
- [RW_KERNEL_GPU_PRESENTATION_WIN32_DXGI](../modules/RW_KERNEL_GPU_PRESENTATION_WIN32_DXGI.md)
- [RW_KERNEL_GPU_PRESENTATION_WRY_DCOMP](../modules/RW_KERNEL_GPU_PRESENTATION_WRY_DCOMP.md)
- [RW_KERNEL_GPU_RASTER_DCOMP_ADAPTER](../modules/RW_KERNEL_GPU_RASTER_DCOMP_ADAPTER.md)
- [RW_KERNEL_GPU_RT_BEAUTY](../modules/RW_KERNEL_GPU_RT_BEAUTY.md)
- [RW_KERNEL_GPU_RUNTIME](../modules/RW_KERNEL_GPU_RUNTIME.md)
- [RW_KERNEL_MAX_RENDER_VIEWER_COMPARE_MODULE_0_1_RU](../modules/RW_KERNEL_MAX_RENDER_VIEWER_COMPARE_MODULE_0_1_RU.md)
- [RW_KERNEL_MAX_RENDER_VIEWER_MODULE_BOUNDARY_0_1_RU](../modules/RW_KERNEL_MAX_RENDER_VIEWER_MODULE_BOUNDARY_0_1_RU.md)

## Planned registers / fixtures
- [ACCEPTANCE_MATRIX](../registers/ACCEPTANCE_MATRIX.json)
- [CONVERSION_POLICY](../registers/CONVERSION_POLICY.json)
- [LESSON_PROGRAM](../registers/LESSON_PROGRAM.json)
- [MATERIAL_GEOMETRY_CAPABILITY_PLAN](../registers/MATERIAL_GEOMETRY_CAPABILITY_PLAN.json)
- [OPERATOR_REVIEW](../registers/OPERATOR_REVIEW.json)
- [SOURCE_LIBRARY_REVIEW](../registers/SOURCE_LIBRARY_REVIEW.json)
- [Transparent materials historical fixture](../test_assets/RT_TRANSPARENT_MATERIALS_0_1.json)
- [Generator appearance fixture](../test_assets/GEN_GENERATOR_APPEARANCE.json)

## Read first for implementation

Current II-B.09: [contract 06 execution inventory](../contracts/material_geometry/06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU.md) and [MASTER_PLAN](../architecture/MASTER_PLAN.md) CLOS-I0…7. No new contract count or wire.

| Block | Contracts | Gates |
|---|---|---|
| I-B | Artist 01–04/09/10, FMC descriptors | U/R entry, A/P core/E |
| II | Artist 02/06/07; Material Geometry 01–07; renderer/native/texture references | B/M/O + advanced A/R/E |
| III | Artist 05/07; lesson/source/operator registers | C/R/E |
| IV | Material Geometry 02–04/08; native surface | D/T/R/E |
| V | Material Geometry 01–05/09; PCS and library | V/R/E |
| VI | Material Geometry 04/05/10; reconstruction/runtime/Viewer | F + all prior applicable/R/E |

Actual scope changes and ABI freeze require review before code, not implied by this index. Historical reports do not supersede Master Plan.

## I-B development evidence

[PCS native foundation checkpoint](IB_PCS_IMPLEMENTATION.md) — implementation status, tests, missing adapters, next gate. Normative contract 09 and Master Plan 5.5 applies.

## D16 — cross-cutting mandatory standard

[RW Native-first Computation Standard 1.0](../architecture/RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md) applies to every module and block. P02/P03/P07/P08 and E01–E05 cross-cutting gates include owner/dependency review, no new duplicate UI mathematics, native parity and measured latency where applicable.

D22: [RW_PBR Surface & Material Graph](../standards/RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md). D24: [UI standard](../standards/RW_UI_design.md); D25: Material Geometry 04/07 and [HANDOFF](HANDOFF.md).

- [Pinned OpenPBR 1.1.2 input metadata and exact file identities](../references/openpbr_1_1_2/PIN.json).

D26/D27: [Smart Bundle](../standards/RW_SMART_BUNDLE_SYSTEM_1_0_RU.md), [Resolver](../standards/RW_SMART_PROPERTY_RESOLVER_1_0_RU.md), [Universal Surface](../standards/RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md) govern one sparse `rw.pbr.surface/2` authoring model. `smart_bundle.rs`, `property_pipeline.rs` and `property_transport.rs` implement native resolution, preparation and bounded admission. Existing private RegionalV3 optical carrier and six-slot projections are temporary adapters, not additional authoring modes. Optical preview host export `rw08_host_material_preview_optical_v1`, receipt `RAW107_OPTICAL`; exact limitations in [05](../contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md). No silent migration or fallback.

- [Indexed Property Staging ABI 0.1 (candidate)](../contracts/material_geometry/11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU.md) — packet `0x00030004` / indexed `0x00020002`, primary Raster t18, DXR t135 (heap slot 158) and ordinary Beauty reflection t134. Current Rust `property_index_table.rs` is authoritative for staging and target admission. `target_spatial` admits ordinals 0–8, 21–26, 41–42 at ordinary projection; NormalTS Fixed only, IOR 8/25 exact physical FP32 F and typed D, Specular Weight bounded [0,1]. This is not hardware proof or all-rate support. `legacy_sources` requires context normal 37/39 for active layers, allows explicit Uniform tangent 38/40; C++/Host/target acceptance remains unverified. Medium and structural fields have separate restrictions; physical luminance 30 requires Uniform zero at legacy projection. See II-A.01 for the exhaustive cross-source ledger and II-B for physical execution.
- [PCS contract 09](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md) and [implementation](IB_PCS_IMPLEMENTATION.md) — exact SYSTEM/PROJECT public controls, native typed values and revision-bound module sources. Generator Normalize uses whole-lattice extrema; 177 static operators and dynamic `recipe.call@1`; native qualification remains open.
- Current Smart Bundle, direct `property:<semantic>` endpoints and named IR roots share native preparation; selected roots and OFF mask resource demand. Physical emission color is distinct from legacy emission radiance. S177 selected-owner authored-UV photometric reference is CPU only; implementation map and remaining limitations are in [HANDOFF](HANDOFF.md). Qualification and target parity are not inferred from contract presence.

## II-A.01 source evidence (not normative)

- [Property capability census](../references/PROPERTY_CAPABILITY_CENSUS.json) — reproducible 41+2 rows.
- [Adapter census](../references/PROPERTY_ADAPTER_CENSUS_RU.md) — 12 dispositions; removal only after the assigned gate.


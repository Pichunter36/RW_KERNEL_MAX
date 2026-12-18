# RW Material — current execution source boundary

**Status:** active implementation reference; Master Plan 5.5 / execution revision 2. Qualification: [QUALIFICATION](../../current/QUALIFICATION.md). Ordering: [MASTER_PLAN](../../architecture/MASTER_PLAN.md).

## S226 — unified property reader (CLOS-I3 partial source)

**Source build:** `0.7.0-dev.17/R8-RC358-S226_35` · DEV_35 · **S226 Unified Property Reader**. S225_34 — integration-confirmed protected baseline. S226 — source candidate, linked Windows/GPU qualification NOT RUN. D1–D27, SDK, Cargo.lock, native ABI, persisted formats and 110 formal acceptance cases unchanged.

Historical incident and predeployment evidence: see current QUALIFICATION and external S225 / S226 CONSOLIDATED 01 archives.

Статус: SOURCE_INSPECTED, не runtime acceptance. Уточнение D26/D27; порядок работ только в [MASTER_PLAN](../../architecture/MASTER_PLAN.md), II-B.09. Не новый Material Engine, ABI или persisted формат.

`Surface /2 → Resolver → sealed Material IR → UMP → exact owner + indexed property resources → hit context → physical closure → existing integrator → presentation`.

U/F/D — стратегия доставки значений; opaque/optical — текущие execution branches, а не авторские типы. Preview/Scene — consumers, не владельцы физики. Staging ≠ admission ≠ execution ≠ qualification. Сокращения путей: `G=engine/rw_kernel_gpu`, `M=engine/rw_material_system`, `H=src-tauri/src`. E01–E10 ниже — локальные audit IDs, не formal acceptance IDs.

| ID | Реальный маршрут / source seam | Граница S226 / действие |
|---|---|---|
| E01 | `H/material_workspace_compiled.rs` (assembly + validation, delegates to `engine/rw_texture_compiler/src/owner_preparation.rs` in S222), `H/live_generator_runtime.rs`; `M/src/property_pipeline.rs`; `G/src/property_index_table.rs`, `compiled_material_packet.rs`; `G/backends/shared/rw_property_index_read.hlsli` (original R2; all Raster/Reflection/DXR consumers) | Общий prepared owner transport, indexed U/F/D для допущенных ordinary свойств. Не полный 41-property spatial execution. Сохранить UMP; `legacy_sources` удалить только после эквивалентного admission и потребления. |
| E02 | `G/backends/d3d12_raster/raster.hlsl`: `rwBeautyLinear`, `rwRasterIndexedEvaluate`, `rwDirect` | При `baseSpec.canonical` direct opaque вызывает `rwOpaqueEvaluate`; отдельные IBL/studio terms. Сохранить common Eval, IBL — явно ограниченная стратегия. Не обещать одинаковые кадры разных integrators. |
| E03 | `G/backends/d3d12_raster/raster_post.hlsl`: `rwHitPbr`; `raster_reflection_pbr.hlsli`: `rwHitDirect`; `rw_beauty_reflection_maps.hlsli` | Ordinary Beauty hit shading, indexed maps и shared direct Eval. Не общий transmissive traversal. Доказать owner, properties, frame и visibility; legacy retire после GPU parity. |
| E04 | `G/backends/rt_beauty/rt3c2_pathtrace.hlsl`: `RW_RT_RayGen`, `RW_RT_ClosestHit`, `rwRt2BsdfSplit`, `rwRtOpaqueSample`, `rwRt6SpecularProposalPdf`; `rw_rt_material_maps.hlsli`, `rw_rt_property_index.hlsli` | Ordinary RT: canonical Eval + mixture PDF; VNDF/cosine, NEE, dedicated specular proposal. RNG, reflection and null support remain in integrator; S205 VNDF half-vector math shared through `rwAnisoVisibleNormal`. Full vs dedicated PDF различны; null draws сохранять. Interactive/Progressive/FINAL — policies, не новые materials. |
| E05 | `G/backends/rt_beauty/rw_rt_optical_transport.hlsli`: `rwRtOpticalEnabled` (`RW_RT3B_Control.w==56.125f`), `RW_RT_AnyHit`, `rwOpticalOwner`, `rwRtTraceOptical`, `rwOpticalScatter`, `rwOpticalConductor`, `rwOpticalVndf`, `rwOpticalEon` | RAW107: private optical sidecar rows + indexed owners, branch/medium identity, finite coverage, thin/solid, bounded media. Отдельный traversal/throughput path внутри существующего RT renderer. 8 stack entries, 32 events/up to 128 advanced, 3 spectral bands; нет general spatial optics. Интегрировать hit eval/sample и visibility, сохранить medium transitions. |
| E06 | `M/src/property_transport.rs`: `admit_raw107`, `authored_bundle`, `PropertyPacket::from_bundles`; `M/src/smart_bundle.rs`: `project_raw107`; `H/rw_gpu_managed_viewport.rs` (~813–828); `G/runtime/dcomp/rw_optical_scene_policy.h` | RAW107 fence: managed mode 11, PROGRESSIVE_RT, diagnostic 107, HDRI, 100%; packet indexed-only if present; strict Uniform masks. `/1` temporary engineering ingress, `/2` canonical projection. Full optical Raster/ReconstructedRt/Final not admitted. Это не отсутствие обычного opaque FINAL. |
| E07 | `H/rw08_material_preview.rs`: `render`, `render_resident`, `render_impl`; `G/adapters/raster_dcomp/rw08_viewport_host.cpp`: `rw08_host_material_preview_{compiled,resident,sized,optical,optical_indexed}_v1` | Ordinary compiled/resident/sized и optical synchronous RAW107 через `material_preview_impl`. Optical indexed: one owner/no images/no execution/token=0, exact receipt. Сохранить native host; связать exact source/owner/context с E01/E02/E05. Различия камеры/света допустимы. |
| E08 | `rwLegacyBaseSpec` (`canonical=false`) in `G/backends/shared/rw_opaque_base_specular.hlsli`; else branches `rwDirect`, `rwHitDirect`, `rwRt2BsdfSplit`; `rw_rt_material_maps.hlsli` | Profile-less compatibility, старые formula/factors and six-slot carriers; RT read diffuse failure returns legacy base spec. Проверить unbound vs invalid/unsupported active source; fail closed на active-invalid. Удалять только после caller/negative/pixel evidence. |
| E09 | `M/src/optical_reference.rs`: `PreparedDielectric`, `ThinSheetMix::evaluate/sample_event`, `diagnostic_report`; `G/src/photometric_emitters.rs`: `SceneSurfaceSampleBatch`; `engine/rw_texture_compiler/src/physical_reference.rs` | CPU oracles, multi-owner spatial EDF reference; ThinSheetMix two admitted lossless sheets in common incident frame, independent IOR/branch identity, semantic event vs directional delta mass. Не renderer admission. Сохранить независимые oracles и MG02/D25. |
| E10 | `G/backends/d3d12_raster/material_execution/{material_execution_probe.hlsl,optical_reference_probe.hlsl,rw_material_execution_poc.hlsli}`, `G/backends/dxr/dxr_first_frame.hlsl`, historical `rt1/rt2/rt2b/rt3b_pathtrace.hlsl` | Probes/staged historical paths. `scripts/material_execution_poc_qa.mjs` fences POC from production callers. `build_raster.bat` compiles `rt3c2_pathtrace.hlsl` ordinary and RW_RT3C2B variants. Не считать каждый shader file активным material route; actual binary/call reachability ещё нужна для retirement. |

### Shared math vs divergent execution

| Shared header under `G/backends/shared/` | Что реально объединено / что нет |
|---|---|
| `rw_opaque_lobes.hlsli`, `rw_opaque_microfacet_core.hlsli`, `rw_opaque_base_specular.hlsli`, `rw_opaque_coat.hlsli`, `rw_opaque_anisotropy.hlsli` | S199 common direct opaque Eval/microfacet; Raster and reflected direct use it; RT calls Eval and common mixture PDF. S205 unifies finite-width VNDF half-vector arithmetic and ordinary branch thresholds. Legacy direct/RT equations, IBL, RAW107 event measures/EON/F82 remain. |
| `rw_dielectric_core.hlsli`, `rw_advanced_optics_core.hlsli` | S200–S201 shared FP32 Fresnel/Snell/finite proposals, absorption, Thin Film/HG/free-flight. Not generalized BSDF or full spectral transport. |
| `rw_closure_core.hlsli` | S203 common scalar mixture, substrate branch mass/pick, smooth diffuse interface quadrature, layer escape. Common arithmetic ≠ common closure graph/evaluator. `rwRtTraceOptical` owns state and traversal. |
| `rw_light_measure_core.hlsli` | S202 MIS/light PDF and support math used by ordinary RT; virtual cards/environment not TLAS mesh emitter integration. |

Critical seams: `rwRtOpaqueSample` and `rwOpticalVndf` now use the same local sampler via `rwAnisoVisibleNormal`; transport-specific direction/event PDF and support remain separate; `rwOpaqueEvaluate/rwOpaqueMixturePdf` vs `rwOpticalScatter/rwOpticalConductor/rwOpticalEon`; `rwRt2BsdfSplit` canonical/legacy; `rwOpticalOwner` resolves regional owner but optical row separate and reads indexed opacity (ordinal 35) as Uniform; `rwRtTraceOptical` stores boundary/row/medium separately and applies branch correction after earlier volume collision decision. Match measure, units, frame, transport convention, support/null mass and active context before combining code; similar names do not prove equivalence.

### Целевой internal boundary (requirement, not API/ABI freeze)

В существующем `rw_material_system`/`rw_kernel_gpu`, без нового crate/engine: exact owner → resolved per-point properties → Shading Context → physical response. Существующие common headers расширяются/сводятся минимально. Сначала узкий integrated slice. Концептуальные операции (имена не frozen): Eval returns continuous BSDF/BTDF value and measure; Sample returns event/lobe/branch identity, direction, proposal, throughput convention and state transition; Pdf returns density for actual proposal and separately delta mass. EDF и light proposal use same point/owner identity; integrators own path state, depth, RNG, ray scheduling, NEE and reconstruction. Coverage ≠ transmission; joint ≠ marginal directional mixture; delta mass never added to solid-angle density. Exact inactive endpoint branches not evaluated. Preserve medium identity across entry/exit, no averaged IOR, silent rebind of frame, surface correction to earlier volume collision, or default for invalid active inputs. Null direction contributes zero with original proposal. Closure Mix/Layer ≠ Bundle Blend. Keep spectral/volume/IBL limitations explicit. No new public contract, persisted format, renderer or table without justified separate ABI gate.

### Cutover evidence gates — OPEN on S226

| Gate | Replacement / deletion precondition |
|---|---|
| CLOS-1 | Exact route receipt from real Host/DLL/DXIL; owner, revisions, rates, frame, target, active semantic feature and selected route; missing/invalid active source rejects. Existing D25 infrastructure. |
| CLOS-2 | Integrated ordinary opaque Eval/Sample/PDF; independent FP64 density/integral/energy oracle, endpoints/null/anisotropy, actual shader AOV + raw GPU evidence; compare same context not tone-mapped screenshots. |
| CLOS-3 | Optical shared hit/event math, coverage, thin/solid and medium identity, finite mass vs continuous density, energy/Jacobian/reciprocity in declared transport mode; actual mixed owner raw path evidence before removing RAW107-only math. |
| CLOS-4 | GAS/SC frames/attrs and admitted U/F/D with exact source revisions, owner/UV/normal/AOV; point-wise checks before extending advanced optical carriers. |
| CLOS-5 | Advanced optics, physical Layer/Mix, calibrated EDF and reciprocal light/BSDF MIS with opacity/media visibility; mixed scene raw captures and independent numeric references. Fuzz, SSS calibration, rough/colored Layer and arbitrary closure combinations open. |
| CLOS-6 | Per target exact admission/negative tests and semantic hit parity; target limits explicit. All 14 checkpoint gates, 79 current named native receipts, Windows/GPU and relevant formal subcases. |
| CLOS-7 | Retirement: all callers inventoried, replacement executed with same scene/pins/context; raw output, performance/lifetime; rollback to original S203 or accepted baseline; remove obsolete adapter only after proof, preserve independent oracles. II-C.06 final cleanup. |

No numerical thresholds invented: reuse approved oracle ranges, agree missing tolerances/target limits before tests. Source review does not certify target runtime reachability, DXC or GPU execution.

---

## Retained source evidence (historical stages, not work ordering)

## Required optical regression scenarios

`doc/test_assets/RT_TRANSPARENT_MATERIALS_0_1.json` is a QA specification, not an admitted material or proof of rendering. Retain the five cases as target fixtures:

| ID | Transmission | IOR | Roughness | thicknessMM / mode | Expected oracle |
|---|---:|---:|---:|---|---|
| glass-clear | 1 | 1.5 | .02 | 6 | refraction, Fresnel, double interfaces |
| glass-tinted | .91 | 1.5 | .06 | 12 | absorption vs thickness |
| acrylic-clear | .95 | 1.49 | .11 | 8 | edge Fresnel, transparency |
| glass-thin | 1 | 1.5 | .04 | thinWalled | single sheet |
| glass-frosted | .85 | 1.48 | .48 | 5 | rough refraction, denoise |

Original tinted `baseColor` is not verified as transmission color; new physical test must explicitly specify attenuation tint/reference depth, not reinterpret old JSON. Original fixture roughness .02 below legacy UI roughness minimum .04; preserve as target fixture and qualify profile constraints rather than silently clamp. Texture semantics already reserves opacity, transmissionWeight, anisotropyStrength, IDs integer, HDR and metric Height; no activation of slots. Mips specify linear alpha, threshold-preserving cutout and packed-data separation.

## Current source ownership and limits

| Layer | Source seam | Boundary |
|---|---|---|
| Authoring | ui/material_editor; ui/material_composition.js | Sparse /2 definition and compact Inspector; temporary legacy projections |
| Native | engine/rw_material_system/src/{surface_profile,smart_bundle,material_definition,property_pipeline,property_transport}.rs | canonical descriptors, Resolver, preparation; incomplete general F/D execution |
| Compiler | engine/rw_texture_compiler/src/authoring_graph.rs; material_ir | bounded six-channel lowering; not full Surface execution |
| GPU packet | engine/rw_kernel_gpu/src/property_index_table.rs; compiled_material_packet.rs; backends/shared/rw_property_index_read.hlsli | current indexed wire and reader; exact scope in [11](11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU.md) |
| Snapshot | engine/rw_kernel_gpu/runtime/dcomp/rw_owned_compiled_material.h | immutable owner mapping and full/reduced view |
| Rendering | backends/d3d12_raster; backends/rt_beauty | primary and ordinary Beauty reflection indexed transport; bounded RAW107 optical Uniform indexed lowering, sparse V3 mask retained |
| Geometry | engine/rw_kernel/src/body_set.rs; geometry_builders.rs; engine/rw_kernel_gpu/src/material_mesh.rs | geometry/semantic provenance and material ownership; full GAS/SC admission open |

Retain release cleanup/offline readiness and actual physical/target qualification; do not infer acceptance from the existence of an authoring property, table row, or source assertion.

### Живые скалярные поля Generator (S147, source candidate)

Допуск `data16.r` для живых нормализованных FP32-полей `roughness`, `metalness`, `coat` и явно подключённого `data` согласован между direct binding, Material Composition и штатным компилятором. Только канал R и соответствующие существующие скалярные свойства. `height`, `mask` и несовпадающие физические роли не допускаются. Кодировка экспорта не определяет формат GPU-артефакта: действующие HIGH/BALANCED форматы не меняются. Допуск сохранённых PNG и опубликованных Image Resources не расширяется. Native-приёмка остаётся открытой.

### S155 — явные проекции типизированных выходов Generator (II-A)

В существующем Material Graph разрешены endpoints `projected:<component>:<outputId>`: `rgb` / `a` только для точного `colorAlpha / srgb8.rgba / F.color4`; `r` / `g` / `b` только для `packedData / data8.rgb / F.vec3`. Результат RGB — `F.color3`, отдельной компоненты — `F.float`. Native interface сообщает допустимые проекции, а native admission независимо проверяет фактическую ревизию, тип, семантику и encoding. PCS и Module closure сохраняют тот же endpoint и exact source pin. Проекция не новый ресурс и не новый тип материала. При автоматическом metric Sample доказанная константа сворачивается в U, пространственный источник сохраняет семантику и mapping; F/D используют существующие private IR, lattice и resource/program pipelines. Alpha — нормированные линейные данные: извлекается до scalar mip/packing; HIGH R8_UNORM, BALANCED BC4_UNORM, без premultiply, coverage или неявной opacity. RGB не наследует Alpha. Разные проекции имеют разные execution/compile identities, повторные owners могут разделять ресурс по существующим правилам. Автоматический Bundle membership и legacy direct bindings не меняются; явная проекция может быть подключена к совместимому свойству или Bundle Map. Неподдерживаемые физические свойства по-прежнему отклоняются target admission. Новые signed/dimensional/HDR carriers, normal composition и физические лобы в S155 не вводятся. Native/GPU qualification остаётся открытой.

### S156 — точный статический PNG в существующей Material Composition (II-A)

Существующие workspace texture bindings шести каналов допускаются в достижимую compiler closure через приватный `compiler.staticImage@1`. Источник не является авторской нодой или сохранённым Generator: идентичность lease определяется точными bundle/output, SHA-256 PNG, descriptor, доменом и выбранным каналом; mapping хранится отдельно. Native Host повторно проверяет authenticated workspace receipt, затем использует существующие Image Sample и Metric Sample / Material IR. RGB — linear sRGB без неявного alpha; scalar R/G/B/A — нормированные исходные данные 8/16 bit; NormalTS — существующий прямой normal carrier. При отсутствии точного источника, неверном типе или unsupported modifier композиция отклоняется явно. Graph readback допускает частичный результат без подмены локальным значением; graph-free fixed-map renderer не заменяется. `valueTransform`, `normalStrength`, non-workspace images и произвольные image graph endpoints ещё не мигрированы. Эквивалентность фильтрации, GPU и Windows qualification остаются открыты; новых persist contracts/ABI/renderer routes нет.

## S157 — Static Image Binding Execution (source candidate)

S157 добавляет внутренний opcode 11 AFFINE: один типизированный родитель Scalar/RGB, bits[0..1] — точные f32 factor/bias, остальные поля зарезервированы и нулевые. Проверяются конечность и нормированный диапазон обоих концов affine. Выполнение после sample; saturate ограничивает погрешность на границах. Rust/C++ admission и общий HLSL execution используют одну семантику. Размер записи 64 байта и public Packet/Indexed ABI не меняются, но смешивание старого DLL/DXIL с новым Host недопустимо. Portable CPU oracle не заменяет GPU qualification.

### S161 — Explicit Common-Lattice Field Composition (II-A source candidate)

S161: Explicit Common-Lattice Field Composition (accumulated II-A source candidate). Nine new explicitly typed Material Graph field operators cover scalar multiply/mix, RGB mix/tint, mask mix/multiply/invert, and NormalTS RNM combine/masked blend. All accept raw F sockets only; exact common lattice (extent, physical tile, boundary, generation profile, texel convention) is mandatory, and an explicit Metric Sample is required before Surface. Existing V operators and automatic Generator sampling are unchanged; no implicit conversion or resampling of F operator outputs. Scalar/RGB/mask use existing point kernels. The two normal field operators explicitly declare a shared tangent-plane convention, normalize signed inputs, reject invalid/degenerate or lower-hemisphere input/result, and reuse bounded fixed-lattice execution and metric preview. NormalTS is auxiliary, not a world direction. The sampled composed normal uses the existing normal-map semantic mip/encoding path (HIGH XYZ RGBA8, BALANCED positive-Z BC5), existing indexed Fixed Map, exact mapping and resource identity; no D normal opcode, HLSL, independent world normal/coat frame or physical lobe change. Native registry/PCS/Module port contracts and sealed IR identities remain the common authority. The native integration is an unqualified source candidate, not runtime equivalence. Prior direct normal map route remains unchanged. HDR/signed/dimensional physical spatial carriers and adapter retirement remain open. No schema/ABI/Cargo.lock changes or acceptance promotion.

## S171 — типизированный физический Dynamic terminal

S171: Typed Physical Dynamic Execution & Coat IOR U/F/D (II-A source candidate). Extends the S170 sealed physical bindings through the existing shared Material Execution VM. Ordinary opaque Coat IOR ordinal 25 admits a D root only with an explicitly authored PhysicalRange and endpoints in [1,3]. Shared SDK range predicate is used by compiler, typed lowering and Inspector. Existing normalized sampled program is followed by terminal opcode 12 / result kind 4 (Coat IOR, separate VM type namespace); it cannot be consumed by normalized operations or referenced by any other property/legacy slot. The final result uses FP32 endpoint interpolation after ordinary sampling/operations; CPU physical reference retains FP64 endpoint arithmetic and may differ by rounding and filtering footprint. Rust and C++ independently check terminal position, exact operand type, reserved lanes, endpoint domain, reachability, sample/image role, and exact owner root type. The existing Raster/Reflection/DXR indexed reader accepts the new program; existing Fresnel/BRDF, Fixed R32_FLOAT artifact path, resource projection and RAW107 strict Uniform-only optical path are preserved. No new authoring node, document version, renderer, ABI binary layout or Cargo.lock change. Matched Host/DLL/shaders rebuild required because private VM vocabulary has changed. Inspector reports ordinary candidate separately from CPU-only reference and qualification. Other five physical candidates and physical blending remain fail-closed. All 110 cases retained; no criterion promotion. Owner S170 OK is continuation, not a detailed qualification receipt.

Числовой результат kind 4 в VM не равен kind 4 таблицы Surface (мировое направление): это независимые пространства идентификаторов. В режиме Fixed сохраняется R32_FLOAT, в режиме Dynamic преобразование в IOR выполняется после sampling, в FP32. Физический результат допускается только для ordinal 25. CPU reference остаётся отдельным эталоном; соответствие GPU требует квалификации.

## S173 — Physical Emission EDF (source candidate)

S173: Physical Emission EDF Reference & Admission (II-A source candidate). Selected effective emission_luminance and emission_color are evaluated together in their exact physical domains. Uniform uses FP64; physical Fixed reads immutable FP32 artifact mip 0; physical Dynamic uses existing post-sample CPU reference; ordinary normalized RGB uses existing metric reference. Spatial pairs share the authorized snapshot, a 64×64 grid over 100×100 mm and bounded sequential execution. EDF RGB = luminance × linear HDR color; approximate linear-sRGB photopic Y, min/mean/max and center probe are reported separately. No color normalization, no product-of-means approximation, no fallback on missing selected sources. Inspector evaluates spatial EDF only on demand; no new ports or persisted node. OFF masks the active luminance to zero. Rust and C++ production projection reject nonzero or non-Uniform physical luminance, while target-neutral staging and unitless legacy emission remain distinct. This is unlayered CPU EDF, not calibrated GPU emission or radiometric scene units. OpenPBR 1.1.2 requires coat/fuzz attenuation; studio lights are non-photometric. Scene calibration, layer EDF and emissive light transport remain mandatory before physical GPU admission. Physical range composition and Thin Film remain open. No new ABI layout, shader, Cargo.lock or document version. All 110 acceptance cases retained; no promotion.

# RW_PBR Universal Surface 1.0
## Единая физическая модель материала и потребитель Smart Bundle

**ID:** RW_PBR_UNIVERSAL_SURFACE_1_0 · **Дата:** 2026-12-10 · **Решения:** D22, D26, D27. **База:** S121_34. **Статус:** нормативная целевая архитектура; не declaration of full OpenPBR conformance. Исполняемые схемы/ABI и per-target capability gates замораживаются при реализации.

Связанные: [Smart Bundle](RW_SMART_BUNDLE_SYSTEM_1_0_RU.md), [Smart Property Resolver](RW_SMART_PROPERTY_RESOLVER_1_0_RU.md), [Material Graph D22](RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md), Material Geometry 01–07, [Master Plan](../architecture/MASTER_PLAN.md).

Дополнительное обязательное уточнение D26/D27: [ONE MATERIAL CONTRACT 1.0](RW_ONE_MATERIAL_CONTRACT_1_0_RU.md).

## 1. Единственная модель

RW_PBR Surface — авторская нода и физическая модель на основе OpenPBR Surface 1.1.2. Glass, plastic, metal, paint, SSS, cloth, emissive, thin sheet и opaque — значения свойств одной модели, не отдельные material profiles. SYSTEM и USER отличаются владением/редактируемостью/ревизией, но используют одну Material Definition, native resolver, IR, UMP и физическую семантику. Default Neutral — штатный экземпляр той же модели. Точные прежние визуальные эталоны сохраняются как явно заданные параметры fixtures, а не второй набор скрытых defaults.

```mermaid
flowchart TD
  G[Generator / Image / GAS / Material Properties] --> B[Smart Bundle]
  B --> R[Native Smart Property Resolver]
  P[Individual inputs / PCS / local / group modes] --> R
  REG[Versioned RW_PBR Registry] --> R
  R --> IR[Resolved Surface / U F D IR]
  R --> PROP[Sparse Properties output]
  IR --> UMP[One UMP and cache / admission]
  MAS[MAS stable owner mapping] --> UMP
  UMP --> ABI[Unified indexed GPU property transport]
  GAS[GAS / Shading Context] --> SH[Shared physical evaluation]
  ABI --> SH
  SH --> T[Preview / Raster / RT / FINAL]
```

Нет `Initialize Surface`, параллельного opticalProfile DTO, отдельных legacy readers или фиксированных six-slot авторских/renderer маршрутов в итоговой системе. S121 сохраняет их только как временные внутренние seams до согласованного cutover всех потребителей; не наращивать их ради обратной совместимости. Не удалять пользовательские файлы. Системные материалы переавторить/заменить, не мигрировать скрыто. Geometry/Pilot/Resource IDs и внешние контракты не меняются без отдельного technical gate.

## 2. Property registry и точный reference

Нормативный census — 41 ID / 9 групп. Основание: точные `doc/references/openpbr_1_1_2/open_pbr_surface.mtlx`, `open_pbr_surface.reference.mtlx` и `PIN.json` из S121 (NodeDef 1.1.2; все 41 атрибуты двух upstream NodeDef совпадают), а также `OpenPBR-main.zip: OpenPBR-main/parametrization.md.html` и `index.html`. NodeDef задаёт defaults и UI metadata; физические hard domains берутся из спецификации, не из uimin/uimax. Длины OpenPBR по умолчанию cm, кроме thin-film µm; RW canonical world length mm. Поэтому upstream radius 1 cm = RW 10 mm, НЕ 1 mm. Depth 0 остаётся 0. Импорт/экспорт с явным unit metadata конвертирует ровно один раз; object scale не масштабирует world-space длину материала. Working color space — linear-sRGB согласно действующей native policy; преобразования явные, HDR не clamp в [0,1].

### 2.1 Полная таблица нормативных defaults, domains и целевой rate policy

U = Uniform, S = U/F/D для surface sample (F/D только после qualified lowering); M = Uniform на owner/medium, пока не квалифицирован неоднородный объём и boundary-consistent spatial IOR. N = U/F/D typed direction in common frame/context. Это целевые допустимости, не S121 runtime support. Bool structural U-only. Hard domain не равен диапазону текущего implementation admission. Крайние singularities обрабатываются по reference либо явно диагностируются до доказательства, но не изменяют canonical default.

| Группа / ID | Тип | Default в RW | Hard domain | Rate |
|---|---|---|---|---|
| `base_weight` | float | 1.0 | [0,1] | S |
| `base_color` | color3 · linear RGB | (0.8, 0.8, 0.8) | [0,1]³ | S |
| `base_diffuse_roughness` | float | 0.0 | [0,1] | S |
| `base_metalness` | float | 0.0 | [0,1] | S |
| `specular_weight` | float | 1.0 | [0,∞) | S |
| `specular_color` | color3 · linear RGB | (1, 1, 1) | [0,1]³ | S |
| `specular_roughness` | float | 0.3 | [0,1] | S |
| `specular_ior` | float | 1.5 | (0,∞) | M |
| `specular_roughness_anisotropy` | float | 0.0 | [0,1] | S |
| `transmission_weight` | float | 0.0 | [0,1] | S |
| `transmission_color` | color3 · linear RGB | (1, 1, 1) | [0,1]³ | M |
| `transmission_depth` | float · mm | 0 mm | [0,∞) | M |
| `transmission_scatter` | color3 · linear RGB | (0, 0, 0) | [0,1]³ | M |
| `transmission_scatter_anisotropy` | float | 0.0 | [-1,1] | M |
| `transmission_dispersion_scale` | float | 0.0 | [0,1] | M |
| `transmission_dispersion_abbe_number` | float | 20.0 | (0,∞) | M |
| `subsurface_weight` | float | 0 | [0,1] | S |
| `subsurface_color` | color3 · linear RGB | (0.8, 0.8, 0.8) | [0,1]³ | M |
| `subsurface_radius` | float · mm | 10 mm (upstream 1 cm) | [0,∞) | M |
| `subsurface_radius_scale` | color3 · RGB scale | (1.0, 0.5, 0.25) | [0,1]³ | M |
| `subsurface_scatter_anisotropy` | float | 0.0 | [-1,1] | M |
| `fuzz_weight` | float | 0.0 | [0,1] | S |
| `fuzz_color` | color3 · linear RGB | (1, 1, 1) | [0,1]³ | S |
| `fuzz_roughness` | float | 0.5 | [0,1] | S |
| `coat_weight` | float | 0.0 | [0,1] | S |
| `coat_color` | color3 · linear RGB | (1, 1, 1) | [0,1]³ | S |
| `coat_roughness` | float | 0.0 | [0,1] | S |
| `coat_roughness_anisotropy` | float | 0.0 | [0,1] | S |
| `coat_ior` | float | 1.6 | (0,∞) | S |
| `coat_darkening` | float | 1.0 | [0,1] | S |
| `thin_film_weight` | float | 0 | [0,1] | S |
| `thin_film_thickness` | float · µm | 0.5 µm | [0,∞) | S |
| `thin_film_ior` | float | 1.4 | (0,∞) | S |
| `emission_luminance` | float · cd/m² | 0 cd/m² | [0,∞) | S |
| `emission_color` | color3 · linear RGB | (1, 1, 1) | [0,∞)³ | S |
| `geometry_opacity` | float | 1 | [0,1] | S |
| `geometry_thin_walled` | boolean | false | Bool | U |
| `geometry_normal` | vector3 | SC unperturbed normal (world) | finite unit direction, qualified frame | N |
| `geometry_coat_normal` | vector3 | SC unperturbed normal (world) | finite unit direction, qualified frame | N |
| `geometry_tangent` | vector3 | SC unperturbed tangent (world) | finite unit direction, qualified frame | N |
| `geometry_coat_tangent` | vector3 | SC unperturbed tangent (world) | finite unit direction, qualified frame | N |

Source SHA-256 (exact bytes):
- `OpenPBR-main/parametrization.md.html`: `63c4b6c169a5d806ac44b0ef77b6e12399871f2a5a1246a81e24bfe2b987494b`.
- `OpenPBR-main/index.html`: `309aa1032a838e71a83b95d9780a9058d67b72587455fc9774c3f8623d2f5527`.
- `OpenPBR-main/reference/open_pbr_surface.mtlx`: `c2ec253b9002fd64bd732aab12f31edc75d9f2fe1c2584f1be9031e844c7d477`.
- MaterialX NodeDef (S121 PIN): `c4f44f9ec1445857a54850f2d70cba2becc9a3a0c15ede608c6c84640fe17cfb`.

Дополнение к hard domain: `specular_weight` может превышать 1 по OpenPBR (это художественный параметр, не повод заявлять универсальную energy conservation при сверхъединичном усилении). `transmission_scatter` и `subsurface_radius_scale` ограничены [0,1]³ в reference, хотя некоторые S121 descriptor kinds допускают произвольные nonnegative RGB. `transmission_dispersion_scale` — [0,1]. Нельзя без проверки переносить прежнюю широкую validation или узкий профильный admission в универсальный registry. Geometry directions default из SC; четыре направления не являются заранее записанными [0,0,1] и [1,0,0]. Tangent maps/Height/Bump/Displacement — RW extensions/typed conversion/geometry features, не дополнительные canonical OpenPBR properties. Coat normal/tangent имеют независимую семантику. Применение perturbation только один раз; frame parity raster/RT, mirrored transforms и seam qualification обязательны.

## 3. Authoring и Resolver

Surface имеет один Bundle input, индивидуальные порты по необходимости, compact Inspector с 9 группами, выходы `Properties` (sparse Smart Bundle) и `Surface` (resolved typed physical definition). Режимы AUTO/ON/OFF и source precedence — строго SPR 1.0. Default values принадлежат принимающему registry, не Bundle. В частности, новая нейтральная Surface не требует входного провода, а sparse Generator не перезаписывает отсутствующие параметры. Пользователь может начать с любого значения и открыть группу без перепроектирования ноды. Все 41 дескриптор доступны авторингу; compact sockets и индивидуальные AUTO/ON/OFF по SPR §4.2 не означают удаление дескрипторов или связей; неисполняемый property/rate/target имеет явный capability status. Production compile не выдаёт pending property за поддержанную.

Material source node read-only SYSTEM / editable USER uses same Definition; pin exact revision, duplicate/independent copy explicitly. Surface Properties exports effective selected values/typed expressions per SPR; Surface output carries optical identity, not sampled RGB or a bundle of closure internals. Material Blend is property interpolation; Material Mix is mixture of optical responses; Material Layer physically interacts coating/substrate. They use native common math and target admission. No implicit closure→properties reverse conversion for Mix/Layer if no unique property representation; output typed Surface, not invented equivalent parameters. No separate compatibility palette.

## 4. Physical shading — requirements for complete execution

### 4.1 Base and interface

Hierarchy: metal M; dielectric (1−M), within dielectric transmission T vs opaque base (1−T); within opaque base SSS S vs diffuse (1−S). Selection probabilities M, (1−M)T, (1−M)(1−T)S, (1−M)(1−T)(1−S); these are model mixture weights, not final energy fractions. Base weight and interface Fresnel, roughness, anisotropy, tint, coat attenuation, emission and fuzz act according to model. Preserve exact zero/unit endpoints. Do not select different medium on exit. Qualified F82 metallic, EON rough diffuse, dielectric GGX VNDF, BTDF Jacobian, masking and multiscatter compensation; general combined diffuse/specular and arbitrary admitted metal/dielectric/SSS mix. Sample/Eval/PDF use matching measure (delta discrete vs solid-angle continuous), correct event probabilities and eta radiance factor. Test reciprocity where applicable, white-furnace/energy with physical parameter domain, endpoint parity, nonfinite guards, roughness limits without artificial discontinuity. S121 bounded closures are numerical/reference baselines, not final layer algebra.

### 4.2 Coverage and medium

Opacity is probability of surface presence; independent from transmission (glass opacity=1). Apply in any-hit, primary, secondary, shadow, reflection and relevant raster/FINAL; same property context, mips, deterministic sequence. May-be-fractional requires conservative AS flags; fully present fast path allowed as optimization of same semantics, not second material route. Thin-walled is structural U Bool, not depth zero. Open reflective/thin geometry valid; volumetric cases require validated topology, owner boundary ID and oriented shell. Medium stack stores selected medium/parameters at entry and validates exit. Handle nested, overlapping/ambiguous and camera-inside cases explicitly, fail closed where not yet qualified. Never invent vacuum fallback or change owners due to primitive index. World length path in mm; positive depth uses reference Beer–Lambert/extinction/scatter. OpenPBR explicitly defines depth=0 as no interior extinction and constant transmission tint of refraction Fresnel factor (artistic, not energy-balanced); scatter ignored. This is a normative endpoint, not 0/0, fake thin-wall flag, epsilon depth or 10 mm substitute. Implement and test before default glass is admitted. Respect black tint/zero MFP and endpoint phase anisotropy according to exact reference limits, not blanket epsilon clamp. Homogeneous medium F/D parameters remain blocked until physically coherent boundary/volume variation is proven; spatial transmission/SSS gate requires owner/topology and consistent continuation. Do not use direct fake caustics; transparent shadow strategy, NEE/MIS and known caustic limitations explicit.

### 4.3 Advanced layers and emission

Coat: weight, color absorption, roughness, anisotropy, IOR, darkening, independent frame; physical layer reflection/refraction/internal scattering over base including metal/SSS/transmission as permitted; not additive highlight. Fuzz: microfiber response, color/roughness/coverage, attenuation of underlying response, verified combination with Coat and base per OpenPBR. Thin film: thickness in µm, IOR, weight, spectral/qualified RGB interference, metallic and dielectric substrates, interactions with layers; no RGB ramp fake. Dispersion: Abbe/Cauchy, consistent wavelength/channel along path, explicitly RGB approximation until spectral proof. Volume and SSS: physical MFP, albedo conversion, absorption/scattering, HG and random walk, surface/volume coupling and convergence, no screen-space diffuse approximation passed off as physical. Emission: physical luminance cd/m² and linear RGB, independent of base reflectance, actual light transport/NEE where applicable, visibility and HDR energy; no old color-only carrier as final authority. Qualified approximations documented and tested by target, not silent fallback. Any deferral of normative scope requires explicit owner decision before III.

## 5. UMP / GPU transport / target semantics

Native resolved property table (41 standard + registered extensions as consumed) lowers to common compact owner descriptors. Same immutable prepared snapshot for ordinary scene, Material Preview and FINAL; U constants, F artifacts with per-source sampling/mips, D programs compiled once with CSE/cache, feature and capability bits, exact MAS owner mapping. Not fixed 41 static sockets or fake texture for U. GPU property indexes are versioned internal IDs, not semantic identity. Audit `surface_profile.rs`, `property_transport.rs`, `material_ir`, `prepare.rs`, `compile_authored_materials`, native host, GPU execution/admission and actual C++/HLSL consumers before cutover. Freeze exact byte layout, alignment, limits, descriptors, release ownership and producer/consumer tests together; do not extend V2 and V3 indefinitely. One final authoring/writer/reader and one property preparation policy. Raster/RT/FINAL can specialize evaluation for target/performance, but use same property meaning and admission, not different material definition. No fake opaque preview on optical error. Unsupported target diagnostics and stale frame clearing mandatory. D24 independent Preview Scene controls (lighting/camera/background/specimen), right top collapse/detach/reattach, Parameters/Scene tabs, left Resources, same native renderer; RELAY where topology supports it. S118 HDRI-only workaround is not final UX.

SC must supply consistent normals/tangents/positions, UV footprint, typed GAS attributes and region/instance identity across applicable ray and raster paths. Geometry data are sources, not hidden multipliers. MG01/RELAY/MG02R/MG02S evolve existing diagnostics with actual AOV/owner/attribute/coverage and optical readback, not a new preview renderer. Capacity: explicit budgets, CSE, reuse, 10/50/100 materials and up to 1000 instances per Master Plan scenarios, no hidden bake/downsample. D23 technical gates before III, manual full library later; VI production-quality/performance improvements not first implementation of fundamental optics.

## 6. Qualification and final cutover

| ID | Evidence required |
|---|---|
| US01 | 41 exact IDs/defaults/types/domains incl cm→mm, N/T defaults, default neutral surface and sparse input; absent≠zero≠invalid. |
| US02 | SYSTEM/USER, ordinary Generator→Bundle→Surface→MAS/Preview/scene; U/F/D roots, mapping, pins, cache, save/reopen/undo; no Initialize Surface or legacy authoring. |
| US03 | Metal, diffuse, dielectric, SSS, partial weights and mixed media; endpoint and energy/reciprocity tests, actual GPU oracle/readback. |
| US04 | Coverage maps, thin/solid, depth=0, nested stack, shadows, geometry validation, unsupported topology/target rejection. |
| US05 | Coat/Fuzz/film/dispersion/scatter/emission and anisotropic frames, combination/neutral limits, actual rendering. |
| US06 | Real GAS/SC/MAS and regional GLB, independent instances, AOV, capacity, Raster/RT/FINAL reconstruction parity and documented approximations. |
| US07 | D24 preview independence/lifecycle, real native/Windows/DXC/GPU QA, cleanup of old V2/V3/6-slot/optical mask paths; no duplicate authority or hidden fallback. |

Subcases map to existing A/P/B/M/O/U/R/E and applicable target gates; 110 formal acceptance criteria unchanged. Build/QA results retain provenance; S118 user-confirmed visible glass is not S121 or future hardware proof. A successful UI mock or packed row is not physical shading. D26/D27 exit: one ordinary authoring/compilation/runtime policy for all materials, all accepted features execute in supported targets, temporary internal bridges removed only after tested replacement, no compatibility readers for experimental scenes.


S174: Directional Physical Emission & Photometric Reference (II-A source candidate). Extends S173 paired EDF with an explicit transient view cosine and positive reference white in cd/m2. Seven effective semantic entries share one authorized snapshot: independent U/F/D emission and coat weight/color/IOR, with Fuzz and Thin Film required to be proven Uniform zero. Physical F reads actual FP32 mip-0 artifact, D uses post-sample CPU reference, ordinary normalized lanes use the existing metric CPU oracle (not a production texture sample). Direct outgoing single-pass smooth dielectric coat coverage approximation: one Schlick exit interface and one refracted color attenuation leg; no second incident leg, rough coat integration, darkening/internal bounces, fuzz, opacity or scene illumination. Directional RGB/Y and 32-sample midpoint hemispherical photopic exitance, plus luminous flux for a flat 100 x 100 mm reference patch only, not mesh flux. Reference-white ratio is explicitly diagnostic and not a scene calibration. Layer readback is opt-in in a collapsed Inspector section; stale and unavailable selected sources never masquerade as local values. Legacy EDF and packet admission fences unchanged. No new public operator, persisted document version, shader, ABI layout or Cargo.lock change. All 110 acceptance cases retained; no promotion.


### S175 — scene emitter staging (source candidate)

S175: Scene Photometric Emitter Staging (II-A source candidate). Real admitted RegionalScenePlan/MAS world-space triangle areas (mm to m), shared mesh independent instances, regional material owners, transformed winding, explicit degenerate counts, bounded expanded-triangle traversal and emitter allocation. Uniform physical EDF/coat uses existing SDK exitance; explicit reference owners or Pilot-authorized graph/PCS resolved Uniform candidates (fully covered, Fuzz/Thin Film proven zero). Unknown or spatial required lanes are not zero and never substituted by retained local opacity. Implicit neutral is distinguished. Candidate light-source CDF by photopic flux, square-root barycentric uniform triangle sampling, area and conditional front-facing solid-angle PDF, directional one-sided EDF and explicit reference-white comparison. Exact original instance/triangle/owner IDs; no visibility, BSDF/MIS, light contribution, shader buffer, photometric scene calibration or production admission. Source and geometry revision checks; read-only collapsed scene Diagnostic, no new Material Graph ports or persistence. One-sided geometric winding and S174 single-pass coat approximation are deliberate scope; sums are only for measured explicit or proven Uniform subset, not total scene output. Legacy emission and Studio Lights/HDRI untouched. No ABI layout, Cargo.lock, document format or Master Plan decision change. All 110 acceptance cases retained; no promotion.


### S176 — direct illuminance and cosine MIS reference (source candidate)

S176: Scene Direct Illuminance & Cosine MIS Reference (II-A source candidate). Extends the S175 admitted MAS emitter subset with deterministic 2–1024 sample direct illuminance in lux, explicit receiver position in mm and normalized supplied normal; independent SplitMix64 light and cosine streams. Uses the existing flux CDF, area-to-solid-angle PDF and directional single-pass EDF. Open-segment two-sided FP64 geometric visibility against all nondegenerate instance triangles, excluding the exact sampled instance/triangle and endpoints within 0.00001 mm. Geometry-only opaque policy explicitly ignores material opacity; no alpha, transmission, participating medium, watertight/coincident-edge guarantee or BVH. Backface, blocked and no-source samples remain in the denominator; unknown material emitters remain unqualified, not zero. Optional one-light/one-cosine power heuristic beta 2; nearest geometric hit, exact reciprocal PDF by original instance/triangle and no owner-level PDF substitution. Cosine proposal is not a material BSDF. FP64 online RGB and photopic Y means and empirical standard errors, independent sample partitions, explicit subset scope. Worst-case 8 million triangle tests including both techniques; cancellation in authorized worker and bounded synchronous explicit diagnostic. Read-only opt-in existing Photometric Diagnostic with request/receipt and stale snapshot validation; no graph ports, persisted scene settings, legacy radiance conversion, scene calibration, production/GPU admission or ABI changes. Spatial F/D scene emitters and GPU light transport remain open. All 110 acceptance cases retained; no promotion.


### S177 — authored UV spatial emitter sampling (source candidate)

S177: Authored-UV Spatial Emitter Sampling (II-A source candidate). Selected real MAS material owner, world-space area proposal over all its nondegenerate instance triangles, explicit per-corner WireAuthoredUv (METRIC_METRES x 1000 or NORMALIZED x reference_mm); preserve seams, negative/repeated UV and independent instance world area. Complete authored UV coverage required before drawing; no implicit planar/world projection. The constant unit-exitance EmitterPlan is used solely as an area proposal, not as the material EDF or a measured flux. Exact actual discrete triangle probability, area PDF and front-facing solid-angle PDF. Common batch of 2–1024 seeded coordinates fed to the existing sealed Material IR point evaluator, with one shared sampler implementation for both grid and arbitrary points. Native selected-property closure, Pilot exact leases/module checks, effective AUTO/ON/OFF, no fallback on missing selected sources. Physical Fixed samples the real FP32 base mip, physical Dynamic maps after sampling, ordinary normalized F/D uses uncompressed base-level metric reference; Uniform stays FP64. Five paired lanes (emission luminance/color, coat weight/color/IOR) plus proven Uniform opacity 1, Fuzz/Thin Film 0. Single-pass Coat model retained. Owner flux estimated as mean(exitance/area_pdf), independent directional direct illuminance with and without two-sided opaque geometric blockers, FP64 mean and empirical standard errors. 8 million worst-case triangle tests; cancellable worker; selected owner only, no scene-wide spatial CDF, spatial MIS, BSDF, GPU LOD parity, scene photometric calibration or GPU admission. Optional read-only action in existing Diagnostics, strict new receipt, stale scene/project rejection; no Material Graph ports, persisted settings, shader/ABI/Cargo.lock changes. Uniform S175/S176 routes unchanged. All 110 acceptance cases retained; no promotion.

# RW_PBR Surface & Material Graph — стандарт 1.0 (RU)

> **D27 normative precedence (2026-12-10):** [RW Smart Bundle System 1.0](RW_SMART_BUNDLE_SYSTEM_1_0_RU.md) · [RW Smart Property Resolver 1.0](RW_SMART_PROPERTY_RESOLVER_1_0_RU.md) · [RW_PBR Universal Surface 1.0](RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md) govern new implementation. Earlier fixed-six Bundle, per-profile explicit-only inputs, missing/default and legacy authored compatibility rules below describe prior design/AS-IS only where superseded. No alteration to historical evidence; current executable S121 not changed. Master Plan 5.5 governs sequence.


**Решение D22, 2026-12-08. Утверждено владельцем:** архитектурное исследование Material Graph и имя **RW_PBR Surface**. Нормативная цель Master Plan 5.4; не заявление о реализации всех возможностей. Рабочая база DEV_31_R3, пользователь подтвердил работу приложения; последняя предоставленная Native QA — DEV_31_R1 (530 PASS / 0 FAIL / 7 IGNORED). Формальная приёмка остаётся открытой. Ссылки: [Master Plan](../architecture/MASTER_PLAN.md), [RW_NODE_design](RW_NODE_design.md), [RW_UI_design](RW_UI_design.md), [PCS](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md), [FMC](../contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md), [UMP](../contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md), [MAS](../contracts/material_geometry/02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU.md), [GAS](../contracts/material_geometry/03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU.md), [SC](../contracts/material_geometry/04_RW_SHADING_CONTEXT_1_0_RU.md). Эти контракты сохраняют авторитет над wire, units, validation, execution, ownership и target admission.

## 1. Имя и архитектура

RW_PBR Surface — авторская нода и универсальная физическая модель RW_KERNEL_MAX, основанная на OpenPBR Surface 1.1.2. Имя пользовательского интерфейса не меняет `openpbr_surface`, версию внешнего контракта, существующие Material UID, resource identity, шейдерный ABI или исторические defaults. До BLOCK II штатный текущий материал остаётся six-slot profile: называть его полностью совместимым с OpenPBR запрещено. Никаких параллельных PCS/DEV редакторов и второго Graph Host.

Generator производит typed data; Material Graph строит физический материал; GAS предоставляет атрибуты; MAS назначает результат геометрии; Shading Context определяет точку/пространство вычисления; UMP подготавливает native IR/constant/artifact/program; Renderer исполняет одну согласованную семантику в Preview, BEAUTY, RT и FINAL. Существующий scene-wide DAG и обычный простой материал сохраняются. Публикация модели через Pilot отделена от внутреннего Save/Revision; существующие generic domain IO/CAS, SDK, scene/render ownership неизменны. New Material не требует генератора или вспомогательных нод.

Нативный источник дескрипторов (operation@version, port ID, kind, rate/domain, quantity, unit, bounds, default, role, encoding, frame, capability, allowed conversion, structural/resource constraints). JS — представление, команды, transient edit buffer и история; не отдельная математика. Local by default, Bind/Connect/Expression, components, Internal/Public, retained local, exact pinned overrides. Ошибка активного source никогда не переключает на fallback. F→U по выборке запрещено. Uniform, independent Field, sampled Shading Value, geometry attribute, discrete ID, coordinate/mapping, Property Bundle и Surface Material различны. UMP выбирает представление для каждого свойства: доказанная константа без текстуры; поле через квалифицированную выборку; dynamic через SC. Явный Bake единственная команда материализации по требованию. Не дублировать math, GPU paths или кеш.

**Единственный авторский формат:** `rw.scene.materialComposition/4`. Решение владельца 2026-12-08: нет сохранённых сцен, не поддерживать `/3`, Upgrade и параллельные редакторы. `rw.material.resolvedGraph/1` — только внутренняя временная проекция существующего вычислительного графа; не сцена, не формат импорта, не legacy reader. Сохранять единое нативное вычисление, не заменять ядра при смене авторской схемы. Number/Color RGB/Mask используют тот же PCS Control и retained local, что входы операторов. В DEV_32_R2 эти три нормализованных Value-типа подключены; Normal Frame, typed Parameter, Mapping, Math и расширенные количества требуют дальнейшего подключения, полный RW_PBR по-прежнему BLOCK II.

## 2. RW_PBR Surface: целевой property census

Официальные источники исследования (проверены 2026-12-08): [OpenPBR 1.1.2](https://academysoftwarefoundation.github.io/OpenPBR/), [parameter reference](https://github.com/AcademySoftwareFoundation/OpenPBR/blob/main/parametrization.md.html), [reference NodeDef](https://github.com/AcademySoftwareFoundation/OpenPBR/blob/main/reference/open_pbr_surface.mtlx), [MaterialX changelog](https://github.com/AcademySoftwareFoundation/MaterialX/blob/main/CHANGELOG.md). Спецификация 1.1.2 датирована 2026-10-28; просмотренная upstream NodeDef 1.1.1, MaterialX changelog сообщает обновление определения до 1.1.2. Перед II требуется точный commit, SHA256, сверка defaults/ranges/units/rates/geometry defaults и native/reference parity. Ниже проектный census, не замена полной спецификации и не freeze wire. Не переносить UI soft bounds в hard validation и не подменять reference defaults RC358/DEV_31.

| Группа | Точные целевые property ID (41) | Семантика / initial rate design |
|---|---|---|
| Base (4) | `base_weight`, `base_color`, `base_metalness`, `base_diffuse_roughness` | веса, linear RGB, roughness; U + qualified F→V |
| Specular (5) | `specular_weight`, `specular_color`, `specular_roughness`, `specular_roughness_anisotropy`, `specular_ior` | specular weight может превышать 1; IOR положительный, initially U; tangent convention |
| Transmission (7) | `transmission_weight`, `transmission_color`, `transmission_depth`, `transmission_scatter`, `transmission_scatter_anisotropy`, `transmission_dispersion_scale`, `transmission_dispersion_abbe_number` | depth length mm in RW; scatter RGB; anisotropy signed; dispersion scale and Abbe distinct; homogeneous medium initially U |
| Subsurface (5) | `subsurface_weight`, `subsurface_color`, `subsurface_radius`, `subsurface_radius_scale`, `subsurface_scatter_anisotropy` | radius length mm, RGB scale, signed scattering anisotropy; medium initially U |
| Coat (6) | `coat_weight`, `coat_color`, `coat_roughness`, `coat_roughness_anisotropy`, `coat_ior`, `coat_darkening` | coat anisotropy and independent frame; IOR initially U |
| Fuzz (3) | `fuzz_weight`, `fuzz_color`, `fuzz_roughness` | qualified surface rates |
| Emission (2) | `emission_luminance`, `emission_color` | cd/m², nonnegative HDR linear RGB; not normalized legacy emission strength |
| Thin Film (3) | `thin_film_weight`, `thin_film_thickness`, `thin_film_ior` | reference µm; explicit nm UI/adapter (1 µm = 1000 nm); positive IOR |
| Geometry (6) | `geometry_opacity`, `geometry_thin_walled`, `geometry_normal`, `geometry_tangent`, `geometry_coat_normal`, `geometry_coat_tangent` | opacity coverage; thin-walled Bool U; explicit N/T frame and context defaults, not arbitrary RGB |

Canonical property descriptors: stable ID, model/version, type, quantity/unit, physical domain and defaults, legal rates, frame/encoding, interpolation/mip policy, blend/override policy, dependency and feature/target status. Base Color ≠ generic color role; opacity ≠ transmission; holes do not refract. Thin-walled is a physical model choice, not zero depth hack. Transmission depth is attenuation reference distance, not thickness. IOR, luminance, distances, signed quantities and HDR cannot be globally clamped to 0..1. Separate RW extensions Height, Bump, Normal Map, Displacement, Anisotropy Rotation; never mislabel as canonical OpenPBR fields. Do not double-apply Height and Normal derived from it. Height is metric data; bump perturbs shading normal; displacement changes geometry only via qualified geometry contract. I-B exposes only actual six-slot operations and explicitly marks future properties unsupported. II freeze profile, conversion mapping and ABI with exact versions; no silent material migration.

## 3. Authoring node and composition

One RW_PBR Surface (not 41 property nodes). Inspector groups Base, Specular, Coat, Transmission, Subsurface, Fuzz, Emission, Thin Film, Geometry; primary/advanced, visible connected ports, reveal group/individual port. All applicable supported properties participate in PCS. Default local controls available without links. Port modes are presentation, never change semantics. Unimplemented capabilities are not executable; draft authoring and production publication have distinct gates. Material Output is the final assignment result; separate visible sink only if it does not duplicate existing scene material owner. Displacement Output only with real geometry execution. No new scene ownership.

Property Bundle = extensible stable property presence map, explicit absent/default/zero and typed rates. Existing six-channel Bundle is adapter, not final full format. Distinguish Bundle from Surface Material (optical definition, not arbitrary user shader). Combine/Split/Property Override preserve individual values and presence. Material Blend is Property Blend (per-property typed interpolation; categorical fields not averaged); Detail Overlay selected replace/multiply policy. Material Mix = optical response mixture; Material Layer = optical interaction of coating/substrate, energy/transport/frame qualified; neither is parameter average. Old Blend IDs and results retained, never silently reinterpreted. Material Select discrete by explicit ID, planned. Full profile semantics, Material Mix/Layer, Partial Bundle and all target caps qualified in II; professional assets in V.

## 4. Authoring taxonomy and full target catalogue

Order follows artist workflow. Category names are shared library display labels, not native operator namespaces. No OTHER. Native registry decides actual available variants. One logically coherent card per operation, typed variants where appropriate. No forced replication of Generator's 178 spatial operators. A future capability remains reference-only with reason, never an executable placeholder. First groups Values, Materials, Sources, Material Composition visible; category order stable across modes, contextual search, favorites and normal insertion.

| # | Category | Target families / cards |
|---:|---|---|
| 01 | Values | Number (Scalar/Length/Angle/Integer/IOR/Luminance as qualified types), Color RGB/RGBA, Mask, Vector2/3, Boolean, Normal (frame), Parameter |
| 02 | Materials | RW_PBR Surface, Material Source, Material Instance; presets are resources not kernels |
| 03 | Sources | Generator exact instance/Public Parameters, Image, Texture Set; typed attribute/Vertex Color accessible via Geometry Context |
| 04 | Material Composition | Combine Bundle, Split Bundle, Property Override, Material Blend (Property Blend), Detail Overlay, Material Mix, Material Layer, Material Select |
| 05 | Masks | Invert, Union, Intersect, Subtract, Multiply, Add, XOR, Threshold, Remap, Smoothstep, Feather, Mask Blend, ID to Mask |
| 06 | Color | Mix, Blend, Ramp, Hue/Saturation, Brightness/Contrast, Levels, Gamma, Curves, Invert, Blackbody; Tint/Multiply shared variants |
| 07 | Math | Add/Subtract/Multiply/Divide/Modulo, Min/Max/Clamp/Remap, Mix/Smoothstep/Step, Power/Sqrt/Log/Exp, Abs/Negate/Sign/Floor/Ceil/Round/Fraction, Sin/Cos/Tan/inverses, comparison, boolean logic, Switch/Select |
| 08 | Normal / Height | Normal Map, Strength, Combine, Blend, Transform, Height to Normal, Bump, Height Blend/Add/Scale, Displacement |
| 09 | Coordinates / Mapping | UV, Metric Mapping, Mapping Transform, Planar/Cylindrical/Spherical/Triplanar Projection, Sample Field, Coordinate Transform |
| 10 | Geometry Context | Object/World Position, geometric/shading Normal, Tangent/Bitangent, Vertex Color, Attribute, Instance Data/Variation, Surface ID, Material Slot ID, Curvature, Edge Mask, AO, Thickness, Direction Mask, Distance, Facing Ratio |
| 11 | Vector Math | Add/Subtract/Multiply/Divide, Dot/Cross, Length/Distance, Normalize, Reflect/Refract, Rotate/Transform |
| 12 | Channels / Conversion | Split/Combine components, Channel Select, Luminance, Pack/Unpack, unit conversion, Normalize Vector (same shared operator) |
| 13 | Filters / Adjustments | Blur, Sharpen, High/Low Pass, Dilate/Erode, Distance Transform, Histogram; shared Generator field algorithms only on qualified spatial domain |
| 14 | Surface Effects | Edge Wear, Scratches, Dirt, Dust, Rust, Oxidation, Wetness, Paint Damage, Micro Detail, Fingerprints, Weld Detail, Heat Discoloration; editable graph modules, not monolithic shader duplication |
| 15 | Modules | My/System Modules; Extract/Expand, Edit Source, Independent Copy, Update Exact Revision, public/internal parameter interface, resource closure |
| 16 | Outputs | Material Output and Displacement Output only with established owner and execution contract |

Shared variants, not independent families of math: Multiply may have Scalar×Scalar, Color×Color, Color×Scalar, Mask×Mask, Length×Scalar, only when typed native signature exists and result semantics match. Normal/Direction/Coordinate/Vector must not be freely interchanged. Linear-light color math; RGB/alpha/coverage distinct; texture packed channels explicit, no assumed alpha. Spatial Feather/Blur/Curvature need domain, not scalar smoothstep masquerading as neighborhood calculation. Geometry-aware fields and filters require SC/GAS, algorithm and budget; no implicit rasterization. Metric Mapping physical units and anisotropic scale preserved; normal frame and mapping orientation explicit. Material Set assignment is MAS, not shading. No duplicate preset steel/plastic/glass kernels. All assets use actual qualified materials. No fake previews.

## 5. UI/UX and connections (mandatory both editors)

Quiet Industrial tokens, D18 full shell/workspace refresh; preserve ordinary Generator/Material contexts. List (compact), Detailed List (medium icon/name/description), Visual Operators (responsive grid). Operators, Materials and Modules separated by purpose, current SCENE/NODES and resource navigation retained until coherent cutover; existing material/generator/image acquisition not disguised as compute nodes. Search by label, ID, semantics, aliases; stable categories; real glyphs. Planned entries reference-only. Do not duplicate example palette; examples in existing library routes. Node Preview per type: number/unit, color swatch, mask/field image, normal visualization, material preview geometry; exact output port selector, cancellable/budgeted native result, no persistent output nodes for preview. Compact Inspector mirrors shared 2D controls, component/relationship indicators; local retained and exact binding; no independent math. All applicable controls read-only when externally bound unless explicit edit-source action.

Both directions of wire search: output → blank = consumer search; input → blank = source search. Existing port gestures use same typed intent/compatibility, correct output→input normalization, incompatible or cyclic endpoints not offered. Variant-specific ports, exact quantities, domain/rates, qualified conversions and exact resource interfaces. Compatible interface is not guarantee of whole-graph execution (other required inputs, range, context, resource budget). Disclose conversion, choose exact port/variant. Read-only SYSTEM cannot receive new inputs. Invalid drop, stale dialog, Escape/RMB/capture loss/outside release zero writes. Ctrl-click disconnect. Existing edge stays until admitted replacement. Insert+connect+placement = one candidate, one native acceptance, one commit and one Undo; rejection/stale receipts retain old document/history. No temporary authored nodes left behind. Resource selection may use existing acquisition workflows; no invented source revision. Current /3 interim route uses existing project candidate and native Host validation; /4 cutover must use native PCS edit and exact before/after receipt. Shared Canvas, domain-specific native semantics.

## 6. Required audit / qualification

Before /4 ordinary writer cutover: 55 existing palette rows and 24 native operations traced to ports/locals/defaults/validation, exact source dependencies, U/F/V result, native lowering and actual consumers. Keep existing native math and supported legacy results; explicit migration/copy only after proof. Inventory below derives from DEV_31_R3 actual registry and generated Material authoring metadata. 20 active composition insertions, 3 acquisition actions, 32 planned; four additional native source/internal operations are not palette cards. D22 target disposition is design approval, not `SUPPORTED` or a change to formal acceptance. Source review mapping stored in existing OPERATOR_REVIEW; detailed numerical/PCS exact descriptor freeze and lessons must be completed before claiming DEV_32/33 complete.

| Existing ID | Current status | Target category | Decision / target | Stage |
|---|---|---|---|---|
| `value.float@1` | active | Values | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `value.color@1` | active | Values | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `value.mask@1` | active | Values | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `value.vector@1` | planned | Values | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `value.normal@1` | active | Values | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `value.parameter@1` | active | Values | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `action.material@1` | active | Materials | REPLACE LABEL: RW_PBR Surface; current creation action, full surface II | I-B / II |
| `reuse.master@1` | planned | Materials | PLANNED: Exact Material Source/Instance | II / V |
| `reuse.instance@1` | planned | Materials | PLANNED: Exact Material Source/Instance | II / V |
| `action.generator@1` | active | Sources | KEEP ACTION: Existing resource acquisition; exact sources | I-B / II |
| `action.texture@1` | active | Sources | KEEP ACTION: Existing resource acquisition; exact sources | I-B / II |
| `material.combine@1` | active | Material Composition | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `material.split@1` | active | Material Composition | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `material.blend@1` | active | Material Composition | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `material.overlay@1` | active | Material Composition | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `material.layer@1` | planned | Material Composition | PLANNED: Physical Material Layer, never Blend | II |
| `mask.feather@1` | planned | Masks | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `mask.invert@1` | active | Masks | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mask.add@1` | active | Masks | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mask.intersect@1` | active | Masks | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mask.multiply@1` | active | Masks | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mask.subtract@1` | active | Masks | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mask.union@1` | active | Masks | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mask.xor@1` | active | Masks | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mask.remap@1` | planned | Masks | MERGE: Shared typed Math/Color/Mask variant; domain proof | I-B U / II V |
| `mask.threshold@1` | planned | Masks | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `color.levels@1` | planned | Color | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `color.mix@1` | planned | Color | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `color.ramp@1` | planned | Color | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `color.tint@1` | planned | Color | MERGE: Shared typed Math/Color/Mask variant; domain proof | I-B U / II V |
| `scalar.clamp@1` | planned | Math | MERGE: Shared typed Math/Color/Mask variant; domain proof | I-B U / II V |
| `scalar.remap@1` | planned | Math | MERGE: Shared typed Math/Color/Mask variant; domain proof | I-B U / II V |
| `scalar.mix@1` | planned | Math | MERGE: Shared typed Math/Color/Mask variant; domain proof | I-B U / II V |
| `scalar.multiply@1` | planned | Math | MERGE: Shared typed Math/Color/Mask variant; domain proof | I-B U / II V |
| `scalar.scale-bias@1` | planned | Math | MERGE: Shared typed Math/Color/Mask variant; domain proof | I-B U / II V |
| `height.blend@1` | planned | Normal / Height | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `height.normal@1` | planned | Normal / Height | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `normal.blend@1` | active | Normal / Height | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `normal.combine@1` | active | Normal / Height | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `normal.strength@1` | planned | Normal / Height | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `mapping.transform@1` | planned | Coordinates / Mapping | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `mapping.metric@1` | active | Coordinates / Mapping | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `mapping.object@1` | planned | Coordinates / Mapping | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `mapping.planar@1` | planned | Coordinates / Mapping | PLANNED: Qualify required type/rate and lowering; no active placeholder | II / IV / V |
| `mapping.sample@1` | active | Coordinates / Mapping | KEEP: Native existing operation; PCS integration, preserve semantics | I-B |
| `context.direction@1` | planned | Geometry Context | PLANNED: Typed Geometry Context, SC/GAS | II / IV |
| `context.geometry@1` | planned | Geometry Context | PLANNED: Typed Geometry Context, SC/GAS | II / IV |
| `context.variation@1` | planned | Geometry Context | PLANNED: Typed Geometry Context, SC/GAS | II / IV |
| `context.position@1` | planned | Geometry Context | PLANNED: Typed Geometry Context, SC/GAS | II / IV |
| `modifier.dirt@1` | planned | Surface Effects | MODULE: Editable Surface Effects resource | V |
| `modifier.dust@1` | planned | Surface Effects | MODULE: Editable Surface Effects resource | V |
| `modifier.micro-detail@1` | planned | Surface Effects | MODULE: Editable Surface Effects resource | V |
| `modifier.scratches@1` | planned | Surface Effects | MODULE: Editable Surface Effects resource | V |
| `modifier.wear@1` | planned | Surface Effects | MODULE: Editable Surface Effects resource | V |
| `reuse.group@1` | planned | Modules | MODULE: Shared module lifecycle, exact interface | I-B / V |

### Four native operations outside palette

`source.material@1` and `source.generator@1` are resource ingress with exact references, not duplicate proxy cards; `compiler.convertUniform@1` is internal qualified conversion, not mandatory user adapter; `material.output@1` is internal result ingress until a nonduplicating output design is frozen. No changes to their IDs or runtime.

### Gate matrix (existing case IDs retained)

- I-B: all applicable A/P/R/U/E core; ordinary PCS /4 writer and all readers, exact revisions, preview, prepare, save/open, source/copy/module, local restoration, invalid/stale/cancel atomicity, real Windows UI all tabs. Existing six-slot numeric and IR parity; do not activate full optics.
- II: B01–B13/M01–M14/O01–O14 incl full property/rate/visibility/transport tests; property registry freeze, target-specific admission, UMP mixed strategy/cache/identity, MAS/GAS/SC, actual GPU. All required optical classes before professional library. No claim of conformance before reference/physical/target gates.
- III–VI: C, D/T, V, F and cross-block gates unchanged. Lessons include painted metal with wear (Mix vs Layer), frosted stripe glass (roughness vs opacity), industrial panel (Height/Normal without double count), material instances with independent Generator parameters and real geometry attributes. Each example is an editable source, not a screenshot or flattened substitute.

## 7. Implementation boundary

DEV_32 is a single accumulating Material PCS integration block, DEV_33 is one cross-domain integration and acceptance block. Internal work does not imply a release; no Windows test per cosmetic change. Local automated source/JS/native gates throughout, one cumulative Native QA and actual Pilot check at functional boundary, targeted repair if real blocker. BLOCK II only after scoped I-B gates. Master Plan 5.4 is sole roadmap. No ABI/SDK/store changes for I-B.


### S113 implementation checkpoint

All 41 census IDs now have a candidate native explicit Uniform descriptor. This is not a pinned upstream NodeDef, full property default/rate/domain freeze, graph-port admission or renderer support. Existing six-slot adapter remains the only production subset. MG02 tests smooth dielectric power fractions and partial bundle semantics; MG02R tests arithmetic via the existing hardware probe, not optical scene rendering. D24 layout remains mandatory before III.

### S117 — bounded optical scene transport, existing RAW107 DXR

Exact upstream OpenPBR reference and MaterialX 1.39.6 NodeDefs (both 1.1.2) and licenses pinned in `doc/references/openpbr_1_1_2`; all 41 input names and attributes identical to each other, names match RW census. Metadata/defaults recorded verbatim; not implicit default injection, hard-domain or F/D rate freeze. S116 672-byte Uniform carrier is unchanged. New private 64-byte RegionalV3 (0x00080903) extends V2 with one explicit Uniform row per owner; V2 and public material packet 0x00030003 unchanged. Native admission restricts new scene profiles to ordinary empty, coverage-only, or exact eleven-property neutral fully transmitting dielectric (IOR 1–3, smooth or roughness 0.04–1, positive depth/tint; solid coverage 1 and one owner on a single outward oriented indexed manifold shell; thin smooth, lossless only). No compiled maps/combined F/D packet. CPU admission is not a self-intersection/containment proof; unsupported crossings, opaque inside solid, invalid medium sequence or camera inside solid visibly signal an error. Thin and coverage surfaces can be open. World distance is mm.

Existing RT3C2B hit group now includes any-hit; private RAW107 lane 56.125 uses non-opaque primary/secondary traversal, stochastic coverage, thin-sheet straight shadow transmission and solid shadow blocking (no straight fake caustics). Same TLAS, SRV owner table, 16-byte payload and existing renderer. Existing opaque BSDF shades ordinary/covered hits. Optical path uses exact Fresnel/Snell/TIR, lossless symmetric sheet, GGX VNDF with reflection/BTDF Jacobian, Fresnel event probability, Smith masking ratio and radiance eta scaling; 8-deep instance/owner medium stack, Beer–Lambert actual segment approximation with numerical offset compensation, 32 optical event budget. Invalid microfacet directions are zero samples, exhausted budget truncates; no medium scattering, general overlapping media, nested opaque shading, interior camera initialization, arbitrary normal mapping or general optical mix. Direct environment NEE through solid is blocked; indirect refracted environment paths sampled, not full caustic MNEE. Physical HDR mean composition, no opaque guide demodulation, NRD/RR/FINAL/Raster new optics admission. Raw progressive HDRI, 100% only. Old FORCE_OPAQUE paths retained outside optical lane. No full OpenPBR conformance.

Rust `PropertyPacket::ProgressiveRt` bounded target admission matches native V3 profile (not geometry admission). Existing C++ DComp and raster entry can accept V3; MAX Rust/UI ordinary authoring still emits V2, so optics cannot yet be authored in Material Editor. Hardware smoke `rw_raster_smoke.exe <shader_dir> <output_dir> --optical-scene` builds V3 scene on existing device and tests coverage endpoints, IOR1 sheet parity, nested absorption, rough visual variation, overhead shadow and rejection of reconstruction. This is a hardware test to run, not GPU evidence. Existing regional portable test extended to V3 copy, t1 owner indexing, strict profile/shell gates. Exact historical shader pin preserved via reviewed delta reversal. Native Rust/MSVC/DXC/D3D12 not run here. All 110 criteria unchanged; remaining full ordinary Graph→IR→UMP/F/D scene ingress, full optical model, AOV/GAS/SC, reconstructed RT/FINAL, MAS and D24 required.

### Current S121 — unified authored Surface / bounded physical layers

D26 (owner decision): there are no historical authored scenes to preserve. One final authoring definition, one typed property pipeline and one physical shading authority are mandatory. Do not retain mode-specific authoring, automatic migration or silent compatibility/fallback. Old private raw masks and ordinary six-slot U/F/D path may survive only as explicitly temporary engineering adapters pending replacement; their removal is an exit gate, not a feature. Existing diagnostic fixtures continue to test numerical endpoints. Do not remove working functionality merely to eliminate the adapter before its replacement.

`rw.pbr.surface/1` replaces `rw.pbr.opticalProfile/1` for authoring (old authored documents reject; no conversion). One explicit 18-property mandatory Uniform set plus atomic SCATTER/DISPERSION/FILM/COAT groups (13 extra, 31 representable in total across bounded combinations). Former GLASS, THIN, SSS, COVERAGE, SURFACE modes are parameter endpoints, not separate document types. No profile selector. Temporary `opticalProfile` DTO field and explicit Initialize Surface action on neutral user materials remain. Ordinary six-slot authoring and V2 renderer still required for existing U/F/D and targets until their replacement; therefore a single universal route for all materials is NOT complete. Three Uniform roots only; no full 41-port graph or optical F/D.

Coverage is independent for pure reflection and lossless smooth thin transmission. Pure reflection and thin surfaces may use open geometry, no stack push/pop. Mixed bulk transmission/SSS still needs one owner on a closed oriented shell and Coverage 1. Existing hierarchical mixture, fixed choice of medium until exit, RGB dispersion, thin-film, HG and SSS remain. New bounded closures: F82 tint with [0,1] overall specular weight for pure metallic substrate; EON energy-compensated diffuse (cosine proposal) for pure diffuse with specular weight 0 and specular roughness 0; smooth achromatic nonabsorbing coat over index-matched smooth Lambertian substrate only (physical internal reflection geometric series, coat darkening 1, roughness and anisotropy 0, IOR 1–3). Active coat cannot combine with metal, transmission, SSS, rough diffuse, coloured or rough coat. Shared private optional 48-byte extras row carries these parameters; no new public GPU ABI. MG02S adds coverage endpoint, F82, EON and coat captures. Portable numerical oracles and owner packing are not hardware evidence.

RAW107 HDRI 100% only; preview Sphere + HDRI <=256 px, 48 custom spp. No Fuzz, general multilayer, arbitrary mixed rough dielectric/diffuse, multiscatter metallic GGX, complete 41-port graph/F/D, full SSS calibration, overlap/camera-inside, volume NEE/caustics, reconstructed RT/FINAL/Raster, full GAS/SC/AOV or MAS authoring. D24 independent preview settings still required. S118 visible GLASS preview is prior evidence only; S121 Rust/MSVC/DXC/GPU unqualified. 110 acceptance criteria unchanged.

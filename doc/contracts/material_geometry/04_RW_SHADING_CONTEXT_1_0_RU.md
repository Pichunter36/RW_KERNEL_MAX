# RW Shading Context (SC) 1.0

**Редакция:** 1.0 · **Дата:** 2026-12-07 · **База:** RC358 (пользователь подтвердил работу исправлений I-A).
**Статус:** утверждённый пользователем целевой архитектурный стандарт Master Plan 5.3 (2026-12-07). Исполняемые схемы и бинарный ABI подлежат техническому freeze в соответствующем блоке; RC358 не реализует этот стандарт целиком.
**Scope:** документация. Код, схемы, GPU packet и данные RC358 не изменены.

## 1. Purpose
Единая семантика вычисления material point. Raster, reflection hits, RT primary/secondary/visibility, FINAL и Material Preview используют один material property evaluator/descriptor semantics; различаются interpolation/traversal/integrator, не значения материала. Не общий UI или новый renderer.

## 2. Logical context, не HLSL struct
| Group | Values / obligations |
|---|---|
| Identity | effective instance, geometry/primitive ID, slot index, resolved material; stable IDs CPU provenance |
| Position | object/world position + units/basis; existing mm/m conversion exactly once |
| Frame | geometric normal, shading normal, tangent/handedness, front/back orientation; explicit spaces |
| Mapping | metric/authored UV sets, derivative/footprint, address/LOD policy; camera-independent semantic mapping |
| Attributes | typed point/corner/face and instance reads with interpolation + valid/missing status |
| Optical state | direction of incidence, interface side, surrounding medium/IOR and path state where relevant; owned by integrator not arbitrary generator |

Material property evaluation is pure for given context and resources. Integrator owns BSDF/BTDF sampling, ray path, MIS, medium transitions, shadows, AOV and history. Do not pass renderer recursion, lighting or camera into standalone generator. Direction/normal/coordinate semantics explicit; no duplicated conversion in backend. Data access may use lazy fetch and required attributes only. Pass needs position/UV/attributes even on pure procedural program with no fixed textures — RC358 regression guard.

## 3. Rate and domain
Uniform ≠ field ≠ geometry dependent. `U.*` one value per effective invocation; `F.*` independent sampled lattice/analytic field; `V.*` material shading value at point as in current Material Graph. Do not silently cast F to U, do not use per-point field for a categorical uniform control. Explicit sampling of field into shading context with mapping. Geometry-aware Generator only via declared external typed inputs + explicit preview fixture; no scene reads or implicit fallback. No feedback from shading graph to Geometry generation except separate explicit bake/authoring operation. PCS controls remain pre-spatial evaluation.

## 4. Full material and requirements
Reachable material property graph produces `AttributeRequirements`, `VisibilityRequirements` (coverage class, sidedness), `OpticalRequirements` (transmission/volume/roughness/IOR feature flags). Requirements inferred conservatively from static/effective values and possible dynamic range; not from thumbnail or sample at center. Presence/opacity and optical lobes evaluate with same coordinates and filtering. Optics does not belong in Generator kernel. Preview uses known geometry/context fixture, including missing attribute diagnostics. Target cannot silently remove required property; profile with explicit limited semantics can be selected only visibly. FINAL exact capabilities and snapshot required. Raster may have different integration quality; if no physically meaningful equivalent, explicit unsupported or explicitly labeled approximation, never hidden opaque fallback.

## 5. Context validity & cache
Per-triangle source correspondence validated end to end, including BLAS geometry index, primitive index, instance ID, index reorder, mirrored transforms, degenerate UV/frame. Normal orientation and epsilon policies shared where appropriate. RT ray cones/differentials for maps and coverage including secondary hits; material cannot change mesh shape implicitly. Material program key includes context requirements/schema; values of runtime attributes belong to scene/attribute revision. Visibility classification changes may affect AS state. Reprojection/temporal guides invalidated when relevant material/attribute/opacity changes. Existing NRD/RR/FINAL life cycle retained; new guide content/validation changes only with approved producer/consumer scope.

## 6. Gate
M01/M09/M10, O02/O04/O06/O07/O10/O12. Test UV, normal, vertex color, cutout, generator in same fixture on preview/raster/reflections/RT/FINAL, compare typed intermediate values and physical oracle, not pixel-identical stochastic images. Need actual hardware and native shader compile. No new fixed-size vertex struct frozen until profile.


## Current implementation boundary — DEV_34 / II-A

CPU candidate inspection samples exact authored corner frame from existing UV source, normalizes/orthogonalizes interpolated vectors, returns explicit handedness and metric UV; missing proof returns null. CPU world-frame reference uses the current FP32 column-major affine transform: position mm, normal cofactor/inverse transpose, forward tangent and Gram–Schmidt, determinant sign for handedness. Geometric normal follows winding; shading normal uses inverse transpose. Singular/nonfinite fails closed.

Actual NormalTS shader paths in Raster, ordinary Beauty Reflection and DXR use the common `rw_material_normal_frame.hlsli`: `RW_MaterialContextFrame` contains transient world N/T/B, `rwMaterialWorldFrame` preserves signed T/B, `rwMaterialApplyAuthoredNormal` applies local Gram–Schmidt, forward transform and UV rotation; derived chart mapping preserves raw derivative lengths before rotation. Ray-specific hemisphere gates remain at the existing callers. The authored local tangent degeneracy cutoff is now consistently `tt <= 1e-12` (ray baseline). Neutral NormalTS and invalid mapping retain the existing unperturbed normal. No GPU byte layout change. See [Indexed Property ABI](11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU.md) for staging versus target admission. This is not a general graph-visible Context input or independent Coat frame implementation; actual GPU parity and GAS remain open under II-B/C.

## D25 — Диагностический эталон MG01

Для M04–M14 обязательны численные probes и реальные GPU AOV: geometric/shading Normal, Tangent, Bitangent, Handedness, Metric UV, Object/World Position, Body/Surface UID, Material Slot UID/number, transient owner, POINT/CORNER RGBA/mask. Сценарии independent shared-mesh instances, multi-body, sharp/smooth, seams, retessellation, nonuniform/mirror, explicit stale/missing rejection. Точное значение независимо от цветовой легенды; CPU reference и GPU readback сравниваются в одинаковых координатах/единицах с явным допуском и build/profile/revision/fence. S109_34 MG01 CPU-only и MG01R separate Uniform raster candidate; AOV/DXR/GAS transport not qualified. См. Master Plan D25.

### D25 — RW RELAY / S110_34

RELAY /1: стандартный замкнутый образец с девятью ролями, hard/smooth, bore и corner UV seams; reference chart density-independent, не изометрический unwrap. Региональный compiled raster smoke использует тот же mesh, три owner rows и два экземпляра. Это не доказательство semantic UID/GAS/AOV/DXR.

S152: Layered Coat Transmission & Build Hygiene source candidate. Canonical Coat Color (22) and Coat Darkening (26) U/F/D; exact scalar/RGB resource admission and reduced projection. Shared reciprocal two-leg RGB transmission with refracted-angle path-length approximation; bounded substrate darkening estimate, not true internal multiscattering. Top coat reflection remains untinted. Raster/Reflection approximate direct and IBL attenuation, DXR applies RGB attenuation to base BRDF without changing proposal PDFs; RR/NRD use representative-angle approximation. Existing scalar guide layouts and optical RAW107 restrictions retained. Independent normals, full energy compensation and full White Furnace remain open. Owner logs: compiled_material_packet 5/5 PASS; default all-targets FAIL (bridge crate root and feature gates), 13 unique warning sites addressed in S152. No global warning suppression. Both default and production feature builds require owner verification.

S151: Unified Anisotropic Shading & Directional Context source candidate. Canonical Specular (7) and Coat (24) anisotropy U/F/D; independent Uniform explicit-world tangents (38/40) or geometry context. Base/Coat share final shading normal; normal overrides (37/39) remain unsupported when active. OpenPBR axis parameterization with finite .0016 width floor, correlated Smith, anisotropic visible-normal sampling and matching full/dedicated proposal PDF; isotropic branch preserved. Project tangent on NormalTS result, use context or stable normal-only basis if degenerate. Raster/Reflection direct GGX and approximate three-tap isotropic-prefilter IBL; receiver-side SSR retains isotropic approximation. RR/NRD scalar RMS-alpha projection, no buffer layout change; disable isotropic polished-mirror replacement for anisotropic base. Opaque-only, RAW107 strict context and isotropic optics unchanged. No new public ABI or V8 slots. Matched native/DXIL rebuild and GPU/numerical qualification required. Independent Coat normal, textured directions, complete OpenPBR and native/GPU gates remain open.


### S221 — native prerequisite (partial, no contract or ABI expansion)

Validate actual expanded source corner positions/order and authored UV units, mesh/primitive/corner ranges, staged TLAS instance descriptor/BLAS identity, packed regional material owner rows and immutable stream reuse by exact byte/generation identity. Native fenced receipts do not prove numerical GPU context. Stable MAS semantic UID, general GAS rates and independent base/coat GPU AOV remain required by CLOS-4. S220 HLSL preserved, S221 Windows/GPU qualification pending.

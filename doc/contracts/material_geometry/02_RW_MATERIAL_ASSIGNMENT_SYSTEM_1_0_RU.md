# RW Material Assignment System (MAS) 1.0

**Редакция:** 1.0 · **Дата:** 2026-12-07 · **База:** RC358 (пользователь подтвердил работу исправлений I-A).
**Статус:** утверждённый пользователем целевой архитектурный стандарт Master Plan 5.3 (2026-12-07). Исполняемые схемы и бинарный ABI подлежат техническому freeze в соответствующем блоке; RC358 не реализует этот стандарт целиком.
**Scope:** документация. Код, схемы, GPU packet и данные RC358 не изменены.

## 1. Решение
Material Set — таблица семантических назначений, а не PBR-нода. Один Object может иметь много Body, Surface и Face Regions; каждый может использовать отдельный material. Material Composition вычисляет свойства поверхности, MAS выбирает материал для точки/грани. Не превращать Multi/Sub-Object в giant shader switch и не делить семантический объект на отдельные объекты ради материалов.

## 2. AS-IS
`engine/rw_kernel/src/body_set.rs`: `BodyRecord.body_uid`, `material_bindings: Vec<Value>` (не типизированная сквозная реализация). `geometry_builders.rs::build_body_set` объединяет mesh через append; `lib.rs::Mesh` vertices/faces. `sdk/rw_render_contracts_0_8/rust/src/wire.rs::WireMesh` positions/indices + optional authored UV/frames. Текущий render appearance assignment object→material. `sdk/rw_material_contracts_1_0/src/lib.rs::Target` уже содержит HostObject, MeshPart, SurfaceGroup; это DTO, не доказательство поддержки multi-body GPU. Использовать как prior art; не создавать конкурирующую authority.

## 3. Identity и target
- Material UID: stable semantic material; внешняя ссылка = existing ResourceRef с acceptedRevision, а не display name/path.
- Slot UID: stable within Material Set; Slot ID: локальный дискретный номер (UI может показывать 1,2,…); runtime index uint32, actual limits после II profiling. Slot UID authority, не порядковый индекс.
- Object/Body/Surface UID: existing semantic identity; persistent face ID только для Editable Mesh. Triangle ordinal только transient evaluated mapping.
- GPU material record index / export index временные, не persist. G4 SurfaceID отдельный namespace, не Material Slot ID.

## 4. Conceptual DTO (candidate; не schema RC358)
```json
{
  "objectUid":"obj_equipment",
  "defaultMaterial":{"kind":"LOCAL","materialUid":"mat_steel"},
  "slots":[{"slotUid":"slot_cover","slotId":1,"name":"Cover","material":{"kind":"LOCAL","materialUid":"mat_aluminium"}}],
  "assignments":[{"target":{"kind":"BODY","bodyUid":"body_cover"},"slotUid":"slot_cover"}]
}
```
Ровно одна canonical запись для target в данном context. Приоритет: explicit face/region → semantic surface → body → object default → существующий Default Neutral только при **отсутствии назначения**. Instance override переопределяет **ссылку слота** после разрешения target, не конкурирует с surface selection. Unknown/missing explicit material/target — diagnosis, не default. Неоднозначные overlaps одного приоритета reject. Slot delete с consumers требует явного reassign/unbind. Duplicate/Copy сохраняет независимые назначения с deterministic UID remap; shared material refs остаются shared. Nested instance lineage ordered UID path. Save/Undo/Redo atomic в existing scene authority; material assignment не меняет Material definition.

## 5. Геометрический результат и adapter
Canonical evaluation result содержит соответствие triangle→semantic surface/body→slot UID (или validated компактную section representation с эквивалентной полной coverage). Corner/face counts и bounds проверяются. Renderer адаптирует в raster sections/index ranges, RT primitive/material lookup; GLB primitive material index при экспорте. Integer/discrete, никогда interpolated float color. Не загружать полный dense buffer, если sections/constant slot достаточно; конкретный transport выбирается после profiling. Учитывать multiple geometry descriptors, primitive offset, instance index и winding reorder. Один mesh/BLAS может использовать разные material sets экземпляров.

## 6. Provenance
Переиспользовать `semantic_topology.rs`, `topology_provenance.rs`, `extrude_topology.rs`; проверить BodySet append/offset/boolean lineage до freeze. Top cap при смене tessellation остаётся Top cap, не Triangle 45. Boolean policy: surviving source surfaces наследуют однозначно; generated cut surface получает explicit operation role/default, conflict diagnostic; не считать все output faces автоматически стабильными. Deleted / ambiguous → MISSING / AMBIGUOUS / REPROJECT_REQUIRED. Сохранять binding даже при temporary unavailability для recovery. No silent nearest rebind. Paint/editable topology отдельно (03).

## 7. Visibility implications
Материал с transmission при opacity=1 может оставаться traversal-opaque (intersections нужны для refraction); alpha coverage требует non-opaque path. Slot assignment и instance override меняют visibility classification; conservative per-geometry/per-instance policy, mixed geometry при необходимости nonopaque. Если флаги BLAS меняются, возможна rebuild/refit согласно actual DXR constraints — не обещать нулевой AS cost. Geometry positions/indices не перестраивать только от смены материала. Не путать AS identity и geometry shape identity. Согласовать с 05 Full Material.

## 8. UX
Object material panel: All / Body / Surface selection, list slots с preview/name, assign selected, select by slot, clear assignment, replace slot material, reveal source. No mandatory Multi/Sub material node, no global IDs. Assignment authoring живёт в scene/geometry facade, Material Editor управляет definition. Existing simple single-material workflow remains one action.

## 9. Gate
M04–M08, M14: four bodies, cap/side, retessellate, boolean provenance, two instances with override, default neutral, undo/save/open, triangle alignment in Raster/RT/GLB. Exact invalid targets, slot reorder, delete, unassigned. Native proof before accepting new versioned render wire. G4 target export отдельный адаптер, не reinterpret legacy RGBA.


## S107_34 — candidate implementation boundary

ObjectRecord extension rwMaterialGeometry stores regional slots, body/surface assignments and overrides; object default stays in Appearance. Exact semantic target checks, transaction/history, copy remap and managed project catalog membership. Transient owner indices are not saved. CPU section receipt only; GPU/GLB reject rather than lose assignments.


## DEV_34 / S108_34 — candidate transport evidence (не утверждение ABI)

Региональный кандидат хранит один WireInstance на объект, общие meshes, компактные contiguous spans, отдельную таблицу material owner и точный SHA-256 FP32 mesh carrier. Descriptor-local primitive преобразуется с явно проверенным first_triangle; не по GeometryIndex. C++ oracle проверяет адресацию, не выполняет D3D12 raster/DXR. GLB encoder-кандидат только для явно разрешённых Uniform Base Color / Metalness / Roughness, общие shading vertices и index ranges, без подстановки этого профиля вместо full material. Обычный export и renderer остаются fail-closed. Диагностический scene.material_geometry_prepare не авторизует project catalog.


### S175 — scene emitter staging (source candidate)

S175: Scene Photometric Emitter Staging (II-A source candidate). Real admitted RegionalScenePlan/MAS world-space triangle areas (mm to m), shared mesh independent instances, regional material owners, transformed winding, explicit degenerate counts, bounded expanded-triangle traversal and emitter allocation. Uniform physical EDF/coat uses existing SDK exitance; explicit reference owners or Pilot-authorized graph/PCS resolved Uniform candidates (fully covered, Fuzz/Thin Film proven zero). Unknown or spatial required lanes are not zero and never substituted by retained local opacity. Implicit neutral is distinguished. Candidate light-source CDF by photopic flux, square-root barycentric uniform triangle sampling, area and conditional front-facing solid-angle PDF, directional one-sided EDF and explicit reference-white comparison. Exact original instance/triangle/owner IDs; no visibility, BSDF/MIS, light contribution, shader buffer, photometric scene calibration or production admission. Source and geometry revision checks; read-only collapsed scene Diagnostic, no new Material Graph ports or persistence. One-sided geometric winding and S174 single-pass coat approximation are deliberate scope; sums are only for measured explicit or proven Uniform subset, not total scene output. Legacy emission and Studio Lights/HDRI untouched. No ABI layout, Cargo.lock, document format or Master Plan decision change. All 110 acceptance cases retained; no promotion.


### S176 — direct illuminance and cosine MIS reference (source candidate)

S176: Scene Direct Illuminance & Cosine MIS Reference (II-A source candidate). Extends the S175 admitted MAS emitter subset with deterministic 2–1024 sample direct illuminance in lux, explicit receiver position in mm and normalized supplied normal; independent SplitMix64 light and cosine streams. Uses the existing flux CDF, area-to-solid-angle PDF and directional single-pass EDF. Open-segment two-sided FP64 geometric visibility against all nondegenerate instance triangles, excluding the exact sampled instance/triangle and endpoints within 0.00001 mm. Geometry-only opaque policy explicitly ignores material opacity; no alpha, transmission, participating medium, watertight/coincident-edge guarantee or BVH. Backface, blocked and no-source samples remain in the denominator; unknown material emitters remain unqualified, not zero. Optional one-light/one-cosine power heuristic beta 2; nearest geometric hit, exact reciprocal PDF by original instance/triangle and no owner-level PDF substitution. Cosine proposal is not a material BSDF. FP64 online RGB and photopic Y means and empirical standard errors, independent sample partitions, explicit subset scope. Worst-case 8 million triangle tests including both techniques; cancellation in authorized worker and bounded synchronous explicit diagnostic. Read-only opt-in existing Photometric Diagnostic with request/receipt and stale snapshot validation; no graph ports, persisted scene settings, legacy radiance conversion, scene calibration, production/GPU admission or ABI changes. Spatial F/D scene emitters and GPU light transport remain open. All 110 acceptance cases retained; no promotion.


### S177 — authored UV spatial emitter sampling (source candidate)

S177: Authored-UV Spatial Emitter Sampling (II-A source candidate). Selected real MAS material owner, world-space area proposal over all its nondegenerate instance triangles, explicit per-corner WireAuthoredUv (METRIC_METRES x 1000 or NORMALIZED x reference_mm); preserve seams, negative/repeated UV and independent instance world area. Complete authored UV coverage required before drawing; no implicit planar/world projection. The constant unit-exitance EmitterPlan is used solely as an area proposal, not as the material EDF or a measured flux. Exact actual discrete triangle probability, area PDF and front-facing solid-angle PDF. Common batch of 2–1024 seeded coordinates fed to the existing sealed Material IR point evaluator, with one shared sampler implementation for both grid and arbitrary points. Native selected-property closure, Pilot exact leases/module checks, effective AUTO/ON/OFF, no fallback on missing selected sources. Physical Fixed samples the real FP32 base mip, physical Dynamic maps after sampling, ordinary normalized F/D uses uncompressed base-level metric reference; Uniform stays FP64. Five paired lanes (emission luminance/color, coat weight/color/IOR) plus proven Uniform opacity 1, Fuzz/Thin Film 0. Single-pass Coat model retained. Owner flux estimated as mean(exitance/area_pdf), independent directional direct illuminance with and without two-sided opaque geometric blockers, FP64 mean and empirical standard errors. 8 million worst-case triangle tests; cancellable worker; selected owner only, no scene-wide spatial CDF, spatial MIS, BSDF, GPU LOD parity, scene photometric calibration or GPU admission. Optional read-only action in existing Diagnostics, strict new receipt, stale scene/project rejection; no Material Graph ports, persisted settings, shader/ABI/Cargo.lock changes. Uniform S175/S176 routes unchanged. All 110 acceptance cases retained; no promotion.

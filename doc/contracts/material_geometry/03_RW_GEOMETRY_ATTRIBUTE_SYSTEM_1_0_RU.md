# RW Geometry Attribute System (GAS) 1.0

**Редакция:** 1.0 · **Дата:** 2026-12-07 · **База:** RC358 (пользователь подтвердил работу исправлений I-A).
**Статус:** утверждённый пользователем целевой архитектурный стандарт Master Plan 5.3 (2026-12-07). Исполняемые схемы и бинарный ABI подлежат техническому freeze в соответствующем блоке; RC358 не реализует этот стандарт целиком.
**Scope:** документация. Код, схемы, GPU packet и данные RC358 не изменены.

## 1. Решение
Vertex Color — один typed geometry attribute, а не специальный material format. Атрибуты описывают данные geometry/instance, их домен, encoding, interpolation, semantic and provenance. Geometry/material slots — отдельные дискретные данные. Использовать существующие authored UV/frames transport principles, не создавать вторую mesh authority.

## 2. AS-IS RC358
`WireMesh` optional authored_uv/frames (sdk/rw_render_contracts_0_8/rust/src/wire.rs); `MaterialVertex` position_mm, normal, uv_metric, tangent (`engine/rw_kernel_gpu/src/material_mesh.rs`). В проверенных структурах нет color stream. `Mesh` vertices/faces; GLB export needs independent full audit. Наличие authored corner UV/frames — прецедент, не доказательство Vertex Color. Сохранить metric UV0, MikkTSpace conventions, chart/tangent parity, handedness, corner ordering.

## 3. Descriptor contract (conceptual)
```json
{"attributeUid":"attr_dirt","name":"Dirt","semantic":"mask.dirt","domain":"CORNER","dataType":"FLOAT32","arity":1,"encoding":"LINEAR_DATA","interpolation":"LINEAR","unit":"1","revision":2}
```
Descriptor отдельно от typed immutable payload + element count/stride/byte length/hash + topology/instance association. Validate finite, arity, domain element count, permitted interpolation, units, bounds, exact revision, size/budget, checked arithmetic. Attribute identity stable UID + owning mesh/object context; aliases for UI only. Standard semantic registry immutable by version; user attributes namespaced, no implicit interpretation by name alone. Unknown required attr → error. Optional missing attr fallback only explicit per consumer descriptor; no zero/white assumption unless declared. No unsupported attribute silently dropped on export.

| Domain | Cardinality | Examples |
|---|---|---|
| POINT | vertex count | shared smooth color, weights |
| CORNER | polygon/triangle corner count (explicit evaluated topology) | discontinuous color, UV, normals |
| FACE | evaluated face count, authoring stable IDs separately | masks, discrete slot |
| EDGE | edge count with stable topology | reserved edge data |
| BODY / OBJECT | stable semantic target | constant regional data |
| INSTANCE | effective instance lineage | variation, instance tint |

Initial transport II: POINT/CORNER color/mask, FACE discrete slot via MAS, instance data proof if needed. Other domains reserved until actual producer/consumer and test, not advertised as supported. No universal arbitrary GPU attribute heap promise.

## 4. Semantics and interpolation
Color linear-sRGB (explicit source transfer), RGB/RGBA, alpha linear; normalized masks 0..1. Float data may be signed/HDR if descriptor permits. Normal vectors normalized after interpolation in correct space; tangent handedness discrete. Point/corner smooth color uses perspective-correct raster or barycentric RT, same triangle/corner order. Discrete integer IDs flat, never gamma, averaged mips or lossy BC. Face-constant values same for all corners. Corner discontinuities preserved via vertex duplication or separate corner stream adapter. Numeric precision/packing choose after reference oracle; first float32/explicit UNORM8 or 16; not silently quantize. Position units use existing host basis, change exactly once.

## 5. Attribute use and authoring
Material node family Vertex Color / Attribute / Geometry Context, typed outputs R,G,B,A, Color, Mask as appropriate. No automatic multiplication into base color internally; explicit connection. Same material on many instances reads each geometry's attributes. Generate masks from geometry in IV, bake/export explicitly; do not require a new texture per object for color-only variation. Paint tools deferred until retention/reprojection policy: analytic surface parametric coordinates/provenance, editable mesh stable vertex/corner IDs, procedural field re-evaluation, topology change explicit reproject with uncertainty, stale/missing status. No paint loss on tessellation or auto nearest assignment. Undo/Save exact snapshot.

## 6. G4 compatibility / target profiles
[RW_SHARED_MODULE_SYSTEM 0.2](../../references/RW_SHARED_MODULE_SYSTEM_0_2_REFERENCE.md) G4: COLOR_0.R=SurfaceID/255, G=Damage, B=Dirt, A=Wet. Preserve unchanged in that target adapter. General glTF COLOR_0 is linear color multiplier, not generic masks. Distinguish STANDARD_GLTF and RW_G4 export/import profiles; never infer from byte pattern. For G4 packed ID, require triangle-constant R, duplicate corners as necessary; G/B/A remain interpolated masks. Material Slot ID independent from Surface ID. If slot→G4 SurfaceID mapping needed require explicit palette context/validation; fail overflow/unknown, never mod 256. Standard GLB splits material primitives and exports COLOR_0 where it means color; custom named attributes unsupported by target report or explicit extension. No generic reader may reinterpret packed G4 as albedo silently.

## 7. Invalidation and cost
Attribute-only edits invalidate attribute stream, shading history and bake keys if dependent; reuse geometry/BLAS when actual AS inputs unchanged. Opacity classification changes can affect AS flags even if only attribute changes. Material evaluation/compile key independent of runtime values; geometry context layout/requirements included where codegen uses them. Budget vertex/corner streams separately, test large mesh memory, upload, residency, index alignment. No allocation of all reserved domains per vertex. Preserve immutable FINAL snapshots, cache/fence/cancel.

## 8. Gate
M09–M14: triangle RGB barycentric oracle, corner seam, RGBA mask Blend, two instances, no color auto multiply, missing required/explicit optional default, save/open, geometry edits, GLB standard vs G4, invalid count/hash, raster/reflections/RT/FINAL. Vertex Paint itself is IV scope, not claimed in II.


## S107_34 — candidate implementation boundary

Candidate inline FLOAT32 payloads only: POINT/CORNER linear RGBA or normalized Mask, LINEAR interpolation, exact SHA-256 of ordered f64-mm geometry and typed little-endian payload. Limits 16 attributes, 256 KiB typed/object, 1 MiB typed/document, 128 attached objects; raw JSON 2 MiB/object and 4 MiB/document. Geometry edit retains stale pin and explicit reprojection requirement. Not final large-stream carrier.


## DEV_34 / S108_34 — candidate transport evidence (не утверждение ABI)

Региональный кандидат проверяет точный F64 geometry pin перед переносом в FP32 carrier и точный payload SHA-256. POINT/CORNER Linear RGBA / Mask упакованы в отдельный ограниченный массив f32 (1 MiB, 2048 атрибутов). Барицентрическое CPU чтение без переупорядочения треугольников; GPU GAS resource transport и graph input ещё не реализованы.

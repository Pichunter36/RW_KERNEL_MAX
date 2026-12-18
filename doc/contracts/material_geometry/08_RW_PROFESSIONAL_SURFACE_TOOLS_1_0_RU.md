# RW Professional Surface Tools 1.0 — BLOCK IV

Нормативное направление 5.3, техническое проектирование до IV. [Master Plan](../../architecture/MASTER_PLAN.md) §5.5; [GAS](03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU.md), [MAS](02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU.md), [SC](04_RW_SHADING_CONTEXT_1_0_RU.md), [Surface construction](../../architecture/RW_SURFACE_CONSTRUCTION_1_0_RU.md), [Native surface contracts](../../architecture/RW_SURFACE_NATIVE_IMPLEMENTATION_CONTRACTS_1_0_RU.md). Не реализовано в RC358.

## 1. Source families and domains
| Family | Output / quantity | Context and oracle |
|---|---|---|
| Direction / facing | Value or Mask, dimensionless | explicit object/world normal or axis; dot product reference |
| Height / position | Length mm / coordinates | chosen frame, not normalized bbox unless explicit |
| Edge distance | Length mm | semantic edge vs tessellation edge; exact known primitive distance |
| Curvature / cavity | signed curvature or qualified mask | radius/scale/neighborhood and boundary policy; sphere/plane/concave fixtures |
| Wear / dirt / detail | typed mask/color/height | composable ordinary operations; declared seeds and scale |
| Paint | color or data mask | POINT/CORNER or stable surface-parametric authoring domain |

Do not infer all fields from normals alone. Geometry-dependent precompute and shading-time evaluation distinct; if requires neighborhoods, declare producer, validity and topology identity. No implicit AO bake or geometry replacement. Missing source diagnostics, explicit optional default only. EDGE/BODY/INSTANCE domains activated only after count/mapping tests. Curvature unit and sign pinned in descriptor, no conflation with visual mask.

## 2. Attribute lifecycle
Procedural attribute = stable UID + typed recipe + source revisions + coordinate/domain policy + dependency hash. Cache by demanded attributes, shape topology/geometry and active parameter values; transform invalidates only world-dependent evaluation. Authored paint: stable editable vertex/corner IDs or semantic parametric surface UV; no nearest-index reuse after topology changes. Preview brush strokes transient, one committed stroke one Undo; cancellation zero writes, selection & DIRECT unchanged. Explicit reproject candidate with missing/ambiguous diagnostics and preview; source retained until accept; failure no mutation. Paint and material assignment independent; discrete IDs never brush-interpolated. Attribute edits update geometry attribute streams/history, AS only if classification requires. Freeze all attributes in FINAL. Export standard GLB vs RW G4 explicit, no destructive packing in project.

## 3. Deliverables
Existing UI facade for context sources, paint controls, visualization, diagnostics, reuse via Modules/Generator where context explicitly declared. Native source descriptors, evaluated payload, unit/space metadata, import/export capability map, numerical fixtures, actual scene samples and training assets. No new scene store/host. Technical choice of geometry algorithms, paint storage and native wire extensions reviewed before code.

## 4. Acceptance (NOT RUN)
T01 direction/height and edge distance on rotated/scaled analytic primitives; T02 curvature/cavity with analytic oracle and supported/unsupported topology; T03 procedural Wear/Dirt/Detail on multi-body, deterministic reevaluation and all renderer targets; T04 paint RGB/masks and corner seam, cancel/undo/save; T05 retessellation + explicit reprojection/deleted/ambiguous geometry, no silent loss; T06 export G4 and standard GLB plus attribute-only invalidation/VRAM and immutable FINAL. Existing D01/D02, R/E, C coverage repeat. No blanket promise of arbitrary remesh paint retention.

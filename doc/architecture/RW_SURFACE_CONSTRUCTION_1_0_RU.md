# RW SURFACE CONSTRUCTION 1.0 — mathematical reference

Analytic shape, pattern, mask, SDF, distribution and profile semantics. Existing native algorithms are preserved. Authoring, resource and library policy is governed exclusively by [Master Plan 5.0](MASTER_PLAN.md) and [contracts 01–08](../README.md). Technical candidate details below are not an additional roadmap or frozen authoring schema.

## 4. Semantic value model (SC-0 candidate)

| Тип | Смысл | Представление |
|---|---|---|
| `F.float` | произвольный скаляр | float field |
| `F.mask` | coverage/weight [0,1] | scalar field с инвариантом |
| `F.sdf2` | sampled signed/implicit distance field, negative inside | scalar mm + distance quality |
| `F.height` | физическая высота относительно reference plane | signed mm scalar |
| `F.uv` | UV | vec2, отдельная семантика от произвольного vec2 |
| `F.vec2`, `F.vec3` | общие вектора, DATA | float components |
| `F.color3`, `F.color4` | linear RGB / RGBA | float components, alpha contract |
| `F.normalTS` | tangent space normal | unit vector, existing convention |
| `F.id` | discrete instance/cell identifier | integer, invalid sentinel, nearest only |
| `S.shape2` | immutable analytic/implicit shape program | typed DAG handle, NOT JS function |
| `S.path2` | метрическая траектория | bounded segments / curves |
| `S.instances2` | source shape + stable placements | transforms, IDs, bounds, seed namespace |

Uniforms (`U.*`) отдельно от spatial values. Разные semantic types могут использовать общий физический buffer, но не один неразличимый wire type. SDF и Shape — не синонимы: Shape является процедурным объектом, SDF — измеренным/семплированным полем или его implicit approximation. Порт Shape не принимает raster field. Не создавать неявные conversion edges. Explicit conversions: Shape to SDF, Shape to Mask (coverage), SDF to Mask, Mask to SDF, Mask to Scalar, Scalar to Mask (range/clamp policy), Mask to Color, Scalar to Height (range/reference), Height to Normal. Для Mask/Color/Height контракт интерполяции и диапазона различается. Generic Math не должен сам менять units или обходить invariants; explicit typed overloads только после tests.

### 4.1 Units / coordinate model

Physical Tile width/height mm, pixel center sampling, origin/axis/UV orientation frozen against existing Normal/Compiler ABI; rotation degrees в UI, native radians внутренне. Width/Height вместо halfSize, Diameter или Radius — одно авторитетное значение, другое derived. Independent tile aspect; circle must stay circle in physical mm. Periodic/Clamp/finite boundary явно, no accidental wrap. Pixel-space filters остаются для image processing; metric operations — отдельный смысл. Finite input validation, отрицательные размеры запрещены, degenerate geometry diagnostics. Для 0–1 masks clamp только в именованных saturating ops; не скрывать clipping production color/height.

### 4.2 Distance quality

`EXACT` — доказанная аналитическая евклидова дистанция; `IMPLICIT` — знак/zero contour, distance magnitude not guaranteed; `SAMPLED` — дискретизация с known grid; `REINITIALIZED` — distance к дискретному восстановленному контуру с оценкой погрешности. Качество и metric frame участвуют в semantic plan/cache. Hard Boolean min/max обычно сохраняет область, не гарантирует true distance в overlap; Smooth Boolean, anisotropic scale, morph, warp снижают гарантию. Uniform scale корректирует distance; rigid transform сохраняет её. Offset/Profile with mm require suitable distance quality; explicit Redistance or diagnostic, не молчаливое обещание точности. UI показывает только значимые ограничения. SC-0 фиксирует точный metadata contract и tolerance.

## 5. Hybrid native execution

Analytic DAG (primitives, transform, boolean, arrays) вычисляет signed function/coverage в физической точке; materialization происходит только в нужном raster output или при raster-only operator. Raster domain (image, noise, filters, morphology, color, normal) использует existing evaluator. Единый Rust planner валидирует types, bounds, recursion, resolution, dependencies, execution budget и materialization edges. No JS evaluator, no second renderer, no executable code from Recipes. Immutable node definitions/handles, common subexpression sharing, bounded CPU evaluation, cancellation; preview cache exact semantic key + settings + source digest. Presentation fields не входят в semantic hash. Production generation independent from preview cache; reuse exact inputs only. Raster transform explicit resampling, no claim of restoring analytic shapes. Array of raster mask/image отдельный sampling contract (interpolation, outside, overlap). Mask to SDF = EDT, не vector reconstruction.

SC-0 proof сравнивает analytic CSG/arrays vs fixed-grid baseline и определяет materialization plan, lifetime, memory. SC-2 implementation — within `rw_texture_engine`, modules например `shape2`, `distance`, `array`, `profile` (кандидаты, не дублировать engine). SC-0 согласует limits на shape depth, instances, expanded composite nodes, samples, memory, jobs; не выдумывать 4K throughput. CPU first; SIMD/parallel/GPU only after measurement, RT contention respected.

## 6. Shape library

Один primitive kernel для mask/shape variants. MASK SHAPES — быстрые coverage outputs (вариант factory / composition с explicit rasterization); SDF SHAPES — shape program для дальнейшего конструирования + явный sampled SDF там, где он нужен. Не требовать предварительного rasterize для analytic Array. Имена в UI объясняют выход (`Shape`, `Mask`, `Distance`) и compatible picker показывает нужный вариант. Не два независимых алгоритма для Rectangle.

| Primitive | Приоритет / назначение |
|---|---|
| Rectangle, Rounded Rectangle, Chamfered Rectangle | P1 panels, hatch, frames |
| Circle, Ellipse | P1 holes, buttons |
| Capsule / Slot, Line Segment | P1 vents, seams |
| Polygon, Hexagon | P1 fasteners |
| Ring, Arc, Sector | P1 circular features, gauges |
| Triangle, Trapezoid, Diamond | P2 technical forms |
| Cross, Chevron, Star, Arrow, Keyhole | P2 markings; composites if possible |
| Custom Polygon, Polyline, Bezier Path | P2 arbitrary boundaries, paths |
| SVG Shape, Text Shape | P3 safe data import, outline/text dependencies, no scripts |

Inspector: Position XY, Width/Height or Diameter, Rotation, Radius/Chamfer, Pivot, optional Feather for mask, units visible. Validate corner radii and shape topology, define self-intersection fill rule for custom paths. Shape bounds can exceed tile; explicit clipping at raster boundary. Text/SVG not accepted until font/outline determinism, path limits, security and exact source contracts are qualified.

## 7. Pattern library

| Family | Candidates |
|---|---|
| Regular | Checker, Grid, Stripes, Dots, Cross |
| Industrial | Round/Hex Perforation, Slot Pattern, Diamond Grid, Expanded Mesh |
| Architectural | Brick, Tiles, Running Bond, Herringbone |
| Cellular | Hexagonal Cells, Triangular Cells, Honeycomb |
| Radial | Concentric Rings, Radial Lines, Radial Segments |
| Technical | Chevron, Ribs, Corrugation, Knurling |
| Textile | Weave, Woven Mesh, Braided Pattern |

MASK PATTERNS expose coverage; SDF PATTERNS expose analytic shapes/distance when geometrically defined. Not every pattern is a distance field (Gradient → GRADIENTS; Weave may be Height). Expose Cell/Instance ID, Cell Random, Local UV, Edge Mask only when meaningful. Existing Brick `cellId` pseudo-random scalar must be split into real discrete ID and seeded random, not preserved under misleading name. Parameters: Pitch mm or Count (exclusive authority), line/wall width, element dimensions, stagger, rotation, phase, boundary. Tileability explicit, diagnostic when period does not fit physical tile. Use analytic formulas for regular non-overlap only when proof; neighbor checks for overlap. Shared shape kernels and composite recipes rather than dozens of copies.

## 8. MASK OPERATIONS

All outputs respect mask range. Soft mask semantics are frozen explicitly; these are fuzzy coverage operations, not exact geometric coverage of two subpixel shapes (correlation unavailable). For exact geometric Boolean, combine shapes before rasterization.

| Node | Definition / intent |
|---|---|
| Union | max(A,B) |
| Intersection | min(A,B) |
| Difference | max(A−B,0), directed |
| XOR | abs(A−B) |
| Multiply | A·B, distinct for soft masks |
| Add | min(A+B,1) |
| Invert | 1−A |
| Threshold / Range Mask | explicit threshold/inclusive endpoints, optional transition |
| Dilate / Erode | max/min morphology, metric footprint; pixel option distinct |
| Feather | explicitly named distance feather or blur; not equivalent |
| Outline / Inner Edge / Outer Edge | metric boundary bands, define zero width |
| Fill Holes / Remove Islands | connected-region topology (connectivity, periodic boundary, area threshold mm²) |
| Mask to SDF | thresholded EDT with anisotropic pixel spacing, boundary and empty/full policy |
| Mask to Color | linear RGB lerp between two colors |
| Mask Blend | base, overlay, mask, opacity and explicit mode |

EDT: two transforms for inside/outside, define pixel center vs reconstructed boundary; empty/full no unbounded infinities sent to general filters; explicit sentinel/diagnostic/finite policy. Feather on analytic shapes uses boundary/coverage width; raster Feather cannot recover subpixel geometry. Tests include 0.7/0.5 min=0.5, multiply=0.35, difference=0.2; hard masks, anisotropic grids, wrapped borders.

## 9. SDF OPERATIONS

Negative inside. For shapes `Union=min(a,b)`, `Intersection=max(a,b)`, `Difference=max(a,−b)`, `Invert=−a`, offset outward `d−r`, inward `d+r`. These formulas preserve sign set as appropriate, not universal exact-distance guarantee.

| Node | Definition / intent |
|---|---|
| Union, Intersection, Difference, Invert | hard Boolean |
| Smooth Union/Intersection/Difference | specified smooth kernel with width mm, limit at zero |
| Chamfer Union/Difference | explicit angled transition, not silent smooth blend |
| Offset | signed expansion/shrink in mm |
| Round Corners | actual rounding algorithm, not mislabeled offset |
| Outline / Shell / Annular | distance band; one core with centered/inner/outer modes where equivalent |
| Elongate | parameterized extension with defined domain |
| Mirror | reflect about chosen axis/pivot; copy toggle |
| Translate / Rotate / Scale | inverse transform of query; scale quality rules |
| Morph | interpolation of compatible fields, not exact metric guarantee |
| Clip | bounded region (semantic alias of intersection only if same contract) |
| Redistance | explicit distance reconstruction |
| SDF to Mask / SDF to Height | coverage/profile, mm-aware |

Analytic and sampled variants may share UI names but ports/contracts distinct. No implicit raster→analytic promotion. Smooth/Chamfer/round/morph definitions and geometry errors are proof gates, not already implemented.

## 10. Arrays & Distribution

| Operator | Purpose / priority |
|---|---|
| Linear, Rectangular | P1 vents, perforation |
| Staggered, Hexagonal | P1 shifted arrays and cellular patterns |
| Radial, Mirror | P1 flange, symmetric panels |
| Concentric | P2 multiple rings |
| Path | P2 placement by arc length along bounded path |
| Scatter | P2 seeded, controlled position/scale/orientation |
| Border, Corner, Alternating | P2 derived composites if executable |

Finite array vs infinite tile repeat distinct. Linear modes Count+Pitch, Count+Extent (center-to-center span, not bounding box), Pitch+Extent (defined floor/endpoint), Fill Region, Fit Between Margins (element bounds considered). Count=1 has zero center span; ambiguous input rejected. Rectangular axes independent. Radial Count+Angle or Angle Step; PCD/Radius derived from one authority; full circle no duplicated 0/360 sample, partial sector endpoint policy explicit; Fixed/Radial/Tangential/Alternate orientation. Start angle, pivot, center, suppression indices; per-instance stable identity from array node lineage + lattice index, not pixel or sorted ordinal. Path direction, closure, tangent degeneracy, spacing by arc length defined.

Instances carry source shape, transform, ID, seeded variation; optional local UV, index, random, position/rotation/scale projections. All maps consume same array. Overlap composition policies explicit (union for shape, chosen blend for image/mask); deterministic tie-break for ownership, invalid ID outside, ambiguous ownership for smooth union reported rather than invented. Stable IDs across parameter edits that preserve logical slot, no promise across arbitrary topology change. Expose per-instance random channels independent of resolution. Use bounded nearest candidate search, neighbor checks, bounds/spatial acceleration; never generate N graph nodes for N copies. Suppression and finite range must not be bypassed by cell folding. Limits and worst-case cancellation required.

## 11. Surface Features & Profiles

Unified profile kernel: signed distance or path distance → piecewise/parametric cross section → physical Height + related region masks. Distinguish planar outline rounding from relief bevel. Profiles: Linear, Round, Smooth, Step, Custom curve (bounded knots, interpolation explicit), V/U Groove. Parameters: width, depth/height, radius/slope, reference plane, side, sign. Do not promise angle and width/depth independently if overconstrained; derived values visible.

| Feature | Intent |
|---|---|
| Emboss / Recess | raise/lower area, edge width |
| Bevel / Rounded Bevel | relief transition |
| Groove / Rib | path or outline cross section |
| Panel Seam | gap width/depth, edge radius |
| Raised Rim | band width/height |
| Countersink / Counterbore | nested radial profiles, depth |
| Chamfer / Stepped Profile | explicit section, slopes/steps |
| Weld Profile | path profile + bounded deterministic noise |
| Custom Profile | editable curve |

Output `Height` + Surface/Interior/Bevel/Edge masks as meaningful; defined overlap and zero-width behavior. Height Combine (add/max/min/replace with mask; preserve mm), Colorize, Paint Region, Edge Wear Mask, Cavity Mask, Per-instance Variation. Region = texture authoring, not new BRDF/shader slots. Height to Normal physical derivative using tile mm and sample spacing; no second amplitude multiplier on physical height. Preserve encoding range/offset/unit metadata and exact source for roundtrip; normalized PNG alone cannot restore mm. Height/AO/Mask remain data outputs unless actual native renderer supports corresponding slot. No real holes/displacement/geometry/collision promised from normal map. Existing six PBR roles and 13 semantic outputs remain required (with retyped ports and explicit format validation).


## 5.3 scope note

Current native implementation constraints above remain valid for RC358; target extensions follow [Master Plan 5.3](MASTER_PLAN.md), D11–D15 and the [contract index](../current/CONTRACT_INDEX.md). No blanket permission to replace this module; exact ABI changes in II reviewed before code. RT/FINAL functional optics in II, production quality in VI.

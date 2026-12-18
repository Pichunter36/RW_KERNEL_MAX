# Material & Geometry Integration — acceptance oracles

**Status:** active normative acceptance annex. [Master Plan 5.5](../../architecture/MASTER_PLAN.md) is the sole roadmap. [Acceptance Matrix](../../registers/ACCEPTANCE_MATRIX.json) contains all 110 criteria and [QUALIFICATION](../../current/QUALIFICATION.md) current evidence. No promotion by this document.

## 1. Acceptance scenarios
| ID | Scenario and oracle |
|---|---|
| M01 | Same prepared material/effective values in preview/BEAUTY/RT/FINAL, compare raw typed inputs; existing opaque baseline regressions |
| M02 | Constant/image/generator/composition through UMP facade, exact pinned dependencies, no hidden bake |
| M03 | camera-only orbit no compile; shared material 10/100/1000 instances; p50/p95, RAM/VRAM, cache counters, invalidation |
| M04 | one object four Body/four materials, no geometry split at authoring |
| M05 | slot replacement keeps shape geometry hash; AS changes only if necessary; Undo |
| M06 | cylinder cap/side different materials, same surface provenance |
| M07 | retessellation + boolean valid/ambiguous/missing provenance, no silent remap |
| M08 | two instances with independent overrides, shared material program/geometry where legal |
| M09 | RGB(A) triangle known barycentrics, raster and RT including mirrored transform |
| M10 | corner discontinuity on shared vertex, UV/tangent/color alignment |
| M11 | color channel→Blend Mask, not implicit albedo; same output preview/RT |
| M12 | different attribute values per geometry/instance, same prepared material, history invalidation |
| M13 | standard GLB COLOR_0 + primitive material and RW G4 packed channels exact, reject incompatible |
| M14 | invalid counts/IDs/resources, missing attrs, topology ambiguity, cancellation/restore diagnostics |
| O01 | native property registry and per-target/per-source capability parity; inactive default neutral, unsupported active property hard diagnostic |
| O02 | full/partial Bundle, explicit absent vs zero/default, split/combine/overlay, PCS bind/override and save/open, no legacy slot loss |
| O03 | opacity=0/1 and checker cutout in primary, shadow, reflection, secondary, FINAL; no force opaque misroute |
| O04 | fractional thin surface coverage, threshold/mip policies, convergence/AA, no color fringe, guide/history |
| O05 | opaque-vs-transmission differential fixture (opacity=1/transmission=1 glass, opacity=0 hole), Fresnel normal incidence and angle/TIR oracles |
| O06 | clear slab/wedge and acrylic, Snell, two interfaces, closed medium and inside-camera/nested-medium policy |
| O07 | tinted glass absorption ratio vs measured path length; same reference depth in mm, not object thickness param |
| O08 | frosted glass rough refraction, thin-walled sheet, generator-controlled roughness/tint; no incorrect fixed-texture-only route |
| O09 | cutout/solid dielectric/opaque on separate Body/slots with instance overrides; visibility flags and AS invalidation |
| O10 | Preview, BEAUTY and RT/FINAL capability matrix, explicit raster limitations, raw/denoise guides/history; no silent opaque fallback |
| O11 | coat/anisotropy/normal/height/emission model oracles; advanced SSS/fuzz/thin-film/dispersion/scatter as exact pinned descriptor scope, energy/units, supported target restrictions |
| O12 | physical material Mix vs parameter Blend, endpoint equivalence, normal/frame and categorical rejects, layer energy, no IOR average as closure mix |
| O13 | budgets >8 sampled sources, program/descriptor scaling, pure attribute no dummy image, packet ABI reject, immutable FINAL, stale/cancel/device loss/offline PREPARE |
| O14 | old 5 transparent test assets re-authored as explicit model fixtures without modifying original; reference images/metrics, Windows/Pilot actual run; complete release cleanup/offline incl OIDN |

Acceptance requires real native numerical and Windows/MSVC/DXC/GPU execution, ordinary PREPARE/Pilot, R/U/A/P/B regressions, exact resource hashes, profile and diagnostics. Source check alone not PASS. Record hardware, driver, resolution, modes, seeds, budgets, timing and quality thresholds before running. Different integrators not pixel-identical but property semantics, geometry selection and optical invariants must hold.

## 2. Code boundary
I-B: shared semantic descriptor/PCS/leaf math and existing adapters only. II proposed seams `rw_material_system`, `rw_texture_compiler`, `material_*`/`live_generator_runtime`, render contract SDK, targeted geometry provenance and attribute transport, GPU ABI/admission/material evaluator/DXR visibility and optical paths, actual pass-specific guides. No broad geometry rewrite, no independent Material Host, no renderer lifecycle rewrite, no Pilot/SESSION/CAS/working persistence replacement. Exact before/after producer-consumer map, blocker, alternatives, compatibility and regression for each exception prior to code. No blanket permission from this doc. Versioned executable schemas and typed fixtures as first native design gate.


## D25 — visual evidence

MG01 в существующем Diagnostic + GPU AOV/probe/readback; evidence M04–M14/B09–B13/O13–O14 и применимых U/R. Изолированный CPU reference, отдельный hardware test и actual managed render — три различимых уровня evidence.  никакого promotion на основании source/portable oracle. D23 full functional acceptance after III, technical gates in II; D24 mandatory UI refresh before III. Все 110 критериев сохранены.

### D25 — RW RELAY

RELAY /1 дополняет MG01: portable topology/normal/metric chart and owner addressing; --relay-material real hardware readback обязателен для GPU evidence. Source-only/portable evidence не повышает критерии. D23/D24/D25 unchanged.

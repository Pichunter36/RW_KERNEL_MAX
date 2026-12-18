# RW NATIVE-FIRST COMPUTATION STANDARD 1.0
## D16 · Native-first, not Native-only

**Статус:** обязательное сквозное решение Master Plan 5.3, утверждено пользователем 2026-12-07. Действует для всех существующих и новых модулей RW_KERNEL_MAX, BLOCK I-B–VI и дальнейших расширений. Это стандарт границ ответственности, не поручение переписать работающую RC358, не новая версия приложения/ABI и не разрешение менять защищённые модули.

Основания: [Master Plan 5.3](MASTER_PLAN.md), [PCS 1.0](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md), [Change Boundary](ARTIST_GRAPH_CHANGE_BOUNDARY.md), [Full Material & Graph](../contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md). При конфликте с ранним описанием JS preview применяется этот стандарт для новой реализации; существующие Construction consumers сохраняются до доказанной эквивалентности.

## 1. Принцип

**Native-first, not Native-only.** Авторитетные математические вычисления, типы, ограничения, разрешение зависимостей, lowering, планирование, компиляция и вычислительная идентичность принадлежат нативным специализированным ядрам. UI — фасад: ввод намерения, отображение, взаимодействие, управление запросами и обслуживание. Перенос оправдан единством семантики, проверяемостью и/или измеряемой производительностью, а не самим языком.

| Владелец | Ответственность | Не владеет |
|---|---|---|
| `rw_expression_core` (Rust leaf) | Typed AST, Quantity/Dimension, bounded arithmetic, diagnostics, common numerical oracles | Graph documents, resource IO, geometry, Noise/SDF, optical model, IPC |
| PCS resolver / domain adapters (Rust) | Stable endpoints, control DAG, local/fallback, overrides, exact descriptors, effective values, units on boundary | Canvas, persistence authority, renderer |
| `rw_kernel` (Rust) | Geometry, topology, Construction, provenance, GAS producers | Material shading model, graph UI |
| `rw_texture_engine` (Rust) | Shapes, SDF, fields, generators, texture semantics | Renderer, optical BSDF, session ownership |
| `rw_material_system` (Rust) | Material properties, typed composition, IR, source semantics | Geometry evaluation, UI |
| `rw_texture_compiler` + existing UMP orchestration (native) | Compile/plan/admit, prepared resources, exact identity and cache | New persistence authority, duplicate compiler |
| MAS/GAS/SC native adapters | Material selection, attribute domains/interpolation semantics, stable identity and render contract | UI-owned inference or hidden defaults |
| `rw_kernel_gpu` (Rust/C++/HLSL) | GPU execution, resources, shading context, optical execution, RT/FINAL | Authoring graph storage, UI selection of mathematical route |
| Tauri host / existing Pilot adapters | Authorized lifecycle, request/receipt routing, cancellation, scheduling, persistence via current authorities | A second mathematical implementation |
| JS/TS editor / shared graph UI | Graph view, layout, pointer interaction, edit buffers, text-to-AST projection, commands, native diagnostics/result presentation | Admission, authoritative numerical result, publication identity, solver |

## 2. Mandatory rules

1. One authoritative implementation per mathematical semantics. Reuse existing functions/kernels; don't copy formulas into graph editors, individual panels or new engines. Specialized CPU and GPU implementations are permitted when a shared execution form is impractical: same versioned semantics, explicit precision, common numerical vectors, target tolerances and parity evidence. Do not move GPU kernels to CPU merely to satisfy Rust preference.
2. New PCS uses Rust for DAG/type/quantity/constraint validation, evaluation, actual effective values, exact parameter and component identity. UI may parse a bounded expression text into a typed AST and display native-computed results. Native validates AST, aliases, units and references again. No JS eval/Function or client-trusted hashes. No new parallel JS PCS evaluator, guessed compatibility/defaults or JS-only admission.
3. `rw_expression_core` remains independent leaf, dependencies std/serde/serde_json only; no engine, Tauri, Pilot, FS/network. Construction public facade and v1 AST/math/errors preserved. Reuse by texture/material without introducing dependencies solely for arithmetic. Do not accumulate unrelated geometry/texture/optical math in the leaf. A shared PCS resolver is one implementation, domain adapters keep their own DTO and storage.
4. Resolve an entire admitted affected control closure in native before spatial execution, not once per texel or per elementary operation via IPC. A native domain adapter validates actual ports, permitted sources, constraints and final kernel representation (mm/deg PCS, native radians where declared, binary64→f32 once). Native planner/IR remains final authority for coupled and context constraints.
5. UI computations allowed: presentation geometry (layout, hit testing, pointer deltas, formatting, viewport UI coordinates), edit-buffer checks, non-authoritative transient interaction preview. No semantic bypass. Existing `typed_expression.js` and parser remain for existing Construction consumers; do not expand JS evaluator into PCS. Existing protected interaction routes untouched unless separately scoped and qualified. Local preview may be approximate only if explicitly non-authoritative and final commit is native-validated. Preserve responsive local pointer interaction.
6. New UI features use existing native command seams where possible. No extra host or IPC per Add/Multiply/Divide; group operations at semantic transaction, affected closure, or preparation request level. Bounded payload; send revision/instance/context and edit intent, receive effective values/diagnostics/receipt from native. No UI-owned solver state or shadow authority. Existing cancellation, latest-only/coalescing, request epoch and history remain. Late response must not mutate a newer graph. One semantic commit/Undo, cancel zero writes. Exact future payload changes require producer/consumer review, not mandated new IPC.
7. No requirement to rewrite all JS into TS or Rust, or introduce WASM. WASM is optional future adapter to the same source only if measured native roundtrip is inadequate; separate approval, build/packaging/perf/parity evidence. Do not add new tooling/dependencies speculatively.
8. Cache preparation and effective identity are native-owned. Separate raw immutable revision/content from active compute identity and request receipt. UI may retain presentation cache or memoized native results, never decide admission or reuse on an unvalidated client hash. Preserve exact pinned resources and instance isolation.
9. Performance must be measured: compare identical workload/profile/hardware, cold/warm, CPU/GPU/IPC/serialization, median/p95 latency, peak memory, relevant sample counts. No promised acceleration from language alone. Use native batching and reuse first; no hidden quality reduction, fallback or artificial proof shell.
10. All module changes retain existing authority and public interfaces until a qualified replacement; preserve RC358, Pilot SDK, domain storage, assignment, renderer lifecycle and current GPU ABI until respective approved gate. D16 is not a general refactor license.

## 3. Application by large block

| Block | Required application |
|---|---|
| I-A | Accepted RC358 not rewritten. Preserve shared UI and native thumbnail/preview routes; residual R/U evidence still required. |
| I-B | One Rust expression core/resolver, exact native metadata, existing planners/IR and versioned PCS DTOs; JS facade no new math engine; prove native/Construction parity and bounded batched interaction. |
| II | UMP native authority, MAS/GAS native identity/type resolution, one semantic Shading Context, full Material property/optical execution with qualified CPU/GPU parity; no UI material compiler or alternative cache authority. |
| III | Examples/modules use native capabilities; every final operator/function tested against native behavior; library/editor only projection. |
| IV | Native geometry attributes, paint/reprojection and topology provenance; UI brush/interaction intent; native validation and commits. |
| V | Native material instance/interface resolution and compilation; UI authoring/preview facade. |
| VI | Native/GPU execution, actual target parity and numerical quality; UI Viewer/controls and diagnostics; profile latency/VRAM with existing production lifecycle. |

## 4. Acceptance and audit (mandatory with each block, not extra release)

For all newly introduced/changed modules, record: owner, dependency direction, existing functions reused, execution frequency, request/receipt owner, validation and constraints, precision/units, native source fingerprint and parity tests, performance evidence if latency-sensitive, exact protected-file diff. Review code for domain math in UI and duplicated native paths. Existing preapproved legacy exceptions must be named; no new silent exception. Any needed exception requires explicit scoped decision with regression plan before change.

Map to existing [acceptance matrix](../registers/ACCEPTANCE_MATRIX.json): P02/P03/P07/P08 for PCS native/typed/identity proof; E01 native build, E02 CPU/GPU parity/cancel/stale fence, E03 performance measurement, E04 authority/persistence, E05 code and doc hygiene, R/U applicable regressions. These are additional mandatory subconditions, not a declaration of PASS or a new micro-release. Existing 110 case IDs retained. Source assertions, JS vectors and mocks are not native or hardware proof. Unsupported targets and missing measurements stay explicit.

## 5. Current implementation state

The internal I-B tree contains independent Rust leaf and PCS resolver; existing Construction JS preview remains. This standard freezes ownership, not an executable `/0.4` or `/4` wire revision. No native compiler/Windows/GPU qualification from the present environment; no new release. See [I-B cumulative implementation](../current/IB_PCS_IMPLEMENTATION.md), [HANDOFF](../current/HANDOFF.md), [QUALIFICATION](../current/QUALIFICATION.md).

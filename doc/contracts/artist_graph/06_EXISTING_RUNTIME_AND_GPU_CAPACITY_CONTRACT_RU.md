# 06 — EXISTING RUNTIME EXTENSIONS & GPU CAPACITY CONTRACT 5.1

**История редакции 5.1:** при расхождении целевых требований действует нормативное дополнение в конце документа и новые контракты 09 (PCS) / 10 (Graph Workspace Foundation). Сведения о текущей реализации /0.3 и /3 остаются AS-IS; не считать новым wire или PASS.

## 1. Boundaries

Keep existing RW_TEXTURE_ENGINE kernels/analytic construction and immutable admitted field path; RW_MATERIAL_SYSTEM Material IR planner, composition math and U/F/D; RW_TEXTURE_COMPILER exact typed artifact compilation, semantic mips, CAS; RW_KERNEL_GPU existing D3D12 renderer and execution packet ABI; Pilot session/document/resource boundaries. Do not build a second renderer or replace with browser raster/3D fallback. Reuse verified math and graphics code only if unchanged semantics and tests. Каждый существующий compiler оркестрирует собственный lowering по общей semantic policy; no effect-specific material class, no alternate mutable runtime store.

Execution flow: accepted snapshot → demanded outputs/assigned roots → resource resolver (exact pins) → semantic conversion/domain planner → native typed expressions → U/F/D classification → artifact/program admission → shared packet → fenced renderer. Compiler graph disposable (not saved document), deterministic. Evaluate reachable only, share common expressions by exact identity, preserve fan-out. U = uniform result; F = lattice/analytic source or explicitly chosen fixed material evaluation on a qualified lattice; D = independent sampling/surface-dependent point expressions. Preserve continuous field semantics, avoid forcing independent fields to one bake. Native compiler may fuse operations and eliminate identity conversions; preserve source semantic hashes and output equality. Same operator semantic effect across backends, compare CPU reference vs GPU numeric tolerance.

## 2. Source resolution

Resolve Image, Generator, SYSTEM and SCENE Material, Module and operator outputs через существующие source interfaces с общими semantic descriptors with demand set, descriptor, revision, encoding/domain/frame, verified bytes or native expression. Texture original import metadata includes real channels, color/data/normal semantics, alpha mode, pixel dimensions, content hash. Resolve projection without duplicating images when one format/semantic supports exact use. If a typed artifact needs distinct data format, create qualified derived artifact explicitly, dedup exact identity; no automatic grayscale duplicate by default. Native decoder validates bounds, color handling and resource permissions. Generator demand selects actual used outputs, not all interface outputs. Ordinary Material direct maps use the same shared semantic resolver and explicit override precedence через действующие texture bindings; не заменять их общим графом. Uniform material fast path remains optimization of same semantics, not alternate authority.

For normals: preserve tangent-space basis, handedness, sign, encoding, physical derivative/mapping and normalized output; RNM common-frame qualification, derivative footprints in raster/reflection/RT. No dynamic normal until actual CPU/GPU parity fixtures prove it. Do not repurpose color-sampling format as normal without explicit validated role. Height units mm, normalized height explicit decode. Geometry Context (IV) sourced from actual geometry identity/surface coordinates; edge/curvature/cavity algorithms must declare prerequisites and distinguish approximation. No fake AO/shadows or unqualified physical layers.

## 3. Identity, invalidation and caching

Exact identity includes operator semantics/version, normalized local/exposed values, upstream output keys, source ResourceRef exact scope/library UID/revision/content, relevant unit/domain/mapping/encoding/seed/extent/profile, conversion policy/options, backend capability and compiler/source version. UI name, layout, port presentation, grouping, search and viewport navigation excluded. Mapping change invalidates sample records/affected downstream, not source pixels unless mapping genuinely changes generator evaluation domain. Channel selection invalidates corresponding projection/roots; if shared image artifact unchanged reuse. Uniform/weight change updates records/parameters only where supported. Parameter change in generator invalidates demanded dependency closure, not unrelated output; graph changes recompute reachable roots only. Material fan-out and multi-owner share identical immutable artifacts/programs. No merging independent mutable resources by equal current values. Avoid cache keyed by full scene snapshot where dependency-specific key suffices; snapshot/revision gate still ensures correctness. Retain RC346 FieldCache/ArtifactCache/CAS and exact admission, no second cache. Ни один cache/scheduler rewrite не входит в I; точечный дефект рассматривается по change boundary. Test cache hit even under tight budget still checks admission and lifetime.

| Change | Recompute |
|---|---|
| Layout/rename/group/port toggle | No semantic work |
| Camera/object transform | No material recompilation unless true geometry/context dependency changes |
| Mask constant, color override | Affected value/records and dependent root |
| Generator seed/parameter | Only affected demanded output closure and downstream |
| Source mapping | Sample descriptors/affected dependent programs, not unrelated fields |
| Image revision/encoding | Exact invalidated artifacts and consumers |
| Assignment | Owner table and required root, share existing artifacts/programs |
| Undo/Redo | Resolve exact previous state, reuse cache when valid |

Сохраняем существующий scheduler; его целевой инвариант: one in-flight evaluation per logical target plus latest pending, coalesced input cadence; cancel stale requests, completion validates snapshot epoch/revision. Intermediate Preview explicitly transient; final gesture commit authoritative. RC346 16ms queue is precedent, not guaranteed input→present SLA. Full-quality result follows gesture, no hidden reduction of source resolution; any interactive preview quality clearly distinct and final high profile preserved. Do not make GPU preparation run for selection/browser navigation; requested preview only. Track evaluation, compile, CAS, residency, dispatch, upload, presentation and peak memory. Measure actual end-to-end latency and use telemetry for gate decisions.

## 4. BLOCK II — GPU Runtime capacity (обязательная отдельная задача)

Исходные ограничения RC356: `MAX_SOURCES=8` на global dynamic source table пакета, 32 instructions/program, 64 programs, 20k owner bindings, 112 images / 128 material rows, ~512 MiB packet; field/artifact payload budgets 64 MiB each. Material Packet ABI `0x00030003`. Это исходные числовые ограничения, не measured hardware capacity. Проверить producer/consumer scopes и admission. Baseline authoring limits также сверить (256 generator nodes / 16 outputs / 128 params; scene composition и IR limits действуют независимо). Не переносить лимиты прототипа S13.

1. Воспроизвести в действующем Material Editor и native fixture: два полных независимых PBR источника + отдельная маска и nested Blend с >8 фактически различных sampled sources. Зафиксировать конкретный отказ и resource count; идентичные ресурсы не считать разными для формального теста.
2. Audit execution tables, descriptor heaps/root signature, resource formats/roles, source/program remap, device feature tiers, RAM/VRAM, owner mapping, cancellation and fence. Измерить 10/50/100 материалов, ordinary/composed mix, shared vs independent sources, near/over limits. Зафиксировать baseline latency and memory.
3. Предложить ограниченный design diff: exact dedup/CSE/packing, descriptor table strategy, chunking/residency или иной доказанный вариант; выбрать по измерениям и capability. Явно обосновать изменение ABI (если действительно нужно), обновить producer/consumer вместе, version and strict validation. Не менять renderer initialization, lighting, camera, Viewport/Viewer or Pilot. Не вводить второй renderer/transaction manager.
4. Native admission bounds before allocation, exact source/role/format/payload, preserve accepted state при ошибке, retention through fence. Никакого silent fallback, drop slots, forced bake, hidden resize/downscale. Budget diagnostics сообщают required/available, scope и конкретный способ уменьшить нагрузку. Native scheduler ACK не доказательство GPU Present.
5. B09–B12 обязательны до закрытия II: hardware test >8 real sources, full/partial slots incl normal, independent mapping, nested Blend, multiple owners, 10/50/100 scene, all supported passes and frozen FINAL, resource lifetime, at/over limit, stale/cancel/device loss. Сравнить CPU/GPU semantic values with declared tolerances; измерить p50/p95, VRAM/RAM, descriptor count, upload/dispatch, fence lifetime. Конкретный новый лимит не предрешён. V не заменяет эти gates.

## 5. Existing render and publication lifecycle

Пользуемся существующим material admission and assignment path. Default material всегда присутствует в штатной сцене, в том числе с нулём назначений; не добавлять зависимости назначения от нового ACK. Сохранять обычные SYSTEM/SCENE materials, lighting, Viewer, FINAL and geometry behavior. Render failure uses existing diagnostics/accepted-state policy; при недостаточной гарантии сначала воспроизвести дефект, согласовать минимальное исправление, не вводить общий Host/graph transaction. Preview и supported renderer passes используют квалифицированное значение; FINAL frozen snapshot через действующий механизм. Pilot document/resource authorization, SDK, save/open/CAS and publication unchanged. Проверить их как regression (E04), не писать новую реализацию.

## 6. Qualification

I: реальное native исполнение небольшого вертикального slice, unchanged GPU ABI. II: full B01–B13, Windows PREPARE, actual GPU proof. Сквозная qualification с финальным повтором в V PROFESSIONAL MATERIAL: wider regression, performance and existing lifecycle. Native source checks/JS mocks не считаются GPU qualification. Source-derived limits не равны production performance. Изменение кода вне listed seams требует согласования 01/09.

**Граница обновления палитры (5.0):** общая семантика применяется ко всей итоговой палитре. Старые authoring nodes/IDs не сохраняются ради совместимости; математические kernels и действующая инфраструктура исполнения остаются. Новые профессиональные генераторы и полное учебное покрытие обязательны в III (05).

## Master Plan 5.1 — нормативное дополнение

I-A/I-B must not change GPU ABI, capacity, renderer lifecycle. Uniform control resolution precedes existing planner and Material compiler; no new per-pixel Control operation or increased GPU demand as design shortcut. Existing runtime qualification and II unchanged.

## Master Plan 5.3 — действующее уточнение

II is Material & Geometry Integration Foundation: one UMP facade, MAS/GAS/SC/FMC, optical RT/FINAL and capacity. Native ABI freeze after exact producer/consumer review, not in I-B. VI production optimization does not defer II functional optics. See [Master Plan](../../architecture/MASTER_PLAN.md), [current contract index](../../current/CONTRACT_INDEX.md), [acceptance matrix](../../registers/ACCEPTANCE_MATRIX.json). 5.3 supersedes roadmap conflicts; AS-IS statements retain original provenance.

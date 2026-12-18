# RW_KERNEL_MAX — MASTER PLAN 5.5 / execution revision 2

**Source build:** `0.7.0-dev.17/R8-RC358-S236_103` · DEV_103 · S236 · F1 authoring preparation scope. DEV_89 targeted engineering/GPU checkpoint PASS; DEV_90 ordinary installation confirmed by owner report. D1–D27, SDK, public ABI, authored formats, Cargo.lock and 110 formal cases unchanged (5 confirmed / 105 NOT_RUN).

## Unified Artist Graph · Material & Geometry · Professional Authoring · RT / FINAL

**Статус:** базовая редакция 5.5 утверждена владельцем 2026-12-12; revision 2 — детализация исполнения по указанию владельца 2026-12-13. Единственный Master Plan; названия и порядок внутренних slices предложены в рамках этого указания. D1–D27, исходные BLOCK 0–VI и 110 acceptance cases неизменны. Детализация рабочих пакетов ниже нормативна для порядка исполнения; не новая версия wire или приложения.

**Принятая историческая база:** RC358 SHA-256 `c8bb1bd512c71dcb4442ab99dd7115425d0532b9067b9ab95d6fb156845a6633`; RC356 rollback `19c87e863e74c37288a3ba1b51d450829202dd246d1e51fc4667037d6f3c8e0d`. S108_34 — исторический owner native QA (605 PASS / 0 FAIL / 7 IGNORED); S201 — актуальный owner native QA (757 PASS / 0 FAIL / 7 IGNORED); S114 owner launch, S118 owner GLASS preview подтверждены, не полная аппаратная квалификация S121.
**Текущая задача:** F1 / S236 DEV_103 — exact authoring preparation scope; F1 exit OPEN. See HANDOFF and QUALIFICATION.

**Owner execution policy (approved 2026-12-18):** accumulate maximum functional progress per delivery while preserving the approved architecture and every accumulated regression. Internal Workbench, source gates and regression tests remain mandatory, not delivery boundaries. Owner Checkpoint only at a large functional-package boundary or a real blocker that cannot be investigated further without Windows/GPU. Update existing documents in place; HANDOFF is a current state snapshot, not a development diary. No old reports, archives, logs or interim plans in new source deliveries. Retain executable regression fixtures and pinned reference data, not historical report copies. No acceptance or technical exit waiver.

## 1. Цель и неизменные принципы

Создать полноценную профессиональную систему конструирования процедурных данных, материалов и геометрических назначений с единым смыслом во всех render targets. Generator создаёт данные, Material определяет физический смысл, MAS назначает материал области, GPU вычисляет отклик света. Материал — результат. Нода — операция. Bundle — данные, не closure. Строгая математика внутри, свободное конструирование снаружи.

1. Два существующих graph editors, отдельные документы и вычислительные домены; общий neutral Graph UI, общая native semantics, никакого нового Graph Host.
2. Local by default, controllable by design: Uniform, Bind, Expression, components, public/internal и overrides.
3. Единая ответственность UMP за подготовку материала; разные стратегии Uniform/Field/Dynamic сохраняются как реализации общего плана, не отдельные authority/cache lifecycles.
4. Material Set выбирает материал Object/Body/Surface/Face. Material UID, Slot UID, discrete Slot ID, Surface UID, GPU index и G4 SurfaceID различны.
5. GAS: Vertex Color — типизированный атрибут, POINT/CORNER, другие домены по capability. SC/Geometry Context — полноценный источник Material Graph, не скрытое умножение albedo.
6. **RW_PBR Surface** — авторское имя; OpenPBR Surface 1.1.2 reference; extensible property registry/Bundle. Opacity ≠ Transmission, property Blend ≠ optical Mix ≠ Layer. Полный оптический фундамент до профессиональной библиотеки.
7. Реальные штатные Preview/BEAUTY/RT/FINAL, точная семантика и открытые target limitations. II реализует оптику, VI завершает production-качество, не откладывая функциональность II.
8. Новая библиотека, 100% фактического учебного покрытия, сохранение математических возможностей, не legacy authored assets.
9. **D16 — Native-first, not Native-only:** [обязательный сквозной стандарт](RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md). Новая авторитетная математика/validation/dependency resolution/compilation/identity — native; JS/TS — фасад. Пакетные запросы, общие численные oracles, сохранение Construction и существующих lifecycle; WASM и массовый перенос JS не входят в план без отдельного доказательства.

10. **Граница Publish Model / Save Revision:** только готовая модель публикуется через Pilot; внутренние Generator/Material/Module форматы и revisions полностью принадлежат RW_KERNEL_MAX. Generic domain IO/CAS остаётся существующим транспортом. См. [контракт 07](../contracts/artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md).

11. **D27:** [RW Smart Bundle System 1.0](../standards/RW_SMART_BUNDLE_SYSTEM_1_0_RU.md) · [RW Smart Property Resolver 1.0](../standards/RW_SMART_PROPERTY_RESOLVER_1_0_RU.md) · [RW_PBR Universal Surface 1.0](../standards/RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md). Sparse semantic Bundle, receiver-owned defaults, AUTO/ON/OFF, explicit source precedence, one physical Surface. D26 запрещает постоянные compatibility profiles и вторую authority. [ONE MATERIAL CONTRACT 1.0](../standards/RW_ONE_MATERIAL_CONTRACT_1_0_RU.md) — единая sparse Surface для SYSTEM/USER/default/library, adaptive execution не меняет модель.

## 2. Архитектура и владение

```mermaid
flowchart TD
  G[Generator facade] --> UI[Neutral Graph UI]
  M[Material facade] --> UI
  G --> PCS[Shared semantic registry / PCS / Smart Bundle]
  M --> PCS
  G --> TE[Texture Engine]
  TE --> R[Exact Generator resource]
  R --> SB[Smart Bundle]
  PCS --> SB
  SB --> PR[Smart Property Resolver]
  M --> PR
  PR --> MS[Universal Surface / Material IR]
  MS --> UMP[Universal Material Preparation]
  GE[RW_KERNEL geometry + provenance] --> GAS[GAS attributes]
  GE --> MAS[MAS semantic assignments]
  UMP --> AD[Render scene adapter]
  GAS --> AD
  MAS --> AD
  AD --> SC[RW_KERNEL_GPU common Shading Context]
  SC --> P[Preview / Beauty / RT / FINAL]
```

| Владелец | Ответственность | Запрет |
|---|---|---|
| Graph UI | Canvas/layout/palette/Inspector primitives/gestures | math, persistence, native evaluator, Pilot IPC |
| Domain adapters | projection, existing commands/history, source navigation | дублирование native math |
| expression leaf | typed AST, quantity validation, deterministic eval | geometry/texture/material/Tauri dependency |
| Texture Engine | native recipe, independent field/shape evaluation | собственный BSDF/scene authority |
| Material System / UMP | shared descriptor consumption, resolver, Surface IR, prepare/cache/admission, resource requirements | geometry mutation, editor-specific prep forks |
| MAS | semantic bindings and slot overrides | shading/closure mix, global numeric IDs |
| GAS / RW_KERNEL | typed attributes, topology provenance | material definitions, G4 as universal format |
| render adapter / GPU | resolved bindings, typed buffers, SC, optical evaluation, residency | authoring/editor semantics, implicit source repin |

D1–D10: [Authoring decisions](ARTIST_GRAPH_AUTHORING_CONTRACT.md), [PCS 1.0](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md), [Graph Workspace Foundation](../contracts/artist_graph/10_GRAPH_WORKSPACE_FOUNDATION_RU.md). D11–D15: [UMP](../contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md), [MAS](../contracts/material_geometry/02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU.md), [GAS](../contracts/material_geometry/03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU.md), [SC](../contracts/material_geometry/04_RW_SHADING_CONTEXT_1_0_RU.md), [FMC](../contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md). [Current execution boundary](../contracts/material_geometry/06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU.md). [Cross-block qualification](../contracts/material_geometry/07_ACCEPTANCE_ORACLES_RU.md).

**Границы:** [Change Boundary](ARTIST_GRAPH_CHANGE_BOUNDARY.md) обязателен. Не менять Pilot SESSION/DOMAIN_FILE_IO/CAS/SDK, единую scene authority, camera/lighting/Viewer/DComp lifecycle, ordinary PREPARE и Default Neutral. Новые данные MAS/GAS и полная оптика разрешены по цели II, не blanket approval на rewrite; точные producer/consumer seams, версии, размеры ABI, тесты и rollback — технический gate перед кодом. I-B разрешает узкую extraction `rw_expression_core` с re-export существующего API. IV/V/VI расширяют только свои утверждённые функциональные границы; выход за них требует явного согласования. Сохранять работающие маршруты до доказанной эквивалентности, затем удалить superseded orchestration.

### 2.1. Версии и совместимость

| Контракт | RC358 AS-IS | Цель I-B | II и далее |
|---|---|---|---|
| `rw.texture.recipe` | /0.3 | /0.4 | сохранить если output contract достаточен; версия только при необходимости |
| `rw.scene.materialComposition` | /3 | /4 | единый Universal Surface definition; coordinated schema freeze II-A, no legacy authoring reader |
| Smart Bundle / Smart Property Resolver | six-slot partial adapters | PCS | D27 semantic 1.0; executable wire/schema freeze II-A; one native authority |
| `rw.generator.graphDraft`, `rw.scene.generatorSources` | /1 | /1 | existing envelope/ownership retained |
| Strict mathematical recipe | /0.2 internal | /0.2 | numerical fixtures retained |
| `rw.quantity.ast` | Construction AST | /1, leaf parity | same native semantics |
| PCS effective identity | old key | versioned PCS key per 09 | UMP/SC keys domain-separated |
| GPU Material Packet | `0x00030003` | неизменен | S129 candidate `0x00030004`, coordinated Rust/C++ revision; reject mismatch |
| Render mesh / assignment | Render Contracts 0.8, Object-level | неизменны | minimal versioned extension MAS/GAS, actual design freeze |

Не сохранять legacy authoring readers ради старых экспериментальных сцен; явно отклонять unsupported schema; не удалять пользовательские файлы. Для уже опубликованных неизменяемых ресурсов — exact revision verification; явный versioned adapter только при доказанной нейтральной эквивалентности и разрешённом cutover. Никакой скрытой миграции или перепривязки.

**Уточнение владельца от 2026-12-08 (DEV_32_R2):** сохранённых сцен нет; обратная совместимость экспериментальных авторских форматов не требуется. Один штатный формат Material `/4`, Generator `/0.4`. Не поддерживать legacy readers, команды Upgrade, параллельные authoring/edit paths или автоматическую миграцию пользовательских сцен. Удалять заменённый код после согласованного переключения всех потребителей; несовместимый формат явно отклонять. Системные поставляемые исходники необходимо заменить/переавторить в ходе cutover, а не превращать их в повод сохранять старые пользовательские reader paths. Сохранить общую вычислительную математику, внутренние transient IR, тестовые численные эталоны, точные идентификаторы активных ресурсов, внешние Pilot/SDK/renderer contracts и критерии приёмки. Не удалять пользовательские файлы и не менять внешние wire/ABI без отдельного технического gate. Material `/3` authoring reader удаляется в DEV_32_R2; оставшиеся зависимости Generator /0.3 — обязательный census/cutover gate до завершения I-B, системная библиотека по плану III.

## 3. Baseline и решение по S1–S13

BLOCK 0: распаковать RC356 в чистый каталог, выполнить штатный PREPARE, обычный запуск Pilot, новый тестовый проект и его контрольное сохранение/открытие. Проверить пустую сцену, Box без назначения, Default Neutral, SYSTEM и обычный Material, смену параметров, оба редактора, штатное сохранение и повторное открытие, режимы viewport/Viewer, lighting, геометрические действия и Undo. Зафиксировать реальные baseline defects отдельно; если RC356 не проходит стартовый gate, сравнить RC355-HF1 и восстановить чистую рабочую базу с минимальным исправлением. Не считать запуск S8 или S11 доказательством baseline или новой архитектуры.

S13 в managed-профиле воспроизводил `RW08_II4_DEFAULT_MATERIAL_MISSING` и `AG_RENDER_FIRST_ACK_REQUIRED` по сообщению пользователя. Не продолжаем ремонт этой ветки: она не нужна для трёх задач. Из S1–S13 допускаются выборочные, заново проверенные на RC356 наработки: цвета общего Canvas, метаданные операторов, conversion vectors, defaults и E01–E11. Нативные модули, общие документы, Host IPC, assignment store, CAS, scene envelope и renderer ingress не переносятся. Отдельный C++ rollback fix — самостоятельный дефект, не часть текущего scope без отдельной проверки и согласования.

Инвентарь исходного аудита RC355-HF1: 178 деклараций Generator (172 static active, 1 dynamic recipe.call, 5 inactive), 512 входов (325 uniform, 20 обязательных UV), 55 строк Material palette, 321 source records (48 builtins, 78 families, 162 presets, 33 modules). 94/172 операторов имели пример в существующей библиотеке. Это исходные данные аудита, не результат исполнения 5.0. Проверить расхождения с RC356 перед переносом. 168/495 из S3 — не qualified coverage.

## 4. Общая семантика (D1–D10)

- Семантика отдельно от транспортного типа: Color/Mask/Value/Shape/Height/Distance/Normal/Coordinates/Instances/Bundle; отдельно unit, domain, encoding/frame, presence. Одинаковый смысл в обоих графах, разные допустимые способы исполнения. Один native resolver с явными rules и diagnostics, UI читает его policy/projection; не две таблицы совместимости.
- Метаданные на `operation@version + port`: label, tooltip, units, defaults, bounds, constraints, local/connected/exposable, primary/advanced; без угадывания по имени порта. Градусы, mm, px, counts, coverage. UI step не округляет данные.
- Smart inputs: edge > сохранённое local > declared default > missing; default UV только opt-in; disconnect восстанавливает local. Color→Mask/Value linear luminance, Mask→Value identity, Value→Mask clamp, Value→Color replicate; packed/physical/normal требуют информации. Конкретная возможность зависит от обоих backend lowerings; неподдерживаемое не объявлять совместимым.
- Material остаётся обычным назначаемым результатом, SYSTEM read-only source; Blend/Overlay операции. Существующий scene-wide Material Canvas без возврата к искусственным scopes. Bundle/Split — представление, не вид материала. Не требовать промежуточный Material, чтобы использовать Generator. Существующий default material и все обычные назначения сохраняются.
- Приглушённые семантические цвета портов и связей, однотонная линия для identity, переход цвета для qualified conversion, neutral dashed для pending; цвета не участвуют в совместимости и вычислении.

## 5. Карта больших блоков и зависимости

| Блок | Результат | Gate |
|---|---|---|
| 0 — RESTORE BASELINE | RC356, исторически принят | R01–R05 historical |
| I-A — GRAPH WORKSPACE FOUNDATION | RC358, рабочая база принята | U01–U08 residual evidence + R |
| I-B — SMART NODES & PCS | квалифицированные управляемые графы и expandable descriptors | A01–A13 core, P01–P08, U/R/E |
| II — MATERIAL & GEOMETRY INTEGRATION FOUNDATION | UMP/MAS/GAS/SC, Smart Bundle + Resolver + Universal Surface; источники, optics и GPU capacity | B01–B13, M01–M14, O01–O14 + отложенные A subcases |
| III — PROFESSIONAL GENERATOR & COMPLETE LEARNING LIBRARY | новый каталог и учебная библиотека | C01–C06 |
| IV — PROFESSIONAL SURFACE TOOLS | geometry-aware authoring, procedural attributes и paint | D01–D02, T01–T06 |
| V — PROFESSIONAL MATERIAL | полноценный authoring, системные материалы/варианты | V01–V07 |
| VI — RT & FINAL RENDER PRODUCTION | качество, скорость, reconstruction, стабильность production render | F01–F09, финальный R/E и cross-block |

Последовательность 0 → I-A → I-B → II → III → IV → V → VI. D22: никаких дополнительных промежуточных пользовательских ревизий ради мелких изменений; в работе накапливаем согласованный функциональный пакет, выполняем локальные проверки, затем одну комплексную Native QA и обычную Pilot-приёмку на границе блока. Если реальный blocker — устраняем его точечно, не расширяя scope. Отдельная поставка только по готовности или явному запросу владельца.  II включает все необходимые optical execution capabilities, включая RT/FINAL baseline, до библиотеки; VI не место первой реализации Transmission. Каждый блок — одна функциональная FULL SOURCE поставка; внутренние этапы — не пользовательские релизы. Только blocker hotfix, rollback или explicit scope revision при реальном дефекте. Все R/E применяются на каждом блоке. Измеримые thresholds утверждаются до замера, не после. Ни одно частичное source/mock evidence не закрывает аппаратный gate.

### 5.1. BLOCK I-A — Graph Workspace Foundation (принята отправная точка)

AS-IS: RC357 исправил taxonomy Shapes/Constant Field, вертикальные подгруппы, общий Canvas и palette gestures, exact Generator navigation и automatic read-through thumbnails; RC358 исправил повторную prepare Composition при orbit и dynamic UV footprint RT. Пользователь подтвердил исправления обоих RC. Сохранять их без повторного рефакторинга. Остаточные проверки: весь визуальный аудит и DPI, исторический Module navigation, dirty/return context, cold/warm/corrupt/unwritable/saved draft PNG, очередь, реальные R/U gates. Перед I-B входная сверка на RC358; не требовать установки новой версии ради сбора evidence. Если конкретный residual blocker воспроизводится, устранить только его в существующем маршруте. Без нового blocker продолжаем I-B после документированной проверки; непроверенное остаётся NOT RUN. Никакого waiver по умолчанию.

### 5.2. BLOCK I-B — Shared Semantics, Smart Nodes & PCS

Вход: accepted RC358; подтверждённые R/U prerequisites. Контракты [01–04, 09, 10](../README.md), FMC 05 (descriptor reservation only). Внутренние рабочие пакеты:

1. Native design gate: executable /0.4,/4 reader/writer + typed negative fixtures, audit every Save/Open/Save Revision/Bake/Preview/live/module reader, typed AST /1; define endpoint/quantity/components and limits, lock only required workspace edges. Preserve native geometry oracle via narrow `rw_kernel::expression` facade and existing JS projection parity; no texture→geometry dependency.
2. PCS: local fallback retained under Bind/Edge/Expression; exactly one active source per whole value or explicit component mode. Unbind restores previous local/default; Make Local from Current copies effective valid value; source failure diagnostic, never fallback. Internal/public separate, stable UID, explicit expose, override only public; component X/Y/Z/R/G/B/A typed, whole/component conflicts reject, dependency cycles and integer constraints. Uniform controls and math lower before spatial eval; no F→U implicit.
3. Shared semantic descriptors + массовая миграция (D17): review all 512 input records incl 325 Uniform, all 178 Generator and 55 Material rows, 172 math capabilities. Native truth, UI projection, accurate ranges/units/RU-EN/constraints; preserve 11 dual Shape/Mask, opt-in UV, 80 defaults, seven boundary rules and math families; no old aliases merely compatibility. First vertical slice Circle+Outline, Rectangle+Circle, Stripe/Noise/Checker → actual Material/Box. Complete all applicable core operators after slice. До выхода I-B перевести обычную палитру, New Graph и все применимые существующие авторские ноды обоих редакторов на штатный PCS. Не оставлять специальный examples-only PCS режим или дублирующие старые карточки.
4. Future-proof FMC without GPU ABI changes: property stable ID, semantic/quantity/rate/unit/color/frame, presence, source capability/status; registry projection not hardcoded six as ultimate shape. Six active executable slots remain. Reserved properties not renderable/advertised. No optics, MAS/GAS transport, partial Bundle native execution or dynamic sampled cross-kind here. Generator outputs generic typed data; new property needs no special Creator.
5. Mandatory full Material Editor UI refresh according to [RW_UI_design](../standards/RW_UI_design.md) (D18): all workspaces, shell, dialogs, library, property panels and preview chrome. Integrate both facades and compact shared PCS Inspector по паттерну 2D Editor (04/D17), controls/port visibility, formulas, exact source reveal, undo/redo, duplicate/Independent Copy, Extract/Expand complete PCS closure, Module instances; linked Gizmo read-only. Save draft and validate all declared outputs on Save Revision; no second document/host. Versioned effective identity after validation; ignore presentation/inactive values in compute key but preserve authoring/internal revision bytes; revision/epoch/lineage fences. Preserve RC358 thumbnail exact saved draft/cache and resident preview.
6. Re-author E01–E11 to /0.4; все учебные графы доступны только из штатной вкладки GENERATORS → Examples/Reference, не из палитры Graph Editor. Перенести полезные DEV_12 примеры после квалификации, plus five PCS scenarios (circle outline, rectangle/circle, perforated panel, radial pattern, composite industrial panel). Native numerical tests, real Pilot workflow, independent instance overrides, failed candidate no mutation, exact pin, default neutral Box, valid branch isolation. E08 256px declared budget remains explicit, no silent downsample.

D20: [ревизия всех авторских нод](RW_AUTHORING_NODE_REVIEW_D20_RU.md); direct typed data как обязательный принцип; не выставлять технические kernels в палитру.

D19: применить [RW_NODE_design](../standards/RW_NODE_design.md) к массовой миграции; universal authoring nodes, typed Node Preview, native constant-output vertical slice без обязательной растеризации. Точный transport/capability gate до writer switch; не расширять GPU ABI в I-B.

Exit: all A core + P + R/U/E applicable gates, measured no regression. D17/D18 gate: полный Material Editor UI refresh по [RW_UI_design](../standards/RW_UI_design.md), Windows review всех вкладок; один штатный авторский путь PCS; обычная Circle и пример Circle используют один descriptor, одни операции и UI; новые графы, сохранение, открытие, все применимые потребители и оба редактора не требуют режима DEV/PCS; Examples только во вкладке GENERATOR; компактный Inspector принят по Windows screenshots. **A03/A11/A12** separate existing supported conversion/compatible source cases (I-B mandatory) from sampled cross-kind (II mandatory B02/B08); **A06** presentation and current full bundle/individual overrides (I-B), partial bundle II B03; A13 core I-B, final palette B13 II. Parent cases not reported fully PASS until all subcases. This removes scheduling deadlock without waiving functionality. II is not blocked by explicitly II-owned subcases once I-B portions pass; A/P native proof remains mandatory.

### 5.3. BLOCK II — Material & Geometry Integration Foundation

Текущий кандидат — частичная реализация II-A; остатки I-B закрываются параллельно по D23. Один крупный интеграционный блок. Внутренние II.1–II.5 ниже — полный набор обязательств, а не последовательность мелких релизов. Порядок реализации определяется D27: II-A → II-B → II-C. До правки GPU/geometry — freeze of actual producer/consumer map, typed schema and ABI design; review alternate layouts, budgets, invariants, scope and regression. Ссылки: 01–07 material_geometry, Artist Graph 02/06/07, texture semantics/mip/compiled packet/residency, render contracts 0.8, runtime quality/reconstruction, CAD UID/provenance.

#### II-A — Smart Semantic Foundation & Universal Property Pipeline (в реализации)

Одним связанным функциональным пакетом: общий native semantic registry + Smart Bundle + Smart Property Resolver + штатная RW_PBR Surface Definition. Точные 41 descriptors/defaults/units/rates/hard domains из pinned reference; sparse empty/partial data; stable semantic ports; Combine/Split/Filter/Override/Map/Blend/Inspect, direct connections, AUTO/ON/OFF, local/override/default and absence/error policy. SYSTEM/USER/Default Neutral — одна модель. В обычных Generator и Material Graph, а не только QA examples. Полный IR/UMP U/F/D для применимых свойств, typed mapping, exact resource revisions, owner descriptors, GPU byte layout/validation/budgets, integrated ordinary Preview/scene path; сохранить текущие квалифицированные механизмы S121 и закрыть default-нейтраль и новые пустые/partial Bundle. Structural U-only medium/Bool where required; неподдерживаемые активные лобы/targets явно отклонять до II-B/C. Переписать поставляемые системные материалы; удалить Initialize Surface, старый authoring opticalProfile и заменённые six-slot authoring/prepare branches после tested replacement; временные low-level adapters только с explicit owner/exit in II-B/C. PCS05/catalog/exposure остатки в том же пакете. Exit: реальный Generator→Bundle→Surface→UMP→existing GPU с U/F/D, save/open/undo, parity, native tests, one authority; не 41 пустая UI-строка.

Актуальная реализация и оставшиеся разрывы: [HANDOFF](../current/HANDOFF.md); текущий wire и producer/consumer map: [Indexed Property ABI](../contracts/material_geometry/11_RW_INDEXED_PROPERTY_STAGING_ABI_0_1_RU.md). Статус приёмки — только [QUALIFICATION](../current/QUALIFICATION.md).

#### II-B — Unified Physical Shading, Layering & Geometry Context

Один функциональный пакет на новом II-A transport: завершить физическую модель 41 properties по Universal Surface, общую BSDF/BTDF sampling/PDF/eta, mixed rough diffuse/specular, F82/anisotropy, multiscatter, transmission/SSS, Coat/Fuzz, Thin Film/Dispersion, physical emission, visibility and medium topology. Реальные GAS/SC inputs, normal/tangent frames, MAS regional owners, AOV и independent instances, regional GLB. Согласованный cutover opaque/optical и V2/V3/private masks в одну production property pipeline без постоянного compatibility path. Reuse existing renderer, no parallel renderer. Existing MG01/RELAY/MG02R/MG02S и независимые numeric/GPU tests расширяются для ordinary graph results. Exit: все утверждённые механизмы исполняются в raw renderer с полным набором применимых U/F/D; ограничения только по явно согласованной scope, не hidden fallback. Закрыть технические native/DXC/hardware gates по выполненному scope.

#### II-C — Production Targets, D24 UI & Block II Qualification

Один интеграционный пакет: Raster/Preview/RT/FINAL semantic parity, real coverage/shadow across targets, reconstruction/guide/history qualification, GPU capacity/residency/limits and stress; MAS authoring/import/export, D24 полный UI refresh, собственные настройки Material Preview Scene, RELAY and qualified specimens, Resources/Parameters/Scene, collapse/detach/reattach; final palette and diagnostic AOV, убрать remaining temporary compatibility paths and obsolete code/assets, actual native/Windows/GPU gates and regression. Не переносить фундаментальные optics в VI. Exit: all technical II gates (B/M/O + applicable A/P/U/R/E), 110 matrix preserved; D23 ручная комплексная приёмка на III corpus. Только затем III.

**Delivery rule:** это три крупные инженерные работы внутри одного Block II/DEV_34, не три новые roadmap-фазы и не серия изолированных micro-versions. Выполнять end-to-end, внутренние compile/test checkpoints не становятся отдельной пользовательской поставкой; один накопительный FULL SOURCE при готовности согласованного функционального пакета или реальном blocker/явном запросе владельца. Технический schema/ABI design gate входит в II-A, не отдельный многонедельный design stage.

**II.1 Universal Material Preparation & source parity**

- Trace every existing prepare route: static/uniform/fixed texture/live/composition, scene and preview, compiled/material request and cache ingress. Normalize requested material definitions/IR with exact dependency pins, capability/quality/resource context. Reuse `TextureCompilerService`, `compile_authored_materials`, existing admission, resource resolver; separate strategy implementations not duplicate policies. Compare old/new outputs on same fixtures; retire redundant caller routing only after parity.
- One preparation facade, exact evaluation/material-binding/resource identity separate. Reuse immutable programs, constants, maps and admitted tokens; camera/rename/presentation never recompile; assignment edits change binding not shape; dependency or active value changes invalidate precise closure. Warm/cold metrics and negative stale/cancel/fence tests. No new CAS or public persistence owner.
- Image/Generator full typed sources: RGB/RGBA actual alpha, packed explicit channel, color→mask, sampled cross-kind, independent mapping/mip/normal frame/physical Height; no fake image for attribute or uniform, no implicit bake. Bundle partial/override, exact absent/zero/default. Full source combinations B01–B08, keep ordinary material and Default Neutral.

**II.2 MAS + GAS + Shading Context**

- Audit BodySet append and provenance through evaluation/export/render, stable Body/Surface IDs, explicit missing/ambiguous outcomes. Material Set in existing scene authority, Object default → Body → Surface → Face/Region specificity; instance slot ref override after selection. Material Slot UID stable, local discrete slot number separate from material UID/surface/GPU index. Canonical evaluated triangle mapping or equivalent validated sections; bounds/cardinality, reindex/winding/mirrored transform, no interpolated ID. Four bodies, cap/side, retessellation, boolean generated surface policy, copy/remap, save/undo. Material changes do not rebuild shape; AS flags may require rebuild when coverage classification changes.
- GAS descriptor/payload exact revision/count/domain/encoding/stride/precision. POINT/CORNER RGBA/Mask, FACE slot via MAS, required instance data; no allocation of every reserved domain. Preserve UV/shading frames/normal/tangent orientation. Vertex Color is linear color or explicit data masks; channel extraction, no implicit albedo; missing required error, only declared optional fallback. Per-corner seam, smooth barycentric raster/RT parity. G4 `R=SurfaceID/255,G=Damage,B=Dirt,A=Wet` distinct explicit export profile, standard GLB COLOR_0 color and primitive materials; ID overflow rejected.
- SC stable typed attribute requirements and matching shading context for raster/RT primary/secondary/shadow/reflection/FINAL/Preview. Geometry Context/Vertex Color/Attribute nodes as source families. Standalone Generator remains geometry-independent, optional contextual input explicit. Reuse data buffers/BLAS if actual inputs permit; immutable snapshot retains all resources. M04–M14, including import/export, invalid, two independent instances and geometry changes.

**II.3 Full Material & Graph / optical execution**

- Exact NodeDef pin completed S117; apply D27 41-property table, defaults and cm→mm conversion; map every group/property (Base, Specular, Coat, Normal/Bump/Height extension, Transmission, Emission, Geometry, Subsurface, Fuzz, Thin Film) to type/unit/default/range/domain, permitted source and profile capability. Distinguish native OpenPBR properties from RW extensions. Registry driven UI/IR/Bundle; executable versioned profile; no hardcoded six on authoring level. All retained active properties require implementation/validation. Any advanced scope deferral needs explicit owner decision before III; no claim full conformance by reserved slider.
- Full/partial Bundle, Split/Combine/Overlay, property presence, typed override, exact source identity; Smart Bundle and Resolver D27 supersede earlier fixed-six/explicit-only rules; separate existing property Blend from new optical Mix and Layer, no silent meaning change; categorical/normal/IOR policy, closure sampling/PDF/energy. Native lowering and capacity for all admitted source classes, per-target capability diagnostics. PCS across all allowed properties, no spatial Bool/enum by default. Nondefault unsupported active property blocks production compile, no opaque fallback.
- Coverage & traversal: audit FORCE_OPAQUE and geometry flags for every ray/query incl visibility/shadows/reflections/AA. Fully present geometry fast path; unknown/fractional coverage conservative nonopaque, any-hit/inline candidates exact same material context, consistent filtering/mips and deterministic sampling. Glass opacity=1 transmission=1 remains present, hole opacity=0 skips surface. Per-slot/instance classification, update/rebuild policy.
- Dielectric optics: Fresnel/Snell/TIR, microfacet rough transmission, correct front/back medium and ray offsets, closed vs thin-walled, bounded nested media/inside camera, Beer–Lambert reference depth in mm/path length not thickness slider, tinted shadows, explicit caustic limits. Emission physical units, coat/anisotropy/frame, SSS/fuzz/thin film and other pinned scope with tested model/approximation. No CPU fake or silent clamping. Re-author five old glass fixtures from `test_assets/RT_TRANSPARENT_MATERIALS_0_1.json`, preserve original historical oracle.
- Raw Preview/BEAUTY/RT/FINAL agreement in material semantics and visibility; explicitly documented raster approximation if approved. NRD/RR/OIDN guides/history for coverage/transmission, raw/filtered independent test; no unsupported denoiser fallback. Fitted optical oracle/tolerances set before measurements. O01–O12/O14.

**II.4 GPU Capacity, transport, integration qualification**

- Profile current actual limits, descriptor/root budgets, CSE/program sharing, immutable residency, packet/fence lifecycle; target layout coordinated Rust/C++/HLSL/SDK producer-consumer with ABI checks, negative fixtures. No simple limit bump, dummy image, silent bake/downscale/slot drop.
- Real >8 distinct sampled sources, two independent full PBR Bundles+mask, nested Blend, mixed ordinary/composed roots, 10/50/100 materials; shared/independent instances to 1000 as measured scenario; attribute stream and remap stress, invalid/over limit, cancellation/device loss. p50/p95 compile/upload/dispatch/input→present, RAM/VRAM, same hardware/profile; frozen FINAL under edits. B09–B13, M01–M14, O13/O14.
- D25: Material–Geometry Diagnostic в существующей правой колонке Diagnostic, эталонная модель MG01, GPU AOV/ID, numeric probe и readback parity; требования ниже. Техническая GPU-квалификация до III, комплексная ручная приёмка по библиотеке D23.
- Final II gate: real ordinary PREPARE/Pilot, all B/M/O + applicable A/P/U/R/E. Complete property/source/target capability matrix and final palette; all 172 math capabilities reachable; explicit review and accepted scope for advanced features. No production library on unqualified optical path. Record a new accepted baseline only after actual approval.

**II.5 Material Editor Professional UI Integration — D18/D24 (обязательное завершение до III)**

- Полный UI refresh всех рабочих пространств Material Editor, включая Parameters, Material Graph, Generator Library, Texture/Image Tools, dialogs/pickers, toolbar, shell. Не считать обновление общих строк в R27 завершением D18.
- Единое 3D Preview: стандартно сверху в правой колонке, под ним Inspector/параметры; сворачиваемое до заголовка, отделяемое в штатное дочернее окно, с возвратом в ту же позицию. Один общий host/chrome и жизненный цикл, собственные независимые от основной сцены настройки объекта, камеры, освещения и фона; без конкурирующих preview sessions. Сохранить выбор и точный текущий source, состояние при сворачивании/отделении/возврате, корректный resize/DPI, отмену и fence устаревших кадров. 2D Field/Image Preview остаётся отдельной задачей просмотра, не заменяет 3D.
- Material Graph: **INPUT → GRAPH → OUTPUT**. Слева постоянная вкладка «Ресурсы» с доступными системными Material / Texture / Generator, поиск, группы, preview и прямое использование/вставка из текущего графа без перехода в отдельную Library. В центре граф. Справа сверху общий 3D Preview (collapse/detach/reattach); под ним две вкладки «Параметры» (существующий Inspector) и «Сцена» (перенесённый из левой колонки список текущих материалов/генераторов/текстур сцены). Не смешивать системные ресурсы с экземплярами сцены: точные revision pins, явное создание экземпляра/копии, сохранение выбора и навигации; параметры и список сцены используют одну authority. Node palette остаётся доступной из графа, не подменяет Resources.
- Реализовать после стабилизации UMP/SC/optical transport, до массового авторинга библиотеки III. Приёмка на полном корпусе примеров согласно D23, требования U02/U07 и остальные 110 критериев сохранены. Не менять Pilot/session/renderer ownership ради layout.

### 5.4. BLOCK III — Professional Generator & Complete Learning Library

Вход: II qualified. [05 Library](../contracts/artist_graph/05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU.md), [07 Reuse](../contracts/artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md), LESSON_PROGRAM / OPERATOR_REVIEW / SOURCE_LIBRARY_REVIEW.

- Rebuild from scratch 8 starter families minimum, real parameterized industrial tools, variants and modules; keep exact references and independent copies, primary/advanced controls, physical size/seed/domain and validation. Family names and existing 36 themes preserved in register; not a target number of assets. No legacy shipped recipes copied as new. Add control relationships, color/opacity vs transmission/roughness/tint, attributes/geometry context examples and partial bundle; Generator outputs data, optical demo in Material Graph.
- Complete reference micrographs for 172 baseline math capabilities and every actual active new node/function of both editors; 100% exact graph refs + numeric/visual predicate + actual native/Windows evidence. Editable lesson open/change/repair/undo/save, invalid constraints, qualified ranges; examples separate from internal QA.
- Catalog UI real previews cold/warm, variants and virtualized grouping, exact pin and context navigation; 10/50/100 material canvas stress. Retire 321 old authored records (48/78/162/33), remove production assets/index/dependency closure/obsolete authoring shims; preserve strict math fixtures and immutable verification needed for current infrastructure, do not remove user files or SYSTEM Materials. Final C01–C06 + R/E. No activation of unqualified preview assets.

### 5.5. BLOCK IV — Professional Surface Tools

Вход: II geometry/optical foundation + III library. [08 Surface Tools](../contracts/material_geometry/08_RW_PROFESSIONAL_SURFACE_TOOLS_1_0_RU.md), [Surface construction](RW_SURFACE_CONSTRUCTION_1_0_RU.md), [Native surface](RW_SURFACE_NATIVE_IMPLEMENTATION_CONTRACTS_1_0_RU.md), GAS/MAS/SC.

- Geometry Context sources Direction/Height/Edge/Cavity/Curvature/Distance and per-body/instance semantics with units, provenance, valid domains. Define evaluated surface versus analytic/mesh approximation; no claim curvature on unsupported topology. Native oracle and boundary/scale/transform checks.
- Procedural authored attributes and reusable Wear/Dirt/Detail/AO masks. Use same data and material graphs, no specialized material renderer. Bake/export only explicit with exact target profiles and source closure. Stable authoring attributes + re-evaluation; Paint with analytic parametric binding or stable editable corner IDs, stroke transaction/Undo, topology change reproject explicit, ambiguity diagnostics. Respect G4 mask mapping. No silent lost paint.
- Production example generators/modules/material masks, coverage registry expanded for every new tool. D01/D02 and T01–T06, native/Windows geometry and materials parity, performance, Save/Open, undo and frozen FINAL. No geometry engine rewrite.

### 5.6. BLOCK V — Professional Material

Вход: full qualified material execution in II + III library + IV surface tools. [09 Professional Material](../contracts/material_geometry/09_RW_PROFESSIONAL_MATERIAL_1_0_RU.md), FMC/PCS/MAS, current native Material module.

- User-facing complete material authoring on registry and native capability: property groups, precise units, presets/defaults, editable graph, parameter exposure, Bundle/closure distinction, direct per-property sources, Material Set UI, graph navigation, exact revision and explicit update. No unlocking unsupported settings.
- Curated editable assets: painted/bare metal, plastic, dielectric/glass/acrylic (clear/tinted/frosted/thin), rubber, coated/worn surfaces, cutout/perforation, emissive, textile/fuzz, SSS/film where qualified. Physical defaults and parameter envelopes, not flat textures only. Master/Instance reuse without new persistence. Body/Surface/Instance examples, variants, linked generators and attributes. Keep ordinary material workflow one action.
- Production proof: author→assign→edit source/override→preview→save/open→export where supported→RT/FINAL; exact resources, no hidden repin, true capabilities and numerical/rendered review, target limitation diagnostics. V01–V07 and R/E; extend learning coverage for every new active authoring feature. No new optical core deferred here.

### 5.7. BLOCK VI — RT & FINAL RENDER PRODUCTION

Вход: II raw functional optics/transport/parity proven, V real workloads. [10 RT/FINAL](../contracts/material_geometry/10_RW_RT_FINAL_PRODUCTION_CONTRACT_1_0_RU.md), [Runtime quality](RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU.md), [Reconstruction](RW_KERNEL_GPU_RECONSTRUCTION_CONTRACT_1_0_RU.md), [RT Beauty](../modules/RW_KERNEL_GPU_RT_BEAUTY.md), [Render Viewer](../modules/RW_KERNEL_MAX_RENDER_VIEWER_MODULE_BOUNDARY_0_1_RU.md).

- Actual pass map for Interactive/Progressive/AA/Reflection/FINAL and native guides, declared mode capabilities. Same shading semantics, distinct sampling/quality, no alternate material prepare. Review RT noise, rough/glass, visibility, secondary rays, light transport, energy and temporal stability; use deterministic seeds, converged raw reference and approved tolerance. Preserve RC358 UV/footprint, existing opaque fast path and no extra full compilation on camera movement.
- Measure and tune actual stage bottlenecks (shader/queue/descriptor/AS/refit/compile/upload/readback/present), shared instances, 10/50/100 materials, high complexity, bounded budgets, VRAM/fences, responsiveness; do not alter quality silently. Native render settings authority, no UI algorithm duplication.
- Reconstruction: actual NRD/RR availability and guides (depth, normal, motion, roughness and material/visibility identity), disocclusion/history/reset and coverage/transmission cases; RAW vs reconstructed differential, device/unsupported diagnostics. Offline FINAL/OIDN independent; don't claim single-layer guides describe all optical paths. Explicit approved approximation and limits; test real vendor backend. No forced reconstruction.
- FINAL job: freeze committed scene incl exact material/geometry attrs/slot mapping/camera/lights/resource/profile/settings, retain residency through fences, progress true SPP, cancel/error and no stale publication, HDR/linear capture/export, Viewer compare snapshot and isolated working viewport; edit scene during job and demonstrate frozen result. Offline clean PREPARE, missing dependency failure, shutdown/device loss. F01–F09, full final R/E and all prior accepted cases. Release only after source/native/Windows/GPU evidence and user acceptance. No new renderer/Viewer/Pilot lifecycle.

## 6. GPU Runtime limits — обязательная отдельная задача BLOCK II

Сохраняется ранее согласованная переработка capacity. Baseline source limits (не измеренный максимум): 8 sampled sources на dynamic table пакета, 32 instructions/program, 64 programs, 20 000 owner bindings, 112 images, 128 material rows, ~512 MiB packet, 64 MiB field/artifact payload budgets. Точная область действия сверяется по producer/admission/consumer. Material Packet ABI current `0x00030004` проверяется по исходникам. Не менять эти лимиты в I.

В II сначала измерить и профилировать, затем выбрать конкретную минимальную архитектуру таблиц/дескрипторов, CSE, residency, chunking/packing, lifetime/fence. Не просто поднять константу. Новые численные лимиты и ABI не утверждены заранее; если изменения ABI/renderer bindings необходимы, требуется техническое решение и согласованная producer/consumer поправка. Существующие camera/lighting/Pilot/lifecycle вне scope. B09–B12: >8 действительно различных источников, 2 полных PBR Bundle + mask, nested Blend, 10/50/100 материалов и multi-owner, CPU/GPU parity во всех поддерживаемых passes, frozen FINAL, at/over-limit, stale/cancel/device loss, RAM/VRAM и p50/p95. Никакого silent fallback, bake/downscale, пропуска каналов. Закрытие II только после actual native/Windows/GPU qualification; V и VI не откладывают этот gate.

## 7. Definition of Done и документация

К каждому изменению: конкретный artist scenario, тест на старом baseline, minimal diff, numeric oracle, native test, фактическая UI-проверка, regression для неизменяемой части. Mock/DOM/static checks полезны, но не доказательство выполнения Rust, рендера или сохранения. Launch ≠ feature pass. Отсутствие Windows/Cargo/GPU — открытый gate, не повод разрабатывать дополнительные стенды. Независимые draft branches допустимы; неподдерживаемый assigned result не подменяется локальным значением; использовать существующие механизмы ошибок/сохранения принятого состояния, а не новую систему транзакций.

**Документационная дисциплина (решение владельца):** не создавать HANDOFF на каждый RC, не дописывать хронику внутри актуального HANDOFF/BUILD/QUALIFICATION, не копировать планы и архитектурные тексты. Обновлять существующие документы по их назначению; история остаётся только во внешних архивах. Сохранять действующие контракты, доказательства baseline и живые regression fixtures, не старые отчёты. В исходном дереве один `doc/architecture/MASTER_PLAN.md`, один актуальный `doc/current/BUILD.md`, `HANDOFF.md`, `QUALIFICATION.md`, действующие contracts/registers. Удалять устаревшие планы, отчёты и тесты, но не действующие инфраструктурные readers, math/runtime regressions и зависимости PREPARE. Удалять obsolete authoring nodes/readers и старые поставляемые Generator assets после переноса зависимостей; не удалять внешние пользовательские файлы. S1–S13 остаются вне рабочего дерева. Отчёт только текущего кандидата, actual evidence; никаких исторических PASS в статусе текущего кандидата. Source manifest и exact archive identity обязательны. Все разработки — обычный запуск через Pilot, не standalone и не flags. Внутренние engineering milestones и тесты не являются отдельными поставками. Если authoring/семантика неоднозначны, приостановить кодирование, зафиксировать предложение и согласовать контракт до реализации. См. ARTIST_GRAPH_AUTHORING_CONTRACT, 09/10 Artist Graph и 01–10 Material Geometry.

## 8. Нормативная карта документов

[Полный индекс doc](../README.md) содержит ссылки на все действующие контракты, модули и fixtures. [Контрактная карта по блокам](../current/CONTRACT_INDEX.md) задаёт порядок чтения, source seams и gate. [HANDOFF](../current/HANDOFF.md), [BUILD](../current/BUILD.md), [QUALIFICATION](../current/QUALIFICATION.md) — единственное актуальное состояние. [ACCEPTANCE_MATRIX](../registers/ACCEPTANCE_MATRIX.json), [CONVERSION_POLICY](../registers/CONVERSION_POLICY.json), [OPERATOR_REVIEW](../registers/OPERATOR_REVIEW.json), [LESSON_PROGRAM](../registers/LESSON_PROGRAM.json), [SOURCE_LIBRARY_REVIEW](../registers/SOURCE_LIBRARY_REVIEW.json), [MATERIAL_GEOMETRY_CAPABILITY_PLAN](../registers/MATERIAL_GEOMETRY_CAPABILITY_PLAN.json) — плановые реестры, не runtime registry. При конфликте целевых roadmap/блоков действует 5.5; D26/D27 имеют приоритет над прежними six-slot/explicit-only authoring rules; существующие native contracts описывают RC358 до реализации. Семантические требования D1–D27 действуют, исполняемые схемы и ABI freeze по блокам. Не переписывать независимую действующую инфраструктурную спецификацию ради новой версии плана.

## 9. Политика чистой авторской палитры и новой библиотеки (обязательная)

Сохраняем математические kernels, точные численные оракулы, математические примитивы (scalar/vector/color math, explicit coordinates и другие необходимые базовые операции) и их выразительность. Даже простые математические ноды получают общую семантику, параметры и UX. Все остальные авторские ноды обоих редакторов пересматриваются по назначению: redesign, semantic merge при доказанной эквивалентности, split при разных смыслах, replacement или retire. Не сохранять старую карточку, selector, utility node, ID или adapter ради старых сцен. Explicit UV/конверсия допустимы только как полезный самостоятельный математический инструмент, не как обязательная техническая нода. Не удалять уникальную математическую возможность вместе с obsolete UI.

Все 178 деклараций Generator и 55 Material rows получают решение и связь с итоговым каталогом; 172 действующие математические возможности должны остаться достижимы и проверяемы. Новые функции/ноды также включаются в реестр, даже если отсутствовали в аудите. Неактивные декларации не выдаются за работающие. I закрывает core, II — advanced sources и окончательную квалификацию палитры.

Старые 321 записи поставляемого Generator catalog — инвентарь идей и численных эталонов, не активы для переноса. Новые графы строятся заново на новой палитре; ни копирования старых JSON как production assets, ни compatibility loaders, ни скрытого fallback. В BLOCK 0 старый каталог используется исключительно как baseline для проверки. При переходе палитры на I–II устаревшие recipes исключаются из активной поставки по мере замены нод; вместо них — вновь созданные квалифицированные fixtures/examples, не пустой каталог и не legacy compatibility. В III завершить полную замену и удалить все старые поставляемые authored assets из каталога, индексов, вариантов и production dependency closure; общие действующие loaders остаются для нового каталога; numerical fixtures отдельно от production. Default Neutral, SYSTEM Materials (не Generator recipes), existing assignments, Pilot/geometry/lighting/renderer lifecycle не входят в эту очистку. Внешние пользовательские файлы не удалять.

**Обязательное условие I-B и III (уточнение владельца, DEV_12):** к приёмке рабочего блока удалить временные DEV/QA кнопки, меню, режимы и тестовые сообщения из пользовательского интерфейса. Нативные тесты и фикстуры остаются в инженерном QA, не в рабочей палитре. Полезные редактируемые графы переходят в обычный Examples с понятным назначением и проверенным результатом; покрытие каждой активной типизированной ноды/варианта, каждого поддерживаемого режима и существенного UX-сценария обоих редакторов обязательно. Не считать наличие JSON или неподключённой ноды выполненным учебным покрытием.

III: 36 тем — программа, а не ограничение числа примеров. Обязательные Reference micrographs для каждой математической возможности и каждой итоговой авторской ноды; практические Examples для всех доступных функций и интерфейсных сценариев обоих графов. Отдельные простые math exercises и сложные production assemblies. Матрица покрытия строится по фактическим финальным descriptors/capabilities, а не по числу старых ID: каждый элемент → точный новый example ref → exercised ports/parameters/feature → native/Windows evidence. 100% квалифицированного покрытия и отсутствие legacy assets являются gates, не пожеланиями.

## 10. AS-IS и обязательный учёт долгов

Подробный снимок I-A/унаследованной D1–D7 реализации и незавершённых native gates — [HANDOFF](../current/HANDOFF.md), [QUALIFICATION](../current/QUALIFICATION.md), [Current execution boundary](../contracts/material_geometry/06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU.md). Долги не удаляются при перепланировании: 512/233 metadata review, native E01–E11, exact Module expand and identity, dynamic cross-kind, partial Bundle, six-channel hardcoding, split preparation/cache, Object-level assignment, no vertex color transport, opaque traversal, advanced optics, 321 old authored assets. Они имеют владельца блока и проверку в реестрах. Исторические MAT-2/MAT-3 полные планы не восстановлены из доступных источников: не выдумывать их содержание; восстановленные five glass fixtures и actual source constraints включены в FMC.

## 11. Definition of project completion

Все утверждённые свойства/источники/порты и режимы квалифицированы или явно исключены решением владельца с точной причиной; 100% активной учебной библиотеки; непрозрачные/прозрачные/смешанные материалы на Multi-Body/Surface с атрибутами, обычный Pilot save/open/undo и preview; real RT/FINAL, измеренная производительность и корректный immutable snapshot; no unauthorized protected changes, no abandoned compatibility code, no missing dependencies. Приёмка по exact source identity, не по количеству RC. Новый блок начинается только после закрытия обязательных проверок предыдущего в его согласованном scope. Все новые gates в этой редакции NOT RUN.

## Сквозное обязательное условие D16 (Master Plan 5.3, дополнение 2026-12-07)

[RW Native-first Computation Standard 1.0](RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md) обязателен для всех модулей и блоков 0/I-A/I-B–VI. Не создаёт нового блока или релиза, не меняет очередность и protected boundaries. Входной аудит, архитектурная ревизия, code review и выходная приёмка каждого блока обязаны проверять ownership, единый native evaluator, отсутствие новой domain math в UI, native validation/receipts и parity/latency по E01–E05. I-B: native PCS без расширения JS evaluator; II: UMP/MAS/GAS/SC/FMC на native/GPU; III–V: нативные функции/атрибуты/материалы; VI: hardware execution and measured quality. RC358 не переписывается; прежние Construction consumers и IPC сохраняются до квалифицированной замены. Ссылки и детали — в стандарте, не параллельный roadmap.

## D17 — Unified PCS Authoring, Generator Library & Compact Inspector (уточнение владельца после DEV_12)

Нормативное условие завершения I-B; не новый блок, не перенос полной оптики II или профессиональной библиотеки III в I-B. Детальная спецификация: [04 Shared Artist UX & SVG](../contracts/artist_graph/04_SHARED_WORKSPACE_UX_AND_SVG_RU.md), [05 Generator Library](../contracts/artist_graph/05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU.md), [09 PCS](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md). При конфликте с историческими DEV_11/12 или прежней dual-browser навигацией действует D17.

1. **Mass migration / cutover.** Вся действующая авторская палитра Generator и Material — один штатный PCS-путь для применимых параметров. Circle из примера является прототипом обычной Circle, не отдельным типом. Сохранить действующие native kernels и точные port/quantity semantics; обычные Local/default работают без дополнительной ноды и без выражения. Один descriptor на один авторский смысл; не два режима /0.3 vs /0.4, /3 vs /4 в UI. Native strict evaluator wire /0.2 и временный lowering не являются параллельными авторскими системами. Ревизия всех 512/325 inputs и 178/55 registry rows обязательна; enum/structural/resource/Field/Shape остаются в правильной типизации, без насильственного PCS для неприменимых типов. Все неподдерживаемые возможности документировать и не рекламировать. Существующий source corpus не переписывать под копирование старых учебных графов; пользовательские данные не удалять. Старые loaders, если временно нужны для точного открытия ранее сохранённых ресурсов, не создают второй режим редактирования; unsupported диагностируется явно. Перед writer switch согласовать все readers/admission paths. Удалить candidate-only authoring branches и DEV UI после доказанной эквивалентности, не раньше.
2. **Library ownership.** Единственный пользовательский каталог всех Examples/Reference — существующая вкладка GENERATOR (`procedural` workspace). Там поиск, категории, реальные thumbnails, preview, параметрические варианты, описание и команда открытия/создания независимого редактируемого примера. Graph Editor — рабочий Canvas, Inspector, Output/Parameters и палитра вставляемых нод (включая допустимые Module/source node references); никаких списков готовых Examples и DEV examples кнопок. Material-примеры также выбираются в каталоге GENERATOR и открываются в соответствующем существующем редакторе по точному типу, без нового Host. Редактирование графа происходит в Graph Editor, а организация, создание экземпляра примера и сохранение в библиотеку инициируются из GENERATOR. Сохранение draft guard/return context. 10 PCS DEV_12 graphs — candidate assets, не квалифицированный каталог. 100% покрытие вариантов/функций к III для тогда доступного набора, I-B квалифицирует обязательные core сценарии и все реально мигрированные варианты, последующие блоки пополняют покрытие.
3. **Compact Inspector.** Единый нейтральный UI для обоих graph editors по действующему 2D Editor: одна компактная строка/ячейка на параметр, inline literal/parameter/formula, link SVG и контекстный Quick Bind; сгруппированные векторы, primary/advanced, человеческие имена, единицы; effective/source/fallback детали по запросу, не постоянно. Никаких технических JSON в основном Inspector и отдельных постоянных кнопок Apply expression/Restore default/Disconnect/Expose на каждый порт. Native receipt authoritative, UI только ввод/проекция; не копировать Construction math/ownership. Не менять основной 2D Editor или его geometry lifecycle ради новой верстки. Существующие tokens/SVG и canonical CSS → shell bundle parity.

**Порядок следующей реализации (после DEV_12):** (1) устранить/воспроизвести отсутствие результата Preview, согласовать map потребителей и exact descriptors; (2) единым вертикальным срезом штатная New Graph → Circle/Rectangle/Control → compact Inspector → actual Output → Save/Open/Save Revision → Material instance → 2D/3D/live/Bake, с сохранением старого рабочего пути до квалификации; (3) массово применить общий механизм ко всем применимым Generator/Material descriptors и завершить Module/Extract/Expand/Undo/identity, без разработки отдельной карточки на каждый порт; (4) перенести все Examples в GENERATOR, убрать superseded UI/branches и проверить полную приёмку I-B. Это внутренние инженерные этапы, не серия пользовательских релизов. Измерять readiness на обычном пустом графе и пользовательских сценариях, не числом специальных примеров. До сквозного подтверждения RC358 остаётся accepted runtime; DEV_12 не становится релизом. Publish Model только готовая модель через Pilot; Save Revision внутренних форматов не Publish.

## D18 — RW_UI_design и обязательный Material Editor UI refresh

Утверждён владельцем после D17. [RW_UI_design 1.0](../standards/RW_UI_design.md) — обязательный стандарт всех новых и обновляемых UI модулей RW_KERNEL_MAX. Авторитет цветовой темы — существующий `ui/tokens.css`; не вводить конкурирующие палитры. Compact Inspector по 2D Editor, shared controls, CSS bundle parity. В I-B выполнить **полный UI refresh Material Editor**: Parameters, Material Graph, Generator Library, Texture/Image Tools, dialogs/pickers, toolbar, shell и preview chrome. Это обязательный exit gate, а не отдельный блок; не меняет II optics и Pilot/GPU/renderer boundaries. По D17 сохраняются массовая миграция, единый PCS и Examples только в GENERATOR.

## D19 — RW_NODE_design / Universal Authoring Nodes / Unified Node Preview

[RW_NODE_design 1.0](../standards/RW_NODE_design.md) фиксирует утверждённые владельцем семь принципов: минимум лишних нод/связей, максимум возможностей логически целостной ноды, универсальный PCS, типизированные ports, информативные Preview, компактный Inspector, общая математика. Обязательно в I-B при массовой миграции обоих редакторов и далее. Color/Number — авторские ноды, не технические пары control+constant field; Shape/Mask D3 сохранён. Нативные kernels сохраняются, descriptors/lowering и shared preview развиваются. Generic Color и Base Color различаются ролью, а не математикой. Прямой типизированный Uniform Output без обязательной растеризации — проект реализации существующих D6/D11; согласовать transport/admission/revision/identity/Material constant adapter до переключения writers, проверить native/GPU actual evidence. Bake — явная материализация. Не расширять ABI и не переносить full UMP/optics II. Не считать D19 реализацией. D17/D18 и 110 критериев не отменяются.

## D20 — Generator as Typed Data / полная ревизия авторских нод

**Generator — это генератор данных, а не просто генератор изображений. Текстура является лишь одним из возможных представлений его результата.**

Обязательный принцип D1/D6/D11/D16/D19: independent value kind, quantity, domain, role, representation; Uniform, analytic/instances, Field and context-dependent data. Bake — явная материализация. [Поимённая ревизия D20](RW_AUTHORING_NODE_REVIEW_D20_RU.md) и [OPERATOR_REVIEW](../registers/OPERATOR_REVIEW.json) фиксируют 178 Generator declarations, 19 PCS controls, 55 Material palette rows, 24 native Material operators (с пересечением) и 13 output semantics. Проектные группировки не являются finalDisposition; exact descriptor и parity gate обязательны. Block в ревизии означает срок целевого расширения/дизайна, но все применимые существующие авторские параметры переводятся на PCS в I-B; III не освобождает от D17/D18. I-B: первая вертикаль direct Uniform → Material, обычные PCS ноды, 11 Shape/Mask pairs, compact Inspector и Node Preview, единая библиотека, сквозной lifecycle и UI refresh. II–V сохраняют прежние границы; 110 критериев не изменены.

### D20 — утверждённый порядок реализации (DEV_18)

Владелец утвердил ревизию как обязательную основу стандарта нод. [RW_NODE_design](../standards/RW_NODE_design.md) и [поимённый реестр](../registers/OPERATOR_REVIEW.json) — нормативные правила и целевые решения соответственно; конкретные exact variants подлежат проверке, не считаются реализованными по одному утверждению.

1. I-B: native authoring descriptors, единая Value-карточка Number/Color с явными Value/Field endpoints; общий Node Preview. DEV_18 — первый срез: Value+Field для RGB и scalar, readout из native editorView. Текущий Field route использует существующий raster planner, не direct Uniform Output.
2. I-B: direct typed result (Uniform → существующие Material constants, без PNG и dummy textures), exact result/role descriptor, revision and instance transport, proof of no texture allocation; согласовать с действующим ABI. Затем штатный lifecycle, Save Revision, Material runtime. Не переключать writer до готовности потребителей.
3. I-B: 11 Shape/Mask pairs, массовая миграция всех применимых Generator descriptors, единая палитра и обычный PCS, qualified preview с demanded closure, cache/cancel/stale fencing.
4. I-B: **отдельная детальная ревизия всех нод Material Graph**, перед переключением его авторской палитры. Сверить D20 inventory 55 palette rows и 24 native ops с актуальным runtime; разобрать каждую карточку, exact ports/units/semantics, Bundle/Split, source/instance dependencies, Material Blend/Layer, normal/height/color, constant/field/dynamic result, PCS applicability, варианты и lowering. Не объединять физически различные операции. Сохранить Math/Material code, общий native resolver; утвердить поимённые решения и примеры в существующих OPERATOR_REVIEW и LESSON_PROGRAM. D20 первичная инвентаризация Material не заменяет этот этап. Затем интеграция Material Graph PCS и qualified shared previews. Full optics/UMP/MAS/GAS/SC остаются II.
5. I-B: полный Material Editor UI refresh по RW_UI_design, все примеры только в GENERATOR, удалить временные режимы/DEV-команды и legacy authoring после успешного cutover. Все применимые R/U/A/P/E gates и 110 критериев сохранены.
6. II–VI: прежние границы. III расширяет профессиональную библиотеку, но не переносит существующий обязательный I-B cutover.

Подтверждение пользователем DEV_17 Color Swatch → Base Color → 3D Preview — отдельное практическое evidence, не квалификация DEV_18.

**DEV_19 implementation note (D20):** First non-raster PBR consumer in source: exact native constant Field proof, transient unsized PBR material preview using existing native constant properties. Mixed and explicitly sized preview retain raster path; direct typed Uniform result wire/revision/Material Runtime still required. No gate promotion. [Current implementation](../current/IB_PCS_IMPLEMENTATION.md).

## D21 — единая подготовка материала, а не специальный fast path

Уточнение владельца после DEV_19: штатное представление постоянных параметров должно применяться **ко всем типизированным свойствам материала и во всех потребителях**, не только к цвету и Preview. Uniform — часть [UMP](../contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md), а не альтернативный обход, отдельный renderer/кеш или режим UI. Решение принимается нативно для каждого свойства, не для материала целиком, по типу, quantity, domain, semantic role, exact effective dependencies и возможностям target. Один материал может одновременно иметь constants, sampled fields и dynamic programs. Постоянные значения не требуют пиксельных буферов, PNG, texture descriptors, mipmaps и resolution-dependent identity; явный Bake материализует выбранный выход. Spatial context, physical dimensions и normal frame сохраняют семантику и проверяются, даже когда константа не зависит от них. Неизвестная константность не доказывается выборкой пикселей; ошибки не маскируются fallback. Оптические параметры будущего Full Material также подчиняются D21; не добавлять неисполняемые параметры в текущий ABI.

I-B: общий native classifier/IR ingress и vertical slice typed Outputs / exact revisions / Material runtime, parity для uniform + mixed. II: консолидация всех существующих preparation routes в UMP, одна authority и key policy для Preview/BEAUTY/RT/FINAL, удаление переходной all-or-nothing GraphPbrSource и sample-size/schema dispatch, общий descriptor/target admission и full optical properties. До exit gate II запрещено объявлять UMP завершённой. Порядок D20 (Shapes, массовая миграция, Preview, подробная ревизия Material, lifecycle, UI refresh) сохраняется; D21 уточняет контракт, не переносит весь II в I-B. Проверить M01–M03, M12, O01/O02/O13 и F gates на реальном Windows/GPU; accepted scene snapshot для FINAL обязателен.

DEV_20: общий `material_ir::generator_material_constant` используется Graph PBR Preview и exact Generator sampling adapter существующей Material Composition. Нативный compiler graph принимает доказанный scalar/color/mask как обычный literal до raster demand, смешанные источники классифицируются независимо. Flat tangent normal признана constant в общей классификации и чистом Graph Preview; general normal frame и normal source Composition по-прежнему fenced. Это частичная реализация, не full UMP. Direct `/0.4` executable revisions, ordinary USS fixed maps, explicit mapping.sample, mixed Graph Preview, typed U.* Outputs, FINAL parity и identity consolidation остаются открытыми. [Implementation](../current/IB_PCS_IMPLEMENTATION.md).

## D22 — RW_PBR Surface / Material Graph / cumulative delivery (источник решения: Master Plan 5.4)

Владелец утвердил исследование Material Graph и имя **RW_PBR Surface**. [Стандарт 1.0](../standards/RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md) — обязательная реализация D1/D16–D21/FMC, включая 41 целевое свойство в 9 группах, 16 категорий по artist workflow, ревизию 55 palette rows, shared Values/Math, typed Preview, compact Inspector, Property Bundle vs Surface Material и отдельные Blend/Mix/Layer, exact resource/instance/module. OpenPBR Surface 1.1.2 — semantic reference, не смена persisted model ID или утверждение conformance. Census 41 IDs verified by exact S117 pin; D27 establishes normative recipient defaults and rate policy; freeze executable registry/schema/ABI within II-A. Никакой активации full optics только UI-строками.

### Крупные пакеты исполнения (без нового roadmap)

| Пакет | Согласованный объём и exit |
|---|---|
| DEV_32 / I-B | Одним накопительным блоком: детальный census и native descriptors; штатная /4 Material PCS, точный before/after receipt и единый writer/reader cutover gate (без legacy authored scenes), все текущие поддерживаемые операции, public/internal и Generator instances, same typed math, compact Inspector, three browser modes, bidirectional wire-origin gestures and atomic insert, typed Preview, full D18 shell and library refresh. Сохранять шестислотовую native parity и текущий ABI. Native/JS/Windows gate на границе. |
| DEV_33 / I-B | Cross-domain integration: Generator→Material data, exact revisions and closure, save/open, copy/module/undo, rendering and ordinary Pilot UX, remaining I-B cases and explicitly tracked scope limits; одна комплексная приёмка, не новый функциональный roadmap. |
| II | D27: три крупные интеграционные работы II-A / II-B / II-C, §5.3; тот же Block II и те же gates, cumulative delivery. |
| III | Professional Generator and complete editable Examples/Reference. C gates. |
| IV | Professional Surface Tools, geometry-aware context/masks/paint/attributes. D/T gates. |
| V | Professional Material assets/modules, industrial presets, actual supported full profiles; V gates. |
| VI | RT/FINAL production quality/performance and immutable snapshot; F gates. |

Внутренние срезы DEV_32 не являются релизами. Допустим source checkpoint для сохранения работы без запроса владельцу пересобирать приложение после каждого изменения. Native-first: текущий /3 interim candidate может использовать существующий Host validation+history до доказанного /4 cutover, но не считается выполнением PCS и не должен стать второй авторитетной системой. В DEV_32 /4 должен стать обычным маршрутом, native admission before commit; сохранить last accepted appearance, доказать parity existing readers and lifecycle, затем удалить superseded orchestration. Не включать неподдерживаемые resource/optical capabilities заранее. Все критерии, source identity, protected boundaries и требования к аппаратной квалификации прежних редакций сохранены.

## D23 — порядок комплексной приёмки (решение владельца 2026-12-09)

Уточняет сроки gate в §5.2–5.4 и D22; не меняет архитектуру или критерии. DEV_33 Native QA 591/0/7, но не полный формальный I-B PASS. Вход в II разрешён для инженерной разработки при явном переносе оставшихся I-B задач в текущий HANDOFF. Не создаём новые промежуточные DEV_32 версии. Native/regression gates продолжаются; перед III сохраняются обязательные технические proof gates II (типизация, исполнение, GPU/ABI, физика и ресурсные ограничения). Комплексная ручная приёмка A/P/D18 и функционально-визуальное покрытие I-B/II/III выполняются по готовому Reference/Examples/Professional Generator/Material corpus, с точными портами, параметрами, ожидаемыми результатами и доказательствами. Не активировать неподдерживаемые функции, не выдавать source-only или native PASS за formal acceptance, не уменьшать 110 критериев.

## D24 — Material Editor UI Refresh и Unified 3D Preview (решение владельца 2026-12-09)

D18 реализован частично, его обязательство НЕ закрыто и НЕ сведено к визуальной приёмке. Владелец уточнил: 3D Preview стандартно находится **сверху в правой колонке**, **сворачиваемое и отделяемое**. Возврат отделённой панели в исходное место, единый Preview host и состояние, общие controls и отсутствие параллельных renderer/ownership — инженерная интерпретация для реализации. Уточнение владельца: в Material Graph слева вкладка «Ресурсы» (SYSTEM Materials/Textures/Generators), доступные для прямого использования; справа Preview сверху и вкладки «Параметры» / «Сцена», список сцены перенести с левой стороны. Вход слева, результат справа. See §5.3 II.5 and RW_UI_design. Реализация до III, комплексная проверка с готовой библиотекой согласно D23; 110 acceptance cases preserved. Состояние UI не должно изменять definition/material identity. Не вводить вторую тему, альтернативный Material Editor или GPU evaluator.

## D25 — Material–Geometry Diagnostic / Visual Control (решение владельца)

В существующем разделе **Diagnostic** правой колонки основного приложения, не в production palette и не в новом приложении, предусмотреть воспроизводимую эталонную модель MG01. Изолированное создание/сброс без замены рабочего документа; кнопки запуска, выбора specimen/primitive, сценария и режима, легенда, численные значения, ошибки, логи и копирование QA receipt. Отдельно D24: docked/collapsed/detached 3D Preview Material Editor остаётся обязательным до III.

- Модель: многотельный узел (4 тела), поверхности Box/Cylinder, два экземпляра общего mesh с независимыми Material Slots/overrides, гладкие и резкие границы, разные материалы, explicit authored frame, UV charts с швом, POINT/CORNER RGBA и masks. Варианты baseline, независимая смена материала, rotation/nonuniform transform, mirror/handedness, normal/tangent, UV reference size, attribute change, retessellation и rejection stale/missing data. Неподдерживаемые случаи не подменять автоматическим fallback.
- Визуальный контроль: BEAUTY material assignment и отдельные native GPU AOV/ID modes для geometric/shading Normal, Tangent, Bitangent, Handedness (±), Metric UV (grid с явным шагом), Object/World Position, Body UID, Surface UID, Material Slot UID/number, transient owner index, Vertex Color/alpha/mask и выбранного Geometry Attribute. Цвет ID — только deterministic visualization, не идентичность; точное значение в readout. Не менять физические материалы ради диагностической окраски; режимы не сохранять в авторской definition.
- Численный probe выбранного primitive/pixel: exact IDs, triangle/barycentric, локальные и мировые векторы/координаты, единицы, атрибуты, revisions/hash, profile/build, GPU frame/fence. Сопоставлять native CPU reference с реальным GPU readback по заранее заданным допускам; отдельно проверять seam, independent instances и nonuniform/mirror. Preview/BEAUTY/RT/FINAL проверять по применимости и документированному capability. CPU receipt или portable oracle не обозначать как GPU evidence.
- S109_34: изолированный MG01 CPU reference (два Box и Cylinder, шесть samples, семь вариантов), существующий Diagnostic readout/copy. MG01R — отдельный реальный opaque Uniform raster QA вход того же D3D12 backend, индексные диапазоны без split instances и общая геометрия; standalone hardware smoke с readback baseline/independent changes/restore/reject. Это не готовый сквозной renderer, GPU AOV или четырёхтельная модель. Managed UMP→GPU, DXR, texture programs, GAS/SC shaders, полная модель, AOV и hardware/Windows evidence остаются открытыми.
- D25 уточняет evidence M04–M14, B09–B13, O13/O14 и применимые U/R; не добавляет/удаляет критерии и не меняет 110 статусов. D23 сохраняет полный пользовательский контроль на библиотеке; диагностика технических контрактов выполняется в II.

### D25 — дополнение: стандартный образец RW RELAY /1

По предложению владельца: единый алгоритмический образец для сложных материалов, не только Box/Cylinder. Рабочее имя RELAY, замкнутая трёхлопастная втулка с отверстием, вогнутым поясом, выпуклой короной, фасками, торцами и девятью устойчивыми ролями областей. Плотности 4 224 / 16 896 / 38 016 треугольников; средняя — штатная форма native Material Preview. UV-швы и reference metric chart сохраняются при смене плотности; chart не является изометрическим unwrap. Один C++ generator для Preview и аппаратного smoke. MG01 сохраняет отдельную CPU-reference модель. RELAY не подменяет Body/Surface UID/attribute evidence MG01 и не является новым CAD provider.

Текущие реализации MG01/RELAY и их границы описаны в HANDOFF; hardware evidence — в QUALIFICATION.

## D26 — Single Universal Material Architecture

D26 (owner decision): there are no historical authored scenes to preserve. One final authoring definition, one typed property pipeline and one physical shading authority are mandatory. Do not retain mode-specific authoring, automatic migration or silent compatibility/fallback. Old private raw masks and ordinary six-slot U/F/D path may survive only as explicitly temporary engineering adapters pending replacement; their removal is an exit gate, not a feature. Existing diagnostic fixtures continue to test numerical endpoints. Do not remove working functionality merely to eliminate the adapter before its replacement.

Current authoring and target constraints are in [ONE MATERIAL CONTRACT](../standards/RW_ONE_MATERIAL_CONTRACT_1_0_RU.md), [Full Material & Graph](../contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md) and [HANDOFF](../current/HANDOFF.md). Physical optical endpoints are properties, not separate material types. Preserve actual optical gates until tested replacement. All 110 criteria unchanged.

## D27 — Smart Semantic Bundle & Automatic Property Resolution (решение владельца 2026-12-10)

Утверждены три нормативных стандарта: [RW Smart Bundle System 1.0](../standards/RW_SMART_BUNDLE_SYSTEM_1_0_RU.md) · [RW Smart Property Resolver 1.0](../standards/RW_SMART_PROPERTY_RESOLVER_1_0_RU.md) · [RW_PBR Universal Surface 1.0](../standards/RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md).

Bundle — общий типизированный sparse semantic transport, не Material Closure и не фиксированная схема шести/41 sockets. Registry common/native; Generator, Material, GAS/SC и будущие Surface Tools — producer/consumer domains. Receiver owns defaults; absence ≠ zero ≠ invalid. AUTO / ON / OFF advanced groups; explicit user policy wins; UI availability ≠ physical contribution. Source precedence OFF > direct active PCS > local override > Bundle > retained local > declared default. Invalid chosen source never falls back. Dynamic values resolve per shading point; structural may-be-active capability conservative. Stable ports by semantic ID, explicit duplicate conflict, no guessed conversions. Properties and Surface outputs distinct. D26 remains mandatory: one authored Definition SYSTEM/USER, one UMP/physical authority, final removal of temporary adapters. Technical design decisions recorded in three standards; exact executable schema/ABI not implemented by this revision.

Implementation sequence §5.3 II-A/II-B/II-C takes precedence over earlier chronological work packages. D23/D24/D25 and all 110 acceptance criteria preserved. No new installer/toolchain changes or repeated isolated reference-only packages. Existing protected lifecycle and Resource/Pilot boundaries unchanged.

## 12. Stage discipline and evidence model

One active engineering package at a time (except bounded tests/docs or independent explicitly assigned prerequisite). `IMPLEMENTED_SOURCE`, `PARTIAL_SOURCE`, `REFERENCE_ONLY`, `NOT_STARTED`, `BLOCKED`, `QUALIFIED` are implementation/evidence labels for this plan; existing formal JSON statuses remain untouched. Each package has entry, concrete checklist, artifacts, tests, exit and protected regressions. Use exact source hash, native compiler result, native QA result, hardware GPU result, Windows UX result, owner acceptance separately. No percent complete estimated by stage count. A checked source item is never equivalent to passed hardware. Mark NOT RUN with reason and owner; continue only across D23-permitted manual deferrals. Owner execution policy: see approved 2026-12-18 policy and functional grouping F0–F6 in §13. Internal gates mandatory; owner checkpoint at package boundary or a real Windows/GPU blocker only. This does not waive exit gates, native compilation, hardware evidence or manual acceptance. Never claim PASS if an essential test did not run.

## 13. Detailed execution sequence — Block II critical path

```
S177 checkpoint → II-A.00 native compile gate
 → II-A.01 capability/adapter census → II-A.02 remaining I-B/PCS → II-A.03 Bundle/Resolver
 → II-A.04 sources → II-A.05 carriers → II-A.06 UMP/owner ingress → II-A.07 parity/cutover
 → II-A.G technical closure
 → II-B.01 MAS → II-B.02 GAS/SC → II-B.03 normal frames/contexts
 → II-B.04 opaque model → II-B.05 coverage → II-B.06 dielectric/media
 → II-B.07 advanced optics → II-B.08 EDF/light transport (S173–177 reused)
 → II-B.09 physical Mix/Layer + unified cutover → II-B.G technical closure
 → II-C.01 cross-target passes → II-C.02 GPU capacity → II-C.03 MAS authoring/interchange
 → II-C.04 D25 diagnostic → II-C.05 D24 UI → II-C.06 final palette/cleanup → II-C.G
 → III → IV → V → VI
```

The preceding sequence is the historical dependency structure of approved packages, not a requirement to repeat completed S-stages. From S204-DOC the execution order is the dependency-driven II-B.09 slices below: close II-A/B prerequisites just in time and preserve every outstanding checkbox and gate. No unrelated new lobes before needed transport/context is admitted. D23/D26/D27 unchanged. New numerical thresholds, optical approximation or deferral require owner agreement.

### 13.1. Owner-approved functional packages F0–F6 (2026-12-18)

Execution grouping only; the normative detailed stages and all exit gates below remain in force.

### F0 — Restore and qualify WB46 (P0)

DEV_89 passed the targeted engineering checkpoint (77 FINAL including 19 optical, all GAS groups, 21 historical BMP and source/lock). DEV_90 ordinary installation confirmed by owner report after the WinAPI and variant-switch correction. Individual live visual/contact checks remain open. No formal promotion. All accumulated gates retained.

### F1 — One semantic material + preparation authority

Map II-A.02–07 / D26–27, D23 residual I-B. Finish PCS/typed operators and shared registry, sparse Bundle Resolver, native source ingress for constants, images, pinned generators/modules; Uniform/Fixed/Dynamic/Context and physical units; compile/cache/source/owner identities, exact resource revisions and save/open/undo. Same direct/composed and system/user/default path. Close active-source failure, inactive skip, full/reduced remap and immutable snapshot; maintain property registry and exact runtime capability distinctions. Exit: ordinary Generator→Bundle→Surface→UMP→native targets, B01–B08/M01–M03/O01–02/O11/O13 applicable native proof. Do not remove private optical carriers prematurely.

Generator PCS native Uniform→Field broadcast now uses the existing 82 local-value sockets (50 Scalar, 13 LinearColor, 19 Coverage), with exact quantity/storage and retained local validation. Ordinary native Connect/Disconnect and both wire-origin insertion directions share the same admission; UI only projects native offers. Copy preserves authored links. Value-only module cuts retain the existing equivalent explicit Field port. Arithmetic Uniform cuts now synthesize one existing typed Value adapter per crossing source on the consumer side, preserving live Uniform parameters/exports, per-consumer retained locals and mandatory strict structural/interface proof; no manual bridge required. No persisted interface or operator schema change. Native fixture covers incoming/outgoing cuts, shared fan-out, exact readback, later parameter edits, Expand and Disconnect. Exact module Uniform exports now connect directly to those same local Field sockets, independently of authored node order, by pinned declarations and actual scoped graph descriptor/value validation. Extract and Expand synthesize a shared typed Value bridge per crossing module output on the consumer side, preserving live aliases and retained locals. Conversion-bearing broadcasts, nonlocal fields, module Field inputs, and retained Field stacks remain fenced. Native fixtures cover the full local socket catalog, live edits/disconnect, copy and Extract/Expand, representative numeric broadcast parity, independent pattern/seeded-noise oracles and incompatible Wrap periods. No new persisted schema, SDK, renderer or GPU admission.

Current implementation: F1 selective typed Bundle composition: auxiliary Mask/Data/AO/Color/EmissionColor/NormalTS role aliases through existing Map/Blend/Route/Split/Filter. Only aliases of the same registered base semantic are admitted; sparse absence preserved, exact source identities retained, explicit route budget 256. Dimensional composition supports specular_weight, emission_luminance, emission_color and thin_film_thickness with independent RGB endpoints and normalized/physical mixed inputs. Common affine is retained; heterogeneous RGB rebase remains private CPU IR. Specular Weight and Emission Color Split now expose actual normalized values only for a proved full unit-domain physical envelope, including reversed/independent endpoints; wider values retain their dimensional Bundle and reject normalized consumption without clamping. Explicit sampled Specular/Coat IOR range Blend (including range + Uniform) is admitted for existing ordinary [1,3] numeric parameter semantics; two Uniform-only IOR entries with spatial mask remain fenced, as do optical mixtures and out-of-domain active blends. The existing typed IOR terminal and geometry binding layout are reused, not a new shader opcode or GPU admission. UMP and Inspector share selected roots; endpoint precision guards, sparse absence, OFF and identity rules remain. Mandatory native fixtures cover direct Split/Map, normalized/physical ranges, bounded IOR terminal and pack, and negative domains. One native prepared-artifact insertion authority now serves Fixed UMP, VM rebasing, direct Workspace preview and Host scene merge: exact compile key plus descriptor/payload equality, stable ordinals, unique insertion cost and atomic aggregate tight/copy budgets. Existing Fixed indices and all target/packet admission remain. Workspace mapping and structural receipt admission are shared with persisted binding validation; direct/preview and all assigned scene owners preflight repeat, transform, strength and shared mapping before first resource read; malformed receipt metadata rejects without acquisition. Unassigned sources remain deferred. Unbound canonical owner completion rejects competing Uniform/Fixed/Dynamic compatibility sources. Source authorization remains separate from artifact equality; conservative compile-work budgets remain. No new public wire or renderer changes. Native execution for this source increment remains pending. F1 technical exit OPEN. Remaining typed carriers, PCS review, exact source/owner lifecycle and integration proof stay in F1.

### F2 — Geometry ownership + Shading Context

Map CLOS-I3 / II-B.01–03 / II-C.03–04. Close MAS precedence, semantic object/body/surface/region/instance override, body/slot identities and generated surface provenance. GAS POINT/CORNER attributes, FACE slots, exact metric UV/positions/frames, shared native context and actual primary/secondary hit records incl FINAL. Independent base/coat N/T, handedness, NormalTS, supported height. MG01 four bodies and two instances; RELAY separate density and chart specimen. Managed edit/reopen/undo, retessellation diagnostics, GLB and G4 only explicit target. Exit: real GPU numeric AOV/owner/attribute receipts, actual FINAL secondary, live authenticated Pilot lifecycle, M04–M14 and CLOS-4. Geometry-only changes invalidate geometry, material-only edits don't silently rebuild shape.

### F3 — One physical surface and volume execution

Map CLOS-I1/I2/I4 / II-B.04–07/09. Consolidate common physical Eval/Sample/PDF and event measures rather than duplicate renderer. Complete opaque range, smooth/high anisotropy, base/coat/fuzz interactions, exact layer and physical Mix distinct from property Blend. Coverage separate from transmission; thin/solid, rough BTDF, Fresnel/TIR, absorption units, boundaries/medium ownership and inside camera. SSS calibrated albedo/radius, rough partial, nonmatched interfaces, scattering convergence; optical F/D for applicable surface properties, U-only homogeneous medium unless separately proven. Thin film/dispersion/scatter and combined lobes. Exit: independent energy/reciprocity/white-furnace, branch/PDF/visibility oracle, actual raw GPU multi-owner mixed scenes, no unsupported active property dropped; CLOS-1–3/5 physical, O03–O12 applicable. Existing target distinctions allowed, different physical authority not allowed. Any new threshold/approximation/deferral owner-approved.

### F4 — Physical scene lighting / EDF

Map CLOS-I5 / II-B.08. Reuse S173/S202 reference and existing integrator; author physical luminance vs legacy unitless radiance, calibrated HDRI/scene lights, actual one/two-sided layer/opacity-aware emission. Mesh emitter acquisition exact immutable owner resources U/F/D; area sampling, NEE, reciprocal BSDF/EDF MIS and medium-aware visibility. No emitter double count or synthetic light substitution. Exit: independent raw scene oracles and actual direct/indirect GPU illumination, CLOS-5 lighting / O11–12 and applicable cases.

### F5 — Production targets, artist tools and diagnostics

Map CLOS-I6/I7, II-B.G, II-C.01/03–05, D24/D25. Integrated physical raw proof before retiring equations. Same exact effective owner/SC across Material Preview, Raster/Reflection, raw RT, FINAL; explicit approved approximations, correct visibility, AA, guide/history/reset; optical and GAS integration. D24 six workspaces, one dock/collapse/detach/reattach Preview host right top, Material Graph resources left / graph center / Preview+Parameters/Scene right, independent preview settings; preserve undo/cancel and DPI. D25 full MG01 diagnostic, real readback, not recolored physical materials; RELAY density and MG02R/S. Exit: usable ordinary managed workflows, Windows functional smoke, cross-target semantics, all necessary technical gates; D23 comprehensive corpus manual deferred only by existing decision.

### F6 — Capacity, retirement and BLOCK II qualification

Map CLOS-I7 / II-C.02/06/G. Measure current limits vs actual consumers: >8 distinct sources, two full bundles+mask, nested Blend, 10/50/100 materials and up to 1000 instances; cold/warm, RAM/VRAM, compile/upload, p50/p95, fences. Improve only measured bottlenecks; exact at/over limit, cancellation/device loss, immutable FINAL, no hidden bake/drop. Retire six-slot, legacy profile/V3 and duplicate adapters after proven equivalents, not before. Finish catalog/math review; final runtime capability matrix, source/lock/matched ABI. Full QA incl 41 BLOCK II formal cases and relevant inherited gates; all 110 preserved. Owner acceptance and explicit D23 residual list. STOP if unresolved technical gaps or D24/capacity not done; GO III only upon approved scope and evidence.

Dependency: F0 → F1 residuals + F2 prerequisites → F3 integrated → F4 → F5 → F6. F1/F2 may be interleaved as needed; D24/D25 and capacity measurement may start early, but exit gates stay. No new unrelated work before F0. No user test per micro iteration; follow D23 agreed meaningful checkpoint boundaries. Preserve D1–D27, SDK/public ABI, Cargo.lock, persisted schemas and protected regression pins; separate owner approval for necessary versioned change. Blocks III/IV/V/VI unchanged; full paint tools and professional corpus belong later, but foundational physical features cannot be deferred to VI.

### II-A.00 — S177 baseline/compile recovery [OWNER-CONFIRMED; S178; raw receipts pending archive]

**Entry:** exact archived S177, accepted RC358, existing build route. **Owner:** build/Host/native GPU.
- [x] Inventory and validate 2002 source hashes; exact upstream NodeDef pin; repeat 122 focused JS and portable C++ QA.
- [x] Run full JS suite on original S177: 1354 PASS / 0 FAIL / 2 Windows-only SKIP.
- [x] Complete `node scripts/run_source_preflight.mjs --full`: S178 85/85 PASS, exit 0; original S177 run was interrupted at MAT-1H. No source fixture rewriting solely to green a failed check.
- [x] Owner reports PASS: run `cargo check --locked -p rw_kernel_gpu -p rw_material_system -p rw_texture_compiler -p rw_kernel_max --all-targets` and `cargo check --locked -p rw_kernel_max --all-targets --features native-composition-wry`.
- [x] Owner reports PASS for requested test sequence (individual counts/logs not supplied): `cargo test --locked -p rw_kernel_gpu --test compiled_material_packet`, `cargo test --locked -p rw_kernel_gpu photometric_emitters`, `scripts/RUN_PCS_NATIVE_QA.bat` (seven groups); confirm S175/176/177 and all nine physical U/F/D pair cases actually executed. Exact targeted compiler command: `cargo test --locked -p rw_texture_compiler --test texture_compiler_service s173_physical_emission_paired_ufd_matrix` (inspect logs; no zero-test PASS).
- [ ] Archive integration receipts; no explicit GPU launch receipt: existing `PREPARE_FOR_RW_PILOT.bat` in clean source, matching MSVC/DXC/Rust/DLL/DXIL; `RUN_MATERIAL_QA.bat`, existing RELAY/RAW107 smoke as applicable; record source identity/runtime identity/adapter/profile. Ordinary launch via Pilot, not standalone as acceptance substitute.
- [x] Repair owner-confirmed S177 compile blocker: four test-only JSON macro repeat arrays; add static regression guard (S178). Owner confirms tests OK; exact raw receipts pending archive.
- [ ] On real defect minimal repair, rerun affected native and regression gates; preserve accepted rendering/ABI/geometry and no unrelated additions. If no access to Windows, retain blocker and do not claim new accepted baseline.
**Exit:** current source compiles on actual intended host, native and focused integrated gates pass, hardware/Windows gaps listed for A.G/C.G; exact logs, no false promotion. R01–R05, E01/E05, applicable P/B/O. No need to run full manual library acceptance here.

### II-A.01 — Executable capability & adapter census [S179 source census complete; owner reports all tests PASS]

- [x] Generate/reconcile 41 canonical plus 2 auxiliary rows from native registry: semantic, group, quantity, unit, hard vs UI domain, default, U/F/D/Context, normalized vs physical range, artifact format/mip, VM kind/opcode, packet ordinal, supported source, per-target admission and actual proof.
- [x] Cross-check NodeDef pin, Rust descriptor, graph ports, generated JS, C++ validation, HLSL read; distinguish medium/structural and target restrictions from authoring.
- [x] Enumerate exact producer/consumer map for Material /4, Surface /2, Generator /0.4, UMP and ABI. Inventory `legacy_sources`, `complete_indexed_owners`, V8 slots, `HostIngress`, V2/V3, old opticalProfile/Initialize Surface/reader/assets if still present; classify temporary/test-only/removed.
- [x] For each adapter list call sites, reason, replacement, parity fixture, removal stage II-A.07 or II-B.09/II-C.06; no duplicate source-of-truth. Resolve stale docs and explicit tangent/IOR exceptions from code.
- [x] List every active property not yet target-admitted; decide A (transport only), B (physics) or C (target integration). Unsupported input must still fail closed.
**Exit:** source census and executable static policy reconciliation: [43-row machine report](../references/PROPERTY_CAPABILITY_CENSUS.json), [12 adapter dispositions / producer-consumer map](../references/PROPERTY_ADAPTER_CENSUS_RU.md). Two focused tests PASS. Per-target physical/GPU evidence pending; O01/O02, B13, R05 not promoted.

### II-A.02 — Finish I-B native PCS & graph contract [RESIDUAL / PARALLEL D23; S201 automated baseline PASS; remaining functional and historical math obligations open]

- [ ] Complete census 178 Generator/55 Material/512 input (325 U) and 172 math capabilities; exact rename/split/merge/retire dispositions, no lost math; `filter.normalize@1` whole lattice and dynamic recipe.call qualification.
- [ ] Test /0.4 and /4 ordinary New/Save/Reload/Save Revision; incompatible legacy reject; locate residual /0.3 dependencies and re-author shipped fixtures without legacy readers. No mutation on failed validation.
- [ ] Validate typed literals/AST, vector component and whole mode conflict, units/quantity (mm, µm, IOR, Abbe, luminance, RGB, direction), count/Bool/enum, cycle and invalid field→U. Preserve Construction AST parity.
- [ ] Test local retained state, bind/disconnect/make local, public vs internal, two instances, Expose/Unexpose, Extract/Expand and independent copy with exact aliases/revisions, Undo/Redo, cancel/stale.
- [ ] PCS05 ordinary SYSTEM vs PROJECT, Width/Height public, private radius fails; all declared outputs compile. E01–E11 exact sources plus 5 PCS fixtures and Generator→Material→Box; 34 SYSTEM candidates native admission, record gaps not fictitious support.
**Execution ledger (S196 source candidate and owner S193 log):**

| Substage | Current result | Remaining |
|---|---|---|
| II-A.02.1 Operator census | Source census reconciled: 178 Generator, 126 current Material palette rows; 55 historical Material rows retained in reconciliation | S191 adds exact visible spatial insert census (160) through Native Edit API and nondefault parity for 11 retired MaskShape cards; S192 both passed; numerical proof of 172 historical math capabilities remains open |
| II-A.02.2 Typed input census | 522 static inputs / 327 Uniform; dynamic recipe input separate; 244 typed PCS descriptors | Native descriptor/operation qualification; actual /4 control parity |
| II-A.02.3 PCS | Shared native Make Local Current for both domains, ordinary/structured and exact public module/Generator instance controls; retain Disconnect semantics; S187 atomic parameter-ID rename preserves declarations, exact typed refs and fallback in both domains | Remaining public/internal and component lifecycle, negative and native acceptance |
| II-A.02.4 AST | Common evaluator validates AST before execution, rejects invalid dimensions and malformed context quantities; 34 nondefault extended operator numerical oracles added in S181, plus existing basic 21 controls | S187 named S181/S184 math tests passed; S188 adds vector/channel, RGB/RGBA, mask and whole-lattice Normalize oracles; S190 adds UV, blend/tone, boundary filters/resampling and metric NormalTS oracles; S193 all 64 named regressions passed, including repaired S190 coordinate fixture; remaining cross-domain regression; historical 172 capabilities not covered by these counts |
| II-A.02.5 Modules/recipes | Exact closure retained; Generator admission rechecks saved draft and HEAD, verifies actual immutable revision readback; added independent-instance native tests; S182 typed Value bridges preserve live BIND/EXPRESSION and observed input references through exact nested Expand; Material repin includes Uniform exports; conflicting Generator catalog rejected; S183 incoming Uniform cut parameters retain live references, arithmetic Uniform output bridges, explicit independent copy of parameters; S184 exact spatial Extract with authored fallback; S185 exact converted spatial cuts, typed raw preview and draft interface rename; S186 parent public Field forwarding on exact Extract cuts and raw export remapping on Extract/unconnected Expand with independent structural branch proof | S188 exact identity Value descriptor stores default/min/max for live or observed module inputs; S189 source adds connected Field Expand with retained stacks and typed outgoing Uniform aliases, exact parent interface remapping for supported cuts; unsupported diagnostic/quantity combinations, nonrepresentable/seeded cuts and missing exact boundary remain fenced; S191 captures complete upstream retained closure and adds exact vector/RGBA Uniform-only diagnostic previews; external dormant references still fenced; S194 named module tests passed, including repaired RGBA unit and Host boundary/Expand fixtures |
| II-A.02.6 Document lifecycle | Generator CAS snapshot/hash validation and uncertain save/revision readback protection; archive and stale source/HEAD fences; S182 rejects superseded or retired working sessions and private override projection; S183 immutable Generator snapshots and single-use Material history transactions; S190 authored-only dirty/history, captured save baseline, exact Material Library readback and Host draft roundtrip regression; S191 authored-only session reopen and projection refresh preserving redo | Native/Windows ordinary New/Save/Open/Revision and Material parity |
| II-A.02.G | S187 14/14 automated gates PASS; 719/0/7 PCS, 35/35 named, PREPARE, A1.5a/b and MG02R hardware probes PASS | S193 14/14 automated gates, 745/0/7 PCS and 64/64 named PASS, PREPARE and hardware probes PASS. S194–S196 new native tests NOT RUN; remaining historical math/functional obligations, ordinary launch/manual and broader GPU acceptance pending |

Historical RC355 512 inputs / 325 Uniform and 55 Material rows are preserved as baseline evidence, not current counts. [Current source census](../references/PCS_GRAPH_SOURCE_CENSUS.json); [remaining PCS implementation](../current/IB_PCS_IMPLEMENTATION.md). The source census does not close the first checklist item until numerical/native coverage is proven.

**Exit:** normal native graph/PCS path proven (D23 manual A/P/D18 corpus deferred only), no examples-only editor. A01–A13 core, P01–P08, U/R/E applicable.

### II-A.03 — Smart Bundle / Smart Property Resolver [RESIDUAL SOURCE CANDIDATE S194; S201 automated baseline PASS]

- [ ] Verify empty/partial/full Bundle, no implicit defaults in output; explicit zero/false, missing, duplicate, mismatch, invalid source, unknown semantic; Combine/Split/Filter/Override/Map/Route/Blend/Inspect and sparse Properties vs Surface closure distinction.
- [ ] Group and 36 optional property AUTO/ON/OFF, explicit retained locals, DIRECT/OVERRIDE/BUNDLE/LOCAL/DEFAULT/CONTEXT_DEFAULT/FORCED_OFF, absent Split, OFF skipped demand, invalid selected source never falls back.
- [ ] Resolve actual Uniform/F/D source roots and exact quantity/kind/unit/frame compatibility; structural gate conservative; shared U/F/D hash excludes inactive/UI fields but exact active pins.
- [ ] Close remaining typed Bundle blending/routing (including explicit physical range where allowed); decide categorical, normal, IOR and independent endpoints using native math. Separate property blend from optical Mix/Layer later B.09.
- [ ] Inspector exact native receipts; partial reads remain independent, no effective/export complete hash if incomplete, no GPU admission implied. Save/open/undo/failed edit proof.
**S192 implementation note:** absent direct candidate is retained but not active; AUTO group availability uses actual presence, and explicit local override with an absent outlet is allowed. Split/Filter selection budgets are enforced in the native API. Existing Host readback carries absent Split semantics to the Inspector. Native partial receipt marks unread selected properties unavailable, retains independently known entries, removes complete effective/export identities, and reports unknown gate activity (coat directions belong to Coat). Five native regressions prepared (41 canonical, 36 optional modes, sparse operations, partial receipt, Host roundtrip presence). Source implementation only; remaining typed blending/routing, selected demand including wide shape-stage equality probe, source/target parity and ordinary editor acceptance remain open. II-A.02 not closed by parallel implementation.

**S193 implementation note:** exact literal Blend endpoints prune two-sided source demand while keeping sparse one-sided properties. Native endpoint selection preserves categorical, IOR and direction identities without interpolating them. Identical explicit affine physical ranges can share normalized scalar/RGB IR Blend for nonnegative/physical RGB semantics; incompatible ranges and interior IOR reject. New native tests pending; no new GPU capability or acceptance.

**S194 implementation note:** computed field-free Uniform endpoints evaluated only for demanded semantic; physical ranges with independent endpoints rebased through private normalized affine and existing LaneBlend. Mixed U/spatial supported in eligible scalar paths; RGB single coefficient pair per operand only, interior IOR fenced. Source implementation, new native qualification open.

**Exit:** one native resolver, all D27 precedence/absence/mode cases with native fixtures, exact readback on ordinary editor. B03/O01/O02/A06/P01/P07.

### II-A.04 — Unified source ingress [RESIDUAL SOURCE CANDIDATE S194]

- [ ] Same native source plan for constants, workspace PNG, published eligible image, Generator U/F/D, exact Module closure, direct and graph composition; verify authorization/pins/hash before work.
- [ ] Explicit ColorAlpha RGB/A and packed R/G/B, sRGB linearization, 8/16-bit original data precision, channel, factor/bias/invert, direct NormalTS strength, alpha not implicit Coverage.
- [ ] Sampled Color→Mask Y/R/G/B/A, scalar/mask/RGB operations, common-lattice fields and explicit resampling, domain/extent/metric tile/boundary checks. No implicit bake/convert/downsample or source reassignment.
- [ ] Independent mapping axes/rotation/repeat/offset/address/mip/normal strength, HIGH/BALANCED, exact mapping/source identity. Test spatial direct vs composed output, shared image with different channel and mapping, cancellation and liveness.
- [ ] Required-source failures block production; independent selected properties may still show diagnostic readback. Test partial/invalid branch vs valid separate root; source requests bounded and no fake resources.
**S194 implementation note:** exact selected output set validated before Generator classification and before common image/Generator lease admission. Workspace provider payload rechecked independently of shelf receipt. Remaining generic Image ingress, projection/rate/frame/mapping and direct vs composed parity open.

**Exit:** B01/B02/B04/B07/B08 source/preparation combinations proven natively; missing target physics tracked under B. M02/A11/A12.

### II-A.05 — Complete typed property carriers [RESIDUAL SOURCE CANDIDATE S195; no new optical lobes]

- [ ] Close applicable normalized canonical U/F/D per matrix, typed scalar/RGB/NormalTS, existing F normal/common-lattice routes; explicit Context requirement vs actual sampled field. Medium and Bool remain U-only unless separate proof/approval.
- [ ] Complete applicable dimensional/signed/HDR physical carrier contract: hard domain, FP32 fixed mip semantics, D post-sample mapping, uniform FP64, exact field kind, resource role/lifetime and tests; no generic normalized reinterpretation or implicit unit conversion.
- [ ] Preserve S165–172 physical range and explicit bounds. Independently validate Fixed artifact format/semantic/mapping, Dynamic result kind/opcode terminal, endpoints NaN/Inf/cross-semantic rejects; exact per-owner projection.
- [ ] Nine U/F/D combinations, ascending/descending/constant physical ranges, paired roots, readback vs artifact, unsupported target rejection. Physical spatial preparation for emission/film is not GPU emission/film shading.
- [ ] Decide only necessary coordinated ABI change after consumer census; byte fixtures Rust/C++/HLSL, bound resource budgets and exact hash, no fake image for U/Context.
**S195 implementation note:** the shared semantic-bank API admits explicit physical ranges for Specular Weight / Specular IOR / Coat IOR through the existing U/F/D compiler path. All reference-only physical fields still use existing CPU reference APIs. Prepared U/F/D matrix and ordinary graph vs native semantic bank parity tests await native execution. No new target admission.

**Exit:** all agreed transport types represented or explicitly deferred by owner; actual compiler and negative tests; no physics admission by descriptor. O01/O02/O11/O13/B04/B08.

### II-A.06 — One UMP + exact indexed ingress [RESIDUAL SOURCE CANDIDATE S195]

- [ ] Trace graph/direct/graph-free, SYSTEM/USER/neutral, Preview/scene/thumbnail/bake lifecycle; unify preparation/cache authority, source and effective owner identity separated.
- [ ] Full canonical rows and target-neutral bank, independent owner mappings; compare same resources through direct/composed ingress, zero-image U packets, two owners sharing geometry, multiple roots.
- [ ] Immutable resources/VM span dedup, full/reduced remap and liveness; exact role per mapping even when artifact shared; ensure inactive branch skipped, no V8 duplicates for canonical owners.
- [ ] Cache/invalidation: orbit/rename/layout no compile, assignment changes binding not geometry, exact active dependencies recompile appropriate closure, cancellation/stale no previous image corruption.
- [ ] Rust↔C++ packet/indexed ABI golden byte parity, malformed arrays/unknown version/budget rejects before changing scene/Preview session. Record host/shader coordinated rebuild.
**S195 implementation note:** S195 unifies the native indexed property bank entry points for the three already admitted bounded physical fields, shares Uniform/Context projection with graph-free Host owners, and performs selected source lease, Fixed lattice admission, Dynamic program kind/combined source limit and owner reference preflight before artifact compilation. Exact fixed-root reuse is request-local and requires structural witness, exact semantic/range and sampling identity; differing mappings retain independent owner records. S194–S195 Rust and Windows/GPU execution remain NOT RUN locally. No new GPU capability or formal acceptance.

**Exit:** ordinary Generator→Bundle→Surface→UMP→existing target route demonstrated; B01/B03/B05/B07/M01–M03/O13. Hardware confirmation of admitted opaque route at A.G; optical targets B/C.

### II-A.07 — Existing renderer parity and targeted adapter retirement [RESIDUAL SOURCE CANDIDATE S196]

- [ ] Native/portable and actual GPU compare old/new exact opaque fixtures (base/coat, independent images/normal, legacy radiance distinct), Raster/Reflection/raw DXR; use existing smokes and real managed ingress.
- [ ] Prove exact canonical-only and mixed/unbound diagnostic ingress equivalence as applicable; compare actual reflected RGB, not just primary; compare Full/Reduced and zero-image routes.
- [ ] Re-author shipped SYSTEM materials to single definition, preserve Default Neutral appearance via explicit params, not alternate defaults. Remove obsolete authoring readers/Initialize Surface/opticalProfile/facades only when every required consumer replacement proven.
- [ ] Do not remove low-level legacy slot/mask adapters needed by still-bounded B optics before equivalent replacement; each must have specific B.09/C.06 removal gate.
**S196 implementation note:** S196 shares `prepare_owner_batch` between ordinary and composed foreground Preview and managed Scene. Exact ordered owners and duplicate/missing identity checks precede resource preparation; ordinary native compatibility rows originate from the same authorized material data in both routes. Ordinary direct Image/Generator demand is filtered by the shared lane OFF policy after authored source structure checks; suppressed links are retained, and canonical physical directions/EDF remain distinct from auxiliary NormalTS/radiance. The completed indexed table rejects contradictory legacy Uniform values and masked direct sources; a fully bound canonical table is retained rather than re-interned. Uniform projection prevalidates types, rejects inconsistent repeated owner rows, and compatibility row application validates all identities before mutation. Standalone historical static/live transports remain explicit compatibility routes; no new renderer admission or full cross-target image parity claim. Existing RC305 portable Full/Reduced/owner oracle passes locally; actual Rust and GPU qualification remains pending.

**Exit:** one ordinary authoring/preparation route; no silent projection/fallback; accepted regressions remain intact. R01–R05/M01/M02/B06/O01.

### II-A.G — Technical exit [S201 automated checkpoint PASS; residual obligations open]

- [ ] Actual build + native QA, targeted ordinary GPU/Preview/scene parity, save/open/undo, typed negative tests, no unresolved compile/correctness blocker. Review capability and adapter inventory. Confirm all applicable I-B prerequisites and D23 deferrals separately.
- [ ] Record A obligations and exact B/C remaining work. No claim that all B/M/O cases pass; II-A is not standalone user release. **STOP** if ordinary authoring/transport/ingress remains nonfunctional, candidate source not compiled, or undeclared missing capabilities.
**Exit:** source+native+actual admitted target evidence for transport, one authority, owner-approved scope, documented residual adapters and manual gates. Then II-B.

**S197 checkpoint:** S196 owner log failed Cargo all-targets E0433 in `verify_optical_owner`; S197 restores `PreparedSource`/`PreparedSurface` imports. Remaining gates NOT RUN. S193 remains confirmed baseline.

## 14. BLOCK II-B — Unified Physical Shading, Layering & Geometry Context

**Entry:** II-A.G; real typed sources and ordinary indexed ingress proven, explicit remaining low-level adapters. Preserve S173–177 references. Implement physical capabilities against the one canonical RW_PBR Surface, not a new renderer or material profile. A physically valid user property can remain draft-only pending target proof, never silently approximate without approved scope.

### II-B.01 — MAS semantic assignment and provenance [partial source]

S197 prerequisite: actual multi-body Box/Cylinder producer role ranges now survive meshing, translation, retessellation and hidden-body changes; validate within each body. No invented persistent face identity or new assignment schema.
- [ ] Trace `BodySet`/semantic topology through evaluation, tessellation, wire, RegionalScenePlan; stable object/body/surface/slot UIDs and deterministic triangle section mapping. No transient index as persistent identity.
- [ ] Object default → Body → Surface → Face/Region specificity and independent instance slot override, exact material revisions. Define missing/ambiguous precedence diagnostics and generated Boolean surface policy.
- [ ] Model MG01 full four bodies, Box/Cylinder cap/side, multiple material slots and two shared-mesh instances, mirrored and nonuniform transforms. No authoring geometry splits to fake assignments.
- [ ] Retessellation, reindex, winding, copy/remap, slot replace, delete/Undo/reopen; geometry hash invariant on material-only change except explicitly justified coverage AS changes. Validate section cardinality/bounds.
**Exit:** native semantic ownership/provenance + render input receipts; actual owner addressing proof. M04–M08/M14.

### II-B.02 — GAS and real Shading Context transport [partial source]

S197 prerequisite: RegionalScenePlan records independent authored UV/frame context hashes; exact selected typed attribute demand and metric UV sample on the admitted wire mesh with MG01 independent source checks. CPU reference only, managed GAS fence preserved; no change to formal entry condition.
- [ ] Descriptor registry for POINT/CORNER RGBA and masks, FACE slots from MAS, required instance attributes; type, encoding, stride, count, finite, exact revision and semantic identity.
- [ ] Stable metric UV, authored frame and local/world positions; preserve seams and winding, interpolation and negative/repeated UV. No implicit planar projection when authored UV required.
- [ ] SC requirements derived from material IR, transport only used streams and explicit missing/optional behavior. Actual raster/primary/secondary/reflection/shadow/FINAL per-point data; attributes independent of albedo.
- [ ] Geometry Context/Vertex Color/Attribute graph source families; explicit color channels/mask semantics and binding, no fake texture for Context. Standalone Generator remains geometry independent.
- [ ] Barycentric numeric probe on known triangle and CORNER discontinuity; independent instances reuse prepared material but get own context and invalidate relevant history. Test world/object directions and metric units.
**Exit:** native+GPU data parity with known triangle, two instances and seam; no geometry context CPU-only deception. M09–M12/M14/B04/B08.

### II-B.03 — Shading frames / normal / tangent / height [S198 CPU reference; partial source]

S198 consolidates document and admitted Wire authored frame sampling, including explicit corner handedness, FP32 metric UV and degeneration rejection. Existing WorldFrame transforms supply strict decoded NormalTS (strength/rotation/mirror sign) and metric-chart height differential CPU references. MG01 compares carrier and document frame receipts and exposes explicit diagnostic inputs. No shader/ABI/target admission change. GPU AOV, chart-derived fallback, independent base/coat execution and real material graph height remain open. S197 Windows compilation failed on missing APIs actually present in source; S198 isolates direct Cargo qualification from shared target caches (probable stale artifacts, not proven). II-A.G remains open.
- [ ] Shared geometric vs shading N, T/B/sign, inverse-transpose normal, mirror handedness, nonuniform transforms, authored corners and chart-derived frames; distinguish exact source vs fallback policy.
- [ ] Independent base/coat normal/tangent context or explicit typed direction; correct coordinate space and active capability. Verify S151 tangent candidates and unsupported normal fences against actual Rust/C++/HLSL.
- [ ] NormalTS neutral/off/on, strength, map rotation and mirrored address mode; common-frame RNM/masked blending and robust normalization; physical height/bump semantics with explicit units and derivation if in approved scope.
- [ ] Independent numeric references and GPU AOV for N/T/B/sign and shading, same raw samples across passes. Compare RELAY/MAT authored frame fixtures; no invalid vector accepted and no silent replacement by geometric normal.
**Exit:** agreed frame and normal/height execution verified in raw targets. M09/M10/O11/B04/B08.

### II-B.04 — Opaque universal BSDF [S199 shared direct-response candidate; partial source]

S199 shares the canonical indexed opaque direct response in `rw_opaque_lobes.hlsli` across Raster/Preview direct light, Beauty Reflection Hit and DXR/FINAL ordinary opaque Eval. It uses the existing weighted base, Schlick/F82, reciprocal rough diffuse and single-pass coat approximation, with the DXR finite alpha floor 0.0016 and height-correlated Smith masking. The private BaseSpec canonical flag distinguishes exact indexed owner parameters from unbound compatibility; the previous compatibility branches remain unchanged. Both full mixture and dedicated specular PDF use the same microfacet functions, the existing VNDF sampler and existing proposal probabilities. Null below-horizon draws are not renormalized; zero coat skips top-lobe work. Scalar FP32 code in `rw_opaque_microfacet_core.hlsli` avoids cancellation at narrow peaks and uses rationalized Smith Lambda (isotropic and directional axes). The actual shared scalar arithmetic is portable-compiled and checked against independent FP64 formulas, projected-NDF and reflected-direction mass quadrature, axis rotation and probability endpoints. `ta2c_compiled_material_qa.mjs` adds this mandatory portable gate; historic accepted RT source checksum is preserved by reversing only the three precise S199 additions, not re-pinning. No changes to persisted graphs, transport ABI, admission table, SDK, Cargo.lock, RAW107 optical closure, IBL or reconstruction algorithms. This is a material-response candidate, not full OpenPBR, white-furnace, independent coat normal, multiscatter, rough BTDF or full image parity. Matched DLL/DXIL rebuild and actual new GPU evidence required; retain all 14 checkpoint gates and 78 named Rust tests. Do not request intermediate user test; accumulate the next II-B block.
- [ ] Reconcile base weight/color/metalness/diffuse roughness, specular weight/color/IOR/roughness/anisotropy in one closure with explicit hard domains and admitted bounded range. Reuse S148–152/S170–172, no new opaque fork.
- [ ] Reciprocal rough diffuse (current approximation qualify), Fresnel dielectric and conductor tint/F82; anisotropic microfacet sampling, PDF, eta and energy/multiscatter model per pinned reference and approved approximation.
- [ ] Coat weight/color/roughness/IOR/anisotropy/darkening; layer attenuation, independent frame, internal scattering or explicitly approved limitation. Single-pass/reference-only cannot claim full conformance.
- [ ] Integrate applicable U/F/D to actual shading point, evaluation/sampling/PDF consistent, zero lobe weight and endpoint reductions. Validate white-furnace, reciprocity, anisotropy rotation, IOR=1, dielectric/metal endpoints, roughness limits and two owners.
**Exit:** numeric independent oracle and real raw GPU opaque evaluation/sampling, no separate hidden profile. O01/O11/M01.

### II-B.05 — Coverage and traversal [S200 RAW107 finite coverage candidate; partial bounded optics]

S200 consolidates existing RAW107 traversal/interface and MG02R reference scalar arithmetic in `rw_dielectric_core.hlsli`. Fresnel/Snell evaluation uses a split IOR difference near matching media and a factored sine-squared term for wide ratios; exact matched IOR and TIR endpoints preserved. Rough dielectric uses the shared S199 stable GGX/Smith functions with existing admitted alpha and VNDF sampling; the refractive half-vector Jacobian is rationalized from `(ei*vh-et*ct)` to `(ei-et)*(ei+et)/(ei*vh+et*ct)`. Interface and substrate branch selection share a finite 23-bit proposal, return actual conditional mass and target/proposal correction; the diffuse return-to-incident-medium branch retains its own eta convention and applies event correction exactly once. Any-hit coverage and lossless-sheet shadow decisions use all 32 hash bits and exact endpoints, geometry ordinal in candidate seed; nominal finite bin error below 2^-32, not exact arbitrary sub-bin probability or a proof of GPU convergence. Existing RAW107 geometry/owner admission, eight-medium LIFO stack, finite event bounds, solid-shell full coverage, lossless smooth thin sheets, and exterior-only camera assumptions are unchanged. Homogeneous absorption uses shared per-channel Beer–Lambert arithmetic on actual incident path length (mm), with exact white/zero-path endpoints, avoiding neutral-channel NaN when the ratio overflows; diagnostic ratio admission stays stricter. No new texture/VM, spatial coverage, rough thin-sheet, inside-camera, overlapping medium, Raster/reflection inline query, FINAL optical or vendor-guide admission. The existing force-opaque ordinary AA and diagnostic probes are not optical coverage evidence. Source-only audit guards primary RAW early return, nonopaque shadow and continuation routes and Host RAW107 fence. Matched shader rebuild and raw optical scene/image qualification still open; no new renderer, SDK, ABI or persisted fields.

- [ ] Audit FORCE_OPAQUE, AS geometry flags, all rays/queries including reflection, primary, secondary, shadow, NEE and AA. Opacity=0 hole vs transmission=1 present glass.
- [ ] Conservative active coverage classification from U/F/D, exact texture filtering/mip and deterministic/stochastic policy for fractional alpha; no hidden cutoff or opacity from RGBA.
- [ ] Any-hit/inline candidate uses identical semantic material owner/context; ensure correct shadow/transmission separation. At classification change update needed AS flags; avoid shape rebuild for simple material edit.
- [ ] Test 0/1/checker/fractional, thin edges, shadow/reflection/secondary, AA/convergence and mixed body/instance owners; raw before reconstruction, guide/history implications carried to C.
**Exit:** coverage is physical presence on all supported raw passes; O03/O04/O05/O09.

### II-B.06 — Transmission and homogeneous media [S200 shared dielectric scalar core; bounded reference/candidate]

Local S200: 44/44 focused JS PASS; material execution preflight (existing packet, regional, optical fixtures and property staging) and TA.2c opaque portable PASS. Actual shared FP32 scalar C++: 165969 Fresnel/Snell pairs (max absolute Fresnel error 4.95054765e-6, transmitted cosine 1.02995256e-6), 42425 admitted-range rough transmission Jacobians (max relative error 3.7429005e-5), 144 absorption cases with segment composition; exact coverage endpoint/bin and corrected proposal checks. Portable reference also checked with double rather than long double. These are CPU scalar results, not HLSL execution or integrated BTDF/BSDF convergence. No new Rust tests; 78 named mandatory receipts and all 14 checkpoint gates preserved. At S200 delivery S198 was the confirmed baseline; superseded by S201 owner checkpoint. S199–S200 cumulative Windows/DXC/GPU tests NOT RUN locally. Full local JS suite not run for S200. No formal case promotion.

- [ ] Preserve RAW107 V3 Uniform-only qualified scope while replacing; Fresnel/Snell/TIR, rough microfacet BTDF eval/sampling/PDF and eta/radiance factors.
- [ ] Closed medium vs thin-walled, front/back normal, inside-camera and nested stack, medium ownership and entry/exit; bounded stack diagnostics; robust ray origin policy.
- [ ] Beer–Lambert actual path length in mm, exact reference depth, tinted shadows and neutral endpoints; no geometry thickness slider as path length. Homogeneous medium U constraints preserved until explicit spatial proof.
- [ ] Qualify applicable spatial surface tint/roughness/weight, not arbitrary boundary-dependent IOR; reject unsupported combinations. Re-author glass slab/wedge, acrylic/tinted/frosted/thin sheet and five historical transparent assets as new fixtures.
- [ ] Mixed opaque/coverage/transmissive owners/instances, HDRI and actual scene raw transport; compare legacy/indexed paired nested absorption and ordinary+coverage captures per existing BUILD gate; no silent opaque fallback.
**Exit:** actual raw scene optics with independent numeric/pixel proof, explicit agreed limitations on raster/caustics. O05–O10/O14.

### II-B.07 — Advanced optical lobes [S201 shared scalar candidate / incomplete]

**S201 — Advanced optical and homogeneous random-walk arithmetic**

S201 uses `rw_advanced_optics_core.hlsli` directly in existing RAW107. Lossless smooth Thin Film uses the admitted wavelength bands in micrometres, stable substrate cosine from S200 and phase-scaled sinc/tanh series across the propagating/evanescent film boundary. Film-free, matched film and substrate TIR endpoints retain existing physical meaning. HG inverse sampling uses a factored `1-cos` for positive anisotropy and mirrored CDF for negative anisotropy; isotropic limit exact. Free-flight draws use the exact complementary 23-bit midpoint without clipping the longest finite bin; neutral volume attenuation and zero path are exact. Volume Russian roulette divides by the actual finite proposal mass (not the unquantized authored survival probability). No change to existing eight-level medium stack, finite 128-event ceiling, boundary-offset approximation, spectral band transport approximation or admitted homogeneous-media scope. No new GPU ABI, graph formats, F/D advanced carriers, Fuzz or full physical closure admission. SSS remains the current approximate van de Hulst inverse plus random walk; no new albedo calibration at index-mismatched boundaries. Dispersion retains the actual Cauchy three-band approximation, not full spectral reconstruction.

Evidence: actual shared FP32 portable scalar tests: 362250 film comparisons against independent complex Airy; max absolute error 4.157845e-5 away from substrate critical band |kz²|<1e-4; global max 0.001866975 near critical (explicitly bounded, not full precision qualification). HG 1100000 cosine comparisons, max 5.438424e-7, first moment max error 1.719177e-8, second moment and monotonicity checks. Free-flight 48 cases max relative 7.550504e-8; 30 attenuation cases incl exact neutral endpoint and segment composition. Existing production optical decoder exercised in 75 SSS channel/scale cases, 80 Abbe/scale/IOR combinations and 15 gray-shift coefficient cases; existing independent oracle and sidecar owner checks retained. Six focused JS suites 44/44 PASS; material execution preflight and TA.2c portable PASS. No new Rust tests; 78 named native receipts and 14 checkpoint gates unchanged. At S201 source delivery S198 was confirmed; subsequent S201 owner checkpoint PASS. S199–S201 shader/DXC/GPU execution NOT RUN locally. Full local JS suite not run. No formal case promotion.

The single existing checkpoint for S199–S201 passed on the owner system; see S201 receipt above. II-B.07 remains open (Fuzz, full combined-lobe energy and raw GPU validation, SSS calibration, spatial advanced carriers). Next work: resolve remaining advanced-lobe scope, then II-B.08 EDF/light transport; do not mark II-B.G or III admitted before evidence.

- [ ] Subsurface: typed radius mm, color/radius scale/anisotropy and physical units, sampling/energy; define actual supported transport/approximation, test scale and boundaries.
- [ ] Fuzz: weight/color/roughness and layering attenuation, grazing response and energy, independent U/F/D where applicable.
- [ ] Thin Film: thickness µm, physical IOR and interference model, spectral-to-working RGB approximation with exact reference; verify interference extrema and precision, no generic normalized units.
- [ ] Dispersion (Abbe/scale), scattering and medium parameters per pinned contract; define admissible homogeneous behavior, negative domains and stable sampling.
- [ ] Endpoint zero weights reduce to same underlying closure; combined active lobes exercise eval/pdf, energy and independent raw GPU evidence. Any deferred lobe requires owner decision before III, not a reserved UI slider.
**Exit:** approved complete physical scope implemented and tested; O11/O12/O14.

### II-B.08 — EDF / photometric scene lighting [S202 shared measure and multi-owner native reference; production open]

**S202 — Shared light measures and multi-owner spatial EDF reference**

S202 integrates `rw_light_measure_core.hlsli` into existing DXR environment and virtual-rectangle light sampling: scale-normalized power heuristic (no denominator floor), common area-to-solid-angle PDF for forward and reciprocal card proposals, and common BSDF support predicate (finite PDF > 1e-9, shading cosine > 1e-5, geometric side where active). HDRI NEE and dedicated specular NEE use unit MIS weight if there is no supported competing continuation, including terminal depth; previous-primary diagnostic replay follows the same support rule. FINAL virtual-card NEE checks the BSDF-side gate independently from the light-visibility gate. The original virtual lights remain additive, not TLAS mesh emitters. Existing BSDF, light selection, RNG, roulette, PDF floors outside the heuristic, scene lighting calibration, legacy radiance and visibility policy are not otherwise changed. Numerical proof covers bounded FP32 domains, not arbitrary dynamic range or DXR convergence. Exact reverse S202 changes preserve the historical RT and S130 pins. Mandatory shared scalar gate is included in `final_s123_source_qa.mjs`.

`SceneSurfaceSampleBatch` generalizes the existing S177 selected-owner reference to an explicit set of up to 256 material owners using one area proposal over expanded admitted MAS spans. Complete authored UV coverage for all selected nondegenerate triangles is checked before sampling; missing owners, absent UV, empty area, cancellation and work budgets fail closed. Demands carry ordered sample index, material UID and metric coordinates; values require matching index/owner and exact count. An explicit zero EDF contributes zero; unknown owners are never implicitly included or assigned zero. Single-owner `SurfaceSampleBatch` delegates to this common sampler/evaluator and preserves its existing Host receipt. New multi-owner API is a CPU reference, not yet wired to scene-wide authorized Material IR or UI. Typed EDF inputs still use the existing bounded coat reference; owner/index tags are not a persisted source lease or cross-batch digest. Uniform flux CDF and spatial area proposal remain distinct. All blockers retain the explicit two-sided opaque geometry-only oracle policy. Receiver-relative sampling now subtracts translation before adding local offsets and uses the same relative direction for EDF, PDF and visibility; the reported world position can still round at large coordinates.

Local evidence: 132/132 focused JS PASS; portable actual shared light arithmetic 20164 MIS weight pairs (max abs 6.30617858e-8), 256 area/solid-angle conversions incl mm/metre invariance (max rel 1.50446009e-7), 20000 reciprocal card quadrature rows and support endpoint checks PASS; existing FINAL preflight and historical RT pin PASS. Both source censuses, Rust static guards, batch and HLSL lexical guards PASS. Two new Rust regression tests in existing `gpu_photometric_native` module cover multi-owner area/zero/exact sample identity and large translated coordinates. Native execution and DXC/hardware for S202 NOT RUN locally. All 14 gates and 78 mandatory PCS named receipts remain; no new BAT. Continue accumulating (no intermediate owner run requested).

II-B.08 remains open: scene-wide authorized U/F/D acquisition and identity/leases, calibrated light/HDRI and reference white, physical one/two-sided coated EDF integration with actual opacity/medium visibility, mesh-emitter NEE and reciprocal material-BSDF MIS, accelerated scene traversal and raw GPU illumination evidence. Existing advanced-optics gaps (Fuzz, SSS/combined lobe energy and spatial support) remain. Next: II-B.09 physical closure Mix/Layer and canonical renderer cutover prerequisites without promoting II-B.G.

- [ ] Re-run existing Rust S173–177 regression, verify paired U/F/D, actual mip-0 physical F vs CPU D/normalized reference, seam/repeat/mirror/nonuniform area, unknown vs zero, cancellation and seeded error estimates.
- [ ] Finalize calibrated scene units and reference-white/exposure semantics; distinguish photometric luminance cd/m², luminous exitance lm/m², flux lm, illuminance lux and renderer radiometric/relative quantities. Legacy unitless emission is not silently converted. Studio lights/HDRI calibration explicit.
- [ ] Integrate full directional EDF with actual coat/fuzz/coverage policy; physical exitance consistency, front/back emission, area unit and world transform, material sampling at selected points.
- [ ] Extend selected-owner area reference to scene-wide light sampling only after source qualification: distributions over actual owners/triangles/UV, conservative proposal, zero/unknown emitters, correct PDF for actual sampling measure and changes under instance/field edits. Decide exact CDF vs bounded proposals from evidence.
- [ ] Visibility uses admitted material/coverage/medium semantics, not S177 opaque-only blockers; robust acceleration and endpoint policy. Evaluate light/BSDF reciprocal PDF, MIS weights, direct and indirect emission on actual renderer, independent random streams and convergence.
- [ ] Native GPU resources/LOD/footprint parity, emission buffer identity/invalidation/residency; preserve existing legacy radiance regression until explicit replacement. Actual raw illumination/shadow tests with known area/intensity and blocked/unblocked reference, flux and lux numerical error/CI; measure budget, not just 1024-sample CPU display.
**Exit:** physical emission admitted only with calibrated model, raw GPU lighting and numerical reference; O11/O13/O14/O10. S177 itself not GPU admission.

### II-B.09 — Physical Mix/Layer and canonical renderer cutover [S203 bounded closure candidate; open]

S203 introduces the internal `rw_closure_core.hlsli` shared by canonical opaque mixture PDF and RAW107. The existing conditional metal/transmission/subsurface/diffuse proposal is centralized with exact finite-bin joint mass and correction, preserving salts, branch order and independently selected medium identity; the correction remains at the surface event, not at an earlier volume collision. Smooth lossless coat over the admitted Lambertian substrate uses the rationalized escape series rho*T/((1-rho)+rho*T), with exact zero/white endpoints; the existing reciprocal 16-node interface quadrature is shared with the portable oracle. This is not generalized rough/colored Layer, nor a complete cross-target cutover.

The native `ThinSheetMix` reference uses two already admitted lossless symmetric sheets in the same local incident frame, with independently evaluated IORs and exact bundle identities. It distinguishes conditional, joint, marginal semantic event mass and directional delta mass (holes and sheet transmission share the forward direction); no continuous PDF, averaged IOR, fictitious medium or active solid mix. Exact inactive endpoint branches are not evaluated. Unrepresentable mixture intervals/masses are rejected. Existing MG02 THIN_SHEET Diagnostic returns the proof and validates both identities and mass receipts in its existing UI. The older `PreparedDielectric::mix` same-interface API is unchanged. No persisted graph/schema, palette, ABI, SDK or target capability change.

Local evidence: 134/134 focused JS PASS; material execution/TA.2c portable preflights and historical RT pin PASS; new actual shared FP32 portable oracle: 1331 substrate combinations, 10648 branch choices, 539 mixture scalars, 81 hemisphere-transmission comparisons, 132 layer cases; max relative correction error 2.581186e-7, scalar mixture 9.403955e-8, max absolute average transmission 7.365220e-6, layer 8.821199e-8. Independent normal-incidence two-GGX mixture evaluation/sampling/PDF oracle (five weights) includes null draws: max estimator absolute error 7.31981e-8 and integrated accepted-mass error 2.20804e-6. This is a bounded numerical oracle, not full BSDF or GPU scene white furnace. New Rust regression `s203_thin_sheet_closure_mixture_keeps_measures_and_identities` is mandatory in Material native suite (79 named total); Rust/DXC/Windows and full JS suite not executed locally. S201 remains confirmed automated baseline. Accumulate S202–S203; no intermediate owner run. II-B.09 and II-B.G remain OPEN: arbitrary closure graphs, general Layer/medium/frame interaction, spatial optics, Fuzz, actual multi-owner EDF lighting and indexed renderer image parity still require implementation/evidence before II closure; no adapter retirement or formal case promotion.

- [ ] Keep Bundle Blend and property algebra distinct from optical closure Mix and Layer. Explicit typed weight, endpoint identity, normal/frame compatibility, categorical/medium rules and no IOR averaging by arbitrary scalar interpolation.
- [ ] Mixed closure eval/sampling/PDF and energy; nested coat/medium interactions, lobe probabilities and exact active context. Reuse existing scene and preview renderer.
- [ ] Unify ordinary/optical indexed execution, V2/V3/private raw masks only removed after same fixture actual pixel/physical parity. No second authored Material type or two permanent shading authorities.
- [ ] Verify neutral/opaque/transparent/mixed owner and raw renderer gates, exact admission and explicit unsupported limits. Retire low-level adapters when proven; remaining target-specific adapters must have C.06 exit.
**Exit:** one canonical physical pipeline for approved scope and no mode-specific material definition. O12/O01/O10/M01/B06.

#### II-B.09 — S205 partial CLOS-I1 implementation

Existing shared microfacet core owns finite-width local GGX visible-normal sampling and proposal thresholds. Existing world-frame adapter used by ordinary isotropic/directional reflection and RAW107 half-vector generation. Stable warped-disk height replaces cancellation-prone subtraction; preserve source widths, random salts, full/dedicated density distinction, null direction handling, exact owners and target fences. Portable tests exercise actual common scalar code against independent quadrature (see QUALIFICATION); no HLSL/native/GPU equivalence claim. CLOS-I1 remains ACTIVE: route/owner/context receipts, invalid-active vs unbound and integrated Eval/Sample/PDF evidence remain mandatory. No lobe, wire or retirement change.

#### II-B.09 — execution integration order (S204-DOC / revision 2)

Owner direction: fix real closure execution boundaries; new code must primarily unite existing mechanisms, not create another Material Engine; update this plan and consolidate documentation. Source route inventory and removal gates CLOS-1…7: [existing contract 06](../contracts/material_geometry/06_RW_MATERIAL_EXECUTION_SOURCE_BOUNDARY_RU.md). Execution refinement of II-A/B/C, not another roadmap or a new D28. S204-DOC was documentation only; S205 starts CLOS-I1 source implementation. No formal case promotion.

| Slice | Work / prerequisites | Exit evidence / owner |
|---|---|---|
| CLOS-I0 (S204-DOC) | Source route E01–E10, shared vs divergent math, target fences, replacement gates; master and current docs synchronized | Source identity, docs layout, unchanged production bytes, unchanged 110 case entries. Not runtime proof. |
| CLOS-I1 (S220 integration PASS / partial qualification) | II-B.04/09 + II-A.06/07: exact route/owner receipts; narrow ordinary opaque integrated Eval/Sample/PDF (diffuse + base specular + admitted coat). Reuse S199–S203 headers and existing RT sampler; clarify full vs dedicated PDF, null events, legacy unbound vs invalid. No new authoring nodes, API freeze or lobe scope. | CLOS-1/2 focused fixtures, independent numeric oracle, actual runtime branch proof at accumulated checkpoint. Material native + GPU. Raster/Reflection use shared Eval; RT owns integrator. |
| CLOS-I2 | II-B.05/06/09: align optical event and ordinary closure measures, coverage/visibility, thin/solid, branch/medium identity; retain RAW107 fences. Reuse dielectric/closure core; compare active context and transport measure before consolidating duplicate sampler. | CLOS-3: exact branch/delta/continuous probabilities, medium stack, finite proposal correction, mixed raw scene. GPU + Material. |
| CLOS-I3 (PARTIAL / FINAL secondary and live Pilot pending) | II-B.01–03 + II-A.03–06 prerequisites: relevant MAS/GAS/SC, actual per-hit geometry/frame, base/coat independence, typed spatial carriers. Do not defer prerequisites needed by I1/I2; resolve narrowly before their proof. | CLOS-4: exact owner/UV/attr/normal GPU AOV, source/mapping identity, rate-specific admission and negative fixtures; geometry + compiler + GPU. |
| CLOS-I4 | II-B.04/07/09: missing physical lobes, multiscatter/energy, Fuzz, SSS calibration, combined graph, rough/colored Layer and independent frame/medium. Build on integrated closure boundary. | CLOS-5 physical part; supported ranges, energy/reciprocity/white-furnace and raw captures; Material + GPU. No scope deferral without agreement. |
| CLOS-I5 | II-B.08: S202 light measures + real scene-wide EDF/mesh emitters, actual BSDF/EDF MIS, medium/coverage visibility, calibrated lighting. Requires appropriate I2/I3/I4 capabilities. | CLOS-5 lighting part, raw direct/indirect and reciprocal PDF/visibility, physical units, reference and GPU; GPU + compiler. |
| CLOS-I6 | II-B.G: prove integrated physical model and residual II-A requirements; retire individual superseded closure equations only after proven replacement; preserve CPU references. | CLOS-6, applicable B/M/O cases, native/hardware technical gate. No unconditional stage PASS on source tests. |
| CLOS-I7 | II-C.01–06: complete per-target admission/parity, capacity, D24/D25, MAS authoring/interchange, remove temporary carrier/adapters per CLOS-7; final II-C.G | All existing technical gates and formal subcases; matched runtime, actual owner acceptance. Only then III. |

Slices are engineering dependencies, not mandatory user releases. I3 prerequisites may precede I1/I2; actual closure must never consume unavailable context. D23 residual I-B runs in parallel. Integrator-specific sampling/IBL/reconstruction policies remain legitimate only if derived from common physical semantics and limitations explicit; numerical oracles remain independent. Compare exact effective semantic request and raw hit/AOV, not different cameras or tone mapping. Preserve existing native renderer, source pins, authoring, packet/indexed ABI and Pilot. Necessary ABI change requires separate approval, affected consumers and migration. No silent optical-to-opaque fallback. Technical exit requires actual evidence, not merely a common header or shared Rust types.

### II-B.G — Technical exit [NOT RUN]
- [ ] All agreed raw material features execute natively with applicable U/F/D/Context, actual GPU compile/readback/pixel/physics tests; MAS/GAS/SC integrated. Compare MG01/RELAY/MG02R/MG02S, current fixture bounds and independent oracles. No unsupported active feature silently dropped.
- [ ] Record explicit limitations/deferrals approved by owner; do not defer foundational optics to VI. Current raw target parity/reconstruction/capacity/D24 are C tasks. Retain all parent O/M/B cases until complete.
**Exit:** physical foundation ready to be integrated across production targets. STOP on missing raw physical implementation without approved scope.

## 15. BLOCK II-C — Production targets, D24/D25 and II qualification

### II-C.01 — Render target semantic parity
- [ ] Inventory actual pass map: Material Preview, Raster/BEAUTY Reflection, RT Interactive/Progressive/raw DXR, AA, shadows, FINAL. Match UMP, exact indexed owner and context, actual admitted source policy; distinct quality strategies only.
- [ ] Qualify coverage, transmission, HDRI/studio lights, opacity/normal/mip/footprint and emission on applicable targets. Approved raster approximations explicit, unsupported target blocked; no silent mode substitution.
- [ ] Guides/history/reconstruction baseline for admitted material types, raw vs reconstructed results, resets/cancel/device loss, same-hit and motion context; full production optimization in VI, foundational parity now.
- [ ] Ordinary managed Scene and foreground Preview identical semantic request/payload; compare real GPU pixels and reflection-on/off. Independent material preview settings not main-scene mutation.
**Exit:** B06/M01/O03–O10/O13/E02 technical target evidence.

### II-C.02 — GPU Capacity, residency and performance
- [ ] Census actual source limits and scope (baseline: 8 sampled sources/dynamic table, 32 instructions/program, 64 programs, 20k bindings, 112 images, 128 rows, ~512MiB packet, 64MiB field/artifact budgets); confirm current producer/admission/consumer rather than assume these are hardware maxima.
- [ ] Bench >8 truly distinct sources, two independent complete PBR Bundles + mask, nested Blend, mixed roots, 10/50/100 materials and up to 1000 shared/independent instances with actual profile/hardware. Capture cold/warm compile, upload, dispatch, input→present p50/p95, RAM/VRAM.
- [ ] Design minimum table/descriptor/CSE/residency changes based on measured bottleneck; no arbitrary limit increase. If ABI/root signature changes, separate approved gate and matching all consumers.
- [ ] Test at/over-limit, exact negative admission, resource/descriptor/fence lifetime, stale/cancel/device-loss, no partial packet mutation; no silent bake/downscale/drop channels. Immutable FINAL retains snapshots despite current edits.
- [ ] Thresholds agree before measuring; capture hardware/profile/scene identity; regress prior accepted cases and repeated orbit no compile.
**Exit:** B09–B12/M03/O13/E02/E03 actual GPU capacity and resource qualification, not portable count-only fixture.

### II-C.03 — MAS authoring and regional interchange
- [ ] Ordinary object/body/surface/region slots author/edit/remove/override in existing scene and inspector, select actual semantic target, undo/save/open and copy/remap; no hidden geometry splitting.
- [ ] GLB standard primitive materials and linear COLOR_0; explicit G4 export variant (R SurfaceID/255, G damage, B dirt, A wet), independent from canonical GAS. ID overflow rejected; no treating G4 channels as universal color.
- [ ] Validate external RW_MESH/resource boundary where actually used: stable semantic identities, units/axes once, explicit published revision and hash, no private domain reads. New MAX→Component interoperability is not implied by RW_MODEL producer document; use actual export contract.
- [ ] Full multi-body/independent instances, region import/export, UV/frame/attrs, retessellation ambiguity and missing resources. Preserve Pilot immutable pins and no automatic publication/update.
**Exit:** M04–M08/M13/M14/E04 real native/UI and interchange checks.

### II-C.04 — D25 diagnostics / MG01 / RELAY
- [ ] Full isolated MG01 four-body specimen, multiple regions, two instances, known UV seam/frame, POINT/CORNER RGBA and masks; reset no mutation to working model, fixed identities; existing Diagnostic section only.
- [ ] Native AOV/ID: geometric/shading N, T/B/sign, metric UV grid, Object/World Position, Body/Surface/Slot UID, transient owner index, vertex color/alpha/mask/selected attr; no physical material change to fake AOV.
- [ ] Exact triangle/barycentric/units/IDs/revision/hash/frame/fence numeric probe, CPU vs actual GPU readback within predeclared tolerances, missing/stale/ambiguous rejects. Color ID visual only; no persisted diagnostic mode in Definition.
- [ ] RELAY nine regions and 4224/16896/38016 densities, standard medium preview; preserve charts/seams across density; common C++ generator and existing smoke. RELAY ≠ MG01 provenance proof.
- [ ] MG01R/MG02R/MG02S actual matching hardware logs, raw captures and meaningful specimen selection/receipt. No new standalone parallel renderer or QA mode in authoring palette.
**Exit:** D25 complete technical evidence for M04–M14/B09–B13/O13/O14 and applicable U/R.

### II-C.05 — D18/D24 Material Editor UI [partial source]
- [ ] Review all six workspace shell/layouts (Parameters, Textures, Tools, Generators, Generator Graph, Material Graph), dialogs/pickers, toolbars and common tokens, icon-first/no mode dropdowns. Use RW_UI_design/RW_NODE_design and universal design/interaction scope.
- [ ] One 3D Preview host in right column top, collapse to header, detach child window, reattach exact position, single renderer/session owner; preserve selected material/source, camera, scene settings, resize/DPI, stale frame and cancel.
- [ ] Own independent Preview object/camera/lighting/background state, RELAY and qualified specimens; 2D Field/Image Preview separate. No extra production renderer, no changes to Pilot/window ownership for convenience.
- [ ] Material Graph layout left Resources (SYSTEM Materials/Textures/Generators, search/groups/previews, direct insert/pin/copy), center graph, right Preview + Parameters/Scene tabs. Move current left SCENE to right; distinct system resources vs scene instances. Native registry-driven compact ports and inspector.
- [ ] Pointer capture, undo/redo/cancel, keyboard focus, narrow width, DPI 100/125/150 (200 for U02), navigation and dirty return, UI-only state no effective/build hash change. One implementation pass before III, comprehensive manual library acceptance per D23.
**Exit:** D24 implemented in actual ordinary application, Windows functional smoke; U01–U08/A09/D18 manual comprehensive gate carried explicitly to III if allowed.

### II-C.06 — Palette and adapter/code cleanup
- [ ] Finish 178/55 rows and 172 capabilities with native/ordinary editor evidence; no dead technical kernels exposed, no duplicate authoring nodes/modes or legacy loaders solely for experimental scenes.
- [ ] Close II-A.01 adapter register: remove remaining six-slot projection/private raw/V2/V3 compatibility path if replacement proven, remove obsolete callers/assets, preserve independently useful numerical tests and protected infrastructure. Keep only explicitly approved target-specific strategy not second authority.
- [ ] Final runtime capability matrix, exact version/ABI and known limitations; no placeholder support flags. Update current HANDOFF/BUILD/QUALIFICATION as current-state docs; no appended historical chronicle.
- [ ] Reconcile old source assets still needed for tests vs production. Full 321 Generator catalog replacement III, not destructive cleanup now; SYSTEM material canonicalization already A/B. Remove DEV/QA authoring controls except approved D25 diagnostics.
**Exit:** B13/O01/O02/R05/E05, D26 completion.

### II-C.G — BLOCK II technical qualification [NOT RUN]
- [ ] Full clean source preflight, JS, Cargo, MSVC/DXC, matched Host/DLL/shaders, PCS and Material QA, actual Windows/Pilot and hardware GPU receipts. Run all applicable B01–B13/M01–M14/O01–O14 + A/P/U/R/E technical subcases; no acceptance promotion without exact evidence.
- [ ] Full scene/Preview parity, real source combinations, stress, resource lifetimes, geometry/MAS/GAS/SC, optics, D24 implementation, D25 diagnostics, save/reopen/undo and Pilot protected behavior. No fundamental material capability postponed to III/VI without explicit agreed scope.
- [ ] D23 manual corpus cases assigned to III with concrete IDs; list unresolved diagnostics separately, agree owner acceptance. One cumulative FULL SOURCE delivery at agreed package boundary. Mark new accepted baseline only after owner approves.
**STOP:** technical native/GPU gate failed; unqualified physics presented as supported; hidden adapter/fallback; D24 not implemented; capacity not measured; no exact evidence. **GO III:** mandatory II technical gates satisfied, D23 manual corpus obligations explicitly preserved.

## 16. BLOCK III — Professional Generator & Complete Learning Library

### III.01 — Final operator coverage inventory
- [ ] Map every active Generator/Material descriptor and 172 mathematical capabilities to tested new graph references, port/rate/domain, valid/invalid ranges and expected numeric/visual output; all 178/55 decisions reconciled, no missing math.
- [ ] Separate simple Reference micrographs from applied Examples and internal QA fixtures. 36 themes are curriculum, not maximum count. E01–E11 and five PCS examples verified, add remaining E12–E36 and more where coverage requires. Existing 12 material-geometry exercises integrated.
**Exit:** coverage matrix precise and no falsely complete rows. C02/B13.

### III.02 — Native professional Generator library
- [ ] Re-author 8 starter families minimum per LESSON_PROGRAM, real parameterized tools, primary/advanced controls, units/physical size/seed, variants and Module public interface. Use only qualified palette/source types.
- [ ] Build industrial panels, patterns, gradients/noise, masks/composite datasets per approved register themes; exact output role metadata and sparse typed Bundle, independent output selection; no inferred optical semantics.
- [ ] Test independent instances/copies, exact resource revisions, local overrides and complete Extract/Expand and multi-root import/export; bounded evaluation and failure isolation.
**Exit:** native new library, not copied old authored JSON. C03/C04/P05/P06.

### III.03 — Complete editable Examples and Reference
- [ ] Reference per math capability/active node variant, Examples for graph editing, gestures, controls/links/undo, Generator→Material, RGBA/data/mask, partial Bundle, physical material and geometry context. Exact ports/params and expected output; examples open/change/save/repair, not screenshots only.
- [ ] Native numerical reference, actual UI and GPU output where applicable, no orphan node or unavailable port. 100% evidence coverage by actual admitted features (new additions also covered).
**Exit:** C02 and D23 corpus functional proof.

### III.04 — Library UX + retirement
- [ ] Catalog preview/cold/warm, search/groups/variants/virtualization, exact navigation/draft/pin/reopen; no automatic latest, no preview as source. 10/50/100 material workspace stress.
- [ ] Audit all 321 old authored rows (48/78/162/33), remove old production assets, indexes, dependency closure and obsolete readers, keep strict math fixtures and user files. No empty catalog interim presented as final.
**Exit:** C01/C03/C05/C06, actual catalog audit.

### III.G — Comprehensive authoring/library acceptance
- [ ] D23 deferred A/P/D18/D24 and functional/visual I-B/II/III corpus, applicable U/R/E, C01–C06; actual Windows screenshots/DPI, native and GPU evidence; save/open/undo, navigation, common descriptor and no alternate editor.
- [ ] All coverage rows exercised with exact new graph refs; source and current evidence docs; accepted baseline only on owner approval. No unqualified optical library.

## 17. BLOCK IV — Professional Surface Tools

### IV.01 — Geometry-aware contexts
- [ ] Direction, Height, Edge, Distance, Cavity, Curvature; precise local/world unit and domains, analytic vs evaluated mesh approximation, provenance and validity. Native oracle across scale/nonuniform/mirror and retessellation.
- [ ] Explicit context nodes use common GAS/SC/Material/Generator semantics; no special renderer or implicit bake. Unsupported topology rejects with clear diagnostic.
**Exit:** D01/T01/T02.

### IV.02 — Procedural surface attributes
- [ ] Wear/Dirt/Detail/AO masks, reusable semantic inputs and module controls; compose normal/detail with existing qualified common frame. Stable authored attr identities, re-evaluation/invalidation and material assignment independent.
- [ ] Test multiple bodies/instances, parameter edit, geometry changes, selected feature and render context; exact export only on requested profile.
**Exit:** D02/T03.

### IV.03 — Paint and explicit reprojection
- [ ] Author typed vertex/corner or supported parametric paint data, brush and stroke transaction, preview then one Undo, cancel no mutation. Stable binding, seams and interpolation, no direct mutation of arbitrary derived triangle index.
- [ ] Topology change: CURRENT/explicit reprojection, missing/ambiguous diagnostic and repair; no silent snap or lost paint. Save/open, exact revision and attribute hash, explicit bake/export; preserve G4 mask mapping.
**Exit:** T04/T05/T06.

### IV.G — Professional Surface workflow proof
- [ ] Real wear/dirt/detail/paint examples/modules with learning coverage, geometry/MAS/SC/RT parity, native/Windows/GPU, performance and frozen FINAL; D01/D02/T01–T06 + R/E; no geometry rewrite.

## 18. BLOCK V — Professional Material

### V.01 — Complete professional authoring
- [ ] Native capability-driven property groups and units/defaults/limits, presets, graph and direct property inputs, explicit surface/Bundle/closure, compact PCS controls and Material Set UI. No unsupported slider advertised.
- [ ] Master/Instance reuse with exact source revisions, public params and independent override, variants, navigation and explicit update; preserve one authoring authority.
**Exit:** V01/V02/V04/V05.

### V.02 — Curated industrial material library
- [ ] Painted/bare metal, plastics, rubber, coated/worn, glass/acrylic clear/tinted/frosted/thin, cutout/perforated, emission, textile/fuzz and SSS/film in approved qualified scope. Editable graphs and physical ranges; not flat textures only.
- [ ] Use actual Generator/Geometry Context and masks, independent instances and body/surface assignments; variants, master and physical presets; all exact source dependencies, no new material type or persistence store.
**Exit:** V03/V05/V07.

### V.03 — Production material workflows
- [ ] Author → assign → override/modify source → preview → save/open/undo → explicit export supported → RT/FINAL; exact source and target diagnostics. New learning references for every new active feature.
- [ ] Actual professional multi-body scenes and real workload for VI, compare material semantic parity, measurements and visual review; no first optical core implementation here.
**Exit:** V06/V07; V.G all V01–V07 + R/E owner acceptance.

## 19. BLOCK VI — RT & FINAL Production

### VI.01 — Raw transport quality and pass map
- [ ] Actual Interactive/Progressive/AA/Reflection/FINAL pass map and shared material semantics; deterministic seeds, converged reference, noise/fireflies/rough glass/secondary visibility/energy, approved tolerances; preserve UV footprint/orbit regressions.
- [ ] Raw material comparison before denoise; distinguish sampling quality from material semantic mismatch; no shadow/opacity fallback.
**Exit:** F01/F02.

### VI.02 — Interactive performance and capacity tuning
- [ ] Measure existing native bottlenecks queue/shader/descriptor/AS/refit/compile/upload/present, cold/warm, shared/independent instance scaling 10/50/100 materials; actual high complexity and budgets, no hidden quality reduction.
- [ ] Tune minimal proven hot paths, resource reuse/lifetime and responsiveness; native quality authority, no duplicate JS algorithm. Device loss and stress regression.
**Exit:** F03/F07/E02/E03.

### VI.03 — Reconstruction
- [ ] Actual NRD/RR availability, guides depth/N/motion/roughness/material/visibility, disocclusion/reset/history and coverage/transmission; compare raw vs reconstructed, vendor backend not lexical shader test.
- [ ] Multi-layer optical limitations and approved approximations explicit; no forced reconstruction/unsupported fallback. Offline OIDN separate FINAL route.
**Exit:** F04/F06.

### VI.04 — Immutable FINAL and Viewer
- [ ] Freeze committed scene/material/geometry/attributes/slots/exact pins/camera/lights/profile/settings; retain resources until fence, progress true SPP, cancel/error no stale result. Edit working scene while job runs and verify unchanged frozen snapshot.
- [ ] HDR/linear capture/export, native Viewer A/B compare, OIDN, separate working viewport lifecycle, reproducible render identity. Shutdown/device-loss and missing dependencies; clean build ordinary Pilot.
**Exit:** F05/F06/F07/F08.

### VI.G — Integrated release
- [ ] All F01–F09 + R/E and prior gates, complete exact source identity, clean installation, actual native/Windows/GPU qualification, approved limitations and user acceptance. Preserve immutable source revisions and no unauthorized protected changes. Full production examples and learning coverage.

## 20. Separate non-critical-path backlog — Semantic Gizmo System

`RW_KERNEL_MAX_SEMANTIC_GIZMO_SYSTEM_0_2_RU.md` defines GZM-0..6 as candidate, not frozen or proven MAX implementation. Existing DIRECT/geometry authoring preserved through R04. RW_GEOM alpha.24 source not supplied in current S177 archive, therefore port proof blocked on exact input. Do not copy Three.js renderer or HSSM persistence. Keep out of II critical path unless owner schedules it; document independent future work, no alteration of approved Master Plan 5.5 scope.

- GZM-0: exact source and unit/basis/command audit; Box/Cylinder native Control Frame U3-A3, local move/rotate, snapshot/transient preview/one typed commit, undo/cancel/double-delta regression.
- GZM-1: common HandleSpec/resolver, visible picking, coherent camera/layout epoch, numeric and input lifecycle. Freeze API only after proof.
- GZM-2: semantic dimensions (not transform scale); canonical typed radius/height/width, snap and constraints.
- GZM-3: Construction patterns Count/PCD/radial/linear/mirror, stable source/derived lineage.
- GZM-4: relationship Lens and explicit local vs shared driver edits, no silent AST rewrite/detach.
- GZM-5: Surface Feature region/depth/path/junction, stable feature UID and explicit unresolved.
- GZM-6: Windows/DPI/perf/picking/accessibility/native geometry and production regression; flange end-to-end demo. No design freeze based on screenshots only.

## 21. Definition of working package and live documentation

At each internal checkpoint: record ID/status, source build/hash, changed files, exact contract and expected output, executed test commands and raw receipts, known missing evidence and reason, dependencies/owner, regression/rollback, next package. Reuse source manifest; do not re-pin at install. One authoritative Master Plan + current HANDOFF/BUILD/QUALIFICATION + six existing registers; use append-only history only outside live source tree. Implementation ledger can be integrated into existing capability and acceptance registers or current plan table, not a second inconsistent status source. Formal parent cases remain unchanged until every required subcase passes; D23 deferrals tracked explicitly, not waiver. Source tests and compiler tests separate from hardware and user acceptance.

**Current immediate task:** continue F1 selective property execution, PCS, exact source ingress and immutable owner preparation. F1 not closed; see current HANDOFF.

## Appendix A — All 110 original acceptance cases: mapping to execution packages

This appendix is derived directly from the S177 acceptance registry. It preserves original status and maps the case to approved execution owners; it is not new acceptance evidence. Where cases span multiple packages, parent stays open until all applicable obligations are met. R/E cross-cut every block; U/A/P D23 manual corpus gate III.G. Full scenario/expected/evidence remains in original `doc/registers/ACCEPTANCE_MATRIX.json`.

| ID | Original status | Scenario (from register) | Execution package |
|---|---|---|---|
| R01 | user_confirmed | RC356 ordinary PREPARE/Pilot launch; empty scene; Box without assignment | all / A.00 / II-C.G / VI.G |
| R02 | user_confirmed | Existing SYSTEM and ordinary Material; assign/reassign/remove assignment; geometry edit/delete/hide/undo | all / A.00 / II-C.G / VI.G |
| R03 | user_confirmed | Existing Generator Editor and Material Editor; fresh supported graph/project fixtures; Save/Open/Ctrl+S | all / A.00 / II-C.G / VI.G |
| R04 | user_confirmed | Camera, lighting/HDRI, DIRECT, transform previews, Viewer, supported renderer modes and FINAL | all / A.00 / II-C.G / VI.G |
| R05 | user_confirmed | Source diff, source/ABI/SDK/install identity, existing regression suite | all / A.00 / II-C.G / VI.G |
| A01 | not_run | Insert Blend in empty scene; drag/double click | II-A.02–04 / II-C.06 / III.G |
| A02 | not_run | Stripe/Noise/Checker standalone with Default UV | II-A.02–04 / II-C.06 / III.G |
| A03 | not_run | Stripe→Ramp/Mix; Noise→Mask | II-A.02–04 / II-C.06 / III.G |
| A04 | not_run | Local value .5 for Multiply; exposed 45° rotation | II-A.02–04 / II-C.06 / III.G |
| A05 | not_run | Two SYSTEM/SCENE materials→Blend→Result→second Blend | II-A.02–04 / II-C.06 / III.G |
| A06 | not_run | Split/Bundle toggles, individual overrides | II-A.02–04 / II-C.06 / III.G |
| A07 | not_run | Cycles, stale source, unauthorized, structural field→count | II-A.02–04 / II-C.06 / III.G |
| A08 | not_run | Draft missing input / invalid branch + unrelated valid result | II-A.02–04 / II-C.06 / III.G |
| A09 | not_run | Drag Escape/RMB/blur/outside, DPI, selection | II-A.02–04 / II-C.06 / III.G |
| A10 | not_run | Create and save/reopen new Generator and Material documents; unsupported legacy and malformed negative cases | II-A.02–04 / II-C.06 / III.G |
| A11 | not_run | Existing Generator Editor: Stripe/Noise → saved source → existing Material Editor → direct compatible slot or Blend mask → assigned Box | II-A.02–04 / II-C.06 / III.G |
| A12 | not_run | Same descriptors/port colors/units, cancel/undo and native conversion in both original editors; unassigned Box beside composed one | II-A.02–04 / II-C.06 / III.G |
| A13 | not_run | Review all 178 Generator declarations and 55 Material palette rows; implement core redesigned nodes | II-A.02–04 / II-C.06 / III.G |
| B01 | not_run | Two Generator Bundles+Stripes→Blend→Material | II-A.04/.06 |
| B02 | not_run | RGB/RGBA Image and Generator Color→Mask Y/R/G/B/A | II-A.04 |
| B03 | not_run | Partial bundle and slot overrides | II-A.03/.06 |
| B04 | not_run | Full PBR imported + procedural, common-frame normal | II-A.04/.05 / II-B.03 |
| B05 | not_run | Multiple composed roots and ordinary materials, multiple owners | II-A.06 |
| B06 | not_run | Preview / Beauty / RT / FINAL | II-A.07 / II-C.01 |
| B07 | not_run | Mapping-only, mask, demanded output, repeated edit | II-A.04/.06 |
| B08 | not_run | Color Mix/Scalar/Mask algebra/normal/height with diverse sources | II-A.04/.05 / II-B.02/.03 |
| B09 | not_run | Two independent full PBR bundles + separate mask with >8 genuinely distinct sampled sources | II-C.02 |
| B10 | not_run | Nested Blend, ordinary/composed materials, independent mapping, multiple owners; 10/50/100 materials | II-C.02 |
| B11 | not_run | At-limit/over-limit, descriptor/residency pressure, stale/cancel/device loss, fence lifetime | II-C.02 |
| B12 | not_run | All supported passes incl Preview/Beauty/RT/FINAL, frozen FINAL, reuse; controlled capacity performance | II-C.01/.02 |
| B13 | not_run | Complete review and execution of new palette across both editors | II-A.01/.02 / II-C.06 |
| C01 | not_run | Group/collapse/hide/reveal, external wires | III.01–04 / III.G |
| C02 | not_run | New Examples E01–E36 + math Reference and every final active node/function of both graphs | III.01–04 / III.G |
| C03 | not_run | New professional Generator library: eight starter families plus curated complete collection; all 321 old source rows | III.01–04 / III.G |
| C04 | not_run | Save/import multi-root closure, independent copies | III.01–04 / III.G |
| C05 | not_run | Large workspace, 10/50/100 materials | III.01–04 / III.G |
| C06 | not_run | Inspect production Generator catalog files, generated indexes, loaders, exact dependency closure and new example inventory | III.01–04 / III.G |
| D01 | not_run | Geometry-derived direction/edge/cavity mask | IV.01–03 / IV.G |
| D02 | not_run | Wear/Dirt/Detail/Normal composition, Master Instance | IV.01–03 / IV.G |
| E01 | not_run | Full Windows PREPARE, native Rust/C++/MSVC/DXC | all / A.00 / II-C.G / VI.G |
| E02 | not_run | Native GPU parity, stress, device loss/cancel/fence | all / A.00 / II-C.G / VI.G |
| E03 | not_run | Measured input→present/cold/warm/VRAM | all / A.00 / II-C.G / VI.G |
| E04 | not_run | Existing Pilot save/open/publication/permissions/CAS failure regression | all / A.00 / II-C.G / VI.G |
| E05 | not_run | Final clean tree audit, docs and source package | all / A.00 / II-C.G / VI.G |
| U01 | not_run | All visible names/categories/menu/tooltips in both graph editors; inventory all 178/55 rows | II-A.02 / II-C.05–06 / III.G |
| U02 | not_run | Creators subgroup stack, Compact/Detailed/Visual, nested sections, long names, resize DPI 100/125/150/200 | II-A.02 / II-C.05–06 / III.G |
| U03 | not_run | Both palettes click/double click/Enter/drag; canvas wire and pointer cancel; keyboard | II-A.02 / II-C.05–06 / III.G |
| U04 | not_run | Double click Generator in Material Canvas, exact source; dirty/changed/readonly/missing; return | II-A.02 / II-C.05–06 / III.G |
| U05 | not_run | Cold valid library and warm restart, no manual click; both generator card surfaces; new saved/published revision | II-A.02 / II-C.05–06 / III.G |
| U06 | not_run | Scroll/filter/resize/switch project and foreground; corrupt/unwritable cache, invalid recipe, saved draft, two revisions | II-A.02 / II-C.05–06 / III.G |
| U07 | not_run | Shared graph module dependency audit, browser/pointer/Inspector reuse, canonical styles | II-A.02 / II-C.05–06 / III.G |
| U08 | not_run | Ordinary PREPARE/Pilot; existing /0.3 and /3; baseline Box, both editors, D1-D7 representative native scenarios | II-A.02 / II-C.05–06 / III.G |
| P01 | not_run | Independent Radius locals; param/edge/expr mask fallback; save/open, disconnect/make-local and invalid active source | II-A.02–03 / III.G |
| P02 | not_run | Uniform length/count/color vs Field; typed math and broadcast; invalid dimension/enum/field→U | II-A.02–03 / III.G |
| P03 | not_run | Typed AST extraction parity Rust Construction/Texture/Material + JS; bounded invalid AST | II-A.02–03 / III.G |
| P04 | not_run | Vector components x/y/r/g/b/a, whole/partial switch, independent self component, cyclic vector read | II-A.02–03 / III.G |
| P05 | not_run | Internal/public interface; two pinned instances override public values; expose/unexpose with consumers | II-A.02–03 / III.G |
| P06 | not_run | Copy, paste, independent group, module Extract/Expand, binding/expr replace, Undo/Redo, saved internal revision reload | II-A.02–03 / III.G |
| P07 | not_run | Native active identity oracle: rename/layout, inactive fallback, equivalent expression, masked default, active value/dependency/seed, A→B→A | II-A.02–03 / III.G |
| P08 | not_run | Five PCS generators + real E01→Material→Box; both editor contexts; /0.4 and /4 roundtrip; actual native/GPU/Pilot | II-A.02–03 / III.G |
| M01 | not_run | Same prepared material/effective values in preview/BEAUTY/RT/FINAL, compare raw typed inputs; existing opaque baseline regressions | II-A.06/.07 / II-C.01 |
| M02 | not_run | Constant/image/generator/composition through UMP facade, exact pinned dependencies, no hidden bake | II-A.04/.06 |
| M03 | not_run | camera-only orbit no compile; shared material 10/100/1000 instances; p50/p95, RAM/VRAM, cache counters, invalidation | II-A.06 / II-C.02 |
| M04 | not_run | one object four Body/four materials, no geometry split at authoring | II-B.01 / II-C.03/.04 |
| M05 | not_run | slot replacement keeps shape geometry hash; AS changes only if necessary; Undo | II-B.01 / II-C.03 |
| M06 | not_run | cylinder cap/side different materials, same surface provenance | II-B.01 / II-C.03 |
| M07 | not_run | retessellation + boolean valid/ambiguous/missing provenance, no silent remap | II-B.01 / II-C.03 |
| M08 | not_run | two instances with independent overrides, shared material program/geometry where legal | II-B.01 / II-C.03 |
| M09 | not_run | RGB(A) triangle known barycentrics, raster and RT including mirrored transform | II-B.02/.03 / II-C.04 |
| M10 | not_run | corner discontinuity on shared vertex, UV/tangent/color alignment | II-B.02/.03 / II-C.04 |
| M11 | not_run | color channel→Blend Mask, not implicit albedo; same output preview/RT | II-B.02 |
| M12 | not_run | different attribute values per geometry/instance, same prepared material, history invalidation | II-B.02 |
| M13 | not_run | standard GLB COLOR_0 + primitive material and RW G4 packed channels exact, reject incompatible | II-C.03 |
| M14 | not_run | invalid counts/IDs/resources, missing attrs, topology ambiguity, cancellation/restore diagnostics | II-B.01/.02 / II-C.03/.04 |
| O01 | not_run | native property registry and per-target/per-source capability parity; inactive default neutral, unsupported active property hard diagnostic | II-A.01/.03/.05 / II-B.09 / II-C.06 |
| O02 | not_run | full/partial Bundle, explicit absent vs zero/default, split/combine/overlay, PCS bind/override and save/open, no legacy slot loss | II-A.03 / II-B.09 |
| O03 | not_run | opacity=0/1 and checker cutout in primary, shadow, reflection, secondary, FINAL; no force opaque misroute | II-B.05 / II-C.01 |
| O04 | not_run | fractional thin surface coverage, threshold/mip policies, convergence/AA, no color fringe, guide/history | II-B.05 / II-C.01 |
| O05 | not_run | opaque-vs-transmission differential fixture (opacity=1/transmission=1 glass, opacity=0 hole), Fresnel normal incidence and angle/TIR oracles | II-B.05/.06 |
| O06 | not_run | clear slab/wedge and acrylic, Snell, two interfaces, closed medium and inside-camera/nested-medium policy | II-B.06 |
| O07 | not_run | tinted glass absorption ratio vs measured path length; same reference depth in mm, not object thickness param | II-B.06 |
| O08 | not_run | frosted glass rough refraction, thin-walled sheet, generator-controlled roughness/tint; no incorrect fixed-texture-only route | II-B.06 |
| O09 | not_run | cutout/solid dielectric/opaque on separate Body/slots with instance overrides; visibility flags and AS invalidation | II-B.05/.06 |
| O10 | not_run | Preview, BEAUTY and RT/FINAL capability matrix, explicit raster limitations, raw/denoise guides/history; no silent opaque fallback | II-B.06/.08/.09 / II-C.01 |
| O11 | not_run | coat/anisotropy/normal/height/emission model oracles; advanced SSS/fuzz/thin-film/dispersion/scatter as exact pinned descriptor scope, energy/units, supported target restrictions | II-B.03/.04/.07/.08 |
| O12 | not_run | physical material Mix vs parameter Blend, endpoint equivalence, normal/frame and categorical rejects, layer energy, no IOR average as closure mix | II-B.07/.09 |
| O13 | not_run | budgets >8 sampled sources, program/descriptor scaling, pure attribute no dummy image, packet ABI reject, immutable FINAL, stale/cancel/device loss/offline PREPARE | II-A.05/.06 / II-C.02/.04 |
| O14 | not_run | old 5 transparent test assets re-authored as explicit model fixtures without modifying original; reference images/metrics, Windows/Pilot actual run; complete release cleanup/offline incl OIDN | II-B.06/.07/.08 / II-C.04 |
| T01 | not_run | Geometry direction/height/edge | IV.01–03 / IV.G |
| T02 | not_run | Curvature/cavity | IV.01–03 / IV.G |
| T03 | not_run | Procedural wear/dirt/detail | IV.01–03 / IV.G |
| T04 | not_run | Vertex paint | IV.01–03 / IV.G |
| T05 | not_run | Reprojection | IV.01–03 / IV.G |
| T06 | not_run | Export and attribute invalidation | IV.01–03 / IV.G |
| V01 | not_run | Registry authoring | V.01–03 / V.G |
| V02 | not_run | Master/instance PCS | V.01–03 / V.G |
| V03 | not_run | Curated materials | V.01–03 / V.G |
| V04 | not_run | Material Set UI | V.01–03 / V.G |
| V05 | not_run | Full graph composition | V.01–03 / V.G |
| V06 | not_run | Save/reopen/export | V.01–03 / V.G |
| V07 | not_run | Professional scenes | V.01–03 / V.G |
| F01 | not_run | Pass map and raw parity | VI.01–04 / VI.G |
| F02 | not_run | Optical reference and convergence | VI.01–04 / VI.G |
| F03 | not_run | Interactive production performance | VI.01–04 / VI.G |
| F04 | not_run | Reconstruction | VI.01–04 / VI.G |
| F05 | not_run | FINAL immutable job | VI.01–04 / VI.G |
| F06 | not_run | HDR/Viewer/OIDN | VI.01–04 / VI.G |
| F07 | not_run | Stress and failure | VI.01–04 / VI.G |
| F08 | not_run | Clean delivery | VI.01–04 / VI.G |
| F09 | not_run | Integrated release | VI.01–04 / VI.G |

**Source documents:** `doc/architecture/MASTER_PLAN.md` §§1–11, D16–D27; `doc/current/HANDOFF.md`, `BUILD.md`, `QUALIFICATION.md`, `IB_PCS_IMPLEMENTATION.md`, `CONTRACT_INDEX.md`; `doc/standards/RW_ONE_MATERIAL_CONTRACT_1_0_RU.md`, `RW_SMART_BUNDLE_SYSTEM_1_0_RU.md`, `RW_SMART_PROPERTY_RESOLVER_1_0_RU.md`, `RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md`; `doc/contracts/material_geometry/01–11`, `doc/contracts/artist_graph/01–10`, six `doc/registers` JSON; source seams §3.1. External resource, RPKG, shared module, design/interaction, migration prevention and SGS documents are cross-cutting scope references; not overriding Master Plan.





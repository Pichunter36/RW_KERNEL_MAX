# 10 — AUTHORING PALETTE REVIEW · BLOCK I DESIGN GATE

**Статус:** направление D1–D4/D6 и D7 принято к реализации по ответу пользователя «отлично, продолжаем». D5 утверждён пользователем: «все утверждаем и приступаем к реализации». Это не новый RC и не executable registry. RC356 Restore Baseline остаётся единственной рабочей базой. Точные ID, полное описание параметров и native qualification не объявляются завершёнными.

## 1. Инвентарь и фактические точки проблемы

Исходный аудит: 178 деклараций Generator (172 static active, 5 inactive, 1 dynamic composite); текущий source registry: 177 static executable, 0 inactive, 1 dynamic composite и 55 записей Material (3 активных действия, 20 активируемых composition operators, 32 planned). Для всех 233 строк в `registers/OPERATOR_REVIEW.json` заполнен `authoringProposal` с предлагаемым решением, именем карточки, блоком и причиной. Это не окончательные disposition/IDs; ни один из 512 входов не считается окончательно квалифицированным. Все исходные сигнатуры и математические описания сохранены.

| Файл RC356 | Наблюдение | Следствие |
|---|---|---|
| `ui/texture_graph/model.js` (`uniformDefault`, `choices`, `addNode`, `canConnect`, `branchRecipe`) | defaults по имени порта, константы только U.*, exact equality F/S, missing UV | Общий descriptor, локальные inputs и разрешение связи должны быть встроены в действующий редактор, не в новый граф. |
| `src-tauri/src/texture_graph.rs` (`validate_draft_with_records`, `rw_generator_graph_registry`) | Строгий список полей draft, exact equality при связях и выходах | Нельзя исправить только JS: native draft admission и все preview/publish paths должны согласованно понимать новый authoring. |
| `engine/rw_texture_engine/src/contract.rs` (`Input`) | `Literal`, `Param`, `Edge`, `Dependency` взаимоисключающие; Edge не хранит local fallback | Для нового авторинга нужен минимальный доменный контракт local fallback; не общий документ сцены. |
| `engine/rw_texture_engine/src/registry.rs` и `resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json` (внутри crate) | Native registry хранит типизированные kernel signatures; отфильтрованы неисполняемые IDs | Различать native op и artist node; существующий registry response — подходящее место read-only metadata, без отдельного Host. |
| `engine/rw_texture_engine/src/surface_shape.rs` | Direct mask primitives lower into corresponding analytic shape, затем `AnalyticCoverage` | 11 пар Shape/Mask можно представить одной карточкой с двумя выходами, сохраняя аналитическую структуру. Numeric gate остаётся. |
| `engine/rw_texture_engine/src/surface_mask.rs` | `MaskAdd` ограничен 1, `MaskDifference` ограничен 0; Value math без такого clamp | Нельзя стирать семантические различия ради сокращения палитры. |
| `ui/material_composition.js` (`operationPorts`, `normalizeComposition`, `validValue`) | Связи exact equality, V.scalar текущего Material ограничен [0,1], отдельные mapping/sample | Общая semantic policy нужна и здесь; Value не всегда PBR scalar. Не расширять допустимые физические значения слотов. |
| `ui/material_editor/services/material_node_registry.js` | В исходном массиве 20 internal composition entries активируются через COMPOSITION_OPERATORS; 32 planned не executable | Не превращать roadmap записи в рабочие ноды только добавлением metadata. |

## 2. Принятые направления и локальный контракт D5

### D1 — Artist node ≠ kernel operator

Сохраняем отдельные Generator/Material документы и текущий native execution. Общий semantic descriptor описывает видимую операцию и точную связь с kernel variant. Не обязательна пропорция одна авторская нода = один native op. Native IDs, если соответствуют математике, могут сохраниться как внутренние; не сохранять старую авторскую карточку/алиас ради сцен. Никакого нового Graph Document, Graph Host, сохранения отдельно от Pilot или нового renderer. Одна native policy authority, JS получает только проекцию. Конкретные новые IDs/version фиксировать в реестре по мере реализации утверждённой карты.

### D2 — Разумное объединение типов

Предлагается общая визуальная семья для Add/Multiply/Mix/Blend/Blur и т.п., с явно видимым типизированным вариантом. При вставке с провода тип может быть выбран автоматически только при единственном квалифицированном варианте; из Browser — однозначный default Value (для scalar math) либо выбранный конкретный тип. После вставки тип стабилен. Не менять уже существующие связи, тип результата, значения параметров при подключении нового входа. Любая смена варианта — явное действие с проверкой всех связей. Это не runtime-polymorphism и не универсальная меганода с десятками режимов.

| Семья | Различия, которые нельзя стереть |
|---|---|
| Add | Value: a+b; Mask: min(a+b,1). Например .8+.7 → 1.5 против 1.0. |
| Multiply | Value / Color / Mask: свой выход; linear RGB для цвета; не превращать Mask в Value без необходимости. |
| Mix | Интерполяция A+(B−A)×clamp(m); m имеет смысл Mask; для Normal — отдельная qualified нормализованная интерполяция, не RGB. |
| Blend | Value/Color могут иметь режимы mix/multiply/screen и opacity; Mask — свой bounded kernel; Bundle — отдельная операция по каналам. |
| Threshold | Value 0/1 или Mask coverage: сравнение может совпадать, тип результата различен. |
| Blur | Scalar/Color lattice Gaussian; px не mm. Не заменять signed-distance feather. |
| Height to Normal | Normalized Value с Amplitude mm и физический Height(mm) — разные входные варианты. |

Два списка в Browser не нужны: найти `Multiply` и выбрать тип в соответствующем контексте. Явные математические примитивы остаются доступны; новые возможности не объявляются активными до native proof.

### D3 — 11 семейств геометрических форм, а не 22 карточки

Circle, Rectangle, Rounded Rectangle, Polygon, Slot/Capsule, Ring, Chamfered Rectangle, Ellipse, Line, Arc, Sector. Один набор параметров и два выхода: **Shape** (аналитическая геометрия), **Mask** (coverage на текущем домене). Mask вычисляется только при demand, не растрировать Shape для Boolean/Array. При Shape→Mask допустима автоматическая coverage с известным доменом. Явная Coverage остаётся как математический инструмент, если требуется. Distance сохраняется как отдельная операция с явным качеством; не добавлять без нужды третий выход всем формам. Для кругов UI Diameter предпочтительнее, native radius = diameter/2 один раз. Center в mm, finite tile. Не подменять `pattern.dot` (relative cell radius) физической Circle.

Analytic Union/Difference, sampled Mask Union/Difference и SDF operations не объединять в один неразличимый Boolean. Они могут находиться рядом, но имеют явные типы и разную математику. Smooth/chamfer variants, metric morphology, px morphology, profiles и arrays сохраняют отдельные возможности. Не создавать один гигантский Shape node, содержащий все формы.

### D4 — Smart inputs, defaults, единицы

| Вход / операция | Предлагаемое поведение |
|---|---|
| UV в Stripe, Checker, Noise, Gradient, и opt-in Transform | Default UV текущего домена; explicit override; disconnect восстанавливает default. |
| Multiply | A=1, B=1 при создании; урок E07 явно меняет B на .5. |
| Add/Subtract | A=0, B=0. |
| Divide | A=0, B=1; B=0 — явная диагностика. |
| Power | A=1, B=1; недопустимая степень не исправляется автоматически. |
| Mix/Colorize | m=.5; два локальных цвета для Colorize (предлагаются текущие [.03,.03,.03]/[.7,.7,.7] linear RGB) и редактируемые A/B. |
| Clamp | Low=0, High=1, X=0; это Value operation, не скрытая обработка всех скаляров. |
| Shape/Instances/required resource | Нет выдуманной формы, изображения или нулевой маски вместо отсутствующей зависимости. |
| Stripe / Checker | Сохранить baseline Count=8, Coverage=50%, Cells 8×8 как кандидаты; UV Transform показывает Rotation в °. |
| Параметры повторения | Явно различать Count, Pitch, Tile Size; существующие repeat/count formulas сохраняются; новый physical mode только при exact derivation и проверке Wrap. |
| Neighborhood filters | Boundary наследуется от домена, когда это поддерживает kernel; override видим. |

Это проектные defaults первого вертикального среза, не полный набор утверждённых 512 параметров. Для остальных входов нужны operation-specific metadata и native range/constraints; не выводить единицы из имени поля. Native degree-taking kernels без изменений, `rotationRad` преобразуется только на boundary. Не скрывать required input. Локальные значения — входы, а не постоянные служебные ноды. Explicit Constant/UV доступны в Reference, не как обязательные адаптеры. Connected > Local > Default > Missing. Запомненный local при связях не влияет на текущий результат. Material slot Range отдельна от dimensionless Value.

### D5 — Точный локальный контракт Smart Inputs и native lowering (утверждённое решение)

#### D5.1. Почему нужен именно этот контракт

Аудит рабочего RC356 Restore Baseline: `ui/texture_graph/model.js` хранит `recipe.nodes[].inputs[port]` как одно активное выражение; `connect` заменяет его ссылкой, `disconnect` удаляет его. `branchRecipe` требует все входы и точное совпадение transport types. `src-tauri/src/texture_graph.rs::validate_draft_with_records` повторно требует точного типа связи и допускает literal/param только для U.*. `engine/rw_texture_engine/src/contract.rs::Input` — untagged enum с `deny_unknown_fields`: Literal, Param, Edge, Dependency. `Link` для output/composite имеет только node/port. Нельзя исправить лишь UI — сохранение и native evaluation отклонят новый граф. Нельзя добавлять служебные узлы в persisted recipe — они появятся при копировании, publication/open и обучении.

`texture_recipe_catalog.rs::rw_generator_recipe_publish` хеширует исходный recipe без presentation и сохраняет его как immutable record. `generator_authoring.js::matchesSavedRecipe` сравнивает именно этот recipe, `reuse.js` и `composite_interface.js` восстанавливают тот же exact source. Поэтому нормализованный compiler graph не должен подменять опубликованное authoring содержимое. Единственная точка изменения — доменный контракт записи, не Pilot, не новый формат сцены, не общий Graph Host.

#### D5.2. Рекомендуемая запись Generator (утверждённая запись)

Сохраняются `rw.generator.graphDraft/1`, структура `recipe`, `nodes`, `inputs`, `outputs`, `parameters`, `dependencies`, presentation, exact revision envelope и существующие пути хранения. Предлагается одна ревизия вложенного recipe `rw.texture.recipe/0.3` для новой авторской семантики; `/0.2` остаётся строгим внутренним математическим представлением и форматом изолированных numerical fixtures, **не legacy authoring reader**. Не вводить дополнительный файл или persisted compiler recipe. После cutover новые public draft/publish/open принимают только текущую авторскую ревизию; старые shipped assets заменяются или исключаются из активного каталога; если есть обязательная внутренняя dependency, сначала перепривязать её к новой авторской поставке. Никаких migration readers ради старых сцен, внешние файлы не удалять.

Запись `inputs[port]` использует существующие формы `{value}`, `{param}`, `{node,port}`, `{dependency}`. Точечное расширение edge: `local` (одно сохранённое literal/param выражение) и `conversion` (точная policy). Для `F.*` literal/param разрешены только на descriptor ports с qualified uniform broadcast; структурные `U.int`, ресурс, Shape, Instances, Distance, physical Height, Normal не становятся общими scalar inputs. Не хранить два активных выражения. `local` запрещён на dependency и на неразрешённом для локального значения порте. JSON strict: неизвестные поля, null/NaN/Infinity, duplicate keys, invalid references, неверный тип или параметры conversion отклоняются. No implicit arbitrary chain.

Пример — фрагмент **авторских** `nodes` (реальные native ID первого среза; это proposal, не runnable RC356 fixture):

```json
[
  {
    "id": "stripe",
    "op": "pattern.stripe@2",
    "inputs": {
      "count": {"value": 8},
      "duty": {"value": 0.5},
      "axis": {"value": "u"}
    }
  },
  {
    "id": "multiply",
    "op": "math.multiply@1",
    "inputs": {
      "a": {
        "node": "stripe", "port": "mask",
        "conversion": {"policy": "maskValue@1"},
        "local": {"value": 1}
      },
      "b": {"value": 0.5}
    }
  }
]
```

Нет UV-ноды: `stripe.uv` отсутствует, потому что конкретный descriptor объявляет defaultUV@1. Нет Constant/Convert ноды: `multiply.b` — local; `multiply.a` — connection с зафиксированной conversion policy и inactive local. Disconnect `a` заменяет запись на `{"value":1}`; connect нового источника не затирает local; remove source/edge/cut/paste с отсутствующим источником восстанавливает сохранённый local или descriptor default. Одно действие — одна существующая history transaction. Missing required port без local/default остаётся Missing; invalid connected source не подменяется local. Копирование и Undo/Redo работают с тем же документом, включая inactive local. Никаких новых session commands.

Для типизированного объявленного Output допускается ровно та же `conversion` в `outputs[].source`, без `local` (у Output нет локального результата). Например, `{"node":"multiply","port":"out","conversion":{"policy":"valueMask@1"}}` для output `semantic:mask`, `encoding:data8.r`. Auto output выбирает семантику первого подключения; последующее изменение семантики требует повторного resolve, не скрытой смены типа источника. Composite export может применять conversion только при explicit typed export и qualified context; composite input target сохраняет declared type, не принимает произвольное изменение типа. Для field parameter `param` с разрешённым broadcast native public type остаётся соответствующий U.*; expose/edit/rename/remove/copy должны учитываться в обеих ветвях active/local. Public ID не меняется при подключении провода. Нет скрытого удаления override. Неиспользуемый публичный параметр остаётся частью заявленного интерфейса, но не влияет на active field execution key.

#### D5.3. Две самостоятельные доменные записи Material, без третьего графа

`rw.scene.materialComposition/2` содержит `nodes[{id,operation}]` и `edges[{from,to}]` и использует реальные `material/<id>`, `generator/<id>`, `operator/<id>`. Native `UnifiedGraph` уже валидирует его; `material_composition_host.rs::Lower` уже строит одноразовый compiler graph. Существующие `userMaterials` хранят локальные значения Material slots; **не копировать** их в graph. Предлагается только локальная ревизия composition record до `/3`, если необходимы `edges[].conversion` и `nodes[].locals` (map typed local values только для операторов с разрешённым входом). `rw.scene.generatorSources/1`, source instances и existing exact pins сохраняются. Direct legacy-название binding не причина для нового parallel store: существующий direct binding остаётся действующим функциональным механизмом, если подходит семантика. Если новая связь представлена composition edge, она в одной existing command заменяет binding данного слота (одна связь, один владелец); не писать оба представления. Existing individual > bundle channel > local. No fallback invalid→local. SYSTEM read-only, Default Neutral, assignments неизменны.

Пример формы прямой связи результата Generator с семантикой Color в Mask оператора (точный `raw` endpoint существующего Material Graph, без authored Mapping/Sample/Luminance):

```json
{
  "from": {"node": "generator/instance_example", "port": "raw:F.color3:color"},
  "to": {"node": "operator/blend", "port": "mask"},
  "conversion": {"policy": "colorMask@1", "channel": "y", "sample": "fieldSample@1"}
}
```

Это требование к форме authoring record, **не утверждение о текущей возможности GPU**. `sample` разрешён только при field→sampled с actual source default mapping. Если источники/контекст ещё не имеют qualified execution, resolver возвращает notSupported и не устанавливает связь. Не использовать `channels:r` вместо luminance, не переименовывать RGB в Mask без вычисления. В I — существующие qualified Color/Mask/Value paths и локальные расширения material compiler без GPU ABI; полная dynamic source projection, per-source mapping и GPU capacity остаются II. Если обязательный A03/A11 требует неподдерживаемой операции, это реальный blocker для I, а не повод выдать UI-only успех или переписать renderer. Минимальная native реализация обсуждается по фактическому failure. Ни один Material default/slot/assignment не меняется вне требуемой семантики.

#### D5.4. Общий resolver, exact native lowering и идентичность

Единый стандарт `CONVERSION_POLICY.json`: `policy` — стабильный ID и версия; `channel` только для реально доступной проекции `y/r/g/b/a` (Y лишь linear Color, не packed DATA). `sample` только при реально необходимом и разрешённом field sampling. Для direct без преобразования запись не нужна; resolver перепроверяет фактический тип. Нативная сторона выводит compatibility из дескрипторов обоих endpoints, quantity, domain, encoding/frame, actual presence и backend capabilities, а не доверяет UI `conversion`. Несовпадение переданной policy/опций с разрешённым планом отклоняется. Runtime adapters являются частными вычислительными операциями, не нодами художника. При ambiguity `needsInformation`; при unsupported `notSupported`; malformed/cycle `invalid`.

Generator lowering выполняется на текущем native planner/composite boundary. В `prepare`/`prepare_with_images` — transient strict native representation; `prepare_with_recipes_and_images` — тот же semantic expansion внутри существующего exact `Lower::scope` после разрешения динамического module interface, до native planner. Не вводить другой независимый evaluator или два конкурирующих пути policy. Raw immutable record остаётся authoring data для open/copy и exact content hash. `parse_recipe`/current reader должны различать авторскую ревизию и строгий private kernel payload; public authoring API не принимает `/0.2` после cutover. Рецепт из preview и опубликованный рецепт используют одну семантику; JS `branchRecipe` оставляет ссылки и semantic decisions, выбирает reachable branch, не генерирует authoritative adapters. Native перепроверяет reachable source closure, cycle, type, operation-specific ranges, resource pins. Incomplete independent draft сохраняется; полная admission при publication, production bake или назначении использует действующие gates.

Пример внутреннего вычислительного порядка: `coord.uv@1` → `pattern.stripe@2` → `mask.toScalar@1` → `math.multiply@1`, второй вход Multiply — `field.constant.float@1(0.5)`. Нужен ровно один deterministic implicit UV per applicable domain; explicit UV override и disconnect эквивалентны. Для Shape dual-output: `shape2.circle@1` + demand-only `shape2.coverage@1`, не два независимых набора параметров. ID технических операций детерминирован от настоящих endpoints, collision-checked, не от layout и не random. При связи с module/exposed input переносить exact active mapping через flattening; не ломать exported IDs. Сначала ограничиваем authoring counts, затем считаем **реальное** expanded native количество нод, связей, памяти и work; существующий предел 256 expanded native nodes, 1024 native edges и остальные бюджеты не расширять скрыто. Generated steps участвуют в budget. Если блокирует разумный граф — отдельное измеримое решение, не silent downsample.

Exact revision content hash включает авторские данные, local fallback и выбранную conversion; presentation excluded по существующему publish protocol. Active compute key включает только активное выражение/эффективные параметры, domain/seed/mapping, exact relevant source identity, lowering policy version. Изменение inactive local или перемещение ноды не должны инвалидировать field execution key; отдельный exact revision hash может измениться (это допустимо и нужно для воспроизводимости). При публикации нового exact record cross-revision cache reuse допускается только при доказанной идентичности effective content и требуемого pin-контракта; не подменять pinned revision ради hit rate. `identity.rs` сейчас хеширует все parameters и nodes; исправить active projection локально, без нового cache storage, сохранив exact publication identity, public interface и проверку всех overrides. Не удалять parameter из interface только потому, что сейчас он inactive. При disconnect fallback становится активным и compute key меняется. Обязательны numerical and identity tests.

#### D5.5. Нативные привязки первого среза (проверены по RC356, без выполнения)

| Правило | Существующая native операция Generator | Условие |
|---|---|---|
| Default UV | `coord.uv@1` | texel centers; только opt-in port |
| Local Value | `field.constant.float@1` | uniform broadcast разрешён; finite, не clamp |
| Local Mask | `mask.constant@1` | coverage 0..1, invalid local отклонить |
| Local Color | `field.constant.color3@1` | linear RGB |
| Mask → Value | `mask.toScalar@1` | identity coverage |
| Value → Mask | `mask.fromScalar@1` | clamp |
| Color → Value | `color.luminance@1` | Y linear RGB; channel explicit через `channel.splitRGB@1` |
| Color → Mask | `color.luminance@1` → `mask.fromScalar@1` | Y и clamp; выбор реального канала |
| Value → Color | `channel.combineRGB@1` (один scalar в R/G/B) | replicate; Mask предварительно через mask.toScalar |
| Shape → Mask | `shape2.coverage@1` | finite clamp domain, existing 2×2 AA |

UV opt-in в I (16 конкретных port declarations): `coord.transform@1`, `coord.wrap@1`, `coord.split@1`, `field.resample.float@1`, `field.resample.color3@1`, `pattern.checker@2`, `pattern.stripe@2`, `pattern.grid@2`, `pattern.gradient@1`, `pattern.brick@2`, `pattern.dot@2`, `noise.value@1`, `noise.fbm@1`, `noise.worley@1`, `noise.gradient@1`, `warp.displace@1` — только их вход `uv`. Прочие required input не исчезают; например resample.source и displacement остаются обязательными без собственного default. 4 image samplers — II. Исходный census: 20 active `uv` и 1 inactive. Текущий PT.3 source candidate дополнительно допускает UV и inherited boundary у `field.resample.color4@1` (17 opt-in, 21 active UV total); numeric/native qualification остаётся обязательной перед production admission. Не выводить UV из любого `F.vec2`. `pattern.stripe@2` реально принимает `axis:u/v`, не rotation; угол редактируется в `coord.transform` (UI Degrees, native rotationRad), не выдумывать отдельный Stripe rotation kernel. Для circle хранить native radiusMm/authoring unit mm в первой реализации; Diameter можно показать как явно определённый UI projection `diameter = 2*radius`, но публичный parameter не переименовывать в Diameter без согласованного param lowering. Для новых public degree parameters native projection должна работать с overrides, а не только с widget. Все 11 пар shape2/maskShape имеют идентичные входы в baseline registry; общая dual-output карточка не объединяет типы выходов и не меняет AA.

#### D5.6. Карта обязательной проверки readers/writers

| Существующая точка | Необходимое локальное изменение/проверка |
|---|---|
| `ui/texture_graph/model.js` | add/connect/disconnect/remove/copy/paste/expose; preserve local, resolve, branch closure; одна история |
| `ui/texture_graph/composite_interface.js`, `composite_ports.js`, `generator_authoring.js`, `reuse.js` | exact source / dynamic ports / new authored record, no compiler nodes on reopen; direct export validation |
| `ui/texture_graph/workspace.js`, `canvas.js`, `operator_presentation.js` | local controls, degree/mm projection, semantic colors, shared metadata; no new shell |
| `src-tauri/src/texture_graph.rs` | strict incomplete-draft admission + authoring version, same commands and Pilot path |
| `src-tauri/src/texture_recipe_catalog.rs`, `texture_composite_host.rs`, `procedural_texture_production.rs` | exact revision hash and raw roundtrip, publish/bake/closure and dependency validation |
| `engine/rw_texture_engine/src/contract.rs`, `registry.rs`, `plan.rs`, `composite.rs`, `identity.rs`, `generator_interface.rs`, `height_metadata.rs` | same native resolver / effective lowering, strict compiler representation, public interface, height range and compute key consistency |
| `ui/material_composition.js`, `ui/material_editor/services/scene_material_graph.js`, `material_graph_view.js` | domain edge/local projection and existing actions; one connection per port |
| `engine/rw_material_system/src/material_graph.rs`, `src-tauri/src/material_composition_host.rs`, `live_generator_runtime.rs` | existing typed graph validator and disposable lower, exact capabilities; no altered assignments/renderer lifecycle |
| `engine/rw_texture_compiler` (only if proved required) | existing native adapter / capability proof; not separate evaluator, not ABI change in I |

Do not change `generator_storage.rs` CAS behavior, Pilot SDK, scene envelope, application lifecycle, geometry, lighting, camera, viewport, GPU ABI, BAT. Source audit found literal `/0.2` checks in source-copy, composite interface, native draft validation and production bundle validation; update all supported authoring paths together, no half-cutover. Inactive nonexecuting rows remain not advertised. Normalized/material sampled limits require separate proof: `rw_material_system::material_graph::Value::valid` and `material_ir::Constant::valid` currently bound scalar/color to 0..1; this is not the general mathematical Value contract. Do not silently clamp an unbounded Value or remove checks globally; qualify bounded slot mapping and generic scalar semantics in relevant domain explicitly. Full dynamic capability and independent mapping in II. R01–R05, A01–A13, E01–E05 remain gates. No separate release for this design checkpoint.

**Decision accepted:** D5 approved by the user before implementation. Existing two domain records and transient native lowering remain the boundary. Current source: 11 replaced `maskShape.*` cards rejected in /0.3, strict mathematical operations retained; 7 opt-in boundary ports inherit `tile.boundary` when absent, explicit local/parameter overrides. Native numerical fixtures written but not executed. Complete descriptor semantic and BLOCK I qualification remain open.

### D6 — Sources и outputs

Один Image Source как реальный ресурс с declared interpretation; Color/Y/R/G/B/A только при actual capability, packed DATA и Normal с явной ролью. Четыре existing native sampling kernels остаются implementation variants. Alpha inactive helpers и Normalize Field — не pretend runnable; решить отдельно в II. Generator и Module — actual resource node, exact pin, native dynamic ports, не selector для другой ноды. Source mapping default из существующей domain policy. Custom mapping/sample остаются явными engineering tools, но не обязательными при прямой связи.

Material остаётся обычным assignable entity с существующими слотами; Bundle/individual ports — представление и typed channel contract, не новый материал. SYSTEM read-only. Blend/Overlay — операции. Отдельные Combine/Split нужны для явной сборки/выбора, но не обязательные промежуточные ноды. Partial Bundle policy из 02 (§5) согласовать в II отдельно, не внедрять здесь. Не добавлять новых физических слотов/BRDF моделей в I. Ни одной planned карточки в активной палитре, пока нет реального исполнения.

### D7 — BLOCK V PROFESSIONAL MATERIAL

Название принято по указанию пользователя. Предлагаемый смысл (до отдельного контракта V): профессиональный материал как полноценный редактируемый, назначаемый результат обычного Material Graph; новая коллекция производственных Material assemblies/presets на Generator library III, понятные surface controls, reusable material variations при поддержке имеющегося механизма. Не новая PBR модель, не изменение SYSTEM/Default Neutral, не новая подсистема освещения. Physical Layer, Master/Instance, связь с conditional IV — будущие проектные решения, не автоматически согласованный scope. Финальная квалификация остаётся обязательным gate каждого блока и повторяется в конце V; она больше не самостоятельное название блока.

## 3. Предлагаемая структура Browser

Существующие отдельные Browser/Canvas, одинаковые термины и иконки; только реальные доступные операции. Общие группы: Sources, Values, Math, Color, Masks, Coordinates/Mapping, Normal/Height. Generator дополнительно: Patterns, Noise, Shapes, Shape Operations, Arrays/Instances, Distance, Profiles, Filters, Surface. Material дополнительно: Materials, Composition, Mapping, при квалификации — Context/Modifiers/Reusable. Конкретная раскладка — review с 04, без новых окон. No compatibility-only cards. Старые shipped generators удаляются вместе с заменяемыми зависимостями; E01–E11 создаются заново в I как рабочие графы, затем E12 и расширение II, III — полная новая библиотека.

## 4. Реализация I после согласования (одна поставка)

1. D1–D7 приняты, включая D5 — точную локальную запись и native lowering. В реализации закончить operation-specific metadata/variants всех core inputs. Это design gate, не отдельный RC.
2. Existing native registry + native validation/lowering: общий resolver и metadata, default UV, локальный broadcast, точные conversion kernels; не переписывать math. Проверить reachable branches, limits и source identity. Никаких новых session IPC.
3. Original Generator Editor + Material Editor: common palette projection, native descriptors, semantic colors, direct compatible edges, local controls, undo/save/open. Реальный вертикальный сценарий A02–A04/A11/A12. Проверить внутренне прежде массового расширения, но не выдавать его пользователю как отдельную поставку.
4. Ревизия всей core palette по OPERATOR_REVIEW; новые учебные fixtures E01–E11, убрать replaced cards и obsolete supplied assets с зависимостями, не трогать внешние файлы. Image/advanced bundles и GPU capacity II, III новая полная библиотека. 172 математические возможности сохраняются.
5. Существующие baseline regressions + A01–A13; actual ordinary Pilot and native tests. Только один полный FULL SOURCE кандидат I, затем проверка пользователем обычным PREPARE→Pilot. Без standalone, флагов, proof shell и micro-releases. Внутренние численные/регрессионные тесты необходимы, но не отдельные пользовательские поставки. Blocker hotfix допускается; функциональный scope не расширять до подтверждения gates.

## 5. Матрица решений и ограничения

Полный список proposals: `registers/OPERATOR_REVIEW.json`; оригинальная сигнатура и semantics в каждой строке. `authoringProposal` принят как направление ревизии; `finalDisposition`, `targetAuthoringIds`, `capabilityCoverageRefs` заполняются по фактической реализации и квалификации, не по голосованию за общую архитектуру. Идентификаторы gate A13/B13 остаются открыты. Per-port review, default values, exact native variant and executable coverage нельзя считать завершёнными из этой карты. Ни одного production source-файла в данном design gate не изменено. Подтверждение общей работоспособности RC356 от пользователя принято как основание начать I; отдельные native/GPU/performance логи не приложены и не считаются независимо проверенными.

## Приложение. Карта исходных позиций → предлагаемые карточки

Проекция `authoringProposal` из реестра; не утверждённые имена или число итоговых нод.

### Generator

| Исходный ID | Статус baseline | Предлагаемая карточка | Решение | Блок |
|---|---|---|---|---|
| `coord.uv@1` | active | UV Coordinates | KEEP_PRIMITIVE | I |
| `coord.transform@1` | active | Transform UV | REDESIGN | I |
| `coord.wrap@1` | active | Wrap UV | KEEP_PRIMITIVE | I |
| `coord.split@1` | active | Split UV | KEEP_PRIMITIVE | I |
| `coord.combine@1` | active | Combine UV | KEEP_PRIMITIVE | I |
| `field.constant.float@1` | active | Constant / float | OPTIONAL_PRIMITIVE | I |
| `field.constant.vec2@1` | active | Constant / vec2 | OPTIONAL_PRIMITIVE | I |
| `field.constant.vec3@1` | active | Constant / vec3 | OPTIONAL_PRIMITIVE | I |
| `field.constant.color3@1` | active | Constant / color3 | OPTIONAL_PRIMITIVE | I |
| `field.constant.color4@1` | active | Constant / color4 | OPTIONAL_PRIMITIVE | I |
| `field.resample.float@1` | active | Sample Field / float | TYPED_VARIANT | I |
| `field.resample.color3@1` | active | Sample Field / color3 | TYPED_VARIANT | I |
| `field.resample.color4@1` | source candidate | Sample / RGBA | NATIVE_QA_PENDING | II |
| `pattern.checker@2` | active | Checker | REDESIGN | I |
| `pattern.stripe@2` | active | Stripe | REDESIGN | I |
| `pattern.grid@2` | active | Grid | REDESIGN | I |
| `pattern.gradient@1` | active | Gradient | REDESIGN | I |
| `pattern.brick@2` | active | Brick | REDESIGN | I |
| `pattern.dot@2` | active | Dot | REDESIGN | I |
| `noise.value@1` | active | Value Noise | REDESIGN | I |
| `noise.fbm@1` | active | FBM Noise | REDESIGN | I |
| `noise.worley@1` | active | Worley Noise | REDESIGN | I |
| `noise.gradient@1` | active | Gradient Noise | REDESIGN | I |
| `math.add@1` | active | Add / Value | KEEP_PRIMITIVE | I |
| `math.subtract@1` | active | Subtract / Value | KEEP_PRIMITIVE | I |
| `math.multiply@1` | active | Multiply / Value | KEEP_PRIMITIVE | I |
| `math.divide@1` | active | Divide / Value | KEEP_PRIMITIVE | I |
| `math.min@1` | active | Min / Value | KEEP_PRIMITIVE | I |
| `math.max@1` | active | Max / Value | KEEP_PRIMITIVE | I |
| `math.pow@1` | active | Pow / Value | KEEP_PRIMITIVE | I |
| `math.abs@1` | active | Abs / Value | KEEP_PRIMITIVE | I |
| `math.negate@1` | active | Negate / Value | KEEP_PRIMITIVE | I |
| `math.oneMinus@1` | active | One Minus / Value | KEEP_PRIMITIVE | I |
| `math.fract@1` | active | Fract / Value | KEEP_PRIMITIVE | I |
| `math.floor@1` | active | Floor / Value | KEEP_PRIMITIVE | I |
| `math.sqrt@1` | active | Sqrt / Value | KEEP_PRIMITIVE | I |
| `math.scaleBias@1` | active | Scale Bias / Value | KEEP_PRIMITIVE | I |
| `math.clamp@1` | active | Clamp / Value | KEEP_PRIMITIVE | I |
| `math.mix@1` | active | Mix / Value | TYPED_VARIANT | I |
| `math.remap@1` | active | Remap / Value | KEEP_PRIMITIVE | I |
| `math.smoothstep@1` | active | Smoothstep / Value | KEEP_PRIMITIVE | I |
| `math.threshold@1` | active | Threshold / Value | TYPED_VARIANT | I |
| `vector.add2@1` | active | Add2 / Vector2 | KEEP_PRIMITIVE | I |
| `vector.scale2@1` | active | Scale2 / Vector2 | KEEP_PRIMITIVE | I |
| `vector.length2@1` | active | Length2 / Vector2 | KEEP_PRIMITIVE | I |
| `color.mix@1` | active | Mix / Color | TYPED_VARIANT | I |
| `color.multiply@1` | active | Multiply / Color | TYPED_VARIANT | I |
| `color.scaleBias@1` | active | Scale Bias / Color | TYPED_VARIANT | I |
| `color.ramp@1` | active | Color Ramp / Color | TYPED_VARIANT | I |
| `color.luminance@1` | active | Luminance | AUTO_AND_OPTIONAL | I |
| `color.saturation@1` | active | Saturation / Color | TYPED_VARIANT | I |
| `color.gamma@1` | active | Gamma / Color | TYPED_VARIANT | I |
| `color.over@1` | source candidate | Alpha Composite / Over | NATIVE_QA_PENDING | II |
| `channel.splitRGB@1` | active | Split RGB | REDESIGN | I |
| `channel.combineRGB@1` | active | Combine RGB | REDESIGN | I |
| `channel.packData@1` | active | Pack Data | REDESIGN | I |
| `channel.splitData@1` | active | Split Data | REDESIGN | I |
| `channel.withAlpha@1` | source candidate | Combine RGBA | NATIVE_QA_PENDING | II |
| `channel.splitRGBA@1` | source candidate | Split RGBA | NATIVE_QA_PENDING | II |
| `warp.displace@1` | active | Displace UV | REDESIGN | I |
| `filter.blur@1` | active | Blur / Value | TYPED_VARIANT | I |
| `filter.blurColor@1` | active | Blur / Color | TYPED_VARIANT | I |
| `filter.dilate@1` | active | Dilate Field (px) | REDESIGN | I |
| `filter.erode@1` | active | Erode Field (px) | REDESIGN | I |
| `filter.levels@1` | active | Levels / Value | REDESIGN | I |
| `filter.normalize@1` | source candidate | Normalize Field (global) | KEEP; native qualification pending | II |
| `normal.fromHeight@1` | active | Height to Normal / Normalized + amplitude | REDESIGN | I |
| `normal.flat@1` | active | Flat Normal | REDESIGN | I |
| `normal.strength@1` | active | Normal Strength | REDESIGN | I |
| `normal.flipGreen@1` | active | Flip Green | REDESIGN | I |
| `normal.combine@1` | active | Combine Normals | REDESIGN | I |
| `image.sampleColor@1` | active | Image Source [Color / Data / Scalar / Normal] | MERGE_CARD | II |
| `image.sampleData@1` | active | Image Source [Color / Data / Scalar / Normal] | MERGE_CARD | II |
| `image.sampleScalar@1` | active | Image Source [Color / Data / Scalar / Normal] | MERGE_CARD | II |
| `image.sampleNormal@1` | active | Image Source [Color / Data / Scalar / Normal] | MERGE_CARD | II |
| `recipe.call@1` | dynamicComposite | Actual Module / Generator resource | REDESIGN_SOURCE | I |
| `filter.curves@1` | active | Curves / Value | TYPED_VARIANT | I |
| `color.curves@1` | active | Curves · Color / Color | TYPED_VARIANT | I |
| `math.blend@1` | active | Blend / Value | TYPED_VARIANT | I |
| `color.blend@1` | active | Blend / Color | TYPED_VARIANT | I |
| `shape2.circle@1` | active | Circle [Shape; Mask] | MERGE_CARD | I |
| `shape2.rectangle@1` | active | Rectangle [Shape; Mask] | MERGE_CARD | I |
| `shape2.union@1` | active | Union / Shape | REDESIGN | I |
| `shape2.intersection@1` | active | Intersection / Shape | REDESIGN | I |
| `shape2.difference@1` | active | Difference / Shape | REDESIGN | I |
| `shape2.coverage@1` | active | Coverage / Shape → Mask | AUTO_AND_OPTIONAL | I |
| `mask.colorize@1` | active | Colorize | REDESIGN | I |
| `mask.toScalar@1` | active | Convert / Mask → Value | AUTO_AND_OPTIONAL | I |
| `mask.constant@1` | active | Constant / Mask | OPTIONAL_PRIMITIVE | I |
| `mask.fromScalar@1` | active | Convert / Value → Mask | AUTO_AND_OPTIONAL | I |
| `mask.threshold@1` | active | Threshold / Mask | TYPED_VARIANT | I |
| `mask.union@1` | active | Union / Mask | TYPED_VARIANT | I |
| `mask.intersection@1` | active | Intersection / Mask | TYPED_VARIANT | I |
| `mask.difference@1` | active | Difference / Mask | TYPED_VARIANT | I |
| `mask.xor@1` | active | XOR / Mask | TYPED_VARIANT | I |
| `mask.multiply@1` | active | Multiply / Mask | TYPED_VARIANT | I |
| `mask.add@1` | active | Add / Mask | TYPED_VARIANT | I |
| `mask.invert@1` | active | Invert / Mask | TYPED_VARIANT | I |
| `shape2.roundedRect@1` | active | Rounded Rectangle [Shape; Mask] | MERGE_CARD | I |
| `shape2.polygon@1` | active | Polygon [Shape; Mask] | MERGE_CARD | I |
| `shape2.slot@1` | active | Slot / Capsule [Shape; Mask] | MERGE_CARD | I |
| `shape2.ring@1` | active | Ring [Shape; Mask] | MERGE_CARD | I |
| `shape2.distance@1` | active | Sample Distance / Shape | REDESIGN | I |
| `sdf.mask@1` | active | SDF to Mask / Distance | REDESIGN | I |
| `maskShape.circle@1` | active | Circle [Shape; Mask] | MERGE_CARD | I |
| `maskShape.rectangle@1` | active | Rectangle [Shape; Mask] | MERGE_CARD | I |
| `maskShape.roundedRect@1` | active | Rounded Rectangle [Shape; Mask] | MERGE_CARD | I |
| `maskShape.polygon@1` | active | Polygon [Shape; Mask] | MERGE_CARD | I |
| `maskShape.slot@1` | active | Slot / Capsule [Shape; Mask] | MERGE_CARD | I |
| `maskShape.ring@1` | active | Ring [Shape; Mask] | MERGE_CARD | I |
| `mask.distance@1` | active | Distance from Mask | REDESIGN | I |
| `mask.dilate@1` | active | Dilate Mask (mm) | REDESIGN | I |
| `mask.erode@1` | active | Erode Mask (mm) | REDESIGN | I |
| `mask.outline@1` | active | Mask Outline (mm) | REDESIGN | I |
| `mask.feather@1` | active | Feather Mask (mm) | REDESIGN | I |
| `shape2.chamferedRect@1` | active | Chamfered Rectangle [Shape; Mask] | MERGE_CARD | I |
| `maskShape.chamferedRect@1` | active | Chamfered Rectangle [Shape; Mask] | MERGE_CARD | I |
| `shape2.ellipse@1` | active | Ellipse [Shape; Mask] | MERGE_CARD | I |
| `maskShape.ellipse@1` | active | Ellipse [Shape; Mask] | MERGE_CARD | I |
| `shape2.line@1` | active | Line [Shape; Mask] | MERGE_CARD | I |
| `maskShape.line@1` | active | Line [Shape; Mask] | MERGE_CARD | I |
| `shape2.arc@1` | active | Arc [Shape; Mask] | MERGE_CARD | I |
| `maskShape.arc@1` | active | Arc [Shape; Mask] | MERGE_CARD | I |
| `shape2.sector@1` | active | Sector [Shape; Mask] | MERGE_CARD | I |
| `maskShape.sector@1` | active | Sector [Shape; Mask] | MERGE_CARD | I |
| `mask.innerEdge@1` | active | Inner Edge (mm) | REDESIGN | I |
| `mask.outerEdge@1` | active | Outer Edge (mm) | REDESIGN | I |
| `mask.range@1` | active | Range Mask / Mask | TYPED_VARIANT | I |
| `mask.blend@1` | active | Blend / Mask | TYPED_VARIANT | I |
| `shape2.translate@1` | active | Translate / Shape | REDESIGN | I |
| `shape2.rotate@1` | active | Rotate / Shape | REDESIGN | I |
| `shape2.scale@1` | active | Uniform Scale / Shape | REDESIGN | I |
| `shape2.mirror@1` | active | Mirror / Shape | REDESIGN | I |
| `shape2.offset@1` | active | Offset / Shape | REDESIGN | I |
| `shape2.outline@1` | active | Outline / Shell / Shape | REDESIGN | I |
| `shape2.smoothUnion@1` | active | Smooth Union / Shape | REDESIGN | I |
| `shape2.smoothIntersection@1` | active | Smooth Intersection / Shape | REDESIGN | I |
| `shape2.smoothDifference@1` | active | Smooth Difference / Shape | REDESIGN | I |
| `shape2.invert@1` | active | Invert Shape / Shape | REDESIGN | I |
| `shape2.chamferUnion@1` | active | Chamfer Union / Shape | REDESIGN | I |
| `shape2.chamferIntersection@1` | active | Chamfer Intersection / Shape | REDESIGN | I |
| `shape2.chamferDifference@1` | active | Chamfer Difference / Shape | REDESIGN | I |
| `sdf.redistance@1` | active | Redistance · Texel / Distance | REDESIGN | I |
| `sdf.offset@1` | active | Offset · Sampled / Distance | REDESIGN | I |
| `sdf.outline@1` | active | Outline · Sampled / Distance | REDESIGN | I |
| `array.linear@1` | active | Linear Array | REDESIGN | I |
| `array.rectangular@1` | active | Rectangular Array | REDESIGN | I |
| `array.radial@1` | active | Radial Array | REDESIGN | I |
| `array.staggered@1` | active | Staggered Array | REDESIGN | I |
| `array.concentric@1` | active | Concentric Array | REDESIGN | I |
| `array.mirror@1` | active | Mirror Array | REDESIGN | I |
| `array.border@1` | active | Border Array | REDESIGN | I |
| `array.corner@1` | active | Corner Array | REDESIGN | I |
| `array.scatter@1` | active | Scatter Array | REDESIGN | I |
| `array.instanceData@2` | active | Instance Data | REDESIGN | I |
| `instance.select@1` | active | Select Instance | REDESIGN | I |
| `instance.visualize@1` | active | Visualize Instance IDs | REDESIGN | I |
| `array.path@1` | active | Path Array · Polyline | REDESIGN | I |
| `instance.suppress@1` | active | Suppress Instance | REDESIGN | I |
| `instance.toShape@1` | active | Instances to Shape | REDESIGN | I |
| `profile.raised@1` | active | Raised Profile | REDESIGN | I |
| `profile.recess@1` | active | Recess Profile | REDESIGN | I |
| `height.fromScalar@1` | active | Scalar to Physical Height | REDESIGN | I |
| `height.add@1` | active | Add Physical Height | REDESIGN | I |
| `height.encode@1` | active | Encode Height Range | REDESIGN | I |
| `height.normal@1` | active | Height to Normal / Physical mm | REDESIGN | I |
| `profile.vGroove@1` | active | V-Groove | REDESIGN | I |
| `profile.uGroove@1` | active | U-Groove | REDESIGN | I |
| `profile.rim@1` | active | Raised Rim | REDESIGN | I |
| `profile.countersink@1` | active | Countersink Profile | REDESIGN | I |
| `profile.stepped@1` | active | Stepped Profile | REDESIGN | I |
| `height.min@1` | active | Minimum Height | REDESIGN | I |
| `height.max@1` | active | Maximum Height | REDESIGN | I |
| `height.blend@1` | active | Blend Physical Height | REDESIGN | I |
| `profile.custom@1` | active | Custom Profile | REDESIGN | I |
| `surface.microstructure@1` | active | Metric Microstructure | REDESIGN | I |
| `surface.periodicDistance@1` | active | Metric Periodic Distance | REDESIGN | I |
| `surface.periodicRelief@1` | active | Metric Periodic Relief | REDESIGN | I |

### Material

| Исходный ID | Статус baseline | Предлагаемая карточка | Решение | Блок |
|---|---|---|---|---|
| `action.material@1` | active | Create ordinary Material | KEEP_ACTION | I |
| `action.generator@1` | active | Actual Generator resource | KEEP_ACTION | I |
| `action.texture@1` | active | Actual Image resource | KEEP_ACTION | II |
| `material.blend@1` | active | Blend / Bundle | REDESIGN | I→II |
| `material.overlay@1` | active | Detail Overlay | REDESIGN | I→II |
| `material.combine@1` | active | Combine Bundle | REDESIGN | I→II |
| `material.split@1` | active | Split Bundle | REDESIGN | I→II |
| `material.layer@1` | planned | Physical Layer | DEFER_DECISION | V (proposal) |
| `value.float@1` | active | Constant / Value | OPTIONAL_PRIMITIVE | I |
| `value.color@1` | active | Constant / Color | OPTIONAL_PRIMITIVE | I |
| `value.vector@1` | planned | Constant / Vector | PLANNED_REVIEW | II |
| `value.parameter@1` | active | Parameter | OPTIONAL_PRIMITIVE | I |
| `value.mask@1` | active | Constant / Mask | OPTIONAL_PRIMITIVE | I |
| `value.normal@1` | active | Constant / Normal | OPTIONAL_PRIMITIVE | I |
| `mask.invert@1` | active | Invert Mask / Mask | TYPED_VARIANT | I |
| `mask.union@1` | active | Mask Union / Mask | TYPED_VARIANT | I |
| `mask.intersect@1` | active | Intersection / Mask | TYPED_VARIANT | I |
| `mask.subtract@1` | active | Difference / Mask | TYPED_VARIANT | I |
| `mask.multiply@1` | active | Mask Multiply / Mask | TYPED_VARIANT | I |
| `mask.xor@1` | active | Mask XOR / Mask | TYPED_VARIANT | I |
| `mask.add@1` | active | Mask Add / Mask | TYPED_VARIANT | I |
| `mask.threshold@1` | planned | Threshold / Mask | PLANNED_REVIEW | II |
| `mask.remap@1` | planned | Remap / Mask | PLANNED_REVIEW | II |
| `mask.feather@1` | planned | Feather Mask (mm) | PLANNED_REVIEW | II |
| `color.mix@1` | planned | Color Mix / Color | PLANNED_REVIEW | II |
| `color.tint@1` | planned | Tint / Color | PLANNED_REVIEW | II |
| `color.ramp@1` | planned | Color Ramp / Color | PLANNED_REVIEW | II |
| `color.levels@1` | planned | Color Levels / Color | PLANNED_REVIEW | II |
| `scalar.multiply@1` | planned | Scalar Multiply / Value | PLANNED_REVIEW | II |
| `scalar.mix@1` | planned | Scalar Mix / Value | PLANNED_REVIEW | II |
| `scalar.clamp@1` | planned | Clamp / Value | PLANNED_REVIEW | II |
| `scalar.scale-bias@1` | planned | Scale / Bias / Value | PLANNED_REVIEW | II |
| `scalar.remap@1` | planned | Remap Scalar / Value | PLANNED_REVIEW | II |
| `normal.blend@1` | active | Normal Blend | TYPED_VARIANT | I→II |
| `normal.combine@1` | active | Normal Combine | TYPED_VARIANT | I→II |
| `normal.strength@1` | planned | Normal Strength | PLANNED_REVIEW | II |
| `height.blend@1` | planned | Height Blend | PLANNED_REVIEW | II |
| `height.normal@1` | planned | Height to Normal | PLANNED_REVIEW | II |
| `mapping.metric@1` | active | Metric Mapping | REDESIGN | I→II |
| `mapping.sample@1` | active | Sample Field | REDESIGN | I→II |
| `mapping.transform@1` | planned | Mapping Transform | PLANNED_REVIEW | II |
| `mapping.planar@1` | planned | Planar Mapping | PLANNED_REVIEW | II (base context/mapping) |
| `mapping.object@1` | planned | Object Space | PLANNED_REVIEW | II (base context/mapping) |
| `context.geometry@1` | planned | Geometry Context | DEFER_DECISION | II (base context/mapping) |
| `context.variation@1` | planned | Object Variation | DEFER_DECISION | II (base context/mapping) |
| `context.direction@1` | planned | Direction | DEFER_DECISION | II (base context/mapping) |
| `context.position@1` | planned | Position | DEFER_DECISION | II (base context/mapping) |
| `modifier.wear@1` | planned | Wear | DEFER_DECISION | IV |
| `modifier.scratches@1` | planned | Scratches | DEFER_DECISION | IV |
| `modifier.dirt@1` | planned | Dirt | DEFER_DECISION | IV |
| `modifier.dust@1` | planned | Dust | DEFER_DECISION | IV |
| `modifier.micro-detail@1` | planned | Micro Detail | DEFER_DECISION | IV |
| `reuse.group@1` | planned | Material Group | DEFER_DECISION | IV/V (proposal) |
| `reuse.master@1` | planned | Master Material | DEFER_DECISION | IV/V (proposal) |
| `reuse.instance@1` | planned | Material Instance | DEFER_DECISION | IV/V (proposal) |

### Уточнение реализации D5 — рабочая ветка

Один видимый output ресурса в Material Canvas; выбор existing direct binding либо typed composition edge определяется target port, а не дублированием Field-порта. Сохранённые endpoint IDs остаются authority. Native Material metadata задаёт допустимые local defaults и presentation для 20 live operations; обязательный Bundle не заменяется default. Module Expand сохраняет retained local дочернего входа и одну точную boundary conversion с выбранным каналом; две non-identity policies не схлопываются. Это реализация D5, не новый runtime или формат документа.

Точное уточнение D5: `localDefault` в native port metadata определяет 80 разрешённых локальных field-входов. `defaultFrom: tile.boundary` наследует домен; Wrap graph не допускает Clamp override (existing native periodicity), Clamp graph допускает Wrap/Clamp. UI не переписывает explicit несовместимые значения при смене домена; диагностика требует исправления. Контекстный поиск нод/модулей показывает каждый совместимый target port, проверяет exact receipt при вставке и не выбирает неоднозначный вход сам. Preview cache key исключает только валидные неактивные local literals; авторский JSON и native input сохраняются.

Authoring cutover: existing `rw_generator_graph_builtin` accepts only new `lesson_eXX` sources; /0.3 is required for project authoring save/read/publish and exact child revisions. /0.2 remains strict planner/math fixture format; no migration or dual authoring in live workspace. Both editable Example and normal Generator source require collision-free node/output namespace and native preview admission; sources carry exact raw resource SHA-256. No new storage, graph Host or renderer route. Production authoring/preview/bake/live Generator lookup now checks current schema and exact new builtin IDs, including transitive Module closure. Strict math and immutable bundle/project-library verification remain separate; physical old corpus removal and actual native qualification are open.

Уточнение действующего D5: публичные `Parameter.min/max` в существующем wire record для U.vec2/ivec2/vec3/color3/color4 являются массивами точной длины; `null` означает отсутствие ограничения конкретной компоненты (хотя бы одна граница в массиве числовая). Scalar bounds остаются числами. Ivec2 bounds — целые, остальные finite f32; native default/override admission использует те же проверки. Expose и module roundtrip сохраняют массивы. Color RGB — конечные линейные компоненты, не ограничиваются display gamut; alpha 0..1, UI %. Swatch sRGB не заменяет числовой linear edit. Связанные ограничения остаются existing native validators.

## 11. Дополнение Master Plan 5.1 — D8–D10

D1–D7 остаются в силе, D5 retained local для field/shape links сохраняется. Новый PCS расширяет Uniform record, а не заменяет граф или domain persistence. D8 — UI stabilization I-A, общий Graph UI facade, единство gestures, Shapes taxonomy, exact source navigation и automatic previews (контракт 10). D9 — PCS local/bind/edge/expr, leaf math crate, /0.4 и /4 (контракт 09). D10 — stable endpoint/component IDs, internal/public, instance overrides и exact effective native identity (09). При расхождении прежних схем /0.2-/0.3 и /2-/3 с новой целевой семантикой 09 действует для I-B; до реализации текущие readers/validators остаются авторитетом AS-IS. Новые design decisions не являются native PASS. I-A не вводит PCS, I-B не начинается до U01–U08.

## 12. Master Plan 5.3 — утверждённые D11–D15

| Decision | Normative contract | Block |
|---|---|---|
| D11 — UMP | [Universal Material Preparation](../contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md) | II |
| D12 — MAS | [Material Assignment & discrete Slot ID](../contracts/material_geometry/02_RW_MATERIAL_ASSIGNMENT_SYSTEM_1_0_RU.md) | II |
| D13 — GAS | [Geometry Attributes / Vertex Color](../contracts/material_geometry/03_RW_GEOMETRY_ATTRIBUTE_SYSTEM_1_0_RU.md) | II transport, IV tools |
| D14 — SC | [Shading Context / Geometry Context](../contracts/material_geometry/04_RW_SHADING_CONTEXT_1_0_RU.md) | II |
| D15 — FMC | [Full Material & Graph](../contracts/material_geometry/05_RW_FULL_MATERIAL_AND_GRAPH_CONTRACT_1_0_RU.md) | I-B descriptors, II execution |

D1–D10 сохраняются. D7 Professional Material теперь V authoring, не первая реализация оптики; IV обязательный блок, VI production RT/FINAL. Старые proposals D5 examples описывают /0.3-/3; PCS /0.4-/4 supersedes Uniform record only. Точные schemas/ABI не заморожены. [Master Plan 5.3](MASTER_PLAN.md) единственный порядок работ.

## D16 — Native-first Computation (сквозной стандарт)

[RW Native-first Computation Standard 1.0](RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md) утверждён в дополнение к D1–D15. PCS math and resolution native authoritative, no new independent JS evaluator. UI parsing/presentation permitted; preserve existing Construction preview until scoped parity. All new modules obey ownership, batching, numerical parity, versioned identity and protected boundaries. Applies to all blocks, not separate implementation stage.

**Обязательное уточнение Publish Model (2026-12-07):** внутренние графы и версии — Save Draft / Save Revision / Save to Library, не Pilot Resource publication. См. [07](../contracts/artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md). Не менять Pilot SDK, generic domain IO или CAS.

## D17 — Unified PCS Authoring / Generator Library / Compact Inspector

Уточнение владельца после DEV_12: I-B заканчивается массовой миграцией всех применимых обычных авторских нод, без двух графовых режимов; Examples/Reference только во вкладке GENERATOR; Inspector единый компактный по паттерну рабочего 2D Editor. [Master Plan 5.3/D17](MASTER_PLAN.md), [04](../contracts/artist_graph/04_SHARED_WORKSPACE_UX_AND_SVG_RU.md), [05](../contracts/artist_graph/05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU.md), [09](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md). Native kernels, D16, protected host/storage/Pilot boundary сохранены. Не отдельный блок, не новая версия и не квалификация.

## D19 — Universal authoring nodes

[RW_NODE_design](../standards/RW_NODE_design.md) — обязательный стандарт дескрипторов, PCS и preview, уточняет D1/D6. Typed Uniform result без обязательной растеризации — целевой маршрут, не текущий формат. Exact wire/transport и capability требуют реализации и доказательства; D16–D18 действуют.

## D20 — типизированные данные и ревизия нод

**Generator — это генератор данных, а не просто генератор изображений. Текстура является лишь одним из возможных представлений его результата.**

[Поимённая ревизия Generator/Material/PCS/Outputs](RW_AUTHORING_NODE_REVIEW_D20_RU.md) — проектные решения по текущим реестрам DEV_17, не новый runtime. Direct Uniform transport, exact descriptors и qualification остаются задачами реализации. Сохранять D17–D19 и текущий build stamp.

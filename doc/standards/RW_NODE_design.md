# RW_NODE_design — стандарт авторских нод 1.0 (RU)

**Статус:** утверждённые принципы владельца после DEV_17; D19 Master Plan 5.3. Применяется к Generator Graph и Material Graph. Подробности direct Uniform Output ниже — проект реализации, не существующий wire/API и не результат приёмки. Связанные документы: [Master Plan](../architecture/MASTER_PLAN.md), [RW_UI_design](RW_UI_design.md), [D16 Native-first](../architecture/RW_NATIVE_FIRST_COMPUTATION_STANDARD_1_0_RU.md), [01](../contracts/artist_graph/01_SHARED_SEMANTIC_ARCHITECTURE_RU.md), [02](../contracts/artist_graph/02_UNIVERSAL_DATA_AND_CONNECTION_CONTRACT_RU.md), [09 PCS](../contracts/artist_graph/09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md), [UMP](../contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md).

## 1. Обязательные принципы

1. Минимум лишних нод и промежуточных соединений.
2. Максимум возможностей внутри каждой логически целостной ноды.
3. Универсальный PCS.
4. Типизированные входы и выходы.
5. Информативные Preview.
6. Компактный Inspector.
7. Общая математическая инфраструктура без дублирования вычислений.

Авторская нода ≠ native operator (D1). Не выставлять низкоуровневые операции только потому, что они есть в реестре. Одна нода соответствует понятному авторскому действию; несколько native kernels допускаются под одним descriptor. Не объединять несвязанные операции в универсальный комбайн. Не скрывать семантически значимые настройки, связи, зависимости или стоимость. Одна штатная палитра в каждом редакторе, единая семантика между ними; не сохранять старый и PCS режимы. Дескрипторы и реестр capabilities принадлежат Rust; JS отображает, отправляет запросы и хранит edit buffer. Все примеры в GENERATOR, редактируются обычными нодами.

## 2. Дескрипторы, PCS и lowering

Стабильные ID авторской ноды, вариантов и портов; human-readable labels, тип, domain, quantity/unit, range, default, semantic role, encoding/frame и capability. Local по умолчанию, Bind/Connect/Expression, component mode, internal/public, overrides и retained local по PCS; enum/resource/structural остаются соответствующими типами. Только подходящие входы управляемы. Один native resolver, одна история и exact revision; общая математика, native validation, shared evaluation closure. Авторская карточка может иметь несколько осмысленных выходов; не вычислять неиспользуемые ветви. Lowering временный, не создаёт скрытых authored nodes. Не дублировать вычисление одинаковых subexpressions в рамках доказанной identity/context. Не выполнять F→U автоматически; явный U→F только по квалифицированной политике.

| Авторская нода | Целевое представление | Native исполнение |
|---|---|---|
| Color | одно значение RGB, PCS, цветовой образец; отдельные типизированные выходы значения/поля при необходимости | U.color3; явная авторская проекция в F.color3 использует существующий constant field operator, если действительно требуется поле |
| Number | scalar, PCS; значение и квалифицированная проекция в поле | U.scalar согласно точному native descriptor; F.float отдельно, не смешивать Length/Angle/Count |
| Circle / Rectangle / Polygon | одна форма, выходы Shape и Mask | существующая аналитическая математика + соответствующая raster projection (D3) |

Имена U/F здесь концептуальные категории; точный wire ID берётся из native registry, не из этого документа. Не удалять математические операторы; исключать из пользовательской палитры технические промежуточные ноды после готовности замены и проверенной эквивалентности. Не менять user data silently. Сложные независимые операции остаются отдельными нодами.

## 3. Node Preview

Общий neutral Graph UI, существующие host/job/cache, native value/preview receipt. Не второй evaluator. Показ по типу: Color — swatch, scalar/length/angle/count — число с единицей, Boolean — состояние, vector — компоненты или осмысленная визуализация, Shape/Mask/Field — изображение из нативного результата, Normal — корректное представление frame, Material — PBR thumbnail при доступной capability. Несколько outputs: явный выбор, понятная подпись; не притворяться, что все выходы одинаковы. Preview сворачиваемый; размеры и density по RW_UI_design. Pending/error/stale явно различать; не выдавать заглушку за вычисленный результат. Локальные visual controls не меняют compute identity. Пакетный запрос, ограниченная очередь, видимые/запрошенные previews, cancel/stale revision fence, cache по effective output + context + profile; менять только affected closure. Uniform swatch не требует PNG или GPU texture; цветовое преобразование отображения ровно один раз. Никакого обязательного PBR рендера на каждой ноде. Проверить измерениями latency, memory и отсутствие per-node IPC storm; общая инфраструктура обязательна, реализация конкретного preview зависит от native capability.

## 4. Inspector / визуальный язык

[RW_UI_design](RW_UI_design.md), `ui/tokens.css` — единственный источник темы, существующие SVG, компактные строки 2D Editor, inline values/formulas, Quick Bind, source state, primary/advanced; команды и diagnostics по запросу. Цвет порта отражает существующую семантику типа, а не произвольное украшение. Preview — реальные данные, не цвет темы. Не выводить JSON и внутренние IDs в основной карточке. Keyboard, focus, narrow panels, no silent truncation of errors; единый UI refresh Material Editor в I-B.

## 5. Output: значение, поле, семантика и представление

**AS-IS DEV_17:** `ui/texture_graph/outputs.js`: `color` и `baseColor` оба `F.color3`, `srgb8.rgb`; `color` без materialSlot, `baseColor` → `base_color`; `canApplyPbrOutputs` использует declared slot. `src-tauri/src/texture_graph.rs` 2D/3D/Bake идут через encoded fields; `procedural_texture_production.rs::pack_generated` кладёт PNG каждого output в bundle. Пример Color + Constant Color3 нужен текущему field-only Output. Direct Uniform Generator Output ещё не реализован. В Material уже есть constant transport: `engine/rw_material_system/src/prepare.rs` (PreparedValue::Constant), `engine/rw_texture_compiler/src/authoring_graph.rs` (ExecutionClass::Uniform / PlanValue::Constant). Это возможность переиспользования, не доказательство PCS→constant runtime.

**Целевая архитектура (уточнение существующих D1/D6/D11/D16):** тип/домен результата и роль независимы. Generic Color = цветовые данные, Base Color = семантическое назначение свойству материала. Оба могут представлять одно linear RGB значение либо пространственное поле; не привязывать Base Color к PNG по определению. Роль не создаёт новую математику; generic output используется при явном совместимом binding, semantic output — для согласованной автоматической привязки. Native plan должен хранить actual typed Uniform result без растеризации и без потери точности, когда результат действительно uniform. Значение вычисляется один раз на effective invocation; public overrides/seed/context включаются по фактической зависимости. Один output может быть uniform в конкретном instance и field в другом лишь при явно предусмотренном contract, без неявного изменения типа. Не делать F→U из изображения «все пиксели одинаковы»; оптимизация только по доказанной пространственной инвариантности native IR и сохранению semantics. Не материализовать dummy 1×1/full-size textures ради передачи Uniform. Внутренние renderer fallback bindings, если нужны существующему ABI, не превращать в пользовательские ресурсы и не расширять ABI в I-B. Для spatial field — существующий sampling/field pipeline; для явного Bake/экспорта/растрового Preview — допустимая материализация в запрошенное разрешение/encoding, без изменения исходного typed graph. 2D swatch/3D constant viewer не должны требовать Bake. Linear RGB в математике; sRGB только в qualified storage/display; альфа отдельна. Никакой молчаливой quantization. Dynamic / geometry-dependent — отдельная стратегия UMP/SC по II.

**Implementation gate:** согласовать native output descriptor, typed result transport, exact revision/catalog/instance overrides, Material adapter, cache identity и preview before writer switch. Сохранить существующий Texture Set path для явного Bake. Использовать current Material constant path where qualified, не вводить параллельный Host/store или Pilot resource. Изменения GPU ABI/full UMP остаются II. I-B: core Color/Number + supported current material slots, actual direct constant route where existing ABI admits, иначе explicit capability blocker and II boundary review; не выдавать PNG workaround за выполненный direct output. Публичный Publish только готовой модели через Pilot; Save Revision внутренний.

## 6. Приёмка

- Обычный граф: одна Color → Output / Material; RGB editable/Bind/Expression/components; изменение значения обновляет реальный preview. Нет обязательной Constant Color3 карточки.
- Одно и то же значение в Generic Color и Base Color: одинаковая математика, корректные разные роли и explicit assignment. Uniform → Material: native constant, без созданного PNG/texture set/новой GPU texture allocation; проверить подготовленный packet, counters и реальный результат. Exact revisions, public overrides, Undo/Redo, reopen, stale receipt.
- Field → Material: пространственная вариативность сохранена; явный Bake одного цвета выдаёт однотонный файл указанного разрешения; одинаковые sampled pixels не основание для implicit F→U. Unsupported targets reject without silent fallback.
- Circle/Rectangle: единая карточка, Shape/Mask semantics; no duplicate kernels; обычные и учебные graphs используют один descriptor.
- Node Preview: correct typed result, collapse, multi-output, affected-closure/cancel/cache, visible error state; native and actual Windows visual proof, measured memory/latency. Все применимые A/P/U/E/R/B gates сохраняются; D19 — дополнительные проверяемые условия, не новые PASS. Массовая миграция и core previews до I-B exit, полный профессиональный каталог развивается по III. Полный Material Editor UI refresh остаётся I-B.

**DEV_17 evidence:** пользователь сообщил «работает» после добавления Base Color и показал граф с двумя outputs. Это подтверждение данного пользовательского сценария, не полный native/GPU/Windows gate. Никаких новых executable изменений или тестов исполнения этим документом не внесено.

## D20 — типизированные данные и ревизия нод

**Generator — это генератор данных, а не просто генератор изображений. Текстура является лишь одним из возможных представлений его результата.**

[Поимённая ревизия Generator/Material/PCS/Outputs](../architecture/RW_AUTHORING_NODE_REVIEW_D20_RU.md) — проектные решения по текущим реестрам DEV_17, не новый runtime. Direct Uniform transport, exact descriptors и qualification остаются задачами реализации. Сохранять D17–D19 и текущий build stamp.


## Утверждение D20 и реализация DEV_18

Владелец утвердил D20 как основу стандарта нод. Ревизия [RW_AUTHORING_NODE_REVIEW_D20_RU](../architecture/RW_AUTHORING_NODE_REVIEW_D20_RU.md) обязательна для дальнейшей разработки; группировки и exact variants требуют qualification перед удалением прежней карточки. Детальная отдельная ревизия Material Graph обязательна до его авторского cutover (см. [Master Plan](../architecture/MASTER_PLAN.md)).

DEV_18: одна существующая `control.number@1` / `control.color@1` авторская нода имеет native `out` (U.float/U.color3) и явный `field` (F.float/F.color3). Удаление отдельной карточки Constant Float/Color3 из новой PCS-палитры не удаляет старые операторы или поддержку ранее созданных PCS документов. Rust проецирует `field` в существующую пространственную операцию только при наличии потребляющей связи; все `out` connections остаются строго Uniform, без автоматического U→F. Field projection и Value используют один resolved PCS value, дополнительная операция учитывается в бюджете. Readout/swatches в neutral graph canvas из текущего native receipt, без per-node IPC. Display RGB→sRGB использует существующую presentation helper, не материализацию текстуры.

Это не direct Uniform Output: semantic PBR Output по-прежнему имеет F type и текущий raster transport. Alpha, прочие Values, Shape/Mask authoring unification, collapse/selected output/spatial previews, direct Uniform material packet, exact live revisions и Material Graph refresh ещё открыты. Нативные тесты DEV_18 пока не исполнены.


## D21 — единая подготовка всех свойств

Uniform не отдельная нода/режим Preview и не специальный путь для цвета. Любой доказанный constant material property использует штатную typed representation UMP; mixed constant/field/dynamic — один план. UI и Output не выбирают обходные вычислительные ветки. Explicit Bake материализует данные по запросу. Требование распространяется на Preview, BEAUTY, RT, FINAL и все будущие Full Material descriptors, с exact capability admission. См. [UMP](../contracts/material_geometry/01_RW_UNIVERSAL_MATERIAL_PREPARATION_1_0_RU.md) и [Master Plan D21](../architecture/MASTER_PLAN.md).


**DEV_21 implementation note (not acceptance):** direct `Value → Output` for qualified dimensionless scalar and linear RGB now has a native semantic/encoding offer table and exact endpoint admission in `/0.4`. Existing field Plan is compatibility lowering only; same producer for Value/Field, explicit Bake/2D materialization, common IR constant classifier. This is not the final general typed-result wire or full D21 UMP; other quantities, exact revisions, material runtime and all-renderer qualification remain open.


## D22 — Material authoring refinement

D22 (Master Plan 5.4): [RW_PBR Surface & Material Graph](RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md) complements this standard. Material and Generator share bidirectional typed wire-origin search, atomic insert+connect, common value/math semantics and typed Preview. Full property/optical capabilities require II admission.

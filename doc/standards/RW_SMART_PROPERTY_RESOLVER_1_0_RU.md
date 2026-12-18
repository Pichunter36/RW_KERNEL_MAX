# RW Smart Property Resolver 1.0
## Defaults · Auto Activation · Override · Sources & Precedence

**ID:** RW_SMART_PROPERTY_RESOLVER_1_0 · **Дата:** 2026-12-10 · **Решение:** D27. **База:** S121_34. **Статус:** нормативная целевая семантика; не заявленная реализация. Применяется к принимающим нодам обоих графов через общий native PCS/semantic resolver, без второго механизма параметров.

Связанные: [Smart Bundle](RW_SMART_BUNDLE_SYSTEM_1_0_RU.md), [Universal Surface](RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md), Artist Graph 09 PCS, D16, D26, [Master Plan](../architecture/MASTER_PLAN.md).

## 1. Responsibility

Bundle знает, что переносит; Node descriptor знает, что нужно получателю. Resolver связывает свойства, выбирает эффективный источник, заполняет только действительное отсутствие, вычисляет декларативное состояние групп и возвращает native receipt для UI/IR/UMP. Не угадывает семантику, не вычисляет BSDF, не материализует карты. Source selection/activation/capability — разные шаги.

Авторская модель хранит стабильные property keys, явные local values (с присутствием), активный PCS source (Direct/Bind/Expression/Local Override/Inherited Bundle и т.д. в общем механизме), retained local и связи, режимы advanced groups. Неподключённый параметр может иметь implicit registry default; изменение пользователем сохраняет явное значение даже при совпадении с default. Reset to Default удаляет явность, не записывает ноль. Collapse/expand, фильтры Inspector и видимость портов — presentation, не источник значений. Не хранить effective result как вторую авторитетную копию.

## 2. Precedence

Для каждого свойства одна эффективная whole-source authority или явный qualified component mode PCS. Приоритет (сверху вниз):

| Priority | Source | Правило |
|---|---|---|
| 1 | Forced group OFF | Нулевой физический gate соответствующей группы; остальные связи/values сохраняются, но masked для исполнения. |
| 2 | Direct / explicit PCS connection | Активная индивидуальная связь, Bind или Expression с точным типом. |
| 3 | Local Override | Явно выбранная автором локальная замена входящему Bundle. |
| 4 | Bundle | Соответствующий semantic key, независимо от порядка/числа entries. |
| 5 | Local Value | Сохранённое explicit local значение, включая 0/false. |
| 6 | Declared Default | Значение или typed context expression из versioned native descriptor. |

Direct и Local Override не конкурируют как две активные authority. Для override при индивидуальной связи пользователь явно меняет активный PCS source, старая связь остаётся retained/inactive. Возврат восстанавливает связь, не создаёт новую. Component-mode follows PCS (whole/component conflicts reject; каждый разрешённый компонент имеет declared source/fallback, без неявного смешения целого RGB с отдельным R). Bind/Expression могут читать retained locals лишь если это явная зависимость и не цикл.

## 3. Presence state machine

| Состояние кандидата | Решение |
|---|---|
| NOT PROVIDED | Перейти к следующему допустимому источнику. |
| VALID (including zero/false) | Выбрать этот источник. |
| INVALID / MISSING DEPENDENCY / UNSUPPORTED RATE | Диагностика, не переходить к следующему источнику. |
| VALID ABSENT outlet | Split явно вернул отсутствие из корректного Bundle. Для optional Surface property разрешить следующий источник с видимым ABSENT; required input без fallback — missing. Сохранить соединение. |
| MASKED / OVERRIDDEN | Не является выбранным источником; не вычислять его ради исполнения текущего consumer. Сохранять authoring/dependency и diagnostics для audit/save. |

Отключение связи — явная смена effective source, а не error fallback. Missing immutable resource, stale result, incompatible schema, unresolved expression — ошибки, не absence. Структурная validation/cycle check не обходится OFF. Динамическое вычисление не имеет права выдавать «missing» в произвольной точке поверхности: presence — структурный факт графа; value may vary. Если optional input не имеет default — оставить explicit absent в output либо diagnostic according to node contract. Для Surface все 41 effective properties имеют declared defaults (включая context directions).

## 4. Advanced groups AUTO / ON / OFF

Base, Specular и Geometry — обычные группы, доступны всегда; physical weights управляют откликом. Transmission, Subsurface, Coat, Fuzz, Emission, Thin Film — advanced groups, начальное состояние AUTO. Вспомогательные dispersion/scatter controls находятся внутри Transmission, не отдельные material profiles. Режимы не являются физическими лобами или типами материала.

| Mode | Видимость/редактирование | Эффективная физика |
|---|---|---|
| AUTO | Группа становится доступной/раскрываемой при любом входящем ключе группы, активном direct source или явном authored local/override. Default сам не является триггером. | Определяется итоговым weight/luminance и физическими зависимостями. |
| ON | Группа всегда доступна для редактирования, даже без входящих данных. | Использует обычный precedence; ON сам по себе не изменяет вес. |
| OFF | Группа помечена Disabled; возможно раскрыть для просмотра retained values/connections. | Эффективный gate 0 (weight/luminance); ни Bundle, ни direct source не переопределяют OFF. |

Открытие панели и включение физического вклада различаются. При входящем `transmission_color` без weight раскрыть Transmission, но не придумать weight 1. При `transmission_weight=0` показать группу, вклад 0; при 0.8 — активный вклад. Если локальный weight уже явно задан, AUTO использует его при отсутствии входящего weight. Переход OFF→AUTO/ON восстанавливает значения/связи. Disconnect возвращает retained local или нормативный default. ON может сопровождаться отдельной **явной** undoable командой Enable with value (например Set Transmission Weight = 1), но переключатель сам никогда не подставляет ненулевое значение. Это уточнение предотвращает скрытый material mutation.

### 4.1 Gate table

| Group | Physical gate forced zero by OFF |
|---|---|
| Transmission | `transmission_weight` |
| Subsurface | `subsurface_weight` |
| Coat | `coat_weight` |
| Fuzz | `fuzz_weight` |
| Emission | `emission_luminance` |
| Thin Film | `thin_film_weight` |

Geometry Opacity остаётся независимым [0,1] coverage, default 1; OFF Transmission не влияет на coverage или thin_walled. Нельзя обнулять все значения группы, потому что IOR=0 и lengths=0 не универсальные нейтральные значения. Сохраняются параметры, но не исполняются неиспользуемые физические вычисления. Геометрические coat directions не создают Coat без weight. Не добавлять неявных feature defaults.

### 4.2 Compact property activation (S168, уточнение владельца)

Все 41 свойства остаются в Inspector. Standard Split: Base Color, Metalness, Roughness, NormalTS. Specular IOR остаётся стандартным Uniform control; Coat Weight и legacy emission используют режимы групп Coat и Emission. Остальные 36 канонических свойств допускают индивидуальную политику `groupModes["property:<semantic>"]`: AUTO/ON/OFF. Групповой OFF доминирует.

- AUTO без входящего свойства: неактивный control, сокет скрыт, effective receiver default. Явный AUTO игнорирует retained local, но сохраняет его. При выбранном входящем Bundle/direct свойство активно, включая 0/false. Наличие Bundle-провода не означает наличие всех свойств. Explicit local override сохраняет precedence.
- ON: ручное редактирование и показ поддерживаемого порта; incoming precedence сохраняется, физический вес не придумывается. Свойства без поддерживаемого порта остаются Uniform/Bundle controls.
- OFF: выбранное свойство не исполняется и не экспортируется; физический gate экспортируется как 0, остальные используют receiver default. Сохранённый провод остаётся приглушённым, новое соединение не предлагается. Retained local сохраняется.

Ранее явно сохранённое local-значение без индивидуальной политики считается авторски включённым, чтобы не менять существующие материалы. Явный AUTO выбирает входящие данные/default; ON восстанавливает local при отсутствии приоритетного источника. Индивидуальная активация не означает ненулевой физический вес или renderer admission. Состав Bundle берётся из exact native graph receipt; при недоступности receipt порты не угадываются. В Split видны активные поддерживаемые порты; в Bundle — компактный вход/выход и явно включённые индивидуальные порты. Дополнительные выходы через существующий Bundle Split. Форма /2 сохранена, словарь mode keys расширен; новый документ требует S168-aware reader, миграций старых материалов нет.

## 5. Structural activation vs sampled execution

Resolver возвращает `groupAvailable`, user mode, selected sources, effective gate, `featureMayBeActive`, domain/target status. U gate=0 доказуемо исключает feature. F/D gate неизвестен в общем случае: conservative may-be-active unless native proved identically zero over required domain. Одна выборка в preview или средний цвет не доказательство. GPU вычисляет gate в каждом shading point; shader не перекомпилируется по каждому изменению texel. Structural choices, owner medium topology/AS flags, requirements и bounds определяются до dispatch. При изменении possible coverage обновить соответствующие geometry flags/AS, при изменении только U constant не перестраивать shape без необходимости.

Валидация: сначала структурное дерево и доступные descriptor/source types, затем effective source resolution + default, затем hard domains/required groups and conditional physical constraints, затем per-target U/F/D and geometry capability admission. Активная неподдерживаемая функция блокирует production, не выключается автоматически. Inactive feature не обязана иметь реализованный BSDF для выполнения материала, но не выдаётся как supported. Draft может хранить валидный типизированный параметр с pending capability, без production admission. Не делать скрытого clamp физического домена; UI soft range ≠ hard bounds.

## 6. Resolved outputs

`ResolvedSurface` содержит полный 41-property effective map с typed values/expressions и feature policy. Default directions — запрос SC, не произвольный vector. Native receipt содержит provenance per property: DIRECT/OVERRIDE/BUNDLE/LOCAL/DEFAULT/CONTEXT_DEFAULT/FORCED_OFF, source identity, actual rate, validation/capability state, group status и reason. JS использует этот receipt для отображения и команд. Diagnostics различают Unknown/Unused/Absent/Disabled/Invalid/Unsupported/Conflict; сообщения содержат semantic key, node/source, stage и reason. Стабильные коды замораживаются вместе с executable schema, не придумываются как действующие здесь.

Выход `Properties` у Surface по умолчанию sparse: только effective explicitly defined/received supported semantics; registry defaults не экспортируются автоматически. Для OFF группы не экспортировать вспомогательные значения этой группы, но экспортировать её эффективный gate=0 как явное значение (FORCED_OFF provenance); это предотвращает унаследование случайно ненулевого веса downstream. Режим OFF не передаётся как запрет получателю: downstream может явно override. Неизвестные/unused auxiliary data не проходят через Surface неявно; для pass-through использовать Bundle Combine/Split. Явный `Resolved Properties`/export полного набора допускается как отдельное действие, без нового типа Bundle; context-dependent sources остаются typed expressions, не bake. Surface output — resolved physical definition, не Bundle.

## 7. Identity и транзакции

Authored hash включает retained state, mode, sources, explicit values и links; effective hash — только фактически выбранные typed sources/values, physical gates, descriptor/default policy version, context requirements/exact pins, compile decisions. Неактивный UI state не инвалидирует GPU cache. OFF→ON, выбор нового source, изменение dependency revision или defaults policy инвалидируют ровно affected closure. Одинаковая физика может переиспользовать prepared artifact при разных authored documents, если native identity это доказывает. Snapshots immutable; stale async receipt не применяет mutation. Save/Reopen/Undo/Redo, cancel и failure no mutation — существующие механизмы PCS/CAS. Не создавать отдельный property document, второй resolver или silent resource repin.

## 8. Acceptance subcases

| ID | Сценарий / ожидаемый результат |
|---|---|
| SPR01 | Пустой/partial Bundle: exact recipient defaults; local 0 remains 0. |
| SPR02 | Direct > Override > Bundle > Local > Default; source switch + disconnect restores retained values. |
| SPR03 | Invalid chosen expression, missing revision, wrong unit: reject; no fallback. Valid absent Split restores optional value. |
| SPR04 | AUTO color-only/weight=0/weight=0.8; ON without weight does not change physics; OFF overrides any incoming weight. |
| SPR05 | OFF→AUTO restores connections; downstream sparse output gate 0; no inherited user policy. |
| SPR06 | Dynamic gate 0 at one sample/nonzero elsewhere remains admitted; proven constant zero prunes; geometry coverage rebuild correct. |
| SPR07 | Exact authored/effective identity, independent instances, local overrides and versioned defaults. |
| SPR08 | Save/Undo/Reopen, stale/cancel, graph cycle, inactive error audit, native projection and actual GPU feature selection. |

Подслучаи PCS A/P, Bundle B и optical O; матрица 110 критериев не изменяется. UI mock не доказательство native resolve или GPU execution.


## S170 implementation boundary

S170: Sealed Physical Bindings & Fixed Coat IOR Execution (II-A source candidate). Native Smart Bundle retains explicit PhysicalRange plus sealed normalized root, F for explicit Sample(F), D for post-sample arithmetic, U folded in FP64. Separate physical root accessor prevents implicit normalized reinterpretation. Selected authored range and exact semantic alias travel through existing Surface selection, graph Inspector, owner plan and typed preparation; OFF/overrides/filter retain their existing priority. Physical range, semantic and normalized root identity enter the readback receipt. For ordinary opaque rendering only, an explicit Fixed Coat IOR (ordinal 25) with both endpoints and every immutable R32_FLOAT scalar mip texel in [1,3] can enter existing indexed bank. No affine remap or Dynamic VM for 25; exact Rust physical recipe role and independent C++ format/domain admission. Raster, Reflection and DXR sample via existing indexed Fixed reader before rwCanonicalCoat; no new BRDF, no full optical qualification. Reduced projection neutralizes Coat IOR to 1 only when coat excluded; RAW107 retains Uniform-only fence. Other five physical F/D candidates stay CPU reference and production fail-closed. Two-sided physical spatial blending, physical Dynamic VM, independent normal frames, complete adapter retirement and cumulative qualification remain open. No schema/ABI layout/Cargo.lock changes or acceptance promotion. Owner S169 OK is continuation, not a native qualification receipt.


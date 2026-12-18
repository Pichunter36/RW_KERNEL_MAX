# RW Smart Bundle System 1.0
## Универсальная передача семантических данных

**ID:** RW_SMART_BUNDLE_SYSTEM_1_0 · **Дата:** 2026-12-10 · **Решение:** D27, утверждённая продуктовая архитектура. **База:** S121_34. **Статус:** нормативная целевая семантика; исполняемая схема и ABI подлежат техническому freeze в первом функциональном пакете. Не утверждение о наличии реализации.

Связанные стандарты: [Smart Property Resolver 1.0](RW_SMART_PROPERTY_RESOLVER_1_0_RU.md), [RW_PBR Universal Surface 1.0](RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md), [D22 Material Graph](RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md), [Master Plan](../architecture/MASTER_PLAN.md), Artist Graph 01/02/09, D16 Native-first, D26 Single Universal Material Architecture.

> THE BUNDLE KNOWS WHAT IT CARRIES. THE NODE KNOWS WHAT IT NEEDS. THE ARTIST ALWAYS HAS CONTROL.

## 1. Назначение

Bundle — универсальный самодокументируемый контейнер семантически типизированных данных. Подобно USB, один и тот же тип соединения переносит переменный набор данных; назначение определяется явными дескрипторами, а не порядком каналов, названием ноды или количеством разъёмов. Bundle не принадлежит RW_PBR: Generator, Material, Geometry Context, Surface Tools и пользовательские registered semantics используют один механизм. Два существующих Graph Editor и их документы сохраняются; общий native semantic leaf не зависит от Tauri, UI, геометрии, GPU или конкретной модели материала. Domain providers добавляют дескрипторы через контролируемую регистрацию, а не расширяют core условными ветками для каждого продукта.

Bundle — данные/ссылки на вычисление, не материал, не closure, не GPU texture array, не Resource package и не право выполнить произвольный код. Объекту назначается Surface/Material через MAS, не Bundle. Никакого обязательного промежуточного Material для Generator → Material.

## 2. Каноническая логическая модель

Следующие имена концептуальные; технический wire freeze устанавливает точные поля и версии без второго параллельного формата.

```text
SemanticKey = namespace + stable semanticId + semantic contract major
SemanticDescriptor = key + value kind + quantity + canonical unit
                   + domain + allowed rates + encoding/frame policy
                   + hard constraints + conversion/interpolation policy
Bundle = immutable sparse ordered-by-key map<SemanticKey, TypedSource>
TypedSource = type witness + actual rate + source expression/reference
            + mapping/domain/frame/encoding where required
            + exact dependencies + semantic content identity
```

| Поле | Обязательное значение |
|---|---|
| Semantic key | Неизменная identity; не display label, socket index или путь файла. Канонические 41 ID OpenPBR сохраняются в пространстве RW_PBR; расширения имеют собственное namespace и версию. |
| Kind / quantity | Float, Bool, discrete ID, RGB, Vector, Direction, Shape и иные зарегистрированные типы; quantity отличает roughness от opacity, mm от dimensionless. |
| Unit / encoding / frame | Явно объявлены или неприменимы по дескриптору. Linear RGB не равен sRGB или packed RGB; normal TS не равна world direction; ID не mask. |
| Rate | U / F / D (ниже); допустимость определяется свойством и целевым backend. |
| Source | Native typed value, expression/graph result, immutable field/resource, attribute/context query; никакого raw code. |
| Identity | Exact revision/content hash для внешней зависимости, stable node/port ID для authored reference, mapping/parameters и semantic descriptor version в effective key. |

Registry — единый нативный источник дескрипторов. Расширение набора зарегистрированных семантик не требует смены типа провода. Нельзя переопределять существующий ID несовместимым смыслом: новый major или новый ID. Несовместимая/неизвестная версия не интерпретируется. UI читает projection Registry и не ведёт собственные правила типизации. Названия/локализация/группы отображения не являются identity.

### 2.1 Presence и ошибки

- Пустой и частичный Bundle — валидны. Ключ отсутствует, если источник его не предоставляет. Zero, false, black и нейтральная normal — присутствующие значения. `null`, NaN, missing resource, malformed expression не заменяют отсутствие.
- Валидная зарегистрированная семантика, которую получатель не использует, остаётся в Bundle и отображается как UNUSED. Нельзя ошибаться только из-за лишнего известного свойства. Неизвестный schema/semantic major диагностируется; допустим opaque round-trip только если общий контейнер умеет проверить envelope, зависимости и hash, без использования в вычислении. В 1.0 неизвестный обязательный descriptor блокирует его потребление, не угадывается.
- Ошибка достижимого активного источника блокирует соответствующее исполнение. Ошибка не превращается в «нет свойства». Структурные ошибки envelope, циклы, duplicate keys и несовместимые versions проверяются всегда; неиспользуемый source может иметь отдельную диагностику, но не вынуждает вычислять/материализовать его. Save Revision/публикация проверяет все заявленные outputs, а не только текущего потребителя.
- Bundle сам не дополняет defaults, не меняет веса лобов, не выполняет implicit bake. Defaults — политика принимающей ноды (Resolver).

## 3. Execution rates и lowering

| Rate | Смысл | Правила |
|---|---|---|
| U / Uniform | Одно значение на разрешённый owner/evaluation instance | Native PCS/expression до spatial execution. Без фиктивной текстуры. |
| F / Fixed | Независимое типизированное поле с фиксированным domain, artifact/mapping и sampling | Точная ревизия, размер/единицы, boundary, filter/mip/footprint, encoding. Переиспользование общего источника без принудительного общего разрешения. |
| D / Dynamic | Типизированное выражение/программа, зависящее от Shading/Geometry Context, координат или qualified sampled sources | Native IR/DAG; ресурсные и контекстные requirements объявлены заранее. Никакого произвольного shader code. |

U может явно broadcast в F/D where qualified; F может семплироваться в D через declared mapping. D/F→U по выборке/среднему запрещено без отдельной явной операции с собственным смыслом. Rate — свойство effective source, не названия ноды. Bool/enum/discrete ID не интерполируются автоматически. Любая конверсия — через общий native semantic resolver/PCS, по типу, quantity, единице и frame; generic grayscale не становится roughness/transmission без явного назначения. Normal TS→world через qualified tangent frame, а не reinterpret RGB. Structural rates (например, thin_walled и однородные medium parameters) ограничиваются Universal Surface capability table. Конверсия, требующая авторского выбора, показывает pending, не заменяет прежнюю принятую связь.

## 4. Authoring ports

Один Bundle IN/OUT — стабильный тип соединения независимо от числа entries. Individual ports открываются по необходимости. Порт динамического Split/Surface имеет ID от стабильной node identity и SemanticKey/role, не от индекса/порядка; повторное раскрытие/сортировка/локализация не меняют connection. Если источник перестал предоставлять ранее подключённое свойство, сохраняются порт, связь и authored local; UI показывает ABSENT. Если свойство снова появилось, та же связь восстанавливает значение без rewire. Удаление порта с активной связью — отдельная явная операция с Undo.

Generator output descriptor перечисляет фактически заявленные semantics. Сборка Bundle не требует создавать промежуточные texture resources или Material. Generic Noise сохраняет собственную semantic; для назначения role используется явный Map или типизированный individual input. Auxiliary Height/Mask/Geometry attrs могут идти в том же Bundle, даже если Surface их не потребляет. Один native receipt обеспечивает UI список entries, types, sources, rates, units, presence и diagnostics; не вычислять материал в JS ради инспектора.

## 5. Операции

| Нода | Нормативная семантика |
|---|---|
| Combine | Union непересекающихся наборов; дублирующий key — конфликт, не last-wins. Явный Override или выбор источника решает конфликт. |
| Split | Список доступных entries формируется из дескрипторов; selected individual outputs + Remaining Bundle (input минус выбранные ключи, в том числе явные absent outlets). Selection сохраняется; missing outlet передаёт типизированное отсутствие, не 0. |
| Filter | Явный allow/deny set или стабильная группа registry; неактивные/неизвестные правила не угадываются. |
| Override | Явно добавить/заменить выбранный key; остальные записи сохраняются. Удаление — отдельная явная операция Filter/Remove. Override не обязан требовать уже существующего key. |
| Map | Явно назначить семантику typed value/field, с проверкой conversion/quantity/frame. Два результата с одним key конфликтуют. |
| Blend | Union policy: общие ключи интерполируются по registered blend policy и mask; присутствующий только с одной стороны проходит неизменным, явно отмечен ONE-SIDED. Оба отсутствуют — absent. Для partial union endpoint не равен целому A/B по набору ключей; это сознательное правило, не скрытая подстановка default. |
| Inspect | Read-only содержимое, provenance, потребители, unused/disabled/overridden/error, без влияния на compute hash. |

Blend: linear numeric/color where qualified, metric lengths только с одинаковой quantity/unit, normals в согласованном frame с qualified нормализацией/degeneracy; Bool/ID/IOR и неподтверждённые нелинейные величины не усредняются автоматически (равные допустимы, иначе явный Select/Override или qualified operator). Mask clamp допускается только в заявленной математической операции, не как общая validation policy. Material Mix/Layer — другие физические операции над Surface closures, не Bundle Blend. Ни одна нода не обязана иметь 41 фиксированный порт.

## 6. Identity, persistence и transport

Canonical hash включает versioned semantic keys, типы, units/frames, presence, source graph/parameters, mapping и exact revision/content fingerprints; canonical sort, детерминированная сериализация, finite numbers, -0 нормализован, явные версии алгоритмов. Empty != absent source; zero != absent key. Presentation order, UI expansion, node position, display label, timestamp и машинные пути не участвуют. Authored document hash отдельно от effective evaluation hash; override/inactive source сохраняется в документе, но не меняет вычислительный key пока не влияет на результат. Пины не обновляются молча; resource resolver Pilot/SDK не изменяется. Compile/Save/Undo работают через существующие native transactions, immutable snapshot и generation/fence. Не создавать отдельную Bundle-базу данных.

GPU transport — результат native lowering: compact indexed descriptors + per-owner tables, U constants, F artifacts, D programs, feature and capability bits. Никаких JSON/строк/динамического type discovery в shader. Registry extensibility не требует бесконечного GPU-формата: согласованное версионирование Rust/C++/HLSL, bounds, alignment, endianness, descriptor budget, exact owner mapping, residency и fences обязательны. GPU получает только потребляемую closure, а не всё содержимое Bundle. Неподдерживаемая активная property/rate/target явно отклоняется. D26: временные шестислотовые маршруты удаляются после сквозного cutover, не закрепляются как второй стандарт.

## 7. UX и qualification

Bundle wire — нейтральный семантический стиль D19, один провод. Inspect on selection/hover, число entries, список Used/Unused/Overridden/Disabled/Absent/Invalid, type/rate/source and units; stable ports, collapsed группы, существующие undo и keyboard actions. Не создавать новый Graph Host или отдельную палитру для Material Bundle.

| ID | Проверяемый инвариант |
|---|---|
| SB01–04 | Empty, one property, mixed 41+aux, source output changes, order-invariant hash. |
| SB05–08 | Combine conflicts, Override add/replace, Split remaining and absent ports, Filter/Map explicit semantics. |
| SB09–12 | Mixed U/F/D; exact pin, mapping/mips/frame; invalid quantity/rate, no F→U implicit, no invalid→default. |
| SB13–16 | Partial Blend union and endpoints, unequal categorical rejection, independent consumers and local override, stable connection on disappearance/reappearance. |
| SB17–20 | Native/JS projection parity; Save/Undo/Redo/Reopen; actual Generator→Material→MAS→GPU and Preview; no old authoring route after cutover, capacity and invalid ABI rejection. |

SB IDs — технические подслучаи существующей acceptance matrix (A/P/B/M/O/U/R/E), не новые формальные критерии. Native math/validation, source checks, GPU readback, Windows workflow — разные evidence. Не повышать acceptance по документации.

### Generator Library — нормативное уточнение D27

Любой SYSTEM или USER Generator имеет универсальный выход Bundle, определяемый точной ревизией интерфейса рецепта. Назначение генератора из библиотеки материалу создаёт одно обычное сохраняемое и редактируемое ребро Generator.Bundle → RW_PBR Surface.Bundle в Material Graph, а не скрытые USS-привязки отдельных каналов. Повторное назначение заменяет только это входное ребро; индивидуальные входы не удаляются. Create Material From Generator и Preview используют тот же контракт. Пример/учебный рецепт не является исключением. Неизвестная или вспомогательная семантика не трактуется как физическое свойство без явного Map; недоступный execution rate/field type диагностируется. Временная проекция на прежний GPU carrier не является отдельным авторским маршрутом и подлежит удалению при завершении II-A.


### S169 — Physical Range Bundle (реализация-кандидат)

`bundle.physicalRange@1` хранит точную семантику и физические start/end для шести Surface-свойств (Specular Weight, Coat IOR, Emission Luminance, Emission Color, Thin Film Thickness, Thin Film IOR). Вход — нормированный V.scalar/V.color3, выход — разреженный B.material. Скалярные endpoints используют нулевые padding lanes, RGB — три независимые величины. Обратный диапазон допустим. PCS start/end имеют точный quantity, сохранённый local и effective readback. Связанные endpoints нельзя перепрофилировать без отключения связей. Только доказанный Uniform допускается к native property resolver; выбранный F/D отклоняется до production-пакета, а диагностический Fixed/PostSample/Compare использует существующий CPU reference, проверяет native effective range и точный входной edge. Это не допуск физического GPU carrier и не изменение AUTO/ON/OFF.


## S170 implementation boundary

S170: Sealed Physical Bindings & Fixed Coat IOR Execution (II-A source candidate). Native Smart Bundle retains explicit PhysicalRange plus sealed normalized root, F for explicit Sample(F), D for post-sample arithmetic, U folded in FP64. Separate physical root accessor prevents implicit normalized reinterpretation. Selected authored range and exact semantic alias travel through existing Surface selection, graph Inspector, owner plan and typed preparation; OFF/overrides/filter retain their existing priority. Physical range, semantic and normalized root identity enter the readback receipt. For ordinary opaque rendering only, an explicit Fixed Coat IOR (ordinal 25) with both endpoints and every immutable R32_FLOAT scalar mip texel in [1,3] can enter existing indexed bank. No affine remap or Dynamic VM for 25; exact Rust physical recipe role and independent C++ format/domain admission. Raster, Reflection and DXR sample via existing indexed Fixed reader before rwCanonicalCoat; no new BRDF, no full optical qualification. Reduced projection neutralizes Coat IOR to 1 only when coat excluded; RAW107 retains Uniform-only fence. Other five physical F/D candidates stay CPU reference and production fail-closed. Two-sided physical spatial blending, physical Dynamic VM, independent normal frames, complete adapter retirement and cumulative qualification remain open. No schema/ABI layout/Cargo.lock changes or acceptance promotion. Owner S169 OK is continuation, not a native qualification receipt.



### S172 — ordinary specular physical execution (source candidate)

S172: Unified Specular Physical Execution (II-A source candidate). Extends the same Physical Range Bundle, PCS, sealed physical binding, compiler and indexed bank to Specular IOR ordinal 8 and bounded physical Specular Weight ordinal 4, alongside Coat IOR ordinal 25. Seven explicit physical candidates; ordinary U/F/D for the two IORs [1,3] and weight [0,1] only. Explicit physical Specular IOR is surface-only; ordinary normalized IOR ingress remains prohibited and RAW107 medium optics retains strict Uniform-only admission. Fixed uses physical R32_FLOAT, exact semantic mip recipe on Rust admission, independent C++ format/domain validation, canonical channel and no additional affine remap. Recheck every mapping, even for an already admitted image. Dynamic uses terminal opcode 12, separate result kinds 4 (coat) and 5 (base); bounded weight uses existing scalar AFFINE with FP32 coefficients. Raster, Reflection and DXR sample base IOR via existing indexed reader and existing Fresnel/BRDF; no new BRDF or renderer. Physical values outside ordinary bounds remain CPU reference only for spatial routes. Emission, Thin Film, physical spatial blending and independent directions remain open. No new nodes, compact port changes, binary layout or Cargo.lock change. All 110 acceptance cases retained; no promotion. Owner S171 OK is continuation, not a detailed native qualification receipt.

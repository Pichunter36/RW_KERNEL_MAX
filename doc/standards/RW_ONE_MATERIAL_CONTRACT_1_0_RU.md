# RW ONE MATERIAL CONTRACT 1.0

**Статус:** нормативное уточнение D26/D27, Master Plan 5.5. Утверждено владельцем 2026-12-10. База S122A_34; первый source candidate S123_34. Не является декларацией аппаратной квалификации или полной OpenPBR conformance.

**ONE MATERIAL CONTRACT. SPARSE AUTHORING. SMART RESOLUTION. ADAPTIVE EXECUTION.**

Связанные: [RW_PBR Universal Surface 1.0](RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md), [Smart Bundle](RW_SMART_BUNDLE_SYSTEM_1_0_RU.md), [Smart Property Resolver](RW_SMART_PROPERTY_RESOLVER_1_0_RU.md), [Master Plan](../architecture/MASTER_PLAN.md).

## 1. Единственный Material Definition

OMC-01. SYSTEM, USER, Default Neutral, библиотечный материал и материал, созданный из Generator, принадлежат одной модели RW_PBR Surface. SYSTEM отличается владельцем, правами записи и неизменяемой ревизией, но не физикой, типами данных, Resolver, IR или UMP. Назначение, дублирование и использование как источника Properties должны работать с одной моделью.

OMC-02. Smart Bundle — контейнер семантических данных, Smart Property Resolver — механизм разрешения. Ни один из них не является классом материала. Запрещены отдельные Smart/Optical/Legacy Material, Initialize Surface, Create Smooth Surface и авторский выбор renderer profile. Один New Material, одна Surface Node, одна система свойств. Glass, steel, plastic, SSS и другие — пресеты/значения свойств, не схемы.

OMC-03. Существующий authoring contract `rw.pbr.surface/2` содержит sparse `properties` и `groupModes`; идентичность/имя/категория принадлежат записи ресурса. Связи графа, PCS и exact resource revisions относятся к той же Material Definition. Окончательная схема графа и ресурса замораживается в II-A; не создавать новую схему только из-за упрощённого шейдера. Native Semantic Registry — authority для типов, units, defaults и ranges.

S168: `groupModes` допускает namespace `property:<semantic>` для 36 optional Surface controls по SPR §4.2. Новый ключ — явная authoring policy, не Bundle value; форма /2 сохранена, словарь расширен.

## 2. Sparse authoring и источник истины

OMC-04. Хранятся только явно определённые свойства, пользовательские режимы и связи; пустой набор допустим. Отсутствие — receiver default; явные zero/false/default-value не теряют provenance и не удаляются молча. Все 41 свойства доступны по единой семантике. Вызов Resolver не дописывает defaults в авторскую запись.

Пример Default Neutral:

```json
{"id":"builtin:default-neutral","name":"Default Neutral","category":"Default","surface":{"contract":"rw.pbr.surface/2","properties":{},"groupModes":{}}}
```

Пример базового металла (линейный RGB):

```json
{"contract":"rw.pbr.surface/2","properties":{"base_color":[0.56,0.57,0.58],"base_metalness":1,"specular_roughness":0.12},"groupModes":{}}
```

OMC-05. Сохранение проекта/библиотеки не хранит вторую авторитетную запись `color/metallic/roughness/clearcoat`, `opticalProfile`, resolved defaults или GPU rows. Кеши, display color и compiled artifacts производны, имеют identity исходника и не используются как второй авторский источник. Временный carrier обязан проверяться против Surface на native admission; mismatch — ошибка. Линейное авторское значение не квантуется через display sRGB hex при lowering.

OMC-06. Не требуется миграция старых сцен. Внутренние диагностические fixtures и временные bridges разрешены только до замены, с явной границей и перечнем removal gates; никаких новых публичных legacy paths.

## 3. Smart resolution и экспорт

OMC-07. Все материалы разрешаются по одному порядку OFF → direct → local override → Bundle → local → default. AUTO/ON/OFF и provenance определены стандартом Resolver. OFF маскирует физический вклад без уничтожения авторского состояния. Отсутствие не ошибка; ошибочный активный источник не заменяется default. Semantic ID и тип определяют перенос; нет догадок о назначении карты.

OMC-08. Properties output — sparse Smart Bundle с фактически определёнными свойствами и явным masking; Surface output — физическая closure. SYSTEM может быть назначен непосредственно либо использован в графе USER как точный неизменяемый источник Properties. Изменение SYSTEM запрещено; независимая копия — явное действие. Combine/Override/Blend отличаются от физического Mix/Layer.

## 4. Adaptive execution

OMC-09. Uniform, Fixed, Dynamic принадлежат одному IR/UMP. По разрешённым свойствам вычисляются feature masks, binding descriptors, resource budgets и specialization key. Оптимизируется исполнение, не авторская семантика. Гарантированно нулевой вклад не требует соответствующего лоба/ресурса. Dynamic weight, который может быть ненулевым, сохраняет соответствующую возможность; не выводить отсутствие лоба из одного sample или UI значения.

OMC-10. Shader permutations, fast paths, компактные Uniform carriers допустимы только как производные одной физической модели. Разные render targets могут иметь явно объявленные ограничения, но не второй Material Definition. Неподдерживаемая активная физика отклоняется до исполнения; без opaque fallback. Ключи кеша учитывают effective values, rates, graph/resource revisions, target и semantic/ABI version. Изменение provenance при одинаковой физике не требует иной closure; различать authoring identity и execution identity.

OMC-11. Не переносить unitless legacy emission в cd/m² без обоснованного преобразования. Normative defaults из pinned OpenPBR 1.1.2, mm conversion из Universal Surface. Не переопределять Roughness=0.3 только ради admission текущего RT.

## 5. Gate завершения

- II-A: один авторский формат SYSTEM/USER/default/library, полноценные Bundle connections и operator nodes, typed U/F/D для применимых семантик, stable ports и PCS, единое UMP/owner transport; нет альтернативного UI или второго source of truth.
- II-B: общая physical shading authority, полные допущенные лобы, feature specialization без изменения семантики, действительная численная и native/GPU проверка.
- II-C: target parity, D24, библиотечная и проектная persistence, capacity/qualification, удаление всех оставшихся временных маршрутов до завершения II. Все 110 критериев остаются в силе.

## 6. AS-IS S123 (не нормативное ограничение)

44 SYSTEM записи переавторены в Surface /2; Default Neutral пустой. USER new/duplicate/generator, общий локальный Surface Inspector и sparse сохранение canonical rows в Pilot source implemented. Внутренний BASE_CARRIER (простые Uniform плюс старые six-slot U/F/D maps) и RAW107 (ограниченная оптика) пока разделены. Производные DTO существуют в working state и проверяются нативно; legacy diagnostic ingress и library bridge пока не удалены. Реальный Smart Bundle wire, полный U/F/D ABI, SYSTEM Properties output и физическая унификация не завершены. Три старых unitless-emission образца заменены несветящимися цветовыми панелями до физической Emission в II-B. Не считать это полной заменой прежнего визуального набора. Native/Windows/GPU qualification pending.

## 7. Live authoring (уточнение S126)

Изменение локальных свойств, режима группы и сброс к default выполняются непосредственно, без отдельной команды Apply Surface. Частые события одного жеста объединяются в disposable Preview с ограниченной очередью native validation; по завершению — одна авторитетная транзакция/Undo, отмена сохраняет прежнюю запись. Не допускать устаревшие ответы или невалидные значения в committed state. Apply to Selection остаётся отдельной операцией назначения материала геометрии. Read-only SYSTEM и права источников PCS сохраняются.

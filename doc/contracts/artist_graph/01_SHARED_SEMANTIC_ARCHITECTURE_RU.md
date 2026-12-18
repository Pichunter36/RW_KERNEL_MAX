# 01 — SHARED SEMANTIC ARCHITECTURE 5.1

**История редакции 5.1:** при расхождении целевых требований действует нормативное дополнение в конце документа и новые контракты 09 (PCS) / 10 (Graph Workspace Foundation). Сведения о текущей реализации /0.3 и /3 остаются AS-IS; не считать новым wire или PASS.

## 1. Ownership

Generator Graph: существующий редактируемый texture2d draft/recipe, его session/history, output interface, native planner. Material Graph: существующий scene-wide canvas, material/texture/generator/composition endpoints, domain commands/history, existing assignment. Оба открываются привычным способом. Shared semantics не хранит экземпляры графов, не владеет revision, не создает IPC session, не занимается Save/Open.

Resource ID, operation ID/version, port ID и exact source revision остаются доменными идентификаторами; новые авторские ноды и интерфейсы могут получать новые ID/version, без aliases ради старых сцен. Общий semantic ID — классификация/правило, не замена resource identity. Существующие U/F/V transport types сохраняются на native boundary; descriptor связывает их со смыслом. Сопоставление может быть many-to-one только при одинаковом смысле. `F.float` не всегда Value: он может быть Height(mm), Roughness, normalized height. Из типа или названия порта нельзя автоматически вывести quantity.

## 2. Минимальный общий слой

Общий native semantic descriptor содержит kind, quantity, unit, domain, encoding/frame, presence, capabilities, defaults, control metadata, source and target signatures, stable conversion policy/version. Он может переиспользовать существующие registry tables; не требуется перенос всей математики в новый registry. Ревизия всех авторских нод обязательна: математические возможности сохраняются, остальные authoring nodes пересматриваются/заменяются, старые ID не охраняются совместимостью. Выбор конкретного модуля после source audit: предпочтительно общий код в существующей native зависимости, с generated UI projection или существующим registry response. Не новый crate/Host просто ради унификации. Одна policy authority, локальные backend adapters только mapping to/from native signatures, не конкурирующие rules.

Resolver возвращает direct/converted/needsInformation/notSupported/invalid и точный lowering capability для текущего backend. Same semantic + same capabilities = same decision, одинаковая математика. Если оба порта семантически совместимы, но один backend ещё не исполняет нужную операцию, это notSupported с конкретной причиной до реализации, не обещание compatibility. JS highlight/Inspector используют те же объявления; native authoring validation/compile проверяют actual source and context. Не посылать новый IPC на каждый pointermove, использовать кэш read-only descriptors и финальную native проверку существующей команды.

## 3. Existing graph invariants

Одна входная связь, fan-out, atomic replacement, cycles rejected, exact pinned sources, no automatic latest. Проверять циклы внутри каждого DAG и реальную dependency closure ресурсов, не объединять их в новый persisted DAG. Не ограничивать создание корректной draft-ноды из-за ещё отсутствующих входов. Malformed/nonfinite/unauthorized/cycles не принимаются; missing required data показано. Независимая invalid branch не должна мешать valid output. Native evaluation fail не выдаётся за новый valid render.

Команды, Undo/Redo, dirty flags, geometry owners и persistence принадлежат действующим механизмам. One gesture one history entry, pointer cancel zero writes, no duplicate store. Старый local при connect не уничтожать; при disconnect восстановить. Presentation только в текущих presentation structures. Не инициировать computation из layout/selection/color changes.

## 4. Storage and integration boundary

Generator `rw.generator.graphDraft/1` с `rw.texture.recipe/0.2`; Material `rw.scene.materialComposition/2`, `rw.scene.generatorSources/1`, existing texture bindings. Эти форматы сохраняются как основы. Технический lowering может подготавливать строго типизированные временные expressions/recipe nodes/IR в существующем compiler pipeline; не показывать их в авторском Canvas, не сохранять второй compiler graph. Для local fallback и explicit projection нехватка существующего Input union подтверждена по исходникам. Точное предложение D5 в 10: локальная версия Generator recipe/0.3 и при необходимости Material composition/3 в существующих envelope, edge-local/conversion, одна transient native normalization. D5 утверждён; локальные версии /0.3 и /3 реализуются в BLOCK I. Roundtrip новых документов обязателен; legacy authoring compatibility не требуется. Не изменять Pilot envelope, не создавать universal graph schema. Явные converter/sample/UV операции сохраняются только при самостоятельной математической/художественной пользе в новой палитре; служебные старые карточки и обязательные адаптеры удаляются.

## 5. Gate

Те же два редактора при обычном запуске; одна policy на совместимые случаи; native evaluation с численными predicates; штатные save/open/undo; неприсвоенный Box отображается Default Neutral; обычные материалы и renderer modes не меняются. Нет `RW_ARTIST_GRAPH_MANAGED`, `RW_ARTIST_GRAPH_CANDIDATE`, общего Graph Host, второго editor shell. A01–A13, B01–B13. См. 09.

## Master Plan 5.1 — нормативное дополнение

Graph Workspace UI is one neutral, reusable presentation block, not Graph Host. Existing adapter-capable canvas reused; no domain imports from neutral UI. PCS is local versioned domain extension, leaf math shared. See 09/10 and Master 5.1. I-A before I-B.

## Master Plan 5.3 — действующее уточнение

D11–D15 extend semantic consumers through UMP/MAS/GAS/SC/FMC; two independent documents remain. Shared UI is not material authority; preparation is native, one facade with distinct execution strategies. See [Master Plan](../../architecture/MASTER_PLAN.md), [current contract index](../../current/CONTRACT_INDEX.md), [acceptance matrix](../../registers/ACCEPTANCE_MATRIX.json). 5.3 supersedes roadmap conflicts; AS-IS statements retain original provenance.

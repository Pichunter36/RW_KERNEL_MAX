> Действующие дополнения (один экземпляр): [Surface native implementation](RW_SURFACE_NATIVE_IMPLEMENTATION_CONTRACTS_1_0_RU.md). При расхождении с текущим USS см. canonical runtime.

# RW SURFACE CONSTRUCTION — Composite Contract 0.1 (SC-5a1)

Статус: RC290 / S20F287, native foundation source candidate. Не является разрешением на публикацию/авторство Composite Nodes в действующем приложении.

## 1. Контракт вызова

В текущем `rw.texture.recipe/0.2` используем существующий design ID `recipe.call@1`. На первом этапе вызов содержит точную ссылку на неизменяемую проектную ревизию и явные uniform-параметры. Имя, defaults, ranges и стабильные идентификаторы портов выводятся из точной ревизии, а не из latest/head.

```json
{
  "dependencies": {
    "panel_revision": {
      "kind": "RECIPE",
      "ref": {
        "scope": "SELF",
        "resourceUid": "workspace_recipe_revision_<64 lowercase hex characters>",
        "acceptedRevision": 1
      }
    }
  },
  "nodes": [
    {
      "id": "panel_call",
      "op": "recipe.call@1",
      "inputs": {
        "recipe": {"dependency": "panel_revision"},
        "p.depth": {"value": 2.0},
        "p.bevel": {"param": "bevel_mm"}
      }
    }
  ]
}
```

Фрагмент иллюстрирует wire, не готовый сохраняемый граф. `recipe` — зарезервированный dependency port. Для каждого exposed parameter обязателен вход `p.<parameterId>`; авторинг позднее подставляет defaults, native принимает только явные literal или ссылку на uniform родителя с совпадающим типом. Field edges и arbitrary code запрещены. Выходы именуются исходными `OutputSpec.id`; native тип берётся из `output_field_type(semantic,encoding)`. Это поля до PNG encode, а не запечённые изображения. Пока поддерживаются только поля допустимых Texture Output semantics; S.shape2/S.instances2/F.sdf2/F.height/F.id и field inputs требуют дальнейшего отдельного интерфейса. Нельзя выдавать `height` (нормализованный F.float) за F.height.

## 2. Разрешение exact revision

`ResolvedRecipeRevision::from_record(key, record_json)` проверяет strict JSON, конверт `rw.texture.recipeRevision/1`, canonical serde_json serialization SHA-256, project Graph ID, имя, отсутствие presentation, schema/domain и объявленный интерфейс. Не доказывает право доступа к ресурсу: Host должен взять record из авторизованного Pilot catalog, а не принять supplied JSON как доказательство владения. Нет FOLLOW, library scope, aliases или fallback. Record closure передаётся явно; 96 records и суммарный canonical byte budget 4 MiB. Один record JSON ≤1 MiB. Повтор одного key в supplied closure запрещён. Неиспользуемые зависимости внутри графа запрещены; closure может содержать дополнительные записи в пределах лимита.

`CompositeInterface`: revisionKey, name, inputs (recipe + p.*), outputs (OutputSpec IDs), parameters (original uniform declarations). Декларация интерфейса не гарантирует, что весь граф исполним при текущих параметрах и бюджете. `rw_generator_recipe_source` опционально добавляет `compositeInterface` только для проверенных dependency-free записей, если их декларация допустима. Старый source-copy workflow не изменён. JS admission сверяет receipt с исходным record и row. Статический Registry по-прежнему НЕ сообщает `recipe.call@1` как доступный оператор редактора.

## 3. Native lowering

`prepare_with_recipes(recipe, instance, resolved_recipe_ref, revisions)` — отдельный entry point к существующему Planner; НЕ второй evaluator. Проверяет все call inputs и output declarations, включая невыбранные дочерние выходы. Допускает nested calls по exact record closure. Сохраняет Tile/Boundary (строго равны default Tile/Boundary родителя); вся иерархия использует единую сетку, фактический tile, seed и profile root Instance. В первой итерации никакие IMAGE dependencies внутри этого entry point не допускаются, существующий `prepare_with_images` не изменён.

- раскрываем все native узлы в один DAG, без промежуточных растров/Bake/PNG;
- remap child output aliases в ссылки на действительные native slots; root output IDs сохраняются;
- подставляем effective uniform values после проверок child и parent bounds, не меняем исходные record;
- namespace дочернего узла: `c_` + первые 62 hex SHA-256 от логического call path/source node ID. Root node IDs не меняются. Отдельные вызовы имеют независимую seed identity, порядок узлов и изменение override не перенумеровывают ID. Коллизия ID отклоняется существующим Planner;
- лимиты: 8 вложенных уровней, 64 вызова, 256 expanded native nodes, 320 total authored expanded node entries, 1024 edges (existing Planner), 128 parameters/scope, 16 outputs/scope, 64 dependencies/scope; active revision stack запрещает рекурсию, ordinary DAG cycle gate сохраняется;
- существующие memory/work, types, analytic limits, Distance Quality, output clipping, cache, liveness и cancellation остаются в Planner/Evaluator. Нет отдельного исполнения по каждому Recipe.

SemanticIdentity строится по исходному root graph + exact revision pins, а generation по effective root overrides и existing engine/profile/grid/seed; nested revisions committed transitively via pinned record hash. Не смешивать с output field cache (по lowered native node и effective inputs). Прямой `height.encode@1` после раскрытия сохраняет heightRange в Plan/EncodedOutput/PNG. Host persistence/reopen composite source ещё не подключены: этот результат нельзя считать managed `.rwptset` receipt.

## 4. Следующие gates

SC-5a2 — exact closure resolution в Host под Pilot authority, dependency ownership/retention, единый path для graph preview/graph bake/publish/custom recipe preview/PBR, reopen validation (включая physical height metadata through calls), допуск image dependencies с явными remapped pins и budgets. Контракт non-texture semantic exports и field inputs отдельно, без фиктивных output semantics. Native admission/Windows smoke перед UI capability.

SC-5a3 — CUSTOM NODES из exact published revision, typed dynamic ports, Insert as Linked Node, Open as Copy отдельно, undo/redo/clipboard/prune, selected revision indicator, безопасное Update Revision как отдельная операция, Create Composite from Selection после согласования полей входа/выхода. Никаких неподдерживаемых операторов в runtime Registry. Common SVG Registry, CSS tokens, no new theme.

SC-5b — библиотека, реальные thumbnails, production lifecycle, stable output/instance IDs, GC только после reference checks. SC-6 — direct visual authoring, SC-7 — native/RT/4K qualification. Открытые задачи SC-0–4 не закрываются этим контрактом.

## 5. Приёмка

В чистом checkout выполнить `cargo test --locked -p rw_texture_engine --test composite`. Набор из 8 интеграционных тестов: exact record/interface, repeated calls и root identity, nesting/pin change, invalid types/ranges/closure и unselected output, depth/call budget, независимый noise namespace, physical height metadata и expanded native node limit. Дополнительный host test проверяет optional declaration receipt. Эти Rust-тесты подготовлены, но не исполнялись в среде разработки RC290 (Cargo/rustc/MSVC отсутствуют). JS-тест проверяет receipt admission и отсутствие преждевременной UI capability; он не доказывает native execution.

# RW_KERNEL — CAD Face/Edge UID technical contract 1.0

Geometry and Snap constraints; no separate development roadmap. Future capabilities below are technical requirements, not current feature claims.

## 2. Обязательные инварианты

1. `ObjectRecord.id`, `OperationNode.id`, `Profile2D.profileUid`, `ProfileLoop.loopUid`, `ProfilePoint.pointUid`, `SemanticShape2D.shapeUid` — авторские source-UID. CAD UID формируется от постоянных UID владельца, операции/источника и *семантической роли*. Ни `triangle index`, `vertex index`, `mesh hash`, `frame ID`, `screen position`, ни номер шага tessellation не могут стать авторским UID.
2. Единицы — **мм, RH, Z-up**. Cylinder — вдоль **Z**. Аналитические линии, плоскости, цилиндрические поверхности, окружности, сегменты и допустимые `polygon` — локальные.
3. Один и тот же CAD feature сохраняет UID при изменении только размеров, глубины Extrude, числа сегментов и при перемещении/повороте instance. Если изменилась семантическая сущность или источник операции — необходим обоснованный rebind или новый UID.
4. Два экземпляра могут ссылаться на один source CAD UID, но `instance-qualified` identity обязана различать конкретное размещение. Parent TRS не изменяет source identity.
5. При сомнении — явный `UNRESOLVED_TOPOLOGY`/`UNRESOLVED_LINEAGE`; никогда не «подбирать ближайшую грань». Для импортированного mesh без авторской топологии статус unresolved допустим и не блокирует релиз.
6. CAD data — производный **topology sidecar evaluated geometry**. Текущий авторитет — Rust Document/Construction Graph; не создавать второй сериализуемый CAD-ID registry. После Save/Open source UIDs восстановлены из документа, sidecar может вычисляться повторно.
7. `GeometryEvaluator` публикует candidate delta с `revision` и `documentRevision`; mesh, `topology`, `operationOrigin`, `provenance`, `topologyExits` подтверждаются **единым ACK**. Устаревший ACK и transient preview не обновляют последнюю принятую топологию.
8. `ViewportGateway` валидирует *весь* delta до установки и хранит defensive copies; при `document.new`/удалении объекта очищает производные данные. Runtime WebGL/legacy mesh cache никогда не становится CAD authority.
9. Edge strokes `boundary/crease/non-manifold/silhouette` для отрисовки — **derived topology**, не CAD feature selection IDs.
10. Схемы DTO — версионированные. Изменение wire-формата требует миграции/capability negotiation; D3D12 ABI не изменяется ради CAD UID без отдельной причины.

## 3. Реально реализованная основа (R8-RC21…R8-RC26-HF1)

| Подсистема | Нынешнее покрытие | Граница |
|---|---|---|
| `semantic_topology.rs` | Box: 6 faces, 12 edges; Cylinder: side + 2 caps, 2 rim circles; authored scope/instance identity | Не mesh IDs; другие body types без доказанной topology остаются unresolved |
| `evaluation.rs` | `EvaluatedTopology` в `ViewMesh`/`MeshDelta`, `revision/documentRevision`, ACK-опубликованный sidecar | Временный preview не делает publish |
| `topology_provenance.rs` | `INITIAL / TRACKED / REPLACED_SOURCE / UNRESOLVED_LINEAGE`; `retained/newlyPublished/noLongerPublished`; exits | `noLongerPublished` не равно окончательное `RETIRED` из документа |
| `operation_origin.rs` | Authored OperationGraph trace: object/node/profile/loop/point/shape UIDs и dependencies | `ORIGIN_EVIDENCE_ONLY` не доказывает выходные Face/Edge UID |
| `extrude_topology.rs` | Доказуемый простой Profile2D→Extrude→Output: 2 caps, N боковых faces, 3N edges; literal/closed typed expressions; уникальные UID side по endpoint PointUID pair | Отверстия, процедурные shape samples, неприкреплённые external inputs и CSG не доказаны |
| `ViewportGateway` | Версионированная доставка CAD sidecar, fail-closed validation, lifetime и защита кеша | CAD Face/Edge picking и редакторский Snap ещё не используют эти UID |


## 4. Канонические роли и UID

**Box:** `face x-/x+/y-/y+/z-/z+`; 12 рёбер семантического пересечения осевых граней (`x.y±.z±`, `y.x±.z±`, `z.x±.y±`). **Cylinder:** `side`, `cap.z-`, `cap.z+`, `rim.z-`, `rim.z+`; seam tessellation — не CAD edge.

**Extrude N-угольника:** `cap.start`, `cap.end` (2 faces), `side.{endpoint PointUID pair}` (N faces), два rim на каждую исходную сторону и один longitudinal edge на каждую исходную точку (3N edges). Итого **4N+2 features**, не «4N+2 faces». Боковые UID различаются парой постоянных Point UID, нормализованной по порядку, так что циклический shift и reverse обхода не меняют идентичность. Обязательны уникальность всех `feature.uid`, валидность owner scope и соответствие канонически разрешённому контуру.

Параметрические координаты допустимы в доказанной области только если `expression::evaluate` возвращает конечный `Length` (мм), AST структурно валиден, входы явно разрешены и совпадают с результатом `profile2d::resolve`; семантически эквивалентные формулы без смены source Point UIDs не меняют CAD ID.

## 5. Формат доставки и подтверждения

Существующие схемы (не переименовывать без миграции):

- `topology.schema = "rw.kernel.topology/1"`; `status`, `bodyUid`, `constructionUid`, `instanceUid`, `features[]`; каждый `feature` содержит UID, instance qualification, `kind`, `role`, локальную `geometry`.
- `topology.provenance.schema = "rw.kernel.topology.lineage/1"`; статусы `INITIAL`, `TRACKED`, `REPLACED_SOURCE`, `UNRESOLVED_LINEAGE`, массивы `retained`, `newlyPublished`, `noLongerPublished`, `unresolvedPrevious`.
- `topology.operationOrigin.schema = "rw.kernel.operation-origin/1"`; `objectUid`, `outputNodeUid`, `nodes[]`, `profiles[]`, `status: ORIGIN_EVIDENCE_ONLY` для входного свидетельства без доказанного mapping выхода.
- Уровень batch: `topologyExits` для `NO_LONGER_PUBLISHED`; это событие **о публикации**, не tombstone авторского feature.

**Правило ACK:** `evaluate` вычисляет кандидата; `pending[revision]` содержит связанный asset + topology snapshot; успешное `acknowledge(revision)` атомарно сдвигает published baseline. Более новая pending-ревизия может быть ACK после предыдущей; более старая не может быть ACK **после подтверждения более новой**. Это важно для Rust-теста RC26-HF1.

### CAD-A: доказательство параметрических входов (RC28)

Для выражений Profile2D вида `{ "input": "port_..." }` допускается выпуск `RESOLVED` CAD IDs, **только если**:

1. В Construction Graph присутствует действительное соединение `PARAMETER_NODE.value → PROFILE2D_SOURCE.<typed dynamic port>`; у источника есть существующий объявленный `GraphParameter` UID.
2. Значение берётся из **того же авторского состояния** (effective graph parameter override/default), что передаётся в `OperationRegistry` при вычислении реального Profile2D; `GraphParameter.validate` и typed `Quantity::from_envelope` обязательны. Незакреплённый текстовый input, неизвестный источник, несоответствие типа/единиц → никакой `RESOLVED` топологии.
3. `operation_origin` содержит только доказанные входные `PARAMETER_NODE` вместе с единственной цепочкой Profile2D → Extrude → Output. Параметры не являются геометрическими модификаторами, но иной тип промежуточного узла лишает операцию права выдавать CAD IDs.
4. Итоговый авторский многоугольник обязан совпадать по UID и геометрии со `profile2d::resolve`. Пересчёт при другом допустимом значении обновляет аналитическую геометрию **без переименования авторских CAD UID**.
5. Изменение параметра остаётся Document-owned, сохраняется через Save/Open, `evaluate` не изменяет Document, `acknowledge` атомарно подтверждает mesh + topology. Два экземпляра получают разные instance-qualified refs при общих исходных ролях.

**Поддерживаемый subset RC28:** один ADD-контур из 3–32 авторских точек, прямая цепочка Profile2D → Extrude → Output и явные типизированные ParameterNode-связи; уже существовавшие закрытые выражения остаются поддержаны. **Отложено к оператору:** отверстия, семантические контуры со sampling-индексами, CSG и неоднозначные изменения топологии; для них `UNRESOLVED_TOPOLOGY` — нормальный результат, не дефект CAD-A.

**Проверки реализации:** Rust unit `cad_a_pinned_length_inputs_resolve_stable_extrude_ids_and_save_open` и `cad_a_origin_rejects_invalid_type_and_untrusted_input_wires`; source gate JS проверяет оба документа и Wry маршруты. Успех source gate не доказывает исполнение Rust тестов; для завершения CAD-A требуется реальный `cargo test -p rw_kernel --locked --lib` и `cargo check -p rw_kernel_max --locked` на Windows.

## 7. Матрица приёмки CAD-A/B/C

- [ ] Box dimensions, Cylinder radius/height и retessellation — UID не меняются; грани и рёбра уникальны.
- [ ] Extrude depth, cyclic/reverse contour, equivalent closed expressions — стабильные source/side UID без коллизий.
- [ ] Multi-instance и nested transform — shared authored refs, distinct instance qualification.
- [ ] ACK old/new ordering, failed batch, superseding revisions, `document.new`, hide/unhide, delete/Undo/Redo — нет stale CAD cache.
- [ ] Save/Open повторно выдаёт те же UID при сохранённых object/node/profile/point identities.
- [ ] Face/Edge picking в native viewport и Snap работают для `RESOLVED`, не работают скрыто для `UNRESOLVED`.
- [ ] На 1080p/4K/DPI, perspective/ortho и повёрнутых объектах нет расхождения visual edge и CAD selected feature.
- [ ] Windows Cargo unit+check, реальный Wry/DX12 запуск; отсутствие скрытого WebGL path.

Встроенные Rust unit tests остаются обязательными; Node source checks **не эквивалентны** Cargo compiler/runtime QA. Тесты, которым нужен ещё не реализованный UI/Boolean оператор, **не писать как «должны проходить сейчас»**.

## 8. BOOLEAN / CSG — отложенный инженерный контракт (НЕ реализация сегодня)

**Триггер:** появление канонического Boolean/CSG оператора с исполняемой геометрией, входными Topology UID и управляемыми typed commands. До появления этого оператора — оставить записанное здесь, не создавать «демо-булин» для формального закрытия CAD UID.

### 8.1. Источники и provenance

Оператор принимает упорядоченные ссылки на operand bodies (source Object/Body UID и node/instance scope), enum режима (union / intersection / difference), tolerance в мм и канонические версии input geometry. Его evaluator обязан различать:

- **Retained / modified**: доказанная прежняя семантическая поверхность продолжает существовать, даже если её boundary изменён; конкретная identity policy задаётся оператором и фиксируется тестом.
- **Generated**: новая поверхность, созданная в результате пересечения, должна иметь operation-owned UID, привязанный к Boolean Node UID, source provenance и семантической роли intersection. Нельзя основывать UID на порядке обхода triangle/cut samples.
- **Split**: одна исходная face порождает несколько выходных областей; связь `parent UID → child UIDs[]` доказана геометрическим/операторным trace, а не nearest-distance. Не выдавать одинаковый UID всем детям; политика primary continuation должна быть явной либо parent retired.
- **Merged**: несколько исходных faces дают одну выходную область; multi-source provenance `parents[] → result UID`, без ошибочного выбора «главного» источника по произвольному индексу.
- **Retired**: удаление авторского/результирующего feature доказано изменением операции; **не путать** с `NO_LONGER_PUBLISHED` из-за видимости или удаления scene mesh.
- **Unresolved**: tolerance degeneracy, совпадающие поверхности, zero-area split, self-intersection, неопределённая роль — выдавать явную диагностику, не ложный stable UID.

### 8.2. Нормативный интерфейс будущего оператора (проект, НЕ существующий API)

`BooleanOperationTopologyResult { operationUid, inputFeatureRefs[], outputFeatures[], lineageEdges[], diagnostics[], geometryRevision }`.
Каждая `lineageEdge`: `{ fromFeatureUid[], toFeatureUid[], relation: RETAINED|MODIFIED|GENERATED|SPLIT|MERGED|RETIRED|UNRESOLVED, evidence, operatorRevision }`. Для GENERATED `fromFeatureUid` может быть пустым, но **operationUid** обязателен. `evidence` — структурный операторный provenance/analytic intersection, не эвристика bbox/proximity. Это **проектное описание**, не утверждение о реализованном DTO.

**Ребиндинг редакторских ссылок:** (1) если UID retained — оставить; (2) однозначный доказанный remap — перевести ссылку атомарно через typed command; (3) one→many, many→one или ambiguous — пометить dangling/needs resolution, не выбрать случайный child; (4) сохранять lineage по document Undo/Redo, чтобы старое ребро не присвоилось новому объекту с тем же видимым положением.

### 8.3. Acceptance fixtures будущего Boolean

- Union двух частично пересекающихся Box; difference насквозь Box; intersection двух смещённых Box; непересекающиеся operands; касание без положительной площади; совпадающие coplanar faces.
- Повторные evaluate, изменение размера каждого operand, смена order, Undo/Redo, Save/Open, instance transforms, delete/restore, topology-affecting parameter edit.
- Проверки lineage по authored input IDs, наличие/отсутствие newly generated faces, детерминизм при одинаковых входах и tolerances, отсутствие collision и ложных remaps.
- Метрики: ограниченный рост lineage storage, прогнозируемое время Boolean evaluator, no mesh triangle-based identities.

Эти acceptance fixtures **добавляются вместе с реальным Boolean evaluator**, а не как блокирующие сегодняшнюю ветку.

## 9. Sweep / Revolve, отверстия и SemanticShape2D — отложенные условия

- **Sweep/Revolve**: произвести `source loop/edge/shape role → generated feature` mapping внутри собственных evaluator; при самопересечении/дегенерации — unresolved. Реализация проводится вместе с оператором, после его геометрического QA.
- **Profile2D holes/multi-loop**: разрешать CAD IDs только когда canonical region resolver сохраняет связь outer/hole boundary со **стабильными loop/point UIDs** и выдаёт доказанный mapping cap/side/rim. Boolean SUBTRACT внутри профиля не доказывает автоматически идентичность выходной грани.
- **SemanticShape2D**: исходный `shapeUid` и устойчивые роли `edge.start/end/...` допустимы; **тесселированные sample indices** не являются authored points. При отсутствии доказуемых ролей — `ORIGIN_EVIDENCE_ONLY`.
- **Bound expressions**: входы считаются pinned только с идентифицируемой версией набора значений/связей; переменная без фиксации и сверки с `profile2d::resolve` — unresolved.
- Версии контрактов для новых операторов — `CAD_UID_OPERATOR_<name>/1` рядом с реализацией оператора, не новый глобальный CAD UID master plan на каждый подпункт.

## 11. CAD-B: native CAD Face/Edge picking & Snap (RC29)

**Источник идентичности:** исключительно принятый `RW_KERNEL topology/1` со статусом `RESOLVED`. Face/Edge UID живут в sidecar; JS BVH используется только для проверки *видимого hit*, а индекс треугольника не выходит из picker в редактор.

**Режимы выбора:** `OBJECT`, `FACE`, `EDGE`. Для FACE ближайшее попадание в реальный evaluated mesh сопоставляется с аналитической плоскостью / цилиндрической поверхностью / конечным polygon. Для EDGE строится временная экранная аппроксимация **аналитического отрезка или окружности**; учитывается глубина существующего BVH, в том числе перекрытие другим объектом. Sampling окружности не влияет на CAD UID. Instance UID и object UID передаются раздельно.

**Видимость:** `visible:false` у любого родителя исключает CAD-попадание. Скрытая и удалённая топология, временный geometry preview, `UNRESOLVED_TOPOLOGY` и неустановленный native viewport — `fail closed`. Выбор CAD feature — временное UI-состояние, **не запись в Document** и не независимый scene authority. Устаревший UID удаляется из выбора при новом mesh/visibility/selection.

**Привязка:** аналитические сегменты предлагают `ENDPOINT`, `MIDPOINT`, `NEAREST`; окружности — `CENTER`, `QUADRANT`, `NEAREST`. Временно используемые экранные точки не превращаются в feature IDs. В RC29-HF1 **CAD SNAP включается независимо от Grid Snap**, действует при `Move (W)` и приближении **перемещаемого Pivot** к разрешённой точке (не курсора на стрелке gizmo). В поиске заранее исключаются выбранные объекты и кандидаты вне ограничений оси/плоскости; несоответствующая ближайшая точка не может блокировать другую подходящую. Если выбранный объект закрывает целевой CAD-элемент при движении, он не используется как окклюдер для snap-поиска. `ENDPOINT/CENTER/MIDPOINT/QUADRANT` получают приоритет над непрерывным `NEAREST`, если находятся в радиусе захвата. Разрешённая цель визуализируется контрастным маркером и `CAD SNAP · <TYPE> · CAPTURED` в viewport; без захвата виден `SEARCHING`. Непараллельная/невидимая/неразрешённая цель игнорируется. Direct FORM и canonical Undo не изменяются. Визуальные линии CAD отображаются через native depth-tested GPU overlay.

**Элементы UX:** временные `OBJ/FACE/EDGE/CAD SNAP` в верхней панели (не окончательный редизайн). Новая архитектура II3-TOOLBAR должна включить их в единую систему кнопок, состояния и shortcuts; не дублировать picker.

**Acceptance CAD-B:** два перекрывающихся Box, Cylinder (торцы/бок/окружности), Extrude polygon, вложенные и mirrored transformations, visibility, perspective/orthographic, DPI 100/150%, 1080p/4K, отмена preview, Delete/Undo/Redo, Save/Open, те же IDs после изменения размеров. Проверять реальные Windows visual GPU overlays и точность W+Snap; source tests недостаточны для визуального Gate.


## 12. Deferred CAD SNAP technical constraints

### 12.1. Переход от Pivot→Point к Snap From / Snap To

**Текущий baseline:** CAD SNAP действует при `W` как магнитное `Pivot → analytic Edge Point`. Он НЕ совмещает грани/торцы, не выбирает начальную опорную точку и не решает столкновения. CAD-C принимает только документированное Pivot→Point поведение и реальный Windows `CAPTURED`.

**Будущий II3-CAD-SNAP-TOOLS (один крупный пакет):**
1. Операция `Choose Source (Snap From)` принимает owner object/instance UID, `featureUid`, тип точки (`ENDPOINT`, `MIDPOINT`, `CENTER`, `QUADRANT`, `NEAREST`) и точные локальные координаты из принятого RW_KERNEL topology sidecar. Source marker и объект должны иметь ясную подсветку; source можно снять или сменить.
2. `Choose Target (Snap To)` предлагает preview-видимые, разрешённые, не принадлежащие перемещаемому набору targets. Интерактивные подсказки `FROM`, `TO`, `CAPTURED`, `OCCLUDED`, `UNRESOLVED`; candidate priority не должен бесконтрольно отдавать всё `NEAREST`.
3. Solver вычисляет **точный world delta из преобразованных локальных CAD координат**, с проверкой активной axis/plane restriction, parent world matrix и instance qualification. Граница работы — `snapshot → transient preview → one canonical commit / one Undo`.
4. Кандидаты выбираются в **экранном допуске** (например, 12–16 CSS pixels, масштабируется только корректной camera/DPI mapping); результат вычисляется **в пространстве мм** без округления к пикселю. Ортография, перспектива, зеркальные и неравномерные преобразования — обязательные тесты. Учет occlusion — по актуальной RW_KERNEL mesh + аналитическому depth, не треугольным идентификаторам.
5. Revisions и visibility: при отсутствии UID в принятой topology, смене документа, пересборке, скрытии или `UNRESOLVED_TOPOLOGY` операция отменяется без silent fallback на random mesh vertex.

### 12.2. Face-to-Face и контактное перемещение

- **Face-to-Face:** для Box planar face и Cylinder cap/circle подобрать source/target face UID, вычислить взаимную ориентацию, смещение и (в отдельном явно подтверждаемом шаге) нормальный offset/clearance. Обеспечить совпадение торцевых плоскостей без проникновения по выбранной оси; по умолчанию не менять вращение объекта неявно.
- **Move With Contact (отдельный, более поздний II3-MOVE-CONTACT):** ограничить движение первого столкновения; broad-phase bounding volume + геометрически достоверные narrow-phase и continuous/stepped collision checks RW_KERNEL. Возвращать collision normal, hit distance, object/feature provenance и clearance. Режим выключен по умолчанию, не вводится как замена CAD SNAP и **не блокирует** CAD UID baseline.
- При появлении Boolean учитывать спецификацию §8, но **не открывать заново CAD-A/B/C**. Доказуемые face/edge UID оператора являются обязанностью самого оператора.


Occlusion tolerance scales with local world-space pixel footprint; snapped coordinates and owner/feature UID remain exact. Verify front CENTER in perspective/ortho and rejection of occluded rear CENTER.

# 04 — SHARED ARTIST UX & SVG STANDARD 5.1

**История редакции 5.1:** при расхождении целевых требований действует нормативное дополнение в конце документа и новые контракты 09 (PCS) / 10 (Graph Workspace Foundation). Сведения о текущей реализации /0.3 и /3 остаются AS-IS; не считать новым wire или PASS.

**References:** RW Design Guide 1.4, Interaction Guide 0.6, Quiet Industrial Design 1.0, Node Registry/Browser 1.0 RC349, Unified Material Graph UX 2.0. These remain visual/interaction references, этот контракт унифицирует UX существующих двух редакторов, не заменяет их документы, окна или lifecycle.

## 1. Shell and common navigation

Keep existing three-column resizable shell and central Canvas/right Inspector. No redesign of layout, no extra hidden modal workspace, no permanent oversized toolbar. Material Graph left SCENE/NODES; Generator Graph left SOURCES/NODES (reuse existing browser where compatible; includes images, modules and explicitly supported source outputs, never a live pointer into another editor document). D17: Examples/Reference and Generator library browsing belong exclusively to the existing GENERATOR tab; graph palettes list insertable nodes and exact node sources only. No separate graph editor or example browser in Graph Editor. SCENE lists current resources and read-only SYSTEM sources; optional PROJECT LIBRARY route uses existing browser. All real scene materials/used resources/operators available on one Canvas; unused resources can be placed/revealed without duplicate. No Scene/Object/Material/Usages selectors; replace with Reveal Assigned, Highlight Consumers, Frame Selected, Find, Frame All. None changes semantic scope. Material and Generator editors reuse existing shared Canvas, node rendering, edge renderer, pointer controller, Inspector controls and browser chrome where compatible; no mandatory shared workspace implementation or new editor shell. Preserve Generator Graph / 2D / 3D as visual views of same source, not filters restricting authoring; pin Preview to output in right panel, full views explicit.

Browser: Compact (16px SVG+label), Detailed (26px+name+one sentence), Visual (30px+name or actual thumbnail for resource). Independent presentation preferences per tab, search by human label/category/alias/tags/examples, collapsible categories, favorites and recent, accessible keyboard navigation. No eager rendering thumbnails for all items. Only active capabilities insertable, planned items not default ordinary palette; Reference covers exact ops, no Expert gate required. One semantic SVG icon per operation shared by both editors, currentColor, 24x24 viewBox, 1.65 stroke round joins, no raster text label. Mask boolean icon shows set semantics; exact shape vs coverage visually distinct. Reuse existing SVG assets where accurate; no generic placeholder for all nodes. Icon-only actions with tooltip and accessible name. UI tokens from guide; семантическая палитра ниже — локальное дополнение Graph UX, не глобальный redesign. Quiet/engineering style, restrained status accent, text legibility at narrow widths and 100/125/150/200% DPI.

## 2. Gestures

Node type single-click select only, double-click or Enter create in visible canvas (near cursor/center, nonoverlapping deterministic position), drag places at drop coordinate. Resource card single select, double-click reveal existing scene node (if graph browser), drag place/reposition without duplicating resource; library definition/existing source open in owning editor via explicit Open command or double click outside Canvas placement context per Interaction 0.6. Never perform both open and insert for same gesture. Import file/library selection are genuine resource operations, not ordinary operator creation. No Open Action, Create Dialog, Choose Material Reference, or dropdown for frequent actions. Right Inspector follows selected actual node/edge; browsing palette doesn't reset selection. Operator insert immediately allowed before inputs chosen; selected result editable at right. Pinned preview unaffected by selection until unpin.

PointerEvent state machine shared per Interaction 0.6: ARMED threshold 7 CSS px, ghost pointer-events none; exact transformed coordinates once; revalidate drop target/source revision. Escape/RMB/blur/pointercancel/outside = 0 writes, suppress accidental click after drag. Canvas pan/zoom, multi-select/marquee, Delete with explicit resource delete intent, duplicate selection remap and clipboard, wire disconnect/replace/insert. One gesture one transaction including placement. Undo restores position and content. Port highlight from native-compatible policy and exact context, not raw type equality. Auto insert on wire only if unique compatible input/output and one atomic candidate preserves old wire on failure. Hover previews no dirty state.

## 3. Material and Generator nodes

System Material: outputs only, lock mark. Scene Material: independent in/out modes; one SVG button per side (17×17px control, 13×13px SVG) in title row, state glyph changes on click, current/next tooltip. Generator: same output toggle, actual bundle if meaningful, auxiliary Mask/Height/AO always accessible. No enormous SPLIT/BUNDLE segmented bars. Port mode is presentation only, connected ports remain visible when hidden by mode; stable port IDs, no disconnect and no compute. Material with Bundle connected plus one individual override shows both. Right Inspector displays effective origin Local/Bundle/Override/Linked, actual properties. No repeated dropdown to choose source; direct wires + reveal source. Edge Inspector shows conversion Y/R/G/B/A compact controls, exact valid channels; explicit mapping/units only where needed. Distinguish implicit semantic conversion vs explicit engineering operation (visible subtle glyph/tooltip, no extra nodes).

## 3.1. Semantic colors (Block I)

Общие semantic tokens (предлагаемые цвета из S2, перенести выборочно и проверить на реальном фоне):

| Kind | Hex |
|---|---|
| Color | `#91AF83` |
| Value | `#B8A17D` |
| Mask | `#A9B4B1` |
| Coordinates | `#809EB4` |
| Shape | `#B39ABB` |
| Height | `#C18E76` |
| Normal | `#8C9AC8` |
| Vector / Data | `#83ADA5` |
| Material Bundle | `#D0BB8E` |
| Resource | `#92999E` |
| Unknown | `#777D83` |

Distance, Integer, Boolean, Instances/Region имеют distinct semantic tokens по мере квалификации; не приравнивать к scalar для вычисления. Цвет определяется descriptor, не сырым transport type или category. Direct identity — однотонный wire; qualified conversion — градиент source→target; pending/unknown — neutral dashed, с текстовой причиной; unsupported не подсвечивается допустимым. Drag wire сохраняет source color, hover меняет толщину, target highlight не перекрашивает port. Tooltip/label/marker shape дают различие независимо от цветов. SVG gradient IDs стабильны в Canvas, удаляются при unlink; перемещение обновляет геометрию, не policy. Никакого хранения цвета в authoring или compute hash. Проверка contrast/DPI на действующих двух Canvas, не только DOM fixture.

## 4. Groups and large graphs (III)

Group = presentation record with stable ID/name/color restrained/members/local positions and collapse state. Initial nonoverlapping membership; nested groups only if deterministic, test acyclic tree. Group created from selection; Ungroup retains all nodes and links; group move moves members as one gesture. Collapse in place retains every external input/output via proxy ports referencing exact real endpoints, not copy edges or executable node. Expand restores positions. Boundary port fanout preserved; connect to proxy only if maps to one exact real port, otherwise expand/show target. Hide/Show affects presentation; visible wires to hidden nodes get reveal affordance. Delete group frame distinct from deleting contents; explicit operation for latter. Grouping is not Master Material extraction or semantic Module. Frames/comments/reroutes pure visual; don't change semantic hash. Search finds hidden/collapsed nodes and can reveal; selection/navigation no material recompute. Arrange Selected topological flow respects groups and existing layout, user requested only; no automatic reposition on every edit. Minimap, zoom LOD and virtualization for large scenes; preview only selected/pinned/visible budget. 100 materials not 100 GPU contexts. Maintain layout and scroll state independent of compute. Persist presentation in document; view preferences (card mode/search) local UI config. No content changes on collapse/hide.

## 5. Inspector and preview

Property sections Primary, Advanced (not hidden for exact reference tools), units and live values, linked indicator, reset, expose, diagnostics. No duplicated central dialog. Preview actual evaluated output with meaningful semantic visualization; Mask grayscale, Normal decoded preview, Height labeled mm range, Shape coverage preview, Color working-space→display; distinguish diagnostic rendering from raw data. Pin output; before/after optional; transient drag uses same latest-state scheduler, cancellation and one history commit. Failed preview retains last correct image with explicit stale state. Explain missing inputs in natural language. No forced evaluation when search/card toggles, selection changes except requested preview, or moving frames. Lazy preview thumbnail generation bounded by cache. Right panel geometry not expanded into center. Native render target ownership unchanged. Никаких изменений основного app.js, Viewer/lighting/geometry lifecycle ради общего Inspector; переиспользование только в двух существующих редакторах.

## 6. Acceptance

Both workspaces exercise same gestures, compact toggles, SVG, search/view modes, no everyday dropdown, no source selection by memory. Drag resources by exact identity; no duplicate, no modal; wire editing compatible and atomic; Escape/outside 0 changes; saved layout including collapsed group, boundary links, show/reveal, no recompute; 10/50/100 material stress; DPI/narrow panels, keyboard focus, no layout overflow; actual Windows/Wry interaction and native output, not only mocked DOM. Design exceptions recorded; user-confirmed current RC353 unified field retained in target.

**Граница обновления палитры (5.0):** общая семантика применяется ко всей итоговой палитре. Старые authoring nodes/IDs не сохраняются ради совместимости; математические kernels и действующая инфраструктура исполнения остаются. Новые профессиональные генераторы и полное учебное покрытие обязательны в III (05).

## Master Plan 5.1 — нормативное дополнение

I-A precedes PCS. 10 defines same click-select/double-click-create/Enter/drag, exact source opening in owning editor, vertical subgroup stack vs leaf grids, shared neutral UI, automatic thumbnail read-through; actual Windows/DPI acceptance U01–U08. 09 adds hidden-by-default Uniform ports, link/fx Inspector, internal/public. Existing presentation no compute changes. In conflict 10/09 take precedence for new UX.

## Master Plan 5.3 — действующее уточнение

RC358 baseline user-confirmed; retain unified gestures/vertical sections/automatic previews. Native property capability drives future rows; no active unsupported control. Residual UI audit U01–U08 before I-B; shared Canvas not math/storage authority. See [Master Plan](../../architecture/MASTER_PLAN.md), [current contract index](../../current/CONTRACT_INDEX.md), [acceptance matrix](../../registers/ACCEPTANCE_MATRIX.json). 5.3 supersedes roadmap conflicts; AS-IS statements retain original provenance.

## Master Plan 5.3 / D17 — Compact PCS Inspector (нормативный UI-контракт)

**Основание:** пользовательские screenshots DEV_12 (Radial Array, 433×1688) и рабочего 2D Editor (Outline, 327×728); аудит точных исходников DEV_12 `0.7.0-dev.17/R8-RC358-S100_12`. Это проектирование, не новая реализация и не Windows UI proof.

### 1. Фактический аудит (AS-IS)

| Источник | Наблюдение и действие |
|---|---|
| `ui/texture_graph/workspace.js` → `drawPcsInspector`, `pcsValueField` | Для каждого PCS input генерируются section с техническим ID, `Effective: ...`, поле `Retained local`, Restore default, raw `JSON.stringify(c.source)`, Disconnect, Make local, Expose, Bind select, Expression input и Apply expression. Непосредственная причина стены полей. Заменить этот renderer, а не просто уменьшить шрифт. |
| `ui/texture_graph/pcs_editor.js` → `pcsExpression`, `admitEditorView`, `proposePcsEdit` | Уже есть text→AST projection, native editorView, revision fence/receipt. Сохранить ownership и переиспользовать их через штатный adapter; расширить точное текстовое представление refs вместо raw JSON. |
| `ui/profile_editor_2d.js` → `makeShapeFieldCell`, `makePairFields`, `createShapeRows`, `makeCoordinateField` | Компактные inline value/expression fields, общий link SVG, парная сетка, U/V в одной строке, human labels; Enter/Esc и естественный focus. Брать layout/gesture, не `parseShapeFieldText`, `validatePreview`, `commit`, `resolveShapeProperties` или Construction model. |
| `ui/profile_editor_2d.js` → `openShapeBind`, `openShapeDetailedBind`; `ui/twved_quick_picker.js`, `ui/semantic_shape_quick_bind.js`, `ui/semantic_shape_detailed_bind.js` | Контекстный Quick Bind около anchor, выбор/Unbind/More, outside-dismiss; применять нейтральный popover pattern с native PCS capabilities и командами. Не импортировать domain-bound picker как готовый PCS resolver. |
| `ui/styles/20-profile-workspace.css` | `.rw-profile-coordinate` 21px, `.is-expression`, `.rw-visual-coordinate-cell` flex/min-width:0, `.rw-visual-bind-coordinate` 17×21px, SVG 14px. Проверенный исходный визуальный паттерн, не новые обязательные фиксированные DPI размеры. |
| `ui/styles/30-preconstruction.css` | `.rw-p45-figure`, `.rw-p45-figure-body`, `.rw-p45-pair-row` grid `repeat(2,minmax(0,1fr))` gap 5px, `.rw-p45-pair-field`, `.rw-p45-field-label`, `.rw-p45-icon-button` 24px/15px SVG. Эти правила также находятся в сгенерированном `ui/shell.css`; править canonical source и штатно обновлять bundle, не поздний CSS override. |
| `ui/toolbar_icons.js`, `ui/tokens.css`, `ui/graph_ui/native_edit_receipt.js` | Общие SVG/цвета/контраст и stale-edit fences. Новая presentation-компонента нейтральна, без импорта двух доменов. |

### 2. Целевой layout

Одна карточка выбранной ноды (не карточка на каждый порт). Название/иконка, сворачиваемые семантические группы, компактный ряд label + field + link. Единица рядом с числом или в заголовке; vector X/Y (для 3D X/Y/Z), RGB/A — компактные подячейки с собственным source affordance при component mode. Скаляры pair grid, если хватает ширины, иначе одна колонка без horizontal scroll. Важные параметры видны, редкие структурные настройки в Advanced; enum/Boolean/color имеют собственный компактный control, не JSON. Existing NODE PROPERTIES / PARAMETERS / OUTPUT tabs сохраняются.

Пример целевого Radial Array (значения из screenshot, концепция, не скриншот):

```text
RADIAL ARRAY                  [collapse]
Count          8           [link]
Center      X  0     Y  0       mm
Pitch circle   pcd         [link] mm
Source pivot X 0     Y  0       mm
Start angle    =phase+180deg/count [fx]
Sweep          360         [link] °
▸ Advanced
```

Поля с привязкой отображают понятное имя источника (или `Node · Port` при edge), поля выражения — читаемую исходную формулу/читаемый AST projection, не AST JSON. Effective значение доступно при hover/focus и в открытых details (например `37.5°`), для edge можно показывать effective в поле и origin в tooltip. Не требуется дублировать значение на отдельной постоянной строке. Полная формула и human names не теряются при визуальном сокращении. Если точное имя не уникально, picker показывает путь/ID в details; сохраняются только stable refs. `180deg` здесь поясняет размерность, фактический формат задаётся существующим grammar/formatter (не новое wire требование).

### 3. Поведение одного поля

| Состояние | Внешний вид и обычное действие | Дополнительные действия (link/контекст) |
|---|---|---|
| Local / Default | Число, единица, обычный ввод; `=` начинает persistent formula; арифметика без `=` — one-shot по PCS 09 | Bind, Expression, Expose, Show Input Port, Restore default если применимо |
| Bound | Human parameter label, нейтральный linked glyph; effective в tooltip/details | Reveal parameter, Change source, Disconnect · restore local, Make local from current, редактирование retained local в details |
| Connected | Effective readout и link glyph, source `Node · Port` в tooltip; actual wire остаётся видимым | Reveal source, Replace/Disconnect, Make local from current, retained local/default details |
| Expression | Inline `=...`, существующий restrained expression accent | Редактирование формулы, references picker, current value, Disconnect, Make local from current, retained local details |
| Components | Каждая компонента имеет собственную строку/ячейку, indicator и effective/source | Отключение компоненты отдельно; whole/component переключение одной атомарной командой, конфликт не маскируется |
| Error/pending | Inline concise diagnostic, last valid preview с явным stale state | Детали/точный endpoint по запросу; не подменять active source local и не перезаписывать граф |

Quick Bind — anchored menu/picker по одной иконке (SVG `bind`), keyboard accessible, закрывается Escape/outside без writes. Команды отображаются только если поддержаны native descriptor/context. Формула inline, Enter/change подтверждает одну команду, Escape отменяет buffer; при ошибке сохранить предыдущий graph и понятную причину. Не применять ввод числа поверх Bind/Edge как неявное отключение; user выбирает действие явно. `Restore default` относится к local, `Disconnect` восстанавливает прежний local/default, `Make Local From Current` копирует валидное effective и снимает связь — три разных операции. Expose использует явный internal/public и точный ID. Read-only/system/unsupported не делают вид, что редактирование доступно. PARAMETER tab — компактные internal/public группы и interface details; port visibility по 09 hidden by default, connected always visible; Show Input Port не вычислительная операция.

### 4. Реализация и квалификация

Общий neutral row/field renderer и popup chrome в существующем `ui/graph_ui/` (имена файлов уточнить при реализации), доменные adapters Generator/Material подают native descriptor/editorView/commands; никаких JS computations, duplicate store/history/host, отдельной palette или глобального изменения 2D Editor. Не переносить доменные CSS namespaces дословно: извлечь только нейтральный визуальный паттерн, минимальный scoped CSS, существующие tokens; проверить bundle parity. Размеры/spacing исходных 2D полей — референс, окончательные проверяются на 327 и 433 CSS px и штатных DPI 100/125/150/200%. Не уменьшать интерактивные targets ради плотности. По умолчанию шесть свойств Radial Array должны читаться без длинного вертикального списка команд; на 433px целевой footprint primary content ≤ 350 CSS px (без общего header/preview, без раскрытых details), подлежит проверке и адаптации под DPI; никакого raw AST/JSON и повторяющихся полноширинных действий. При сравнении использовать один и тот же набор параметров и actual Windows screenshots. Цель по высоте — инженерное предложение для проверки, не измеренный результат.

Обязательный сценарий: обычный New Graph → insert Circle/Rectangle/Radial Array (не специальный пример) → Local, Bind, Edge, Expression, Components, reveal, disconnect/make-local, Undo/Redo → actual output; тот же renderer/semantics в Material. Неверная формула, stale response, cycle, scope switch, Escape/outside не меняют данные. Save/Open и exact source identity сохраняются. Не закрывать P/U до выполнения; 2D Editor regression и existing Preview/Renderer/Pilot unchanged. См. [09 PCS](09_PARAMETER_CONTROL_AND_RELATIONSHIPS_1_0_RU.md), [05 Generator Library](05_GENERATOR_LIBRARY_AND_EXAMPLES_CONTRACT_RU.md), [Master Plan](../../architecture/MASTER_PLAN.md).

## D18 — RW_UI_design

[Общий стандарт UI](../../standards/RW_UI_design.md) обязателен для всех рабочих пространств. Полный Material Editor UI refresh — exit gate I-B. Цветовая тема только из `ui/tokens.css`.

# RW_UI_design — стандарт верстки и UI 1.0 (RU)

**Статус:** обязательный стандарт RW_KERNEL_MAX, D18 в Master Plan 5.3. **Область:** все существующие и новые UI-модули, особенно Generator, Graph Editor, Material Editor и общие компоненты. Не меняет семантику математики, GPU, Pilot или формат данных. Действует вместе с D16/D17 и [04 Shared Workspace UX](../contracts/artist_graph/04_SHARED_WORKSPACE_UX_AND_SVG_RU.md).

## 1. Принцип

Quiet Industrial: работа художника (модель, материал, граф) — главный визуальный объект, UI — инструмент. Плотный, спокойный, читаемый инженерный интерфейс, а не панель диагностики. Используем действующий 2D Editor как эталон визуального языка: `makeShapeFieldCell`, `makePairFields`, `createShapeRows`, Quick Bind, компактные grid-строки. Из Construction заимствуем паттерны представления, а не владение графом или вычисления. Образец RW Quiet Industrial для RW_COMPONENT не является источником HEX для RW_KERNEL_MAX.

## 2. Единая палитра и токены

**Единственный источник цветовой темы RW_KERNEL_MAX — `ui/tokens.css`.** В новом/обновляемом UI chrome использовать `var(--rw-...)`, SVG `currentColor`, существующие semantic aliases. Не вводить локальные HEX/RGB/HSL, fallback цвета или собственную тему в компонентах. Следующие значения — снимок текущей палитры для аудита, не второй runtime registry; при изменении темы авторитетен файл токенов.

| Токен | Текущее значение | Роль |
|---|---|---|
| `--rw-bg` | `#141516` | shell, поля, фон |
| `--rw-panel` | `#1c1d1f` | панели |
| `--rw-raised` | `#252629` | заголовки и приподнятые зоны |
| `--rw-hover` | `#303135` | hover |
| `--rw-selected` | `#383136` | выбранный элемент |
| `--rw-line` | `#34363a` | границы/разделители |
| `--rw-text` | `#e0e1e2` | основной текст |
| `--rw-dim` | `#a7a9ae` | вторичный текст |
| `--rw-low` | `#85888d` | второстепенные сведения |
| `--rw-active` | `#a64e3d` | активная операция/маркер |
| `--rw-active-hi` | `#c66b53` | активная связь/выделение |
| `--rw-focus` | `#e0a18b` | клавиатурный фокус |
| `--rw-error` | `#d98578` | ошибка |
| `--rw-ui-scale` | `1` | существующая политика масштаба |

Шрифт Segoe UI, Arial, sans-serif; базовый 12px в tokens.css; плотные подписи 10–12px, не уменьшать ради укладки длинного текста. Углы прямые (`border-radius:0` уже обеспечен базой). Никаких glow, градиентов chrome, больших теней, декоративных плашек или ярких синих active-состояний. Границы разделяют смысловые зоны, idle icon buttons без постоянной рамки. Цвет не единственный носитель статуса: текст/иконка/форма + цвет. Для новых семантических ролей сначала согласовать токен в общей палитре; не вводить собственные оттенки. Исключения: реальные материалы, image swatch/preview, оси XYZ, типизированные порты и физические данные — не chrome; сохранить их утверждённую семантику и контраст. Не переводить данные цвета материала в тему UI.

## 3. Верстка

- Использовать существующий shell, dock, panes, workspace registry; не создавать второй Host, навигацию, историю, редактор или независимый stylesheet темы.
- Компактная строка свойства: читаемая подпись, одно поле/группа полей, единица, маленькая SVG-команда. Базовый ориентир из 2D Editor 21–23 CSS px для плотных полей; не фиксировать высоту текста, если нужна переносимость. Группировка X/Y/Z, RGB/RGBA и пар размеров, min-width:0, grid/flex; длинный label переносится, value не обрезается без доступного полного текста. Панели не расширяют окно, вертикальный scroll внутри панели.
- Primary properties сверху, Advanced и вторичная метаинформация по запросу. Контекстные действия только у выбранного свойства или объекта. Не повторять полные пояснения, команды и разделители на каждой строке. Состояния loading/disabled/error различимы, disabled никогда не изображает готовую возможность. Не скрывать критическую ошибку в свёрнутом меню.
- Основные действия понятны без hover; у icon-only button title и aria-label, клавиатурный focus из токена, доступность Tab/Enter/Space/Escape. Меню/раскрытие не запускает вычисление. Escape закрывает контекст и возвращает фокус, не изменяет граф; не перехватывать глобальные shortcuts вне собственного контекста. Не использовать цвет в качестве единственного обозначения связи.
- Действующие `ui/styles/*.css` — source, `ui/shell.css` — generated. Редактировать source-модули, генерировать `node scripts/build_stylesheet.mjs --write`; проверять parity. Существующие `ui/graph_ui/dom.js`, `property_controls.js`, toolbar SVG и нейтральные компоненты переиспользовать; новые классы scoped, без глобального изменения Construction/viewport.

## 4. PCS и Inspector

Один обычный параметр — одно основное поле. Local: редактируемое значение; Bind: имя параметра, связанная иконка; Connect: эффективное значение + значок связи; Expression: читаемая формула, не JSON/AST. Component: сгруппированное представление, отдельные X/Y/Z или R/G/B/A при наличии типизированной поддержки. Effective, Source, Retained Local, Restore Default, Disconnect, Make Local, Expose, Bind и Expression actions — в контекстной области, не постоянный набор кнопок. Формула редактируется inline или в раскрытом поле; Enter подтверждает через Rust, Escape отменяет ввод. Не заменять выражение с alias/ref на другое без явного подтверждения. Единицы берутся из native descriptor, не из догадок по имени. Человеческие имена из общего реестра. Вычисления и admission только native по D16; UI не преобразует зависимости в готовые числа, не создаёт вторую историю. Retained Local остаётся в авторских данных, даже если не виден. Валидация и ошибки из нативного receipt; stale result не применяется.

## 5. Рабочие пространства

D17: каталог всех Examples/Reference — существующая вкладка GENERATOR; в Graph Editor только вставляемые ноды, рабочий Canvas/Inspector/Outputs/Parameters. Не добавлять DEV/QA каталогов, кнопок или диагностических режимов в рабочий интерфейс. Material Editor полностью следует этому стандарту: все его рабочие пространства, а не только PCS Inspector. Сохранить штатные операции, preview, exact revision, storage/authoring/session boundaries и lifecycle. Publish только готовая модель через Pilot.

## 6. Обязательный Material Editor UI refresh (I-B)

Проверить и привести к стандарту весь существующий Material Editor: shell/toolbar/tabs/detached window, Parameters и material properties, Material Graph/Canvas/palette/Inspector, Generator/Library/Examples/catalog/thumbnail/preview, Texture Browser/Image Tools/texture binding/mapping, ресурсные picker/dialogs, output/preview controls/status/empty/error states. Инвентаризация по `ui/material_editor/`, `ui/material_properties.js`, `ui/material_composition.js`, `ui/texture_graph/`, `ui/material_window/`, `ui/styles/`; сохранить существующие команды, tab roles, binding и preview transport. Сначала общие визуальные примитивы, затем миграция обоих редакторов и всей оставшейся поверхности. Не косметическая перекраска, не перенос оптических функций II в I-B. Открытые функции могут оставаться честно disabled до соответствующего блока.

## 7. Приёмка

- Source gate: стандарт присутствует в `doc/standards`, связан с Master Plan и contract index; все новые chrome-стили используют палитру токенов; CSS parity; source/behavior tests контекстных контролов, history/receipt, keyboard/disabled/error states. Проверять отсутствие raw JSON в нормальном UI и DEV-пунктов, единственность библиотеки.
- Windows gate: реальные screenshots всех вкладок и типовых диалогов, узкая/обычная/широкая панель, DPI 100/125/150%, keyboard, читаемость, отсутствие горизонтального clipping, локальных цветовых схем, layout shifts, ошибок при переключении/закрытии. Проверить реальные значения/материалы/preview, не только static mock. Сравнить Before/After по текущему 2D Editor, дать пользователю оценить плотность и удобство.
- I-B нельзя считать закрытым до полного refresh Material Editor, единого PCS authoring и выполнения применимых A/P/U/E/R gates. Никаких новых PASS только по документу или скриншоту концепта. Последующие блоки обязаны использовать RW_UI_design для новых и изменяемых поверхностей.

## Связанный стандарт D19

Для карточек авторских нод и типизированных Node Preview обязателен [RW_NODE_design](RW_NODE_design.md). Настоящий preview отображает данные, а не тему; shared components и `ui/tokens.css` остаются обязательными.


## D22 — Material authoring refinement

D22 (Master Plan 5.4): [RW_PBR Surface & Material Graph](RW_PBR_SURFACE_AND_MATERIAL_GRAPH_1_0_RU.md) defines Material taxonomy and List / Detailed List / Visual Operators (Grid), shared bidirectional connections, no invented capability. Existing tokens and full D18 refresh remain mandatory.


## D24 — единое окно 3D Preview Material Editor (обязательная цель, реализация открыта)

Во всех применимых рабочих пространствах Material Editor стандартное положение 3D Preview — **верх правой колонки**, ниже — Inspector/свойства. Панель сворачивается до заголовка; может отделяться в штатное дочернее окно и возвращаться в исходную позицию. Единый chrome и controls (форма образца, физический размер, камера, освещение, фон), единый lifecycle, существующие native preview/UMP adapters; не несколько конкурирующих renderer sessions. Переход docked/collapsed/detached/reattached не меняет authored material/graph и не сбрасывает выбранный источник. При скрытии/закрытии — cancel/suspend и защита от stale frames, корректные focus/resize/DPI. Отдельное 2D поле/изображение остаётся отдельным просмотром. Использовать текущие токены и shared controls. Не путать D18 shared layer R27 с полным refresh: проверить все рабочие пространства, dialogs и toolbar, narrow/wide и DPI 100/125/150/200. Реализация II.5 до III; визуальная приёмка с полным корпусом примеров (D23).


### D24 — Material Graph input/output layout (уточнение владельца)

Левая колонка: вкладка Resources («Ресурсы»), системные Materials / Textures / Generators с общим поиском и группировкой, точным source/revision, thumbnail и прямой вставкой/использованием в графе. Центральная область: граф и его node palette/context actions. Правая колонка: единый сворачиваемый/отделяемый 3D Preview сверху; ниже tabs Parameters («Параметры», текущий Inspector) / Scene («Сцена», перенесённый из левой колонки список используемых в сцене ресурсов/экземпляров). Не требуется переходить в отдельную библиотеку для обычного использования системных ресурсов. Точный pin и явное создание экземпляра/копии, без скрытых клонирований; сохранять selection, scroll и source context при смене вкладки. Input → Graph → Output. Без нового renderer/store. Обязательная реализация II.5 до III, acceptance U02/U07.

## D25 — Diagnostic / Material–Geometry

В существующей правой колонке основного приложения Diagnostic добавить компактную группу Material / Geometry MG01: запуск изолированной модели, Reset/baseline, выбор specimen/primitive/pixel и AOV, параметры варианта, legend и численный readout, native logs, copy/export QA evidence. Не создавать альтернативное приложение и не использовать production Material palette как тестовый интерфейс. CPU/GPU scope и unsupported status должны быть явными. Визуальные режимы, когда реализованы, используют существующий native renderer и не редактируют пользовательский документ. S109_34 реализует только CPU model/readout и copy; MG01R hardware smoke отдельно; AOV и реальный managed viewport остаются открыты. D24 не отменяется.

### D25 — RW RELAY / S110_34

RELAY /1 — шестая штатная форма общего native Material Preview, средняя плотность 16 896 треугольников. Не новый renderer. Существующий Diagnostic MG01 остаётся отдельной инженерной моделью; реальная GPU AOV визуализация и выбор плотности в Diagnostic — дальнейшая интеграция D25. D24 layout/lifecycle неизменны.

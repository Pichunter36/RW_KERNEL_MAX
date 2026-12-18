# RW_KERNEL_MAX — Render Viewer Module Boundary 0.1

Статус: **архитектурный контракт**. Дата 2026-11-23. Поставка S20F75.

## 1. Правило владения

Render Viewer — **самостоятельный инструмент**, а не HTML-секция 3D viewport. Он владеет только своим вторичным системным окном, SVG/UI, историей изображений, clipboard/export и своими настройками. **Не владеет RW Document, RW08, DXR/NRD, очередью GPU, рендер-сценой, расписанием кадров или материалами**. В будущем пользовательские операции могут менять режим рендера только через выделенный главный API, не напрямую через модуль Viewer.

## 2. Изоляция исходников

| Владелец | Директория | Содержание |
|---|---|---|
| Rust native | `src-tauri/src/render_viewer/` | `window.rs` — жизненный цикл и geometry; `screenshot.rs` — видимый SDR screenshot; `snapshots.rs` — PNG-репозиторий; `mod.rs` — публичная поверхность |
| Viewer UI | `ui/render_viewer/` | `main.js`, `viewer.css`, `codec.js`, `icons.js`, `launcher.js`, `viewport_bridge.js` |
| Viewer entrypoint | `ui/render-viewer.html` | Только статический URL native-окна; компактный toolbar/canvas/history/inspector |
| Main Rust integration | `src-tauri/src/main.rs` | `mod render_viewer`, строго зарегистрированные команды, lifecycle forwarding; **никакой бизнес-логики Viewer** |
| Main UI integration | `ui/app.js` | одна кнопка `launcher` и одна регистрация `viewport_bridge`; не импортирует хранилище/скриншотные функции |
| Shared theme | `ui/tokens.css` | Использовать существующие переменные, не копировать глобальные стили приложения |

Модуль `render_viewer` может зависеть от Tauri/serde/std и передаваемых снимков, **но main app, Document и GPU runtime не могут зависеть от его внутреннего состояния**. Общий `ui/toolbar_icons.js` содержит только иконку запуска окна; остальные иконки Viewer принадлежат `ui/render_viewer/icons.js`.

## 3. Контракт снимка

`VISIBLE_VIEWPORT_SDR_NOT_GPU_HDR` — снэпшот *видимой* клиентской области 3D viewport, полученной с экрана Windows GDI после временного скрытия Viewer. Это SDR PNG **для быстрого визуального сравнения**, не linear HDR, не гарантированный render-only, не GPU readback, не пригоден как количественный RT reference.

Ограничения: если другое окно перекрывает viewport, результат может содержать перекрытие; для надёжного захвата экран должен быть видим. В составе могут быть CAD overlays. Нельзя заявлять SPP/FPS по изображению без метаданных рендерера. Путь HDR GPU-fenced capture **отдельно проектируется** для VIEW-0B2; существующая PFC-2D ROI-диагностика не должна присоединяться к Viewer напрямую через `app.js`.

`IMPORTED_SDR` — PNG/JPEG/WebP, конвертированный Viewer в PNG. Источник снимка фиксируется в метаданных.

## 4. Хранилище и безопасность

- Каталог: системный `app_local_data_dir/render_viewer/captures`.
- Пара: `rv-<timestamp>-<counter>.png` и typed `rv-<...>.json`.
- Команды хранения доступны только окну `render-viewer`; viewport geometry устанавливает только `main`.
- Вызовы не принимают произвольные пути; ID ограничен, PNG проверяется на сигнатуру/IHDR/разрешение/ограничение размера.
- В списке выдаются максимум 128 последних кадров, в горизонтальной ленте одновременно загружается не более 24 миниатюр. Репозиторий на данном этапе не занимается автоматическим удалением файлов.
- Экспорт в `Pictures/RW_KERNEL_MAX`, без произвольного UI-controlled file path.
- Копирование PNG использует browser Clipboard API с обязательной проверкой ошибки, не заявлять успешное копирование до подтверждения браузером.

## 5. Защита от переписываний

Каждое новое изменение Render Viewer по умолчанию локализуется в этих каталогах. Новый Main→Viewer IPC — через одну публичную Rust-команду и минимальную адаптерную функцию `viewport_bridge.js` либо `launcher.js`. Никаких прямых импортов GPU/Document, второго render pass, дублирования снимков в постоянном состоянии главного редактора.

**Обязательная QA:** `view0a_native_window_source_qa.mjs`, `view0b_module_source_qa.mjs`, соответствующие JS-тесты, source identity / Tauri capabilities, чистый DEV-FAST. Hardware Windows/WebView2 проверка отделена от SOURCE QA.


## VIEW-0B1 / S20F76 уточнение Tauri IPC macro boundary

Команды `#[tauri::command]` нельзя реэкспортировать через `pub use` и передавать такие алиасы в `generate_handler!`: сопутствующие макросы создаются в исходном модуле. Для регистрации используется `render_viewer::window/screenshot/snapshots::<command>`, `pub(crate)` открывает подмодули только внутри данного Rust crate. Снимок GDI передаёт `HWND` в worker как `usize` и преобразует его обратно только внутри Win32 platform adapter, чтобы не захватывать raw pointer в `Send` closure. Регрессионный gate `view0b_rust_compile_boundary_s76_qa.mjs` обязателен.


## S20F77 — ESM/SVG UI boot invariant

Viewer `main.js` may import `viewerIcon` from its owned `icons.js` only; a mismatched named import fails the entire module before any icon or listener is initialized. Mandatory DEV/Full gate `view0b_ui_module_link_s77_qa.mjs` checks actual ESM exports and IDs of all HTML `data-icon`/`data-empty-icon` attributes; four regression tests include mutations recreating the S20F76 blank-toolbar defect. Native Windows viewer and GPU ownership unchanged. `WINDOWS-1` detached Viewport/Render Settings remains a separate module, not a feature embedded into Render Viewer.


## VIEW-0B2 / S20F79 — additive managed GPU SDR capture

- Новый native GPU SDR путь: presenter GPU source → fenced one-shot D3D12 READBACK → `RwViewerSdrCaptureV1` → Rust managed viewport narrow adapter → Render Viewer PNG store. Нет второго RT/Document/Window renderer.
- Ресурсы выделяются **только по Capture request**, а не на каждый GPU frame. Presenter-owned staging очищается после успешного чтения. Другие окна не могут изменить изображение.
- `GPU_VIEWPORT_SDR` и `VISIBLE_VIEWPORT_SDR_NOT_GPU_HDR` сохраняют разные provenance, оба являются SDR. GPU кадр может включать CAD overlays; не подписывать его как чистый beauty HDR.
- `render_viewer/screenshot.rs` не импортирует C++/GPU-типы; только вызывает ограниченный `rw_gpu_managed_viewport::capture_viewer_gpu_sdr`.
- В случае build/ABI mismatch и timeout — явная ошибка. Никаких silent fallbacks и захвата чужого окна.


## VIEW-0C / S20F81 — ownership delta

- `ui/render_viewer/compare.js` — единственный владелец SDR A/B canvas composition, MMB Pan, Wheel Zoom и синхронных viewport transforms. `main.js` управляет снимками и командами кнопок; никаких GPU зависимостей.
- `src-tauri/src/render_viewer/snapshots.rs` — владелец `rw_render_viewer_delete` (`viewer-only`, валидированный ID, app-local `.png` + `.json`) и typed `VIEWER_COMPARISON_SDR` PNG. `main.rs` содержит только Tauri command registry по месту определения макроса. Window Host и GPU Bridge неизменны.
- Wipe/Split/Blink/Overlay/Difference работают только с SDR PNG совпадающих размеров. Время/spp/scene-match без достоверных capture metadata не заявлять.


## S20F83 — VIEW-0D1 HDR инструментальная граница

Добавлены `src-tauri/src/render_viewer/hdr_roi.rs` (viewer-only app-local files/report validation) и `src-tauri/src/render_viewer/exr.rs` (чистый Float EXR writer), `ui/render_viewer/scopes.js` (SDR sampling/render histograms). Существующий управляемый PFC2D GPU ROI остаётся у `rw_gpu_editor_adapter::managed`; Render Viewer **только читает fenced raw** через narrow managed command, не содержит DXR scheduler/RT state. HDR 64/128/256 только Progressive; HDR full-frame deferred VIEW-0D2.


## S20F86 — additive native HDR BEAUTY bridge

Render Viewer сохраняет собственные Rust/JS UI, EXR/storage и команды Tauri. Единственный выход за границу — вызов `managed::capture_viewer_hdr_beauty`, исполняемый тем же GPU worker текущей RW08/DComp session. Capture-only GPU shader и fenced resource принадлежат GPU Engine, не переносятся в Viewer. Существующий `HDR RAW` сохраняет старый entrypoint/receipt; отсутствие нового DXIL не должно незаметно переключать BEAUTY на RAW. `scripts/stage_rt4_native_viewport.mjs` включает beauty DXIL в хешируемый native asset receipt.

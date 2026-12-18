# RW_RENDER_VIEWER / COMPARE 0.1 — technical contract

SDR A/B workspace uses `ui/render_viewer/compare.js`, `main.js` and native `src-tauri/src/render_viewer/snapshots.rs`. Design requirements below do not claim all HDR/diagnostic functions implemented. Current qualification in the single current report.

## 1. Продуктовая цель

Создать встроенную рабочую среду для художника и инженера, которая позволяет:

- Снять **render-only кадр** из Interactive или Progressive с сохранением точных настроек и временной метки.
- Сохранить обычный **скриншот окна/viewport с overlays** отдельной командой (не выдавать его за HDR-render capture).
- Просматривать HDR/SDR рендер в собственном окне/панели, в 1:1 и с масштабированием без незаметного ресемплинга.
- Сравнивать A/B двух реконструкторов, разных SPP, экспозиций или стадий разработки.
- Выявлять residual fireflies, temporal flicker, потери деталей, oversmoothing и ghosting при неизменной сцене.
- Сохранять историю тестов, экспортировать файлы и метаданные в воспроизводимом виде.

**Нефункциональное требование:** модуль не должен вызывать скрытую переработку исходного рендера, менять seed/SPP/NRD историю или тормозить viewport непрерывным GPU readback. Он — независимый потребитель согласованных кадров.

## 2. Режимы получения изображений

| Тип | Данные | Цветовое пространство / формат | Политика |
|---|---|---|---|
| Render Beauty SDR | Итог после tonemap/OCIO-like display transform, если есть | PNG RGBA8 sRGB | Быстрый A/B для художника |
| Render Beauty HDR | Linear scene-referred radiance **до** tone mapping | EXR half/float, linear; либо временный lossless FP16/32 для MVP | Измерения отражений и fireflies |
| Render stages | raw/current radiance, denoised, mean, guides/AOV, когда доступны | HDR/float/typed metadata | Только явно поддержанные source buffers; не обещать все AOV сразу |
| Viewport screenshot | Рендер + overlays/gizmos/рамки UI в выбранной области | PNG SDR | Не смешивать с физическим A/B render-only |
| Temporal series | Серия кадров при фиксированной сцене/камере | Последовательность HDR/SDR + JSON manifest | Вычисление flicker и variance; только по opt-in |

MVP разрешается выпустить с render-only SDR и явным техническим ограничением по HDR. Но для `0P3-F` полноценные **линейные HDR capture** и достоверные metadata обязательны, иначе невозможно надёжно отличить firefly от tone-mapping эффекта.

## 3. Основной UI/UX

Спокойная инженерная стилистика RW_KERNEL_MAX: нейтральные серые панели, тонкие разделители, компактные SVG-иконки, без постоянных цветовых декоративных элементов.

- Центральный **Viewer**: масштаб 1:1 / fit, pan, nearest-neighbor при инспекции пикселей, отображение clipping и overexposure.
- Боковая панель **Render History**: превью, имя, дата, режим, SPP, разрешение, время, HDR/SDR; pin A/B, замена/удаление/переименование записей.
- Панель **Compare**: side-by-side, draggable vertical/horizontal wipe, blink, opacity overlay, absolute/signed difference, false-color difference, threshold, синхронный zoom/pan.
- Нижняя панель **Scopes / Inspector**: histogram (RGB + luminance), waveform, pixel values (linear HDR и display sRGB), exposure EV, ROI statistics.
- Состояние сравнения **A/B должно переживать переключение кадра**, если файлы и metadata доступны; недоступные HDR операции блокируются с понятным объяснением.

### Матрица сравнения

| Контроль | MVP 0V1 | Analytics 0V2 |
|---|---:|---:|
| Pin snapshot A/B, same pixel registration | Да | Да |
| Side-by-side / wipe / blink / overlay | Да | Да |
| Difference absolute + false color | Да (SDR) | Да (HDR linear) |
| ROI rectangular | Да | Да |
| RGB / luminance histogram | Базовая SDR | Linear HDR + log exposure |
| Per-pixel inspector | SDR | HDR + SDR |
| Temporal flicker trace across series | Нет | Да |
| AOV / render elements compare | Позднее | По мере доступности |

## 4. Архитектура модулей

**Producer — RW_KERNEL_GPU:** D3D12 backend отдаёт чётко определённый источник кадра после завершения render/compose на том же device/queue. `COPY` в staging/readback resource по запросу, правильные resource barriers, row-pitch, формат, без GPU-stall на UI-потоке. Нельзя выдавать readback до соответствующего GPU fence.

**Coordinator — RW_KERNEL_MAX native host (Rust/Tauri):** управляет capture request, проверяет identity/epoch/size/format, координирует асинхронный readback и запись. На смене сцены/camera/renderer epoch не смешивает изображения в одном capture ticket. Все права на запись файлов — через native host.

**UI module:** React/WebView-capable модуль просмотра и сравнения, независимый от способа получения пикселей. Исторические записи можно открыть отдельно от запущенного GPU. Никаких прямых обращений UI к D3D12 ресурсам, приватным указателям или внутренним NRD текстурам.

**Storage:** файлы изображений + отдельный JSON sidecar/manifest; пользователь выбирает каталог экспорта. Render History — ссылки на локальные assets, не загрузка в облако и не сохранение в `doc/` или исходный репозиторий. Удаление записи из History и удаление файла — разные действия с подтверждением.

**Рекомендуемые логические подсистемы:** `CaptureService`, `FrameTicket`, `ImageStorage`, `RenderHistoryIndex`, `CompareSession`, `HistogramService`, `ImageInspector`, `ReportExporter`. Конкретные файловые пути, ABI и JSON-схему утвердить после инвентаризации существующей D3D12/host transport; это предложения, а не уже существующий API.

## 5. Capture contract (предварительный JSON)

```json
{
  "contract": "RW_RENDER_CAPTURE_0.1",
  "capture_id": "uuid",
  "source": "progressive",
  "reconstruction": "NRD_RELAX_QA157",
  "stage": "beauty_hdr_linear",
  "resolution_px": [1920, 1080],
  "pixel_format": "rgba16f",
  "color_space": "linear_scene",
  "samples_per_pixel": 128,
  "render_epoch": "uuid-or-generation",
  "frame_index": 835,
  "camera_hash": "sha256",
  "scene_hash": "sha256",
  "material_state_hash": "sha256",
  "lighting_state_hash": "sha256",
  "exposure_ev": 0.0,
  "tone_map": "none",
  "gpu_completed": true,
  "timestamp_utc": "iso-8601",
  "source_build": "0.7.0-dev.17/R8-RC88-S20F_53"
}
```

Это **только пример контракта**: GUID/хэши/кадровый индекс/SPP/доступность данных нужно подтвердить через действующий host. Нельзя подставлять вымышленные значения в реальные сохранённые записи. При отсутствии обязательного поля хранить явный `null` или `unknown`, а не реконструировать его по имени файла.

## 6. Правила честного A/B

- Фиксировать `scene/camera/material/lighting`, viewport resolution, render scale, exposure, tone map, HDRI, time budget и SPP. В метаданных показывать, какие условия реально совпали.
- Сравнивать кадры в одном цветовом домене: linear HDR ↔ linear HDR или отображённый SDR ↔ SDR; преобразование должно быть явным и одинаковым.
- Сравнение **равных SPP** и **равного времени** — два различных режима; хранить оба значения, когда измеримы.
- Режим `QA0 ↔ QA157`: capture после явно завершённого frame/fence; переключение QA обычно сбрасывает mean/NRD history — нельзя сравнивать моментальный переключённый кадр со стабилизированным предыдущим.
- Для поиска fireflies использовать ROI, яркостные percentiles и короткую серию неподвижных кадров. Изолированный яркий pixel является только *outlier candidate*; нельзя автоматически удалять настоящий отражённый источник.
- Для HDR RGB histogram поддержать log-luminance/EV и P95/P99/P99.9; предупреждать о saturated/clipped SDR.

## 7. Нефункциональные ограничения и QA

- **Readback по запросу**: capture не создаёт постоянной очереди COPY/Fence в обычном рендере; UI остаётся отзывчивым.
- **Ограничение памяти**: лимит одновременных pending captures и размера истории, с явным уведомлением при нехватке VRAM/RAM/disk.
- **Целостность**: экспортированный PNG/EXR должен открываться заново с теми же размерами и кодированием; byte/hash trace обеспечивается manifest.
- **Согласование кадров**: ни одного частично записанного кадра; для temporal-серий нет скрытого пропуска/повтора без признака.
- **Переполнение/NaN/Inf**: при HDR входе не падать, маркировать и сохранять диагностику, не подменять значения на красивые цвета незаметно.
- **Color management**: экспозиция и tone mapping просмотровщика отделены от значений capture; histogram HDR не меняется при смене экранной экспозиции.
- **Безопасность**: защита от path traversal в именах capture, атомарная запись sidecar, понятная политика удаления.
- **Стабильность**: capture при resize, переключении Progressive/Interactive и отменённом рендере либо завершается по зафиксированному ticket, либо честно отменяется — никогда не выдаёт кадр из другой эпохи.

## Invariants

Immutable snapshots, non-destructive exposure display, identical reference resolution, distinguish RAW FP32 from display. Existing SDR Wipe/Split/Blink/Overlay/Difference, MMB pan, wheel zoom, history actions; HDR/EXR/scopes are not asserted as qualified.

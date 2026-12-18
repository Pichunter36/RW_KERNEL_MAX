# RW_KERNEL_GPU — Reconstruction / RT Data Contract 1.0

Действующие границы backend, lifecycle, guide data и критерии приёмки. Не исторический план RR-1/RR-2. Текущие публичные режимы определяются `ui/modules/rw-rt-quality/policy.js`, native capability/selection contract и [Runtime Quality](RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU.md), а не ранними UI предложениями. Подтверждённое состояние и открытые gates — [Qualification](../current/QUALIFICATION.md). Не считать source candidate доказательством native GPU quality.

## 1. Решение и границы проекта

Разрабатывается **универсальный 3D rendering engine RW_KERNEL_GPU**, а не частная технология для RW_KERNEL_MAX. DLSS — один из backend реконструкции кадра. Поддержка, выбор, инициализация, ресурсы, NVIDIA SDK, temporal history, диагностика и GPU output принадлежат GPU-движку.

```text
RW_KERNEL_MAX / game / preview / another client
              │ render request + scene / camera / settings
              ▼
       RW_RENDER_CONTRACTS
              │ neutral request / capabilities / status
              ▼
       RW_KERNEL_GPU
       ├─ Runtime configuration & capability registry
       ├─ Render profile / reconstruction selection
       ├─ Shared D3D12 / DXR frontend
       ├─ Reconstruction backends (RELAX, REBLUR, DLSS RR, ...)
       ├─ Frame transaction / history / telemetry
       └─ Common output / synchronization / Present
```

| Система | Владеет | Не владеет |
|---|---|---|
| RW_KERNEL | Семантическим документом, авторской геометрией и вычислением модели | NVIDIA SDK, render mode, DLSS, guides, GPU history, QA175 |
| RW_KERNEL_MAX | Интерфейсом художника, выбором режима через публичный render API, отображением полученных capabilities/status | Активацией DLL, NVIDIA flags, выбором internal QA selector, input resolution, ручным history reset, fallback, GPU validation |
| RW_RENDER_CONTRACTS | Минимальным нейтральным транспортом запроса, ответа и capabilities | NVIDIA headers, SDK types, private QA, D3D12 resources |
| RW_KERNEL_GPU | Всей реализацией рендера, reconstruction, AA, vendor discovery, lifecycle, diagnostics | Авторским документом, зависимостью от UI или Pilot Workspace semantics |
| RW_PILOT | Штатным managed launch, доступом к Workspace и регистрацией инструмента | Выбором NVIDIA SDK mode, special RR runtime ENV или renderer orchestration |
| PREPARE_FOR_RW_PILOT.bat | Сборкой, проверкой, staging и проверкой готовности поставки | Runtime-активацией RR через наследуемые переменные окружения |

**Правило:** клиент выбирает режим и настройки. Движок делает всё остальное. UI вправе показать имя NVIDIA DLSS RR, полученное из описания доступного режима, но не должен реализовывать его алгоритм, дублировать политику или знать, что QA175 — его внутренний selector. RW_KERNEL не изменяется вообще. Новые публичные поля добавлять только если действующий RW_RENDER_CONTRACTS 0.8 не позволяет передать нейтральный запрос или статус; при необходимости — минимальное версионированное расширение с совместимым адаптером. Не ломать ABI под видом чистки.

## RT initialization and frame lifecycle

### Единая инициализация RT

- Консолидировать создание конфигурации RT в `raster_d3d12.cpp` и длинный positional interface `SharedIntegrator::initialize()` в `rt1b_shared_device.h`. Использовать именованные/типизированные параметры или эквивалентный единый builder/validator; точную структуру выбрать после проверки всех call sites.
- Cold Init и Lazy Init могут остаться различными моментами вызова, но должны обращаться к одному authoritative init/configuration mechanism. Не поддерживать два независимых набора shader аргументов. Учесть существующие RT2/RT3/legacy call sites без непреднамеренного расширения объёма изменений.
- Разделить наличие bytecode, готовность backend, создание optional resources и активный режим. Нельзя считать `rt1b.available()` доказательством готовности любой реконструкции.
- Отсутствие optional RR guides не препятствует RELAX/REBLUR; RR не объявляется ready. Проверять полный required shader set перед активацией выбранного backend. Не ослаблять fail-closed guard.
- Не создавать RR compute PSO/guide textures на cold start обычного рендера. `rr1b_guides_.record()` и его resource allocation не должны происходить в RELAX/REBLUR/DLAA просто из-за наличия shader или capability.

### Backend identity, selection, readiness

- Ввести внутри `rw_rt_reconstruction_contract.h` корректную идентичность DLSS RR; QA175, если временно нужен для совместимости, разрешается только private adapter в GPU. Никаких новых QA selectors в клиенте.
- Единая resolution/AA/quality policy принадлежит GPU backend. Клиент передаёт нейтральные настройки `Performance/Balanced/Quality`, выбранный renderer mode и при необходимости AA selection; engine возвращает эффективные настройки и ограничения. Имена полей здесь концептуальные, не frozen ABI.
- Различать installed, supported, ready, active, failed и unavailable; capability не равна first Present. Возможность выбрать RR определяется движком; unsupported/unready backend остаётся unavailable. Убрать ложную readiness в JS (`RR_GPU_BACKEND_READY` как самостоятельная истина) и private vendor logic из `ui/modules/rw-rt-quality/` в минимальном объёме, нужном для тонкого клиента.
- Не добавлять в RW_KERNEL новые типы реконструкции или vendor dependencies. Не делать общий rendering SDK зависимым от Streamline headers.

### Runtime lifecycle и frame transaction foundation

- Один существующий D3D12 device/queue/fence/presenter и один Streamline instance. Разделить device-wide lifetime и per-feature resources/history. Изолировать DLAA от RR reset/free; не менять принятый алгоритм DLAA.
- Согласованная конфигурация кадра/epoch/extent; pending recording ≠ executed state. GPU resource tracking должен commit после фактического submit с корректным fence ownership, temporal state — после подтверждения соответствующего кадра. Обрабатывать discard/failed recording без ложного readable state, stale history или неправильного barrier. При необходимости invalidate/reinitialize affected resources; не заявлять rollback NVIDIA internal state без доказательства.
- Структурированная диагностика: stage, backend, reason, native/vendor result, frame/epoch; общая цепочка recording → evaluate → fence → publish. Не плодить параллельный диагностический renderer.

### SDK / backend lifecycle

- Сверить установленный официальный SDK 2.14.16 и его bundled headers/docs (порядок `slInit`, device binding, DLSS/DLSSD options, disable/free, tags, command-list state). Не переносить непроверенные предположения из более новой документации. Сверка SDK — отдельная часть qualification.
- Capability `slIsFeatureSupported(kFeatureDLSS_RR)` на фактическом adapter LUID; готовность требует валидных функций, resources и input configuration. RR SDK discovery не должна выполнять RR frame evaluate. Проверить cold-start cost и сохранить нормальный запуск без RR. Нельзя создавать второй Streamline instance/device как обход.
- Cache SDK optimal extent по output dimensions + quality + relevant device/backend generation. Один согласованный запрос на смену конфигурации, не два независимых запроса на кадр. Performance/Balanced/Quality → eMaxPerformance/eBalanced/eMaxQuality. DRS отключён для RR до отдельного контракта.
- Отдельный RR temporal lifecycle: entry/exit, resize, quality change, camera cut, geometry discontinuity и failed frame. Никакого освобождения DLAA history только из-за RR-события. Не считать успешный API return подтверждением GPU execution.

### Guide conformance (без изменения принятого DXR transport)

Входы из одного frame/epoch, одного primary-hit sample offset и одной камеры:

| Вход | Проверка |
|---|---|
| Noisy linear HDR | Нативный DXR radiance до NRD/AA/tone mapping, без progressive mixing. |
| Diffuse albedo | Linear metallic-roughness surface, не освещённый цвет. |
| Specular albedo | BRDF-integrated approximation, не простой F0/NRD factor. |
| Normals + roughness | World normal и linear roughness, соответствие packed tag/SDK options. |
| Linear depth | ViewZ и единицы camera/scene/hitT, документированное miss/background поведение. |
| Motion | Current/previous camera + instance transforms, jitter, static/background, disocclusion; invalid ≠ автоматически zero motion. |
| Specular hit distance | Coherent reflection sample / paired radiance, корректные miss semantics. |
| Validity | Diagnostic-only map; её наличие не доказывает правильность NVIDIA tags. |

`rt_rr1b_guide_pack.hlsl`, `rt_rr1b_guide_producer.h`, `rt3c2_pathtrace.hlsl`, `rt1b_shared_device.h` — действующие источники. Не менять их «для улучшения» без наблюдаемого/измеряемого дефекта. Проверить RGB/normal/depth/motion convention на конкретном GPU; не объявлять её доказанной только по математике исходников.

### Evaluate → Present

- SDK-optimal low-res DXR → RR guide pack → `slDLSSDSetOptions` и согласованные SDK constants/tags → `slEvaluateFeature(kFeatureDLSS_RR)` → native-res linear HDR → один common postprocess → общие submit/fence/Present.
- В RR режиме отсутствуют RELAX/REBLUR dispatch и дополнительный Temporal AA/DLAA. AA restrictions приходят из GPU capabilities/effective settings, не из частного алгоритма MAX.
- Structured receipt связывает request id, backend, frame/epoch, input/output extent, SDK result, fence и реальный Present. SDK result числовой/символьный и этап доступны в обычной диагностике. Не выдавать записанный/evaluated frame за опубликованный.
- При ошибке сообщить точный stage, не публиковать fake RR. Отброшенная запись не оставляет неверного resource state. Пользователь может явно выбрать прежний рабочий режим; скрытая подмена RR на него запрещена.
- Для проверки использовать существующий capture/Render Viewer transport, расширяя GPU capture в необходимом объёме: same-frame noisy HDR, guides, validity, reconstructed HDR, final SDR. Не строить отдельный RR viewer/launcher/renderer.

### Acceptance — только в штатной сессии Pilot

| Gate | Критерий |
|---|---|
| R01 | Чистый PREPARE, Pilot managed launch без RR ENV/альтернативного EXE. |
| R02 | GPU capability и backend readiness согласованы; при unavailable UI не позволяет ложную активацию. |
| R03 | Обычный запрос Interactive → DLSS RR → Quality приводит к реальному SDK evaluate, подтверждённому fence и first Present. |
| R04 | Все 3 presets используют SDK optimal input extent, output native, no stacked NRD/AA. |
| R05 | Cylinder, светильник, polished/rough metal, HDRI, pan/orbit, camera cut, перемещение/изменение геометрии, resize; корректная history и отсутствие неприемлемого ghosting/halo/flicker. |
| R06 | RR ↔ RELAX/REBLUR/DLAA, Progressive, повторное включение RR, нормальный cold start; нет лишнего RR dispatch в других режимах. |
| R07 | Capture pre/post и GPU timings без ложного backend имени; failure/recovery и unsupported adapter не ломают штатный рендер. |
| R08 | Source gates, MSVC/DXC/Cargo, D3D12 resource validation и визуальная Windows/RTX приёмка. |

Статусы до R01–R08: `SOURCE CANDIDATE`, затем `GPU FRAME VERIFIED`, затем `ACCEPTED` только по факту. RR можно предоставить как явно обозначенный неприёмочный режим в обычном интерфейсе при готовности engine к evaluate, но **не** через специальную сессию, флаг или тестовый build. При недоступном backend кнопка недоступна. Название PILOT/статус приёмки не создаёт отдельный runtime path.

## RT Data logical semantics

Logical AOV are not necessarily individual textures. Current noisy radiance and progressive FP32 mean are separate. Preserve normal/roughness, geometry normal, ViewZ, stable instance/surface identity, motion validity and temporal epoch; distinguish material albedo from lit radiance, do not mix histories or reset on every camera movement. Logical future volume/light metadata are not evidence of implemented VDB or animated transport. Do not remove needed AOVs or introduce aliasing for memory optimization without measured need and validation. Full per-object motion must be verified; camera reprojection alone is not proof. GPU-produced post-fence structured receipts record backend, profile, dimensions, sample/frame index, completed fence, reset, counters and errors; pixel parity is independent.

## Temporal capture

DIAGNOSTICS → TEMPORAL CAPTURE. Один запрос на 16 последовательных SDK frames; ROI или Full viewport (лимит памяти/диска; явный отказ при превышении). ROI в input pixel coordinates, соответствующий прямоугольник output с учётом масштабирования. Нативный бинарный контейнер с метаданными и lossless typed texels; report доступен из панели, экспорт — сохранённый файл. Не использовать скриншоты как замену численным данным.

Каналы: noisy HDR, canonical motion (до guide pack), RR motion (после pack), linear depth, normal/roughness, diffuse/specular albedo, primary ID, specular hit distance, validity; RR HDR сразу после evaluate до tonemap; SDR после display pass до grid/overlay. SDK frame ID, reset, actual quality, dimensions, jitter текущий/предыдущий, scale, flags, camera matrices и camera packet. Форматы, strides, ROI origins и размеры записываются явно; для оценки motion сравниваются сырые и декодированные значения. Отдельно обозначать post-fence capture vs Present.

Сценарии аппаратной приёмки: (A) static camera + static scene, (B) медленный camera pan/orbit, (C) движение одного объекта. Для A сравнить две противоположные jitter-фазы и interior/boundary pixels; ожидаемый unjittered geometric MV≈0. Для B/C сравнить проекцию соответствующей точки с previous screen position, проверить направление и величину после scaling. Sky translation≈0, sky rotation — угловая репроекция. Сравнить HDR input/output/SDR на совпадающих кадрах. На границах различать смену primary coverage и неправильную репроекцию. Для specular отдельно проверить hit distance/единицы. Не считать флаг VALIDITY доказательством точного вектора.

Проверки: portable C++ motion fixture (static jitter, camera pan, moving instance, signed normalization), layout/bounds, regression preflight, source identity, native Windows/DXC и RTX acceptance. Сверить документацию именно pinned Streamline 2.14.16 (ссылки аудита на main не доказывают версию). В случае недоступности SDK/RTX оставить соответствующие gates OPEN.

## Measured correction

Gate: capture подтверждает конкретное нарушение (например, jitter sign/phase, motion math, SDK scale/flag, resource tags или Display Pass). Не менять несколько факторов одновременно. Если motion корректен, проверить синхронность primary guides и HDR на boundary pixels, затем SDK constants/option lifecycle; specular motion vectors только по отдельным измерениям. Повторить те же capture cases до/после; сохранить reference artifact.

## Temporal Quality Acceptance

Static 10–15 s, slow pan/orbit, stop, moving instance; QUALITY и ещё один preset; геометрические и отражённые кромки оцениваются отдельно. Сравнить pre-tonemap HDR и display, residual variance на границах, ghosting/disocclusion, performance с capture OFF. Подтверждение пользователя на RTX — обязательное условие quality acceptance. Не маскировать дефект отключением jitter, дополнительным TAA, blur, SPP или разрешением.

## Legacy Adaptive Primary-Ray reference

This documents the physical edge sampling contract, not the current public AA choices.

### RT_AA_0D: архитектура

1. В DXR RayGen выполняется **неизменённый центр-пиксельный TraceRay**, единственный писатель canonical AOV, нормалей, ViewZ и motion. Сохраняется существующий NVIDIA RELAX для внутренних гладких пикселей.
2. Дополнительные ближайшие **RayQuery** на 2×2 позиции определяют пары `(InstanceID, SurfaceGroupID)`. Группы вычисляет существующий `rw_raster_autosmooth` без изменения сетки; групповой SRV доступен как t7 в уже существующей root descriptor table t6–t7. Новая root parameter не вводится (лимит 64 DWORD).
3. Если все четыре субпикселя принадлежат той же группе, **дополнительные полные TraceRay не запускаются**. Если обнаружены силуэт/перекрытие/жёсткий crease, выполняются четыре полных первичных пути, с существующим BRDF, Studio/HDRI, secondary bounces, а не заимствованными RGB.
4. Дополнительным путям запрещены записи в primary AOV и temporal metadata посредством внутреннего флага в неизменном 16-байтном DXR payload. Флаг переносится через вторичные пути, но не участвует в path depth.
5. Четыре значения линейной **HDR radiance** усредняются до tone mapping. Для смешанного покрытия GPU compositor использует `PhysicalMeanHDR`, минуя несовместимую с разными поверхностями per-pixel vendor реконструкцию. Для гладких интерьеров — привычный RELAX.
6. Прежний post-RELAX RayQuery color resolve на этом пути **не выполняется**, чтобы не уничтожить настоящие дополнительные выборки.
7. Только GPU, та же D3D12 session/TLAS/queue/fence; без новых полноэкранных текстур, копий TLAS, GUI и внешнего API. Адаптивный проход означает **1 center shading ray на обычный пиксель**, дополнительные трассировки только на смешанных граничных пикселях. Однако 2×2 visibility RayQuery выполняются на всех пикселях — отдельная стоимость, подлежащая измерению.

## Важные ограничения

- Физический edge path не считается квалифицированным по исходникам alone: Windows DXC `lib_6_5`, DXR state object, оценка VRAM/времени кадра и пиксели A/B требуют тестов на Windows NVIDIA.
- Четыре независимые path-traced выборки на краях могут быть шумными из-за stochastic MIS; корректность цвета и ограничения шума — отдельная оценка.
- Пиксельное смешивание на стыке разных материалов с одинаковой crease group без соответствующей топологии пока не гарантируется.
- Не меняем 2.5D, NRD bridge, temporal reset policy и пользовательский UI. Temporal quality in motion requires independent actual hardware qualification.
- Не менять полигональный силуэт. AA убирает **пиксельную** лесенку на существующем многоугольнике.

## Gates

**Source QA:** ID+group, descriptor t7, asset DXC SM6.5, 2×2 closest-hit, четыре реальных BRDF пути только по обнаруженному edge, отсутствие AOV writes от дополнительных лучей, nested flag, HDR-composite path, AA-OFF = 1 SPP unchanged, byte-safe 2.5D and NRD. Негативные тесты обязательны.

**Windows:** обычный PREPARE_FOR_RW_PILOT.bat → штатная Pilot сессия; сравнить цилиндр при одинаковых EV/ROI/size/camera. Диагностические скрипты не являются обычным пользовательским маршрутом.

**Acceptance:** source/command metadata не являются доказательством улучшения пикселей; нужна реальная пара кадров. Если AA ON не даёт видимых корректных субпиксельных переходов — `QUALITY_FAIL` и дополнительная отладка shader/compose. Проверять motion и качество AA независимо.

## 5.3 scope note

Current native implementation constraints above remain valid for RC358; target extensions follow [Master Plan 5.3](MASTER_PLAN.md), D11–D15 and the [contract index](../current/CONTRACT_INDEX.md). No blanket permission to replace this module; exact ABI changes in II reviewed before code. RT/FINAL functional optics in II, production quality in VI.

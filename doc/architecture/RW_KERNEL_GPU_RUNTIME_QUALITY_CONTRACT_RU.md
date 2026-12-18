# RW_KERNEL_GPU — runtime quality / reconstruction constraints

Технические ограничения для последующей работы с существующим renderer, не новый план и не hardware qualification. Текущая маршрутизация — `ui/modules/rw-rt-quality/policy.js`, `panel.js`, native/HLSL, renderer SDK и exact regression gates. Не переактивировать исторические QA modes, не менять RAW/Final для устранения display-only артефактов. Приёмка в `../current/QUALIFICATION.md`.

## Текущая продуктовая граница

Progressive: public NVIDIA RELAX QA158, REBLUR QA105, RW Spatial QA106, RAW FP32 QA107. QA159/163 и прежние controls — internal compatibility / diagnostics, не публичные режимы. Paired current radiance + hitT для vendor denoising; RAW физическое FP32 накопление — независимый эталон. Mixed coverage/sky uses physical contribution; no cross-instance bleed, double Studio lighting or hidden exposure compensation. Progressive REBLUR dark pinhole guard и Spatial positive-outlier guard — display-only, не изменение интегратора. Проверять в одной сцене с одинаковыми SPP/EV/camera/light, не ухудшать Studio highlights и не вводить новые режимы ради диагностики.

Interactive: accepted MAIN controls, native RELAX/REBLUR, DLAA/primary-ray and temporal routes по действующей policy; не заменять accepted modes на test candidates без A/B. Distinct denoiser and AA, no fictitious GPU attestation. One renderer/device/queue/fence authority; shared scene revision and immutable FINAL snapshot. No second renderer or geometry store.

## DLAA-INPUT-1 — DXR color ↔ raster depth/motion ↔ Streamline

1. Принять одну определённую семантику: `sampleOffsetPx = +s`, RT луч через `pixel + 0.5 + s`; **растровый экранный сдвиг должен быть `-s`**, чтобы depth raster и RT hit совпадали по пикселю. Не изменять общий Raster AA/jitter path; применить явный RT-DLAA adapter.
2. Отдельно учитывать `rasterDisplacementPx = -s` в `raster_velocity.hlsl`. `SV_Position - rasterDisplacementPx` восстанавливает unjittered координату; прошлый VP остаётся принятым unjittered. В Streamline передавать `sampleOffsetPx=+s`, а не raster displacement.
3. Исключить sentinel `65504` из DLAA velocity input на uncovered и invalid пикселях. Не выдавать потерянную геометрию за валидный motion. Для offscreen предшествующего кадра сохранять вычисляемое смещение, а не подменять его sentinel. Ограничить точность fallback в текущем этапе: камера/фон требуют отдельной проверки при вращении.
4. Геометрический portable-инвариант: world point через RT sample projection должен попасть в центр того же пикселя raster projection при обоих знаках jitter и перспектива/ortho. Второй тест: velocity 0 для статической поверхности после компенсации phase.
5. Один RTX sanity: контрастный силуэт 16 jitter фаз, pan и вращение; сравнить DLAA vs TEST и RELAX/REBLUR. Не объявлять стабильность подтверждённой по source test.

## PROG-SPP-1 — достоверный progress receipt

1. Native worker — единственный источник истины: scene-revision-matched, **предъявленный DComp** Progressive sample count, target и present sequence. `samples_` соответствует одной записанной stochastic contribution на пиксель/dispatch, но не счётчику сходимости post-NRD display.
2. Новый добавочный версионированный API получения snapshot (текущая эпоха, accepted/presented samples, target, sequence, state), не менять V1 структуры и старый RT6 API. Пока новый кадр не соответствует сцене/camera/settings, возвращать `PENDING`, **не** старое значение.
3. Tauri/Rust сериализует структурированный receipt; UI не вычисляет SPP по любому `acceptedFrames`, не рисует `target reached` без валидного текущего native receipt. `WAITING GPU` — статус, не единицы измерения мощности.
4. Polling строго один inflight запрос; поздние ответы отбрасываются по session/request generation и present/epoch; UI различает `PENDING`, `ACCUMULATING`, `COMPLETE`, `FAILED`, `UNAVAILABLE`. 
5. Unit тесты для сброса, повторяющихся receipt, более старого present, target изменён, смены profile, pending и окончания. Windows acceptance в одной существующей сцене.

## Архитектура AA-3.4

1. **Не изменять** `rt3c2b_compose.hlsl`, его `main` и штатный `compose_pso_`.
2. Новый `rt_aa33_coverage_compose.hlsl` включает общий набор AOV/NRD helper, но DXC компилирует **отдельный entrypoint** `aa33CoverageCompose` в `rw_raster_rt_aa33_coverage_compose.dxil`. Он не входит в общий DXIL/PSO.
3. Native загружает готовый DXIL при подготовке, а `aa33_compose_pso_` создаёт **только при первом QA173/174**, с маркером `RW_AA33_TEST_LAZY_PSO_MS`. Ошибка/отсутствие DXIL fail-closed, никакой подмены другими AA.
4. Raygen на TEST выполняет 16 физических **visibility-only** субвыборок 4×4. Публикует два веса: hit coverage (`Coverage.x`) и принадлежность к центральной crease/instance group (`Coverage.y`). Дополнительных 16 stochastic HDR rays нет. Основные Legacy/Primary-Ray shader paths не затронуты.
5. Отдельный TEST-compositor берёт HDR из post-NRD RELAX/REBLUR для центрального класса и до **четырёх** соседних однозначных пикселей (только cardinal ±1). Различает sky, instance и поверхность по face normal/material factor. Возвращает взвешенную сумму по физическому покрытию до тонального преобразования.
6. Никаких 5×5 окон, динамического радиуса, temporal cross-surface blend, дополнительных GPU textures, queue, device, нового ABI или UI-кнопок.

## Ограничения качества

Это двухклассовый пространственный эксперимент. При отсутствии чистого представителя другой поверхности используется уже реконструированный цвет доступной поверхности (не чёрный). Возможны color bleeding/недосглаживание на тонких деталях, соседних материалах и сложных пересечениях. 4×4 coverage не превращается в полноценный temporally stable surface-aware AA; такой вывод возможен только после визуального сравнения с DLAA.

## Изменения P0: stage-aware first-present watchdog

1. Native worker сообщает фазу через **существующий** `rw_gpu_dcomp_session_rt_frame_health_v1()` (выход `state=PENDING`, детальное diagnostic): `PENDING_DISPATCH` → `PENDING_PREPARING` → `PENDING_WAIT_VISUAL` → `PENDING_PUBLISHING` → `PRESENTED`; `FAILED` сохраняет приоритет и реальные native diagnostics.
2. JS запускает **отдельный** watchdog с момента первого наблюдения конкретной нативной фазы, а не при выборе режима и не до `flush()`; переход фазы обнуляет только её таймер. После возвращения WebView из background не возникает ложного истечения из-за паузы polling.
3. Бюджеты фаз: PREPARING/DISPATCH до **120 с** (анти-зависание в отсутствие нативной ошибки), WAIT_VISUAL до **15 с** (native visual wait 10 с), PUBLISHING до **45 с** (GPU fence wait до 30 с). Это не единый «таймаут на 120 секунд»: cold-start строго отделён от ожидания visual/present. Существующие fail-closed и fallback-пути сохраняются.
4. Изначальная ошибка `FIRST_PRESENT_TIMEOUT_15000MS` теперь возможна **только** в фазе `WAIT_VISUAL`, а не во время загрузки DXIL/NRD.

## Измерение P1: времена первого кадра (stderr в Windows-логе)

- `RW_RT_STARTUP_DXIL_LOAD_MS` — чтение shader pack.
- `RW_RT_STARTUP_COMPOSE_PSO_MS`, `RW_RT_STARTUP_EDGE_COVERAGE_PSO_MS`, `RW_RT_STARTUP_VENDOR_PSO_MS` — compute pipeline creation.
- `RW_RT_STARTUP_CREATE_STATE_OBJECT_MS` — драйверная DXR pipeline compilation.
- `RW_RT_STARTUP_DXR_PIPELINE_MS` — весь `rt1b.initialize`, включая state object/PSO.
- `RW_RT_STARTUP_NRD_RECREATE_MS` — `NRDIntegration::RecreateD3D12` (если вызван при первом кадре).
- `RW_RT_STARTUP_PREPARE_MS` — первый worker `render`/GPU prepare.
- `RW_RT_STARTUP_VISUAL_WAIT_MS` — ожидание DComp visual commit.
- `RW_RT_STARTUP_PUBLISH_MS` — нативная публикация первого кадра.

Инструментация не создаёт новых GPU ресурсов, не меняет шейдеры и не навязывает синхронизацию. `RW_RT_STARTUP_NRD_RECREATE_MS` может выполняться внутри PREPARE, а DXR load/pipeline внутри его диапазона — времена не следует слепо суммировать.

## 2. Нормативная семантика будущих AOV

Для каждого первичного hit, в **линейных физических единицах до demodulation**, определить:

`S_studio_direct` — вклад первичного прямого Studio NEE **после** возможного polished mirror replacement. Не raw `studioSpecularNee` до replacement.

`S_spec_other` — все остальные первичные specular contributions (HDRI NEE, secondary BSDF path, specular VNDF proposal и т.д.).

`S_spec_total = S_studio_direct + S_spec_other`, покомпонентно. В каждом из каналов должны сохраниться те же visibility, BRDF и PDF/MIS веса, что в исходном estimator. Если у ray path не удаётся однозначно выделить вклад без дополнительного provenance, помечать его OTHER, а не приписывать Studio Direct.

Для polished analytic replacement:

```
original_studio = cardSpecular
studio_final = lerp(original_studio, mirrorSpecular, mirrorMix)
S_studio_direct += studio_final
S_spec_other = S_spec_total - S_studio_direct
```

**Реализация:** вести оба вкладa прямо в integrator, а не вычислять `S_spec_other` вычитанием двух больших postprocessed HDR-сигналов. Последняя формула — математический инвариант для тестов, не инструкция к неточному GPU subtraction. Прямой Studio diffuse остаётся в diffuse AOV; разделение не меняет RAW/HDR/mixed-coverage.

Demodulation для обоих specular-каналов использует **один и тот же** `SpecFactor`, при этом всегда проверяется равенство после remodulation. При отсутствии Studio `S_studio_direct=0`, независимо от выбранного режима отображения.

## 2. Инварианты

1. QA0 MAIN, QA158, QA159, QA161 и RAW FP32 сохраняют свой числовой ID, выборку и алгоритм. Новый эксперимент — **только QA163**.
2. До denoising: `TotalSpec = StudioDirect + OtherSpec` на **одном** primary-hit estimator, одинаковый `SpecFactor`, seed/SPP и mirror-replacement; не применять post-NRD вычитание двух фильтрованных сигналов.
3. Для QA163 NVIDIA RELAX получает **current Other Specular RGB** и paired current specular hitT, diffuse — как QA158. Никакого accumulated mean в NRD.
4. Финал QA163: `Diffuse_RELAX * DiffFactor + (Other_RELAX + Studio_Reconstructed) * SpecFactor`. Студийный вклад добавляется **только один раз**, full FP32 mean в финале не смешивается.
5. Sky и mixed identity/coverage продолжают использовать физическое `PhysicalMeanHDR`; не смешивать несовместимые объекты/материалы.
6. QA163 не становится MAIN без Windows/DXC/RTX visual + HDR acceptance; источник HDR reference не изменяется.

## 5. Честные ограничения PFC-3A

- 5×5 Studio filter — простой edge-aware estimator с допустимой аппроксимацией; не физический GGX/MIS integration и не гарантия отсутствия всех noise spikes.
- Alpha в Studio/Other AOV используется как sample count; проверка alpha предотвращает молчаливое чтение неинициализированного AOV. QA163 может показывать magenta при нарушении контракта.
- Существующие FP32 means хранят демодулированное RGB и используют текущие material factors; фундаментальная jitter/statistical-consistency проблема финального production Progressive этим кандидатом не решается.
- Данный этап не изменяет NVIDIA SDK, не добавляет UAV/SRV или очередной Render Viewer и не требует новых сцен.

## 3. Неприкосновенные инварианты

- Canonical geometry / semantic doc / Rust kernel не меняем.
- Не менять ABI, registers или внешние resource schemas из-за PFC-1.
- `PhysicalMeanHDR`, `DiffuseMean`, `SpecularMean`, QA161 AOV и RAW FP32 не фильтруются скрыто.
- Стандартные Reblur/Spatial/Interactive paths и QA0/157/158/159/160/161 остаются.
- Исправление QA84 не означает полного согласования specular lobe guide или mean RGB с jittered guides.
- Любой source gate — **не** эквивалент аппаратного RTX-подтверждения.

## 4. Open risks

1. Producer branch теперь выполняет дополнительный `TraceRay` probe на каждом подходящем primary hit QA84/85: измерить время/стоимость.
2. `hitT` одной mixed BSDF выборки не обязательно соответствует specular lobe при разделённом NRD input.
3. При direct-only и miss ноль может быть правильным; нельзя требовать ненулевого `hitT` глобально.
4. Исправленный hitT может изменить temporal behavior RELAX; отличия изображения требуют оценки, не автоматического отката.
5. Старая документация мастер-плана 0.6 описывает quality experiments; данный план **добавляет приоритет correctness**, не переписывает исторические результаты.

## Открытые направления, не текущие функции

Studio separated AOV, advanced temporal edge quality, RR full conformance требуют отдельного согласования и measured GPU proof. Сохранять existing A/B capture, renderer contracts, startup and hardware diagnostics. См. [Interactive AA](RW_KERNEL_GPU_RECONSTRUCTION_CONTRACT_1_0_RU.md), [RR integration](RW_KERNEL_GPU_RECONSTRUCTION_CONTRACT_1_0_RU.md), [RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU](RW_KERNEL_GPU_RUNTIME_QUALITY_CONTRACT_RU.md).

## Surface-aware edge reconstruction — qualification constraints

Mixed coverage combines different surface identities; never temporally blend final pixel RGB across disocclusion or unrelated surfaces. For any future temporal edge path, validate surface/group identity, depth, normal and motion of each reprojected contribution before blending coverage and linear-HDR radiance with matching weights. Reject invalid history; preserve physical HDR and the independent RAW reference. Fixed 2×2 visibility sampling alone cannot establish temporal stability. Assess current implementation rather than reusing old source-line diagnoses.

Hardware acceptance: compare accepted Interactive modes with identical scene/EV/camera/light for RELAX and REBLUR, stationary camera and slow subpixel orbit/pan. Inspect coverage, edge masks, physical/denoised/final signals on matte, glossy and thin geometry; measure temporal variance, disocclusion/ghosting and GPU ms. Do not equate spatial edge smoothing with temporal conformance.


## Progressive production policy

- `policy.js`/`panel.js`: NVIDIA RELAX QA158 default, QA105 REBLUR, QA106 RW Spatial, QA107 RAW FP32. Old QA IDs retained internally; никакого возврата к public experimental buttons.
- Current RGB and paired hit distance for RELAX/REBLUR. RAW FP32 mean independent, no double Studio energy, no hidden tone mapping/EV compensation. Mixed coverage/sky physical signal and per-instance guard.
- Sufficiently similar metallic and dielectric scenes at fixed SPP/camera/light/exposure: compare actual renderer, Studio shape and brightness, fireflies/dark pinholes, silhouette contamination and RAW consistency. No new halo or lost true reflections. Capture receipts must identify actual variant, samples and session; no source-only claim of hardware success.
- Progressive must not change accepted Interactive routes. Render Viewer and FINAL read committed snapshots; retained native ABI and history. Actual Windows RTX visual/performance acceptance remains open in Qualification.

## FINAL contract

FINAL captures committed scene/resource/material/renderer settings as immutable job input, holds residency through completed fences, exposes real sample count and job completion receipt, supports explicit cancel and does not mutate the working viewport. OIDN final denoise is separate from interactive reconstruction; export/capture uses actual HDR/linear data and exact settings. No stale or fabricated output, no silent quality fallback. Current native code/SDK layouts authoritative; Block II functional material/optical/packet parity, Block VI final production qualification.

## 5.3 scope note

Current native implementation constraints above remain valid for RC358; target extensions follow [Master Plan 5.3](MASTER_PLAN.md), D11–D15 and the [contract index](../current/CONTRACT_INDEX.md). No blanket permission to replace this module; exact ABI changes in II reviewed before code. RT/FINAL functional optics in II, production quality in VI.

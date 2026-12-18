> **Инженерная справка модуля.** Перенесено из `sdk/rw_render_contracts_0_8/README.md` в единую `doc/` структуру 2026-11-21. Версионные статусы ниже относятся к исходному моменту разработки модуля; актуальное состояние продукта — [`../current/HANDOFF.md`](../current/HANDOFF.md). Пути к исходному коду в тексте понимаются относительно корня `RW_KERNEL_MAX`.

# RW_RENDER_CONTRACTS/0.8 — SDK I1

Статус: **реализованный начальный контракт**, не объявленная стабильная ABI 0.8.0 и не готовый D3D12 provider.

- `protocol.mjs` — эталонная независимая реализация проверки JSON DTO, capability negotiation и RendererRegistry.
- `package.json`, `examples/basic_mock.mjs`, `tests/standalone.test.mjs` — SDK можно запустить и проверить **вне проекта MAX**.
- `mock_renderer.mjs` — headless recording provider для MAX-only тестов, **не изображение**, **не fallback для production**.
- `rust/` — автономная Rust JSON wire DTO (`wire.rs`, `wire_interaction.rs`) с `serde`/`serde_json`, валидацией и конформанс-тестом на общем `fixtures/box_scene.json`. SDK не импортирует RW_KERNEL, GPU или MAX. **C ABI пока не зафиксирован**.
- `rust/src/legacy_gpu_scene.rs` — карантинный транспорт совместимости с работающим 0.7 DXR plugin. Он принадлежит контрактному пакету, **не является публичным wire 0.8**, и будет удалён после подключения native raster/Beauty непосредственно к `WireSceneSnapshot`.
- Rust crates для сериализации — serde и serde_json, но **нет зависимостей от приложений или графических API**.
- `ui/renderer/render_contracts.generated.js` — генерируемая копия протокола в WebView asset root. Проверка parity обязательна; UI не импортирует файлы за пределами `ui/`.
- `scripts/demo_rw_render_contracts_08.mjs` — выполняемый независимый сценарий без окна.

Контрактные координаты: мм, правая система, Z вверх; `ViewportState.rect` — **физические** пиксели относительно surface; DPR явный; matrices column-major. DTO не содержит оконного HWND, Rust `DocumentState`, DirectComposition visual или `WebGL`-объектов.

Текущая 0.7/P20.2 runtime-поставкa не переключена на этот SDK. Подключение native raster backend и cutover — этапы I2–II. Не утверждать GPU-only proof по результатам mock.

## Cargo workspace (I5-HF1)

В полном исходном дереве MAX этот Rust SDK — **явный член единственного корневого Cargo workspace**; `Cargo.lock` общий для совместной Windows-сборки. Нельзя добавлять вложенный `[workspace]` в `rust/Cargo.toml` — это приводит к `multiple workspace roots found`. При извлечении `sdk/rw_render_contracts_0_8/` в отдельную папку crate остаётся самостоятельным и собирается `cargo test --manifest-path rust/Cargo.toml`. Независимость означает отсутствие compile-time зависимости от RW_KERNEL/RW_KERNEL_GPU/RW_KERNEL_MAX, а не собственный вложенный workspace-root в общем дереве.


## S184 — Authored shading frames (candidate)

`rw.render/0.8+authored-frames/1` is an explicit scene variant. Per mesh `authoredFrames`: `{contract:"RW_AUTHORED_SHADING_FRAME_0.1",cornerNormals:[...],cornerTangents:[...]}`. Requires `authoredUv` on same mesh, exact source corner order, 3/4 numbers per corner, finite FP32, unit and orthogonal tolerance 1e-3, exact ±1 sign constant per triangle. Existing UV and legacy variants reject frame presence. Consumers without frame execution must fail closed. See S184 delivery report.

## 5.3 scope note

Current native implementation constraints above remain valid for RC358; target extensions follow [Master Plan 5.3](../architecture/MASTER_PLAN.md), D11–D15 and the [contract index](../current/CONTRACT_INDEX.md). No blanket permission to replace this module; exact ABI changes in II reviewed before code. RT/FINAL functional optics in II, production quality in VI.

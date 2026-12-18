> **Инженерная справка модуля.** Перенесено из `engine/rw_kernel_gpu/backends/d3d12_raster/README.md` в единую `doc/` структуру 2026-11-21. Версионные статусы ниже относятся к исходному моменту разработки модуля; актуальное состояние продукта — [`../current/HANDOFF.md`](../current/HANDOFF.md). Пути к исходному коду в тексте понимаются относительно корня `RW_KERNEL_MAX`.

# RW_KERNEL_GPU 0.8 — Native D3D12 Raster (RC76)

Действующий independent D3D12 raster provider. Используется в реальном Wry / DirectComposition
viewport через `engine/rw_kernel_gpu/adapters/raster_dcomp`.
Единый device/queue/fence рендера, отдельный DComp copy/presentation device;
GPU leases с fence, без production readback. Не зависит от RW_KERNEL/MAX/Tauri.

## Production

- SOLID, WIRE, DEPTH, X-RAY, GHOST, CLAY, SOLID-WIRE, CAD overlay, Beauty.
- Beauty: linear HDR16F, Studio/HDRI, shadow/AO, DXR reflections либо SSR fallback,
  postprocess/tonemap, затем независимый CAD overlay.
- AA Beauty: OFF, SPATIAL (MSAA4 + edge reconstruction) и NVIDIA DLAA.
  DLAA: native 1x HDR + depth + motion vectors + jitter + camera ABI;
  NVIDIA Streamline `slEvaluateFeature` пишет HDR16F до Beauty postprocess.
- Показатель `nvidia_dlaa_frame_status` означает только выполненный SDK GPU frame;
  `presentCommon` требует независимой NVIDIA debug verification.
- RC65/66 Temporal AA — резервный экспериментальный код, не продуктовый AA mode.
- DLSS Super Resolution пока не реализован.

## Изоляция

`rw_raster_backend_abi.h` — versioned native POD. `RW_RENDER_CONTRACTS/0.8` —
публичный независимый транспорт; GPU device handles не входят в SDK.
Для NVIDIA используются **официальные** SDK headers, включаемые
через `RW_STREAMLINE_SDK_ROOT`, без копирования NVIDIA бинарников в Git.

## Сборка

В корне проекта единственный пользовательский сценарий:
`PREPARE_FOR_RW_PILOT.bat`. Он собирает Raster + DComp Host + DXR и
ставит shader assets и подписанные NVIDIA DLL. Native build helper
`build_raster.bat` не является пользовательской точкой входа.

Для прямой разработки shader/D3D12 сохраняются исходные GPU headers,
вспомогательные shaders и диагностические native paths, используемые GPU.
Старые отдельные QA BAT/дневники в поставку не включаются.

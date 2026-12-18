> **Инженерная справка модуля.** Перенесено из `engine/rw_kernel_gpu/presentation/wry_dcomp/README.md` в единую `doc/` структуру 2026-11-21. Версионные статусы ниже относятся к исходному моменту разработки модуля; актуальное состояние продукта — [`../current/HANDOFF.md`](../current/HANDOFF.md). Пути к исходному коду в тексте понимаются относительно корня `RW_KERNEL_MAX`.

# RW_KERNEL_GPU 0.8 / I5 — Wry-compatible DirectComposition presenter

Independent Windows presentation provider consuming only `RwPresentGpuFrameV1` GPU leases. It does **not** import RW_KERNEL, MAX, Tauri, Wry, geometry classes or WebGL.

`open` creates D3D12 queue and composition swapchain on the producer adapter; `bind_visual` is called **only** on the Wry controller STA using a borrowed `IDCompositionVisual*` (provided by Wry); Wry then commits its own composition device. `frame` synchronizes the shared producer fence, GPU-copies to swapchain and calls DXGI Present off STA. `unbind_visual` must run on controller STA and precede `close`.

Unlike I3 `CreateSwapChainForHwnd`, this presenter uses `CreateSwapChainForComposition`. On resize it preserves the attached swapchain object and updates back buffers in place. No CPU readback or second Wry WebView.

To compile on Windows: `build_dcomp.bat OUT_DIR` from VS x64 developer terminal. Actual Wry UI integration belongs to RW_KERNEL_MAX's separately versioned host adapter, never to this module.

## NVIDIA Streamline proxy (RC76)

При официальном `RW_STREAMLINE_SDK_ROOT` DComp Presenter компилируется с
поддержкой `slUpgradeInterface`. Включённая пользователем DLAA передаётся
через Host/Raster; подтверждение proxy `Present` предыдущего кадра является
runtime gate, но **не** NVIDIA debug-подтверждением `presentCommon()`.
Статус получаем через `rw_present_dcomp_nvidia_status_v1`.
Продуктовая сборка/запуск: `PREPARE_FOR_RW_PILOT.bat` в корне репозитория.

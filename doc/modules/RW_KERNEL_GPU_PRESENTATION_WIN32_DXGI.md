> **Инженерная справка модуля.** Перенесено из `engine/rw_kernel_gpu/presentation/win32_dxgi/README.md` в единую `doc/` структуру 2026-11-21. Версионные статусы ниже относятся к исходному моменту разработки модуля; актуальное состояние продукта — [`../current/HANDOFF.md`](../current/HANDOFF.md). Пути к исходному коду в тексте понимаются относительно корня `RW_KERNEL_MAX`.

# RW_KERNEL_GPU 0.8 / I3 — independent Win32 DXGI Presentation Provider

This is a **presentation adapter**, not a renderer or MAX module. It consumes a
process-local shared D3D12 texture lease and shared GPU fence exported by the
raster provider. It opens resources using a separate device on the matching
adapter LUID and performs a GPU-side copy into a DXGI flip swapchain.

- Producer retains texture+handles until `rw_gpu_raster_release_frame_v1`;
  consumer must finish (`rw_present_win32_frame_v1` is synchronous) before release.
- Pixel payload never crosses CPU; `rw_gpu_raster_debug_readback_v1` is QA-only.
- Presenter rejects stale frame sequence, mismatched format/LUID and bad sizes.
- ResizeBuffers is serialized behind its own completion fence.
- This first provider uses a plain test HWND, **not Wry/DirectComposition**;
  a future host-specific provider implements the same `RwPresentGpuFrameV1`.
- `RwPresentGpuFrameV1` contains portable numbers and opaque process-local handles.
  RW_KERNEL and MAX do not import any HWND/COM/D3D12 structure.
- Within I3 source the preview is exact pixel-size; adaptive native upscale
  and real Wry integration remain for later stages.

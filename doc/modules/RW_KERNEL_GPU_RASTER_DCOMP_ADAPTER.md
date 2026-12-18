> **Инженерная справка модуля.** Перенесено из `engine/rw_kernel_gpu/adapters/raster_dcomp/README.md` в единую `doc/` структуру 2026-11-21. Версионные статусы ниже относятся к исходному моменту разработки модуля; актуальное состояние продукта — [`../current/HANDOFF.md`](../current/HANDOFF.md). Пути к исходному коду в тексте понимаются относительно корня `RW_KERNEL_MAX`.

# RW08 I5 — Raster→DComp provider adapter

Private plugin implementation. Links only **RW_KERNEL_GPU independent raster** and **RW_KERNEL_GPU independent DComp presentation provider**. The two shared DLLs and shader DXIL files are runtime dependencies. It does not import RW_KERNEL, RW_KERNEL_MAX, Tauri or Wry headers.

Lifetime: `open → prepare (worker) → bind (Wry STA) → Wry DComp Commit → publish (worker)`, then `prepare/publish` repeat. On stale frame `cancel` releases the producer frame lease. Closing: cancel pending frame → Wry STA unbind + Commit → close. No GPU handle leak, CPU readback or second WebView.

The host's `RwRasterDrawRequestV1` is an **implementation ABI**, not an editor API. Applications must use the renderer-neutral `RW_RENDER_CONTRACTS/0.8` service, with an adapter at their own composition root.

> **Инженерная справка модуля.** Перенесено из `engine/rw_kernel_gpu/runtime/README.md` в единую `doc/` структуру 2026-11-21. Версионные статусы ниже относятся к исходному моменту разработки модуля; актуальное состояние продукта — [`../current/HANDOFF.md`](../current/HANDOFF.md). Пути к исходному коду в тексте понимаются относительно корня `RW_KERNEL_MAX`.

# RW_KERNEL_GPU / runtime (RC82-S1)

Independent C++17 frame-scheduling module. **No RW_KERNEL, MAX, Tauri, JavaScript, Wry, COM or NVIDIA dependencies.**

## Public ABI

`rw_gpu_session_v1.h` is a versioned C ABI (`0x00010000`):

- `open(callbacks)` / `close()` — render session owns its worker and lifecycle.
- `update(state)` — immutable revision metadata for scene, camera, appearance, settings and overlay. Beauty and overlay-only invalidations are independent. No per-frame editor calls.
- `set_target_fps(0|N)` — event-driven idle or a bounded continuous render rate (N ≤ 1000).
- `benchmark(milliseconds)` — renderer-owned benchmark; warmup and completed E2E stats (no JS tick).
- `stats()` — accepted/rejected, render and overlay frames, GPU/Present callback timing, E2E benchmark FPS.
- Backend callback `render(frame_request,receipt)` — synchronous render provider **on the session worker thread**.
- Presentation callback `present(receipt)` — physical display fact (or failure), may marshal to the platform STA.
- Temporal callback `settle(receipt,accepted)` — **internal acceptance of the same receipt**; after actual Present. No JS ACK.

The backend owns its immutable scene payload. Runtime `update()` receives revision metadata, not raw pointers to scene buffers; the backend adapter publishes its own snapshot before calling `update()`. Surface HWND/COM are never part of this API.

## Concurrency and lifecycle

Worker is event-driven by default. Updated scene/camera/effects triggers Beauty and cancels an in-progress benchmark. An overlay-only change does not invalidate an in-flight Beauty frame; the overlay is composited on the next opportunity. Scene/camera change during an in-flight frame rejects its temporal receipt. All callbacks execute serially on one runtime worker thread. The host must ensure the backend and presenter callback objects remain alive until `close()` returns.

`present` may dispatch synchronously to a platform-specific UI STA; the render module never handles COM/Wry. This is a **framework-free scheduler**, not a direct replacement for a platform presentation adapter.

## Stage and use

**RC82-S1:** compiled into an independent DLL, tested with a native standalone host, staged to `bin/`. **The existing MAX viewport still runs through legacy Rust/JS frame scheduling.** Do not claim production migration or 120 FPS until S2/S3 integrate the actual D3D12 provider and host surface.

Windows build: `build_runtime.bat [output-directory]`. Native host: `rw_gpu_session_smoke.exe` must be run with `rw_kernel_gpu_runtime.dll` beside the exe. Linux portable developer proof: `g++ -std=c++17 -O2 -pthread rw_gpu_session.cpp rw_gpu_session_smoke.cpp -o /tmp/rw_gpu_session_smoke && /tmp/rw_gpu_session_smoke`.

## RC82-S2 — real GPU provider + independent Win32 host

The sibling [`win32/`](../../engine/rw_kernel_gpu/runtime/win32/) module supplies a **second** complete native
host: `rw_gpu_win32_session.dll` connects the independent scheduler to the
existing **real** D3D12 raster DLL and independent Win32 DXGI presenter. Its
public C11/C++17 ABI is `win32/rw_gpu_win32_session_v1.h`; no Tauri, JS, Rust,
RW_KERNEL_MAX or Wry is imported. Calls are `open`, `set_scene` (deep copy),
`set_camera`, `set_effects`, `set_overlay`, `set_target_fps`, `benchmark`,
`stats`, `close`. The scheduler alone issues render frames.

Frame sequence: worker -> D3D12 draw -> optional grid/CAD overlay -> GPU shared
texture+fence lease -> DXGI Present -> release lease -> native receipt. The
renderer and presenter are already-independent modules; no shader or raster
implementation is duplicated. Window ownership is the caller's: do not destroy
its HWND before `close` has joined the GPU worker. The GPU scheduler itself
has no HWND/Win32 or editor reference.

**Scope boundary:** this independent Win32 host currently validates technical
Raster/Beauty, scene/camera/overlay updates and full-frame benchmark. The
DLAA/DLSS-specific camera+velocity temporal metadata and NVIDIA DComp proxy
are still serviced by the existing production Wry adapter. S2 **does not
claim** NVIDIA evaluation or temporal GPU history support on this Win32 path;
requesting its NVIDIA flags explicitly fails rather than pretending success.
A Win32 overlay update currently re-renders the underlying base (correct
output, no temporal ACK) until a native reusable-base API is exposed. These
are integration tasks for S2-B/S3, not grounds to change the working RC81-HF5
production renderer.

Windows: `win32/build_win32_session.bat [OUT]`, then
`rw_gpu_win32_host.exe <shader-dir> --smoke` with the generated DLLs beside
it. `PREPARE_FOR_RW_PILOT.bat --build` stages the host and DLLs but **does not
start** the standalone host or editor. Linux: `g++ -std=c++17 -O2 -pthread
rw_gpu_session.cpp win32/rw_gpu_win32_session.cpp
../../../tests/native/rw_gpu_win32_session_mock.cpp ...` provides a portable
mock GPU lease/presenter test, not Windows hardware evidence.

## RC82-S2B — autonomous DComp / NVIDIA temporal adapter

`dcomp/rw_gpu_dcomp_session_v1.h` is a C11/C++17 ABI without Wry, Tauri,
Rust, or editor types. `rw_gpu_dcomp_session.dll` uses the already-existing
D3D12 raster + DComp host, but the GPU worker owns the per-frame temporal
packet and Present→history-settle receipt. The caller only supplies snapshots
and does a single visual attach/commit on the owner STA. Unlike Win32 S2,
this new adapter can stage DLAA/SR camera + motion metadata, update IBL
environment assets/rotation on its worker and read actual
NVIDIA evaluated frame status; real RTX validation remains pending.
Historical S2B session report is stored outside the clean distribution; current implementation authority is the source and `doc/current/HANDOFF.md`.

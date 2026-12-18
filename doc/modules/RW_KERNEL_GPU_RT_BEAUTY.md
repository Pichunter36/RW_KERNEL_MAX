> **Инженерная справка модуля.** Перенесено из `engine/rw_kernel_gpu/backends/rt_beauty/README.md` в единую `doc/` структуру 2026-11-21. Версионные статусы ниже относятся к исходному моменту разработки модуля; актуальное состояние продукта — [`../current/HANDOFF.md`](../current/HANDOFF.md). Пути к исходному коду в тексте понимаются относительно корня `RW_KERNEL_MAX`.

# RW_KERNEL_GPU — Ray-Traced Beauty

Current implementation: shared D3D12 RT3D path + NRD 4.18.0 / NRI v191 RELAX, temporal reprojection, path tracing HDR accumulation, GPU-only presentation. The native renderer is owned by `RW_KERNEL_GPU`, not by RW_KERNEL or RW_KERNEL_MAX.

**Production build:** root `PREPARE_FOR_RW_PILOT.bat`. **Production launch:** root `STANDALONE_RUN.BAT` (RT), `STANDALONE_RUN.BAT --raster` (fallback). Internal GPU build/QA: `build_rt3d_shared.bat` (invoked by `scripts/prepare_rt_beauty_release.bat`).

Legacy RT1/RT2/RT3 proof hosts and root launchers were removed. Current C++ QA remains in `rt3d_smoke.cpp` and `tests/{rt3c2b_private_contract_portable.cpp,rt3d_temporal_contract_portable.cpp,rt3d_quality_contract_portable.cpp}`. Vendor failures and incomplete AOV history fail closed.

## 5.3 scope note

Current native implementation constraints above remain valid for RC358; target extensions follow [Master Plan 5.3](../architecture/MASTER_PLAN.md), D11–D15 and the [contract index](../current/CONTRACT_INDEX.md). No blanket permission to replace this module; exact ABI changes in II reviewed before code. RT/FINAL functional optics in II, production quality in VI.

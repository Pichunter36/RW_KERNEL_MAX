# RW_GPU_TEXTURE_RESIDENCY_1_0 — Память, кеширование, streaming

**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

## 1. Разделение уровней

Disk cache — rebuildable compressed/typed artifacts (DDS native, KTX2 portable). CPU cache — verified immutable source/compiled leases и bounded upload staging. GPU residency — реальные ID3D12Resource, descriptors, mip availability, fence lifetime. Эти бюджеты независимы; один authoritative GPU memory manager обслуживает Preview, Main Viewport, Raster, RT и FINAL, не отдельная texture-only authority. Геометрия, BLAS/TLAS, frame buffers, accumulation, AOV, denoiser, transient jobs тоже учитываются.

| State | Значение |
|---|---|
| UNRESOLVED | binding has exact ref, no verified lease |
| SOURCE_READY | exact source and hashes verified |
| COMPILED | typed artifact validated |
| UPLOAD_PENDING | admitted allocation/upload job |
| PARTIALLY_RESIDENT | subset of required mips actually allocated/available |
| FULLY_RESIDENT | all required levels available |
| FAILED | explicit diagnostic and retry policy |

PINNED / EVICTABLE — ортогональные lifetime flags, не взаимоисключающие стадии pipeline; pin count >0 или in-flight fence запрещает eviction. Failed/stale job не может заменить committed descriptor. CPU cache и disk cache имеют отдельные state/eviction; GPU state не является доказательством доступа к source.

## 2. Бюджеты и admission

Query DXGI current local/nonlocal budget (`IDXGIAdapter3::QueryVideoMemoryInfo`), monitor budget changes; use actual allocation size from `GetResourceAllocationInfo`, account committed/reserved heap allocation, alignment, descriptors and upload buffers separately. No hardcoded percentage of advertised VRAM as actual budget. Reserve headroom for nontexture users and FINAL jobs; configurable device profile and telemetry. Admission estimates peak (old allocation + new + copy staging + pending releases), validates checked arithmetic and actual budget before allocating. If denied: explicit reason; interactive user may request lower target profile/LOD, FINAL must not silently substitute. Do not promise 4K support for arbitrary number of maps based on a single 4K CPU decode limit.

## 3. Reuse, leases, synchronization

GPU cache key = compiled payload identity + compatible format/view/resource usage + device generation; sampler and material mapping independent. Reuse by exact compatible key after source access validation, avoid duplicate allocation for many material instances. Mapping-only changes update binding constants/descriptors as required, never regenerate mips or rebuild BLAS solely because repeat changes. All references lease resource until last GPU queue fence completion; replacement upload/copy and barriers complete before atomically switching descriptor generation. Maintain copy/graphics/compute queue synchronization; descriptor slots not recycled while old command lists can read them. Device loss invalidates GPU handles; reconstruct from verified compiled cache, no resource UID mutation.

Eviction uses last demand/priority/size and pin status, not just UI selection. Evict only after fences; keep artifact disk cache unless its own budget evicts it. Cache miss, decode, upload, allocation and eviction expose timings and actual bytes. FINAL snapshot pins exact source refs, compiler/profile versions and payload hash; on device loss or invalid lease fail/restart explicitly from snapshot, not current latest. Authorization rules in Resource contract apply to cache, grants and new leases.

## 4. Streaming strategy

TX.6 starts full resident typed resources with bounded cache and fence-safe eviction. TX.7 may allocate mip-tail resources (physical smaller resource) and later replace with a larger resource; account peak old+new, preserve original logical LOD, UV and sampler semantics, swap only complete descriptors, coarse-to-fine based on demand. Changing MostDetailedMip or sampler LOD on already allocated full resource does not free allocation. Reserved resources/tile mapping are later D3D12 capability gate, with per-tile mapping, packed mip tails, alignment and fence policies; do not claim streaming by only clamping sampler.

Interactive: declared quality/mip demand, request cancellation/coalescing, explicit loading/quality indicator; unavailable texture cannot masquerade as final success. FINAL: preflight all required mips and committed snapshot; stable resolution for entire job unless a different job profile is explicitly chosen. Independent target Preview/Production resolutions remain authoring settings, not automatic residency policy.

## 5. Observability and acceptance

Counters: source/compiled cache hit/miss, compiler jobs, bytes decoded/retained/uploaded, GPU actual committed/resident bytes by category, pending frees, active pins, evictions, descriptors, device budget, time-to-first/required mip, upload time, allocation failures. Stress test 20 unique 4K sets (subject to budget), shared maps across instances, repeated mapping updates, switch/reopen, pressure from FINAL/BLAS, device loss and grant revoke. Assert bounded queues and no use-after-free, descriptor races or hidden quality fallback; verify real RTX/D3D12 debug layer, Raster/RT/FINAL parity, no fictitious VRAM savings.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [Compiler](RW_TEXTURE_COMPILER_1_0.md) · [Format Registry](RW_TEXTURE_FORMAT_REGISTRY_1_0.md) · [DXGI memory budget](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_4/nf-dxgi1_4-idxgiadapter3-queryvideomemoryinfo) · [D3D12 residency](https://learn.microsoft.com/en-us/windows/win32/direct3d12/residency).

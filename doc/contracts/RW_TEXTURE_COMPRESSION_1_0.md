> Общее техническое дополнение: [04_SHARED_WORKSPACE_UX_AND_SVG_RU](artist_graph/04_SHARED_WORKSPACE_UX_AND_SVG_RU.md).

> Общее техническое дополнение: [RW_TEXTURE_BC7_REFERENCE_COMPILER_CANDIDATE_0_1](RW_TEXTURE_BC7_REFERENCE_COMPILER_CANDIDATE_0_1.md).

> RC255: актуальное владение источниками, сохранение compiled DDS и lifecycle описаны в [RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md](RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md). Исторические положения о process profile и local-only CAS заменены.

# RW_TEXTURE_COMPRESSION_1_0 — BCn, encoder profiles, quality

**Статус реализации RC234:** RC233 Cargo/isolated hardware suite PASS по сообщению пользователя. 14 форматов / 8 encodings; [TX.3B.2a optional external BC7 adapter](RW_TEXTURE_BC7_EXTERNAL_CODEC_CANDIDATE_0_1.md). Реальная сборка внешнего кодека, независимое декодирование, corpus/quality, HDR/BC6H и production staging OPEN. Нормативные требования ниже не изменены.


**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

## 1. Назначение

BCn compression is GPU-resident block encoding, not PNG/JPEG disk compression. Source bytes are retained; mip-chain generated in semantic domain before BC. BC hardware sampling on supported GPU; no full-image decompression in renderer. Lossy effects must be visible in profile metadata and quality reports. Cannot infer compression from file extension.

| Format | Block | Bits/texel at aligned base | Use |
|---|---:|---:|---|
| BC1 | 8 B / 4×4 | 4 | eligible opaque LDR, optional cutout legacy |
| BC2/BC3 | 16 B / 4×4 | 8 | legacy target compatibility |
| BC4 UNORM/SNORM | 8 B / 4×4 | 4 | scalar, signed explicit |
| BC5 UNORM/SNORM | 16 B / 4×4 | 8 | two channels, normal XY |
| BC6H UF16/SF16 | 16 B / 4×4 | 8 | HDR RGB no alpha |
| BC7 UNORM/SRGB | 16 B / 4×4 | 8 | LDR RGB/RGBA, packed data conditional |

Default format mapping per [Format Registry](RW_TEXTURE_FORMAT_REGISTRY_1_0.md). 4K full chain ~21.33 MiB BC5/7/6H, ~10.67 MiB BC1/4 vs ~341.33 MiB RGBA32F. Includes minimum one block for small mips; not measured allocation. Non-multiple-of-four base dimensions follow explicit format capability/rejection rules; no covert padding or resolution changes.

## 2. Quality profiles

| User profile | Resolution policy | Format policy |
|---|---|---|
| EXACT | explicit selected extent | reference high precision, no lossy block compression; integer exact |
| HIGH | independent target extent | typed uncompressed, precision gate |
| BALANCED | independent target extent | BC4/BC5/BC7, BC6H after HDR gate; height/IDs remain typed |
| COMPACT | independent target extent | optional BC1 opaque color, explicit lower precision only if accepted |

Target extent does not follow quality name automatically. Encoder quality (fast/balanced/thorough candidate) is distinct from storage format and bitrate: BC7 modes/settings alter time and quality but fixed block size. Profile ID/version + exact encoder options in compilation key. Initial default remains legacy until new profile accepted; desired working default BALANCED. Failure to meet quality gate → diagnostic and user/target explicit HIGH/EXACT selection, not hidden downgrade. Technical masks, fine grid/checker, smooth roughness gradients, alpha edges and normal angles may require uncompressed. No BC for IDs, default no BC for height; packed BC7 per-channel acceptance required, not guaranteed better than independent BC4.

## 3. Codec selection and integration

Primary research candidate: Microsoft DirectXTex CPU encoders for BC1–7 and DDS tooling. DirectXTex GPU BC6H/7 path uses D3D11 DirectCompute, not a drop-in D3D12 backend. No D3D11 device or second renderer in RW without separate architecture decision. Compare AMD Compressonator as alternate quality/performance reference; Basis Universal + KTX-Software for web export, not replacement for internal native BCn. No codec selected as shipping dependency yet. Pin version/tag/commit, license and notices, platform build reproducibility, offline installer behavior, CPU ISA dispatch, safety and deterministic options at TX.3. No implicit network fetch during build. Rust FFI/C++ adapter validates bounds and lifetime, no C++ exception crosses ABI, no arbitrary file paths, cancellation checked at job/mip boundaries; retain one native scheduler.

## 4. Encode and validate

Per mip: typed canonical field → transfer/quantize as required → encoder → tight blocks; deterministic ordering, edge block fill policy defined and tested for mip tails. Store bytes and exact format in compiled metadata; verify block length, all mip offsets, decoder compatibility and payload hash. Reference decode/compare per semantic; encoder output must pass quality gates and GPU sample parity. sRGB BC7 encodes sRGB bytes; hardware linearizes RGB, alpha stays linear. Normal BC5 encode signed XY mapped to UNORM or explicitly SNORM, never mix two sample decode paths. HDR BC6H requires declared sign/range, no alpha, clamp forbidden unless explicitly requested. Cache keyed by encoder build/options and full processing identity; never resave source PNG with compressed results.

## 5. Gate TX.3

Select encoder after benchmark on 13 existing procedural recipes + color/normal/height/opacity adversarial fixtures. Compare encode/decode time, CPU peak memory, payload, PSNR/SSIM/color, scalar errors, angular normal errors and frame comparison. Separate CPU/GPU measured results, no predicted FPS claims. Start BC4/5/7, HDR BC6H after import and HDR tests; GPU compression TX.8 only after profiling and native D3D12-compatible implementation. All numeric thresholds defined in acceptance manifests before release, not retrospectively fitted.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [DirectXTex](https://github.com/microsoft/DirectXTex) · [Compressonator](https://github.com/GPUOpen-Tools/compressonator) · [Basis Universal](https://github.com/BinomialLLC/basis_universal) · [KTX-Software](https://github.com/KhronosGroup/KTX-Software) · [Acceptance](RW_TEXTURE_ACCEPTANCE_1_0.md).

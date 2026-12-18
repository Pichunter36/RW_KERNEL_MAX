# RW_TEXTURE_FORMAT_REGISTRY_1_0 — Реестр GPU-представлений

**Статус реализации RC234:** RC233 Cargo/isolated hardware suite PASS по сообщению пользователя. 14 форматов / 8 encodings; [TX.3B.2a optional external BC7 adapter](RW_TEXTURE_BC7_EXTERNAL_CODEC_CANDIDATE_0_1.md). Реальная сборка внешнего кодека, независимое декодирование, corpus/quality, HDR/BC6H и production staging OPEN. Нормативные требования ниже не изменены.


**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

**Реализация RC228:** TX.1A source candidate — [candidate typed carrier](RW_GPU_TYPED_TEXTURE_CARRIER_CANDIDATE_0_1.md), 10 normalized uncompressed formats, generated registry, tight/copy layout и CPU packing. TX.1B GPU capability/sample gate, Rust execution, BCn, semantic mips and active staging remain open. Исторические отметки TX.0 ниже описывают базу стандарта, не статус новой реализации.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

## 1. Логический реестр

Стабильный RW format ID отделён от API enum. Ниже DXGI names — target mapping, а не wire enum numbers. Target capabilities проверяются через D3D12 feature support, usage/sample/filter, device caps. Не объявлять любой формат разрешённым UAV/RTV: BCn — sampled/copy resources, не обычные render targets. Все форматы typed SRV; typeless storage только при явно допустимой паре views и правилах lifetime.

| Semantic | BALANCED candidate | HIGH / uncompressed | Условие |
|---|---|---|---|
| Base Color, LDR Emission | BC7_UNORM_SRGB | R8G8B8A8_UNORM_SRGB | Alpha linear, RGB sRGB |
| HDR Emission, HDR Environment | BC6H_UF16 | R16G16B16A16_FLOAT | nonnegative RGB, no alpha; signed BC6H_SF16 only explicit |
| Roughness, Metalness, Coat, AO, Transmission, anisotropy strength | BC4_UNORM | R8_UNORM / R16_UNORM | range [0,1], high precision as needed |
| Opacity/mask | BC4_UNORM | R8_UNORM | coverage/precision gate |
| Tangent normal upper hemisphere | BC5_UNORM | R8G8_UNORM / R16G16_UNORM | XY decode, positive Z reconstruction |
| Signed unit direction XY | BC5_SNORM | R16G16_SNORM | magnitude not lost, explicit signed decode |
| Full XYZ normal/vector | explicit uncompressed | R16G16B16A16_FLOAT / R32G32B32A32_FLOAT | no implicit Z reconstruction |
| Height/displacement | R16_UNORM | R16_UNORM / R16_FLOAT / R32_FLOAT | metric error gate; no BC default |
| Packed data | BC7_UNORM | R8G8B8A8_UNORM | per-channel error, no sRGB |
| IDs | R16_UINT / R32_UINT | same | integer point, exact |

EXACT reference: RGBA32F for continuous float signals, integer IDs remain integer; no silent quantization. HIGH avoids BC loss but may quantize within approved precision. COMPACT may use BC1 for eligible opaque LDR, not automatically for alpha/normal/height. BC2/3 legacy optional. All policies require explicit versioned format resolution receipt.

## 2. Storage accounting

Uncompressed row bytes = width*bytesPerTexel; rows=height. BC1/BC4 block 4x4, 8 B; BC2/3/5/6H/7 block 4x4,16 B. For each mip `W=max(1,floor(Wprev/2))`, same H. BC row bytes=ceil(W/4)*blockBytes, rows=ceil(H/4), even 1x1 requires one block. Full payload sum `rowBytes*rows` for all levels. Checked integer arithmetic, no overflow, zero or extra levels rejected. Tight artifact layout distinct from padded D3D12 upload footprints and actual resource allocation.

D3D12 top-level BC extent restrictions must be validated against API; initially admit only base W/H multiples of 4 for BC, including rectangular images. Odd/nonmultiple dimensions use an explicitly approved uncompressed format or reject with diagnostic; do not silently pad, crop, resize or alter UV. Mip tails below four texels still block encoded. Later padded physical extents require logical extent and correct sampling/LOD, separate capability. `GetCopyableFootprints` validates actual row counts, row pitches/offsets and copy size (typical 256 B row, 512 B placement alignment; backend authoritative). Allocation via `GetResourceAllocationInfo`, not tight payload approximation.

## 3. Native carrier design

`RwGpuTextureImageV2` is a conceptual carrier name, not ABI declaration. Required logical fields: version/struct size, content identity, format ID, sample encoding, extent, mip count, validated subresource descriptors (level, extent, offset, rowBytes, rowCount, rowPitch if padded, byteCount), payload byteCount/lease. Channel routing and UV remain binding data; optional logical/physical extent only if supported. Wire uses fixed widths/endianness, ownership/lifetime, enum mapping and pointer rules reviewed by TX.1; native/Rust size/offset tests. No arbitrary DXGI values from UI, no assuming all mips RGBA32F. Distinguish tight artifact vs upload buffers.

Preserve `RwRasterBaseColorImageV1` / `RwRasterMaterialSetV8` unchanged. New typed carrier behind negotiated version and actual support for all consumers. Reject unknown format, invalid semantic/sample encoding, overlap/out-of-bounds, mismatched mip count, dimensions or hashes. No accidental reinterpretation as old V8; fallback requires explicit compatible profile selection with reported actual format. TX.1 starts typed uncompressed before BC codecs, in separate tests for Raster/RT/Preview/FINAL.

## 4. Sampling rules

sRGB SRV linearizes RGB only; data/normal views UNORM/SNORM/float. Scalar .r channel, explicit swizzle for packed data, normal decoding based on sampleEncoding, no duplicate gamma. IDs integer loads (not bilinear). HLSL shared helpers across rendering paths; existing mapping rotation/mirror/normal strength parity. HDR formats do not carry alpha unless explicit separate resource. Format admission and shader decoding tested together.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [Semantics](RW_TEXTURE_SEMANTICS_1_0.md) · [Compression](RW_TEXTURE_COMPRESSION_1_0.md) · [Microsoft DXGI format](https://learn.microsoft.com/en-us/windows/win32/api/dxgiformat/ne-dxgiformat-dxgi_format) · [Direct3D block compression](https://learn.microsoft.com/en-us/windows/win32/direct3d10/d3d10-graphics-programming-guide-resources-block-compression).

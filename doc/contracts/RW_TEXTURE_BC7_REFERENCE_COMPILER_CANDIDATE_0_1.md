# RW Texture BC7 Reference Compiler — Candidate 0.1

RC233 / S20F230 · PT.3C.2 / TX.3B.1 · source candidate. Related: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md), [compression standard](RW_TEXTURE_COMPRESSION_1_0.md), [format registry](RW_TEXTURE_FORMAT_REGISTRY_1_0.md), [BC45 compiler](RW_TEXTURE_BC45_COMPILER_CANDIDATE_0_1.md).

## Scope

Adds explicit BC7 LDR mode-6 reference encoder and decoder, stable registry IDs 13 BC7_UNORM / 14 BC7_UNORM_SRGB, shared block layout, native D3D12 mappings and independent fixture probe. No active renderer change, no automatic codec selection. BC6H, full-mode external BC7, HDR and production quality approval are separate gates. DirectXTex CPU is the primary external candidate, not a vendored dependency of RC233. Mode 6 is not an implicit fallback for unavailable external encoders.

## Input and output

| Input format | Encoding | Target |
|---|---|---|
| Rgba8Unorm | LinearColor or RgbaData | Bc7Unorm |
| Rgba8Srgb | SrgbColor | Bc7Srgb |

Other pairs rejected, including NormalXyz and NormalXy: use established normal profiles, not a color approximation. Input is a verified TypedImage carrying the full prefiltered mip-chain. No new source decode, no resizing, gamma reinterpretation or mip generation. The existing typed packer performs linear → sRGB encoding for RGB only; BC7 operates on stored code values; GPU sRGB SRV decodes RGB, not alpha. Output preserves source identity, dimensions, mip count and encoding, sets target format and exact payload length. Source identity is not a complete compilation/cache key: future TX.4 must include target, semantics, encoder ID/version/options and payload hash.

Each 4×4 block occupies 16 bytes. Base dimensions must be divisible by four in this target profile. Partial lower mip blocks replicate their logical edge texels; no additional logical texels included in quality metrics. Example 12×8 → 6×4 → 3×2 → 1×1 = 10 blocks, 160 bytes. 4096² full chain = 22,369,648 bytes, excluding allocation padding. Carrier header and mip record sizes unchanged; stable old format IDs retained.

## Reference encoder `rw.bc7.mode6.reference/1`

Explicit API `compile_bc7_reference(&TypedImage, TextureFormat, Bc7Budget, cancelled) -> TextureResult<Bc7Compilation>`; `encode_bc7_mode6` and `decode_bc7_mode6` expose the single-block reference. Decoder rejects modes other than 6, not an all-mode BC7 validator.

Mode 6: one subset, paired RGBA endpoints (7 bits/channel plus a P-bit shared across each endpoint's channels), four-bit indices, with first index encoded in three bits. Candidate pairs: component extrema, farthest source pixel pair (RGBA squared distance), constant mean. Evaluate up to 12 endpoint/P-bit combinations; quantization to nearest byte of the required parity (lower wins ties, 0 boundary handled). Integer palette interpolation uses the standard 16 weights; select nearest integer RGBA SSE index (first wins ties). For constant alpha 0 or 255 constrain both P-bits to keep exact alpha. Reverse endpoint order and invert indices when anchor index is >=8. LSB-first 128-bit packing. Deterministic order, no random seed, no external executable. Multi-axis color detail, mixed alpha, packed independent data may have high error with one subset and shared indices; no claim of optimal or visually lossless compression.

Budget checks validate source carrier and target layout before allocation, bound target tight/copy payload bytes and total block count. Each block checks cancellation; final cancellation check before returning. Bounded work (at most 12 candidates, plus fixed farthest-pair search). No partial result. Budget covers output bytes and work, not process RSS or caller-owned RGBA8 source. 4K runtime and memory performance not measured. Reference profile only; no automatic selection for BALANCED/FINAL.

## Quality and acceptance

Per mip: normalized MAE/RMSE/max absolute error for each RGBA channel relative to the **quantized input**. For sRGB RGB these are code-space metrics, not linear-light or perceptual color metrics. Alpha remains linear. End-to-end linear/float errors, BRDF response, cutout coverage after compression, corpus quality and timings are separate acceptance tasks. No thresholds selected automatically; caller sees the report and chooses profile.

Two fixed mode-6 wire fixtures exercise shared P-bits, all indices, both alpha variation and constant alpha, nonzero anchor, reversed color direction. Compared to independent Pillow 12.3.0 DDS decoder: 32 pixels / 128 channel values exact. Portable C++ fixture reader asserts same expected values. An additional exact anchor-inversion wire golden (64 channel values independently checked in Pillow) asserts encoder bytes for a descending palette in Rust. Rust tests cover fixed golden vectors, opaque/transparent constants, gradient, full mip chain, invalid formats and extents, budget and cancellation; require actual cargo execution on Windows. D3D12 probe uses fixed fixture bytes (not Rust output) across 4×4, 12×8, 260×4 for both BC7 variants, all mips point/linear. For BC7 UNORM point and alpha point use small float slack; sRGB conversion and linear sample use separate bounds (0.004). Prior HF1 BC4/5 bounds retained. BC7 hardware decode is specified bit-accurate; filtering and sRGB conversion not equated with decoder output. Actual new hardware run remains open.

## External qualification and next stage

TX.3B.2: pin DirectXTex upstream revision, license, build configuration/CPU flags and reproducible tool identity; validate full-mode output and compare reference encoder on the 13 procedural recipes plus independent stress fixtures (multi-axis RGB, mixed alpha, packed channels, gradients, tile seams). Reject absent/unqualified codec explicitly. Do not treat D3D11 GPU encoder as native D3D12 compute. BC6H needs an HDR/float source interpretation contract and separate test corpus; current normalized TypedImage packer is not HDR support. Then TX.4 cache, TX.5 staging and TX.6 residency; PT.3C.3/4 unchanged.

Public references (accessed 2026-11-29): [BC7 format](https://learn.microsoft.com/en-us/windows/win32/direct3d11/bc7-format), [BC7 mode reference](https://learn.microsoft.com/en-us/windows/win32/direct3d11/bc7-format-mode-reference), [DirectXTex CPU Compress](https://github.com/microsoft/DirectXTex/wiki/Compress).


## Corpus test contract

## Test wire RWBC7Q01

All integers unsigned LE u32. Header: ASCII `RWBC7Q01` (8 bytes), count=24. Per record: ordinal, width, height, tight BC7 bytes, expected decoded RGBA8 bytes; then exact compressed payload, then tightly packed decoded RGBA8 in identical mip/row/texel order. First 12 records 64×64, next 12 128×128, no extra bytes. Complete mip chains to 1×1; no arbitrary file paths, pointers, raw struct copies or new runtime ABI. Total ≤16 MiB. Parser rejects malformed prefix, lengths, dimensions, order and mode zero-byte; expected alpha is not constrained by wire (quality is measured, not assumed). GPU readback is independent of DirectXTex's decode implementation. Existing upload validation and budget checks apply. The report holds per-case hashes and indices; PowerShell compares wire/DLL hash before probe, creates receipt referencing CPU report, wire and GPU log hashes only after exact final probe marker. No signed proof / adversarial shared-directory protection.

## Scope and decisions

`-Qualification` is explicit workstation QA only. Current 64/128 defaults are bounded smoke corpus, not 4K quality acceptance. Code and linear RMSE are measured, no arbitrary global acceptance threshold and no assumption DirectXTex is better on every map. Per-mode histogram describes modes actually encountered, not coverage of all eight. Alpha-bearing/packed-data corpus, all-mode exhaustive goldens, scalar/normal metrics beyond the two BC4 controls, cutout coverage after compression, HDR and production render comparisons stay open. Exact independent comparison here means GPU sample parity to returned CPU decoded codes under existing tolerances, not identical BC7 bytes between encoders.

# RW GPU Typed Texture Carrier — Candidate 0.1

**RC228 / S20F225 · PT.3C.2 / TX.1A · SOURCE CANDIDATE.** Дополнение к [RW_TEXTURE_FORMAT_REGISTRY_1_0](RW_TEXTURE_FORMAT_REGISTRY_1_0.md), не новый runtime ABI, не замена V8. Реестр — `engine/rw_kernel_gpu/contracts/texture/typed_formats_v1.json`. `scripts/generate_typed_texture_formats.mjs --write` генерирует Rust enum/metadata и C++ enum/metadata. `--check` / portable QA проверяет точное соответствие. Числа ID принадлежат RW, не DXGI. Форматы и sample encodings имеют независимые stable IDs, неизвестные отклоняются. DXGI names сейчас только target metadata, не capability evidence.

## 1. Срез

`rw_kernel_gpu::typed_texture` принимает действующий `PreparedImage` (нормализованные конечные RGBA32F, linear RGB или data), явно указанные `TextureFormat`, `SampleEncoding`, `scalar_channel`, budgets tight/copy. Проверяет полный chain (до 16384 по каждой оси, 15 levels), exact source identity syntax, interpretation, encoding/format pair, count и каждый texel до выделения payload. Поддерживает NPOT и 1×N. Никакого implicit fallback, rescale, mip regeneration, channel inference. `R8/R16/R16F/R32F` получают один явно выбранный канал; `RG8/RG16` — R/G, только RgData. RGBA8/16F/32F сохраняют все четыре канала. sRGB RGB кодируется из linear, alpha остаётся linear; UNORM round-to-nearest (half-up), binary16 ties-to-even, little-endian payload. Float conversion ограничена текущим PreparedImage [0,1], не HDR/signed physical data. NormalXyzUnorm означает сохранение трёх уже закодированных компонентов, **не** доказательство unit normals, semantic mip generation или разрешение positive-Z reconstruction. Normal XY, signed direction, integer ID, HDR, metric height decode, BCn, semantic mip policies — вне TX.1A; TX.1B/2/3+ согласно плану. `source_identity` — bytes of prepared image hash, не хеш compiled payload и не право доступа. Cache identity должна дополнительно учитывать encoding/format/swizzle/mip policy/versions/hash на TX.4.

## 2. Carrier (in-process x64 candidate, little-endian payload)

`TextureHeader` repr(C), 72 bytes: u32 version=0x00010000 (TX carrier namespace, не GPU ABI), struct_size=72, format, encoding, width, height, mip_count, reserved=0; u64 payload_bytes offset32; source_identity[32] offset40. `MipLayout` repr(C), 40 bytes: u32 level,width,height,row_count; u64 offset (16),row_bytes (24),byte_count (32). Нет указателей в carrier; separate borrowed mip slice и payload lease, длины у вызывающего. Не сериализовать raw struct в RPKG/Appearance/DDS, не экспортировать как DLL ABI. `validate_carrier` проверяет версию, размер, enum pair, canonical full chain, exact lengths и budgets. Не проверяет указатель/хеш фактической памяти: это обязательство будущего consumer, не безопасность произвольного foreign pointer. C++ validator не исполняет pixel conversion. Rust owns packing. C++ layout validation independent of Rust; both follow generated registry. Не передавать V8 pointer в новый carrier и наоборот.

## 3. Tight vs copy

Для каждого mip width/height=floor(previous/2), min1. Tight rows=H, rowBytes=W*bpp, offset=previous end; byteCount=rowBytes*H. Exact chain без дыр/overlap/лишних байт. `CopyLayout` отдельно предсказывает align(rowBytes,256), align(previous padded end,512), полный padded row на последней строке (conservative bound). Не является `GetCopyableFootprints` или `GetResourceAllocationInfo`. На TX.1B actual D3D12 feature checks, device footprints, upload/SRV и sample comparison; до TX.5 production staging не переключается. GPU format support не следует из валидного carrier. Будущие BC layout используют block rows, но здесь не admitted.

## 4. QA

`node scripts/tx1_typed_texture_qa.mjs` — generated parity + portable C++ compile/run when compiler present. `cargo test --locked -p rw_kernel_gpu --test typed_texture_foundation` — Rust golden payload, layout, size/offset, malformed requests. Strict release invokes this test; DEV-FAST retains previous source checks. 7×3 R8 full chain: 3 levels, tight 25 B, conservative copy 1792 B. 4K full chain: 22,369,621 texels. 16384×16384 RGBA32F accounting > 4 GiB without allocation. D3D12 device, real GPU sample parity, compiler execution on Windows and actual shader paths remain open. No renderer runtime, Appearance, Material History, SDK or source resource changes.



**RC229 / TX.1B supplement:** [D3D12 upload candidate](RW_GPU_TYPED_TEXTURE_D3D12_UPLOAD_CANDIDATE_0_1.md) checks actual device footprints independently of the conservative copy estimate. Hardware gate open; carrier layout unchanged.

## RC231 additive candidate encodings

IDs 7 `NormalXyUnorm` (RG8/RG16) and 8 `HeightBoundsRgUnorm` (RG16 only; directional quantization). No existing format or encoding ID changes. See [TX.2B](RW_TEXTURE_ADVANCED_MIP_POLICIES_CANDIDATE_0_1.md). No active ABI changes.

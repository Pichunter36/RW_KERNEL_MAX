# RW_TEXTURE_COMPILED_ARTIFACT_CANDIDATE_0_1 — TX.4A

**RC236 / S20F233** · Source candidate · 2026-11-29. Base RC235-HF1 + measured quality-review docs. See [RW Texture Compiler 1.0](RW_TEXTURE_COMPILER_1_0.md), [RW_TEXTURE_BC7_REFERENCE_COMPILER_CANDIDATE_0_1](RW_TEXTURE_BC7_REFERENCE_COMPILER_CANDIDATE_0_1.md).

## 1. Граница

`rw_kernel_gpu::compiled_texture` — независимый CPU contract над существующим `TypedImage` (14 форматов, 8 sample encodings). Не новый renderer, registry, Material Store или source resource. `CompileRequest` задаёт идентичность производной; `CompiledTextureArtifact::seal` принимает уже готовый результат, проверяет его и перемещает payload без полноразмерной копии. `ArtifactDescriptor` + canonical request + payload — логический состав артефакта. `from_verified_parts` повторно проверяет данные относительно **независимо восстановленного** expected request. Внутренние поля owned artifact доступны только на чтение; `into_parts` явно передаёт ownership.

TX.4A не читает/пишет файлы, не сериализует descriptor в JSON/DDS, не публикует RPKG, не кеширует, не выполняет кодеки и не выделяет GPU resources. DDS DX10/metadata — TX.4B, atomic CAS — TX.4C, orchestration/authorization/single-flight — TX.4D. Existing V8, HLSL, Material History, Pilot SDK, renderer unchanged. Quality/timing receipts сохраняются отдельно от identity; их persist schema не утверждена. Нет скрытых fallback и нет автоматического выбора shipping codec.

## 2. Request

| Поле | Смысл |
|---|---|
| `source_content_sha256` | SHA-256 точных source bytes, проверенный host/lease |
| `source_descriptor_sha256` | SHA-256 versioned canonical source descriptor, включая interpretation, transfer, orientation, relevant channel/units metadata |
| `prepared_identity` | ожидаемый derivative identity из semantic compiler, совпадает с `TextureHeader.source_identity`, **не** hash actual pixels |
| `preparation_sha256` | digest versioned upstream recipe/options для decode, explicit transforms, packing; все операции, меняющие payload, обязаны быть отражены |
| `channel_schema_sha256` | digest versioned output channel schema, включая порядок и смысл lanes |
| `compiler_build_sha256` | точная идентичность trusted compiler build; conservative invalidation across builds |
| `dependencies` | до 16 дополнительных content+descriptor digests с уникальной semantic role; ordering не влияет, role влияет |
| `width`, `height` | logical extent (stored extent совпадает, TX.4A no resize) |
| `semantic`, `alpha`, `mip`, `profile` | explicit versions below; semantic/encoding/mip compatibility |
| `format`, `encoding`, `scalar_channel` | canonical registry IDs, explicit scalar lane 0..3, others 0 |
| `encoder` | kind, exact versioned encoder ID and build digest; for DirectXTex actual verified DLL digest |

Все 32-байтовые hash fields обязательны и ненулевые (zero reserved). Источник, права доступа, source UID/revision/scope — provenance/authorization host, вне compile key. Имена, paths, UI state, sampler, binding-only UV transforms, shader factors, budget, cancellation, timings не входят в key. Если mapping используется в derived operation, его canonical parameters обязаны входить в preparation digest. В TX.4A caller supplies verified metadata/digests; **не** реализованы общие канонические схемы upstream JSON descriptors/recipes, permission checks и автоматическое извлечение из lease. TX.4D обязан установить эти схемы и вывести expected prepared identity из verified lease/metadata до decode (текущий `prepare.rs::image_key` вычисляется до decode, semantic identity зависит от него, extent и policy); без доказательства этой связи нельзя обещать cache HIT без decode. `seal` trusted producer attestation, не доказательство корректного исполнения алгоритма. `seal_external` сверяет ID и digest из уже существующего `ExternalBc7Compilation`, а не автоматически обнаруживает DLL. Отдельная независимая авторизация обязательна даже при HIT.

## 3. Canonical compile key v1

Решение TX.4A: fixed binary canonical preimage, не JCS и не native repr(C). Hash = SHA-256(bytes), lowercase hex for display/storage paths in future. No locale/JSON/Unicode normalization ambiguity: all tokens ASCII; user strings/paths excluded. Integers unsigned LE. Fixed length hash bytes raw (not hex). Tokens `u32 LE length` then ASCII bytes (no terminator). Domain separator exact ASCII `rw.texture.compile/1` then NUL. No other padding.

Exact sequence:

1. Domain above.
2. Six tokens, in order: `rw.d3d12.typed-artifact/1`, `rw.texture.quality-profile/1`, `rw.gpu.typedTextureFormats/0.1`, `rw.texture.mips.area.base/1`, `rw.texture.typed.pack/1`, actual encoder ID.
3. Seven raw 32-byte digests in order: source content, source descriptor, prepared identity, preparation options, output channel schema, compiler build, encoder build.
4. Five u32: carrier version (`0x00010000`), width, height, format, encoding.
5. Six u8: profile, semantic, alpha policy, scalar channel, encoder kind, mip recipe tag.
6. Recipe parameters: none for 1,2,3,4,5,7; 6/9: min_mm,max_mm IEEE f64 LE; 8: threshold IEEE f32 LE. Finite, ordered, finite difference; -0 canonical +0 for physical endpoints. Cutout threshold (0,1].
7. Dependency count u32; each dependency sorted by ASCII role bytes: length-prefixed role token, content digest, descriptor digest. Unique role starts `a`–`z`, rest lowercase ASCII/digit/`_-.`, 1..64 bytes; `primary` reserved. Same content under different roles stays separate. Reject duplicates, don't silently merge. Artifact owner retains normalized order/zero.

Profile tags Exact=1, High=2, Balanced=3, Compact=4. Alpha None=1, Straight=2, Cutout=3, Data=4. Semantic tags BaseColor=1, Color=2, EmissionColor=3, Roughness=4, Metalness=5, AmbientOcclusion=6, Mask=7, Opacity=8, NormalTs=9, Height=10, HeightBounds=11, PackedData=12, ScalarData=13, RgData=14, CoatWeight=15, CoatRoughness=16, TransmissionWeight=17, AnisotropyStrength=18. Mip tags match TX.2 identity: LinearColor=1, StraightAlphaColor=2, ScalarData=3, PackedData=4, NormalXyz=5, HeightNormalized=6, NormalXyPositiveZ=7, CutoutColor=8, HeightBounds=9. Encoder kind Typed=1 (`rw.texture.typed.pack/1`), Bc45Reference=2 (`rw.bc45.unorm.reference/1`), Bc7Reference=3 (`rw.bc7.mode6.reference/1`), Bc7DirectXTex=4 (`rw.bc7.directxtex.a8e5dbf42909aeeb9fcf9c2ae399ae3c06737379.full_modes_serial_code_values/1`). Encoder options fixed by these IDs; new modes/options need new explicit identity, never silent substitution. Changes to byte schema/semantics must bump appropriate version. No arbitrary JSON parser or extra option bag.

Golden fixture `engine/rw_kernel_gpu/contracts/texture/compiled_key_golden_v1.json`: 601 bytes, `19aa42e6ea5faf6389fe75125233f303aaceea8c28e8fb803f7c05a287039cfb`. Independent Python-generated fixture, Node reconstruction and byte mutations; Rust tests compare actual `canonical_bytes` and SHA to fixture. This is a fixed test vector, not a production key.

## 4. Admission

Only normalized 2D full mip-chain TX.1–3 carrier. Exact candidate admits R32_FLOAT or RGBA32_FLOAT, High only uncompressed, Balanced/Compact explicit compatible format and encoder (admission is not shipping quality qualification). No HDR, integer IDs, resize, arrays/cubes, custom mips, premultiplied alpha, joint roughness recipe or new export targets in v1. Joint roughness needs explicit typed identity and mapping validation; don't smuggle it under ScalarData. Extent 1..16384; BC base dimensions multiple of four; DirectXTex max 4096 per side (existing adapter). Canonical mip0..1x1. Source extent verified by caller; no stored padding apart from last BC blocks. Encoder-format and registry encoding compatibility required. Color requires LinearColor/SrgbColor + appropriate None/LinearColor, Straight/StraightAlphaColor, Cutout/CutoutColor. NormalTs requires NormalXyz/NormalXyPositiveZ matching encoding. Height scalar R only with HeightNormalized; HeightBounds separate RG min/max; packed Data alpha role (for RG data no physical alpha), other scalar/rg data None. No reinterpretation of opacity or hidden alpha modification. Opaque consumer semantics and alpha-bearing codec quality remain open.

`ArtifactDescriptor{version=1,compile_key,payload_sha256,header,mips}`. Validate independently expected request, descriptor version, key, all header fields, actual length, full canonical row count/bytes/offsets/mips, tight and conservative copy budgets through existing `validate_carrier`. Header source_identity expected prepared identity. Payload scan rejects BC7 zero mode prefix; reference BC7 only Mode 6; normalized half/float must be finite [0,1] (negative zero accepted); R/G bounds ordered. BC4/BC5 structure guaranteed by block length, no claim of semantic correctness from bytes alone. SHA-256 detects corruption of actual payload vs descriptor; not authentication against adversarial replacement of both. Rebuilding same compile key with different payload hash must be explicitly detected by future CAS; key and payload hash **not interchangeable**. Hashing and validation synchronous bounded by admitted payload size, no async/cancellation or scratch/VRAM budget claim. No automatic repair. Do not persist native struct bytes. Quality metrics/BRDF/2K–4K timings are separate gates, neither key nor validation proof.

## 5. Acceptance and next

`cargo test --locked -p rw_kernel_gpu --test compiled_texture_artifact` — golden key, dependency ordering, field mutation, invalid requests, carrier tampering, budget limits, 14 registry formats, float/BC7/bounds negative tests, existing actual CPU typed+BC45+BC7 reference pipeline fixtures, external receipt test (mock, no DLL), alpha preservation. Added to strict Windows release gate. `node scripts/tx4a_compiled_texture_qa.mjs` independently reconstructs fixture and 601 byte mutations, version parity. SHA-256 dependency promoted from existing dev dependency to regular dependency; no new Cargo.lock package or version. Actual Rust execution remains Windows gate. No repeat DirectXTex download or D3D12 probe required for isolated CPU test. TX.4B DDS DX10 with strict descriptor parser, separate request metadata/quality receipts, then TX.4C atomic CAS, TX.4D real compile integration. No new shipping default until codec quality gates close.


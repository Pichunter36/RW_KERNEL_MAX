# RW_TEXTURE_COMPILED_MATERIAL_PACKET 0.1 — current private native ABI

Technical reference for the existing shared compiled material ingress. No alternative authoring contract. Current design and capacity changes: [06](artist_graph/06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU.md), Block II. Qualification: [current](../current/QUALIFICATION.md).

## Exact local compilation

Host verifies exact workspace lease, bundle hash, entry, descriptor, semantic and encoding. `material_workspace_compiled.rs` uses the existing compiler/CAS; deterministic order and artifact deduplication, mapping independent of compile identity. Source-only workspace references, no persisted Base64 hydration. Scene owners and dynamic programs are resolved before packet admission. Failure does not admit a partial scene; previously committed derived artifacts can remain in CAS.

| Slot / semantic | HIGH format | Encoding / mip |
|---|---|---|
| base_color / 1 | RGBA8_SRGB | SrgbColor / LinearColor |
| base_metalness / 5 | R8_UNORM | ScalarData / ScalarData |
| specular_roughness / 4 | R8_UNORM | ScalarData / ScalarData |
| coat_weight / 15 | R8_UNORM | ScalarData / ScalarData |
| geometry_normal / 9 | RGBA8_UNORM | NormalXyzUnorm / NormalXyz |
| emission_color / 3 | RGBA8_SRGB | SrgbColor / LinearColor |

Обычный HIGH не компрессирует, без automatic fallback. Scalar source R/G/B (packed RGB) записывается в R, исходный lane в compile key, GPU channel=0. Normal XYZ сохраняет полный signed direction через UNORM; workspace normal8.rgb — уже принятой +Y convention (нет implicit flip); BC5 и XY reconstruction допустимы по native ABI, но HIGH использует XYZ. Color alpha игнорируется действующим opaque material semantics; `AlphaPolicy::None` не изменяет alpha texels. 16-bit Height/Mask не присваиваются неподходящим слотам. Mapping repeat U/V, rotation, offsets, address, factor/bias/invert, normal strength используют существующие shader records; в compile key не входят. Для source colorAlpha сохраняется opaque RGB policy, не alpha-blend qualification.

## Native transport

`rw_kernel_gpu::compiled_material_packet`, `rw_compiled_material_packet_v1.h`, ABI `0x00030003`. Request 56 B, Image 104 B, map 44 B, six slots 264 B (base request records). Dynamic extension is defined by the current source headers and validators. Borrowed pointers are valid only for the synchronous FFI call. Rust validates artifact identity, carrier, semantics, mapping and budgets; native admission validates metadata, GPU allocation/format capabilities, owns immutable snapshot and fence lifetime. No legacy renderer fallback.

## Current budget

Per image max 4096 per axis, 96 MiB tight / 100 MiB copy, 128 MiB each native texture/upload allocation; aggregate tight/copy each 512 MiB; shared packet max 112 images / 20k instances. Compiler limits are independent of GPU residency. Dynamic limits and redesign requirements are in contract 06 §4.1. Exact current values are authoritative in native source. These are limits, not measured performance or GPU qualification.

## Required verification

`cargo test --locked -p rw_kernel_gpu --test compiled_material_packet`, host `tx_authoring_` tests, standard PREPARE and actual Preview/Raster/RT/FINAL parity. See current acceptance matrix.

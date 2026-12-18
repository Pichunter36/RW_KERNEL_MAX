# RW_TEXTURE_TARGET_PROFILES_1_0 — Native, Unreal, Web, interchange

**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

## 1. Profile contract

Target profile is versioned resolution of semantic requirements to formats/capabilities, not authoring identity. Source Material/Texture/Mapping and exact workspace source identity (or exact external asset reference where applicable) are target-neutral. Profile includes target ID/version, capability manifest, allowed source semantics and sample encodings, format mapping, max extent and explicit resize, mip policy, encoder profile, packing rules, color/normal convention, export container, error policy and actual output receipt. Reject unsupported required feature or require explicit approved approximation with report. No automatic change of source revision. Same source may have many compiled artifacts keyed independently.

| Target | Candidate output | Status |
|---|---|---|
| `rw.d3d12.reference/1` | RGBA32F reference, integer IDs typed | legacy baseline exists; new profile ID planned |
| `rw.d3d12.typed/1` | R8/RG8/RGBA8 sRGB or linear, R16, float | TX.1 planned |
| `rw.d3d12.bcn/1` | BC4/5/7, BC6H HDR, typed exceptions | TX.3 planned |
| `rw.unreal.texture/1` | texture source + semantic import metadata | TX.9 planned |
| `rw.web.texture/1` | KTX2 Basis/target-native variants | TX.9 planned |
| `rw.gltf.texture/1` | PNG/JPEG or KTX2 with declared extension | TX.9 planned |
| `rw.materialx.texture/1` | image assets and typed graph bindings | MAT-3/TX.9 planned |

Names are design candidates, not registered runtime IDs. Native profile never requires intermediate GLB, Unreal, KTX2 or MaterialX. GPU and export providers compile from same source snapshot independently.

## 2. Native D3D12

Use Format Registry and semantic sample decoding. DXGI support checked against device and intended resource flags. DDS candidate cache container stores exact typed mip chain; upload layout independently validated. Preview may use explicit smaller profile; FINAL chooses full required extent and profile pinned with snapshot. RPKG source stays independent. Native target is first priority and acceptance prerequisite before production assignment.

## 3. Unreal Engine

Export lossless source or agreed compiled variant with semantic metadata, sRGB flags for LDR color only, data/normal linear, normal orientation converted only once according to actual engine import convention, compression setting and intended mip generation documented. BC5 normal and BC4/7 are candidates; actual platform/engine importer decides cooked target format. Do not assume import DDS equals final GPU format or preserve original mips unless tested. Packed channel layout/physical tile mapping emitted explicitly; engine material binding adapts units. Unreal version/platform/cook configuration pinned at TX.9; no runtime plugin or dependency now.

## 4. WebGL / WebGPU and portable formats

KTX2 container with Basis Universal ETC1S for compact color, UASTC for higher quality normal/data candidates; actual transcoding target selected by runtime capabilities (BCn, ETC2, ASTC or approved typed uncompressed). Browser support is not universal; probe required compression features and sRGB support, respect memory/size budgets and actual format receipt. No assertion of all-device BC support. For normals ensure XY reconstruction policy matches shader; for packed data per-channel metrics; for height/IDs use lossless typed representation when target supports it. Transcoding target and tool version in derivative key. KTX2/Basis not obligatory in native pipeline.

## 5. glTF/GLB and MaterialX

glTF core metallic-roughness uses G roughness, B metalness; occlusion uses R, ORM optional shared image. Base Color/Emission color sRGB, data/normal linear; alpha mode and normal conventions explicit. KHR_texture_basisu only when declared supported, required/optional extension and fallback behavior follow glTF specification; no assumption that arbitrary RW packed layout or full OpenPBR material round-trips exactly. Preserve source separately from exported runtime representation. MaterialX graph/image references, color space and sampler semantics map using agreed versions (existing architecture targets MaterialX 1.39), explicit unsupported nodes/inputs. GLB and MaterialX remain independent publication profiles, no lossless authoring equivalence claim.

## 6. Gate TX.9

Pin tool versions/licenses and target capability manifests; fixtures roundtrip semantic color, channel layout, normal orientation, metric tile, alpha, UV transforms, missing capability and profile diagnostic. Compare rendered results against RW reference using approved tolerances. Record lossy approximations, actual GPU format and decoded resolution. Verify export package hashes and offline installation policy. No new web/Unreal exporters added at TX.0.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [02_UNIVERSAL_DATA_AND_CONNECTION_CONTRACT_RU](artist_graph/02_UNIVERSAL_DATA_AND_CONNECTION_CONTRACT_RU.md) · [glTF 2.0](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html) · [KTX 2.0](https://registry.khronos.org/KTX/specs/2.0/ktxspec.v2.html) · [Basis Universal](https://github.com/BinomialLLC/basis_universal).

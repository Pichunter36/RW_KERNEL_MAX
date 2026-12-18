> RC255: актуальное владение источниками, сохранение compiled DDS и lifecycle описаны в [RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md](RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md). Исторические положения о process profile и local-only CAS заменены.

**RC239 implementation update:** isolated `rw_texture_compiler` orchestration crate uses the existing Material System and GPU libraries without coupling them; verified lease before cache HIT/MISS, pre-decode canonical key, explicit codec selection and same-instance single-flight implemented as source candidate. See [TX.4D service](RW_TEXTURE_COMPILER_SERVICE_CANDIDATE_0_1.md). RC238 CAS Rust 8/8 PASS (user). Actual host integration, aggregate scheduling, disk budgets/eviction and shipping quality gates remain open. Prior status paragraphs are historical.

**RC236 implementation update:** TX.4A canonical binary compile key and in-memory validated artifact candidate implemented; see [RW_TEXTURE_COMPILED_ARTIFACT_CANDIDATE_0_1](RW_TEXTURE_COMPILED_ARTIFACT_CANDIDATE_0_1.md). Fixed LE encoding selected instead of JCS for this request. Upstream descriptor/recipe canonicalization, DDS, CAS and authorization/integration remain open. Historical TX.0 direction below retained.

# RW_TEXTURE_COMPILER_1_0 — Decode, processing, compilation

**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

**Реализация RC228:** TX.1A source candidate — [candidate typed carrier](RW_GPU_TYPED_TEXTURE_CARRIER_CANDIDATE_0_1.md), 10 normalized uncompressed formats, generated registry, tight/copy layout и CPU packing. TX.1B GPU capability/sample gate, Rust execution, BCn, semantic mips and active staging remain open. Исторические отметки TX.0 ниже описывают базу стандарта, не статус новой реализации.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

## 1. Граница модуля

RW_TEXTURE_COMPILER — логическое имя независимой подсистемы подготовки производных payload. Не создавать новый Material Store, registry, decoder или renderer рядом с действующими. Повторно использовать проверенные `TextureLease`, `TextureResourceProvider`, `resolve_texture_dependencies`, текущий CPU decoder и `prepare_inputs` с постепенным выделением общих функций. `RW_TEXTURE_ENGINE` генерирует source images, не занимается GPU residency. Compiler не знает scene graph, material history, UI или D3D12 allocation. C++ codec adapter может предоставлять только bounded encode/decode через versioned wire и diagnostics; dependency review обязателен.

## 2. Pipeline и контракты

```text
CompileRequest
  -> resolve exact source lease + permission + hash check (Host/Material System)
  -> validate descriptor + capability/profile + budget
  -> decode source, canonical orientation and source interpretation
  -> channel extraction / packing / explicit derived operations
  -> semantic mip-chain in appropriate linear/signed domain
  -> quantization / transfer encoding / format encoding
  -> validate subresources + hash payload + immutable result
  -> atomic compiled cache publication (optional)
  -> GPU native staging (separate consumer)
```

Logical request: source entry hash + verified interpretation, optional extra dependencies and hashes (packing, normal variance), semantic, channel layout, target profile+version, explicit target extent/max dimension policy, mip policy+version, format ID, encoder ID/version/options, cancellation/admission context. Physical mapping, rotation, UV offsets, shader scalar factor/bias and sampler are not compilation inputs unless an explicit derived operation uses them. All payload-changing settings in key; all binding-only settings in binding identity. Texture resize is explicit target operation, preserve aspect and deterministic rounding; never hidden on budget failure. No repeated decode from file after lease obtained.

Compiled result: actual format/sample encoding, logical extent, stored extent (if supported), mip descriptors, tight bytes, source dependency receipt, canonical compilation key, payload SHA-256, diagnostics/quality results, working/retained bytes, timings. No GPU pointer or editable source. Ranges, dimensions, mips and payload hash verified again on load. DDS or KTX2 headers are not sufficient proof of correctness. Compiler outputs immutable bytes; staging owns D3D12-specific footprints and native lifetimes.

## 3. Identity и кеш

Canonical serialization with domain separator `rw.texture.compile/1` (candidate ID), SHA-256. Define exact canonicalization at TX.4 (sorted keys, finite numeric representation, Unicode and duplicate-key policy; JCS candidate, not already implemented). Include source entry/content hash and descriptor interpretation; output profile, extent, channel selection/packing, semantic processing, mips, format, encoder build/options, all extra dependencies. Same bytes under different semantics cannot alias incorrectly. Source UID/revision/scope kept as provenance; content dedup allowed only after permission/identity verification. Do not include names, paths or UI state.

Disk cache key -> metadata + immutable payload with hash. Suggested location managed cache namespace `.rw/cache/compiled-textures/<target>/<key>` subject to Pilot cache/storage contract; no source tree writes from renderer. Atomic publish: temp write, validate, fsync/appropriate durability, atomic replace/create within cache, conflict compare; partial file never hit. Single-flight per key, bounded LRU/byte budget, cancel if no remaining demand. Bad cache → explicit diagnostic and verified rebuild; authorization failure never resolved by cache. Different encoder versions build independent keys; strict FINAL records actual payload hash even if encoder reproducibility varies. Rebuild identical key with different hash invalidates deterministic claim; non-deterministic profiles identified or disallowed for exact FINAL.

## 4. Memory/admission and scheduling

Preflight checked arithmetic for source encoded bytes, decode scratch, live pixel fields, mip chain, conversion buffers, compressed output, codec scratch, IO and upload retention. 4K RGBA32F base level alone 256 MiB, full chain ~341.33 MiB. Avoid full redundant RGBA copies for scalar data; process per mip/rows/tiles where deterministic. Budget separate from procedural evaluator and GPU allocation. Bounded jobs, cancellation boundaries, single shared native admission; interactive preview latest-only, explicit production compile not restarted by view state, FINAL pins committed snapshot. Release Pilot lock before heavy compute. Progress from actual completed work, no fake success.

TX.1 may start using existing reference RGBA32F path for input preparation, then emit typed uncompressed results. TX.2 semantic mip specialization, TX.3 codec adapter, TX.4 persistent artifact cache. Unsupported decoder/semantic/profile/budget -> structured diagnostic; no automatic silent fallback. TX.5 joins both embedded legacy and revision-backed staging. No new persisted Appearance until downstream readers and tests support it.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [Resource](RW_TEXTURE_RESOURCE_1_0.md) · [Mip Policy](RW_TEXTURE_MIP_POLICY_1_0.md) · [Format Registry](RW_TEXTURE_FORMAT_REGISTRY_1_0.md) · [Compression](RW_TEXTURE_COMPRESSION_1_0.md).

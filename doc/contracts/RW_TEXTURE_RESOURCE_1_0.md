> Общее техническое дополнение: [RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU](RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md).

> Общее техническое дополнение: [RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU](RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md).

> Общее техническое дополнение: [RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU](RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md).

> Общее техническое дополнение: [RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU](RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md).

> Общее техническое дополнение: [RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU](RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md).

> RC255: актуальное владение источниками, сохранение compiled DDS и lifecycle описаны в [RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md](RW_TEXTURE_PROJECT_STORAGE_1_0_RU.md). Исторические положения о process profile и local-only CAS заменены.

# RW_TEXTURE_RESOURCE_1_0 — Source, UID, revisions, metadata

**RC248 amendment (TA.2d partial):** ordinary Material Preview and thumbnails with workspace-only maps now use source-only IPC, exact managed-domain lease, compiler/CAS and common typed native draw/upload/SRV/reuse in the existing renderer (source candidate). Legacy-only/mixed and managed viewport Raster/DXR/FINAL remain V8. Scene limits and Appearance/0.15 unchanged. No hidden fallback, no Pilot changes, no shipping 2K/4K qualification. See [current handoff](../current/HANDOFF.md). Windows/Cargo/MSVC/D3D12 acceptance OPEN.


**RC247 amendment:** double-click Assign/Replace via existing action; CURRENT preserved after thumbnail. Common typed packet + six-slot workspace compile adapter source candidate, no active native draw or new scene schema. Existing V8 limits stay until all consumers switched. See [TA.2c contract](../contracts/RW_TEXTURE_COMPILED_MATERIAL_PACKET_CANDIDATE_0_1_RU.md). RC246 user works. Pilot unchanged.


**RC246 (действующая реализация TA.2b):** workspace-source union Appearance/0.15 на диске (bundleKey + Output, semantic/encoding + imageSha256 + descriptor), без dataBase64 для новых workspace-карт. Legacy PNG unchanged; no migration. Проверка точного bundle при SAVE и OPEN; временная проверенная materialization в существующий V8 runtime, не окончательный typed ingress. 1024/256 KiB/512 KiB пока сохраняются; direct local leases + common typed Preview/Raster/DXR/FINAL + 2K/4K обязательны для завершения TA.2. [07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU](artist_graph/07_RESOURCE_LIBRARY_AND_REUSE_CONTRACT_RU.md). Исторические ограничения RC245 ниже не отменяют этот новый persisted формат. Pilot не меняется.

**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

**RC244:** разделы 1–4 актуализированы решением владельца; [06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU](artist_graph/06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU.md) имеет приоритет над прежними publication-кандидатами.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

**RC245 compatibility candidate:** assignment can explicitly import exact saved workspace PNG into existing scene asset schema, deduplicated by PNG+encoding, with documented existing limits. This is NOT a new resource, registry, persistent source reference, or final typed path. Original `.rwptset` remains authoritative for authoring; scene copy is immutable and independent. Final TA.2 requirement (no embedded source copy for workspace reference, common typed consumers) below remains mandatory. See [01_SHARED_SEMANTIC_ARCHITECTURE_RU](artist_graph/01_SHARED_SEMANTIC_ARCHITECTURE_RU.md). No migration or Pilot change.

## 1. Authority и идентичность (RC244)

Внутренние текстуры RW_KERNEL_MAX принадлежат собственному workspace. SAVE использует существующий Pilot managed-domain API, не Resource Registry. Pilot Generic Resource Contract 0.3 / RPKG 0.1 остаются неизменными и применяются при PUBLISH готового межпрограммного ассета (GLB + materials + textures), а не внутренних карт. Не регистрировать `PROCEDURAL_TEXTURE_SET` или `TEXTURE_IMAGE` для локального авторинга.

Source: импортированное изображение или procedural Recipe/Instance/baked set. RC244 сохраняет именованный immutable `.rwptset`; точная локальная ссылка — bundle SHA-256 + output ID в контексте собственного workspace. Имя и thumbnail не являются адресом. Старые bundles читаются без миграции. Не вводить второй registry. Историческая модель RC227–243 publication отдельных карт отменена для внутреннего авторинга.

## 2. Source metadata

Локальная запись: bundle key, output ID, entry SHA-256/length, name, recipe/provenance, width/height, bit depth, source encoding, color space, channels, alpha policy, semantic, normal convention, optional metric tile/height range. Generation provenance: recipe ID/hash, instance parameters, seed, resolution, evaluator/profile, output ID, generation fingerprint. Не изменять исходник при компиляции; unknown required metadata → reject. PNG static subset; TIFF/EXR и прочие decoder capabilities остаются planned. Для готового внешнего RPKG применяются его существующие identity, revision, scope и grant правила.

## 3. Binding и lease

TA.2: persisted material binding должен содержать точную workspace output reference + slot/channel + mapping/factor/bias/strength, не Base64. Один Appearance/History authority; все consumers обязаны поддерживать новый формат до активации. RC244 local lease adapter переиспользует существующий `TextureResourceProvider`; синтетический внутренний reference используется только внутри compiler adapter, не Pilot UID и не сохраняемая привязка. RC244 — transient Base Color preview, НЕ persistent assignment. Старые embedded документы остаются читаемыми. Undo/Redo хранит ссылки и параметры, не копии bytes. Проверить workspace access, bundle и entry hash до lease, в том числе при cache HIT; missing → explicit failure, no fallback.

## 4. Жизненный цикл

Generator → Live/Draft inspection → optional Full Resolution inspection → SAVE (автоматический bake, validate, write, readback) → workspace catalog → material output selection. Никакого Publish между SAVE и назначением. TA.2 включает transactional persistent assignment, TA.3 — atomic Apply Texture Set, одна операция Undo. Save/Open проверяет граф зависимостей; untextured substitute не считается успешным FINAL. PUBLISH готового переносимого RPKG — отдельный будущий экспортный workflow, не внутренняя операция текстурного редактора.

## 5. Производные представления

Compiled texture — rebuildable artifact, не новая source revision. Cache key включает source entry hash + metadata interpretation + effective processing + target + compiler/encoder versions/options. Source ref/hashes проверяются при доступе даже при cache hit; content dedup не расширяет permissions. Disk cache DDS/KTX2 — производные контейнеры; UI thumbnails отдельный disposable cache. Содержимое кеша не включать в Undo, project document или RPKG без явного target publication. Для exact FINAL pin compiled payload hash и profile. Лимиты декодирования, archive entry paths, size/hash, zip bomb, duplicate keys, overflow проверять до выделений.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [RC227 binding candidate](RW_MATERIAL_TEXTURE_REFERENCE_CANDIDATE_0_1_RU.md) · [PT contract](RW_PROCEDURAL_TEXTURE_CONTRACT_0_1_RU.md) · [Compiler](RW_TEXTURE_COMPILER_1_0.md).

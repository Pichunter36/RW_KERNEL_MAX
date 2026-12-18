# RW_TEXTURE_SYSTEM 1.1 — technical source and registry reference

Current source semantics; Master Plan 5.3 supersedes all earlier authoring decisions. See [Master Plan](MASTER_PLAN.md).

## 1. Границы и инварианты

- Один логический TextureID, не зависящий от имени, пути, расположения в каталоге, хеша байтов, формата DDS или типа владения. Материалы и Graph обращаются к ID через registry. Renderer получает immutable resolved revision + artifacts, не путь к файлу.
- EMBEDDED/LINKED описывают владение исходником, SCENE/LIBRARY — область ресурса, Imported/Procedural/Edited/Graph — происхождение. Эти измерения независимы. Recipe не третий storage provider. COMPACT — отдельная политика хранения, не синоним LINKED. HIGH/BALANCED — профиль GPU, не владение.
- Library — внутренняя библиотека RW_KERNEL_MAX для сцен одного Pilot project. Не Pilot Project Library, не Resource Registry, не публикация текстур. SAVE в workspace; PUBLISH только готовый переносимый ассет по существующему RPKG-контракту. Экспорт автономен, не требует внешних абсолютных путей или внутреннего DDS как формата interchange.
- Не создавать второй texture engine, GPU renderer, compiler, CAS, store или отдельный browser для каждого source kind. Общий Typed Material Packet (RC255 ABI 0x00030002), семантические mip, BC4/5/7, material mapping и FINAL snapshots сохраняются.
- RC255 сохраняет `.rwptset` и project DDS, но logical identity всё ещё привязана к bundle/output, одна managed сцена `document.json`, catalog sidecar по bundleKey, абсолютный LINKED path, ограниченная проверка зависимостей. Не считать T3.1 реализованным.

## 2. Сущности и authority

| Сущность | Ключ | Владелец и назначение |
|---|---|---|
| TextureRecord | TextureID (opaque, stable) | displayName, scope, folderId, activeRevisionID; scene scope содержит sceneId |
| TextureRevision | RevisionID | immutable источник/ожидаемый hash, decoded metadata, semantic interpretation, compile policy, provenance |
| TextureSource | SourceID | EMBEDDED blobHash или LINKED locator + expected digest; исходные байты, не renderer |
| SourceBlob | contentHash | неизменяемые оригинальные байты; общий project storage, dedup; `.rwptset` допустим как нижний слой |
| CompiledArtifact | CompileKey + payloadHash | DDS + verified descriptor, compiler/encoder versions, format, mips, semantic, lane; производный |
| TextureSet | SetID + SetRevisionID | упорядоченные role→TextureID; Recipe provenance и outputs, не копия карт; общий/scope-consistent |
| SceneTextureRef | SceneID + TextureID | membership, включая unused; не копия источника |
| Folder | FolderID | scope, parentId, displayName; одна папка на ресурс, отсутствие циклов |
| Binding | MaterialID + inputID | TextureID, channel, mapping, value transform; отдельный параметр использования |
| Dependency/lease | owner + revision + generation | scene saves, graph inputs, sets, undo/redo, jobs, GPU and FINAL lifetimes |

Идентификаторы проектные; конкретные persisted schema/IPC утверждаются внутри T3.1 до реализации, не считаются совместимыми с /0.15. TextureID уникален в проекте, scope scene содержит ownerSceneID. Library membership — scope logical record, не отдельная копия. Один source может обслуживать много TextureID и ревизий. Compiled dedup по фактическому compile key, не имени/папке/ID; profile, interpretation, channel, extent, mip policy, encoder version участвуют в ключе; locator, rename, UV и scope не меняют его. Hashing original bytes ≠ semantic pixel identity; не объединять разные интерпретации не проверив metadata.

## 3. Source Provider

Логический интерфейс Rust (названия концептуальные): `resolve(TextureID, revision policy) -> ResolvedTexture`; `describe(sourceRef)`; `read_exact(sourceRef, budget, cancellation) -> typed source`; `get_artifact(resolved, semantic, lane, profile)`; `stage_source(intent)`; `verify_revision`.

EmbeddedSourceProvider читает managed blobs через domain I/O. LinkedSourceProvider использует author-approved read-only locator, проверяет expected SHA-256, canonical path и bounds; отсутствие оригинала не препятствует использованию проверенного project DDS для той же ревизии. Decoder Registry выбирает по проверенному содержимому, не только extension. Source Provider ничего не знает о материальном UI и не владеет renderer. Runtime consumers получают одинаковую структуру, исключая ownership-условия в shader/renderer/graph. Запись внешнего файла только по отдельной Make External/Export с явно выбранной целью и проверкой overwrite; никакой managed delete по внешнему пути. Symlink/reparse, canonical paths и escape из named root должны проверяться; host grants определяют доступ, UI не выдаёт сам себе права.

Locator варианты: absolute; project-relative с явной базой project root; named root (`@MATERIALS/Metals/steel.png`) с project-level mappings. Относительные пути не считаются разрешением на чтение произвольного диска; подтверждать root и нормализовать путь. Root mapping на другой машине — настройка разрешения, не изменение идентичности. RC255 пока только absolute.

Состояния: AVAILABLE (exact digest), CHANGED (не принимать молча), OFFLINE (source недоступен, нужный artifact verified), MISSING (нет доступного источника и нужного артефакта), отдельный COMPILE state (NOT COMPILED/COMPILING/COMPILED/STALE/FAILED). OFFLINE может быть пригоден для одних вариантов и не пригоден для других. Renderer не перекомпрессирует из lossy DDS, не выбирает незаметный другой профиль. Missing отображается явной диагностической текстурой в интерактиве; FINAL/export блокируется, если exact required data отсутствует. Ошибка источника не закрывает редактор. Синтаксически несовместимый документ — отдельный диагностический отказ с безопасным созданием новой сцены, без автосноса.

## 4. Операции над источником

| Команда | Семантика | ID/revision |
|---|---|---|
| Replace Source… | E→E, E→L, L→E, L→L; новый файл, тип владения, проверка всех consumers | ID тот же; новая revision |
| Relink… | Другой путь к тем же байтам; несовпадение digest требует Refresh/Replace | ID тот же; новая locator revision, CompileKey прежний при точном совпадении |
| Refresh Source | Явно принять изменение внешнего файла | ID тот же; новая revision и artifacts |
| Embed Source | Скопировать exact внешний original в проект | ID тот же; новая revision ownership; reuse artifacts |
| Make External… | Сохранить exact оригинал в новый внешний файл, проверить readback, переключить locator | ID тот же; новая revision; старый blob освобождается только когда unreferenced |
| Duplicate | Независимый logical ID; COW immutable data | новый ID, общие байты до edit |
| Edit / Save Revision | Неразрушающая обработка; LINKED не перезаписывается по умолчанию | тот же ID при явном global edit; новый embedded результат или explicit export |
| Save As / Make Local | Независимый вариант | новый ID |

Replace Source отличается от Replace Map: первая команда изменяет ресурс для всех follow-active потребителей, вторая меняет binding одного слота. Семантическое несоответствие не подменять автоматическим reinterpret; проверять набор каналов, тип, dimensions, normal convention, profile, все используемые варианты. Mapping и constants остаются прежними. Если набор не содержит часть ролей, Apply Set сохраняет отсутствующие привязки; неподдержанные карты остаются в set. Set changes атомарны, не удаляют независимые карты. Set может содержать mixed EMBEDDED/LINKED; aggregate UI показывает MIXED, а per-map точный статус.

## 5. Сцены и библиотека

MATERIAL — только карты выбранного материала, с указанием конкретных slots; не отдельное storage. SCENE — membership текущей сцены, включая unused/imported, sets, graph dependencies и library refs. LIBRARY — общие ресурсы проекта независимо от выбранной сцены/материала. Material selection не является условием Browse, Import или Library operations. При выборе материала из другого workspace сохраняется TextureID selection где уместно.

Move to Library: scope scene→library, тот же TextureID, сохранить scene membership, не копировать bytes; выбрать target folder. Copy to Library: новый ID; старый scene ID остаётся. Use in Scene: создать membership; Assign Map/Set может атомарно создать membership и binding. Make Local: создать scene-owned ID, перенаправить только ссылки текущей сцены (все её bindings/graph/set consumers в явно выбранной области), другие сцены не затронуть; первоначальные source bytes/artifacts COW, embedded/linked ownership не меняется автоматически. Если нужна независимость от внешнего файла — отдельно Embed. Не допускается library set с зависимостью от недоступного другим сценам scene-only ID: при Move/Copy промотировать или fork все необходимые зависимости в одной операции; не делать silently. Remove from Scene доступно, когда в этой сцене нет consumer; при наличии — явное подтверждение unassign/detach, не глобальное удаление. Library archive скрывает запись, не ломает существующие связи.

Multi-scene blocker RC255: перед утверждением cross-scene behavior нужен стабильный SceneID, authoritative manifest сохранённых сцен и доступ ко всем dependency manifests через существующий Pilot domain. Не изобретать вторую scene-систему или считать один document.json набором сцен. Если discovery других сцен неполное, глобальные destructive operations должны fail closed; можно просматривать и добавлять library records, но нельзя обещать полноценную межсценовую приёмку. Registry shared across all kernel scenes; не глобален между Pilot projects. При одновременных сессиях commit CAS generation/lock защищает lost update; открытые сцены получают invalidation либо проверяют revision при следующем resolve/reload.

## 6. Атомарность и History

1. Capture intent, expected catalog generation, affected IDs, access scope. Resolve full dependency closure (включая inactive saved scenes). Show affected scenes/materials/graphs; if unknown, block global edit/delete.
2. Stage source and canonical variants, compile required semantic/channel variants, verify hashes and budgets. No active pointer mutation before success; old revisions remain leased.
3. Persist immutable artifacts and metadata first; publish new registry manifest/active pointer through existing transactional/compare-and-swap authority. Если Pilot domain API не предоставляет atomic rename/CAS, определить проверяемый journal + recovery protocol либо согласовать расширение; не обещать atomic multi-file writes на существующем API. Concurrent writes conflict, never silently win.
4. Commit one history entry, invalidate preview/thumbnails/residency by resolved revision; mapping-only and rename no compile. On failure keep previous manifest active; staging orphans collected safely.
5. Scene-level Undo/Redo — binding/local revision. Library-level history separate from scene history; UI explicitly labels scope. Global replacement never unexpectedly undone by another scene's Ctrl+Z. FINAL pins exact revision/artifact hashes and leases independently of follow-active. Scene save records exact dependency receipt + logical references for verification; reopened active-library bindings follow explicit policy; compare and report changed shared revisions, not silent corruption. Draft preview cannot mutate committed source or FINAL.

Delete Embedded = remove logical record + reclaim owned blobs/DDS only if no remaining reference. Unlink External = remove logical record + reclaim owned DDS/metadata, NEVER delete external original. Remove from Folder = move to root/Unsorted, no file deletion. Folder delete requires move contents to parent/Unsorted (no cascading deletion by default). Clean Unused = plan/list bytes and dependencies, confirm, reclaim unreferenced project files only; incomplete index → no physical removal. Include saved scenes, active scenes, sets, graphs, history, pending transactions, renderer/FINAL leases; do not rely solely on UI counts. Previous revisions may pin original; report retained bytes separately. Delete operations not casually undoable after GC; confirmation explains permanence. Archive and membership changes undoable.

## 7. Catalog, folders and Texture Sets

Folders virtual, stable IDs, nested, rename/move never changes file paths. Default simple root + Unsorted, no mandatory taxonomy. One canonical folder per item in its owner scope; Library references in scene may have scene-local grouping metadata without changing library folder. Type filters (Color/Data/Normal, Image/Set), ownership, origin, used/unused, status, archived independent of folders. Search name/path/semantic across entire scope, not page-local; sort Name default, optional resolution/size/date/usage. Selection survives filter refresh by ID when visible; clear or explicitly retain hidden selection, never apply to invisible stale target. No extra permanent tags/smart collections in first block. Set is independent logical resource, ordered role refs; supports imported and generated mixed maps. Folder grouping ≠ PBR Set. Set row expand maps, viewer selects whole set by default for 3D, selected map for 2D; unsupported outputs still inspectable. Recipe association revision-backed, parameters retained; Edit Generator produces new revision or Save As, no implicit overwrite.

## 8. Storage and compression

Retain current managed storage where possible: `textures/production/`, `textures/compiled/`, `textures/catalog/`, `textures/settings.json`; add versioned registry/scene-membership/dependency manifests rather than another duplicate store. Physical path structure is implementation detail, never a UI hierarchy. Existing `.rwptset` contains immutable source/recipe or exact linked locator; compile artifacts may be project CAS shared across IDs. Stage import/save/edit/refresh before publish. Project default HIGH/BALANCED applies only to newly created revisions or explicit recompile batch; per-resource override pinned. Existing artifacts never implicitly rebuilt due to setting change. UI shows requested vs actual format, mips, payload bytes, source bytes, storage type and availability; MIXED/STALE truthful. Source/Compiled/Compare/Difference/Mip viewer operates on exact artifact and semantic reconstruction, no fake PNG comparison. Live draft uncompressed/fast where appropriate, compile on committed save. Preserve high-precision authoring originals; COMPACT source reduction deferred until graph/recovery acceptance, explicit and irreversible if lossy. NPOT BC block edge padding/layout and quality/performance 2K/4K remain qualification gates. Current 16 images / 512 MiB packet and other budgets not removed by architecture.

## 9. Module boundaries

TextureRegistry (logical identity/revisions), TextureCatalog (query/folders/scope), TextureSourceProvider (embedded/linked), TextureDependencyService (cross-scene references/leases), TextureArtifactStore (project DDS + local CAS), existing TextureEngine (typed ops/graph), TextureCompiler (semantic mips/codecs), GPU provider (native admission/residency). Registry is not RW_PILOT Resource Registry. JS views/commands use authoritative Host/Rust; no local mutable shadow store. Shared APIs same for Material Editor, picker, future graph, import/export. New crate optional only if actual separation needed; prefer reusing existing code.

Current acceptance: [QUALIFICATION](../current/QUALIFICATION.md).

## 5.3 scope note

Current native implementation constraints above remain valid for RC358; target extensions follow [Master Plan 5.3](MASTER_PLAN.md), D11–D15 and the [contract index](../current/CONTRACT_INDEX.md). No blanket permission to replace this module; exact ABI changes in II reviewed before code. RT/FINAL functional optics in II, production quality in VI.

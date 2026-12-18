> **RC244 — SUPERSESSION:** для внутреннего авторинга обязательны [06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU](artist_graph/06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU.md) и [Texture Resource 1.0](RW_TEXTURE_RESOURCE_1_0.md). Все нижеприведённые требования к регистрации отдельных Recipe/Instance/Set/Image, publication, Pilot UID и persisted ResourceRef для внутренних текстур являются историческим проектом, не действующим workflow. Генератор, математические контракты и проверка данных сохраняются. SAVE только в workspace; PUBLISH только готовый переносимый ассет. TA.2 определяет persisted local output binding.

# RW Material Texture Reference 0.1 — PT.3C.1

**Статус:** SOURCE CANDIDATE / CPU preparation, not persisted Appearance ABI. RC227 / S224. Не заменяет `rw.kernel.max.appearance/0.1–0.14`, `rw.texture/1.0`, `rw.material/1.0`, RWResourceRef или RPKG. До полного cutover новая форма не допускается в Save/Open и действующий GPU staging.

## Входной контракт

`RevisionTextureBinding` (Rust, `engine/rw_material_system/src/revision_binding.rs`) — компактный candidate input одного семантического слота, а не второй Material Store. Пример:

```json
{
  "contract": "rw.material.textureReference/0.1",
  "reference": {"scope":"LIBRARY","libraryUid":"lib_fixture","resourceUid":"res_ptimg_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","acceptedRevision":1},
  "contentHash":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "pngSha256":"sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  "input":"base_color",
  "semantic":"baseColor",
  "encoding":"srgb8.rgb",
  "channels":"rgb",
  "width":1024,
  "height":512,
  "repeatSizeMm":[200,100]
}
```

Это схема примера, хеши условные. `reference` использует существующий `PinnedTextureRef` SDK; SELF без libraryUid, LIBRARY с libraryUid, exact acceptedRevision >0. Текущий provider допускает только `TEXTURE_IMAGE` r1 с `res_ptimg_*`; будущие ревизии требуют отдельной реализации provider. Два SHA-256 различают package identity и PNG bytes. Запрещены произвольный путь, PNG bytes, Base64 и дополнительные поля верхнего уровня. Input/semantic/encoding/channel проверяются как единое сочетание. Color и Normal RGB; скалярная data8.r — r; packedData data8.rgb — выбранный r/g/b. DATA16, Height и Mask пока вне этого профиля. Размеры 1–4096; repeat U/V 0.1–100000 mm как в source recipe. На этом этапе только исходный tile size, без override. Не ограничивать это значение молча до диапазона старых bindings 1–10000 mm.

## Исполняемая граница

1. JS формирует candidate из проверенного read-only image row. Ни каталог, ни JS receipt не являются authority для commit.
2. `rw_pt_image_check_binding` принимает только material-editor window и использует существующий CPU admission. Native материализует exact SELF/LIBRARY revision через `image_pinned_ref`, проверяет canonical RPKG и PNG hash. Повторно сравниваются scope, revision, descriptor hash, semantic, encoding, extent, physical tile и hash PNG с candidate.
3. Native `VerifiedImageProvider` предоставляет `TexturePayload` через уже существующий `TextureResourceProvider` и Arc immutable bytes. `CheckedProvider` проверяет соответствие candidate, затем существующий `resolve_texture_dependencies` проверяет entry hash и выдаёт lease. Не использовать blob URL, browser decode или Base64 как source.
4. `RevisionTextureBinding::prepare` строит временный `Material` с `rw.mapping/1.0`, UV0, metric-m, repeatSizeM = repeatSizeMm / 1000, default repeat, zero offset/rotation. Существующий `prepare_inputs` декодирует PNG, переводит color в linear RGB, формирует area mip chain. Не вычисляет освещение и не отправляет GPU packet.
5. CPU receipt `rw.pt.materialInputCheck/0.1`: candidate, `fingerprint` (prepared-input identity, не production material ID), `mipCount`, `retainedMipBytes` (RGBA32F mips only). Encoded PNG <=80 MiB, decoded budget 512 MiB. Дополнительная память пакета и transport не входит в этот показатель. No cache; результат и lease освобождаются после receipt. Cancel отслеживается до/после decode, не внутри decoder/mip loop. Late results не допускаются в UI.

## Следующий обязательный cutover

Не сохранять candidate в отдельной sidecar или неисполняемом поле Appearance. Сначала общий native staging adapter для legacy embedded и pinned resource payloads; проверить native V8 extent/byte budgets, mapping range, render Preview/Main/RT/FINAL и residency. Затем новый версионированный asset source union в Appearance (legacy embedded vs exact ResourceRef), совместимый старый load, транзакционный Host assign и Save/Open. История содержит ссылки и mapping, не bytes. Удаление/замена, duplicate, shared mapping и undo/redo используют одну authority. Missing/revoked/wrong revision — явная диагностика, никаких latest fallback или молчаливого untextured render. FINAL pins committed leases. Старый Appearance/0.14 продолжает работать без eager migration. Новую версию не объявлять frozen до реализации всех читателей и тестов. Multi-output assign только после однослотового E2E. Thumbnail/cache и batch resource publication/recovery остаются отдельными gates.

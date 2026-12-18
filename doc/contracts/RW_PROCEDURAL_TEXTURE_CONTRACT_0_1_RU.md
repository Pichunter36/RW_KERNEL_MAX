# Native procedural texture — compiler reference

Existing native recipe implementation reference only. No saved authoring contract or legacy reader is approved by this document. Current registry/engine source is authoritative; Artist Graph 5.0 defines target authoring.

## 1. Назначение и границы

JSON-first конструктор самостоятельных параметрических 2D-текстур. Рецепт — типизированный ориентированный ациклический граф. Один экземпляр генерирует один или несколько согласованных выходов. Рабочие пространства Parameters / Textures / Graph работают с общими командами Host; Graph Canvas один, вычислительные домены Texture Graph и Material Graph различны.

0.1 — baked texture2d; никакого доступа к mesh, scene selection, camera, time, BSDF, lighting, system calls, network, file paths, произвольному JS/HLSL/Rust, рекурсии. Live 2D/3D field в shading, mesh-dependent bake, displacement geometry и opacity execution — отдельные будущие профили. Тяжёлая математика, декодирование, обработка и генерация только в Rust/native backend, JS не является evaluator или validator authority. Никакой второй материальной системы.

## 2. Модель сущностей и владение

| Сущность | Владелец | Содержание |
|---|---|---|
| Recipe | Texture Engine / provider | Версионированная конструкция DAG, параметры, зависимости, выходы |
| Instance | Texture Engine / provider | Pinned Recipe + overrides + seed + physical tile + bake profile |
| Generated Set | Texture Engine / provider | Immutable receipt, pinned inputs, набор output refs и hashes |
| Texture Image | Texture resource provider | Исполняемый image payload + metadata (`rw.texture/1.0` при совместимости) |
| Texture Binding | RW_MATERIAL_SYSTEM | Pinned accepted image ref, mapping, channel, strength и др. |
| Layout / labels | Editor preferences / recipe presentation | Положение узлов, подписи, UI metadata, не execution state |

Recipe/Instance/Generated Set — логические типы ресурсов, а не три независимых графа. Instance — единственная авторитетная совокупность параметров генерации; Generated Set — неизменяемый результат конкретной генерации. Binding не зависит от mutable Instance. Preset — именованный набор overrides, не новый op и не дубликат графа. Изменение Recipe не обновляет существующие Instances автоматически.

## 3. JSON grammar и типизация

Все документы UTF-8 JSON object, schema discriminator обязателен. Field names camelCase; неизвестные поля, повторные ключи, неподдерживаемые enum/op/schema versions, нечисловые NaN/Inf, числа за установленными пределами отклоняются. JSON parser обязан обнаруживать duplicate keys до превращения в map. IDs локальных узлов/портов/параметров/output: ASCII `[A-Za-z][A-Za-z0-9_.-]{0,63}`, case sensitive, уникальны в своей области. Resource UID — формат Pilot, не local node ID. Стабильный ID не переиспользовать для иной семантики. Op — exact `name@positive_integer`, без alias/latest. Поля, помеченные optional, могут отсутствовать, null не заменяет отсутствие.

### 3.1 Types / rates

| Тип | Представление / семантика |
|---|---|
| U.bool / U.int / U.float | bool / signed i32 / конечный binary64 для wire, преобразуется в f32 для execution с проверкой диапазона |
| U.vec2 / U.vec3 / U.ivec2 | массив ровно 2/3 float или 2 i32; units по port contract |
| U.color3 / U.color4 | linear-sRGB, 3/4 компоненты; straight alpha 0..1 |
| U.enum | string из объявленного закрытого множества конкретного port/parameter |
| U.ramp | array объектов `{position,color}`; 2..64 stops, строго возрастающий position 0..1, color U.color3 |
| U.imageRef / U.recipeRef | typed dependency handle, не путь и не произвольный object; только pinned refs из recipe dependencies |
| F.float / F.vec2 / F.vec3 | sampled field на единой W×H сетке, f32 scalar/vector; signed/неограниченные промежуточные значения разрешены, finite |
| F.color3 / F.color4 | sampled linear-sRGB color; straight alpha |
| F.normalTS | normalized tangent-space xyz, z>=0 (профиль 0.1); invalid/zero vector => ошибка |

U = одинаковое значение для всех texel; F = поле, вычисляемое на текущей bake grid. Физические units являются частью семантики портов и не смешиваются автоматически (mm, rad, ratio, UV cycles, px). `F.vec3` — data, не `F.color3` и не `F.normalTS`. Маска — F.float с явной output semantic и диапазоном [0,1]. Surface и BSDF отсутствуют в домене. U→F только через `field.constant.*@1`, F→U запрещено; scalar→vector/color только через явную операцию. Нет generic implicit coercion, полиморфизм — отдельные versioned signatures. Wire int не превращается во float без явного определения типа port; JSON integer token может представлять U.float, если так задано типом port. Все источники типизируются по ожидаемому input port.

### 3.2 Input expression (ровно одна форма)

```json
[
  {"value": 0.5},
  {"param": "mortar"},
  {"node": "brick", "port": "mask"},
  {"dependency": "sourceImage"}
]
```
Массив выше перечисляет альтернативы; каждый фактический input содержит ровно один из этих объектов, не массив.

`value` — literal U по типу входа; `param` — объявленный U параметр; `node/port` — exact edge с проверкой типа; `dependency` — только U.imageRef/U.recipeRef. Ни одна форма не содержит вычисляемой строки. У каждого node все required inputs из Registry присутствуют ровно один раз; лишние input ports запрещены. Output link — только `{node,port}` к F типу. Parameter defaults обязательны и типизированы; min/max/step (optional, step только UI), enum values (обязательно для enum), unit (optional) и label/group/tooltip (optional, presentation). Resource handles не являются exposed user literals; изменение dependency — отдельная проверяемая операция рецепта. Неизвестные override IDs отклоняются.

## 4. Recipe — `rw.texture.recipe/0.1`

Required top-level: `schema`, `domain` (texture2d), `id` (local stable recipe slug), `tile`, `parameters`, `dependencies`, `nodes`, `outputs`. Optional `presentation` (name, description, category, parameter order, node positions, per-node label; строгая собственная подструктура); не входит в semantic identity. `tile` содержит `defaultSizeMm:[u,v]` и `boundary:wrap|clamp`. Logical identity/revision принадлежат внешнему Resource Descriptor, а не полю version в Recipe; op versions не зависят от resource revision. `id` — локальный slug, не глобальная идентичность; fork получает отдельный Pilot UID. `dependencies` — map local dependency ID → `{kind:IMAGE|RECIPE,ref:RWResourceRef}`; pinned ref обязательна, см. §8. `parameters` — массив `{id,type,default,...}`; type использует U.*. `nodes` — массив `{id,op,inputs}`; `outputs` — массив `{id,semantic,source,encoding}`; encoding — enum §7. Порядок узлов не задаёт execution order; output list в UI может сортироваться независимо от semantic identity. Граф должен иметь хотя бы один output, все outputs должны быть валидными; недостижимые узлы также проверяются на типы, циклы и limits, но не исполняются.

### 4.1 Полный минимальный multi-output пример

Этот пример совместим с проектным registry PT.1A; не заявление о работающем генераторе. Brick mask используется одновременно для color, roughness, height, normal. Поля output `height` и `mask` предназначены для просмотра/экспорта, не автоматически для V8 binding.

```json
{
  "schema": "rw.texture.recipe/0.1",
  "domain": "texture2d",
  "id": "brick.wall",
  "tile": {"defaultSizeMm": [600, 600], "boundary": "wrap"},
  "parameters": [
    {"id":"columns","type":"U.int","default":3,"min":1,"max":24},
    {"id":"rows","type":"U.int","default":8,"min":2,"max":48,"step":2},
    {"id":"mortar","type":"U.float","default":0.045,"min":0.01,"max":0.2,"unit":"ratio"},
    {"id":"brickColor","type":"U.color3","default":[0.38,0.15,0.07]},
    {"id":"reliefMm","type":"U.float","default":2.0,"min":0,"max":20,"unit":"mm"}
  ],
  "dependencies": {},
  "nodes": [
    {"id":"uv","op":"coord.uv@1","inputs":{}},
    {"id":"brick","op":"pattern.brick@1","inputs":{"uv":{"node":"uv","port":"out"},"columns":{"param":"columns"},"rows":{"param":"rows"},"mortar":{"param":"mortar"},"stagger":{"value":true}}},
    {"id":"brickRgb","op":"field.constant.color3@1","inputs":{"value":{"param":"brickColor"}}},
    {"id":"mortarRgb","op":"field.constant.color3@1","inputs":{"value":{"value":[0.18,0.17,0.15]}}},
    {"id":"color","op":"color.mix@1","inputs":{"a":{"node":"mortarRgb","port":"out"},"b":{"node":"brickRgb","port":"out"},"t":{"node":"brick","port":"mask"}}},
    {"id":"roughMortar","op":"field.constant.float@1","inputs":{"value":{"value":0.85}}},
    {"id":"roughBrick","op":"field.constant.float@1","inputs":{"value":{"value":0.65}}},
    {"id":"rough","op":"math.mix@1","inputs":{"a":{"node":"roughMortar","port":"out"},"b":{"node":"roughBrick","port":"out"},"t":{"node":"brick","port":"mask"}}},
    {"id":"normal","op":"normal.fromHeight@1","inputs":{"height":{"node":"brick","port":"mask"},"amplitudeMm":{"param":"reliefMm"},"boundary":{"value":"wrap"}}}
  ],
  "outputs": [
    {"id":"baseColor","semantic":"baseColor","source":{"node":"color","port":"out"},"encoding":"srgb8.rgb"},
    {"id":"roughness","semantic":"roughness","source":{"node":"rough","port":"out"},"encoding":"data8.r"},
    {"id":"height","semantic":"height","source":{"node":"brick","port":"mask"},"encoding":"data16.r"},
    {"id":"normal","semantic":"normalTS","source":{"node":"normal","port":"out"},"encoding":"normal8.rgb"},
    {"id":"mask","semantic":"mask","source":{"node":"brick","port":"mask"},"encoding":"data8.r"}
  ]
}
```

Constraint `rows` even when stagger+wrap валидируется на resolved instance независимо от UI step; нечётное значение не округлять. `data16.r` не допускается в прежний PNG8 runtime без явного export/conversion. Данный полный набор требует capability 16-bit image output; PT.1A может выполнить только явно выбранное поддерживаемое подмножество и не выдаёт success за весь набор.

## 5. Instance — `rw.texture.instance/0.1`

Required: `schema`, `recipeRef`, `overrides` (map), `seed` unsigned 32-bit, `tileSizeMm:[u,v]`, `bake:{width,height,profile,outputs}`. `outputs` — непустой список уникальных output IDs, явно выбранный пользователем; отсутствующий output запрещён. Все defaults разрешаются до запуска, unknown/missing params, constraints и finite values проверяются Rust. Профиль и список выходов входят в identity. Instance не содержит результаты или runtime pointers. В черновике может быть другой bake размер, но authoritative Instance меняется только при commit.

```json
{
  "schema":"rw.texture.instance/0.1",
  "recipeRef":{"scope":"SELF","resourceUid":"res_brick_recipe_example","acceptedRevision":1},
  "overrides":{"columns":3,"rows":10,"mortar":0.035,"reliefMm":1.5},
  "seed":42,
  "tileSizeMm":[600,600],
  "bake":{"width":2048,"height":2048,"profile":"rw.pt.cpu.ref/1","outputs":["baseColor","roughness","normal"]}
}
```

UID в примере иллюстративный; provider проверяет реально выданный Pilot UID и scope. Логический Instance UID/revision хранятся в Resource Descriptor; recipeRef не меняется при Generate. Copy Instance создаёт новый UID и может переиспользовать cache. Edit shared → explicit fork или Library session/next revision. No-op overrides могут быть нормализованы (effective values одинаковы); это не скрытый update.

## 6. Generated Set и Output — `rw.texture.generatedSet/0.1`

Manifest результата, не mutable job status. Required: `schema`, `instanceRef` (accepted revision), `recipeRef`, `execution` (profile/backend/engineVersion/registryVersion/cacheKey), `resolvedDependencies` (owner context + pinned ref + contentHash), `tileSizeMm`, `width`, `height`, `outputs` массив `{id,semantic,encoding,imageRef,contentHash,byteLength,width,height}`, `periodicity` (boundary, evidence status). `contentHash` в данном manifest — SHA-256 точных image payload bytes, lowercase hex, 64 символа; Pilot descriptor contentHash producer-defined для полного payload и не обязан равняться hash одного image. `cacheKey` — SHA-256 canonical generation request (§11). Все output IDs и sizes обязаны соответствовать выбранному набору; no partial manifest success. Output resources — individual immutable image revisions + единый Set manifest. Pilot Resource descriptor dependencies включают Instance/Recipe (согласно provider closure) и все output image refs; точные immutable snapshots доступны при открытии без наличия временного кеша.

Пример записи одного выходного изображения (хеш и UID только обозначены, не реальные артефакты):

```json
{"id":"normal","semantic":"normalTS","encoding":"normal8.rgb",
 "imageRef":{"scope":"SELF","resourceUid":"res_normal_example","acceptedRevision":1},
 "contentHash":"<64 lowercase hex SHA-256>","byteLength":123456,"width":2048,"height":2048}
```

Публикация: resolve pinned dependencies → generate staging → validate all outputs and hashes → optimistic revision check → publish immutable children → commit Set/Instance and explicitly chosen bindings as single logical transaction. До видимости root новая ревизия не accepted. Provider обязан иметь transaction/recovery protocol или отказать atomic multi-output publish; generic Pilot 0.3 сам не гарантирует multi-resource transaction. Непривязанные staged blobs могут быть garbage-collected после проверки leases. Undo/Redo — ссылки на immutable revisions, не Base64. FINAL/History pin удерживает старые revisions. Замена в одном материале не меняет другие usages. Если generation не удался, прежний accepted Set остаётся с явным stale/error status, не считается новым output.

## 7. Output types, encoding и material transport

| Semantic | Field | Encoding (0.1 vocabulary) | Действующий renderer |
|---|---|---|---|
| baseColor / emissionColor / color | F.color3 | srgb8.rgb | Base Color / Emission при совместимости slot |
| colorAlpha | F.color4 | srgb8.rgba | только capability-specific; alpha не означает opacity |
| roughness / metalness / coat / mask / ao / height / data | F.float | data8.r, data16.r | Roughness/Metalness/Coat только по explicit channel; Height/AO/Mask не новые slots |
| packedData | F.vec3 | data8.rgb | явная channel binding, не автоматический ORM |
| normalTS | F.normalTS | normal8.rgb | Normal map (convention checked) |

Output encoding contract: PNG containers для 8/16-bit listed profiles; 8-bit color linear-sRGB → standard piecewise sRGB OETF, data без цветового преобразования, alpha linear straight. Normal x/y/z encode `(n+1)/2` (no sRGB), normalize before encode; no flip hidden. Quantization `floor(clamp(x,0,1)*maxCode+0.5)` для normalized codes; clipping count/min/max report при выходе за диапазон, commit требует explicit consent или recipe correction. Height normalized 0..1 и physical relief описываются recipe parameter; не миллиметры в image sample без явного scale. Float EXR/HDR, arbitrary channel formats, high precision и 8/16K production tiers — расширения capability, не активная поддержка. `data16.r` первоначально export only после реализации encoder; для V8 при необходимости явное преобразование в совместимый PNG8 через существующий import validator (если decoder не принимает single-channel, provider расширяет до RGB с сохранением data и сообщает). Не обходить действующую staging validation. PBR Apply Set формирует пользовательский план slot → output/channel и выполняется атомарно, не угадывает по имени и не переписывает существующие slots без выбора. Repeat U/V может быть явно initialized из tileSizeMm при назначении; дальнейший mapping не регенерирует картинку. Физический relief при изменении scale требует явной регенерации; это не скрытая корректировка Normal Strength.

## 8. RW_PILOT Resource Contract 0.3

Использовать `RWResourceDescriptor` и `RWResourceRef` в точной существующей форме: `resourceUid`, `producerAppId`, `resourceKind`, `name`, `currentRevision`, `contentHash`, `dependencies`, `payload.entryPoint`, optional catalog. `scope: SELF|LIBRARY`, `libraryUid` для LIBRARY, `acceptedRevision` обязательна для обеих scopes в procedural execution; SELF трактуется относительно workspace-владельца ссылки. При разрешении вложенного recipe не переинтерпретировать его SELF относительно текущего проекта. `resourceKind` producer-owned opaque; предлагаемые logical tags `PROCEDURAL_TEXTURE_RECIPE`, `PROCEDURAL_TEXTURE_INSTANCE`, `PROCEDURAL_TEXTURE_SET`, `TEXTURE_IMAGE` подлежат сверке с реальным provider registration; не новый Pilot API и не зарезервированные им глобальные значения. `producerAppId` реально зарегистрированного provider, не новое приложение по умолчанию. Built-in library — pinned packaged recipes, read-only, через тот же resolver/typed provider adapter; первоначальные локальные PT.1 fixtures не объявлять опубликованными Pilot resources.

Catalog/thumbnail/folder metadata не участвуют в semantic resolution. No machine path, no scan for missing resources, no Project→Project or Library→Project, no library cycles. UPDATE_AVAILABLE — работает принятая revision, update явный. MISSING — fail closed, сохранённый manifest не подменяет missing image. MAKE PROJECT COPY переносит dependency closure с новыми UID и перепривязкой refs через provider; ADD TO LIBRARY — по штатному generic closure, provider semantic validation. Portability package содержит committed payload/revisions или reachable pinned dependencies. `acceptedRevision` сравнивается с optimistic commit expectation, а не с cacheKey.

## 9. Node Registry / graph validation

Каталог — отдельный MD + структурированный JSON companion. Registry entry: exact versioned `id`, `stage`, `executionClass`, ordered required inputs/outputs с `id/type`, семантика/ограничения. Документированный каталог не является исполняемой registry. Runtime Rust registry хранит typed signatures/constraints, evaluator dispatch, capability and cost model; UI получает сгенерированный manifest из Rust (не ручная копия). Один op implementation на backend; no arbitrary code in user JSON. PT.1A/B, PT.3, PT.4 — этапы, не runtime support flags. Registry version `0.1`; implementation revisions фиксируются в execution profile. Изменение математики или типов требует нового @version, прежний op не reinterpret.

Validation phases: strict parsing/size → schema/types/unique IDs → all edges and dependency types → cycle detection including composites → effective parameters/operation constraints → supported op/profile/encoding for requested outputs → memory/work budgets → execution plan. Неисполняемый draft может быть сохранён как draft с diagnostics, но committed executable Recipe revision/Instance требует валидации контракта; unsupported future nodes не исчезают и не подменяются. Unknown executable node returns error. Output-specific evaluation only reachable nodes, common intermediates once; проверка типов и циклов охватывает весь graph. Composite calls PT.4: pinned dependency, dynamic ports derived from referenced recipe, uniform params and outputs, namespace IDs and seed by stable call path, same grid/physical domain; no recursion, no user-defined code. UI groups/comments don't change graph semantics.

## 10. Вычислительная модель

### 10.1 Grid, coordinates and sampling

W×H row-major, pixel center `(u,v)=((x+0.5)/W,(y+0.5)/H)`, origin top-left, +U right, +V down in encoded image; соответствует текущему `rw.texture/1.0` orientation top-left и CPU sampler axis(uv[1],height). Rotation matrix standard mathematical `[cos,-sin;sin,cos]` applied to numeric (u,v), positive angle visually clockwise under this image convention. Texture recipe coordinate transform не меняет действующий `rw.mapping/1.0` binding contract (metric Rotation→Scale→Offset). Physical positions mm = uv*tileSizeMm. No duplicated terminal row/column. Sample index `q=uv*N-0.5`, nearest=floor(q+0.5), bilinear floor(q)/fraction; wrap via Euclidean mod index N, clamp to [0,N-1]. For filters use same boundary per operation; boundary wrap in a tile recipe required for neighborhood operations intended seamless. `wrap` specifies evaluation domain, NOT proof output seamless; transformed periods, gradients, raw shapes can break seam. Recipe preview shows 3×3 and seam diagnostics; `periodicity` is `UNVERIFIED|OBSERVED_PERIODIC|NON_PERIODIC` for tested output/profile, not unconditional guarantee. Adjacent edge texels need not equal (center sampling); check analytic periodicity/periodic neighborhoods and seam discontinuity with tolerance. SDF shapes use non-wrapped physical distance; periodic replicated shapes via explicit coordinate wrap and suitable center/geometry.

### 10.2 Point / sample / neighborhood / global

F fields are canonical sampled grids (not lazy arbitrary-coordinate expression trees). Point nodes operate at corresponding sample indices, using provided UV field for patterns. `field.resample` explicitly samples materialized upstream raster; coordinate transform before analytic pattern differs from resampling after it. Neighborhood/global operations use defined boundary/halo; no silent resolution change. CPU reference initially materializes required fields and frees after last use; cache/reuse only after correctness. Preview uses smaller grid and therefore resolution-dependent filters differ; pixel-unit params explicitly px (future normalized/physical filter nodes separate). Heavy processing on worker thread; cancellation between bounded rows/tiles/passes; global operations require checked memory/work budgets. No per-gesture shader compile.

### 10.3 Deterministic RNG/noise

Seed u32 from Instance, node stable ID (composite namespace path), signed seedOffset, octave, lattice indices, lane. Define reference hash using SHA-256 of UTF-8 domain tag `rw.pt.rng/1` followed by length-prefixed UTF-8 call-path IDs (u32 LE byte length per ID, leading u32 count), then u32 LE seed, i32 LE seedOffset, u32 LE octave, i32 LE x/y, u32 LE lane. Take first three digest bytes as little-endian u24, multiply by 2^-24. Wrapped lattice indices use Euclidean mod period before hashing, clamp domain retains signed indices. Pattern cell ID uses offset=0/octave=0/lane=0; Worley lanes 0/1 for feature xy, 2 for cellId. `noise.gradient` picks one of 8 directions by floor(8*hash), angles k*pi/4 with exact agreed f32 constants in reference implementation. fBm octave weights gain^k normalized by sum, increasing integer periods, distinct octave hashes. SHA reference can memoize lattice hashes; any faster RNG is a different version unless proven exact. Reject transformed coordinate values whose lattice indices overflow i32; no undefined overflow. Worley finite search offsets [-3,3]² around floor(q): one feature per cell, two candidates within sqrt(5) in cell units, excluded cells distance >=3; ties lexicographic unwrapped index. Use stable feature hash for wrapped copies. No `Math.random`, system time or UI state.

### 10.4 Normal derivation

Use physical tile spacing dx=sizeUmm/W, dy=sizeVmm/H; central differences of h=amplitudeMm*height; out normalize(-dh/dU_mm,-dh/dV_mm,1). Boundary clamp uses repeated edge sample; wrap uses opposite texel. Canonical +V corresponds to increasing UV (encoded rows), not automatically world up. CPU/renderer/DCC parity fixture must verify orientation through current tangent convention/MikkTSpace; no unconditional claim from contract alone. Spatial rotation/flip of tangent normals requires correct component transform or explicit unsupported op. Normal strength for procedural op distinct from material binding strength.

## 11. Identity, cache and reproducibility

Canonical key payload includes schema/domain, semantic graph with exact op versions and IDs/edges, normalized effective typed params, dependency content identities resolved in owner scope (pinned revision + hash), seed, tile dimensions, W/H, selected outputs with encodings, backend/profile/engine/registry version. Use RFC 8785 JCS canonical UTF-8 after domain normalization: sort nodes/params/outputs by stable ID, map keys canonical, normalize -0 to 0, finite safe integers only, exclude presentation/labels/positions/search/selection. Sort selected output IDs, normalize typed values (U.int exact, U.float binary64 wire). Hash full semantic graph conservatively (unused node change may invalidate, not wrong reuse); asset artifact cache can dedup identical payload SHA independently. Include recipe semantic hash rather than UI-only revision number in generation content identity; receipt separately pins exact recipe/instance revision for provenance. For dependencies use canonical resolved owner workspace UID, scope/ref/acceptedRevision/hash to prevent cross-owner SELF alias. Cache version distinct from output publication. Cache key collision/mismatched metadata/hash => reject entry and regenerate, never mark stale as new success. Determinism target same backend/profile/build + inputs; cross CPU/GPU bit identity not assumed. Fix f32 operations/order, no fast-math in reference profile, platform-dependent transcendentals need explicit test/tolerance; encoded exact hash only certified by fixture on target platform. Preview and final may differ by sampling/resolution; final publication requires chosen output profile.

## 12. Initial execution budgets (design defaults, measured tuning required)

| Limit | PT.1 initial policy |
|---|---|
| Recipe JSON | 1 MiB, depth 32 |
| Nodes/edges/params/outputs | 256 / 1024 / 128 / 16 |
| Dependency refs / composite depth | 64 / 8 (composite off before PT.4) |
| Preview | up to 1024 max dimension in RC221 candidate (default 512); proportional aspect, explicit preview profile |
| Bake | 1..4096 per axis, max 16,777,216 pixels; 1/2/4K presets, rectangular allowed |
| Job memory | 512 MiB ref/preview; production/1 RC222 candidate 4 GiB estimated field/encoding peak including output PNGs and scratch; no hidden downsizing |
| Work | 2e9 ref/1; 8e9 preview/1; 128e9 production/1; conservative estimates, not measured performance |
| Queue | one active CPU generation per editor process initially, latest preview per instance, explicit bake not silently replaced; bounded pending jobs |
| Numeric limits | tileSizeMm 0.1..100000 each axis; finite f32-convertible params; op-specific bounds tighter |

Generation profiles `rw.pt.cpu.ref/1` (reference), `rw.pt.cpu.preview/1` (draft only) and `rw.pt.cpu.production/1` (explicit production bake, RC222 source candidate; not publication) defined; runtime capability reports actual limits/encodings. 8/16K after tiled execution, memory measurement and production storage. Cost estimates and budgets must be enforced Rust-side before allocation and inside job; full node count not equivalent to memory limit. Explicit cancellation, timeout policy, and stale request guards. Failure/cancel cannot publish partial accepted outputs. No GPU compute until profiling proves value; future backend uses fixed kernels and process-wide admission with viewport/FINAL priority, never separate competing scheduler.

## 13. Host / API / diagnostics

Proposed Rust boundary (names logical, no registered Tauri commands yet): `validate_recipe`, `describe_registry`, `resolve_instance`, `plan_generation`, `start_generation`, `cancel_generation`, `get_generation_status`, `commit_generated_set`. Separate pure library from Tauri worker/provider bridge. One authority for semantic validation and constraints; JS receives diagnostics and capability, may do cheap presentation checks only. Requests carry document epoch, instance/recipe revision, jobId/generation token; late result rejected if context changed. Status `QUEUED|RUNNING|COMPLETE_DRAFT|FAILED|CANCELLED|STALE|COMMITTED`; draft preview never accepted resource automatically. Metadata/thumbnail/image transfer by bounded artifact handle (not recurring Base64 per slider). Heavy math not JS, no browser evaluator fallback. Error record `{code,path,message,nodeId?,port?,outputId?}`; stable codes `PT_SCHEMA`, `PT_TYPE`, `PT_CYCLE`, `PT_DEPENDENCY`, `PT_UNSUPPORTED`, `PT_RANGE`, `PT_BUDGET`, `PT_NONFINITE`, `PT_CANCELLED`, `PT_STALE`, `PT_ENCODE`, `PT_COMMIT`, `PT_PERIODICITY`. `path` JSON Pointer. No silent clamping except explicit operation/encoding policy. LLM JSON uses exactly same parser/validator/preview/commit flow as visual editor.

## 14. Minimal QA and acceptance

QA by functional invariant, not one installation test per node: (1) strict grammar/registry/type/cycle/missing refs/budget rejection; (2) deterministic multi-output fixture plus seed variation, same semantic graph different UI layout; (3) analytic patterns/negative coords/wrap and periodic filters; (4) color/data encode and metric normal finite/unit direction including rectangular tiles; (5) cancel/stale/atomic publication/history/FINAL leases; (6) import/bind supported slots and explicit unsupported reports; (7) resource ownership SELF/LIBRARY and revision pin. Golden fixtures small, parameterized families, reference and GPU parity separate. DEV-FAST adds only minimal contract smoke after implementation, RELEASE executes consolidated families plus Windows/RTX where applicable. PT.0 is design-only; no runtime claim. PT.1A gate: typed parser/registry, bounded Rust reference evaluator and small committed fixtures, no renderer modification. PT.1B adds advanced pure fields/filters. PT.3 resource integration, PT.4 visual authoring, PT.5 optional GPU backend, PT.6 live fields after MAT-3.


## RC222 internal managed bundle format (source candidate, NOT public Resource wire)

`rw.pt.productionBundle/0.1`: 4-byte unsigned little-endian JSON length (1..1 MiB), UTF-8 manifest, contiguous PNG bytes. Manifest contains recipeId, exact recipeSource string, overrides, seed, tileSizeMm, width/height, production execution profile, local semantic identity and ordered output entries (id, semantic, encoding, sha256 hex, offset, length, channels min/max/clipped). Offsets relative to first PNG byte. Entire bundle <=240 MiB; every PNG SHA-256 and typed header verified in native staging. No job ID or selected output in persisted bytes. Storage path is derived by Rust from SHA-256 of all bundle bytes: `textures/production/<64-hex>.rwptset`. Not a public Resource package and not an accepted revision. Create-only via Pilot domain API; identical existing bytes reconciled, differing bytes rejected, ACK+exact readback before success. No browser-file persistence. On uncertain result, preserve path/hash diagnostic; identical rebake can reconcile. Future reader must validate length, bounds, no overlap/trailing bytes, exact hash, typed schema/identity and PNG payloads; then register independent versioned image/set resources through explicit provider with transaction recovery.

### Straight RGBA execution — current candidate
The existing PT.3 signatures `channel.withAlpha@1`, `channel.splitRGBA@1`, `field.resample.color4@1`, `color.over@1` use the same native planner and exact typed ports. Linear RGB and straight alpha [0,1]; invalid alpha fails, combine/split do not erase hidden RGB. Nearest/bilinear sampling and Porter–Duff source-over canonicalize zero coverage to zero RGB; bilinear/over use premultiplied intermediate arithmetic. Explicit `colorAlpha` / `srgb8.rgba` output; Material RGB projection does not imply opacity. No authoring or GPU ABI change. Source candidate only, numeric native qualification pending.

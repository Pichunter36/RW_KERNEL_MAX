# 02 — UNIVERSAL DATA, PORTS & CONNECTION CONTRACT 5.1

> **D27 normative precedence (2026-12-10):** [RW Smart Bundle System 1.0](../../standards/RW_SMART_BUNDLE_SYSTEM_1_0_RU.md) · [RW Smart Property Resolver 1.0](../../standards/RW_SMART_PROPERTY_RESOLVER_1_0_RU.md) · [RW_PBR Universal Surface 1.0](../../standards/RW_PBR_UNIVERSAL_SURFACE_1_0_RU.md) govern new implementation. Earlier fixed-six Bundle, per-profile explicit-only inputs, missing/default and legacy authored compatibility rules below describe prior design/AS-IS only where superseded. No alteration to historical evidence; current executable S121 not changed. Master Plan 5.5 governs sequence.


**История редакции 5.1:** при расхождении целевых требований действует нормативное дополнение в конце документа и новые контракты 09 (PCS) / 10 (Graph Workspace Foundation). Сведения о текущей реализации /0.3 и /3 остаются AS-IS; не считать новым wire или PASS.

**Граница:** два существующих графа и их native backends. Данный контракт не определяет формат общего документа или новый renderer ingress.

**Нормативная цель:** художник соединяет Color, Mask, Shape, Height, Material и любые однозначно совместимые данные. Одни правила для Generator Graph и Material Graph. Native types остаются строгими. Не требовать вспомогательную ноду для технической адаптации.

## 1. Пять независимых характеристик данных

Внутренний descriptor разделяет: (a) value kind (число, RGB, coverage, normal, shape, instances, ID, bundle...), (b) physical quantity/unit, (c) evaluation domain (uniform, lattice/analytic, surface), (d) semantic interpretation/encoding/frame, (e) presence/capability. Это не пять dropdown в UI. Пример Color из Image и Color из Generator — одинаковый смысл на совместимом входе; отличаются источником и способом оценки. `U/F/V` и `U/F/D` — private type/execution distinctions, не имена портов. Семейства value kinds не равны названиям пользовательских файлов. Не сводить Height(mm), signed distance, region ID, normal к grayscale только потому, что их можно показать серым.

| Artist label | Internal semantics |
|---|---|
| Value / Intensity | finite dimensionless scalar; не глобально [0,1] |
| Color | linear RGB, optional real alpha; UI sRGB |
| Mask / Coverage | scalar coefficient [0,1], not resource type |
| Shape | analytic 2D shape/CSG; metric constraints |
| Height / Relief | signed metric length in mm or explicitly normalized height |
| Distance | signed metric distance and quality (exact/approximate) |
| Normal | unit vector and declared basis/convention |
| Coordinates / Direction | typed vector, coordinate system, unit |
| Instances / Region | identity/geometry, not RGB |
| Surface (Bundle) | named typed channels, presence, per-channel expressions/mappings |

## 2. Native connection resolver

Input: source descriptor, target port, context, selected options. Output: `direct`, `converted`, `needsInformation`, `notSupported`, `invalid`; stable policy ID, semantic options, human diagnostic, effect on dependencies and cost. Identical request yields identical result for both editors. Connection hover and final native admission use same policy; no competing hand-written JS heuristics. UI may cache advertised capability, final native checks actual context and stale revision. No path search through arbitrary conversion graph. Explicit allowed rules, canonical order: resolve source identity/semantic → choose domain evaluation → decode exactly once → channel/quantity conversion → target boundary validation/clamp → native typed expression. For source color sampler, hardware sRGB decode occurs in sampling, never a second CPU/IR decode. If conversion would require different artifact format, qualify exact role and preserve original. Policy относится к логической связи (including chosen channel or explicit domain settings); использовать существующий domain-specific binding/edge. Если не хватает поля, требуется локальное согласованное расширение по 01. Automatic lowering nodes ephemeral, stable semantic IDs. Preview glyph Y/R/G/B/A or concise link label, identity no extra icon. No authored nodes inserted behind user's back.

| From | To | Default / conditions |
|---|---|---|
| identical semantic type, compatible domain | same | identity |
| Mask | dimensionless Value | identity |
| dimensionless Value | Mask | finite + clamp [0,1] |
| Color RGB(A) | Value / Mask | linear luminance Y, clamp for Mask only; optional real R/G/B/A |
| Mask / dimensionless Value | Color | replicate RGB, no arbitrary tone-map or clamp except destination range |
| RGBA | RGB | RGB projection; alpha not used implicitly as coverage |
| scalar image DATA (one channel) | Value / Mask | actual channel, no gamma, clamp for Mask |
| packed DATA RGB(A) | Value / Mask | require explicit existing channel, no default luminance |
| normalized height | Value / Mask | dimensionless if descriptor explicitly declares normalized data |
| Height mm / Distance | normalized Value / Mask | explicit range or coverage meaning, no implicit mm↔unitless |
| Shape | Mask | default analytic coverage only if target is coverage and domain/AA policy known; preserve original shape |
| Distance | Mask | exact/qualified distance coverage policy at zero contour only when target declares coverage; optional explicit feather mm; not arbitrary normalized distance |
| Instances/ID | Mask | explicit region selection or qualified shape→coverage via explicit geometry policy; no arbitrary numeric reinterpret |
| Normal | Color/Mask | explicit visualization/component/angle projection; no default Z |
| Bundle | individual input | exact named compatible channel (e.g. Base Color to Base Color) if unambiguous; generic Color/Mask requires explicit split/selection, not guessed channel |
| Uniform | spatial field/surface | constant broadcast only for ports allowing local/spatial |
| spatial field/surface | uniform structural parameter | no automatic reduction, require explicitly defined statistic/quantization/constant |
| Value | analytical Shape | no implicit raster→analytic conversion |

Y = 0.2126 R + 0.7152 G + 0.0722 B in linear sRGB/Rec.709 primaries, then clamp for Mask. Standard sRGB decoding uses piecewise transfer, not gamma 2.2 approximation in production. DATA RGB never undergoes color transfer. Alpha is linear, available only if actual decoded source metadata says so; no fabricated alpha port, premultiplied handling qualified. Color channels refer to decoded working RGB; raw channel needs DATA declaration. HDR retain until target-specific range/admission. No arbitrary normalization by min/max per image. Normal decode validates frame/convention and normalization; cannot be treated as color for a physical operation without explicit conversion.

When missing information, allow a structurally valid unresolved edge if existing draft model supports it (otherwise keep a pending edit buffer without changing the accepted edge) with visible pending state and the inspector setting it needs (e.g. packed channel or mm range). No dialog for identity or deterministic conversion. Impossible semantic relationship (cycle, structural Count driven by arbitrary field, unauthorized source) reject edge with unchanged previous connection. If multiple candidate inputs during insertion on wire, exact unique pair or direct manual connect; never choose first matching port. No fallback from unresolved chosen expression to local default. These are distinct from valid local fallback after disconnect.

## 3. Domain and default mapping

Generator domain has physical extent (U,V mm), resolution, origin, basis, boundary, seed. Default UV is texel center `(x+0.5)/W,(y+0.5)/H` for declared opt-in coordinate port, matching engine convention; y direction maintained. Explicit UV overrides, disconnect restores default. No automatic authored UV. Metric shape domain uses signed coordinates and physical origin; do not reinterpret normalized UV as mm. Pointwise operations accept other evaluated sources where domain mapping is deterministic; same lattice evaluates directly, independent source uses qualified sample at target coordinates, not secretly stretch tile, change physical size or change resolution. Neighborhood/global filters declare target grid and cost, do not pretend all are pointwise. Cross-lattice sampling needed by a 2D operation is internal evaluated result, not implicit persisted bake. Preserve clamp/wrap/mirror/address and interpolation as supported by exact source contract. Different domain/boundary is not reason to disable creation; if cannot resolve automatically, explain choice (use independent source, align domain, explicit mapping, or choose finite/seamless).

Material surface evaluation samples fields using exact instance mapping (physical repeat U/V, rotation, offsets, origin, address, frame, actual encoding). A source has declared mapping. Color/Mask/Normal from same Generator share source mapping by default. Each connection may explicitly override; no impact on other consumers. Imported image physical size comes from declared source/instance default, not pixel count. Initial default mapping is visible and set by document policy; never silently infer mm from image DPI. Custom Mapping and Sample nodes remain for advanced work, not required for direct connection. Use existing footprint-aware sampling for GPU, preserve mips/typed encoding. Surface-dependent result cannot be evaluated as reusable 2D source without a surface/domain/resolution: explicit rasterize/export/bake with exact object context, or choose context-independent input. No hidden resampling to common resolution for independent Blend inputs.

## 4. Source nodes and universal ports

Material SCENE: one editable resource, six established renderer slots Base Color, Metalness, Roughness, Coat Weight, Normal, Emission Color (existing renderer representation unchanged); typed Bundle In/Out plus per-slot In/Out. SYSTEM: read-only outputs, no inputs, exact pins. Local values meaningful even without edges. Individual Override > Bundle channel > Local Value. If chosen bundle absent channel use local; if present channel expression invalid, report invalid, not fallback. Прямой generator/image wire представлен пользователю как связь соответствующего порта; существующие texture bindings, generator connections и composition edges остаются доменными механизмами. Не создавать дополнительную authoring table. Resource mapping is separate per source. Assignment references only Material entity, not Bundle or operator.

Generator: actual named semantic outputs; Bundle assembled from verified unique slot IDs, presence mask, independent expressions. Missing channel stays absent. Duplicate semantic candidates require explicit designation in generator interface (no lexicographic choice). Mask/Height/AO/other auxiliary outputs remain visible when Bundle mode chosen. Mask-only generator exposes no invented PBR bundle. Complete Bundle from generator does not require intermediate Material. Texture/Image: one source node; outputs from true source semantic, Color, Brightness(Y), R/G/B/A when meaningful, normal/data when declared. Source drag from browser uses actual resource. UI no four distinct image picker workflows; native typed sample implementations retained. Convert output declarations using same connection resolver rather than another exact-type-only table. Export encoding/semantic and execution eligibility remain explicit and validated.

Bundle = immutable logical map of channel semantic → typed expression; not GPU texture array or assignable material. На текущем этапе only six renderer slots in Surface Bundle; aux Height/AO/ID remain separate ports until true renderer contract for them exists. Emission color / intensity behavior must follow actual renderer schema; do not invent a seventh slot. Bundle presence explicit. Combine: only connected/declared channels, no hidden defaults; Split: typed channel outlets, missing channel visibly unavailable, cannot invent output. Material boundary supplies defined local defaults only under precedence above.

## 5. Universal composition operators

Same meaning in both contexts when data can be evaluated there. Mix A/B with coefficient m = clamp[0,1] from any allowed mask source. Scalar/Color: A+(B-A)m (linear color); Mask Mix same then coverage bound; Height Mix physical mm; Normal Blend normalized linear interpolation in common qualified tangent frame with documented degeneracy handling (follow existing native normal oracle; fail if undefined); Normal Combine is existing RNM, not addition of encoded RGB. Distinct physical closure Layer not yet implied by these operations. Detail Overlay: selected slots Replace/Multiply or explicit masked variant only if qualified; untouched slots unchanged. Math operators with divide by zero/negative pow etc respect declared kernel constraints, no fabricated results.

Partial Bundle policy proposed for implementation: `Blend` takes union of present slots, blends common slots, passes through one-sided slots unchanged (clearly shown `Base only`/`Top only`, mask affects common slots only). Neither present → absent. Does not invent flat Normal or black Color. A full two-sided Bundle has usual endpoint identities m=0→A, m=1→B; for partial bundles single-sided pass-through is deliberately independent of m and must be explained. For effect intended to preserve a base slot use Overlay or individual override, not hidden special Blend. This resolves prior open partial policy with deterministic default; confirm endpoint cases and artist acceptance before activation. If mixed channel semantics or frames cannot be combined, mark affected channel invalid; don't drop it. Optional future strict intersection policy only if user need demonstrated, not mandatory setup. Normal, height, packed source capabilities require numeric and renderer proof before active.

## 6. Qualification vectors

Stripe F.mask→Color Mix/Ramp/Material Blend; Color → mask Y and explicit R/G/B/A; same source simultaneously Color and Mask; scalar -0.2→Mask 0, 1.2→1; gray sRGB 0.5→linear ~0.214041 not 0.5; packed red data 0.5→0.5; no-alpha source cannot select A. Angle conversion 90°→π/2 internal. Default UV == explicit UV on same tile. Two different physical source sizes maintain own repeats, no hidden bake. Shape→Mask coverage preserves analytical source for CSG. Height mm→Mask pending range, invalid frame normal rejects. Partial bundles {color,roughness} and {color,normal} yield common color and two pass-through; disconnected input draft; local fallback only for absent channel, invalid reachable never. See machine-readable planned policy and test register.

## 7. Implementation boundary 5.0

Правила и vectors — target semantics, не перечень уже поддерживаемых runtime cases. I — dimensionless Value/Mask/Color, defaults и доступный vertical slice; II — complete images, channels, mapping, partial Bundle, normal/height. Partial Blend: см. §5 — proposed policy, требуется подтверждение artist acceptance и algebra before activation. Никакого нового материала, хранения или renderer lifecycle ради этих правил.

**Граница обновления палитры (5.0):** общая семантика применяется ко всей итоговой палитре. Старые authoring nodes/IDs не сохраняются ради совместимости; математические kernels и действующая инфраструктура исполнения остаются. Новые профессиональные генераторы и полное учебное покрытие обязательны в III (05).

## Master Plan 5.1 — нормативное дополнение

PCS augments connection policy with typed Uniform endpoints, same quantity/unit/frame, component projection, explicit Uniform→Field broadcast; no Field→Uniform or implicit unit/dimension cast. U.* and V.* remain domain transports. Control DAG resolved prior to spatial lowering. 09 governs new record and exact identity; existing field conversions retained.

## Master Plan 5.3 — действующее уточнение

Property descriptors stable ID/type/unit/rate/presence/encoding/frame/source capability. Geometry attrs and Material Slot IDs distinct, no F→U or ID→Mask implicit; coverage independent from transmission. Sampled cross-kind and partial Bundle execute in II. See [Master Plan](../../architecture/MASTER_PLAN.md), [current contract index](../../current/CONTRACT_INDEX.md), [acceptance matrix](../../registers/ACCEPTANCE_MATRIX.json). 5.3 supersedes roadmap conflicts; AS-IS statements retain original provenance.

## D20 — типизированные данные и ревизия нод

**Generator — это генератор данных, а не просто генератор изображений. Текстура является лишь одним из возможных представлений его результата.**

[Поимённая ревизия Generator/Material/PCS/Outputs](../../architecture/RW_AUTHORING_NODE_REVIEW_D20_RU.md) — проектные решения по текущим реестрам DEV_17, не новый runtime. Direct Uniform transport, exact descriptors и qualification остаются задачами реализации. Сохранять D17–D19 и текущий build stamp.


**S160 implementation boundary (no contract version change):** Native Smart Bundle now exposes one sampled-kind and preparation capability policy shared by Material Graph Map/Split/direct sockets, IR admission and Inspector. All 41 canonical properties report the explicit sampled type/domain (when representable), applicable U/F/D preparation rates and restrictions; medium/structural values remain Uniform, world directions remain explicit Uniform or context, and normalized RGB cannot represent unrestricted HDR. Specular Weight gains normalized [0,1] scalar Map/Split/direct endpoints and independent U/F/D preparation and ordinary indexed execution through Rust, native C++ packet validation and shared Raster/Reflection/DXR HLSL sampling. Its physical Uniform/PCS authoring domain remains nonnegative; ordinary target still rejects values above 1 and no physical rescaling is performed. Strict RAW107 optical admission is unchanged. Existing normalized carrier matrix extends from 20 to 21 canonical properties (126 U/F/D x HIGH/BALANCED fixture combinations). Per-root sealed IR readback now reports reachable records and exact source scope, resource/revision/generation/output/projection, excluding unrelated roots and masked/unavailable sources; folded constants need not retain eliminated leaves. Inspector distinguishes transport eligibility from target admission (local profile check or readback only, not qualified GPU execution). Existing source precedence, resource identities, schemas, Packet ABI 0x00030004, Indexed ABI 0x00020002 and Cargo.lock retained; matched Host/DLL/shader rebuild mandatory. No new physical lobe or claim of all-property execution. Full HDR, signed/dimensional spatial carriers, independent direction frames, compatibility adapter retirement and cumulative qualification remain open. S159 reported OK as continuation, not a native qualification receipt. No acceptance criterion promoted.

### S161 — Explicit Common-Lattice Field Composition (II-A source candidate)

S161: Explicit Common-Lattice Field Composition (accumulated II-A source candidate). Nine new explicitly typed Material Graph field operators cover scalar multiply/mix, RGB mix/tint, mask mix/multiply/invert, and NormalTS RNM combine/masked blend. All accept raw F sockets only; exact common lattice (extent, physical tile, boundary, generation profile, texel convention) is mandatory, and an explicit Metric Sample is required before Surface. Existing V operators and automatic Generator sampling are unchanged; no implicit conversion or resampling of F operator outputs. Scalar/RGB/mask use existing point kernels. The two normal field operators explicitly declare a shared tangent-plane convention, normalize signed inputs, reject invalid/degenerate or lower-hemisphere input/result, and reuse bounded fixed-lattice execution and metric preview. NormalTS is auxiliary, not a world direction. The sampled composed normal uses the existing normal-map semantic mip/encoding path (HIGH XYZ RGBA8, BALANCED positive-Z BC5), existing indexed Fixed Map, exact mapping and resource identity; no D normal opcode, HLSL, independent world normal/coat frame or physical lobe change. Native registry/PCS/Module port contracts and sealed IR identities remain the common authority. The native integration is an unqualified source candidate, not runtime equivalence. Prior direct normal map route remains unchanged. HDR/signed/dimensional physical spatial carriers and adapter retirement remain open. No schema/ABI/Cargo.lock changes or acceptance promotion.

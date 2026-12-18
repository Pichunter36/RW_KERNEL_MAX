# RW_KERNEL_MAX — ревизия авторских нод 1.0 / D20

**База:** DEV_17 `0.7.0-dev.17/R8-RC358-S100_17` + документационный D19. SHA256 архива: `b7209f1a9e2604a1733558327bb35de80a893706eaf5876e214ae5b12c95a89f`. Все 1912 хешей проверены. **Статус:** поимённая проектная ревизия, не реализация и не qualification. Целевые имена и группировки предложены на основании RW_NODE_design; runtime IDs не назначены.

## 1. Нормативный принцип

**Generator — это генератор данных, а не просто генератор изображений. Текстура является лишь одним из возможных представлений его результата.**

Тип значения, quantity/unit, evaluation domain, semantic role, representation и presence/capability независимы. Uniform передаётся как типизированное значение, analytic Shape/Instances как структуры, Field как вычисляемое поле, Dynamic в контексте поверхности (II). Texture/PNG — представление для явного Bake/экспорта либо необходимого sampled consumer. Native plan доказывает constant identity; не определяем uniform сравнением пикселей. Не обещаем direct constant в DEV_17.

## 2. Инвентаризация и метод

| Реестр | Количество | Проверка |
|---|---:|---|
| Generator declarations | 178 | exact IDs + input/output signatures vs shipped JSON |
| Static native executable (current source) | 177 | exact match Op::from_id |
| Inactive / dynamic (current source) | 0 / 1 | не объявлять статической capability |
| PCS controls | 19 | control_ops.rs |
| Material palette | 55 (23 active, 32 planned) | exact IDs/status via live JS registry export |
| Material native wire | 24 | serde Operator; 20 overlap palette, 4 extra |
| Output semantics | 13 | outputs.js |

Не складывать строки в число уникальных авторских нод. Варианты и служебные операции не равны карточкам. Ревизия охватывает текущий Generator и Material, включая planned entries; геометрические Construction/Body3D и 321 assets — отдельные реестры. Native source files examined: `engine/rw_texture_engine/resources/RW_PROCEDURAL_TEXTURE_NODE_REGISTRY_0_2.json`, `src/registry.rs`, `src/pcs/control_ops.rs`, `engine/rw_material_system/src/material_graph.rs`, `ui/material_editor/services/material_node_registry.js`, `ui/texture_graph/outputs.js`. Existing OPERATOR_REVIEW retains historical proposal and evidence. Снимок Material из DEV_17 отличается от исторического register именами и представлением портов; D20 observedPresentationDEV17 хранит фактическую проекцию, таблица ниже построена из неё, старые поля не перезаписаны.

KEEP — самостоятельная операция; MERGE — единая авторская карточка; VARIANT — общая семантика и явный stable typed variant; ADAPTER — квалифицированное lowering или advanced explicit tool; RESOURCE/ACTION — ресурс/команда; INTERNAL — не палитра; DIAGNOSTIC — advanced tool; DEFER — недоступная capability. Block — срок целевой доработки карточки/расширения capability, не разрешение отложить PCS для уже поддерживаемых нод: D17/D18 требуют единого штатного PCS и UI refresh в I-B. Все решения ниже — проектная цель; не удалять существующее до замены и доказанной эквивалентности.

## 3. Главные изменения

- Color = Color PCS + Constant Color3/4 + Material Color, с явным RGB/RGBA и Value/Field; Number = PCS scalar + Constant Float + Material Float; Vector2/3 — типизированные варианты Vector; Length/Angle/Integer/Boolean/Mask/Normal отдельно по смыслу. Uniform не становится текстурой ради передачи.
- 11 Shape/Mask пар — 11 карточек, сохраняются отдельные формы; не превращать Rectangle/Rounded Rectangle/Chamfered Rectangle в одну неявную смену топологии.
- Math — общие Add/Subtract/Multiply/Divide и другие понятные операции с точными вариантами. Mix ≠ masked Blend ≠ Material Blend ≠ Physical Layer. Normal Combine ≠ Normal Blend.
- Noise — явный выбор алгоритма; Shape Transform, Relief Profile, typed Sample/Components — компактные варианты без скрытой смены semantics. Arrays — самостоятельные карточки по схеме размещения.
- Resource sources: единый Image Source, actual Generator/Module, Material resource. ConvertUniform остаётся внутренним.
- Preview соответствует typed result; свотч/число/shape/field/normal/PBR only when requested, batch/cache/stale protection. Inspector по RW_UI_design, tokens only, no JSON.

## 4. Generator — поимённая ревизия (178)

| Native ID | AS-IS status | Exact ports AS-IS | Target card / decision | Обоснование / ограничение | Block |
|---|---|---|---|---|---|
| `coord.uv@1` | active | — → `out: F.vec2` | UV Coordinates · KEEP | Явные координаты при необходимости; Default UV только opt-in, не вставлять скрытую authored node. | I-B |
| `coord.transform@1` | active | `uv: F.vec2`, `scale: U.vec2`, `rotationRad: U.float`, `offset: U.vec2`, `pivot: U.vec2` → `out: F.vec2` | Transform UV · KEEP | Normalized UV; не объединять с физическим Shape Transform и не смешивать циклы и mm. | I-B |
| `coord.wrap@1` | active | `uv: F.vec2` → `out: F.vec2` | Wrap UV · KEEP | Address/boundary меняет смысл координат; оставить явный инструмент. | I-B |
| `coord.split@1` | active | `uv: F.vec2` → `u: F.float`, `v: F.float` | Split Components · VARIANT | Отдельные UV/RGB/Data варианты, frame и encoding сохранены, не читать RGB как raw data. | I-B |
| `coord.combine@1` | active | `u: F.float`, `v: F.float` → `out: F.vec2` | Combine Components · VARIANT | UV/RGB/Data — строгие варианты, упаковка данных не является цветом. | I-B |
| `field.constant.float@1` | active | `value: U.float` → `out: F.float` | Number · MERGE | Один авторский Number с U.float; F.float только по запросу поля, без обязательной текстуры. | I-B |
| `field.constant.vec2@1` | active | `value: U.vec2` → `out: F.vec2` | Vector · VARIANT | Vector2/3 — стабильные размерности; отдельные типизированные выходы Value/Field по capability. | I-B |
| `field.constant.vec3@1` | active | `value: U.vec3` → `out: F.vec3` | Vector · VARIANT | Vector2/3 — стабильные размерности; отдельные типизированные выходы Value/Field по capability. | I-B |
| `field.constant.color3@1` | active | `value: U.color3` → `out: F.color3` | Color · MERGE | RGB и RGBA — явные варианты, альфа не выдумывается. Uniform + qualified constant field; RGBA control требует отдельной квалификации. | I-B |
| `field.constant.color4@1` | active | `value: U.color4` → `out: F.color4` | Color · MERGE | RGB и RGBA — явные варианты, альфа не выдумывается. Uniform + qualified constant field; RGBA control требует отдельной квалификации. | I-B |
| `field.resample.float@1` | active | `source: F.float`, `uv: F.vec2`, `interpolation: U.enum`, `boundary: U.enum` → `out: F.float` | Sample Field · VARIANT | Явное семплирование при необходимости; Scalar/Color, interpolation и boundary. Не принуждать к bake. | I-B |
| `field.resample.color3@1` | active | `source: F.color3`, `uv: F.vec2`, `interpolation: U.enum`, `boundary: U.enum` → `out: F.color3` | Sample Field · VARIANT | Явное семплирование при необходимости; Scalar/Color, interpolation и boundary. Не принуждать к bake. | I-B |
| `field.resample.color4@1` | source candidate | `source: F.color4`, `uv: F.vec2`, `interpolation: U.enum`, `boundary: U.enum` → `out: F.color4` | Sample Field · NATIVE QA PENDING | PT.3 native source implemented; numeric/native qualification pending. | II/III |
| `pattern.checker@2` | active | `uv: F.vec2`, `cells: U.ivec2` → `mask: F.mask` | Checker · KEEP | Самостоятельный паттерн; компактные PCS-параметры, точные UV/metric defaults; типы по native signature. | I-B |
| `pattern.stripe@2` | active | `uv: F.vec2`, `count: U.int`, `duty: U.float`, `axis: U.enum` → `mask: F.mask` | Stripe · KEEP | Самостоятельный паттерн; компактные PCS-параметры, точные UV/metric defaults; типы по native signature. | I-B |
| `pattern.grid@2` | active | `uv: F.vec2`, `cells: U.ivec2`, `lineFraction: U.float` → `mask: F.mask` | Grid · KEEP | Самостоятельный паттерн; компактные PCS-параметры, точные UV/metric defaults; типы по native signature. | I-B |
| `pattern.gradient@1` | active | `uv: F.vec2`, `mode: U.enum`, `axis: U.enum` → `out: F.float` | Gradient · KEEP | Самостоятельный паттерн; компактные PCS-параметры, точные UV/metric defaults; типы по native signature. | I-B |
| `pattern.brick@2` | active | `uv: F.vec2`, `columns: U.int`, `rows: U.int`, `mortar: U.float`, `stagger: U.bool` → `mask: F.mask`, `cellId: F.float` | Brick · KEEP | Самостоятельный паттерн; компактные PCS-параметры, точные UV/metric defaults; типы по native signature. | I-B |
| `pattern.dot@2` | active | `uv: F.vec2`, `cells: U.ivec2`, `radius: U.float` → `mask: F.mask` | Dot · KEEP | Самостоятельный паттерн; компактные PCS-параметры, точные UV/metric defaults; типы по native signature. | I-B |
| `noise.value@1` | active | `uv: F.vec2`, `cells: U.ivec2`, `seedOffset: U.int` → `out: F.float` | Noise · VARIANT | Value / fBm / Worley / Gradient — явный алгоритм; параметры и defaults зависят от варианта, не объявлять эквивалентными. | III |
| `noise.fbm@1` | active | `uv: F.vec2`, `cells: U.ivec2`, `octaves: U.int`, `lacunarity: U.int`, `gain: U.float`, `seedOffset: U.int` → `out: F.float` | Noise · VARIANT | Value / fBm / Worley / Gradient — явный алгоритм; параметры и defaults зависят от варианта, не объявлять эквивалентными. | III |
| `noise.worley@1` | active | `uv: F.vec2`, `cells: U.ivec2`, `jitter: U.float`, `seedOffset: U.int` → `f1: F.float`, `f2: F.float`, `cellId: F.float` | Noise · VARIANT | Value / fBm / Worley / Gradient — явный алгоритм; параметры и defaults зависят от варианта, не объявлять эквивалентными. | III |
| `noise.gradient@1` | active | `uv: F.vec2`, `cells: U.ivec2`, `seedOffset: U.int` → `out: F.float` | Noise · VARIANT | Value / fBm / Worley / Gradient — явный алгоритм; параметры и defaults зависят от варианта, не объявлять эквивалентными. | III |
| `math.add@1` | active | `a: F.float`, `b: F.float` → `out: F.float` | Add · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.subtract@1` | active | `a: F.float`, `b: F.float` → `out: F.float` | Subtract · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.multiply@1` | active | `a: F.float`, `b: F.float` → `out: F.float` | Multiply · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.divide@1` | active | `a: F.float`, `b: F.float` → `out: F.float` | Divide · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.min@1` | active | `a: F.float`, `b: F.float` → `out: F.float` | Minimum · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.max@1` | active | `a: F.float`, `b: F.float` → `out: F.float` | Maximum · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.pow@1` | active | `a: F.float`, `b: F.float` → `out: F.float` | Power · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.abs@1` | active | `x: F.float` → `out: F.float` | Absolute · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.negate@1` | active | `x: F.float` → `out: F.float` | Negate · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.oneMinus@1` | active | `x: F.float` → `out: F.float` | One Minus · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.fract@1` | active | `x: F.float` → `out: F.float` | Fraction · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.floor@1` | active | `x: F.float` → `out: F.float` | Floor · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.sqrt@1` | active | `x: F.float` → `out: F.float` | Square Root · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.scaleBias@1` | active | `x: F.float`, `scale: U.float`, `bias: U.float` → `out: F.float` | Scale / Bias · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.clamp@1` | active | `x: F.float`, `low: U.float`, `high: U.float` → `out: F.float` | Clamp · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.mix@1` | active | `a: F.float`, `b: F.float`, `t: F.float` → `out: F.float` | Mix · VARIANT | Интерполяция по коэффициенту, linear color; не смешивать с compositing Blend modes. | I-B |
| `math.remap@1` | active | `x: F.float`, `inMin: U.float`, `inMax: U.float`, `outMin: U.float`, `outMax: U.float`, `clamp: U.bool` → `out: F.float` | Remap · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.smoothstep@1` | active | `x: F.float`, `low: U.float`, `high: U.float` → `out: F.float` | Smoothstep · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `math.threshold@1` | active | `x: F.float`, `threshold: U.float` → `out: F.float` | Threshold · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `vector.add2@1` | active | `a: F.vec2`, `b: F.vec2` → `out: F.vec2` | Add · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `vector.scale2@1` | active | `v: F.vec2`, `scale: U.float` → `out: F.vec2` | Scale Vector · KEEP | Vector2 scale не является Color Multiply или физическим Shape Scale. | I-B |
| `vector.length2@1` | active | `v: F.vec2` → `out: F.float` | Vector Length · KEEP | Величина вектора; не присваивать mm без quantity. | I-B |
| `color.mix@1` | active | `a: F.color3`, `b: F.color3`, `t: F.float` → `out: F.color3` | Mix · VARIANT | Интерполяция по коэффициенту, linear color; не смешивать с compositing Blend modes. | I-B |
| `color.multiply@1` | active | `a: F.color3`, `b: F.color3` → `out: F.color3` | Multiply · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `color.scaleBias@1` | active | `color: F.color3`, `scale: U.float`, `bias: U.float` → `out: F.color3` | Scale / Bias · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `color.ramp@1` | active | `x: F.float`, `stops: U.ramp` → `out: F.color3` | Color Ramp · KEEP | Один ramp editor, stop interpolation и linear RGB; структурные данные, не числовой PCS-порт. | I-B |
| `color.luminance@1` | active | `color: F.color3` → `out: F.float` | Convert / Coverage · ADAPTER | Квалифицированная связь или явный advanced convert; luminance, clamp coverage и analytic rasterization различны. Нет F→U. | I-B |
| `color.saturation@1` | active | `color: F.color3`, `amount: U.float` → `out: F.color3` | Saturation · KEEP | Самостоятельная цветовая операция; linear/color-space contract, не смешивать с data gamma. | I-B |
| `color.gamma@1` | active | `color: F.color3`, `gamma: U.float` → `out: F.color3` | Gamma · KEEP | Самостоятельная цветовая операция; linear/color-space contract, не смешивать с data gamma. | I-B |
| `color.over@1` | source candidate | `foreground: F.color4`, `background: F.color4` → `out: F.color4` | Alpha Composite · NATIVE QA PENDING | PT.3 native source implemented; numeric/native qualification pending. | II/III |
| `channel.splitRGB@1` | active | `color: F.color3` → `r: F.float`, `g: F.float`, `b: F.float` | Split Components · VARIANT | Отдельные UV/RGB/Data варианты, frame и encoding сохранены, не читать RGB как raw data. | I-B |
| `channel.combineRGB@1` | active | `r: F.float`, `g: F.float`, `b: F.float` → `out: F.color3` | Combine Components · VARIANT | UV/RGB/Data — строгие варианты, упаковка данных не является цветом. | I-B |
| `channel.packData@1` | active | `r: F.float`, `g: F.float`, `b: F.float` → `out: F.vec3` | Combine Components · VARIANT | UV/RGB/Data — строгие варианты, упаковка данных не является цветом. | I-B |
| `channel.splitData@1` | active | `data: F.vec3` → `r: F.float`, `g: F.float`, `b: F.float` | Split Components · VARIANT | Отдельные UV/RGB/Data варианты, frame и encoding сохранены, не читать RGB как raw data. | I-B |
| `channel.withAlpha@1` | source candidate | `rgb: F.color3`, `alpha: F.float` → `out: F.color4` | Combine Components · NATIVE QA PENDING | PT.3 native source implemented; numeric/native qualification pending. | II/III |
| `channel.splitRGBA@1` | source candidate | `rgba: F.color4` → `rgb: F.color3`, `alpha: F.float` | Split Components · NATIVE QA PENDING | PT.3 native source implemented; numeric/native qualification pending. | II/III |
| `warp.displace@1` | active | `uv: F.vec2`, `displacement: F.vec2`, `strength: U.float` → `out: F.vec2` | Displace UV · KEEP | Явное spatial displacement, separate coordinate contract. | I-B |
| `filter.blur@1` | active | `source: F.float`, `sigmaPx: U.float`, `boundary: U.enum` → `out: F.float` | Blur · VARIANT | Scalar/Color, сохранить neighborhood grid и kernel cost. | I-B |
| `filter.blurColor@1` | active | `source: F.color3`, `sigmaPx: U.float`, `boundary: U.enum` → `out: F.color3` | Blur · VARIANT | Scalar/Color, сохранить neighborhood grid и kernel cost. | I-B |
| `filter.dilate@1` | active | `source: F.float`, `radiusPx: U.int`, `boundary: U.enum` → `out: F.float` | Morphology (Pixels) · VARIANT | Dilate/Erode в px; не объединять с mm distance operations. | I-B |
| `filter.erode@1` | active | `source: F.float`, `radiusPx: U.int`, `boundary: U.enum` → `out: F.float` | Morphology (Pixels) · VARIANT | Dilate/Erode в px; не объединять с mm distance operations. | I-B |
| `filter.levels@1` | active | `source: F.float`, `black: U.float`, `white: U.float`, `gamma: U.float`, `outLow: U.float`, `outHigh: U.float` → `out: F.float` | Levels · VARIANT | Scalar сейчас; color variant только при квалифицированной реализации. | I-B |
| `filter.normalize@1` | source candidate | `source: F.float` → `out: F.float` | Normalize Field · KEEP | Global min/max по всей bake lattice, constant → 0, required source. Native numeric qualification pending. | II/III |
| `normal.fromHeight@1` | active | `height: F.float`, `amplitudeMm: U.float`, `boundary: U.enum` → `out: F.normalTS` | Height to Normal · VARIANT | Normalized+amplitude mm и Physical Height mm — два точных режима, tangent frame и boundary; не менять масштаб. | I-B |
| `normal.flat@1` | active | — → `out: F.normalTS` | Normal · MERGE | Flat normal как default единой Normal; не RGB; uniform route только после qualification. | I-B |
| `normal.strength@1` | active | `normal: F.normalTS`, `strength: U.float` → `out: F.normalTS` | Normal Strength · KEEP | Физический tangent normal, не RGB scaling. | I-B |
| `normal.flipGreen@1` | active | `normal: F.normalTS` → `out: F.normalTS` | Normal Convention · ADAPTER | Явный advanced flip Green / frame convention; не скрывать исправление ориентации. | I-B |
| `normal.combine@1` | active | `base: F.normalTS`, `detail: F.normalTS` → `out: F.normalTS` | Normal Combine · KEEP | RNM, не обычный Blend. | I-B |
| `image.sampleColor@1` | active | `image: U.imageRef`, `uv: F.vec2`, `interpolation: U.enum`, `boundary: U.enum` → `out: F.color3` | Image Source · MERGE | Один реальный ресурс с declared Color/Data/Scalar/Normal и явным mapping; сохранить decode/frame. | I-B |
| `image.sampleData@1` | active | `image: U.imageRef`, `uv: F.vec2`, `interpolation: U.enum`, `boundary: U.enum` → `out: F.vec3` | Image Source · MERGE | Один реальный ресурс с declared Color/Data/Scalar/Normal и явным mapping; сохранить decode/frame. | I-B |
| `image.sampleScalar@1` | active | `image: U.imageRef`, `uv: F.vec2`, `channel: U.enum`, `interpolation: U.enum`, `boundary: U.enum` → `out: F.float` | Image Source · MERGE | Один реальный ресурс с declared Color/Data/Scalar/Normal и явным mapping; сохранить decode/frame. | I-B |
| `image.sampleNormal@1` | active | `image: U.imageRef`, `uv: F.vec2`, `interpolation: U.enum`, `boundary: U.enum` → `out: F.normalTS` | Image Source · MERGE | Один реальный ресурс с declared Color/Data/Scalar/Normal и явным mapping; сохранить decode/frame. | I-B |
| `recipe.call@1` | dynamicComposite | `recipe: U.recipeRef` → `dynamic: dynamic` | Generator / Module Source · RESOURCE | Реальный exact pinned resource и публичный интерфейс, не абстрактная Call-карточка. | I-B/II |
| `filter.curves@1` | active | `source: F.float`, `y0: U.float`, `y1: U.float`, `y2: U.float`, `y3: U.float`, `y4: U.float` → `out: F.float` | Curves · VARIANT | Scalar/Color, exact control curve и channel semantics. | I-B |
| `color.curves@1` | active | `source: F.color3`, `y0: U.float`, `y1: U.float`, `y2: U.float`, `y3: U.float`, `y4: U.float` → `out: F.color3` | Curves · VARIANT | Scalar/Color, exact control curve и channel semantics. | I-B |
| `math.blend@1` | active | `a: F.float`, `b: F.float`, `mask: F.float`, `opacity: U.float`, `blendMode: U.enum` → `out: F.float` | Blend · VARIANT | Masked compositing и opacity; конкретные режимы только по точной сигнатуре, не считать Mix синонимом. | I-B |
| `color.blend@1` | active | `a: F.color3`, `b: F.color3`, `mask: F.float`, `opacity: U.float`, `blendMode: U.enum` → `out: F.color3` | Blend · VARIANT | Masked compositing и opacity; конкретные режимы только по точной сигнатуре, не считать Mix синонимом. | I-B |
| `shape2.circle@1` | active | `centerMm: U.vec2`, `radiusMm: U.float` → `shape: S.shape2` | Circle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.rectangle@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2` → `shape: S.shape2` | Rectangle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.union@1` | active | `a: S.shape2`, `b: S.shape2` → `shape: S.shape2` | Union · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `shape2.intersection@1` | active | `a: S.shape2`, `b: S.shape2` → `shape: S.shape2` | Intersection · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `shape2.difference@1` | active | `a: S.shape2`, `b: S.shape2` → `shape: S.shape2` | Difference · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `shape2.coverage@1` | active | `shape: S.shape2` → `mask: F.mask` | Convert / Coverage · ADAPTER | Квалифицированная связь или явный advanced convert; luminance, clamp coverage и analytic rasterization различны. Нет F→U. | I-B |
| `mask.colorize@1` | active | `mask: F.mask`, `background: U.color3`, `foreground: U.color3` → `out: F.color3` | Colorize · KEEP | Mask + два цвета, реальные PCS входы; не технический cast. | I-B |
| `mask.toScalar@1` | active | `mask: F.mask` → `out: F.float` | Convert / Coverage · ADAPTER | Квалифицированная связь или явный advanced convert; luminance, clamp coverage и analytic rasterization различны. Нет F→U. | I-B |
| `mask.constant@1` | active | `value: U.float` → `out: F.mask` | Mask · MERGE | Coverage [0,1], не произвольный Number; uniform mask и field projection не должны дублировать карточки. | I-B |
| `mask.fromScalar@1` | active | `source: F.float` → `out: F.mask` | Convert / Coverage · ADAPTER | Квалифицированная связь или явный advanced convert; luminance, clamp coverage и analytic rasterization различны. Нет F→U. | I-B |
| `mask.threshold@1` | active | `source: F.float`, `threshold: U.float` → `out: F.mask` | Threshold · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `mask.union@1` | active | `a: F.mask`, `b: F.mask` → `out: F.mask` | Union · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `mask.intersection@1` | active | `a: F.mask`, `b: F.mask` → `out: F.mask` | Intersection · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `mask.difference@1` | active | `a: F.mask`, `b: F.mask` → `out: F.mask` | Difference · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `mask.xor@1` | active | `a: F.mask`, `b: F.mask` → `out: F.mask` | XOR · KEEP | Coverage XOR по существующей алгебре, не объявлять shape CSG без реализации. | I-B |
| `mask.multiply@1` | active | `a: F.mask`, `b: F.mask` → `out: F.mask` | Multiply · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `mask.add@1` | active | `a: F.mask`, `b: F.mask` → `out: F.mask` | Add · VARIANT | Одна семантическая операция, строгий вариант quantity/domain/value kind; сохранить диапазон, ошибки и native algebra; Mask/Color/Vector только где есть соответствующая capability. | I-B |
| `mask.invert@1` | active | `mask: F.mask` → `out: F.mask` | Invert · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `shape2.roundedRect@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2`, `cornerRadiusMm: U.float` → `shape: S.shape2` | Rounded Rectangle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.polygon@1` | active | `centerMm: U.vec2`, `radiusMm: U.float`, `sides: U.int`, `rotationDeg: U.float` → `shape: S.shape2` | Polygon · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.slot@1` | active | `centerMm: U.vec2`, `lengthMm: U.float`, `widthMm: U.float`, `rotationDeg: U.float` → `shape: S.shape2` | Slot / Capsule · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.ring@1` | active | `centerMm: U.vec2`, `outerRadiusMm: U.float`, `innerRadiusMm: U.float` → `shape: S.shape2` | Ring · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.distance@1` | active | `shape: S.shape2` → `sdf: F.sdf2` | Distance · VARIANT | Analytic Shape sampling vs Mask-derived approximate SDF; quality сохранять, no automatic promotion. | I-B |
| `sdf.mask@1` | active | `sdf: F.sdf2`, `featherMm: U.float` → `mask: F.mask` | Distance to Mask · KEEP | Feather mm и SDF semantics; осознанная операция, не generic cast. | I-B |
| `maskShape.circle@1` | active | `centerMm: U.vec2`, `radiusMm: U.float` → `mask: F.mask` | Circle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.rectangle@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2` → `mask: F.mask` | Rectangle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.roundedRect@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2`, `cornerRadiusMm: U.float` → `mask: F.mask` | Rounded Rectangle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.polygon@1` | active | `centerMm: U.vec2`, `radiusMm: U.float`, `sides: U.int`, `rotationDeg: U.float` → `mask: F.mask` | Polygon · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.slot@1` | active | `centerMm: U.vec2`, `lengthMm: U.float`, `widthMm: U.float`, `rotationDeg: U.float` → `mask: F.mask` | Slot / Capsule · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.ring@1` | active | `centerMm: U.vec2`, `outerRadiusMm: U.float`, `innerRadiusMm: U.float` → `mask: F.mask` | Ring · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `mask.distance@1` | active | `mask: F.mask`, `threshold: U.float` → `sdf: F.sdf2` | Distance · VARIANT | Analytic Shape sampling vs Mask-derived approximate SDF; quality сохранять, no automatic promotion. | I-B |
| `mask.dilate@1` | active | `mask: F.mask`, `threshold: U.float`, `distanceMm: U.float` → `mask: F.mask` | Morphology (Metric) · VARIANT | Dilate/Erode по расстоянию mm и threshold; approximate provenance. | I-B |
| `mask.erode@1` | active | `mask: F.mask`, `threshold: U.float`, `distanceMm: U.float` → `mask: F.mask` | Morphology (Metric) · VARIANT | Dilate/Erode по расстоянию mm и threshold; approximate provenance. | I-B |
| `mask.outline@1` | active | `mask: F.mask`, `threshold: U.float`, `distanceMm: U.float` → `mask: F.mask` | Mask Edge · VARIANT | Outline / Inner / Outer, threshold и ширина mm, разные результаты. | I-B |
| `mask.feather@1` | active | `mask: F.mask`, `threshold: U.float`, `distanceMm: U.float` → `mask: F.mask` | Feather Mask · KEEP | Физическая ширина перехода, не Blur px. | I-B |
| `shape2.chamferedRect@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2`, `chamferMm: U.float` → `shape: S.shape2` | Chamfered Rectangle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.chamferedRect@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2`, `chamferMm: U.float` → `mask: F.mask` | Chamfered Rectangle · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.ellipse@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2`, `rotationDeg: U.float` → `shape: S.shape2` | Ellipse · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.ellipse@1` | active | `centerMm: U.vec2`, `sizeMm: U.vec2`, `rotationDeg: U.float` → `mask: F.mask` | Ellipse · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.line@1` | active | `centerMm: U.vec2`, `lengthMm: U.float`, `widthMm: U.float`, `rotationDeg: U.float` → `shape: S.shape2` | Line / Stroke · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.line@1` | active | `centerMm: U.vec2`, `lengthMm: U.float`, `widthMm: U.float`, `rotationDeg: U.float` → `mask: F.mask` | Line / Stroke · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.arc@1` | active | `centerMm: U.vec2`, `radiusMm: U.float`, `widthMm: U.float`, `rotationDeg: U.float`, `sweepDeg: U.float` → `shape: S.shape2` | Arc / Stroke · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.arc@1` | active | `centerMm: U.vec2`, `radiusMm: U.float`, `widthMm: U.float`, `rotationDeg: U.float`, `sweepDeg: U.float` → `mask: F.mask` | Arc / Stroke · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `shape2.sector@1` | active | `centerMm: U.vec2`, `radiusMm: U.float`, `rotationDeg: U.float`, `sweepDeg: U.float` → `shape: S.shape2` | Sector · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `maskShape.sector@1` | active | `centerMm: U.vec2`, `radiusMm: U.float`, `rotationDeg: U.float`, `sweepDeg: U.float` → `mask: F.mask` | Sector · MERGE | Одна геометрия и PCS; Shape и Mask как два типизированных выхода D3, coverage по demand. Сохранить все 11 самостоятельных форм. | I-B |
| `mask.innerEdge@1` | active | `mask: F.mask`, `threshold: U.float`, `distanceMm: U.float` → `mask: F.mask` | Mask Edge · VARIANT | Outline / Inner / Outer, threshold и ширина mm, разные результаты. | I-B |
| `mask.outerEdge@1` | active | `mask: F.mask`, `threshold: U.float`, `distanceMm: U.float` → `mask: F.mask` | Mask Edge · VARIANT | Outline / Inner / Outer, threshold и ширина mm, разные результаты. | I-B |
| `mask.range@1` | active | `source: F.float`, `low: U.float`, `high: U.float` → `mask: F.mask` | Range Mask · KEEP | Интервал low/high, не простая Threshold. | I-B |
| `mask.blend@1` | active | `a: F.mask`, `b: F.mask`, `mask: F.mask`, `opacity: U.float` → `mask: F.mask` | Blend · VARIANT | Masked compositing и opacity; конкретные режимы только по точной сигнатуре, не считать Mix синонимом. | I-B |
| `shape2.translate@1` | active | `shape: S.shape2`, `translationMm: U.vec2` → `shape: S.shape2` | Shape Transform · VARIANT | Translate / Rotate / Uniform Scale / Mirror — стабильные варианты; порядок независимых операций явный, не навязывать общий TRS. | I-B |
| `shape2.rotate@1` | active | `shape: S.shape2`, `pivotMm: U.vec2`, `rotationDeg: U.float` → `shape: S.shape2` | Shape Transform · VARIANT | Translate / Rotate / Uniform Scale / Mirror — стабильные варианты; порядок независимых операций явный, не навязывать общий TRS. | I-B |
| `shape2.scale@1` | active | `shape: S.shape2`, `pivotMm: U.vec2`, `scaleFactor: U.float` → `shape: S.shape2` | Shape Transform · VARIANT | Translate / Rotate / Uniform Scale / Mirror — стабильные варианты; порядок независимых операций явный, не навязывать общий TRS. | I-B |
| `shape2.mirror@1` | active | `shape: S.shape2`, `pivotMm: U.vec2`, `rotationDeg: U.float` → `shape: S.shape2` | Shape Transform · VARIANT | Translate / Rotate / Uniform Scale / Mirror — стабильные варианты; порядок независимых операций явный, не навязывать общий TRS. | I-B |
| `shape2.offset@1` | active | `shape: S.shape2`, `offsetMm: U.float` → `shape: S.shape2` | Offset · VARIANT | Analytic Shape и sampled Distance — разные quality и domain, signed mm. | I-B |
| `shape2.outline@1` | active | `shape: S.shape2`, `widthMm: U.float` → `shape: S.shape2` | Outline / Shell · VARIANT | Analytic vs sampled Distance; width mm, quality и outputs отличаются. | I-B |
| `shape2.smoothUnion@1` | active | `a: S.shape2`, `b: S.shape2`, `blendMm: U.float` → `shape: S.shape2` | Union · VARIANT | Shape CSG mode smooth с blendMm; не включать у Mask; exact/approx quality по нативной реализации. | I-B |
| `shape2.smoothIntersection@1` | active | `a: S.shape2`, `b: S.shape2`, `blendMm: U.float` → `shape: S.shape2` | Intersection · VARIANT | Shape CSG mode smooth с blendMm; не включать у Mask; exact/approx quality по нативной реализации. | I-B |
| `shape2.smoothDifference@1` | active | `a: S.shape2`, `b: S.shape2`, `blendMm: U.float` → `shape: S.shape2` | Difference · VARIANT | Shape CSG mode smooth с blendMm; не включать у Mask; exact/approx quality по нативной реализации. | I-B |
| `shape2.invert@1` | active | `shape: S.shape2` → `shape: S.shape2` | Invert · VARIANT | Shape CSG и Mask coverage — явные разные варианты; результат и качество не смешивать. | I-B |
| `shape2.chamferUnion@1` | active | `a: S.shape2`, `b: S.shape2`, `blendMm: U.float` → `shape: S.shape2` | Union · VARIANT | Shape CSG mode chamfer с blendMm; не включать у Mask; exact/approx quality по нативной реализации. | I-B |
| `shape2.chamferIntersection@1` | active | `a: S.shape2`, `b: S.shape2`, `blendMm: U.float` → `shape: S.shape2` | Intersection · VARIANT | Shape CSG mode chamfer с blendMm; не включать у Mask; exact/approx quality по нативной реализации. | I-B |
| `shape2.chamferDifference@1` | active | `a: S.shape2`, `b: S.shape2`, `blendMm: U.float` → `shape: S.shape2` | Difference · VARIANT | Shape CSG mode chamfer с blendMm; не включать у Mask; exact/approx quality по нативной реализации. | I-B |
| `sdf.redistance@1` | active | `sdf: F.sdf2` → `sdf: F.sdf2` | Redistance · KEEP | Advanced grid операция; не терять approximate quality. | I-B |
| `sdf.offset@1` | active | `sdf: F.sdf2`, `offsetMm: U.float` → `sdf: F.sdf2` | Offset · VARIANT | Analytic Shape и sampled Distance — разные quality и domain, signed mm. | I-B |
| `sdf.outline@1` | active | `sdf: F.sdf2`, `widthMm: U.float` → `sdf: F.sdf2` | Outline / Shell · VARIANT | Analytic vs sampled Distance; width mm, quality и outputs отличаются. | I-B |
| `array.linear@1` | active | `shape: S.shape2`, `arrayCount: U.int`, `pitchOrExtentMm: U.float`, `spacingMode: U.enum`, `alignment: U.enum`, `rotationDeg: U.float` → `shape: S.shape2`, `instances: S.instances2` | Array · Linear · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.rectangular@1` | active | `shape: S.shape2`, `arrayCounts: U.ivec2`, `pitchOrExtentXYMm: U.vec2`, `spacingMode: U.enum`, `alignment: U.enum`, `rotationDeg: U.float` → `shape: S.shape2`, `instances: S.instances2` | Array · Rectangular · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.radial@1` | active | `shape: S.shape2`, `arrayCount: U.int`, `pcdMm: U.float`, `sourcePivotMm: U.vec2`, `centerMm: U.vec2`, `startAngleDeg: U.float`, `sweepDeg: U.float`, `orientation: U.enum` → `shape: S.shape2`, `instances: S.instances2` | Array · Radial · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.staggered@1` | active | `shape: S.shape2`, `arrayCounts: U.ivec2`, `pitchXYMm: U.vec2`, `rowShift: U.float`, `alignment: U.enum`, `rotationDeg: U.float` → `shape: S.shape2`, `instances: S.instances2` | Array · Staggered · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.concentric@1` | active | `shape: S.shape2`, `arrayCount: U.int`, `pcdMm: U.float`, `sourcePivotMm: U.vec2`, `centerMm: U.vec2`, `startAngleDeg: U.float`, `sweepDeg: U.float`, `orientation: U.enum`, `ringCount: U.int`, `ringPitchMm: U.float` → `shape: S.shape2`, `instances: S.instances2` | Array · Concentric · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.mirror@1` | active | `shape: S.shape2`, `pivotMm: U.vec2`, `rotationDeg: U.float`, `mirrorAxes: U.enum` → `shape: S.shape2`, `instances: S.instances2` | Array · Mirror · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.border@1` | active | `shape: S.shape2`, `arrayCounts: U.ivec2`, `spanMm: U.vec2`, `sourcePivotMm: U.vec2`, `centerMm: U.vec2`, `rotationDeg: U.float` → `shape: S.shape2`, `instances: S.instances2` | Array · Border · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.corner@1` | active | `shape: S.shape2`, `spanMm: U.vec2`, `sourcePivotMm: U.vec2`, `centerMm: U.vec2`, `rotationDeg: U.float` → `shape: S.shape2`, `instances: S.instances2` | Array · Corner · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.scatter@1` | active | `shape: S.shape2`, `arrayCount: U.int`, `spanMm: U.vec2`, `sourcePivotMm: U.vec2`, `centerMm: U.vec2`, `rotationDeg: U.float`, `scatterSeed: U.int` → `shape: S.shape2`, `instances: S.instances2` | Array · Scatter · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `array.instanceData@2` | active | `instances: S.instances2`, `seedOffset: U.int` → `id: F.id`, `random: F.float`, `localUV: F.vec2` | Instance Data · KEEP | ID / Random / Local UV как разные typed outputs; ID не цвет. | I-B |
| `instance.select@1` | active | `id: F.id`, `instanceId: U.int` → `mask: F.mask` | Instance Selection · VARIANT | Select и Suppress явные варианты, сохранять identity и порядок. | I-B |
| `instance.visualize@1` | active | `id: F.id` → `out: F.float` | Visualize Instance IDs · DIAGNOSTIC | Явная диагностическая визуализация; не подменяет ID, доступна advanced при необходимости. | I-B |
| `array.path@1` | active | `shape: S.shape2`, `arrayCount: U.int`, `pathStartMm: U.vec2`, `pathCornerMm: U.vec2`, `pathEndMm: U.vec2`, `sourcePivotMm: U.vec2`, `pathOrientation: U.enum` → `shape: S.shape2`, `instances: S.instances2` | Array · Path · KEEP | Самостоятельная схема размещения; Shape + Instances; компактные Count/Length/Angle/Enum. Не один комбайн с десятками неактивных параметров. | I-B |
| `instance.suppress@1` | active | `instances: S.instances2`, `instanceId: U.int` → `instances: S.instances2` | Instance Selection · VARIANT | Select и Suppress явные варианты, сохранять identity и порядок. | I-B |
| `instance.toShape@1` | active | `instances: S.instances2` → `shape: S.shape2` | Instances to Shape · KEEP | Явная потеря instance identity; не скрывать в автоматическом соединении. | I-B |
| `profile.raised@1` | active | `sdf: F.sdf2`, `heightMm: U.float`, `bevelWidthMm: U.float`, `profileMode: U.enum`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | Raised — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `profile.recess@1` | active | `sdf: F.sdf2`, `heightMm: U.float`, `bevelWidthMm: U.float`, `profileMode: U.enum`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | Recess — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `height.fromScalar@1` | active | `source: F.float`, `amplitudeMm: U.float`, `baseMm: U.float` → `height: F.height` | Physical Height · KEEP | Амплитуда и base mm; явно определённая физическая интерпретация scalar. | I-B |
| `height.add@1` | active | `a: F.height`, `b: F.height` → `height: F.height` | Add · VARIANT | Physical Height mm; не нормализовать до scalar. | I-B |
| `height.encode@1` | active | `height: F.height`, `minHeightMm: U.float`, `maxHeightMm: U.float` → `out: F.float` | Encode Height · KEEP | Явный диапазон mm для экспортируемых данных; не терять исходный height. | I-B |
| `height.normal@1` | active | `height: F.height` → `out: F.normalTS` | Height to Normal · VARIANT | Normalized+amplitude mm и Physical Height mm — два точных режима, tangent frame и boundary; не менять масштаб. | I-B |
| `profile.vGroove@1` | active | `sdf: F.sdf2`, `heightMm: U.float`, `widthMm: U.float`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | V-Groove — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `profile.uGroove@1` | active | `sdf: F.sdf2`, `heightMm: U.float`, `widthMm: U.float`, `coreFraction: U.float`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | U-Groove — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `profile.rim@1` | active | `sdf: F.sdf2`, `heightMm: U.float`, `widthMm: U.float`, `coreFraction: U.float`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | Rim — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `profile.countersink@1` | active | `sdf: F.sdf2`, `heightMm: U.float`, `bevelWidthMm: U.float`, `stepHeightMm: U.float`, `shelfWidthMm: U.float`, `innerWidthMm: U.float`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | Countersink — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `profile.stepped@1` | active | `sdf: F.sdf2`, `heightMm: U.float`, `bevelWidthMm: U.float`, `stepHeightMm: U.float`, `shelfWidthMm: U.float`, `innerWidthMm: U.float`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | Stepped — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `height.min@1` | active | `a: F.height`, `b: F.height` → `height: F.height` | Minimum · VARIANT | Physical Height mm; signed range. | I-B |
| `height.max@1` | active | `a: F.height`, `b: F.height` → `height: F.height` | Maximum · VARIANT | Physical Height mm; signed range. | I-B |
| `height.blend@1` | active | `a: F.height`, `b: F.height`, `mask: F.mask`, `opacity: U.float` → `height: F.height` | Blend · VARIANT | Physical Height + Mask/Opacity; не color compositing. | I-B |
| `profile.custom@1` | active | `sdf: F.sdf2`, `knot0: U.vec2`, `knot1: U.vec2`, `knot2: U.vec2`, `knot3: U.vec2`, `knot4: U.vec2`, `customInterpolation: U.enum`, `allowApproximate: U.bool` → `height: F.height`, `feature: F.mask`, `edge: F.mask` | Relief Profile · VARIANT | Custom — явный режим, отдельные параметры; Height/Feature/Edge; signed mm и allowApproximate. Не смешивать профиль с материалом. | III |
| `surface.microstructure@1` | active | `microMode: U.enum`, `periodMm: U.vec2`, `axis: U.enum`, `seedOffset: U.int` → `out: F.float` | Metric Microstructure · KEEP | Физический период и axis/seed; не generic UV noise. | III |
| `surface.periodicDistance@1` | active | `periodicShape: U.enum`, `periodMm: U.vec2`, `featureSizeMm: U.vec2` → `sdf: F.sdf2` | Metric Periodic Distance · KEEP | Distance output, physical period и feature size. | III |
| `surface.periodicRelief@1` | active | `periodicRelief: U.enum`, `periodMm: U.vec2`, `featureSizeMm: U.vec2`, `heightMm: U.float` → `height: F.height`, `feature: F.mask`, `opening: F.mask` | Metric Periodic Relief · KEEP | Height/Feature/Opening; самостоятельная операция, physical units. | III |

## 5. PCS — все 19 native control variants

| Native ID | Target card | Решение |
|---|---|---|
| `control.number@1` | Number | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.length@1` | Length | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.angle@1` | Angle | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.integer@1` | Integer / Count | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.boolean@1` | Boolean | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.vector2@1` | Vector | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.vector3@1` | Vector | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.color@1` | Color | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.add.scalar@1` | Add | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.sub.scalar@1` | Subtract | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.mul.scalar@1` | Multiply | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.div.scalar@1` | Divide | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.add.length@1` | Add | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.sub.length@1` | Subtract | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.mul.lengthScalar@1` | Multiply | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.div.lengthScalar@1` | Divide | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.div.lengthLength@1` | Divide | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.add.angle@1` | Add | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |
| `control.sub.angle@1` | Subtract | Сохранять точную quantity, unit, dimensional algebra и validation; не превращать в F.float автоматически. |

## 6. Material — все 55 palette rows

Порты из presentation registry, не обещание native wire; planned не становятся active.

| Registry ID | AS-IS status | Presentation ports | Target card / decision | Обоснование | Block |
|---|---|---|---|---|---|
| `action.material@1` | active | — → — | Material Source · ACTION | Создать обычный Material resource; команда не вычислительная нода. | I-B |
| `action.generator@1` | active | — → — | Generator Source · ACTION | Открыть GENERATOR в Add mode, actual exact instance. | I-B |
| `action.texture@1` | active | — → — | Image Source · ACTION | Import resource; не самостоятельная операция. | I-B |
| `material.blend@1` | active | `base: B.material`, `top: B.material`, `mask: V.mask` → `material: B.material` | Material Blend · KEEP | Bundle semantics, distinct from channel Blend; partial policy II. | I-B |
| `material.overlay@1` | active | `base: B.material`, `detail: B.material` → `material: B.material` | Detail Overlay · KEEP | Выбранные слоты и режимы, остальные неизменны. | I-B |
| `material.combine@1` | active | `baseColor: V.color3`, `metalness: V.scalar`, `roughness: V.scalar`, `coatWeight: V.scalar`, `normal: V.normalTS`, `emission: V.color3` → `material: B.material` | Combine Material · KEEP | Только присутствующие каналы; не invent defaults. | I-B |
| `material.split@1` | active | `material: B.material` → `baseColor: V.color3`, `metalness: V.scalar`, `roughness: V.scalar`, `coatWeight: V.scalar`, `normal: V.normalTS`, `emission: V.color3` | Split Material · KEEP | Типизированные каналы, отсутствие явно. | I-B |
| `material.layer@1` | planned | `base: B.material`, `layer: B.material` → `material: B.material` | Physical Layer · DEFER | Физический слой не равен linear Blend; II optical closure. Неактивная planned позиция; не включать до native qualification. | II/V |
| `value.float@1` | active | — → `value: V.scalar` | Number · MERGE | Uniform scalar PCS, не ограничивать все числа PBR диапазоном. | I-B |
| `value.color@1` | active | — → `value: V.color3` | Color · MERGE | Тот же authoring intent, native material constant; direct Generator uniform transport pending. | I-B |
| `value.vector@1` | planned | — → `value: U.vec3` | Vector · DEFER | Vector wire/frame capability ещё planned. Неактивная planned позиция; не включать до native qualification. | II/V |
| `value.parameter@1` | active | — → `value: V.scalar` | Parameter · KEEP | Именованный типизированный параметр / exposed control; не дублировать локальные константы. | I-B |
| `value.mask@1` | active | — → `value: V.mask` | Mask · MERGE | Coverage constant, строгий [0,1]. | I-B |
| `value.normal@1` | active | — → `value: V.normalTS` | Normal · MERGE | Unit vector с frame, не RGB. | I-B |
| `mask.invert@1` | active | `a: V.mask` → `mask: V.mask` | Invert · VARIANT | Mask coverage | I-B |
| `mask.union@1` | active | `a: V.mask`, `b: V.mask` → `mask: V.mask` | Union · VARIANT | Mask coverage | I-B |
| `mask.intersect@1` | active | `a: V.mask`, `b: V.mask` → `mask: V.mask` | Intersection · VARIANT | Mask coverage | I-B |
| `mask.subtract@1` | active | `a: V.mask`, `b: V.mask` → `mask: V.mask` | Difference · VARIANT | Mask coverage | I-B |
| `mask.multiply@1` | active | `a: V.mask`, `b: V.mask` → `mask: V.mask` | Multiply · VARIANT | Mask coverage | I-B |
| `mask.xor@1` | active | `a: V.mask`, `b: V.mask` → `mask: V.mask` | XOR · KEEP | Mask coverage | I-B |
| `mask.add@1` | active | `a: V.mask`, `b: V.mask` → `mask: V.mask` | Add · VARIANT | Mask coverage | I-B |
| `mask.threshold@1` | planned | `mask: V.mask` → `mask: V.mask` | Threshold · VARIANT | Mask variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `mask.remap@1` | planned | `mask: V.mask` → `mask: V.mask` | Remap · VARIANT | Mask variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `mask.feather@1` | planned | `mask: V.mask` → `mask: V.mask` | Feather Mask · KEEP | Metric coverage; requires context Неактивная planned позиция; не включать до native qualification. | II/V |
| `color.mix@1` | planned | `a: V.color3`, `b: V.color3`, `mask: V.mask` → `color: V.color3` | Mix · VARIANT | Linear color variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `color.tint@1` | planned | `color: V.color3`, `tint: V.color3` → `color: V.color3` | Tint · KEEP | Explicit color correction; not silently Multiply Неактивная planned позиция; не включать до native qualification. | II/V |
| `color.ramp@1` | planned | `value: V.scalar` → `color: V.color3` | Color Ramp · KEEP | Typed stops and interpolation Неактивная planned позиция; не включать до native qualification. | II/V |
| `color.levels@1` | planned | `color: V.color3` → `color: V.color3` | Levels · VARIANT | Color variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `scalar.multiply@1` | planned | `a: V.scalar`, `b: V.scalar` → `value: V.scalar` | Multiply · VARIANT | Scalar variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `scalar.mix@1` | planned | `a: V.scalar`, `b: V.scalar`, `mask: V.mask` → `value: V.scalar` | Mix · VARIANT | Scalar variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `scalar.clamp@1` | planned | `value: V.scalar` → `value: V.scalar` | Clamp · VARIANT | Scalar variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `scalar.scale-bias@1` | planned | `value: V.scalar` → `value: V.scalar` | Scale / Bias · VARIANT | Scalar variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `scalar.remap@1` | planned | `value: V.scalar` → `value: V.scalar` | Remap · VARIANT | Scalar variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `normal.blend@1` | active | `base: V.normalTS`, `top: V.normalTS`, `mask: V.mask` → `normal: V.normalTS` | Normal Blend · KEEP | Normalized interpolation, same frame; not RNM | I-B |
| `normal.combine@1` | active | `base: V.normalTS`, `detail: V.normalTS` → `normal: V.normalTS` | Normal Combine · KEEP | RNM, not interpolation | I-B |
| `normal.strength@1` | planned | `normal: V.normalTS` → `normal: V.normalTS` | Normal Strength · KEEP | Frame-safe operation Неактивная planned позиция; не включать до native qualification. | II/V |
| `height.blend@1` | planned | `base: V.height`, `top: V.height`, `mask: V.mask` → `height: V.height` | Blend · VARIANT | Physical height variant Неактивная planned позиция; не включать до native qualification. | II/V |
| `height.normal@1` | planned | `height: V.height` → `normal: V.normalTS` | Height to Normal · VARIANT | Physical height/normalized mode only with qualified contract Неактивная planned позиция; не включать до native qualification. | II/V |
| `mapping.metric@1` | active | — → `mapping: C.mapping` | Metric Mapping · KEEP | Actual instance mapping; source-specific physical dimensions | I-B |
| `mapping.sample@1` | active | `field: F.mask`, `mapping: C.mapping` → `value: V.mask` | Sample Field · VARIANT | Advanced explicit sampling; not required for every direct source link | I-B |
| `mapping.transform@1` | planned | `mapping: C.metricUV` → `mapping: C.metricUV` | Mapping Transform · KEEP | Distinct surface mapping coordinate contract Неактивная planned позиция; не включать до native qualification. | II/V |
| `mapping.planar@1` | planned | — → `mapping: C.metricUV` | Planar Mapping · KEEP | Explicit projection context Неактивная planned позиция; не включать до native qualification. | II/V |
| `mapping.object@1` | planned | — → `position: V.vec3` | Object Space · KEEP | Object frame and transform identity Неактивная planned позиция; не включать до native qualification. | II/V |
| `context.geometry@1` | planned | — → `signal: V.context` | Geometry Context · KEEP | GAS typed attributes, no implicit RGB Неактивная planned позиция; не включать до native qualification. | II/V |
| `context.variation@1` | planned | — → `value: U.float` | Object Variation · KEEP | Stable context identity/seed Неактивная planned позиция; не включать до native qualification. | II/V |
| `context.direction@1` | planned | — → `direction: V.vec3` | Direction · KEEP | Frame declared Неактивная planned позиция; не включать до native qualification. | II/V |
| `context.position@1` | planned | — → `position: V.vec3` | Position · KEEP | Frame and unit declared Неактивная planned позиция; не включать до native qualification. | II/V |
| `modifier.wear@1` | planned | `mask: V.mask` → `mask: V.mask` | Wear · KEEP | Professional surface workflow Неактивная planned позиция; не включать до native qualification. | IV/V |
| `modifier.scratches@1` | planned | `mask: V.mask` → `mask: V.mask` | Scratches · KEEP | Professional surface workflow Неактивная planned позиция; не включать до native qualification. | IV/V |
| `modifier.dirt@1` | planned | `mask: V.mask` → `mask: V.mask` | Dirt · KEEP | Professional surface workflow Неактивная planned позиция; не включать до native qualification. | IV/V |
| `modifier.dust@1` | planned | `mask: V.mask` → `mask: V.mask` | Dust · KEEP | Professional surface workflow Неактивная planned позиция; не включать до native qualification. | IV/V |
| `modifier.micro-detail@1` | planned | `mask: V.mask` → `mask: V.mask` | Micro Detail · KEEP | Professional surface workflow Неактивная planned позиция; не включать до native qualification. | IV/V |
| `reuse.group@1` | planned | `input: B.material` → `output: B.material` | Material Group · KEEP | Explicit reuse/closure; not duplicate resource Неактивная planned позиция; не включать до native qualification. | II/V |
| `reuse.master@1` | planned | — → `material: B.material` | Master Material · KEEP | Exact revision and public interface Неактивная planned позиция; не включать до native qualification. | II/V |
| `reuse.instance@1` | planned | — → `material: B.material` | Material Instance · KEEP | Exact master pin and instance overrides Неактивная planned позиция; не включать до native qualification. | II/V |

### 6.1 Все 24 native Material wire IDs

| Native ID | Target / связь с палитрой |
|---|---|
| `source.material@1` | Material Source — Actual material ID, не selector proxy. |
| `source.generator@1` | Generator Source — Actual exact instance/output; typed result, not mandatory field. |
| `value.float@1` | value.float@1 |
| `value.color@1` | value.color@1 |
| `value.mask@1` | value.mask@1 |
| `value.normal@1` | value.normal@1 |
| `value.parameter@1` | value.parameter@1 |
| `mapping.metric@1` | mapping.metric@1 |
| `mapping.sample@1` | mapping.sample@1 |
| `compiler.convertUniform@1` | Native conversion — Внутренний адаптер; не selectable palette entry. |
| `material.combine@1` | material.combine@1 |
| `material.split@1` | material.split@1 |
| `material.blend@1` | material.blend@1 |
| `material.overlay@1` | material.overlay@1 |
| `material.output@1` | Material Output — Семантическая граница bundle/material, не отдельный assignable resource. |
| `mask.invert@1` | mask.invert@1 |
| `mask.union@1` | mask.union@1 |
| `mask.intersect@1` | mask.intersect@1 |
| `mask.subtract@1` | mask.subtract@1 |
| `mask.multiply@1` | mask.multiply@1 |
| `mask.xor@1` | mask.xor@1 |
| `mask.add@1` | mask.add@1 |
| `normal.blend@1` | normal.blend@1 |
| `normal.combine@1` | normal.combine@1 |

## 7. Output — 13 текущих семантик, не 13 вычислительных нод

Одна авторская Output карточка с объявленной role и typed source. Role может быть generic или material slot. Не применять PNG encoding к uniform result. Возможность альтернативного типа определяется native descriptor и exact wire; не вводить неявный F→U.

| Semantic | AS-IS type / encoding | Material slot | Target policy |
|---|---|---|---|
| Base Color (`baseColor`) | `F.color3` / `srgb8.rgb` | base_color | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Normal (Tangent Space) (`normalTS`) | `F.normalTS` / `normal8.rgb` | geometry_normal | Tangent frame preserved; flat/constant normal direct only when qualified, never RGB color. |
| Roughness (`roughness`) | `F.float` / `data8.r` | specular_roughness | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Metalness (`metalness`) | `F.float` / `data8.r` | base_metalness | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Coat Weight (`coat`) | `F.float` / `data8.r` | coat_weight | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Emission Color (`emissionColor`) | `F.color3` / `srgb8.rgb` | emission_color | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Height (`height`) | `F.float` / `data16.r` | — | Current normalized scalar export; metric F.height separate typed result; explicit encode range for Bake. |
| Ambient Occlusion (AO) (`ao`) | `F.float` / `data8.r` | — | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Mask (`mask`) | `F.mask` / `data8.r` | — | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Scalar Data (`data`) | `F.float` / `data8.r` | — | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Color (RGB) (`color`) | `F.color3` / `srgb8.rgb` | — | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Color + Alpha (RGBA) (`colorAlpha`) | `F.color4` / `srgb8.rgba` | — | Typed value or field as explicitly declared; native uniform route requires admission; encoding only at requested bake/storage/display. |
| Packed Data (RGB) (`packedData`) | `F.vec3` / `data8.rgb` | — | Raw data vector distinct from RGB color; channel encoding only at export. |

## 8. Порядок реализации и qualification

1. I-B: native authoring descriptors + lowering for Color/Number + typed uniform outputs and exact revisions. Reuse Material constants, no PNG/texture allocation for constant; verify native transport and actual viewer. Unsupported combinations reject, no writer activation until consumers agree.
2. I-B: 11 dual-output shapes; common PCS descriptors, exact variants for supported math and native editor admission; common compact Inspector and batched typed Node Preview; remove transitional modes only after parity.
3. I-B: Generator Library only, Save/Open/Save Revision/Bake/Material route; preserve source graph and native values; full UI refresh. Existing 110 gates remain.
4. II: UMP, context, partial bundles, typed geometry/normal/optical capabilities; no ABI expansion in I-B. III: professional Generator palette and all variants examples, independent numerical oracle, 321 assets review in existing register. IV/V: advanced surfaces and Material workflows.
5. Per exact variant: descriptor ID/ports/ranges/defaults/units; native lowering & error tests; output semantics + constant/field/context proof; authoring edit/history/reopen; real preview; lesson in GENERATOR; Windows actual qualification. No artificial increase in acceptance PASS.

### Open decisions / blockers

Grouping proposals (Noise, Shape Transform, Relief Profile, typed operation families) need artist review and exact per-variant descriptor design. No final palette cardinality claimed; 177 native source kernels are not 176 cards. No direct uniform wire, new op IDs, GPU change or runtime implementation in this patch. Existing inactive/planned rows remain unavailable. Generator/Material scopes reviewed; source assets and other workspaces not re-audited.


## Утверждение и дальнейший Material Graph review

Решения D20 утверждены владельцем как стандарт авторской организации, а не квалификация runtime. Материальная часть этой ревизии — inventory и preliminary dispositions; отдельная детальная проверка Material Graph перед cutover обязательна по Master Plan. DEV_18 начинает реализацию Number/Color; exact IDs остаются прежними, отдельные typed field ports добавлены в native projection, не в legacy registry.

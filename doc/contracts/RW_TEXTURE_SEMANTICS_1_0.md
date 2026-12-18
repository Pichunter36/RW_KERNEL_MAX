# RW_TEXTURE_SEMANTICS_1_0 — Типы текстур и семантика каналов

**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

## 1. Разделение атрибутов

Texture semantic (смысл сигнала), source encoding (способ представления), color space/transfer, channel layout, sample encoding, units/range, alpha policy, mapping и GPU format — независимые поля. НЕЛЬЗЯ определять semantic по RGB, имени файла или расширению. Типизация обязательна при импорте/публикации; неоднозначность требует явного выбора. Texture semantic не подменяет material input slot, а проверяется на совместимость с ним.

| Semantic family | Компоненты / диапазон | Интерпретация |
|---|---|---|
| baseColor, color, emissionColor (LDR) | RGB [0,1] | sRGB transfer в типовом source, linear-sRGB при обработке |
| emissionHDR, environmentHDR | RGB finite, обычно >=0 | linear HDR, gamut указан, без clamp |
| roughness, metalness, coatWeight, coatRoughness, ambientOcclusion, transmissionWeight, anisotropyStrength | scalar [0,1] | linear data, физическая семантика material model |
| mask, opacity | scalar [0,1] | mask/coverage или continuous opacity явно |
| normalTS | XYZ unit; XYZ signed после decode | tangent-space, convention явна |
| directionField | 2D/3D signed vector | нормализованный или с magnitude по descriptor |
| height, displacement | scalar normalized или finite metric | мм либо явная scale/bias |
| packedData | R/G/B/A | независимые типизированные каналы |
| objectId, materialId | unsigned integer | point sample, не интерполировать |

Имена действующего PT contract (`baseColor`, `normalTS`, `packedData`, `data`, `color` и т.д.) не переименовывать молча. Slot mapping выполняется через versioned compatibility table: RC227 base_color/emission_color, specular_roughness/base_metalness/coat_weight/geometry_normal. Новые семантики — каталог, не активные входы.

## 2. Цвет, alpha, normal

Working color space linear-sRGB (см. Material Architecture). Source transfer/profile обязателен; ICC/широкий gamut требуют явной конверсии. Color decode sRGB → linear; mip filtering linear; для sRGB GPU storage linear → sRGB, shader получает linear аппаратно. Alpha линейный, не gamma. Straight/premultiplied/none/cutout policy явны; alpha не является цветовым каналом. Нельзя автоматически трактовать произвольный четвертый канал как opacity.

Normal contract: UV origin top-left, tangent basis и green sign фиксируются существующей MikkTSpace-convention/target adapter; зеркальность, rotation и nonuniform repeat проверяются с текущим mapping. UNORM XY -> signed XY, Z=sqrt(max(0,1-dot(XY,XY))) затем normalize. Только для верхней полусферы (source z >= 0 после canonical decode); отрицательный Z, magnitude/3D direction — полный vector storage. Degenerate/nonfinite input диагностируется, не silently replaced. Source transform зелёного канала применяется ровно один раз.

## 3. Channel layout и физические величины

Пример проектного descriptor (не wire RC227):
```json
{"semantic":"packedData","colorSpace":"data","channels":{"r":"ambientOcclusion","g":"roughness","b":"metalness","a":"coatWeight"},"alphaPolicy":"data"}
```
Упаковка разрешена при совместимых extents, mip policy, addressing, UV/mapping/LOD для совместного fetch. Иначе можно хранить packed image с отдельными fetches, либо отказаться от packing. Source individual maps сохраняются. Отсутствующий канал не заменять произвольной константой; default определяет материал или явно target profile. Generic data требует explicit slot/channel binding.

Height normalized: `heightMm = minMm + sample*(maxMm-minMm)` с finite ordered bounds. Signed metric field хранит физическое значение непосредственно. Tile size — независимый от высоты metric U/V, mapping convert mm→m ровно один раз. Clamp/scale/quantization не допускаются без явного профиля. IDs — integer exact, запрет averaging/BC.

## 4. Валидация и границы

Перед compiler проверяются semantic/channel count, source encoding, finite ranges, precision, alpha, orientation, tile dimensions, slot compatibility. Unknown semantic/enum/profile → explicit unsupported. DATA16/Height могут быть авторитетным source, но RC227 material picker их не назначает; TX-стандарт не активирует новые slots. Для normal XYZ проверять angular error; для height — мм; для packed data — per-channel. Детерминированные diagnostic codes проектируются на TX.1/2, UI не подменяет validation.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [Format Registry](RW_TEXTURE_FORMAT_REGISTRY_1_0.md) · [Mip Policy](RW_TEXTURE_MIP_POLICY_1_0.md).

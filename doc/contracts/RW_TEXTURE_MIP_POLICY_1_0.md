# RW_TEXTURE_MIP_POLICY_1_0 — Типизированная фильтрация

**Версия:** 1.0 · **Дата:** 2026-11-28 · **Статус:** утверждённое направление / целевой проект стандарта; реализация и wire ABI не заморожены. База RC227 / S20F224. Документационная поставка, без изменений runtime.

Слова «ДОЛЖЕН», «НЕЛЬЗЯ», «МОЖЕТ» задают требования к будущей реализации, а не заявление о текущих возможностях. Численные пороги качества, конкретные версии кодеков и новые бинарные ABI утверждаются на соответствующих gates.

## 1. Правила pyramid

Mip generation предшествует quantization и BC encoding; из source/canonical high-precision fields, не из предыдущего lossy encoded level. Full pyramid: W_i=max(1,floor(W_{i-1}/2)), H_i аналогично; последняя 1×1, rectangular/NPOT допустимы для uncompressed. Filter covers full source support (odd extent weights), deterministic phase/edge policy and row origin. Mip0 соответствует выбранному target extent; resize — отдельная explicit operation. For tileable source use periodic policy where filter support crosses boundary; clamp for nonperiodic source. Mip dimensions/layout validated, no implicit crop. Sampler address mode is binding-level unless it actually changes filtered payload; in that case explicit policy in compilation key.

| Semantic | Baseline policy | Additional policy gate |
|---|---|---|
| LDR Color | Area filter in linear working RGB | gamut/transfer explicit |
| Color + straight Alpha | alpha-weighted/premultiplied filter; unpremultiply where alpha>0, zero-alpha defined | alpha coverage/cutout separate |
| Scalar data | independent normalized/metric area filter | roughness BRDF-aware candidate |
| Normal TS | decode unit vectors, vector average, normalize | variance-aware roughness coupling |
| Direction field | signed vector average, magnitude policy explicit | zero direction diagnostic |
| Height | metric average | separate min/max pyramid for conservative bounds |
| Mask/Opacity | average for continuous coverage | threshold-preserving cutout coverage |
| Packed Data | per-channel policy | correlated policies explicitly declared |
| HDR Environment | linear HDR filter | separate solid-angle/IBL prefilter target |
| Integer ID | no averaging; no mip or deterministic nearest | explicit picking semantics |

## 2. Color and alpha

For sRGB sources decode transfer first. RGB average in linear space (0 and 1 average = 0.5 linear, then encode ~0.735 sRGB). Alpha is linear. For straight alpha, sum color*alpha*weight / sum(alpha*weight) if alpha>0; transparent RGB policy explicit (zero baseline), preserve alpha coverage separately. Coverage-preserving mip uses material cutout threshold as explicit input and measured base target coverage; no changing committed opacity threshold. Alpha data packing is not opacity; it gets its own scalar policy. No global gamma on data or normals.

## 3. Normal and roughness

Decode signed canonical unit normals before filtering; respect green-axis conversion and tangent convention. Average vector `m = sum(w*n)`, variance proxy `1 - clamp(length(m),0,1)`; normalized direction if nonzero. Degenerate average handled by explicit diagnostic or documented policy, never incidental NaN. For BC5 positive Z, ensure upper hemisphere, reconstruct after sample and normalize. Normal mip variance lost by renormalization must be measured; Toksvig/BRDF-aware methods are candidate research, not a frozen formula. Joint Roughness mip correction only when normal+roughness dependencies and mapping compatible, roughness convention (perceptual vs microfacet alpha) explicit; key includes both source hashes, filter versions, and any physical scale actually used. Do not modify authoring roughness factor or source image. Separate reference and derived profiles, test grazing reflections, motion shimmer and mirrored UV.

## 4. Height and packed data

Height normalized decode uses metric scale/bias before filtering if required; resulting error measured in mm. Average mip for texture sampling, conservative min/max pyramid is different artifact with typed layout; never substitute average for geometric bounds. Packed data uses each channel's semantic filtering before interleave. If different requested extents/filter policies cannot coexist, reject packing or emit separate artifacts. Integer IDs preserved exactly; filter no interpolation; no BC.

## 5. Gate TX.2

Current RC227 common RGBA32F area mips are reference baseline, not a claim of specialized normal/alpha/roughness filtering. TX.2 tests: odd 7×5 and 1×N, complete 4K chain, constant invariance, linear black-white color, alpha transparent edge, tile seam phase, known normals incl mirrored maps, height physical ramps, packed channel isolation, finite/zero-vector handling. Compare source reference and runtime decoded mip samples. Benchmark filter cost, peak CPU allocation and cancellation. BRDF-aware profile defaults remain gated until visual + quantitative acceptance; do not enable by enum alone.

Связь: [RW_TEXTURE_SYSTEM_1_1_RU](../architecture/RW_TEXTURE_SYSTEM_1_1_RU.md). [Semantics](RW_TEXTURE_SEMANTICS_1_0.md) · [Acceptance](RW_TEXTURE_ACCEPTANCE_1_0.md).

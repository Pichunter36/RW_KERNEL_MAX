# 03 — PARAMETER METADATA, UNITS & ARTIST LANGUAGE 5.1

**История редакции 5.1:** при расхождении целевых требований действует нормативное дополнение в конце документа и новые контракты 09 (PCS) / 10 (Graph Workspace Foundation). Сведения о текущей реализации /0.3 и /3 остаются AS-IS; не считать новым wire или PASS.

## 1. Один descriptor, одна семантика

Общий native semantic descriptor описывает каждый параметр каждого оператора, переиспользуя существующие registry signatures; UI controls, defaults, local input pins, exposed controls, gizmos, family variants, constraints and docs получают metadata из него. Критически важно: не использовать общий `defaults[port.id]` как математический контракт (одинаковые port IDs имеют разные значения в разных нодах). Не поддерживать параллельные hand-written `enumValues` и ranges в редакторах. Метаданные на конкретный `operationId@version + portId`, public parameter descriptor наследует quantity/unit/precision/constraints. Language и presentation — не execution identity, изменение семантики/units/default resolution — меняет version/identity.

Required: stable ID, human labels RU/EN, short tooltip (effect), description, aliases, category, semantic/quantity, canonical unit, display unit, default policy, precision and step, valid range or structured constraint IDs, allowed values with human labels, control kind, local/connected/exposable flags, dependency/structural vs pointwise classification, primary/advanced, native binding, examples and qualification. Numeric display ≠ quantization; не округлять вычисление до UI step при чтении. Finite values and exact serialization; no eval/string expressions for constraints. Enum/ramp/profile use typed records. For every input (512 baseline declarations, 325 uniform) review metadata or explicit not applicable; no undocumented fallback default. Material operators use same rule.

Example conceptual descriptor (not current wire):

```json
{
  "operation":"coordinates.transform@2", "port":"rotation",
  "label":{"en":"Rotation","ru":"Поворот"},
  "quantity":"angle", "valueKind":"number", "unit":"deg",
  "default":0, "step":1, "precision":1, "control":"angle",
  "evaluation":"uniform", "exposable":true,
  "nativeBinding":"degToRad@1", "group":"Transform"
}
```

## 2. Units and vocabulary

| UI | Semantic value (не обязательный persisted wire format) | Native boundary |
|---|---|---|
| Rotation/Angle/Sweep ° | degrees | rad conversion exactly once if kernel expects rad; existing degree kernels unchanged |
| Size/Pitch/Radius/Depth/Height mm | mm signed when applicable | exact physical units; GPU meters ↔ mm per existing mapping |
| Resolution/Pixel blur px | integer px or defined fractional filter width | grid-dependent, never equivalent to mm by rename |
| Count/Rows/Columns | integer | no silent rounding field to count |
| Coverage/Opacity | 0..100% display, stored 0..1 | dimensionless |
| Scale/Strength | coefficient | finite appropriate bounds |
| Offset | mm or cycles (explicit) | preserve normalized/metric meaning |
| Color | sRGB display/input hex if appropriate, canonical linear RGB | decode/encode exactly once |
| Direction/Normal | angles or visual gizmo, optional vector components advanced | typed vector with basis |

Angle precision consistent in Graph, Instance, gizmo, exposed parameter and library variant. UI и exposed controls показывают градусы; существующие `rotationRad` wire fields могут остаться rad с точным преобразованием на границе. Не менять persisted schema ради единицы отображения. Если требуется расширение существующего поля, применить процедуру 01; preserve rad-taking mathematical function. Distinguish phase/rotation sign and centered origin, no semantic change by prettier label. Public labels natural: `Stripe Count`, `Coverage`, `Hole Diameter`, `Hole Spacing`, `Recess Depth`, `Edge Width`, `Rotation`, `Grain Size`, `Surface Roughness`. Never default to `U.float`, `rotationRad`, `periodMm[0]`, `MAT_GRAPH_BINDINGS` or `sourceId` visible as primary UX. For advanced exact math use recognizable `Floor`, `Fractional Part`, `Signed Distance`, `Vector Length`, `Exact Shape Difference`; glossary via tooltip/help, not forced simple-mode filter. English technical UI consistent; provide RU label in docs and localization metadata. Node names describe action/result, not backend name. Stable internal ID never used as default artist title; aliases searchable (mix/blend, stripes, brightness/luminance, float/value etc).

## 3. Local / Connected / Exposed

Smart Node хранит local/default в существующей модели своего редактора; отсутствие поддержки данного field input проверяется до изменения. Нижний уровень может получать transient constant/UV expression, а не дополнительную авторскую ноду. Если existing wire не хранит local fallback, минимальное согласованное расширение по 01, не новый Graph Document.

Math/Color/Mask inputs allow local number/color if meaningful; local defaults visible in right Inspector (compact inline only if existing layout permits, not clutter). Connect disables local control or marks Linked, source reveal by click. Disconnect restores previous local or default. Expose parameter with stable generated ID, inherited metadata, units and current value, explicit display name edit inline; repeated expose/reuse links same quantity and type. Structural parameters (count, seed, resolution, graph topology, array path count) stay uniform, may link uniform parameter, never arbitrary spatial field. Field→parameter where kernel is genuinely pointwise requires defined spatial signature, not cast of current uniform. Optional UV default declared by each operator, not all inputs with name uv guessed. Defaults must be mathematically useful: local Multiply B=1 or meaningful authored example; Color Mix A/B colors and mask coefficient; source required when operation needs image. No blanket default of 0.5 to all unspecified fields. Explicit Constant/UV remains available for reuse/engineering.

## 4. Relationships, valid ranges and diagnostics

Native typed constraint registry: `integer`, `positive`, `finite`, `range`, `lessThan`, `atMost`, `withinHalfExtent`, `evenWhen`, `equalAxesWhen`, `integerRepeatsWhenWrap`, `orderedKnots`, `nonzeroDenominator`, `frequencyBudget`, `requiresExactDistance`, `compatibleFrame`, `domainPolicy`. Each registered predicate has version, typed inputs, derived valid choices/ranges when possible, reason code, localization and corrective suggestions. Do not duplicate implementation in JS. Hard validity vs soft recommended range distinguished. Preset may supply relation-aware primary parameters with derived values; real mathematical invariant enforced by native. User can inspect advanced exact controls.

Examples: diameter less than pitch; corner radius ≤ min(width,height)/2; step depth ≤ total depth; ordered profile knots; even rows for staggered Wrap; octaves/frequency budget; finite shapes need bounded domain. Offer visible valid choices while dragging, disable invalid choices with reason but do not hide them. Manual invalid typed input retained in edit buffer or unassigned draft with diagnostic, accepted render not overwritten. Changing a coupled parameter never silently mutates other independent artist parameters. For repeating patterns offer explicit anchor choice `Keep Tile`, `Keep Pitch`, `Keep Count` only when it matters. Fit period/extent is one named atomic action displaying changed values, not hidden resizing. For Circle Diameter single value; rectangular shape exposes width/height. No fake precision or silently clipped geometry unless user chooses clipping.

Diagnostic record: code (stable technical), node/port/edge and affected roots, severity, user message, expected and actual values with units, suggested actionable repair IDs. E.g. `Diameter 11 mm must be smaller than spacing 10 mm. Reduce diameter or increase spacing.` Advanced detail shows code. `This normal map uses a different tangent basis. Choose a supported normal conversion.` Never `Invalid parameter` alone. User can reveal offending node even when collapsed. Not every error blocks all graph edits. Last valid preview has stale/pending mark and revision; no fabricated preview.

## 5. Reuse of existing semantic gizmos (только применимые параметры; не рефакторить geometry interaction)

Gizmos are views of typed parameter transactions; use existing semantic gizmo architecture, coordinate convention, snap/pivot, proper mm/deg. Moving handle updates same value as Inspector; pointer cancel restores, one gesture one history. No parallel settings store. Advanced profile curves/knots show mm scales, direction, shape. Live preview coalescing not continuous history. Native reports constraints; handles follow permissible ranges or draft diagnostics. Expose and variant preserve same values. All controls keyboard accessible, DPI tested. No routine dropdown even when enum values are many: searchable browser/cards for actual large set, document exceptions only under Design Guide.

## 6. Exit tests

Metadata coverage for all active registry signatures and common material operations; no missing default where promised; no label leaking raw type; degree roundtrip graph/instance/expose/gizmo 0/45/90/180 including negative; local constant equivalence; invalid count field denied with human reason; diameter/pitch, radius/width, Wrap/count and profile knots relation tests; variant atomic changes; default/current/linked/reset and save/open/Undo; no double conversion, no silent range correction. Test both editor contexts with same fixtures. Parameter metadata change and presentation change do not force needless runtime recompilation unless semantics change.

**Граница обновления палитры (5.0):** общая семантика применяется ко всей итоговой палитре. Старые authoring nodes/IDs не сохраняются ради совместимости; математические kernels и действующая инфраструктура исполнения остаются. Новые профессиональные генераторы и полное учебное покрытие обязательны в III (05).

**Текущий review gate I:** см. `../../architecture/ARTIST_GRAPH_AUTHORING_CONTRACT.md`: направления typed variants, smart defaults, 11 пар Shape/Mask приняты. D5 утверждён и определяет точную локальную запись и native lowering. Точное resource projection 172 active signatures / 512 input records и 14 typed families подключены к существующему native registry. Окончательная предметная проверка metadata и ID, Material metadata, coupled constraints и qualification остаются открытыми; наличие записи не означает математической квалификации.

**Current parameter wire:** scalar `min/max` remain numbers; vector/color public parameters carry component arrays of exact type length, null = unbounded component, at least one finite numeric bound per array; integer components require integer bounds. The same native check admits defaults and overrides, including draft validation. Expose retains these bounds; module operations preserve them. UI shares component presentation (linear numeric RGB, alpha percent, units); sRGB picker is not a mathematical gamut restriction. 27 exact metadata records revised; 83 vector/color uniform records, 75 have explicit bounds. Native defaults/metric test covers 168 non-image signatures, NOT RUN. Coupled constraints and complete semantic review remain open.

**Текущая реализация I (не квалификация):** existing SC6 DIRECT guides use exact native descriptors for labels, units and additional candidate bounds, plus existing coupled layout constraints. Linked/exposed values are read-only through handles. Sub-7 CSS px, RMB/chord, Escape, capture loss, outside or invalid final release, disappearing/resized preview — zero commit; one valid gesture → one existing history command. JS mocked SVG harness only; real WebView/DPI and native preview pending.

## Master Plan 5.1 — нормативное дополнение

PCS 1.0 (09) is the normative extension of Local/Connected/Exposed: distinct internal/public declarations, one active source per atomic component, local retained under all overrides, stable refs and typed AST, dynamic parameter ports, strict diagnostics. New target schema in I-B only; old record descriptions in this file document current source. No implicit fallback. Native metadata includes bind/formula/connection capabilities and quantity; review all records. Leaf evaluator preserves Construction AST.

## Master Plan 5.3 — действующее уточнение

PCS /0.4 and /4 in I-B; all permitted future properties use same typed Uniform/field semantics. Categorical Thin-walled stays Uniform. Leaf parity and exact identities mandatory; no GPU ABI change I-B. See [Master Plan](../../architecture/MASTER_PLAN.md), [current contract index](../../current/CONTRACT_INDEX.md), [acceptance matrix](../../registers/ACCEPTANCE_MATRIX.json). 5.3 supersedes roadmap conflicts; AS-IS statements retain original provenance.

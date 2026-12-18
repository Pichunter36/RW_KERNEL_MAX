# RW_KERNEL_MAX — Body3D Construct 1.0
## Semantic Body Composition & Boolean Construction

**Тип:** нормативный продуктовый, UX и архитектурный стандарт  
**Проект:** RW_KERNEL_MAX / RW_KERNEL  
**Статус:** **APPROVED DESIGN DIRECTION / IMPLEMENTATION PLANNED**  
**Версия:** `RW_KERNEL_MAX_BODY3D_CONSTRUCT_1_0`  
**Дата:** 2026-11-06  

**Основания:**
- `RW_KERNEL_MAX_MODELING_PARADIGM_FOUNDATION_1_2_RU.md`
- `RW_2D_PRECONSTRUCTION — Visual Parametric Form Preconstruction`
- `RW_SEMANTIC_PROFILE_2D — Parametric Shapes & Boolean Region Composition`
- `RW_TW-VED — Two-Way Visual Editing Dependency`
- `RW_2D_PRECONSTRUCTION — Curve2D & Path2D System`
- текущая typed Graph / Document Command / RW_KERNEL architecture

---

# 0. Главная идея

> # **BODY3D CONSTRUCT — локальное семантическое пространство построения параметрического 3D-тела из внутренних и внешних Body3D-источников.**

Пользователь не обязан вручную собирать в основном Construction Graph цепочки вида:

```text
Cylinder
→ Transform
→ Array
→ Boolean
```

ради простой идеи:

> «Сделай шесть отверстий по окружности».

Body3D Construct позволяет выразить эту мысль непосредственно:

```text
SUBTRACT
  Cylinder
  Hole Diameter = 12 mm
  PCD = 80 mm
  Radial Repeat = 6
```

При этом под капотом система может компилировать это в обычные typed operators и DAG RW_KERNEL.

---

# 1. Проблема

Обычная procedural 3D-конструкция быстро превращает простую модель в вычислительную сеть.

```text
Revolve
   │
   ├─ Cylinder
   │    ↓
   │ Transform
   │    ↓
   │ Array
   │
   └────────→ Boolean
```

Добавим паз:

```text
Box
→ Transform
→ Mirror
→ Boolean
```

Добавим boss:

```text
Cylinder
→ Transform
→ Array
→ Union
```

Технически такая сеть корректна.

Но она плохо соответствует пользовательской мысли:

```text
Main Body
- 6 Bolt Holes
- Key Slot
+ 4 Mount Bosses
```

---

# 2. Принцип

> # **Graph is an implementation representation, not the mandatory authoring representation.**

Body3D Construct не отменяет Graph.

Он предоставляет **focused semantic authoring** для распространённой задачи:

> построить одно параметрическое тело из базового тела, добавляемых тел, вычитающих тел и правил их размещения/размножения.

---

# 3. Связь с Modeling Paradigm Foundation

Body3D Construct является первым крупным 3D-применением основных принципов RW_KERNEL_MAX.

## Principle I

> **THE MODEL BECOMES ITS OWN INTERFACE**

Художник редактирует отверстие, boss, slot, pattern и junction непосредственно в контексте модели.

## Principle II

> **THE RELATIONSHIP BECOMES EDITABLE THROUGH THE MODEL**

Placement, PCD, spacing, diameter, offsets и другие параметры могут быть связаны через typed relationships и TW-VED.

## Principle III

> **THE SOURCE SHAPE SURVIVES THE RESULT**

Cutter, add-body и external body остаются semantic sources даже после Boolean.

Derived faces/edges не становятся source-of-truth автоматически.

## Principle IV

> **MODEL IN THE LOWEST DIMENSION THAT FULLY EXPRESSES THE INTENT**

Body3D Construct применяется только там, где задача действительно стала пространственной.

Плоские holes, slots и profile logic по-прежнему предпочтительно решать в Profile2D, если они полностью выражаются там.

---

# 4. Новый уровень Materialization

Body3D Construct работает как materialization stage:

```text
Profile2D
↓
Revolve / Extrude / Sweep
↓
Base Body3D
↓
BODY3D CONSTRUCT
↓
Derived Body3D
↓
Mesh / Game-ready representations
```

При этом:

```text
Construction
≠
Materialization
≠
Bake
```

Body3D Construct материализует конструкцию тела, но не уничтожает её authored sources.

---

# 5. Пользовательская модель

```text
BODY CONSTRUCT
│
├── BASE
│   └── Body Source
│
├── ELEMENTS
│   ├── ADD
│   ├── SUBTRACT
│   └── future INTERSECT
│
├── SOURCES
│   ├── Primitive
│   ├── Internal Construction
│   └── External Body Input
│
├── PLACEMENT
│   ├── Local Frame
│   ├── Anchor
│   └── Semantic Attachment
│
├── DERIVATION
│   ├── Mirror
│   ├── Linear Repeat
│   └── Radial Repeat
│
├── RELATIONSHIPS
│   └── Typed Bind / TW-VED
│
└── TREATMENTS
    ├── Junction Fillet
    ├── Junction Chamfer
    └── future Blend
```

На выходе:

```text
Body3D
```

---

# 6. Не просто Boolean Combiner

Название `3D Boolean Combiner` слишком узкое.

Body3D Construct объединяет:

```text
source geometry
+
placement
+
derivation
+
boolean role
+
relationships
+
junction treatments
```

То есть это:

> **локальное пространство семантического конструирования одного тела.**

---

# 7. Base Body

Каждый Body3D Construct имеет основной body source:

```text
BASE
  Revolve Result
```

или `Extrude Result`, `External Body Input`, либо другой совместимый результат Construction.

Base является исходным положительным телом.

---

# 8. Elements

Минимальная semantic-модель элемента:

```text
BodyElement
  elementUid
  source
  operation
  placement
  derivationRules[]
  parameters
  relationshipBindings
  treatmentBindings
```

Роли первой версии:

```text
ADD
SUBTRACT
```

Будущее:

```text
INTERSECT
GROUP
BOOLEAN EXPRESSION
```

---

# 9. Boolean Algebra первой версии

Рекомендуемая начальная семантика:

```text
Result =
Union(Base + all ADD instances)
-
Union(all SUBTRACT instances)
```

Порядок строк UI не должен незаметно менять результат.

Для выражений вида `(A - B) + C` должен появиться явный `Boolean Group` / `Boolean Expression`, а не скрытая order dependency.

---

# 10. Internal Primitive Sources

Минимальный набор:

```text
Box
Cylinder
Sphere
Capsule
Cone
Prism / Polygonal Cylinder
future Profile Extrude
future Revolved Profile
```

Эти primitives существуют **ради конструкции текущего тела** и не обязаны становиться отдельными Scene Objects.

---

# 11. Internal Element vs External Object

> **Если элемент существует ради конструкции данного тела — internal element.**

> **Если он имеет самостоятельную identity и lifecycle — external Object.**

Пример internal:

```text
Bolt Hole Cutter
```

Пример external:

```text
Cooling Pipe Assembly
```

---

# 12. External Body Inputs

Body3D Construct должен принимать внешние Body3D sources через typed geometry ports.

```text
INPUT
  BaseBody : Body3D

INPUT
  CustomCutter : Body3D
```

Внутри:

```text
SUBTRACT
  source = CustomCutter
```

Внешний Graph:

```text
Custom Cutter Workpiece
         │
         ▼
      Body3D
         │
         ▼
    BODY CONSTRUCT
```

---

# 13. Public Graph Interface

Body3D Construct должен публиковать наружу:

## Typed value inputs

```text
HoleDiameter : Length
HoleCount    : Integer
PCD          : Length
BossHeight   : Length
FilletRadius : Length
```

## Typed geometry inputs

```text
Body3D
Profile2D
Path
future compatible source types
```

## Output

```text
Body3D
```

---

# 14. External input не означает внешний Transform Hell

Не следует заставлять пользователя строить:

```text
External Body
↓
Transform
↓
Array
↓
BODY CONSTRUCT
```

для типовой композиции.

Placement и derivation должны быть частью participation semantics элемента внутри Body3D Construct.

---

# 15. Placement

Placement — не отдельная обязательная graph node для каждого элемента.

Минимальные режимы:

```text
LOCAL_FRAME
ANCHOR
FREE
```

Будущее:

```text
SURFACE_ATTACHMENT
AXIS_ATTACHMENT
FACE_ROLE
SEMANTIC_FRAME
```

---

# 16. FREE Placement

```text
Position X/Y/Z
Rotation X/Y/Z
Scale
```

Typed values и expressions разрешены.

---

# 17. LOCAL_FRAME Placement

Element может размещаться в локальной системе координат с параметрическими offsets и rotation.

---

# 18. ANCHOR Placement

Примеры:

```text
FRONT
BACK
TOP
BOTTOM
CENTER
AXIS
```

или author-defined semantic anchors.

---

# 19. Semantic Attachment

Будущий advanced режим:

```text
Attach to:
  Outer Cylindrical Surface

Axial Offset:
  40 mm

Angle:
  30°
```

Placement должен опираться на semantic/provenance model, а не на случайный face index.

---

# 20. Derivation Rules

Mirror/Array не должны автоматически становиться отдельными graph nodes в focused authoring.

Они являются правилами derivation элемента.

---

# 21. Mirror

```text
Mount Boss

Operation:
  ADD

Mirror:
  Axis X
```

Derived instance не становится отдельным authored body source.

---

# 22. Linear Repeat

```text
Count
Step X
Step Y
Step Z
Centered
```

Все поля могут быть Typed Expressions.

---

# 23. Radial Repeat

```text
Bolt Hole

Operation:
  SUBTRACT

Radial Repeat:
  Count = HoleCount
  Radius = PCD / 2
  Sweep = 360°
  Start Angle = 0°
  Rotate Instances = true
```

---

# 24. Derivation Identity

Derived instances адресуются как:

```text
sourceElementUid
+
ruleUid
+
instancePath
```

Например:

```text
bolt_hole
radial_repeat_01
instance[3]
```

---

# 25. Typed Relationships

Все значения Body3D Construct могут использовать текущую typed dependency model.

```text
HoleDiameter = BearingDiameter / 4
PCD          = HubDiameter * 0.72
HoleCount    = BoltCount
BossHeight   = HousingDepth - 5 mm
```

Отдельный expression runtime запрещён.

---

# 26. TW-VED в 3D

Body3D Construct должен постепенно получить visual authoring, аналогичный Profile2D.

Например:

```text
PCD       80 mm
Hole Ø    12 mm
Count      6
```

прямо в viewport.

Visual handle должен менять canonical parameter / relationship, а не масштабировать готовый Mesh.

---

# 27. Пример: radial holes

```text
        ○
     ○     ○

       HUB

     ○     ○
        ○
```

Controls:

```text
PCD       80 mm
Hole Ø    12 mm
Count      6
Angle      0°
```

Изменение `Count 6 → 8` перестраивает derived cutters, Boolean и result body без ручного создания восьми cylinders.

---

# 28. Local Relationship Edit

Если placement задан:

```text
Radius = PCD / 2
```

и пользователь локально двигает один экземпляр, система может — только при явном поддержанном intent — представить изменение как:

```text
PCD / 2 + LocalOffset
```

Изменение общего pattern и локального instance override являются разными действиями.

---

# 29. Body Construct UI

```text
┌────────────────────┬──────────────────────────┬──────────────────────┐
│ BODY ELEMENTS      │ 3D VIEWPORT              │ ELEMENT PROPERTIES   │
│                    │                          │                      │
│ BASE               │                          │ Operation SUBTRACT   │
│  Revolved Hub      │                          │ Source Cylinder      │
│                    │                          │ Diameter 12 mm       │
│ SUBTRACT           │                          │ PCD 80 mm            │
│  Bolt Hole ×6      │                          │ Count 6              │
│  Key Slot          │                          │                      │
│                    │                          │ Placement            │
│ ADD                │                          │ Derivation           │
│  Mount Boss ×4     │                          │ Relationships        │
│                    │                          │ Treatments           │
└────────────────────┴──────────────────────────┴──────────────────────┘
```

Это concept layout, не обязательный pixel contract.

---

# 30. Quick Add

Быстрый путь:

```text
ADD
  Box
  Cylinder
  Sphere
  External Body

SUBTRACT
  Box
  Cylinder
  Sphere
  External Body
```

Создание сразу даёт видимый элемент в viewport. Не wizard.

---

# 31. Selection

Выбор элемента в viewport и Outline синхронизирован.

Основной объект выбора:

```text
semantic element
```

а не случайный triangle.

---

# 32. Live Boolean Preview

Изменение Diameter, Placement, Count, Mirror, Array должно давать live preview результата.

Preview не является authority.

Commit идёт через Document Command / RW_KERNEL validation.

---

# 33. Junction Treatments

Advanced capability:

> параметрические обработки Boolean junction на основе provenance.

```text
Base
-
Cylinder Cutter
↓
Intersection Curve
↓
Boolean Junction Edge
```

---

# 34. Live Intersection Fillet

Не:

```text
Edge #2837
→ Fillet 2 mm
```

а:

```text
JUNCTION TREATMENT

Source A:
  MainBody

Source B:
  BoltHole

Event:
  SUBTRACT_INTERSECTION

Treatment:
  FILLET

Radius:
  HoleFilletRadius
```

---

# 35. Главный принцип Junction Treatment

> # **EDIT THE EVENT, NOT THE EDGE**

Boolean edge является derived topology.

Treatment должен привязываться к семантическому событию взаимодействия sources.

---

# 36. Provenance

Derived face/edge/junction должны иметь достаточный provenance.

Пример:

```text
booleanElementUid = bolt_hole
sourceA = main_body.surface_role(...)
sourceB = bolt_hole.side_surface
operation = SUBTRACT
instancePath = radial_repeat[3]
```

Точная wire-схема определяется отдельным contract.

---

# 37. Treatment Targets

Возможные targets:

```text
ALL junctions produced by BoltHole
```

или:

```text
only radial_repeat[3]
```

или:

```text
junctions with Outer Cylindrical Surface
```

если provenance позволяет однозначное соответствие.

---

# 38. Pattern + Junction Treatment

```text
BoltHole
operation = SUBTRACT
repeat = RADIAL(6)

Junction Fillet
target = all junctions produced by BoltHole
R = 1.5 mm
```

При `Count 6 → 8` система должна перестроить cutters, Boolean, junction loops и повторно применить semantic treatment.

---

# 39. Dormant Treatments

Если junction исчез:

```text
treatment
→ DORMANT
```

Он не переносится молча на ближайший edge.

Если correspondence снова становится однозначным:

```text
DORMANT
→ ACTIVE
```

---

# 40. 3D Topological Instability

В 3D:

```text
surface × surface
→ curve
```

Intersection curve может split, merge, disappear, become tangent, create multiple loops и менять face topology.

Поэтому Junction Treatments требуют отдельного provenance stage.

---

# 41. Не делать Junction Fillet первым gate

Сначала доказать:

```text
semantic operands
placement
derivation rules
ADD/SUBTRACT
external Body input
stable provenance
```

Затем Treatments.

---

# 42. Internal DAG Compilation

Body3D Construct не должен иметь отдельный geometry engine.

```text
BODY CONSTRUCT DOCUMENT
↓
compile
↓
typed operators
↓
RW_KERNEL DAG
```

Пример:

```text
SUBTRACT Cylinder
Radial Repeat 6
```

может компилироваться как:

```text
Cylinder
→ Placement
→ RadialPattern
→ BooleanContribution(SUBTRACT)
```

---

# 43. Один evaluator

Запрещено иметь один production Boolean в UI и другой в Rust.

Production authority принадлежит RW_KERNEL.

---

# 44. Graph остаётся

Graph нужен для:

```text
нестандартных pipelines
branching
complex dependencies
custom procedural logic
debugging
automation
provider authoring
```

---

# 45. Focused authoring vs universal authoring

```text
BODY CONSTRUCT
= focused semantic authoring

GRAPH
= universal procedural authoring
```

---

# 46. Не превращать Body Construct во второй Houdini

Body3D Construct не должен разрешать произвольный modifier stack:

```text
add anything
reorder anything
connect anything
```

---

# 47. Ограниченная grammar

```text
SOURCE
PLACEMENT
DERIVATION
BOOLEAN ROLE
RELATIONSHIP
TREATMENT
```

Всё, что выходит за эту grammar, отправляется в Construction Graph.

---

# 48. Body3D Construct как Object source

В Scene пользователь может видеть один Object:

```text
ENGINE HUB
```

хотя внутри:

```text
BASE
  Revolved Hub

SUBTRACT
  Bolt Hole ×6
  Center Bore
  Key Slot

ADD
  Boss ×4
```

Internal cutters не обязаны появляться отдельными Scene Objects.

---

# 49. Scene identity

Если construction element не имеет самостоятельного lifecycle, не создавать отдельный Scene Object автоматически.

---

# 50. External Object identity

Если source является самостоятельным reusable object:

```text
external Object
↓
Body3D port
↓
Body Construct element
```

его identity сохраняется.

---

# 51. Public Construction Interface

Reusable Body Construct может публиковать только важные controls:

```text
Hub Diameter
Bolt Count
Bolt Hole Diameter
PCD
Boss Height
Fillet Radius
```

---

# 52. Workpiece integration

```text
WORKPIECE: Wheel Hub

Profile2D
↓
Revolve
↓
Body3D Construct
  - Center Bore
  - Bolt Hole × N
  + Boss × N
  + Junction Fillet
↓
Body3D
```

---

# 53. Materialization

Одна Construction может иметь:

```text
viewport body preview
production body
game mesh
collision
LOD
target representation
```

но authored Body Construct остаётся одним source-of-truth.

---

# 54. Bake / Convert

```text
Body3D Construct
↓
Bake / Convert
↓
Editable Mesh
```

Это explicit authority transition.

---

# 55. Failure Semantics

Примеры diagnostics:

```text
BOOLEAN_NO_INTERSECTION
BOOLEAN_INVALID_TOPOLOGY
BODY_INPUT_MISSING
PLACEMENT_UNRESOLVED
PATTERN_COUNT_INVALID
JUNCTION_AMBIGUOUS
TREATMENT_DORMANT
TREATMENT_FAILED
CYCLE_DETECTED
```

Silent repair запрещён.

---

# 56. Dependency Cycles

External Body Inputs могут создать cross-object dependencies.

```text
cycle
→ reject
```

---

# 57. Exact references

Build-critical external references должны быть explicit.

Никакого hidden latest.

---

# 58. Performance

Interactive authoring требует:

```text
dirty evaluation
cache
revision tracking
instance-aware derivation
preview quality modes
```

---

# 59. Preview Quality

Допустимы:

```text
INTERACTIVE
BALANCED
FULL
```

Они не меняют authored semantics.

---

# 60. Primitive UI

Cylinder:

```text
Radius / Diameter
Height
Axis
Caps
```

Box:

```text
Width
Height
Depth
```

Sphere:

```text
Radius / Diameter
```

Основные параметры должны оставаться semantic.

---

# 61. Visual Handles

Примеры:

```text
Diameter handle
Height handle
PCD handle
Angle handle
Spacing handle
Count control
```

Handles управляют Parameters / Relationships.

---

# 62. DIRECT parity

Запрещено:

```text
drag handle
→ scale evaluated mesh
```

Правильно:

```text
drag handle
→ edit parameter / relationship
→ reevaluate construction
```

---

# 63. Undo / Redo

Одна завершённая операция = одна понятная Undo transaction.

---

# 64. Copy / Paste

Copy элемента переносит semantic source, placement, derivation rules, relationships и treatments с новым authored UID.

Typed references должны remap или операция отклоняется.

---

# 65. Duplicate vs Pattern

```text
Duplicate
→ new authored element

Pattern
→ derived instances
```

---

# 66. Selection modes

Возможные уровни:

```text
ELEMENT
INSTANCE
DERIVED FACE
DERIVED JUNCTION
```

Основной режим — `ELEMENT`.

---

# 67. Derived instance override

Нужно различать:

```text
pattern rule
instance override
independent duplicate
```

---

# 68. Surface roles

Для устойчивых attachments/treatments могут потребоваться:

```text
OUTER_CYLINDER
FRONT_CAP
BACK_CAP
INNER_BORE
SIDE
TOP
BOTTOM
```

Не использовать face index как semantic identity.

---

# 69. Provenance depth

Provenance может включать:

```text
source object
source body element
derivation instance
source surface role
boolean role
operation stage
```

---

# 70. ResolvedBody3D

Целевой evaluated result может содержать:

```text
shells
faces
edges
vertices
surface descriptors
provenance
bounds
volume
diagnostics
```

Он не является authored document.

---

# 71. Mesh как downstream representation

Mesh не обязан быть единственным canonical result Body3D Construct.

Он может быть downstream materialization более богатого Body3D.

---

# 72. Anti-goals

Запрещено:

- превращать Body Construct в произвольный node graph;
- заставлять создавать Transform-node ради каждого cutter;
- заставлять создавать Array-node ради типового pattern;
- делать internal cutter отдельным Scene Object без необходимости;
- хранить derived edge index как устойчивую semantic identity;
- привязывать Fillet к случайному edge number;
- silently переносить treatment на другой junction;
- дублировать Boolean engine в UI;
- создавать second Undo / second document;
- скрыто менять source Parameter при локальном drag;
- делать Mesh scale вместо parameter evaluation;
- считать external geometry input обычным numeric parameter;
- запрещать Graph для нестандартных случаев;
- объявлять robust Junction Fillet готовым до отдельного acceptance gate.

---

# 73. Reference use case — Revolved Hub

```text
Profile2D
↓
Revolve
↓
Hub Base Body
```

Body Construct:

```text
BASE
  Revolved Hub

SUBTRACT
  Center Bore
    Cylinder
    Diameter = BoreDiameter

  Bolt Hole
    Cylinder
    Diameter = BoltHoleDiameter
    Placement Radius = BoltPCD / 2
    Radial Repeat = BoltCount

ADD
  Mount Boss
    Cylinder
    Diameter = BossDiameter
    Placement Radius = BossPCD / 2
    Radial Repeat = BossCount
```

---

# 74. Reference use case — Live Junction Fillet

```text
JUNCTION TREATMENT

Target:
  all junctions produced by Bolt Hole

Treatment:
  Fillet

Radius:
  BoltFilletRadius
```

Изменение `BoltCount 6 → 8` должно перестроить pattern и сохранить treatment semantics.

---

# 75. Reference use case — External Cutter

```text
External Workpiece
  CustomCoolingChannel

          │ Body3D
          ▼

BODY CONSTRUCT
  SUBTRACT
    Source = CustomCoolingChannel
    Anchor = SIDE
    Offset = ChannelOffset
    Mirror = X
```

---

# 76. Implementation Stages

## B3D-1 — Foundation

```text
Base Body
Internal Box / Cylinder / Sphere
ADD / SUBTRACT
Free Placement
Typed parameters
Document / Undo
```

## B3D-2 — Derivation Rules

```text
Mirror
Linear Repeat
Radial Repeat
```

## B3D-3 — External Body Inputs

```text
public Body3D ports
external Object sources
dependency resolution
cycle rejection
```

## B3D-4 — Provenance

```text
source element
instancePath
source surface role
boolean operation
derived face/edge/junction provenance
```

## B3D-5 — Junction Treatments

```text
Fillet
Chamfer
future Blend
```

## B3D-6 — Visual / TW-VED Integration

```text
viewport handles
PCD visual editing
diameter/height editing
placement editing
relationship badges
instance selection
```

## B3D-7 — Hardening

```text
large patterns
complex operands
nested Body Constructs
Windows/WebView2
Save/Open
Copy/Paste
Undo/Redo
performance
diagnostics
native parity
```

---

# 77. Acceptance Scenarios

1. `Revolve → Body Construct` создаёт Hub с Center Bore без отдельного Transform/Boolean node в пользовательском Graph.
2. `Bolt Hole` Cylinder + Radial Repeat создаёт N отверстий.
3. `BoltCount 6 → 8` перестраивает результат одним parameter edit.
4. `BoltPCD` связан с `HubDiameter`; изменение HubDiameter перестраивает pattern.
5. Internal cutter не появляется отдельным Scene Object.
6. External Body3D input можно использовать как ADD/SUBTRACT source.
7. Cross-object cycle отклоняется.
8. Mirror/Repeat не создают authored duplicates.
9. Save/Open сохраняет semantic elements/rules, а не generated Boolean topology.
10. Undo после изменения Count восстанавливает construction целиком.
11. Derived edge index не используется как treatment identity.
12. Junction Fillet после появления provenance переживает изменение pattern Count.
13. Исчезнувший junction делает treatment dormant.
14. Bake/Convert создаёт Editable Mesh только явной командой.
15. Graph остаётся доступен для нестандартной procedural construction.

---

# 78. Definition of Done — Foundation

Foundation подтверждён, когда художник может:

```text
получить Base Body
↓
добавить internal cutter
↓
разместить его
↓
размножить его
↓
привязать параметры
↓
получить live Boolean result
```

не создавая вручную:

```text
Primitive
→ Transform
→ Array
→ Boolean
```

и при этом сохраняются:

```text
Document authority
Typed relationships
Undo/Redo
Save/Load
native evaluation
```

---

# 79. Product Test

Body3D Construct оправдан только если:

```text
"сделать 6 отверстий по окружности"
```

остаётся для художника одной конструктивной мыслью, а не превращается в несколько низкоуровневых graph operations.

---

# 80. Главная формула

```text
BODY SOURCE
+
SEMANTIC ELEMENTS
+
PLACEMENT
+
DERIVATION
+
RELATIONSHIPS
+
JUNCTION TREATMENTS
↓
BODY3D CONSTRUCTION
↓
MATERIALIZED BODY
```

---

# 81. Итоговый принцип

> # **DON'T BUILD THE BOOLEAN NETWORK. DESCRIBE THE BODY CONSTRUCTION.**

Graph остаётся.

Boolean остаётся.

Transform остаётся.

Array остаётся.

Но художник не обязан собирать из них вычислительную сеть каждый раз, когда мысль уже выражается проще:

> **«Вот тело. Вот что я добавляю. Вот что я вычитаю. Вот как это расположено и повторяется. Вот как должны обрабатываться места пересечения.»**

Именно это является задачей **Body3D Construct**.

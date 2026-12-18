# RW_SHARED_MODULE_SYSTEM 0.2

**Status:** ARCHITECTURE AGREED / WIRE FREEZE PENDING  
**Scope:** shared extension architecture for RW Game Asset System  
**Primary Hosts:** `RW_COMPONENT`, `RW_CONSTRUCTOR`

---

## 1. Purpose

`RW_SHARED_MODULE_SYSTEM 0.2` defines how reusable technologies are integrated into RW applications without turning application cores into technology-specific monoliths.

```text
Resource / Host Data
        ↓
      Module
        ↓
   Module Host
        ↓
BuildContribution
        ↓
 Target Provider
        ↓
 Target Materialization
```

The Module System **does not replace working application contracts**. It extends them through compatibility adapters.

---

## 2. Primary architecture decision

In 0.2 there are only two Module Hosts:

```text
RW_COMPONENT
RW_CONSTRUCTOR
```

No other RW application is required to implement the Module Host contract.

Reason:

```text
RW_COMPONENT
= assembles ONE reusable semantic asset from multiple technologies

RW_CONSTRUCTOR
= assembles reusable Assemblies / Constructions from Components,
  Assemblies and construction-level technologies
```

`RW_MODEL`, `RW_SURFACE`, `RW_DETAIL`, `RW_LABEL` remain independent Resource producers/editors. They are not Module Hosts merely because their Resources are consumed by Modules.

---

## 3. Fundamental rule

> **A Module extends a Host. It does not merge applications.**

Forbidden:

```text
RW_COMPONENT imports RW_LABEL internals
RW_CONSTRUCTOR imports RW_SURFACE internals
Module reads another application's private domain
Module executes code from Resource package
```

Allowed:

```text
Host
→ public Resource / Build contract
→ Module
→ BuildContribution
```

Cross-application data uses stable public contracts, immutable revisions and Pilot resolve/materialize boundaries.

---

## 4. Compatibility baseline

The proven G4 pipeline is normative compatibility baseline and must continue working without semantic changes.

Keep:

```text
RWResourceRef identity/revision model
RW_RPKG_0.1
SURFACE_PALETTE / paletteKind=SURFACE / 256 surfaceId slots
RW_COMPONENT_RENDER_BINDINGS_0.1
RW_CONSTRUCTOR REFERENCE.surfaceOverrides
RW_UE_SYNC_PACKAGE 0.1
Surface target variants
COLOR_0.R = SurfaceID / 255
COLOR_0.G/B/A = Damage / Dirt / Wet family channels
canonical transforms and authored pivot
Assembly Collision ownership
UE Construction Root ownership
```

The Shared Module System adapts these contracts. It does not rewrite them for conceptual purity.

---

## 5. Different identities

Keep these concepts separate:

```text
Resource
= reusable application-owned data

Module
= technology integration / authoring / compile behavior

Host
= semantic document containing technology use

BuildContribution
= compiled semantic output

Target Provider
= target-specific materialization logic
```

Therefore:

```text
resourceKind != moduleId
moduleId != materialFamily
materialFamily != BuildContribution.kind
```

---

## 6. Host Core rule

Host Core must not accumulate technology switches:

```text
if Label
if Weathering
if Damage
if LargeMarking
```

A new technology is architecturally accepted when it can be added without Host Core changes, unless it truly requires a new shared Host capability.

---

## 7. Shared Module SDK layers

Version independently:

```text
RW Module SDK API
Module Manifest schema
Module Envelope schema
specific Module payload schema
BuildContribution envelope
specific contribution payload contract
Host Adapter contract
target transport package
```

Example naming:

```text
RW_MODULE_SDK_0.2
RW_MODULE_MANIFEST_0.1
RW_MODULE_ENVELOPE_0.1
RW_LABEL_NODE_0.1
RW_BUILD_CONTRIBUTION_0.1
RW_UE_SYNC_PACKAGE_0.1 / future 0.2
```

A payload schema update does not automatically require a Module SDK major update.

---

## 8. Minimal Module Envelope

The common envelope is deliberately small:

```ts
interface RWModuleEnvelope {
  moduleId: string;
  moduleSchemaVersion: string;
  payload: unknown;
}
```

Do not force all Hosts to share:

```text
nodeId
instanceUid
parentInstanceUid
layerId
transform
targetParticipation
enabled
placement
```

Those belong to Host wrappers where applicable.

---

## 9. Host wrappers

```text
ComponentModuleNode
= ComponentNodeBase
+ RWModuleEnvelope
+ Component-supported placement
```

```text
ConstructorModuleNode
= ConstructorNodeBase
+ RWModuleEnvelope
+ Constructor-supported placement
```

Existing fields are preserved. No automatic renaming solely to match SDK aesthetics.

### 9.1 Host Document identity

A Module Build must not require its Host document to be a published Pilot Resource.

Every Host document has a stable semantic document identity:

```text
sourceHostId          required
sourceHostDocumentUid required
sourceHostResourceUid optional
```

Examples:

```text
RW_COMPONENT:
  sourceHostId          = rw.component
  sourceHostDocumentUid = componentUid

RW_CONSTRUCTOR Construction:
  sourceHostId          = rw.constructor
  sourceHostDocumentUid = constructionUid
```

If the document is also a registered/published Resource, `sourceHostResourceUid` may be carried as additional provenance. Publication is never required merely to compile Modules.

### 9.2 Module Build policy

A Host must determine whether a Module node may be omitted **before** calling the Module implementation. Missing Module behavior therefore cannot depend on `BuildContribution.required`.

Host-level policy:

```text
REQUIRED   default for an effective participating Module node
OPTIONAL   only when explicitly persisted by the Host document
```

The exact serialized Host-wrapper field is frozen in M0-WIRE; conceptual name:

```text
moduleBuildPolicy: REQUIRED | OPTIONAL
```

For legacy documents where this field does not exist:

```text
participating Module node → REQUIRED
```

In Constructor, a node whose resolved `targetParticipation` excludes the current target is not an effective participating node for that target.

`BuildContribution.required` remains a separate downstream rule: it states whether a target may omit a specific Contribution emitted by an available Module.

---

## 10. Module lifecycle

Deterministic lifecycle:

```text
1. static validation
2. collect dependencies
3. Host resolves exact accepted revisions
4. Host materializes immutable snapshots
5. resolved validation
6. compile
7. aggregate BuildContributions
```

A Module never silently resolves `latest` inside compile.

Conceptual API:

```text
validateStatic(node)
collectDependencies(node)

await Host.resolveAndMaterialize(...)

validateResolved(node, pinnedInputs)
await compile(node, pinnedInputs, AbortSignal)
```

Async resolution/materialization is allowed explicitly. Stale/unavailable dependencies produce diagnostics, not hidden fallback.

---

## 11. Packaging and trust

For 0.2:

```text
Modules = BUILT-IN / BUNDLED / LOCALLY TRUSTED
```

Not in 0.2:

```text
Project executable modules
code execution from .rwpkg
remote dynamic loading
marketplace installation
Pilot-owned module store
```

Resource packages contain data, never executable Module code.

---

## 12. Capability model

Capabilities represent actual provider interfaces, not decorative strings.

Each capability has a status:

```text
SUPPORTED
= provider interface exists
= implementation exists
= acceptance PASS
= Module Registry may satisfy a required capability with it

PLANNED
= architecture/interface intent is agreed
= not available to Modules at runtime

RESERVED
= namespace/direction reserved
= contract not frozen and not available
```

Critical rule:

```text
PLANNED  != available
RESERVED != available
```

A runtime capability entry must identify the actual contract/provider, conceptually:

```ts
interface RWHostCapabilityDescriptor {
  id: string;
  contract: string;
  version: string;
  status: "SUPPORTED" | "PLANNED" | "RESERVED";
  provider?: unknown;
}
```

Possible capability IDs include:

```text
resource.resolve
resource.materialize

placement.free
placement.local_frame
placement.anchor
placement.surface
placement.instance_surface

geometry.query.local
geometry.query.instances

contribution.geometry
contribution.render_binding
contribution.overlay
contribution.collision

diagnostics
```

Rules:

```text
required capability status != SUPPORTED
→ module unavailable / build blocked

optional capability status != SUPPORTED
→ explicit documented fallback only
```

A Host must not advertise a capability as `SUPPORTED` until the exact Module SDK provider interface has passed acceptance. Existing equivalent application behavior may be cited as implementation evidence, but does not by itself make the Module SDK capability `SUPPORTED`.

---

## 13. Placement vocabulary

Reserved vocabulary:

```text
FREE
LOCAL_FRAME
ANCHOR
SURFACE
INSTANCE_SURFACE
REGION
MULTI_SURFACE
```

Freeze only proven modes.

Initial 0.2 baseline:

```text
FREE
LOCAL_FRAME
ANCHOR
```

`SURFACE` and `INSTANCE_SURFACE` are frozen only after a real cross-host placement proof.

Remain RESERVED / NOT FROZEN:

```text
REGION
MULTI_SURFACE
```

---

## 14. Placement identity

World coordinates are not semantic authoring identity.

Never use as stable attachment identity:

```text
triangle ordinal
GLB primitive index
temporary mesh array index
```

Geometry-dependent placements expose:

```text
CURRENT
REPROJECT_REQUIRED
TARGET_MISSING
AMBIGUOUS
```

No silent snap/rebind.

---

## 15. BuildContribution classes

Initial broad classes:

```text
GEOMETRY
RENDER_BINDING
OVERLAY_GEOMETRY
COLLISION
BEHAVIOR
METADATA
```

These are semantic build classes, not technology names.

---

## 16. Contribution envelope

Required concepts:

```text
contract
kind
moduleId

sourceHostId
sourceHostDocumentUid
sourceHostResourceUid optional
sourceNodeId
sourceInstanceUid optional

sourceContributionId
required

phase
dependsOn[]

payloadContract
contentHash
payload
```

`sourceHostDocumentUid` is authoritative for Host-document lineage. `sourceHostResourceUid` is optional provenance and must never force publication of a local Component/Construction merely for compilation.

A Module may emit multiple Contributions.

Example:

```text
rw.label
→ OVERLAY_GEOMETRY
→ RENDER_BINDING
```

`required` here is **Contribution requiredness** after a Module has successfully compiled. It is not the Host-level Module omission policy defined in section 9.2.

---

## 17. Contribution identity

Two identities are required.

### 17.1 Source Contribution Identity

Identifies a deterministic output authored by the semantic source node, independent of how many times the containing asset is instantiated downstream.

Recommended lineage:

```text
sourceContributionId = hash(
  sourceHostId,
  sourceHostDocumentUid,
  sourceNodeId,
  moduleId,
  contributionKey
)
```

It must not depend on:

```text
filesystem paths
timestamps
process IDs
random per-build UUIDs
UI state
```

### 17.2 Effective Instance Contribution Identity

When the same source contribution is materialized through repeated/nested instances, the effective target contribution is identified separately:

```text
effectiveContributionId = hash(
  sourceContributionId,
  instanceLineage
)
```

`instanceLineage` is the ordered stable path of semantic `instanceUid` values from the containing construction/assembly context to the effective instance. It is not a display-name path or array index.

Example:

```text
Door Component / WARNING label
→ one sourceContributionId

Door instance A
→ effectiveContributionId A

Door instance B
→ effectiveContributionId B
```

Changing placement parameters or an override for the same effective instance normally changes:

```text
effectiveContentHash
```

not its stable effective identity. This enables deterministic incremental `CREATE / UPDATE / REMOVE`.

`contentHash` and effective-content hashes are content/version fingerprints, not identity.

---

## 18. Build phases and ordering

Canonical phases:

```text
RESOLVE
GEOMETRY
BIND
OVERLAY
BEHAVIOR
FINALIZE
PACKAGE
```

Ordering:

```text
phase
→ dependency graph
→ contributionId deterministic tie-break
```

A Contribution may depend on the same or an earlier phase, never on a future phase.

Cycle:

```text
BUILD_DEPENDENCY_CYCLE
```

---

## 19. Incremental invalidation

Keep separate fingerprints for:

```text
Resource revision/content
Geometry Build
Render / Overlay / Runtime contribution
```

Rendering-only change must not automatically invalidate geometry.

---

## 20. Surface G4 reference implementation

Surface proves why a working domain contract must not be forced into a generic abstraction.

Accepted pipeline:

```text
RW_SURFACE
→ SURFACE_PALETTE / paletteKind=SURFACE

RW_COMPONENT
→ meshNodeId + partId → surfaceId

RW_CONSTRUCTOR
→ per-instance effective Render Binding override

Target Builder
→ deterministic target variant when needed

RW_UE_CONNECT
→ COLOR_0.R = effectiveSurfaceId / 255
```

---

## 21. rw.surface ownership

`rw.surface` is a **Component-side** authoring/module technology.

It produces the existing typed semantic binding:

```text
RW_COMPONENT_RENDER_BINDINGS_0.1
```

RW_CONSTRUCTOR does **not** need to host `rw.surface`.

Constructor consumes the compiled Render Binding and owns generic instance-level override semantics.

---

## 22. Constructor Render Binding Override

Generic rule:

```text
source binding:
semantic target → value

instance override:
instanceUid + semantic target → replacement value
```

Current proven Surface representation:

```text
REFERENCE.surfaceOverrides
```

It remains valid compatibility data in 0.2.

Do not migrate saved G4 Constructions merely to make overrides look like Module nodes.

---

## 23. Surface provenance

Equal numeric Surface IDs from incompatible Palette contexts are not automatically equivalent.

Conflict:

```text
PALETTE_CONTEXT_MISMATCH
```

No silent remap.

Semantic remap/rebind is explicit user action owned by Surface-aware UI/domain logic.

Until resolved, target build may be blocked.

---

## 24. Material families / Runtime Domains

Material family is separate from Module ID.

Possible families:

```text
SURFACE
LABEL
DETAIL
LIGHT
future families
```

Only SURFACE has a proven UE ABI now:

```text
COLOR_0.R = Surface ID
COLOR_0.G = Damage
COLOR_0.B = Dirt
COLOR_0.A = Wet
```

Other families must not assume these channels are free or even required.

Their target carrier contracts are independent.

---

## 25. UE target compatibility

`RW_UE_SYNC_PACKAGE 0.1` remains supported unchanged.

Do not silently redefine its existing `moduleContributions[]`.

Generic BuildContribution transport belongs in a versioned target contract, recommended:

```text
RW_UE_SYNC_PACKAGE 0.2
```

with explicit compatibility adapter.

Unknown required Contribution:

```text
hard diagnostic
```

Unknown optional Contribution:

```text
explicit warning / documented omission
```

Never silent success.

---

## 26. Unknown Module preservation

Required states:

```text
AVAILABLE
MISSING_MODULE
INCOMPATIBLE_VERSION
MISSING_RESOURCE
PLACEMENT_STALE
BUILD_BLOCKED
```

Unknown Module data must survive Load/Save without loss.

Requiredness is determined at Host level before compile:

```text
effective participating Module
+ no explicit OPTIONAL policy
→ REQUIRED
```

Therefore a missing Module implementation cannot silently disappear merely because it never emitted a `BuildContribution.required` value.

Behavior:

```text
REQUIRED + unavailable Module
→ BUILD_BLOCKED

OPTIONAL + unavailable Module
→ explicit warning / omission
```

Host document data is preserved in both cases.

---

## 27. Delete semantics

```text
Delete Module placement
!=
Delete reusable Resource
```

Deleting a placement removes only the Host use/reference.

Resource deletion remains a separate authority transaction with dependency preflight and ownership checks.

No implicit cascade delete of shared Resources.

---

## 28. M0-WIRE freeze gate

Architecture agreement is not sufficient to begin final Host Adapter implementation.

Before implementation is considered contract-stable, M0 must provide executable wire artifacts for at least:

```text
RW_MODULE_MANIFEST_0.1.schema.json
RW_MODULE_ENVELOPE_0.1.schema.json

RW_MODULE_SDK_0.2.ts
  lifecycle interfaces
  dependency collection
  pinned input context
  diagnostics
  cancellation / AbortSignal

RW_MODULE_CAPABILITIES_0.1.ts
  provider interfaces
  SUPPORTED / PLANNED / RESERVED descriptors

RW_PLACEMENT_FREE_0.1.schema.json
RW_PLACEMENT_LOCAL_FRAME_0.1.schema.json
RW_PLACEMENT_ANCHOR_0.1.schema.json

RW_BUILD_CONTRIBUTION_0.1.schema.json
canonical hashing specification
```

At least the following contribution classes need executable envelope fixtures:

```text
RENDER_BINDING
OVERLAY_GEOMETRY
```

Fixtures must include:

```text
valid examples
missing required field
unknown contract/version
invalid hash
invalid dependency
unsupported required capability
duplicate/colliding identity
non-canonical serialization/hash case
```

Production LABEL/DETAIL carrier payloads are **not** invented for this gate. Test-only payload contracts may validate the generic Contribution envelope until real producer/target contracts are approved.

### 28.1 Canonical hashing

Hash input is canonical serialized semantic content. Exclude non-semantic/transient values such as:

```text
filesystem paths
timestamps
process IDs
cache names
JSON property insertion order
UI state
```

Keep identity and content fingerprints separate:

```text
sourceContributionId      = semantic source identity
effectiveContributionId   = source identity + instance lineage
contentHash                = source contribution content
effectiveContentHash       = source content + effective instance overrides/placement inputs
```

### 28.2 Freeze status

Until this gate passes:

```text
Architecture = AGREED
Wire contracts = PENDING
Host Adapter = may prototype, must not claim frozen compatibility
```

---

## 29. First generic cross-host proof

First proof module:

```text
rw.label
```

Required scenario:

```text
one LABEL Resource
→ one use in RW_COMPONENT
→ one use in RW_CONSTRUCTOR
→ target materialization
```

But the exact LABEL carrier/build wire remains **DEFERRED** until based on the real RW_LABEL implementation.

Do not invent atlas/quad/decal/mesh carrier merely for architectural completeness.

---

## 30. Second module proof

After `rw.label`, integrate a second unrelated Module, for example:

```text
rw.test_overlay
or a tightly scoped rw.weathering prototype
```

Acceptance:

```text
RW_COMPONENT Core changes = 0
RW_CONSTRUCTOR Core changes = 0
```

This proves the system is not accidentally Label-specific.

---

## 31. Deferred contracts

Shared Module System 0.2 intentionally does not freeze:

```text
LABEL consumer carrier
DETAIL consumer carrier
Weathering runtime carrier
Large Marking projection ABI
LIGHT family ABI
REGION placement
MULTI_SURFACE placement
```

These require separate production evidence.

---

## 32. Architecture acceptance

PASS when:

```text
existing G4 pipeline continues unchanged

RW_COMPONENT and RW_CONSTRUCTOR use shared Host concepts

M0-WIRE schemas / TS interfaces / canonical hashing / fixtures pass

unknown Module data round-trips safely

rw.label works in both Hosts without technology branches in Host Core

a second unrelated Module is added with zero Host Core changes

RW_UE_SYNC_PACKAGE 0.1 remains compatible

no implicit Resource update or Palette remap is introduced
```

---

## 33. Final structure

```text
RESOURCE PRODUCERS / EDITORS
RW_MODEL
RW_SURFACE
RW_DETAIL
RW_LABEL
        │
        │ public Resources / Builds
        ▼
┌──────────────────────────────┐
│    RW_SHARED_MODULE_SYSTEM   │
│            0.2               │
└──────────────────────────────┘
        │
        ▼
MODULE HOSTS
├─ RW_COMPONENT
└─ RW_CONSTRUCTOR
        │
        ▼
BuildContributions
        │
        ▼
Target Provider
        │
        ▼
RW_UE_CONNECT / future targets
```

---

## 34. Main rule

> **RW_SHARED_MODULE_SYSTEM 0.2 standardizes how technologies extend RW_COMPONENT and RW_CONSTRUCTOR without standardizing away proven domain contracts that already work.**

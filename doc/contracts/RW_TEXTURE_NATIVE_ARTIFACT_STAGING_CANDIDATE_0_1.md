# RW Texture Native Artifact Staging — Candidate 0.1

RC240 / S20F237 — TX.5A, source candidate. RC239 compiler service user acceptance: `9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s`.

## Boundary and scope

`rw_kernel_gpu::compiled_texture_staging::NativeArtifactStage::new(&artifact, budget)` repeats TX.4A validation (request identity, canonical key, semantic/format, layout, payload SHA-256, structural payload constraints, tight and predicted copy budget). It borrows the immutable artifact; accessors borrow the original header, mip array, payload and 32-byte hashes, no full payload clone. Its lifetime cannot outlive the Rust artifact. The original request remains authoritative for semantic interpretation, alpha, normal reconstruction and material assignment. Provider authorization is a TX.4D/host obligation, not granted by a staging view.

`rw_artifact_stage::View` is the C++ in-process equivalent of the borrowed physical upload fields. Not an exported struct ABI; pointers and lengths must refer to valid immutable spans for the duration of a call. `validate_view` checks non-null fields, nonzero identities and existing typed carrier layout/budgets. `rw_artifact_stage::d3d12::record_artifact_upload` checks the payload SHA-256 via Windows CNG (`bcrypt.lib`, no vendor dependency) before delegating to the existing `rw_typed_texture::d3d12::record_upload` helper. A digest mismatch rejects before GPU allocation or recording. CNG one-shot input bound ULONG_MAX (no >4 GiB support in this candidate). Compile key is not independently recomputed by C++; only the verified Rust request can establish it. This is not a security sandbox for arbitrary native pointers or an authentication mechanism for arbitrary files. Native rehash cost is not profiled.

The existing helper retains format support checks, typed SRV, device footprints, tight/copy/allocation budgets, upload rows and transitions. Caller owns the existing device, DIRECT list, SRV slot, queue and fences; retain upload allocation until the submission fence completes and texture until all consumers retire. The staging view is needed until CPU row copy completes, not until the GPU fence. No new renderer, texture store, material registry, exported GPU ABI or implicit format/encoder fallback. No active renderer consumers wired in this slice. No alpha rewrite, decode, resize, recompression or semantic mip regeneration during upload.

## QA transport (NOT production wire or CAS format)

`probe_prefix()` serializes explicit little-endian fields, not native struct memory. Caller appends borrowed payload verbatim. Prefix fixed 144 bytes + 40 bytes per mip, complete file has no trailing bytes. Native parser takes bounded byte span; returns owned small metadata and borrowed payload (input must remain live). No checksum of metadata in this test transport; compile key/source identity are provenance, not authentication. Existing DDS+JSON remains the sole persistent artifact format.

| Offset | Field |
|---:|---|
| 0 | 8-byte magic `RWSTAGE1` |
| 8 | Carrier version, struct size, format, encoding, width, height, mip count, reserved (8×u32) |
| 40 | Payload bytes (u64) |
| 48 | Source/prepared identity (32 bytes) |
| 80 | Compile key (32 bytes) |
| 112 | Payload SHA-256 (32 bytes) |
| 144 | Mip records (level, width, height, rows: 4×u32; offset, row bytes, byte count: 3×u64) |
| 144+40N | Tight payload |

## Acceptance

From project root, PowerShell:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File engine\rw_kernel_gpu\backends\d3d12_raster\typed_texture\run_artifact_staging_qa.ps1
```

Runner creates unique build-only fixture directory, uses `RW_TX5A_PROBE_DIR` for test exports and restores previous env. Tests use actual typed packer and BC4/5/7 reference encoders on independent black/white endpoint patterns for 42 format/extent combinations (14×3, NPOT/rectangular, aligned BC bases and tails). These are deliberately independent per-mip patterns, not semantic mip correctness fixtures. The artifact is sealed, encoded/restored via DDS, then staged; compares borrowed addresses and full metadata/payload identity. Second test path uses actual PNG, verified test provider, compiler MISS and CAS publish, reopening with decode budget zero and HIT, then stages BC7_SRGB 8×4. White source has exact expected endpoint values. No DirectXTex required. The earlier DirectXTex GPU corpus gate remains separate.

Native `--artifact` mode of the existing hardware probe reads exactly the named 43 cases with an 8 MiB file limit, checks expected format/extent, validates carrier, tests wrong SHA rejection, then calls the native artifact adapter and samples all mips at centers and horizontal midpoints against independent 0/1 reference values. Existing D3D12 capability, allocation and sample tolerances unchanged. No WARP. Expected footer `[PASS] TX.5A D3D12 artifact staging: 42 carrier cases + 1 compiler CAS HIT, all mips point/linear`. Prior ordinary 42-case probe and external corpus mode retained. Rust tests also independently runnable: `cargo test --locked -p rw_kernel_gpu --test compiled_texture_staging` (3 groups); `cargo test --locked -p rw_texture_compiler --test texture_compiler_service tx5a_service_artifact_handoff` (1 group). Strict Windows release includes Rust groups, explicit hardware gate separate.

## Limits and next step

No exported Rust/native ABI negotiation, no actual Pilot provider, host cache root, material bindings, common Preview/Raster/RT/FINAL consumption, descriptor sharing or residency. TX.5B must design the actual host/native staging negotiation and integrate the shared path without parallel renderer or hidden fallback; TX.6 covers resource reuse, leases/fences, VRAM budgets and eviction. Production codec quality/performance, alpha policies, HDR/BC6H, MAT-LIVE, DCC, FINAL and Pilot/release gates remain open. No vendor archives or new Cargo dependency.

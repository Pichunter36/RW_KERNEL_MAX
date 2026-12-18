# RW Texture Typed Material Preview Candidate 0.1

RC242 / S20F239 · TX.5B.2a · SOURCE CANDIDATE.

## Scope and ownership

Explicit additive native Material Preview path, not automatic Material Editor switch. Existing `rw08_viewport_host.dll` preview mutex/session, mesh, lights, draw/readback and raster Beauty PSO/HLSL are reused. Existing V8 packet and all old exports retained. No second renderer, device, queue, resource store or hidden fallback. Existing native material descriptor table (t0/t1, six maps, t8 record) is used. Only Base Color slot is active; remaining five are null/disabled. The preview route excludes RT, reflections, FINAL, authored frames and NVIDIA temporal reconstruction. No new shader. No changes to Appearance or history. Normal Material Editor remains legacy V8 by explicit existing route. Actual Pilot provider/host/UI and mapping adaptation (rotation/offset/address modes and multi-slot) next, after hardware gate.

## Borrowed ABI

`rw_typed_preview::Request` / `TypedPreviewRequest`: size 24, ABI 0x00010000, pointer to existing 96-byte ArtifactFfiRequest, U/V repeat mm each finite [1,10000]. Same-process x64 only, synchronous, all spans owned by Rust caller until return. No pointers retained. `TypedPreviewStage::new` enforces BaseColor, AlphaPolicy::None, SrgbColor, format 4 or 14, artifact validation, allocation budgets; `with_request` scopes both PODs. Native ingress validates layout/format/budget via existing artifact admission, checks SHA-256 via CNG on upload. Native carrier has no source authorization proof; trusted caller must preserve Rust admission. Alpha not used for material opacity. RGBA8_SRGB HIGH / BC7_SRGB BALANCED reference are initial test cases, not shipping quality qualification.

Exports `rw_gpu_raster_draw_typed_preview_v1` and `rw08_host_material_preview_typed_v1` use existing draw/result structs. Result on success identifies `RW08_MP_TYPED_BASE_COLOR_RGBA8`. Failure explicit, no automatic V8 fallback. Frame is existing RGBA8 readback. Repeat is axis-specific with identity rotation, zero offset, wrap, factor 1/bias 0. Native validation requires one mesh/instance; the host supplies preview geometry. Reuses existing typed upload helper; uploads into same session's material resource slots, actual DXGI SRV, existing V8 GPU record. Upload fenced before draw; on uncertain submission pending upload stays session-owned. Legacy residency key cleared and `base_color_ready=false`, so next legacy draw rebuilds its own packet. Typed lane intentionally uploads each request; no GPU reuse claim, no secondary residency cache. TX.6 covers reusable GPU residency. Host resets preview legacy revision for typed calls; no RT/temporal history consumers allowed. Native failure uses the existing close path with a typed-only fence-aware close gate. If submission is uncertain and device remains live, session and typed resources remain owned until observed fence/device removal; render and asset change are blocked while close is deferred. Explicit close retry required; caller must retain DLL on failed close. QA loader does so. This does not qualify every legacy resource lifetime or device-loss recovery; fault injection not run.

## QA

Run from ordinary PowerShell or x64 VS Developer Prompt at project root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File engine\rw_kernel_gpu\backends\d3d12_raster\typed_texture\run_typed_preview_qa.ps1
```

Automatic vswhere/vcvars64 bootstrap carries native build and Cargo into same x64 environment; rejects explicitly non-x64 shell. Same bootstrap included for earlier `run_artifact_ffi_qa.ps1`. Build host in unique local build dir (existing runtime dependencies); optional `-HostDll` requires matching host/raster DLLs and adjacent assets. No DirectXTex rebuild; vendor caches unchanged. Script first runs RC241 actual raster FFI gate (previous user sent command but no result), then Rust preview admission and ignored Windows actual preview. Compiler QA uses test provider with real 8x4 PNGs, three CAS misses then reopen with zero decode budget and three HITs. Render baseline untextured, BC7 red and green, RGBA8 red, then baseline; check color dominance, center ROI BC7/RGBA8 parity <=3 code values, no stale typed map on legacy untextured path, reject invalid repeat and SHA, recover valid. Constant colors test actual sampled result, not visual texture pattern or anisotropic mapping qualification. Test does not exercise legacy textured V8, actual Pilot resource or editor UI. Actual Windows acceptance not run locally.

Portable gate: two admitted format/encoding pairs, 37 rejects across all 14 formats and mutation cases; GCC/Clang/UBSan. Prior MAT-1H/V8 and TX.5B.1 source/portable checks retained. FULL source preflight 76/76 on final code, JS 835 PASS/0 FAIL/1 SKIP, Rust lexical source guards 158/158. Final documentation followed by DEV-FAST and source identity verification. No external package or Cargo.lock change.

## Next

TX.5B.2b actual Tauri host provider and explicit Material Editor Base Color selection with exact revision and CAS root; mapping and stale result gates. TX.5C general PBR slots and Viewport/RT/FINAL. TX.6 residency/budgets/fences, PT.3C.3/.4 persistent binding and atomic PBR assignment. Shipping BC7/alpha/4K performance, BC6H/HDR, production release/Pilot remain OPEN.

# RW Texture Semantic Mip Compiler — candidate 0.1

**RC230 / S20F227 · TX.2A · SOURCE CANDIDATE.** Implements a bounded baseline subset of [RW_TEXTURE_MIP_POLICY_1_0](RW_TEXTURE_MIP_POLICY_1_0.md), not a replacement of the target standard. No change to legacy `prepare_inputs`, existing renderer, TX.1 carriers or GPU ABI V8. No format selection or BC encoding inside this module.

## Public API and ownership

`rw_material_system::semantic_mips::{plan_semantic_mips, compile_semantic_mips, MipPolicy, MipBudget, SemanticMipChain}`. Input is a trusted `PreparedImage` from existing preparation; only mip0 is read, lower legacy mips are deliberately ignored. Input interpretation is explicit, all four lanes finite [0,1], no HDR or signed raw inputs. Source identity must be the verified lowercase hex 64-character prepared identity; this call does not authenticate bytes. Output `PreparedImage` has a derivative identity, ready for existing `rw_kernel_gpu::typed_texture::compile_typed_image` with explicit compatible format/encoding. Optional normal variance sidecar is CPU-only. No binding/renderer automatic route. No dependency cycle or new crate.

| Policy | Input interpretation | Algorithm |
|---|---|---|
| LinearColor | LinearColor | independent linear RGBA area averages; alpha treated as independent lane |
| StraightAlphaColor | LinearColor | RGB weighted by straight alpha, unpremultiply when alpha sum >0; fully transparent lower texel = zero RGBA; mip0 unchanged |
| ScalarData | Data | independent normalized scalar lane averages, selection remains TX.1A |
| PackedData | Data | same arithmetic independently on all four lanes, including alpha as data; different identity; no joint/channel-specific nonlinear policies yet |
| NormalXyz | Data | canonical XYZ UNORM, unit-vector filtering, direction renormalization and variance sidecar |
| HeightNormalized | Data | average normalized lanes, explicit finite min/max mm (min < max and finite difference); affine equivalence to metric average; caller chooses scalar lane and retains range in resource/compile descriptor |

For normal XYZ, caller supplies canonical tangent convention (no implicit green flip). Source vector decoded as `2*rgb-1`, normalized in f64; length <= 1e-6 rejected. Mip0 canonical unit direction is re-encoded to f32 UNORM (alpha unchanged). Lower levels average signed vectors from this canonical base, normalize result; opposing/degenerate mean <=1e-6 explicitly yields +Z, and variance `1-clamp(length(mean),0,1)` is retained. Mip0 variance =0; alpha averaged independently, not opacity. Negative Z remains valid for XYZ; BC5 positive-Z eligibility, actual XY reconstruction and angular tolerances remain later gates. No implicit roughness correction or claim that variance is a complete microfacet distribution.

## Area and phase

Each lower mip is computed directly from mip0, not from recursively quantized or normalized levels. W_i=max(1,floor(W_prev/2)); analogous H. Each destination interval [x*W0/W_i,(x+1)*W0/W_i) intersects source unit intervals. Integer overlap weights in scaled coordinates; sum in f64 then convert to f32. Covers complete support for odd/rectangular dimensions. Support never crosses the base extent, so periodic and clamp yield identical result for this exact box filter/phase; no claim of general seam correction. Mip0 shared via Arc for non-normal policies; original source is not modified. All channels independently averaged for normalized scalar, packed and height baseline. For straight alpha lower levels, `RGB=sum(w*a*c)/sum(w*a)`, alpha=sum(w*a)/sum(w); zero-alpha RGB defined as zero. No transfer conversion here: existing PNG decode provides linear color, TX.1A encodes sRGB exactly once when requested.

## Limits, work and identity

Extent 1..16384 per axis, full chain. Explicit caller budgets. `pixel_bytes`: input base plus retained output pixel arrays (shared mip0 counted once), normal canonical base and 4-byte variance per texel. Does not include old caller-owned lower mips, allocator overhead, encoded input, decode, metadata or subsequent typed packing. `sample_visits`: base validation/canonicalization visits plus exact overlap visits; for one axis n->m visits=n+m-gcd(n,m), product of axes; sum across levels. Not a time estimate. Checked 64-bit arithmetic, usize admission, fallible pixel allocations, cancellation on entry, during base scan and every 4096 lower-level sample visits, between mips and before return. No partial result returned, no hidden downscale. O(N log max extent) for power-of-two images; profile before optimizing. 4K square has 13 levels, 22,369,621 texels, 218,103,808 visits. Non-normal retained pixel bytes 357,913,936; normal 715,827,876 bytes (input base + canonical full chain + variance). These are planner payloads, not measured process peak.

Derivative identity SHA256 of policy version `rw.texture.mips.area.base/1`, separator zero, trusted source identity, width/height LE, policy ID 1..6, height endpoints LE f64 (canonicalize -0). This is a mip-stage identity, not complete compiled cache key; format/encoder/layout and payload hash still required in TX.4. No cache files, authoritative source revisions, mapping, material or appearance changes.

## Acceptance

Existing public Material API test includes `support/semantic_mips_cases.rs`: NPOT/1xN/constant, direct base vs bogus old mips, color/alpha, packed lane isolation, normal variance & zero/negative Z, metric height, identity, rejection, cancellation and 4K admission. Optional ignored 4K profile measures actual CPU timings. Typed texture foundation adds integration fixture black/white -> 188 sRGB and XYZ fallback -> 128/128/255. Rust execution remains mandatory; local source guards and independent overlap arithmetic are not Rust execution. Windows TX.1B probe remains open.

**TX.2B — RC231:** see [Advanced Mip Policies Candidate](RW_TEXTURE_ADVANCED_MIP_POLICIES_CANDIDATE_0_1.md). Original planned scope: explicit cutout coverage preservation (threshold/key), independent channel policies beyond mean if justified, Height min/max separate artifact, normal XY eligibility and BRDF-aware roughness research with quantitative gate. HDR/direction/ID target paths deferred to dedicated profiles. TX.3 codec benchmarking may be prepared independently, but no production BC enablement before relevant semantic/quality gates. TX.5 common native route, TX.6 residency, PT.3C.3/4 remain open.

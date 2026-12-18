# RW_TEXTURE_ACCEPTANCE 1.0 — quality and performance contract

Normative measurement criteria; active development gates in [06](artist_graph/06_EXISTING_RUNTIME_AND_GPU_CAPACITY_CONTRACT_RU.md), [08](artist_graph/08_SCOPE_CONTROL_AND_QUALIFICATION_RU.md) and the acceptance register.

## 1. Статусы и доказательства

DESIGN → SOURCE CANDIDATE → CPU EXECUTED → NATIVE EXECUTED → GPU ACCEPTED → RELEASE. Stage gate records exact build/commit, source identity, device/driver, OS, compiler/codec build/options, profile, fixture hash, logs and measured metrics. Source guard, static layout estimate and mock IPC не заменяют Cargo, WebView2/Pilot or actual D3D12/RTX. User confirmation of app launch ≠ independent technical verification.

## 2. Corpus

Existing 13 recipes Checker, Grid, Stripes, Gradient, Dots, Perforation, Brick, Concrete, Brushed Metal, Powder Coating, Rubber, Fabric, Diamond Tread Plate. Bake at 64, 128, 256, 512, 1024, 2048, 4096 where budgets allow; deterministic parameters/seed, exact hashes. Add fixtures: RGB color bars/linear ramps, grayscale ramp, thin lines and checker, transparent edge and cutout coverage, packed uncorrelated data, constant and steep normal slopes incl invalid negative Z, mirrored tangent mapping, metric height gradient, HDR high range and negative values, integer IDs, rectangular/nonmultiple-of-four base extents 7×5, 1024×512, 1×N, odd mip chain, corrupt PNG/RPKG/metadata/payload/cache. Adversarial sizes/overflow/duplicate keys/unsupported enum/unknown scope. Existing `doc/EXAMPLES/RW_MAT_*` fixtures remain reusable.

## 3. Quality measurements

| Signal | Metrics / test |
|---|---|
| Base Color | PSNR, SSIM, linear and perceptual color error (gamut/reference specified) |
| Roughness / Metalness / Coat / AO | MAE, max and percentile absolute error, roughness highlight / metal boundary render |
| Normal | mean/p95/max angular error in degrees; valid normalized vectors, sign, tangent/mirror/rotation parity |
| Height | absolute/p95/max metric mm error; monotonicity/ramp, min/max conservatism if applicable |
| Opacity | coverage at explicit alpha-test threshold; fringe/color bleed |
| Packed Data | per-channel MAE/max and cross-channel leakage |
| IDs | bit-exact integer equality, no interpolation |
| Tileable | boundary vs expected periodic reference; no artificial seam or phase shift |
| Mips / Render | CPU vs GPU samples, reference scene images, camera motion shimmer, grazing angles, LOD continuity |
| HDR | finite range, absolute/relative error and highlight retention, no implicit clamp |

Comparison uses same source, explicit color space, same extent, mapping, mip policy and sampling. For BC compare decoded artifact vs uncompressed typed reference and against high precision source separately; distinguish quantization from codec loss. PSNR/SSIM definition and windows, color metric and alpha treatment fixed in versioned test manifest. Angular error `acos(clamp(dot(n_ref,n_test),-1,1))` for valid normalized vectors. Thresholds for each semantic/profile not invented here: collect TX.2/3 pilot benchmarks and freeze before release, review outliers/technical patterns; quality failure triggers diagnostic and explicit profile choice. Identity, extent, channel count, mip count, source bytes and integer IDs are exact requirements, not tolerance-based.

## 4. Performance and memory measurements

Record CPU encode/decode/mips time, peak RSS / allocated bytes by stage, codec scratch, compiled size, cold/warm cache, upload bytes/time, actual resource allocation, residency budget/usage, eviction/pins, FPS/frame time distributions and FINAL time under equivalent quality. Warm-up and repeated trials, release builds, same hardware/driver, input corpus and thread count; report median and tail, baseline RC227 where applicable. Do not compare different extents as codec speed-up. Tight payload estimates: 4K full mips RGBA32F ~341.33 MiB, BC7/5/6H ~21.33, BC4 ~10.67; actual GPU allocation and peak upload measured independently. Validate shared maps reused, mapping-only changes do not recompile or upload image bytes, no unexpected BLAS rebuild; pressure test 20 sets or device-specific budget-admitted subset and explicit rejected cases.

Current result: [QUALIFICATION](../current/QUALIFICATION.md).

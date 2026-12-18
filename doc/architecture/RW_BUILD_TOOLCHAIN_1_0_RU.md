# RW_BUILD_TOOLCHAIN 1.0 — DXC FOUNDATION

Статус: application DXC resolver, Smart DEV по умолчанию. Strict/GPU/runtime qualification отдельно. Долгосрочный общий сервис RW_BUILD для инструментов и SDK; первая реализация охватывает application DXC, а не все MSVC/Rust/CMake/SDK dependencies.

## Authority & trust

- Один фактически выбранный executable для Raster, RT и DXR приложения в пределах одного PREPARE. `rw_build_toolchain.mjs` владеет selection и exact identity, `rw_build_install_dxc.ps1` — bootstrap. No PATH re-resolution of selected DXC; absolute path inherited from parent BAT, receipt binds three exact files. Cargo, Native Base and same-session handoff incorporate identity. Revalidate before final binary provenance. Do not install system-wide.
- Pin: Microsoft DirectXShaderCompiler release `v1.8.2505.1`, Windows ZIP `dxc_2025_07_14.zip`, SHA-256 `9ad895a6b039e3a8f8c22a1009f866800b840a74b50db9218d13319e215ea8a4`. Source: https://github.com/microsoft/DirectXShaderCompiler/releases/expanded_assets/v1.8.2505.1 . Official version selected for matching compiler and validator (not claimed latest or already qualified). Only `bin/x64/{dxc.exe,dxcompiler.dll,dxil.dll}` extracted. ZIP retains original licenses. SHA pin protects download integrity, not a substitute for publisher/Windows release qualification. No third-party binaries shipped in FULL SOURCE. Explicit local override is trusted local DEV only, not official pin. No silent version mixing.
- Offline needs pinned cached/local archive or explicit complete local override. Corruption rejects; no overwrite of a published compiler or fallback to random DLL. Installer lock exclusive, staging directory rename, archive verification before extraction, existing files compared to verified ZIP entries every resolve. No concurrent mutation of compiler/SDK/source; trusted local store, not sandbox against malicious local writer.
- Existing vendor CMake/ShaderMake DXC, Streamline/NRD/NRI/Agility/OIDN receipts are unchanged; vendor compiler qualification and common SDK store remain future work. Legacy/strict routes preserved. `--verify-only` does not install or compile. No new runtime binaries or GPU proof.

## Shader & native identity

`rw_build_shader_identity.mjs`: shared input digest domain separation (raster/rt), all three compiler files, conservative shader/include roots, exact flags/absolute paths, OS and PATH/SDK context, normalize only -Fo. `bpo_verified_artifacts.mjs`: receipt binds key, byte size and SHA, DXBC shape; stage temp then atomic rename and receipt last. Raster pool removes stale output before launching; verifies real DXBC output and input digest before and after publication. RT retains 11 existing commands. Native Base v2 checks DXC completeness early, full external path hashing, deduplicates identical paths, 64-file receipt; restored mesh snapshot executable rerun. No automatic cache GC or cross-checkout sharing by guessed path normalization. External transitive system DLL closure is not complete. This is conservative DEV reuse, not verified release compiler closure.

## Default route

The resolver itself, pin and trust contract are unchanged. Standard DEV PREPARE automatically resolves the verified bundle only when an actual build is needed; verify-only and exact existing runtime skip resolution. Explicit strict/legacy routes do not bootstrap it. [Default Smart Build](../current/QUALIFICATION.md).

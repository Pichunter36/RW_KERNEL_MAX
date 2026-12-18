@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0.."
if errorlevel 1 exit /b 2
set "ROOT=%CD%"
if not defined RW_BUILD_MODE set "RW_BUILD_MODE=release"
set "RW_BD_SELECTED=0"
set "RUST_TARGET_PROFILE=release"
if /I "%RW_BUILD_MODE%"=="dev" set "RUST_TARGET_PROFILE=dev-fast"
set "SDK=%RW_STREAMLINE_SDK_ROOT%"
set "OUT=%ROOT%\logs\release_native"
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 goto :fail

where node.exe >nul 2>nul
if errorlevel 1 (echo [ERROR] Node.js 20+ required. Install Node.js LTS. & goto :fail)
where cargo.exe >nul 2>nul
if errorlevel 1 (echo [ERROR] Rust toolchain required. Install rustup x86_64-pc-windows-msvc. & goto :fail)
where powershell.exe >nul 2>nul
if errorlevel 1 (echo [ERROR] Windows PowerShell required for signed NVIDIA SDK. & goto :fail)
if not exist "%ROOT%\Cargo.lock" (echo [ERROR] Missing pinned Cargo.lock. & goto :fail)
if not exist "%ROOT%\src-tauri\build.rs" (echo [ERROR] Missing Tauri build.rs. & goto :fail)
call "%ROOT%\scripts\setup_cargo_environment.bat"
if errorlevel 1 goto :fail

echo [1/7] Loading Visual C++ x64 and Windows SDK...
where cl.exe >nul 2>nul
if not errorlevel 1 goto :msvc_ready
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo [ERROR] MSVC x64 Build Tools and Windows SDK required. & goto :fail)
set "VSROOT="
"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath > "%OUT%\vswhere.tmp"
if errorlevel 1 goto :fail
for /f "usebackq delims=" %%I in ("%OUT%\vswhere.tmp") do set "VSROOT=%%I"
del /q "%OUT%\vswhere.tmp" >nul 2>nul
if not defined VSROOT (echo [ERROR] Visual C++ x64 workload not installed. & goto :fail)
if not exist "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat" goto :fail
call "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat"
if errorlevel 1 goto :fail
:msvc_ready
where cl.exe >nul 2>nul
if errorlevel 1 goto :fail
where link.exe >nul 2>nul
if errorlevel 1 goto :fail
if defined RW_BUILD_DXC_EXE goto :dxc_ready
where dxc.exe >nul 2>nul
if not errorlevel 1 goto :dxc_ready
if exist "%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe" goto :dxc_ready
echo [ERROR] DXC is missing. Install the recent Windows SDK with DirectX Shader Compiler.
goto :fail
:dxc_ready

echo [2/7] Validating source mode=%RW_BUILD_MODE%...
if /I "%RW_BUILD_MODE%"=="dev" (
 node "%ROOT%\scripts\run_source_preflight.mjs" --fast
) else (
 node "%ROOT%\scripts\run_source_preflight.mjs" --full
)
if errorlevel 1 goto :fail

rem Re-extracted source releases can retain old mtimes while the shared Cargo target
rem contains newer rlibs of the same package version. Invalidate only affected local
rem packages on actual PREPARE builds, preserving the registry/vendor cache.
if "%RW_BD_INCREMENTAL%"=="1" goto :bd_incremental
echo [RUST] Refreshing local render API crates and host profile=%RUST_TARGET_PROFILE%...
cargo clean --profile "%RUST_TARGET_PROFILE%" --locked -p rw_render_contracts -p rw_kernel_gpu -p rw_kernel_max -p rw_material_contracts -p rw_material_system -p rw_texture_engine -p rw_texture_compiler --manifest-path "%ROOT%\Cargo.toml"
if errorlevel 1 goto :fail
goto :bd_refresh_done
:bd_incremental
if /I not "%RW_BUILD_MODE%"=="dev" goto :fail
echo [RUST] Refreshing content-keyed Cargo namespace...
node "%ROOT%\scripts\build_incremental_target.mjs" select "%CARGO_TARGET_DIR%" "%RUST_TARGET_PROFILE%" > "%OUT%\bd_target.tmp"
if errorlevel 1 goto :fail
set "CARGO_TARGET_DIR="
set /p CARGO_TARGET_DIR=<"%OUT%\bd_target.tmp"
if not defined CARGO_TARGET_DIR goto :fail
del /q "%OUT%\bd_target.tmp" >nul 2>nul
set "RW_BD_SELECTED=1"
:bd_refresh_done
node "%ROOT%\scripts\verify_pinned_cargo_lock.mjs" --phase=after-sdk-clean
if errorlevel 1 goto :fail
rem Compile and execute a real external consumer of both public crate APIs before native build.
echo [RUST] Checking public reconstruction API...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test reconstruction_public_api
if errorlevel 1 (echo [FAIL] RUST_RECONSTRUCTION_PUBLIC_API & goto :fail)
echo [PASS] RUST_RECONSTRUCTION_PUBLIC_API

rem MAT-1A: compile and exercise the isolated material module and DTO.
echo [RUST] Checking public material module API...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_material_system --test public_api
if errorlevel 1 (echo [FAIL] RUST_MATERIAL_PUBLIC_API & goto :fail)
echo [PASS] RUST_MATERIAL_PUBLIC_API

echo [RUST] Checking current canonical owner preparation...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_texture_compiler --lib owner_preparation
if errorlevel 1 (echo [FAIL] S222_OWNER_PREPARATION & goto :fail)
echo [PASS] S222_OWNER_PREPARATION
echo [RUST] Checking F1 shared artifact bank identity and atomic budget...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_texture_compiler --test texture_compiler_service f1_shared_prepared_artifact_bank_atomic_budget_and_conflict
if errorlevel 1 (echo [FAIL] CURRENT_F1_ARTIFACT_BANK & goto :fail)
echo [PASS] CURRENT_F1_ARTIFACT_BANK

echo [RUST] Checking S227 canonical owner admission...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --lib property_index_table::tests
if errorlevel 1 (echo [FAIL] S227_OWNER_ADMISSION & goto :fail)
echo [PASS] S227_OWNER_ADMISSION
echo [RUST] Checking current canonical resource admission...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test compiled_material_packet
if errorlevel 1 (echo [FAIL] CURRENT_PACKET_ADMISSION & goto :fail)
echo [PASS] CURRENT_PACKET_ADMISSION

echo [RUST] Checking current GAS prepared context and surface sampling...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --lib s235_gas_
if errorlevel 1 (echo [FAIL] CURRENT_GAS_CONTEXT & goto :fail)
echo [PASS] CURRENT_GAS_CONTEXT
echo [RUST] Checking current F1 Generator typed Uniform-to-Field broadcast and lifecycle...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_texture_engine --lib f1_generator_broadcast_
if errorlevel 1 (echo [FAIL] CURRENT_F1_GENERATOR_BROADCAST & goto :fail)
echo [PASS] CURRENT_F1_GENERATOR_BROADCAST
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_texture_engine --lib f1_generator_pattern_noise_numeric_oracles
if errorlevel 1 (echo [FAIL] CURRENT_F1_GENERATOR_NUMERICS & goto :fail)
echo [PASS] CURRENT_F1_GENERATOR_NUMERICS
if /I "%RW_BUILD_MODE%"=="dev" goto :rust_wire_done
echo [RUST] Checking current MAS multibody semantic provenance...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel --lib s234_mas_
if errorlevel 1 (echo [FAIL] CURRENT_MAS_PROVENANCE & goto :fail)
echo [PASS] CURRENT_MAS_PROVENANCE
echo [RUST] Checking Stage III-A1.3 private Material IR planner...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_material_system --test material_ir
if errorlevel 1 (echo [FAIL] RUST_MATERIAL_IR & goto :fail)
echo [PASS] RUST_MATERIAL_IR
echo [RUST] Checking TX.1A typed texture foundation...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test typed_texture_foundation
if errorlevel 1 (echo [FAIL] RUST_TYPED_TEXTURE_FOUNDATION & goto :fail)
echo [PASS] RUST_TYPED_TEXTURE_FOUNDATION
echo [RUST] Checking TX.4A compiled texture artifact identity...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test compiled_texture_artifact
if errorlevel 1 (echo [FAIL] RUST_COMPILED_TEXTURE_ARTIFACT & goto :fail)
echo [PASS] RUST_COMPILED_TEXTURE_ARTIFACT
echo [RUST] Checking TX.4B compiled DDS round-trip...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test compiled_texture_dds
if errorlevel 1 (echo [FAIL] RUST_COMPILED_TEXTURE_DDS & goto :fail)
echo [PASS] RUST_COMPILED_TEXTURE_DDS
echo [RUST] Checking TX.4C persistent texture CAS...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test compiled_texture_cas
if errorlevel 1 (echo [FAIL] RUST_COMPILED_TEXTURE_CAS & goto :fail)
echo [PASS] RUST_COMPILED_TEXTURE_CAS
echo [RUST] Checking TX.4D texture compiler service...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_texture_compiler --test texture_compiler_service
if errorlevel 1 (echo [FAIL] RUST_TEXTURE_COMPILER_SERVICE & goto :fail)
echo [PASS] RUST_TEXTURE_COMPILER_SERVICE
echo [RUST] Checking TX.5A artifact staging...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test compiled_texture_staging
if errorlevel 1 (echo [FAIL] RUST_COMPILED_TEXTURE_STAGING & goto :fail)
echo [PASS] RUST_COMPILED_TEXTURE_STAGING
echo [RUST] Checking TA.2c compiled material packet...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test compiled_material_packet
if errorlevel 1 (echo [FAIL] RUST_COMPILED_MATERIAL_PACKET & goto :fail)
echo [PASS] RUST_COMPILED_MATERIAL_PACKET
echo [RUST] Checking TX.3B.2a external BC7 adapter contract (no external DLL required)...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_kernel_gpu --test bc7_external_codec
if errorlevel 1 (echo [FAIL] RUST_BC7_EXTERNAL_CONTRACT & goto :fail)
echo [PASS] RUST_BC7_EXTERNAL_CONTRACT
echo [RUST] Checking isolated procedural texture reference engine...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_texture_engine
if errorlevel 1 (echo [FAIL] RUST_TEXTURE_ENGINE & goto :fail)
echo [PASS] RUST_TEXTURE_ENGINE
echo [RUST] Checking authored UV scene wire...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\Cargo.toml" -p rw_render_contracts --lib wire::tests
if errorlevel 1 (echo [FAIL] RUST_AUTHORED_UV_WIRE & goto :fail)
echo [PASS] RUST_AUTHORED_UV_WIRE

:rust_wire_done
echo [3/7] Installing official signed NVIDIA Streamline 2.14.16 SDK...
if defined RW_STREAMLINE_SDK_ARCHIVE (
 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\install_nvidia_streamline_release.ps1" -SdkRoot "%SDK%" -ProjectRoot "%ROOT%" -ArchivePath "%RW_STREAMLINE_SDK_ARCHIVE%"
) else (
 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\install_nvidia_streamline_release.ps1" -SdkRoot "%SDK%" -ProjectRoot "%ROOT%"
)
if errorlevel 1 (echo [ERROR] NVIDIA SDK installation failed. See diagnostic above. & goto :fail)
if not exist "%SDK%\include\sl_dlss.h" goto :fail
if not exist "%SDK%\include\sl_dlss_d.h" (echo [ERROR] Official DLSS RR header missing. & goto :fail)

echo [4/7] Building real D3D12 Raster + NVIDIA + Wry DComp Host...
if /I "%RW_BUILD_MODE%"=="dev" if "%RW_BD_INCREMENTAL%"=="1" goto :bd_native_cached
call "%ROOT%\engine\rw_kernel_gpu\adapters\raster_dcomp\build_host.bat" "%OUT%"
if errorlevel 1 goto :fail
goto :bd_native_done
:bd_native_cached
node "%ROOT%\scripts\bpo_native_base_cache.mjs" "%OUT%"
if errorlevel 1 goto :fail
:bd_native_done
rem Same-invocation receipt for the RT phase; hashes validated before any reuse.
node "%ROOT%\scripts\bpo_common_handoff.mjs" mark "%OUT%"
if errorlevel 1 (echo [FAIL] BPO_COMMON_MARK & goto :fail)
for %%F in (rw08_viewport_host.dll rw_gpu_dcomp_present.dll rw_kernel_gpu_raster.dll rw_kernel_gpu_runtime.dll rw_gpu_win32_present.dll rw_gpu_win32_session.dll rw_gpu_dcomp_session.dll) do (
 if not exist "%OUT%\%%F" (echo [ERROR] Native %%F missing. & goto :fail)
)

echo [5/7] Building Tauri/Rust mode=%RW_BUILD_MODE% (pinned Cargo.lock)...
if /I "%RW_BUILD_MODE%"=="dev" (
 echo [DEV] Incremental dev-fast Cargo profile; vendor artifacts preserved
 cargo build --profile dev-fast --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX
 if errorlevel 1 goto :fail
) else (
 cargo build --release --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX
 if errorlevel 1 goto :fail
)
if errorlevel 1 goto :fail
echo [RUST] Checking F1 selective auxiliary Bundle composition...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_f1_auxiliary_blend_selective_typed_roots
if errorlevel 1 (echo [FAIL] CURRENT_F1_AUXILIARY_BLEND & goto :fail)
echo [PASS] CURRENT_F1_AUXILIARY_BLEND
echo [RUST] Checking F1 dimensional spatial Bundle composition...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_f1_physical_uniform_spatial_blends
if errorlevel 1 (echo [FAIL] CURRENT_F1_PHYSICAL_BLEND & goto :fail)
echo [PASS] CURRENT_F1_PHYSICAL_BLEND
echo [RUST] Checking F1 independent physical RGB composition...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_f1_physical_rgb_independent_ranges
if errorlevel 1 (echo [FAIL] CURRENT_F1_PHYSICAL_RGB & goto :fail)
echo [PASS] CURRENT_F1_PHYSICAL_RGB
echo [RUST] Checking F1 normalized physical outlets and explicit bounded IOR parameter composition...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_f1_physical_split_normalized_consumers
if errorlevel 1 (echo [FAIL] CURRENT_F1_PHYSICAL_SPLIT & goto :fail)
echo [PASS] CURRENT_F1_PHYSICAL_SPLIT
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_f1_explicit_ior_parameter_blend
if errorlevel 1 (echo [FAIL] CURRENT_F1_EXPLICIT_IOR & goto :fail)
echo [PASS] CURRENT_F1_EXPLICIT_IOR
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_f1_thin_film_ior_reference_blend
if errorlevel 1 (echo [FAIL] CURRENT_F1_THIN_FILM_IOR & goto :fail)
echo [PASS] CURRENT_F1_THIN_FILM_IOR
if "%RW_GPU_GAS_CANDIDATE_BUILD%"=="1" (
 echo [RUST] Checking current GAS Managed Document edit and captured bank lifecycle...
 cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX s236_gas_managed_document_payload_edit_undo_reopen
 if errorlevel 1 (echo [FAIL] CURRENT_GAS_MANAGED_DOCUMENT & goto :fail)
 echo [PASS] CURRENT_GAS_MANAGED_DOCUMENT
 cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\engine\rw_material_system\Cargo.toml" --lib s236_gas_module_revision_lifecycle
 if errorlevel 1 (echo [FAIL] CURRENT_GAS_MODULE_REVISION & goto :fail)
 echo [PASS] CURRENT_GAS_MODULE_REVISION
)
echo [RUST] Checking current F1 workspace mapping preflight and artifact ingress...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX tx_authoring_compiled_workspace_material_four_slots_and_cache
if errorlevel 1 (echo [FAIL] CURRENT_F1_WORKSPACE_INGRESS & goto :fail)
echo [PASS] CURRENT_F1_WORKSPACE_INGRESS
echo [RUST] Checking exact PCS revision closure and shared dependency depth...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_generator_editor_exact_preview_closure
if errorlevel 1 (echo [FAIL] CURRENT_F1_EXACT_REVISION_CLOSURE & goto :fail)
echo [PASS] CURRENT_F1_EXACT_REVISION_CLOSURE
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_f1_exact_revision_transaction_cache
if errorlevel 1 (echo [FAIL] CURRENT_F1_REVISION_CACHE & goto :fail)
echo [PASS] CURRENT_F1_REVISION_CACHE
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX pcs_material_library_project_module_transitive_exact_object_closure
if errorlevel 1 (echo [FAIL] CURRENT_F1_LIBRARY_CLOSURE & goto :fail)
echo [PASS] CURRENT_F1_LIBRARY_CLOSURE
if /I "%RW_BUILD_MODE%"=="dev" goto :rust_host_qa_done
echo [RUST] Checking current MAS Document-to-RegionalScenePlan...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX s234_mas_
if errorlevel 1 (echo [FAIL] CURRENT_MAS_DOCUMENT & goto :fail)
echo [PASS] CURRENT_MAS_DOCUMENT
echo [RUST] Checking S181 authored UV Document-to-wire fixture...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX uv181_document_command_mixed_scene_roundtrip_and_undo
if errorlevel 1 (echo [FAIL] RUST_UV181_AUTHORING & goto :fail)
echo [PASS] RUST_UV181_AUTHORING
echo [RUST] Checking S182 explicit authored UV source...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX uv182_
if errorlevel 1 (echo [FAIL] RUST_UV182_SOURCE & goto :fail)
echo [PASS] RUST_UV182_SOURCE
echo [RUST] Checking S195 CPU staging cache...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX mat195_staging_cache_exact_validation_and_arc_reuse
if errorlevel 1 (echo [FAIL] RUST_MAT195_STAGING & goto :fail)
echo [PASS] RUST_MAT195_STAGING
echo [RUST] Checking S196 immutable geometry POD cache...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX mat196_geometry_pod_arc_identity_and_lifetime
if errorlevel 1 (echo [FAIL] RUST_MAT196_POD & goto :fail)
echo [PASS] RUST_MAT196_POD
echo [RUST] Checking S205 material GPU admission...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX mat205_
if errorlevel 1 (echo [FAIL] RUST_MAT205_ADMISSION & goto :fail)
echo [PASS] RUST_MAT205_ADMISSION
echo [RUST] Checking TX.5B.2b published preview host admission and package compile...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX tx5b2b_
if errorlevel 1 (echo [FAIL] RUST_TX5B2B_PUBLISHED_PREVIEW & goto :fail)
echo [PASS] RUST_TX5B2B_PUBLISHED_PREVIEW
echo [RUST] Checking TA.1 workspace texture authoring...
cargo test --profile "%RUST_TARGET_PROFILE%" --locked --manifest-path "%ROOT%\src-tauri\Cargo.toml" --features native-composition-wry --bin RW_KERNEL_MAX tx_authoring_
if errorlevel 1 (echo [FAIL] RUST_TA1_WORKSPACE_TEXTURE & goto :fail)
echo [PASS] RUST_TA1_WORKSPACE_TEXTURE
:rust_host_qa_done
node "%ROOT%\scripts\verify_pinned_cargo_lock.mjs" --phase=after-cargo-build
if errorlevel 1 goto :fail
if not exist "%CARGO_TARGET_DIR%\%RUST_TARGET_PROFILE%\RW_KERNEL_MAX.exe" (echo [ERROR] Rust EXE missing for %RUST_TARGET_PROFILE%. & goto :fail)

echo [6/7] Building shared-device DXR and staging shaders/NVIDIA DLLs...
set "RW_GPU_NO_PAUSE=1"
call "%ROOT%\scripts\prepare_dxr.bat"
if errorlevel 1 goto :fail
if not exist "%ROOT%\bin" mkdir "%ROOT%\bin"
for %%F in (rw08_viewport_host.dll rw_gpu_dcomp_present.dll rw_kernel_gpu_raster.dll rw_kernel_gpu_runtime.dll rw_gpu_win32_present.dll rw_gpu_win32_session.dll rw_gpu_dcomp_session.dll) do (
 copy /Y "%OUT%\%%F" "%ROOT%\bin\%%F" >nul
 if errorlevel 1 goto :fail
)
rem Standalone host is intentionally NOT launched by PREPARE.
copy /Y "%OUT%\rw_gpu_win32_host.exe" "%ROOT%\bin\rw_gpu_win32_host.exe" >nul
if errorlevel 1 goto :fail
node "%ROOT%\scripts\stage_rw08_shader_assets.mjs" "%OUT%" "%ROOT%\bin\rw08_shaders"
if errorlevel 1 goto :fail
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\stage_nvidia_streamline.ps1" -SdkRoot "%SDK%" -ExeDir "%ROOT%\bin"
if errorlevel 1 goto :fail
copy /Y "%CARGO_TARGET_DIR%\%RUST_TARGET_PROFILE%\RW_KERNEL_MAX.exe" "%ROOT%\bin\RW_KERNEL_MAX.exe" >nul
if errorlevel 1 goto :fail

echo [7/7] Publishing source-matched Pilot binary identity...
node "%ROOT%\scripts\verify_pinned_cargo_lock.mjs" --phase=after-dxr-staging
if errorlevel 1 goto :fail
node "%ROOT%\scripts\write_pilot_policy.mjs"
if errorlevel 1 goto :fail
if /I "%RW_BUILD_MODE%"=="dev" (
 node "%ROOT%\scripts\binary_provenance.mjs" --write --profile dev-fast
) else (
 node "%ROOT%\scripts\binary_provenance.mjs" --write --profile release
)
if errorlevel 1 goto :fail
node "%ROOT%\scripts\rc18_pilot_verify_entry.mjs"
if errorlevel 1 goto :fail
if "%RW_BD_SELECTED%"=="1" (
 node "%ROOT%\scripts\build_incremental_target.mjs" commit "%CARGO_TARGET_DIR%" "%RUST_TARGET_PROFILE%"
 if errorlevel 1 (set "RW_BD_SELECTED=0" & goto :fail)
 set "RW_BD_SELECTED=0"
)
echo [PASS] RW_KERNEL_MAX BASE_READY mode=%RW_BUILD_MODE%: Tauri + Raster + DXR + Streamline signed DLLs + shaders.
endlocal & exit /b 0
:fail
if "%RW_BD_SELECTED%"=="1" node "%ROOT%\scripts\build_incremental_target.mjs" abort "%CARGO_TARGET_DIR%" "%RUST_TARGET_PROFILE%"
echo [FAIL] RW_KERNEL_MAX base release preparation failed; unverified binary will not be launched.
endlocal & exit /b 1

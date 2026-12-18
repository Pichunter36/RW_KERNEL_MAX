@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem RW_KERNEL_MAX Pilot preparation: SMART DEV default, explicit --release for strict QA.
rem --build forces preparation, not cache deletion. --legacy-build selects the old DEV route.
rem --offline forbids all configured vendor/Cargo network.
rem --verify-only never builds. --raster-only supports machines without RT.
rem --with-oidn permits optional FINAL OIDN download in DEV; default DEV cache-only.
rem --no-pause for automation and STANDALONE_RUN.
set "PAUSE_ON_EXIT=1"
set "FORCE_BUILD=0"
set "VERIFY_ONLY=0"
set "WITH_OIDN=0"
set "RASTER_ONLY=0"
set "NATIVE_ONLY=0"
set "EXIT_CODE=1"
set "RW_BUILD_MODE=dev"
set "RW_BD_INCREMENTAL=1"
set "RW_BD_EXPLICIT_INCREMENTAL=0"
set "RW_BD_LEGACY=0"
for %%A in (%*) do (
 if /I "%%~A"=="--no-pause" set "PAUSE_ON_EXIT=0"
 if /I "%%~A"=="--build" set "FORCE_BUILD=1"
 if /I "%%~A"=="--incremental-build" set "RW_BD_EXPLICIT_INCREMENTAL=1"
 if /I "%%~A"=="--legacy-build" set "RW_BD_LEGACY=1"
 if /I "%%~A"=="--release" set "RW_BUILD_MODE=release"
 if /I "%%~A"=="--dev" set "RW_BUILD_MODE=dev"
 if /I "%%~A"=="--verify-only" set "VERIFY_ONLY=1"
 if /I "%%~A"=="--with-oidn" set "WITH_OIDN=1"
 if /I "%%~A"=="--raster-only" set "RASTER_ONLY=1"
 if /I "%%~A"=="--native-only" set "NATIVE_ONLY=1"
 if /I "%%~A"=="--offline" (
  set "RW_PILOT_PACKAGES_OFFLINE=1"
  set "CARGO_NET_OFFLINE=true"
  set "RW_NRD_OFFLINE=1"
 )
)
if /I "%RW_BUILD_MODE%"=="release" if "%RW_BD_EXPLICIT_INCREMENTAL%"=="1" (echo [FAIL] BD_INCREMENTAL_DEV_ONLY & exit /b 2)
if "%RW_BD_LEGACY%"=="1" if "%RW_BD_EXPLICIT_INCREMENTAL%"=="1" (echo [FAIL] BD_CONFLICTING_BUILD_ROUTES & exit /b 2)
if /I "%RW_BUILD_MODE%"=="release" set "RW_BD_INCREMENTAL=0"
if "%RW_BD_LEGACY%"=="1" set "RW_BD_INCREMENTAL=0"
if "%RASTER_ONLY%"=="1" if "%NATIVE_ONLY%"=="1" (echo [FAIL] S20D_CONFLICTING_DEPLOY_MODES & exit /b 2)
cd /d "%~dp0"
if errorlevel 1 goto :failed
set "ROOT=%CD%"
title RW_KERNEL_MAX - Pilot Build - SMART DEV / RELEASE
where node.exe >nul 2>nul
if errorlevel 1 (echo [FAIL] PREPARE_NODE_MISSING & goto :failed)
rem Public entry records a profile automatically. Child sentinel affects logging only.
if "%RW_BD_PROFILE_CHILD%"=="1" goto :prepare
node "%ROOT%\scripts\profile_prepare.mjs" %*
set "EXIT_CODE=%ERRORLEVEL%"
goto :finish
:prepare
set "RW_BUILD_DXC_EXE="
set "RW_BUILD_TOOLCHAIN_RECEIPT="
echo [BUILD] MODE=%RW_BUILD_MODE% ^(default SMART DEV; --release for full QA^)
if /I "%RW_BUILD_MODE%"=="dev" if "%RW_BD_INCREMENTAL%"=="1" echo [BUILD] SMART DEV - verified cache reuse enabled
if /I "%RW_BUILD_MODE%"=="dev" if "%RW_BD_INCREMENTAL%"=="0" echo [BUILD] LEGACY DEV - explicit diagnostic route
if /I "%RW_BUILD_MODE%"=="release" echo [BUILD] STRICT RELEASE - full release gates
if not defined RW_STREAMLINE_SDK_ROOT set "RW_STREAMLINE_SDK_ROOT=%ROOT%\third_party\streamline_v2.14.16"
rem Standard raster is still compiled with official NVIDIA Streamline.
set "RW_NVIDIA_STREAMLINE=1"
set "RW_NVIDIA_DLAA=1"
set "RW_NVIDIA_DLAA_EXECUTE=1"
set "RW_VS4_AA1_VELOCITY=1"
set "RW_VS4_AA1_JITTER=1"
rem Verify-only must NEVER build, including explicit --release.
if "%VERIFY_ONLY%"=="1" (
 call :verify
 if errorlevel 1 goto :failed
 goto :ready
)
rem An explicit RELEASE must run strict QA; previously staged DEV is insufficient.
if /I "%RW_BUILD_MODE%"=="release" goto :build
if "%FORCE_BUILD%"=="1" goto :build
call :verify --reuse-probe
if errorlevel 1 goto :build
echo [BUILD] EXACT_RUNTIME_REUSE - no compilation required
goto :ready
:build
echo [BUILD] PREPARING_CURRENT_SOURCE
if not "%RW_BD_INCREMENTAL%"=="1" goto :bd_toolchain_ready
if "%RW_BUILD_USE_LEGACY_DXC%"=="1" goto :bd_toolchain_ready
node "%ROOT%\scripts\verify_source_identity.mjs"
if errorlevel 1 goto :failed
echo [INFO] RW_BUILD_TOOLCHAIN resolving pinned DEV DXC...
if not exist "%ROOT%\logs\release_native" mkdir "%ROOT%\logs\release_native"
if errorlevel 1 goto :failed
set "RW_BUILD_TOOLCHAIN_RECEIPT=%ROOT%\logs\release_native\rw_build_toolchain.json"
node "%ROOT%\scripts\rw_build_toolchain.mjs" resolve "%RW_BUILD_TOOLCHAIN_RECEIPT%" > "%ROOT%\logs\release_native\rw_build_dxc.tmp"
if errorlevel 1 goto :failed
set /p RW_BUILD_DXC_EXE=<"%ROOT%\logs\release_native\rw_build_dxc.tmp"
del /q "%ROOT%\logs\release_native\rw_build_dxc.tmp" >nul 2>nul
if not defined RW_BUILD_DXC_EXE goto :failed
node "%ROOT%\scripts\rw_build_toolchain.mjs" verify
if errorlevel 1 goto :failed
:bd_toolchain_ready
rem Same-invocation reuse token: never trust artifacts from an earlier run.
set "RW_BPO_SESSION=%RANDOM%_%RANDOM%_%RANDOM%"
echo [BPO] BUILD_SESSION=%RW_BPO_SESSION%
echo [INFO] BUILD_1: native Raster/Streamline, Tauri host, DXR and Pilot provenance
call "%ROOT%\scripts\prepare_windows_release.bat"
if errorlevel 1 (echo [FAIL] PREPARE_BASE_RELEASE & goto :failed)
if "%RASTER_ONLY%"=="1" goto :raster_release
if "%NATIVE_ONLY%"=="1" (
 echo [INFO] BUILD_2: Native RW reconstruction without NRD/NRI SDK or runtime
 call "%ROOT%\scripts\prepare_rt_native_release.bat"
 if errorlevel 1 (echo [FAIL] PREPARE_NATIVE_RT_RELEASE & goto :failed)
 goto :raster_release
)
echo [INFO] BUILD_2: NRD 4.18 / NRI v191, RT3D, Agility 620 and final GPU deployment
call "%ROOT%\scripts\prepare_rt_beauty_release.bat"
if errorlevel 1 (echo [FAIL] PREPARE_RT_BEAUTY_RELEASE & goto :failed)
:raster_release
if defined RW_BUILD_DXC_EXE (
 node "%ROOT%\scripts\rw_build_toolchain.mjs" verify
 if errorlevel 1 goto :failed
)
rem The source-sidecar is written after final GPU deployment, not before.
if /I "%RW_BUILD_MODE%"=="dev" (
 node "%ROOT%\scripts\binary_provenance.mjs" --write --profile dev-fast
) else (
 node "%ROOT%\scripts\binary_provenance.mjs" --write --profile release
)
if errorlevel 1 (echo [FAIL] PREPARE_FINAL_BINARY_PROVENANCE & goto :failed)
call :verify
if errorlevel 1 goto :failed
:ready
rem Optional pinned FINAL denoiser: DEV never downloads it implicitly.
if "%VERIFY_ONLY%"=="1" goto :oidn_done
if "%RASTER_ONLY%"=="1" goto :oidn_done
if /I "%RW_BUILD_MODE%"=="release" goto :oidn_acquire
if "%WITH_OIDN%"=="1" goto :oidn_acquire
echo [INFO] FINAL_OIDN_CACHE_ONLY - use --with-oidn to acquire if absent
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%ROOT%\scripts\stage_oidn_final.ps1" -ProjectRoot "%ROOT%" -Offline
if errorlevel 1 echo [WARN] FINAL OIDN unavailable - RAW remains usable; run PREPARE --with-oidn
 goto :oidn_done
:oidn_acquire
echo [INFO] FINAL_OIDN_EXPLICIT_OR_RELEASE
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%ROOT%\scripts\stage_oidn_final.ps1" -ProjectRoot "%ROOT%"
if errorlevel 1 echo [WARN] FINAL OIDN unavailable - RAW remains usable
:oidn_done
echo.
echo ============================================================
echo [PASS] RW_KERNEL_MAX_PILOT_READY mode=%RW_BUILD_MODE%
if "%RASTER_ONLY%"=="1" (echo [READY] Native Raster Beauty + Streamline) else if "%NATIVE_ONLY%"=="1" (echo [READY] RW Native RT [QA 106/107] - NRD/NRI-free + Agility 620) else (echo [READY] Raster + RT3D NVIDIA RELAX + Agility 620)
echo [READY] RW_PILOT uses bin\RW_KERNEL_MAX.exe; no process launched.
echo ============================================================
set "EXIT_CODE=0"
goto :finish
:verify
rem All source prerequisites must be present even when old release binaries exist.
if not exist "%ROOT%\engine\rw_kernel_gpu\backends\rt_beauty\tests\rt3c_runtime_gate_portable.cpp" exit /b 1
if not exist "%ROOT%\engine\rw_kernel_gpu\backends\rt_beauty\rt3c_vendor_smoke.cpp" exit /b 1
if not exist "%ROOT%\bin\RW_KERNEL_MAX.exe" exit /b 1
node "%ROOT%\scripts\rc18_pilot_verify_entry.mjs"
if errorlevel 1 exit /b 1
if "%NATIVE_ONLY%"=="1" (
 node "%ROOT%\scripts\stage_rt_native_viewport.mjs" verify "%ROOT%\." "%ROOT%\bin"
 if errorlevel 1 exit /b 1
) else if "%RASTER_ONLY%"=="0" (
 if "%~1"=="--reuse-probe" (
  node "%ROOT%\scripts\stage_rt4_native_viewport.mjs" verify "%ROOT%\." "%ROOT%\bin" --match-build-mode --reuse-probe
  if errorlevel 1 exit /b 1
 ) else (
  node "%ROOT%\scripts\stage_rt4_native_viewport.mjs" verify "%ROOT%\." "%ROOT%\bin" --match-build-mode
  if errorlevel 1 exit /b 1
 )
)
rem Verify installed SDK against the pinned archive and staged copies against it.
if defined RW_STREAMLINE_SDK_ARCHIVE (
 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\install_nvidia_streamline_release.ps1" -SdkRoot "%RW_STREAMLINE_SDK_ROOT%" -ProjectRoot "%ROOT%" -ArchivePath "%RW_STREAMLINE_SDK_ARCHIVE%" -CheckOnly
) else (
 powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\install_nvidia_streamline_release.ps1" -SdkRoot "%RW_STREAMLINE_SDK_ROOT%" -ProjectRoot "%ROOT%" -CheckOnly
)
if errorlevel 1 exit /b 1
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\stage_nvidia_streamline.ps1" -SdkRoot "%RW_STREAMLINE_SDK_ROOT%" -ExeDir "%ROOT%\bin" -CheckOnly
if errorlevel 1 exit /b 1
for %%F in (sl.interposer.dll sl.common.dll sl.dlss.dll nvngx_dlss.dll sl.dlss_d.dll nvngx_dlssd.dll) do (
 if not exist "%ROOT%\bin\streamline\%%F" exit /b 1
)
for %%F in (rw08_viewport_host.dll rw_gpu_dcomp_present.dll rw_kernel_gpu_raster.dll rw_kernel_gpu_runtime.dll rw_gpu_win32_present.dll rw_gpu_win32_session.dll rw_gpu_dcomp_session.dll rw_kernel_gpu_dxr.dll) do (
 if not exist "%ROOT%\bin\%%F" exit /b 1
)
if not exist "%ROOT%\bin\rw08_shaders\rw_raster_beauty_hdr.dxil" exit /b 1
if not exist "%ROOT%\bin\rw08_shaders\rw_kernel_gpu_raster_studio_ibl.rwib" exit /b 1
if not exist "%ROOT%\rw_tool.manifest.json" exit /b 1
 echo [PASS] PREPARE_PRODUCTION_RUNTIME_VERIFIED
exit /b 0
:failed
echo.
echo [FAIL] RW_KERNEL_MAX_PRODUCTION_PREPARE
 echo [INFO] Incomplete builds are never accepted for launch.
set "EXIT_CODE=1"
:finish
if "%PAUSE_ON_EXIT%"=="1" (
 echo [INFO] Press any key to close...
 pause >nul
)
endlocal & exit /b %EXIT_CODE%

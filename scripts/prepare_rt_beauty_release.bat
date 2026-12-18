@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Internal GPU build stage. Only PREPARE_FOR_RW_PILOT.bat calls this script.
rem No second D3D12 device, no editor launch and no system-wide install.
for %%I in ("%~dp0..") do set "ROOT=%%~fI"
set "OUT=%ROOT%\logs\release_native"
set "RT_OUT=%ROOT%\engine\rw_kernel_gpu\backends\rt_beauty\build\rt3d"
set "CACHE=%LOCALAPPDATA%\RW_KERNEL_GPU\RC88_S20E10_RELAX_GUARDED_E4"
if not defined RW_NVIDIA_DIR set "RW_NVIDIA_DIR=%ROOT%\..\NVIDIA"
if not exist "%OUT%" mkdir "%OUT%"
if not exist "%RT_OUT%" mkdir "%RT_OUT%"
if not defined RW_STREAMLINE_SDK_ROOT set "RW_STREAMLINE_SDK_ROOT=%ROOT%\third_party\streamline_v2.14.16"
if not exist "%RW_STREAMLINE_SDK_ROOT%\include\sl.h" (echo [FAIL] RT_PROD_STREAMLINE_SDK_MISSING & exit /b 3)
if not exist "%RW_STREAMLINE_SDK_ROOT%\include\sl_dlss.h" (echo [FAIL] RT_PROD_STREAMLINE_DLSS_HEADER_MISSING & exit /b 3)
where cl.exe >nul 2>nul
if not errorlevel 1 goto :msvc_ready
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo [FAIL] RT_PROD_MSVC_NOT_INSTALLED & exit /b 2)
"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath > "%OUT%\rt_vswhere.tmp"
if errorlevel 1 (echo [FAIL] RT_PROD_VSWHERE_FAILED & exit /b 2)
for /f "usebackq delims=" %%I in ("%OUT%\rt_vswhere.tmp") do set "VSROOT=%%I"
del /q "%OUT%\rt_vswhere.tmp" >nul 2>nul
if not defined VSROOT (echo [FAIL] RT_PROD_MSVC_NOT_FOUND & exit /b 2)
if not exist "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat" (echo [FAIL] RT_PROD_VCVARS64_MISSING & exit /b 2)
call "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat"
if errorlevel 1 exit /b 2
:msvc_ready
if defined VSCMD_ARG_TGT_ARCH if /I not "%VSCMD_ARG_TGT_ARCH%"=="x64" (echo [FAIL] RT_PROD_MSVC_TARGET_NOT_X64 & exit /b 2)
where dumpbin.exe >nul 2>nul
if errorlevel 1 (echo [FAIL] RT_PROD_DUMPBIN_MISSING & exit /b 2)
where dxc.exe >nul 2>nul
if not errorlevel 1 goto :dxc_ready
set "DXC_BIN="
if defined WindowsSdkDir if defined WindowsSDKVersion (
 if exist "%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe" set "DXC_BIN=%WindowsSdkDir%bin\%WindowsSDKVersion%x64"
)
if not defined DXC_BIN (
 for /d %%D in ("%ProgramFiles(x86)%\Windows Kits\10\bin\10.*") do (
  if exist "%%~fD\x64\dxc.exe" set "DXC_BIN=%%~fD\x64"
 )
)
if not defined DXC_BIN (echo [FAIL] RT_PROD_DXC_NOT_INSTALLED & exit /b 2)
set "PATH=%DXC_BIN%;%PATH%"
:dxc_ready
rem Agility SDK must be exported from the real Tauri EXE (HF3 COFF exports).
dumpbin.exe /nologo /exports "%ROOT%\bin\RW_KERNEL_MAX.exe" > "%OUT%\rt_agility_exports.txt"
if errorlevel 1 (echo [FAIL] RT_PROD_PE_EXPORT_READ & exit /b 4)
findstr /L /C:"D3D12SDKVersion" "%OUT%\rt_agility_exports.txt" >nul
if errorlevel 1 (echo [FAIL] RT_PROD_AGILITY_VERSION_NOT_EXPORTED & exit /b 4)
findstr /L /C:"D3D12SDKPath" "%OUT%\rt_agility_exports.txt" >nul
if errorlevel 1 (echo [FAIL] RT_PROD_AGILITY_PATH_NOT_EXPORTED & exit /b 4)
echo [PASS] RT_PROD_AGILITY_HOST_EXPORTS sdk=620
echo [INFO] RT_PROD_1_NVIDIA_PINNED_SOURCES
if "%RW_PILOT_PACKAGES_OFFLINE%"=="1" (
 powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%ROOT%\scripts\ensure_nrd_sdk.ps1" -NvidiaDir "%RW_NVIDIA_DIR%" -Offline >"%OUT%\rt_vendor_sources.log" 2>&1
) else (
 powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%ROOT%\scripts\ensure_nrd_sdk.ps1" -NvidiaDir "%RW_NVIDIA_DIR%" >"%OUT%\rt_vendor_sources.log" 2>&1
)
if errorlevel 1 (type "%OUT%\rt_vendor_sources.log" & echo [FAIL] RT_PROD_NRD_SOURCE_BOOTSTRAP & exit /b 5)
echo [INFO] RT_PROD_2_VENDOR_RELEASE
if "%RW_PILOT_PACKAGES_OFFLINE%"=="1" (
 powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%ROOT%\scripts\build_nrd_release.ps1" -NvidiaDir "%RW_NVIDIA_DIR%" -RequireAgility -Offline >"%OUT%\rt_vendor_release.log" 2>&1
) else (
 powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%ROOT%\scripts\build_nrd_release.ps1" -NvidiaDir "%RW_NVIDIA_DIR%" -RequireAgility >"%OUT%\rt_vendor_release.log" 2>&1
)
if errorlevel 1 (type "%OUT%\rt_vendor_release.log" & echo [FAIL] RT_PROD_NRD_VENDOR_RELEASE & exit /b 6)
set "RW_NRD_VENDOR_BIN=%CACHE%\bin"
set "RW_NRD_SHADER_DIR=%RW_NVIDIA_DIR%\SDK\NRD-v4.18.0\Shaders"
if not exist "%RW_NRD_SHADER_DIR%\NRDConfig.hlsli" (echo [FAIL] RT_PROD_NRD_CONFIG_MISSING & exit /b 6)
findstr /C:"#define NRD_NORMAL_ENCODING 4" "%RW_NRD_SHADER_DIR%\NRDConfig.hlsli" >nul
if errorlevel 1 (echo [FAIL] RT_PROD_NRD_NORMAL_ENCODING & exit /b 6)
findstr /C:"#define NRD_ROUGHNESS_ENCODING 1" "%RW_NRD_SHADER_DIR%\NRDConfig.hlsli" >nul
if errorlevel 1 (echo [FAIL] RT_PROD_NRD_ROUGHNESS_ENCODING & exit /b 6)
echo [INFO] RT_PROD_3_MATCHING_APPLOCAL_AGILITY
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%ROOT%\scripts\prepare_rt3c2b_agility_runtime.ps1" -CacheRoot "%CACHE%" -OutputDir "%RT_OUT%" >"%OUT%\rt_agility_prepare.log" 2>&1
if errorlevel 1 (type "%OUT%\rt_agility_prepare.log" & echo [FAIL] RT_PROD_AGILITY_PREPARE & exit /b 7)
if /I "%RW_BUILD_MODE%"=="dev" (echo [DEV] RT_PROD_4_BUILD_NO_GPU_QA; hardwareAcceptance=NOT_RUN) else (echo [RELEASE] RT_PROD_4_BUILD_AND_HARDWARE_QA)
node "%ROOT%\scripts\bpo_run_logged.mjs" batch "%ROOT%\engine\rw_kernel_gpu\backends\rt_beauty\build_rt3d_shared.bat" "%OUT%\rt_gpu_build.log"
if errorlevel 1 (echo [FAIL] RT_PROD_GPU_BUILD_OR_QA; see rt_gpu_build.log & exit /b 8)
echo [INFO] RT_PROD_5_STAGE_CHECKSUMMED_BINARIES
if /I "%RW_BUILD_MODE%"=="dev" (
 echo [DEV] RT4 staging: checksummed assets, hardwareAcceptance=NOT_RUN
 node "%ROOT%\scripts\stage_rt4_native_viewport.mjs" stage "%ROOT%\." "%RT_OUT%" "%ROOT%\bin" --dev
) else (
 node "%ROOT%\scripts\stage_rt4_native_viewport.mjs" stage "%ROOT%\." "%RT_OUT%" "%ROOT%\bin"
)
if errorlevel 1 (echo [FAIL] RT_PROD_STAGE & exit /b 9)
node "%ROOT%\scripts\stage_rt4_native_viewport.mjs" verify "%ROOT%\." "%ROOT%\bin" --match-build-mode
if errorlevel 1 (echo [FAIL] RT_PROD_STAGE_VERIFY & exit /b 9)
echo [PASS] RT_PROD_NATIVE_GPU_BEAUTY_STAGED
endlocal & exit /b 0

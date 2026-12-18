@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem S20D independent RW_KERNEL_GPU DXR; no NRD/NRI SDK or runtime involved.
for %%I in ("%~dp0..") do set "ROOT=%%~fI"
set "OUT=%ROOT%\logs\release_native"
set "RT_OUT=%ROOT%\engine\rw_kernel_gpu\backends\rt_beauty\build\rt_native"
if not exist "%OUT%" mkdir "%OUT%"
if not exist "%RT_OUT%" mkdir "%RT_OUT%"
where cl.exe >nul 2>nul
if not errorlevel 1 goto :msvc_ready
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo [FAIL] S20D_MSVC_MISSING & exit /b 2)
for /f "usebackq delims=" %%I in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSROOT=%%I"
if not defined VSROOT (echo [FAIL] S20D_MSVC_MISSING & exit /b 2)
call "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat"
if errorlevel 1 exit /b 2
:msvc_ready
where dumpbin.exe >nul 2>nul
if errorlevel 1 (echo [FAIL] S20D_DUMPBIN_MISSING & exit /b 2)
if defined RW_BUILD_DXC_EXE goto :dxc_ready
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
if not defined DXC_BIN (echo [FAIL] S20D_DXC_MISSING & exit /b 2)
set "PATH=%DXC_BIN%;%PATH%"
:dxc_ready
rem Require matching pinned Microsoft Agility runtime, NEVER NRI cache.
dumpbin.exe /nologo /exports "%ROOT%\bin\RW_KERNEL_MAX.exe" > "%OUT%\rt_native_agility_exports.txt"
if errorlevel 1 (echo [FAIL] S20D_PE_EXPORTS & exit /b 3)
findstr /L /C:"D3D12SDKVersion" "%OUT%\rt_native_agility_exports.txt" >nul
if errorlevel 1 (echo [FAIL] S20D_AGILITY_EXPORT_VERSION & exit /b 3)
findstr /L /C:"D3D12SDKPath" "%OUT%\rt_native_agility_exports.txt" >nul
if errorlevel 1 (echo [FAIL] S20D_AGILITY_EXPORT_PATH & exit /b 3)
if not defined RW_AGILITY_620_CORE (
 if exist "%ROOT%\bin\D3D12\D3D12Core.dll" set "RW_AGILITY_620_CORE=%ROOT%\bin\D3D12\D3D12Core.dll"
)
if not defined RW_AGILITY_620_CORE (echo [FAIL] S20D_AGILITY_620_CORE_REQUIRED: set RW_AGILITY_620_CORE to Microsoft SDK 620 x64 D3D12Core.dll & exit /b 4)
if not exist "%RW_AGILITY_620_CORE%" (echo [FAIL] S20D_AGILITY_CORE_PATH_INVALID & exit /b 4)
if not defined RW_STREAMLINE_SDK_ROOT set "RW_STREAMLINE_SDK_ROOT=%ROOT%\third_party\streamline_v2.14.16"
set "RW_GPU_RT_NATIVE_BUILD=1"
set "RW_GPU_RT3C2B_EXPERIMENTAL_BUILD=0"
set "RW_GPU_RT3D_EXPERIMENTAL=0"
echo [INFO] S20D_SOURCE_NO_NRD_NRI_DEPENDENCY
call "%ROOT%\engine\rw_kernel_gpu\backends\d3d12_raster\build_raster.bat" "%RT_OUT%" >"%OUT%\rt_native_gpu_build.log" 2>&1
if errorlevel 1 (type "%OUT%\rt_native_gpu_build.log" & echo [FAIL] S20D_NATIVE_GPU_BUILD & exit /b 5)
if not exist "%RT_OUT%\D3D12" mkdir "%RT_OUT%\D3D12"
copy /Y "%RW_AGILITY_620_CORE%" "%RT_OUT%\D3D12\D3D12Core.dll" >nul
if errorlevel 1 (echo [FAIL] S20D_COPY_AGILITY_CORE & exit /b 6)
node "%ROOT%\scripts\stage_rt_native_viewport.mjs" stage "%ROOT%" "%RT_OUT%" "%ROOT%\bin"
if errorlevel 1 (echo [FAIL] S20D_NATIVE_STAGE & exit /b 7)
echo [PASS] S20D_NATIVE_ONLY_BUILD_NO_NRD
endlocal & exit /b 0

@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Explicit hardware gate. Auto-load x64 MSVC if not in developer shell.
set "SRC=%~dp0"
set "OUT=%SRC%build"
if not exist "%OUT%" mkdir "%OUT%"
if not exist "%OUT%" exit /b 2
if defined VSCMD_ARG_TGT_ARCH if /i not "%VSCMD_ARG_TGT_ARCH%"=="x64" (
  echo [FAIL] Open ordinary CMD or x64 Native Tools Command Prompt, not a non-x64 developer shell.
  exit /b 2
)
where cl.exe >nul 2>nul
if not errorlevel 1 goto :msvc_ready
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo [FAIL] vswhere not found. Install Visual C++ x64 Build Tools. & exit /b 2)
set "VSROOT="
"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath > "%OUT%\vswhere.tmp"
if errorlevel 1 exit /b 2
for /f "usebackq delims=" %%I in ("%OUT%\vswhere.tmp") do set "VSROOT=%%I"
del /q "%OUT%\vswhere.tmp" >nul 2>nul
if not defined VSROOT (echo [FAIL] Visual C++ x64 workload not found & exit /b 2)
if not exist "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat" (echo [FAIL] vcvars64.bat not found & exit /b 2)
call "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat"
if errorlevel 1 exit /b 2
:msvc_ready
where cl.exe >nul 2>nul || (echo [FAIL] MSVC cl not found & exit /b 2)
where link.exe >nul 2>nul || (echo [FAIL] MSVC link not found & exit /b 2)
set "DXC=dxc.exe"
if /i "%~1"=="--material-execution" if defined RW_BUILD_DXC_EXE (
  set "DXC=%RW_BUILD_DXC_EXE%"
  goto :dxc_ready
)
if /i "%~1"=="--optical-reference" if defined RW_BUILD_DXC_EXE (
  set "DXC=%RW_BUILD_DXC_EXE%"
  goto :dxc_ready
)
where dxc.exe >nul 2>nul
if errorlevel 1 (
  if not exist "%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe" (echo [FAIL] DXC not found & exit /b 2)
  set "DXC=%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe"
)
:dxc_ready
pushd "%OUT%" || exit /b 2
set "SHADER=%SRC%typed_texture_probe.hlsl"
set "DXIL=typed_texture_probe.dxil"
if /i "%~1"=="--material-execution" (
  set "SHADER=%SRC%..\material_execution\material_execution_probe.hlsl"
  set "DXIL=material_execution_probe.dxil"
)
if /i "%~1"=="--optical-reference" (
  set "SHADER=%SRC%..\material_execution\optical_reference_probe.hlsl"
  set "DXIL=optical_reference_probe.dxil"
)
"%DXC%" -T cs_6_0 -E CSMain -Fo "%DXIL%" "%SHADER%"
if errorlevel 1 goto :fail
cl /nologo /std:c++17 /EHsc /W4 /O2 /DNOMINMAX /Fe:typed_texture_probe.exe "%SRC%typed_texture_probe.cpp" /link d3d12.lib dxgi.lib bcrypt.lib
if errorlevel 1 goto :fail
typed_texture_probe.exe "%DXIL%" %*
if errorlevel 1 goto :fail
popd
exit /b 0
:fail
popd
exit /b 1

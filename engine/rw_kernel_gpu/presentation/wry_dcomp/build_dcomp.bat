@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Windows MSVC D3D12 composition presenter; shader/raster DLL built separately.
set "SRC=%~dp0"
if "%~1"=="" (set "OUT=%SRC%build") else (set "OUT=%~1")
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 exit /b 2
if defined RW_STREAMLINE_SDK_ROOT (
 if not exist "%RW_STREAMLINE_SDK_ROOT%\include\sl.h" (
  echo [FAIL] RW08_RC74_NV_PRESENTER_OFFICIAL_SDK_HEADERS_MISSING
  exit /b 5
 )
 cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE /DRW_ENABLE_NVIDIA_STREAMLINE /I"%RW_STREAMLINE_SDK_ROOT%\include" /LD /Fo:"%OUT%\wry_dcomp_present.obj" "%SRC%wry_dcomp_present.cpp" /Fe:"%OUT%\rw_gpu_dcomp_present.dll" /link d3d12.lib dxgi.lib user32.lib
) else (
 cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE /LD /Fo:"%OUT%\wry_dcomp_present.obj" "%SRC%wry_dcomp_present.cpp" /Fe:"%OUT%\rw_gpu_dcomp_present.dll" /link d3d12.lib dxgi.lib user32.lib
)
if errorlevel 1 (echo [FAIL] RW08_I5_DCOMP_PRESENTER_MSVC & exit /b 3)
if not exist "%OUT%\rw_gpu_dcomp_present.dll" exit /b 4
echo [PASS] RW08_I5_DCOMP_PRESENT_PROVIDER_COMPILED
endlocal & exit /b 0

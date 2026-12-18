@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "SRC=%~dp0"
if "%~1"=="" (set "OUT=%SRC%build") else (set "OUT=%~1")
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 exit /b 2
rem RC82-S1: independently build the reusable C++ render runtime.
call "%SRC%..\..\runtime\build_runtime.bat" "%OUT%"
if errorlevel 1 exit /b 7
call "%SRC%..\..\backends\d3d12_raster\build_raster.bat" "%OUT%"
if errorlevel 1 exit /b 3
call "%SRC%..\..\presentation\wry_dcomp\build_dcomp.bat" "%OUT%"
if errorlevel 1 exit /b 4
rem RC82-S2: standalone D3D12 Win32 host, no editor or per-frame JS.
call "%SRC%..\..\runtime\win32\build_win32_session.bat" "%OUT%"
if errorlevel 1 exit /b 8
set "GAS_NATIVE_DEFINE="
if "%RW_GPU_GAS_CANDIDATE_BUILD%"=="1" set "GAS_NATIVE_DEFINE=/DRW_GPU_GAS_CANDIDATE_BUILD"
cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE %GAS_NATIVE_DEFINE% /LD /Fo:"%OUT%\rw08_viewport_host.obj" "%SRC%rw08_viewport_host.cpp" "%OUT%\rw_kernel_gpu_raster.lib" "%OUT%\rw_gpu_dcomp_present.lib" /Fe:"%OUT%\rw08_viewport_host.dll" /link /IMPLIB:"%OUT%\rw08_viewport_host.lib"
if errorlevel 1 (echo [FAIL] RW08_I5_NATIVE_HOST_LINK & exit /b 5)
if not exist "%OUT%\rw08_viewport_host.dll" exit /b 6
rem RC82-S2B: standalone GPU-owned temporal/DComp session; only Wry visual
rem attach/commit is performed by the caller once on its owning UI STA.
call "%SRC%..\..\runtime\dcomp\build_dcomp_session.bat" "%OUT%"
if errorlevel 1 exit /b 9
if not exist "%OUT%\rw_gpu_dcomp_session.dll" exit /b 10
echo [PASS] RW08_I5_NATIVE_VIEWPORT_HOST_BUILT
endlocal & exit /b 0

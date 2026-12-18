@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem RC82-S2 independent C++ GPU adapter, Windows-only. No Tauri/Cargo/JS.
set "SRC=%~dp0"
set "RUNTIME=%SRC%..\"
set "PRESENT=%SRC%..\..\presentation\win32_dxgi\"
if "%~1"=="" (set "OUT=%SRC%build") else (set "OUT=%~1")
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 exit /b 2
where cl.exe >nul 2>nul
if errorlevel 1 (echo [FAIL] RC82_S2_MSVC_REQUIRED & exit /b 2)
if not exist "%OUT%\rw_kernel_gpu_runtime.lib" (
 call "%RUNTIME%build_runtime.bat" "%OUT%"
 if errorlevel 1 exit /b 3
)
if not exist "%OUT%\rw_kernel_gpu_raster.lib" (
 call "%SRC%..\..\backends\d3d12_raster\build_raster.bat" "%OUT%"
 if errorlevel 1 exit /b 4
)
rem Reuse an existing raster build, do not invoke the shader compiler a second time.
cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE /LD /Fo:"%OUT%\rw_gpu_win32_present.obj" "%PRESENT%win32_dxgi_present.cpp" /Fe:"%OUT%\rw_gpu_win32_present.dll" /link d3d12.lib dxgi.lib user32.lib /IMPLIB:"%OUT%\rw_gpu_win32_present.lib"
if errorlevel 1 (echo [FAIL] RC82_S2_WIN32_PRESENTER_BUILD & exit /b 5)
cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE /LD /Fo:"%OUT%\rw_gpu_win32_session.obj" "%SRC%rw_gpu_win32_session.cpp" "%OUT%\rw_kernel_gpu_runtime.lib" "%OUT%\rw_kernel_gpu_raster.lib" "%OUT%\rw_gpu_win32_present.lib" /Fe:"%OUT%\rw_gpu_win32_session.dll" /link /IMPLIB:"%OUT%\rw_gpu_win32_session.lib"
if errorlevel 1 (echo [FAIL] RC82_S2_PROVIDER_ADAPTER_BUILD & exit /b 6)
cl /nologo /std:c++17 /EHsc /O2 /W4 /DUNICODE /D_UNICODE /Fo:"%OUT%\rw_gpu_win32_host.obj" "%SRC%rw_gpu_win32_host.cpp" "%OUT%\rw_gpu_win32_session.lib" /Fe:"%OUT%\rw_gpu_win32_host.exe" /link user32.lib
if errorlevel 1 (echo [FAIL] RC82_S2_STANDALONE_HOST_BUILD & exit /b 7)
if not exist "%OUT%\rw_gpu_win32_session.dll" exit /b 8
if not exist "%OUT%\rw_gpu_win32_host.exe" exit /b 8
echo [PASS] RC82_S2 native D3D12 session + DXGI presenter + independent Win32 host compiled
endlocal & exit /b 0

@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Independent C++ GPU scheduling runtime. No Rust/Tauri/Wry dependencies.
set "SRC=%~dp0"
if "%~1"=="" (set "OUT=%SRC%build") else (set "OUT=%~1")
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 exit /b 2
where cl.exe >nul 2>nul
if errorlevel 1 (echo [FAIL] RW_GPU_RUNTIME_MSVC_MISSING & exit /b 3)
cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /LD /Fo:"%OUT%\rw_gpu_session.obj" "%SRC%rw_gpu_session.cpp" /Fe:"%OUT%\rw_kernel_gpu_runtime.dll" /link /IMPLIB:"%OUT%\rw_kernel_gpu_runtime.lib"
if errorlevel 1 (echo [FAIL] RW_GPU_RUNTIME_BUILD & exit /b 4)
if not exist "%OUT%\rw_kernel_gpu_runtime.lib" exit /b 5
rem Native smoke is built, but NOT launched on every Pilot prepare.
cl /nologo /std:c++17 /EHsc /O2 /W4 /Fo:"%OUT%\rw_gpu_session_smoke.obj" "%SRC%rw_gpu_session_smoke.cpp" "%OUT%\rw_kernel_gpu_runtime.lib" /Fe:"%OUT%\rw_gpu_session_smoke.exe"
if errorlevel 1 (echo [FAIL] RW_GPU_RUNTIME_SMOKE_BUILD & exit /b 6)
echo [PASS] RW_KERNEL_GPU standalone runtime DLL + host compiled
endlocal & exit /b 0

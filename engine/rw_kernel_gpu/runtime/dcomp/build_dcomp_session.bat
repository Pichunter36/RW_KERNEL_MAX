@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem RC82-S2B native DComp adapter; dependency libraries are built by build_host.
set "SRC=%~dp0"
if "%~1"=="" (set "OUT=%SRC%build") else (set "OUT=%~1")
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 exit /b 2
where cl.exe >nul 2>nul
if errorlevel 1 (echo [FAIL] RC82_S2B_MSVC_REQUIRED & exit /b 3)
for %%F in (rw_kernel_gpu_runtime.lib rw08_viewport_host.lib) do (
 if not exist "%OUT%\%%F" (echo [FAIL] RC82_S2B_MISSING_IMPORT_LIBRARY %%F & exit /b 4)
)
set "GAS_NATIVE_DEFINE="
if "%RW_GPU_GAS_CANDIDATE_BUILD%"=="1" set "GAS_NATIVE_DEFINE=/DRW_GPU_GAS_CANDIDATE_BUILD"
cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE %GAS_NATIVE_DEFINE% /LD /Fo:"%OUT%\rw_gpu_dcomp_session.obj" "%SRC%rw_gpu_dcomp_session.cpp" "%OUT%\rw_kernel_gpu_runtime.lib" "%OUT%\rw08_viewport_host.lib" /Fe:"%OUT%\rw_gpu_dcomp_session.dll" /link /IMPLIB:"%OUT%\rw_gpu_dcomp_session.lib"
if errorlevel 1 (echo [FAIL] RC82_S2B_DCOMP_NATIVE_BUILD & exit /b 5)
if not exist "%OUT%\rw_gpu_dcomp_session.dll" exit /b 6
echo [PASS] RC82_S2B independent temporal DComp GPU session built
endlocal & exit /b 0

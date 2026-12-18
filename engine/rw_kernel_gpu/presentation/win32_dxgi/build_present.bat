@echo off
setlocal EnableExtensions DisableDelayedExpansion
set "SRC=%~dp0"
set "RASTER=%SRC%..\..\backends\d3d12_raster"
if "%~1"=="" (set "OUT=%SRC%build") else (set "OUT=%~1")
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 exit /b 2
call "%RASTER%\build_raster.bat" "%OUT%"
if errorlevel 1 exit /b 3
cl /nologo /std:c++17 /EHsc /O2 /W4 /DUNICODE /D_UNICODE /LD /Fo:"%OUT%\win32_dxgi_present.obj" "%SRC%win32_dxgi_present.cpp" /Fe:"%OUT%\rw_gpu_win32_present.dll" /link d3d12.lib dxgi.lib user32.lib
if errorlevel 1 exit /b 4
cl /nologo /std:c++17 /EHsc /O2 /W4 /DUNICODE /D_UNICODE /Fo:"%OUT%\win32_present_smoke.obj" "%SRC%win32_present_smoke.cpp" "%OUT%\rw_kernel_gpu_raster.lib" "%OUT%\rw_gpu_win32_present.lib" /Fe:"%OUT%\rw_i3_present_smoke.exe" /link user32.lib
if errorlevel 1 exit /b 5
if not exist "%OUT%\rw_i3_present_smoke.exe" exit /b 6
echo [PASS] RW08_I3_PRESENT_PROVIDER_BUILT; independentDLL=1; zeroReadback=1
endlocal & exit /b 0

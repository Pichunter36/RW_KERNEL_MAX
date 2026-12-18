@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0.."
if errorlevel 1 exit /b 1
set "ROOT=%CD%"
set "LOG_DIR=%ROOT%\logs"
set "LOG_FILE=%LOG_DIR%\RW_KERNEL_GPU_DXR_BUILD.log"
set "DLL_NAME=rw_kernel_gpu_dxr.dll"
set "DXIL_NAME=rw_kernel_gpu_dxr_first_frame.dxil"
set "HDR_NAME=rw_kernel_gpu_dxr_studio_ibl.rwib"
set "RESULT=1"
if not exist "%LOG_DIR%" mkdir "%LOG_DIR%"
if errorlevel 1 goto :log_error
if not exist "%ROOT%\bin" mkdir "%ROOT%\bin"
if errorlevel 1 goto :log_error

echo ============================================================
echo RW_KERNEL_GPU DXR - Windows native module build/install
echo ============================================================
echo [INFO] Source: %ROOT%
echo [INFO] Log: %LOG_FILE%
echo [INFO] Runtime DLL: %ROOT%\bin\%DLL_NAME%
echo [INFO] The editor loads GPU modules from its EXE directory.
echo.

echo [INFO] Checking MSVC x64 toolchain...> "%LOG_FILE%"
where cl >nul 2>nul
if not errorlevel 1 goto :tools_ready

rem Auto-discover VS 2022/2026 or Build Tools when started by double-click.
set "VS_ROOT="
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" (
 "%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath > "%LOG_DIR%\RW_KERNEL_GPU_VS_INSTALL.tmp" 2>> "%LOG_FILE%"
 if not errorlevel 1 (
  for /f "usebackq delims=" %%I in ("%LOG_DIR%\RW_KERNEL_GPU_VS_INSTALL.tmp") do set "VS_ROOT=%%I"
 )
 if exist "%LOG_DIR%\RW_KERNEL_GPU_VS_INSTALL.tmp" del /q "%LOG_DIR%\RW_KERNEL_GPU_VS_INSTALL.tmp" >nul 2>nul
)
if not defined VS_ROOT goto :msvc_missing
if not exist "%VS_ROOT%\VC\Auxiliary\Build\vcvars64.bat" goto :msvc_missing
echo [INFO] Initializing x64 MSVC environment from: %VS_ROOT%>> "%LOG_FILE%"
call "%VS_ROOT%\VC\Auxiliary\Build\vcvars64.bat" >> "%LOG_FILE%" 2>&1
if errorlevel 1 goto :msvc_missing
:tools_ready
where cl >nul 2>nul
if errorlevel 1 goto :msvc_missing
where link >nul 2>nul
if errorlevel 1 goto :msvc_missing

echo [INFO] Building DXR DLL in isolated output directory...>> "%LOG_FILE%"
call "%ROOT%\engine\rw_kernel_gpu\backends\dxr\build_dxr_plugin.bat" "%ROOT%\bin\_gpu_dxr_build" >> "%LOG_FILE%" 2>&1
set "RESULT=%errorlevel%"
if not "%RESULT%"=="0" goto :compile_failed
if not exist "%ROOT%\bin\_gpu_dxr_build\%DLL_NAME%" goto :compile_failed
if not exist "%ROOT%\bin\_gpu_dxr_build\%DXIL_NAME%" goto :compile_failed
if not exist "%ROOT%\bin\_gpu_dxr_build\%HDR_NAME%" goto :compile_failed

echo [INFO] Installing DXR DLL next to runtime EXE...>> "%LOG_FILE%"
copy /Y "%ROOT%\bin\_gpu_dxr_build\%DLL_NAME%" "%ROOT%\bin\%DLL_NAME%" >> "%LOG_FILE%" 2>&1
if errorlevel 1 goto :install_failed
if not exist "%ROOT%\bin\%DLL_NAME%" goto :install_failed
copy /Y "%ROOT%\bin\_gpu_dxr_build\%DXIL_NAME%" "%ROOT%\bin\%DXIL_NAME%" >> "%LOG_FILE%" 2>&1
if errorlevel 1 goto :install_failed
if not exist "%ROOT%\bin\%DXIL_NAME%" goto :install_failed
copy /Y "%ROOT%\bin\_gpu_dxr_build\%HDR_NAME%" "%ROOT%\bin\%HDR_NAME%" >> "%LOG_FILE%" 2>&1
if errorlevel 1 goto :install_failed
if not exist "%ROOT%\bin\%HDR_NAME%" goto :install_failed

rem RC18: verify the actual DXR export contract before publishing an EXE.
rem Wry reuses an existing visual; v4 attach MUST be present.
where dumpbin >nul 2>nul
if errorlevel 1 (
 echo [ERROR] dumpbin.exe missing: native ABI cannot be verified.>> "%LOG_FILE%"
 goto :export_failed
)
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_probe_v1" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_build_scene_v1" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_render_frame_v1" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_set_persistent_appearance_v1" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_render_persistent_batch_v2" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_resize_persistent_output_v2" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_attach_composition_v3" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_render_persistent_composition_v3" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_detach_composition_v3" >nul
if errorlevel 1 goto :export_failed
"dumpbin" /nologo /exports "%ROOT%\bin\%DLL_NAME%" | findstr /c:"rw_gpu_backend_attach_composition_visual_v4" >nul
if errorlevel 1 goto :export_failed
:exports_verified
for %%F in ("%ROOT%\bin\%DLL_NAME%") do echo [PASS] Installed: %%~fF ^(%%~zF bytes^)>> "%LOG_FILE%"
echo [PASS] DXR ABI exports checked; Wry visual v4 attachment available.>> "%LOG_FILE%"
echo [PASS] Installed shader: %ROOT%\bin\%DXIL_NAME%>> "%LOG_FILE%"
echo [PASS] Installed native Studio HDR image: %ROOT%\bin\%HDR_NAME%>> "%LOG_FILE%"
echo [INFO] Start or restart the app from %ROOT%\bin\RW_KERNEL_MAX.exe>> "%LOG_FILE%"
set "RESULT=0"
goto :finish

:msvc_missing
echo [ERROR] MSVC C++ x64 toolchain not found.>> "%LOG_FILE%"
echo [HINT] Install Visual Studio C++ Build Tools + Windows SDK, or open x64 Native Tools Command Prompt.>> "%LOG_FILE%"
set "RESULT=2"
goto :finish
:compile_failed
echo [ERROR] DXR module failed to compile; see cl/link errors above. Exit: %RESULT%>> "%LOG_FILE%"
if "%RESULT%"=="0" set "RESULT=3"
goto :finish
:install_failed
echo [ERROR] DLL compiled but could not be copied to bin. Close the running application and retry.>> "%LOG_FILE%"
set "RESULT=4"
goto :finish
:export_failed
echo [ERROR] DLL is missing a required probe/build/render/PBR export.>> "%LOG_FILE%"
set "RESULT=5"
goto :finish
:log_error
echo [ERROR] Unable to create logs or bin directory.
set "RESULT=6"
goto :end
:finish
echo.
type "%LOG_FILE%"
echo.
echo [LOG] %LOG_FILE%
if not "%RESULT%"=="0" echo [ERROR] DXR module installation FAILED. Do not expect GPU probe to detect it.
:end
if not defined RW_GPU_NO_PAUSE pause
endlocal & exit /b %RESULT%

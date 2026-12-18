@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Private bootstrap: do not run the QA recursively unless x64 tools are ready.
if not defined RW_TX5B2_QA_VCVARS64 exit /b 2
if not exist "%RW_TX5B2_QA_VCVARS64%" exit /b 2
call "%RW_TX5B2_QA_VCVARS64%"
if errorlevel 1 exit /b 2
if /i not "%VSCMD_ARG_TGT_ARCH%"=="x64" exit /b 2
where cl.exe >nul 2>nul || exit /b 2
where link.exe >nul 2>nul || exit /b 2
if defined RW_TX5B2_QA_HOST_DLL (
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_typed_preview_qa.ps1" -HostDll "%RW_TX5B2_QA_HOST_DLL%"
) else (
  powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0run_typed_preview_qa.ps1"
)
exit /b %errorlevel%

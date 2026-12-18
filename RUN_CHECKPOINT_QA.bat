@echo off
setlocal
cd /d "%~dp0"
if errorlevel 1 exit /b 1
set "ROOT=%CD%"
call "%ROOT%\scripts\setup_cargo_environment.bat"
if errorlevel 1 goto :fail
rem Use the same MSVC x64 discovery as the production build before source QA.
set "RW_CHECKPOINT_BOOTSTRAP_DIR=%ROOT%\logs\checkpoint"
if not exist "%RW_CHECKPOINT_BOOTSTRAP_DIR%" mkdir "%RW_CHECKPOINT_BOOTSTRAP_DIR%"
set "RW_CHECKPOINT_BOOTSTRAP_LOG=%RW_CHECKPOINT_BOOTSTRAP_DIR%\bootstrap_%RANDOM%_%RANDOM%.log"
call :msvc > "%RW_CHECKPOINT_BOOTSTRAP_LOG%" 2>&1
if errorlevel 1 (
 type "%RW_CHECKPOINT_BOOTSTRAP_LOG%"
 node scripts\run_checkpoint_qa.mjs --bootstrap-failed %*
 echo If CHECKPOINT.log could not be created, send "%RW_CHECKPOINT_BOOTSTRAP_LOG%"
 goto :fail
)
node scripts\run_checkpoint_qa.mjs %*
if errorlevel 1 goto :fail
echo [PASS] Automated checkpoint. Send CHECKPOINT.log from the path above.
if /I not "%~1"=="--no-pause" pause
exit /b 0
:fail
echo [FAIL] Checkpoint incomplete. Send CHECKPOINT.log from the path above if created.
if /I not "%~1"=="--no-pause" pause
exit /b 1

:msvc
set "VSROOT="
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo [FAIL] CHECKPOINT_VSWHERE_MISSING & exit /b 2)
for /f "usebackq delims=" %%I in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VSROOT=%%I"
if not defined VSROOT (echo [FAIL] CHECKPOINT_MSVC_MISSING & exit /b 2)
if not exist "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat" (echo [FAIL] CHECKPOINT_VCVARS64_MISSING & exit /b 2)
call "%VSROOT%\VC\Auxiliary\Build\vcvars64.bat"
if errorlevel 1 exit /b 2
if /I not "%VSCMD_ARG_TGT_ARCH%"=="x64" (echo [FAIL] CHECKPOINT_MSVC_NOT_X64 & exit /b 2)
where cl.exe
if errorlevel 1 exit /b 2
where link.exe
if errorlevel 1 exit /b 2
where cargo.exe
if errorlevel 1 exit /b 2
where rustc.exe
if errorlevel 1 exit /b 2
echo [PASS] CHECKPOINT_MSVC_X64_READY
exit /b 0

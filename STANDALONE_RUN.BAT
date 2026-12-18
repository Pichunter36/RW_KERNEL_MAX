@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Single standalone entry: RT3D+RELAX by default, --raster for safe fallback.
rem Accepts --build / --offline / --no-pause; automatic SMART DEV via PREPARE.
rem Valid existing runtime is reused; no compiler is invoked on that path.
set "MODE=RT"
set "PREP_FLAGS=--no-pause"
set "PAUSE_ON_EXIT=1"
set "WITH_OIDN=0"
for %%A in (%*) do (
 if /I "%%~A"=="--rt" set "MODE=RT"
 if /I "%%~A"=="--raster" set "MODE=RASTER"
 if /I "%%~A"=="--native-only" set "MODE=NATIVE"
 if /I "%%~A"=="--build" set "PREP_FLAGS=--build --no-pause"
 if /I "%%~A"=="--offline" set "RW_PILOT_PACKAGES_OFFLINE=1"
 if /I "%%~A"=="--with-oidn" set "WITH_OIDN=1"
 if /I "%%~A"=="--no-pause" set "PAUSE_ON_EXIT=0"
)
cd /d "%~dp0"
if errorlevel 1 exit /b 2
set "ROOT=%CD%"
if /I "%MODE%"=="RT" if exist "%ROOT%\bin\rw_rt_native_only_assets.json" set "MODE=NATIVE"
title RW_KERNEL_MAX - STANDALONE %MODE%
rem Standalone must never inherit a RW_PILOT session or managed token.
set "RW_PILOT_IPC_ENDPOINT="
set "RW_PILOT_LAUNCH_TOKEN="
set "RW_PILOT_SESSION_CONTRACT="
if /I "%MODE%"=="RASTER" set "PREP_FLAGS=%PREP_FLAGS% --raster-only"
if /I "%MODE%"=="NATIVE" set "PREP_FLAGS=%PREP_FLAGS% --native-only"
if "%RW_PILOT_PACKAGES_OFFLINE%"=="1" set "PREP_FLAGS=%PREP_FLAGS% --offline"
if "%WITH_OIDN%"=="1" set "PREP_FLAGS=%PREP_FLAGS% --with-oidn"
call "%ROOT%\PREPARE_FOR_RW_PILOT.bat" %PREP_FLAGS%
if errorlevel 1 goto :failed
rem Clear every previous experimental override before selecting one mode.
for %%V in (RT1B RT2 RT2B RT3B RT3C2 RT3C2B RT3D) do set "RW_GPU_%%V_EXPERIMENTAL="
if /I "%MODE%"=="RASTER" goto :raster
set "RW_NVIDIA_STREAMLINE="
set "RW_NVIDIA_DLAA="
set "RW_NVIDIA_DLAA_EXECUTE="
set "RW_GPU_RT3D_EXPERIMENTAL=1"
if /I "%MODE%"=="NATIVE" (
 echo [RUN] RW NATIVE RT [QA 106/107] / without NRD or NRI / native Wry viewport
) else (
 echo [RUN] RT Beauty / NRD RELAX / native Wry viewport
)
 goto :launch
:raster
set "RW_NVIDIA_STREAMLINE=1"
set "RW_NVIDIA_DLAA=1"
set "RW_NVIDIA_DLAA_EXECUTE=1"
set "RW_VS4_AA1_VELOCITY=1"
set "RW_VS4_AA1_JITTER=1"
echo [RUN] Raster Beauty / NVIDIA Streamline / native Wry viewport
:launch
pushd "%ROOT%\bin"
if errorlevel 1 goto :failed
if /I "%MODE%"=="RT" (
 "%ROOT%\bin\RW_KERNEL_MAX.exe" --rw08-native-viewport-review --rw-beauty-progressive
) else if /I "%MODE%"=="NATIVE" (
  "%ROOT%\bin\RW_KERNEL_MAX.exe" --rw08-native-viewport-review --rw-beauty-progressive
) else (
  "%ROOT%\bin\RW_KERNEL_MAX.exe" --rw08-native-viewport-review --rw-beauty-interactive
)
set "EXIT_CODE=%ERRORLEVEL%"
popd
if not "%EXIT_CODE%"=="0" echo [FAIL] STANDALONE_EXE_EXIT=%EXIT_CODE%
if "%PAUSE_ON_EXIT%"=="1" pause
endlocal & exit /b %EXIT_CODE%
:failed
echo [FAIL] STANDALONE_STARTUP_REJECTED
if "%PAUSE_ON_EXIT%"=="1" pause
endlocal & exit /b 1

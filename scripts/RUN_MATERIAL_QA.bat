@echo off
setlocal
cd /d "%~dp0.."
if errorlevel 1 exit /b 1
set "ROOT=%CD%"
set "LOG=%ROOT%\logs\material_perf\NATIVE_QA.log"
if not exist "%ROOT%\logs\material_perf" mkdir "%ROOT%\logs\material_perf"
if not exist "%ROOT%\logs\material_perf" goto :fail
> "%LOG%" echo RW_KERNEL_MAX - III-A1 NATIVE QA - %DATE% %TIME%
if errorlevel 1 goto :fail
call "%ROOT%\scripts\setup_cargo_environment.bat"
if errorlevel 1 goto :fail
where cargo >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
where node >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node -p "require('./SOURCE_IDENTITY.json').build" >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node scripts\verify_source_identity.mjs >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node scripts\verify_pinned_cargo_lock.mjs --phase=material-qa-before >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
cargo -V >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
rustc -Vv >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
echo Running native material correctness tests. Full output: "%LOG%"
set "FAILED=0"
set "RW_MATERIAL_EXECUTION_FIXTURE="
if exist "%ROOT%\logs\material_perf\execution_fixture_path.tmp" del /q "%ROOT%\logs\material_perf\execution_fixture_path.tmp"
node scripts\run_material_native_cargo.mjs qa >> "%LOG%" 2>&1
if errorlevel 1 set "FAILED=1"
if "%FAILED%"=="0" (
  if exist "%ROOT%\logs\material_perf\execution_fixture_path.tmp" set /p RW_MATERIAL_EXECUTION_FIXTURE=<"%ROOT%\logs\material_perf\execution_fixture_path.tmp"
)
if not defined RW_MATERIAL_EXECUTION_FIXTURE set "FAILED=1"
>> "%LOG%" echo [SUITE] A1.5a / A1.5b / MG02R hardware probe
call :hardware_probe >> "%LOG%" 2>&1
if errorlevel 1 set "FAILED=1"
node scripts\verify_source_identity.mjs >> "%LOG%" 2>&1
if errorlevel 1 set "FAILED=1"
node scripts\verify_pinned_cargo_lock.mjs --phase=material-qa-after >> "%LOG%" 2>&1
if errorlevel 1 set "FAILED=1"
if not "%FAILED%"=="0" goto :fail
>> "%LOG%" echo [PASS] All three native correctness suite commands and A1.5a / A1.5b / MG02R hardware probes succeeded
type "%LOG%"
echo [PASS] Native QA completed. Send the full log: "%LOG%"
if /I not "%~1"=="--no-pause" pause
exit /b 0
:fail
if exist "%LOG%" (
  >> "%LOG%" echo [FAIL] Native QA or preflight failed
  type "%LOG%"
)
echo [FAIL] Native QA or preflight failed. Check console and log if present: "%LOG%"
if /I not "%~1"=="--no-pause" pause
exit /b 1

:hardware_probe
rem Same pinned compiler selection and bundle verification as PREPARE.
set "RW_BUILD_DXC_EXE="
set "RW_BUILD_TOOLCHAIN_RECEIPT=%ROOT%\logs\material_perf\rw_build_toolchain.json"
node scripts\rw_build_toolchain.mjs resolve "%RW_BUILD_TOOLCHAIN_RECEIPT%" > "%ROOT%\logs\material_perf\rw_build_dxc.tmp"
if errorlevel 1 exit /b 1
set /p RW_BUILD_DXC_EXE=<"%ROOT%\logs\material_perf\rw_build_dxc.tmp"
del /q "%ROOT%\logs\material_perf\rw_build_dxc.tmp" >nul 2>nul
if not defined RW_BUILD_DXC_EXE exit /b 1
node scripts\rw_build_toolchain.mjs verify
if errorlevel 1 exit /b 1
if defined RW_MATERIAL_EXECUTION_FIXTURE (
  call "%ROOT%\engine\rw_kernel_gpu\backends\d3d12_raster\typed_texture\run_typed_texture_probe.bat" --material-execution "%ROOT%\logs\material_perf\%RW_MATERIAL_EXECUTION_FIXTURE%"
  if errorlevel 1 exit /b 1
) else (
  echo [FAIL] A1.5b fresh Rust fixture missing; run A1.5a synthetic proof only
  call "%ROOT%\engine\rw_kernel_gpu\backends\d3d12_raster\typed_texture\run_typed_texture_probe.bat" --material-execution
  if errorlevel 1 exit /b 1
)
if defined RW_MATERIAL_EXECUTION_FIXTURE (
  call "%ROOT%\engine\rw_kernel_gpu\backends\d3d12_raster\typed_texture\run_typed_texture_probe.bat" --optical-reference "%ROOT%\logs\material_perf\%RW_MATERIAL_EXECUTION_FIXTURE%"
  if errorlevel 1 exit /b 1
) else (
  echo [FAIL] MG02R fresh Rust fixture missing; run standalone arithmetic only
  call "%ROOT%\engine\rw_kernel_gpu\backends\d3d12_raster\typed_texture\run_typed_texture_probe.bat" --optical-reference
  exit /b 1
)
node scripts\rw_build_toolchain.mjs verify
exit /b %errorlevel%

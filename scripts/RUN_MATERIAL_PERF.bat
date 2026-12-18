@echo off
setlocal
cd /d "%~dp0.."
if errorlevel 1 exit /b 1
set "ROOT=%CD%"
set "LOG=%ROOT%\logs\material_perf\A12_CPU_AB.log"
if not exist "%ROOT%\logs\material_perf" mkdir "%ROOT%\logs\material_perf"
if not exist "%ROOT%\logs\material_perf" goto :fail
> "%LOG%" echo RW_KERNEL_MAX - III-A1.2 CPU A/B - %DATE% %TIME%
if errorlevel 1 goto :fail
call "%ROOT%\scripts\setup_cargo_environment.bat"
if errorlevel 1 goto :fail
where cargo >> "%LOG%" 2>&1
if errorlevel 1 goto :missing
where node >> "%LOG%" 2>&1
if errorlevel 1 goto :missing
node -p "require('./SOURCE_IDENTITY.json').build" >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node scripts\verify_source_identity.mjs >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node scripts\verify_pinned_cargo_lock.mjs --phase=material-perf-before >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
cargo -V >> "%LOG%" 2>&1
rustc -Vv >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
echo Running release-profile cold CPU A/B. Full output: "%LOG%"
node scripts\run_material_native_cargo.mjs perf >> "%LOG%" 2>&1
set "RESULT=%ERRORLEVEL%"
node scripts\verify_pinned_cargo_lock.mjs --phase=material-perf-after >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
node scripts\verify_source_identity.mjs >> "%LOG%" 2>&1
if errorlevel 1 goto :fail
if not "%RESULT%"=="0" goto :fail
node -e "const s=require('fs').readFileSync(process.argv[1],'utf8');const rows=s.match(/A12_AB extent=/g);if(!rows||rows.length!==6)process.exit(1)" "%LOG%"
if errorlevel 1 goto :fail
>> "%LOG%" echo [PASS] Six A12_AB rows and successful Cargo test
type "%LOG%"
echo [PASS] Benchmark completed. Send the full log: "%LOG%"
if /I not "%~1"=="--no-pause" pause
exit /b 0
:missing
>> "%LOG%" echo [FAIL] Rust/Cargo and Node.js must be available in PATH.
:fail
if exist "%LOG%" type "%LOG%"
echo [FAIL] Benchmark or preflight failed. Check console and log if present: "%LOG%"
if /I not "%~1"=="--no-pause" pause
exit /b 1

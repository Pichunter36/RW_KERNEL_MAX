@echo off
setlocal
cd /d "%~dp0.."
if errorlevel 1 exit /b 1
set "ROOT=%CD%"
call "%ROOT%\scripts\setup_cargo_environment.bat"
if errorlevel 1 goto :fail
node scripts\run_pcs_native_qa.mjs
if errorlevel 1 goto :fail
echo Native test log: "%ROOT%\logs\pcs_native\NATIVE_QA.log"
if /I not "%~1"=="--no-pause" pause
exit /b 0
:fail
echo Native PCS QA not completed. See "%ROOT%\logs\pcs_native\NATIVE_QA.log"
if /I not "%~1"=="--no-pause" pause
exit /b 1

@echo off
rem Shared R4 build environment for both Windows entrypoints.
rem Must be CALLed after cd /d "%~dp0" in the project-root BAT.
rem Respect a user-supplied target directory; avoid syncing compiler caches.
set "CARGO_TERM_COLOR=never"
set "CARGO_TERM_PROGRESS_WHEN=never"
if not defined CARGO_TARGET_DIR (
  if defined LOCALAPPDATA (
    set "CARGO_TARGET_DIR=%LOCALAPPDATA%\RW_KERNEL_MAX\cargo-target"
  ) else (
    set "CARGO_TARGET_DIR=%ROOT%\src-tauri\target"
  )
)
for %%I in ("%CARGO_TARGET_DIR%") do set "CARGO_TARGET_DIR=%%~fI"
exit /b 0

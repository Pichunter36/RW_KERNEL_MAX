@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem RC83 RT3C2B -- REAL optional NRD 4.18 + NRI v191 GPU dispatch.
rem Single raster session/device/queue/list/fence. No editor or system install.
set "ROOT=%~dp0..\d3d12_raster"
set "OUT=%~dp0build\rt3d"
set "NV=%RW_NVIDIA_DIR%"
set "ERR=1"
if not defined NV (echo [FAIL] RC83_RT3D_NVIDIA_DIR_UNSET & exit /b 2)
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 (echo [FAIL] RC83_RT3D_OUTPUT_DIR & exit /b 2)
where cl.exe >nul 2>nul
if errorlevel 1 (echo [FAIL] RC83_RT3D_MSVC_X64_REQUIRED & exit /b 3)
if not defined RW_BUILD_DXC_EXE (
 where dxc.exe >nul 2>nul
 if errorlevel 1 (echo [FAIL] RC83_RT3D_DXC_REQUIRED & exit /b 3)
)
set "RW_NRD_SHADER_DIR=%NV%\SDK\NRD-v4.18.0\Shaders"
set "NRD_INCLUDE=%NV%\SDK\NRD-v4.18.0\Include"
set "NRD_INTEGRATION=%NV%\SDK\NRD-v4.18.0\Integration"
set "NRI_INCLUDE=%NV%\SDK\NRI-v191\Include"
if not exist "%RW_NRD_SHADER_DIR%\NRD.hlsli" (echo [FAIL] RC83_RT3D_VENDOR_SHADER_MISSING & exit /b 4)
if not exist "%NRD_INTEGRATION%\NRDIntegration.hpp" (echo [FAIL] RC83_RT3D_NRD_INTEGRATION_MISSING & exit /b 4)
if not exist "%NRI_INCLUDE%\Extensions\NRIWrapperD3D12.h" (echo [FAIL] RC83_RT3D_NRI_WRAPPER_MISSING & exit /b 4)
if not defined RW_NRD_VENDOR_BIN set "RW_NRD_VENDOR_BIN=%LOCALAPPDATA%\RW_KERNEL_GPU\RC88_S20E10_RELAX_GUARDED_E4\bin"
set "VENDOR=%RW_NRD_VENDOR_BIN%"
set "AGILITY_CACHE=%VENDOR%\..\cmake-build\CMakeCache.txt"
if not exist "%AGILITY_CACHE%" (echo [FAIL] RC83_RT3D_AGILITY_CMAKE_CACHE_MISSING & exit /b 4)
findstr /L /C:"NRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=ON" "%AGILITY_CACHE%" >nul
if errorlevel 1 (echo [FAIL] RC83_RT3D_AGILITY_CMAKE_CACHE_INVALID & exit /b 4)
findstr /L /C:"NRD_NORMAL_ENCODING:STRING=4" "%AGILITY_CACHE%" >nul
if errorlevel 1 (echo [FAIL] RW_S19D_NRD_NORMAL_ENCODING_CACHE_INVALID & exit /b 4)
findstr /L /C:"NRD_ROUGHNESS_ENCODING:STRING=1" "%AGILITY_CACHE%" >nul
if errorlevel 1 (echo [FAIL] RW_S19D_NRD_ROUGHNESS_ENCODING_CACHE_INVALID & exit /b 4)
if not exist "%VENDOR%\rc83_rt3c1_vendor_build.json" (echo [FAIL] RC83_RT3D_AGILITY_RECEIPT_MISSING & exit /b 4)
powershell.exe -NoProfile -NonInteractive -Command "$r=Get-Content -LiteralPath '%VENDOR%\rc83_rt3c1_vendor_build.json' -Raw | ConvertFrom-Json; if($r.agilityMode -ne 'DEFAULT' -or $r.normalEncoding -ne 4 -or $r.roughnessEncoding -ne 1){exit 1}"
if errorlevel 1 (echo [FAIL] RC83_RT3D_AGILITY_RECEIPT_INVALID & exit /b 4)
if not exist "%OUT%\D3D12\D3D12Core.dll" (echo [FAIL] RC83_RT3D_APPLOCAL_CORE_MISSING & exit /b 4)
if not exist "%OUT%\rt3c2b_agility_version.h" (echo [FAIL] RC83_RT3D_APPLOCAL_VERSION_MISSING & exit /b 4)
echo [PASS] RC83_RT3D_NRI_AGILITY_VENDOR_CACHE_VERIFIED
if not exist "%VENDOR%" (echo [FAIL] RC83_RT3D_VENDOR_BIN_MISSING & exit /b 4)
rem VS/CMake normally places import libraries in bin\Release (not bin root).
rem Crucial: FOR /R with a LITERAL filename enumerates candidate paths even
rem when the file is ABSENT. An unchecked assignment used to pass a bogus
rem \bin\NRD.lib to LINK and produced LNK1181 despite a valid RT3C1 build.
set "NRD_DLL="
set "NRD_LIB="
set "NRI_DLL="
set "NRI_LIB="
rem Prefer the pinned Win64 Release outputs, then the flat CMake output.
if exist "%VENDOR%\Release\NRD.dll" set "NRD_DLL=%VENDOR%\Release\NRD.dll"
if exist "%VENDOR%\Release\NRD.lib" set "NRD_LIB=%VENDOR%\Release\NRD.lib"
if exist "%VENDOR%\Release\NRI.dll" set "NRI_DLL=%VENDOR%\Release\NRI.dll"
if exist "%VENDOR%\Release\NRI.lib" set "NRI_LIB=%VENDOR%\Release\NRI.lib"
if not defined NRD_DLL if exist "%VENDOR%\NRD.dll" set "NRD_DLL=%VENDOR%\NRD.dll"
if not defined NRD_LIB if exist "%VENDOR%\NRD.lib" set "NRD_LIB=%VENDOR%\NRD.lib"
if not defined NRI_DLL if exist "%VENDOR%\NRI.dll" set "NRI_DLL=%VENDOR%\NRI.dll"
if not defined NRI_LIB if exist "%VENDOR%\NRI.lib" set "NRI_LIB=%VENDOR%\NRI.lib"
rem Support alternate vendor Release layouts. NEVER trust the path returned
rem by FOR /R until IF EXIST verifies that the underlying file is real.
for /r "%VENDOR%" %%F in (NRD.dll) do if not defined NRD_DLL if exist "%%~fF" set "NRD_DLL=%%~fF"
for /r "%VENDOR%" %%F in (NRD.lib) do if not defined NRD_LIB if exist "%%~fF" set "NRD_LIB=%%~fF"
for /r "%VENDOR%" %%F in (NRI.dll) do if not defined NRI_DLL if exist "%%~fF" set "NRI_DLL=%%~fF"
for /r "%VENDOR%" %%F in (NRI.lib) do if not defined NRI_LIB if exist "%%~fF" set "NRI_LIB=%%~fF"
rem Validate the actual selected paths before invoking CL/LINK.
if not defined NRD_DLL (echo [FAIL] RC83_RT3D_NRD_DLL_MISSING & exit /b 4)
if not defined NRD_LIB (echo [FAIL] RC83_RT3D_NRD_LIB_MISSING & exit /b 4)
if not defined NRI_DLL (echo [FAIL] RC83_RT3D_NRI_DLL_MISSING & exit /b 4)
if not defined NRI_LIB (echo [FAIL] RC83_RT3D_NRI_LIB_MISSING & exit /b 4)
if not exist "%NRD_DLL%" (echo [FAIL] RC83_RT3D_NRD_DLL_PATH_NOT_FOUND & exit /b 4)
if not exist "%NRD_LIB%" (echo [FAIL] RC83_RT3D_NRD_LIB_PATH_NOT_FOUND & exit /b 4)
if not exist "%NRI_DLL%" (echo [FAIL] RC83_RT3D_NRI_DLL_PATH_NOT_FOUND & exit /b 4)
if not exist "%NRI_LIB%" (echo [FAIL] RC83_RT3D_NRI_LIB_PATH_NOT_FOUND & exit /b 4)
echo [PASS] RC83_RT3D_VENDOR_LINK_INPUTS_EXIST; nrd=4.18.0; nri=191
echo [INFO] RC83_RT3D_NRD_IMPORT_LIB: "%NRD_LIB%"
echo [INFO] RC83_RT3D_NRI_IMPORT_LIB: "%NRI_LIB%"
pushd "%OUT%"
if errorlevel 1 (echo [FAIL] RC83_RT3D_OUTPUT_CHDIR & exit /b 2)
set "RW_GPU_RT3C2B_EXPERIMENTAL_BUILD=1"
set "RW_GPU_RT3D_EXPERIMENTAL=1"
if /I "%RW_BUILD_MODE%"=="dev" goto :bpo_dev_native_build
cl /nologo /std:c++17 /EHsc /W4 /WX /Fo:"%OUT%\rt3d_contract.obj" "%~dp0tests\rt3c2b_private_contract_portable.cpp" /Fe:"%OUT%\rt3d_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT3D_CONTRACT_BUILD & set "ERR=5" & goto :fail)
"%OUT%\rt3d_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT3D_CONTRACT_TEST & set "ERR=5" & goto :fail)
rem HF1: the V1 result diagnostic is 128 bytes. Validate complete
rem temporal GPU receipt in MSVC before building/running DXR hardware tests.
cl /nologo /std:c++17 /EHsc /W4 /WX /Fo:"%OUT%\rt4a_receipt_contract.obj" "%ROOT%\tests\rt4a_diagnostic_receipt_portable.cpp" /Fe:"%OUT%\rt4a_receipt_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT4A_RECEIPT_CONTRACT_BUILD & set "ERR=5" & goto :fail)
"%OUT%\rt4a_receipt_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT4A_RECEIPT_CONTRACT_TEST & set "ERR=5" & goto :fail)
cl /nologo /std:c++17 /EHsc /W4 /WX /Fo:"%OUT%\rt3d_temporal_contract.obj" "%~dp0tests\rt3d_temporal_contract_portable.cpp" /Fe:"%OUT%\rt3d_temporal_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT3D_TEMPORAL_POLICY_BUILD & set "ERR=5" & goto :fail)
"%OUT%\rt3d_temporal_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT3D_TEMPORAL_POLICY_TEST & set "ERR=5" & goto :fail)
cl /nologo /std:c++17 /EHsc /W4 /WX /Fo:"%OUT%\rt3d_quality_contract.obj" "%~dp0tests\rt3d_quality_contract_portable.cpp" /Fe:"%OUT%\rt3d_quality_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT3D_QA_METRICS_BUILD & set "ERR=5" & goto :fail)
"%OUT%\rt3d_quality_contract.exe"
if errorlevel 1 (echo [FAIL] RC83_RT3D_QA_METRICS_TEST & set "ERR=5" & goto :fail)
rem RT_INTERACTIVE_0A: portable profile policy is compiled on the actual MSVC toolchain.
rem No GPU session, additional UI or vendor SDK memory allocation.
cl /nologo /std:c++17 /EHsc /W4 /WX /Fo:"%OUT%\rt_interactive_policy.obj" "%~dp0tests\rt_interactive_policy_portable.cpp" /Fe:"%OUT%\rt_interactive_policy.exe"
if errorlevel 1 (echo [FAIL] RW_RT_INTERACTIVE_POLICY_MSVC_BUILD & set "ERR=5" & goto :fail)
"%OUT%\rt_interactive_policy.exe"
if errorlevel 1 (echo [FAIL] RW_RT_INTERACTIVE_POLICY_MSVC_TEST & set "ERR=5" & goto :fail)
rem INT-2 S20F89: portable candidate QA mapping and production isolation test.
cl /nologo /std:c++17 /EHsc /W4 /WX /Fo:"%OUT%\rt_int2_adaptive_primary.obj" "%~dp0tests\rt_int2_adaptive_primary_portable.cpp" /Fe:"%OUT%\rt_int2_adaptive_primary.exe"
if errorlevel 1 (echo [FAIL] RW_INT2_ADAPTIVE_POLICY_MSVC_BUILD & set "ERR=5" & goto :fail)
"%OUT%\rt_int2_adaptive_primary.exe"
if errorlevel 1 (echo [FAIL] RW_INT2_ADAPTIVE_POLICY_MSVC_TEST & set "ERR=5" & goto :fail)
:bpo_dev_native_build
echo [INFO] Building shared raster provider with private DXR+NRD compositor...
rem Prefer exact-content same-session common targets from BASE_RELEASE.
rem Any mismatch forces the ORIGINAL full common raster build; never reuse blindly.
set "RW_BPO_SKIP_COMMON=0"
if defined RW_BPO_SESSION (
 node "%~dp0..\..\..\..\scripts\bpo_common_handoff.mjs" reuse "%~dp0..\..\..\..\logs\release_native" "%OUT%"
 if errorlevel 1 (
  echo [WARN] BPO_COMMON_REUSE_UNAVAILABLE; full raster rebuild selected
 ) else (
  set "RW_BPO_SKIP_COMMON=1"
 )
)
call "%ROOT%\build_raster.bat" "%OUT%"
if errorlevel 1 (echo [FAIL] RC83_RT3D_SHARED_RASTER_BUILD & set "ERR=6" & goto :fail)
echo [INFO] Building separately linked NVIDIA NRD/NRI bridge...
rem Vendor Integration.hpp is an SDK implementation; do not copy vendor source.
cl /nologo /std:c++17 /EHsc /O2 /W3 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /LD /I"%NRD_INCLUDE%" /I"%NRD_INTEGRATION%" /I"%NRI_INCLUDE%" /Fo:"%OUT%\rt3d_bridge.obj" /Fe:"%OUT%\rw_rt3c2b_nrd_bridge.dll" "%~dp0rt3c2b_nrd_bridge.cpp" "%NRD_LIB%" "%NRI_LIB%" d3d12.lib
if errorlevel 1 (echo [FAIL] RC83_RT3D_NRD_BRIDGE_BUILD & set "ERR=7" & goto :fail)
copy /Y "%NRD_DLL%" "%OUT%\NRD.dll" >nul
if errorlevel 1 (echo [FAIL] RC83_RT3D_NRD_DLL_COPY & set "ERR=7" & goto :fail)
copy /Y "%NRI_DLL%" "%OUT%\NRI.dll" >nul
if errorlevel 1 (echo [FAIL] RC83_RT3D_NRI_DLL_COPY & set "ERR=7" & goto :fail)
if /I "%RW_BUILD_MODE%"=="dev" (
 echo [DEV] RT native binaries built; GPU smoke and portable contract executables reserved for --release
 echo [DEV] GPU acceptance NOT_RUN; source validation and asset hashes remain required
 popd
 endlocal & exit /b 0
)
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE /I"%OUT%" /Fo:"%OUT%\rt3d_smoke.obj" "%~dp0rt3d_smoke.cpp" "%OUT%\rw_kernel_gpu_raster.lib" /Fe:"%OUT%\rt3d_smoke.exe" /link d3d12.lib
if errorlevel 1 (echo [FAIL] RC83_RT3D_SMOKE_BUILD & set "ERR=8" & goto :fail)
rem NRI/NRD Integration::DenoiseD3D12 returns void. Its caller can report
rem success after a failed PipelineLayout/RootSignature serialization. Never
rem trust the sample counter or PPM existence alone as NVIDIA GPU acceptance.
rem Capture BOTH stdout and stderr and reject vendor errors, including the
rem exact PipelineLayoutD3D12 HRESULT seen on the Windows RTX 4090 host.
set "PROOF_LOG=%OUT%\rt3d_vendor_gpu_proof.log"
if exist "%OUT%\rt3d_static_frame.ppm" del /q "%OUT%\rt3d_static_frame.ppm" >nul 2>nul
if exist "%OUT%\rt3d_static_frame.ppm" (echo [FAIL] RC83_RT3D_STALE_PPM_CANNOT_DELETE & set "ERR=10" & goto :fail)
node "%~dp0..\..\..\..\scripts\bpo_run_logged.mjs" exe "%OUT%\rt3d_smoke.exe" "%PROOF_LOG%" "%OUT%" "%OUT%"
set "GPU_PROOF_EXIT=%ERRORLEVEL%"
if not "%GPU_PROOF_EXIT%"=="0" (
 echo [FAIL] RC83_RT3D_GPU_RELAX_PROOF exit=%GPU_PROOF_EXIT%
 if "%GPU_PROOF_EXIT%"=="-2147483645" echo [INFO] RC83_RT3D_VENDOR_DEBUG_BREAKPOINT_0x80000003; not a successful dispatch
 set "ERR=9"
 goto :fail
)
rem NRI logger errors have e.g. "ERROR (PipelineLayoutD3D12.hpp:301)";
rem do not treat optional CheckFeatureSupport WARNING as fatal by itself.
findstr /I /L /C:"ERROR (" /C:"FATAL (" /C:"D3D12 ERROR:" /C:"[FAIL]" "%PROOF_LOG%" >nul
if not errorlevel 1 (
 echo [FAIL] RC83_RT3D_NRI_GPU_PIPELINE_ERROR; vendor log contains ERROR/FATAL
 echo [INFO] Inspect: "%PROOF_LOG%"
 set "ERR=10"
 goto :fail
)
findstr /L /C:"[INFO] RC83_RT3D_NATIVE_CANDIDATE; vendorLogGate=PENDING" "%PROOF_LOG%" >nul
if errorlevel 1 (echo [FAIL] RC83_RT3D_NATIVE_CANDIDATE_MISSING & set "ERR=10" & goto :fail)
if not exist "%OUT%\rt3d_static_frame.ppm" (echo [FAIL] RC83_RT3D_PPM_MISSING & set "ERR=10" & goto :fail)
for %%F in ("%OUT%\rt3d_static_frame.ppm") do if %%~zF LSS 1024 (echo [FAIL] RC83_RT3D_PPM_TOO_SMALL & set "ERR=10" & goto :fail)
if not exist "%OUT%\rt3d_quality.csv" (echo [FAIL] RC83_RT3D_QUALITY_REPORT_MISSING & set "ERR=10" & goto :fail)
for %%F in ("%OUT%\rt3d_quality.csv") do if %%~zF LSS 256 (echo [FAIL] RC83_RT3D_QUALITY_REPORT_TOO_SMALL & set "ERR=10" & goto :fail)
findstr /L /C:"[PASS] RC83_RT3D_8_FRAME_TEMPORAL_REPROJECTION_QA" "%PROOF_LOG%" >nul
if errorlevel 1 (echo [FAIL] RC83_RT3D_TEMPORAL_QA_ACCEPTANCE_MISSING & set "ERR=10" & goto :fail)
echo [PASS] RC83_RT3D_VENDOR_LOG_CLEAN
 echo [PASS] RC83_RT3D_REAL_NRD_RELAX_TEMPORAL_PROOF
 echo [PASS] RC83_RT3D_OFFLINE_NRD_RELAX_GPU_PROOF
echo [INFO] Image: "%OUT%\rt3d_static_frame.ppm"
popd
endlocal & exit /b 0
:fail
rem An HRESULT alone cannot identify which NRI descriptor table is invalid.
rem If serializer failed, preserve a READ-ONLY source extract from pinned NRI.
rem No SDK patch, rebuild, download or second device is performed here.
if exist "%OUT%\rt3d_vendor_gpu_proof.log" (
 findstr /I /L /C:"SerializeVersionedRootSignature" "%OUT%\rt3d_vendor_gpu_proof.log" >nul
 if not errorlevel 1 (
  if exist "%OUT%\nri_v191_serializer_context.txt" del /q "%OUT%\nri_v191_serializer_context.txt" >nul 2>nul
  powershell.exe -NoLogo -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "%~dp0..\..\..\..\scripts\diagnose_nri_root_signature.ps1" -NvidiaDir "%NV%" -OutputFile "%OUT%\nri_v191_serializer_context.txt"
  if not exist "%OUT%\nri_v191_serializer_context.txt" echo [WARN] RC83_RT3D_NRI_CONTEXT_FILE_MISSING; check PowerShell error above
 )
)
popd
endlocal & exit /b %ERR%

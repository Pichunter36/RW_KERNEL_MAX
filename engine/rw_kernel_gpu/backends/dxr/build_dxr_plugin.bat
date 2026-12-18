@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Independent RW_KERNEL_GPU module. The calling host chooses output folder.
rem The root launcher discovers MSVC and installs this DLL beside the EXE.
where cl >nul 2>nul
if errorlevel 1 (
 echo [ERROR] RW_GPU_MSVC_CL_NOT_FOUND. Run BUILD_RW_KERNEL_GPU_DXR.bat from project root.
 exit /b 2
)
where link >nul 2>nul
if errorlevel 1 (
 echo [ERROR] RW_GPU_MSVC_LINK_NOT_FOUND. Windows x64 MSVC environment is required.
 exit /b 2
)
set "ROOT=%~dp0"
if "%~1"=="" (set "OUT=%ROOT%build") else (set "OUT=%~1")
if not exist "%OUT%" mkdir "%OUT%"
if errorlevel 1 exit /b 2
pushd "%OUT%"
if errorlevel 1 exit /b 2
rem DXC is required for Shader Model 6.3 DXR libraries.
set "DXC_EXE="
where dxc.exe >nul 2>nul
if not errorlevel 1 set "DXC_EXE=dxc.exe"
if defined RW_BUILD_DXC_EXE set "DXC_EXE=%RW_BUILD_DXC_EXE%"
if not defined DXC_EXE if exist "%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe" set "DXC_EXE=%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe"
if not defined DXC_EXE (
 echo [ERROR] RW_GPU_DXC_NOT_FOUND. Install Windows SDK with DirectX Shader Compiler dxc.exe.
 echo [HINT] Add the Windows SDK x64 bin directory containing dxc.exe to PATH.
 exit /b 5
)
rem Required native ABI/readback contracts are part of compact release, not optional QA.
rem Resolve from project root rather than the current (isolated build) directory.
for %%F in (rw_dxr_readback_layout_portable.cpp rw_gpu_composition_abi_portable.cpp) do (
 if not exist "%ROOT%..\..\..\..\tests\native\%%F" (
  echo [ERROR] RW_GPU_DXR_REQUIRED_NATIVE_CONTRACT_MISSING: %%F
  popd
  exit /b 8
 )
)
echo [INFO] Compiling DXR shader library [lib_6_3]...
"%DXC_EXE%" -T lib_6_3 -Fo "%OUT%\rw_kernel_gpu_dxr_first_frame.dxil" "%ROOT%dxr_first_frame.hlsl"
if errorlevel 1 (
 echo [ERROR] RW_GPU_DXR_DXIL_BUILD_FAILED
 exit /b 6
)
if not exist "%OUT%\rw_kernel_gpu_dxr_first_frame.dxil" exit /b 6

rem RC83-RT1A: explicitly opt-in experimental DXR path-tracing shader.
rem Never downloaded, never enabled in the normal S4D/RC82 release path.
if "%RW_GPU_RT1_EXPERIMENTAL_BUILD%"=="1" (
 echo [INFO] RC83_RT1A compiling experimental path-tracing DXIL...
 "%DXC_EXE%" -I "%ROOT%." -I "%ROOT%..\rt_beauty\." -T lib_6_3 -Fo "%OUT%\rw_kernel_gpu_rt_beauty_rt1.dxil" "%ROOT%..\rt_beauty\rt1_pathtrace.hlsl"
 if errorlevel 1 (
  echo [ERROR] RC83_RT1A_DXIL_BUILD_FAILED
  popd
  exit /b 9
 )
 if not exist "%OUT%\rw_kernel_gpu_rt_beauty_rt1.dxil" (
  echo [ERROR] RC83_RT1A_DXIL_MISSING
  popd
  exit /b 9
 )
)

rem RC8: portable C++ footprint acceptance. A failed test blocks a broken DLL.
echo [PRECHECK] D3D12 readback footprint layout (aligned and unaligned rows)...
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%ROOT%..\..\..\..\tests\native\rw_dxr_readback_layout_portable.cpp" /Fe:"%OUT%\rw_dxr_readback_layout_test.exe"
if errorlevel 1 (
 echo [ERROR] RW_GPU_DXR_READBACK_LAYOUT_TEST_FAILED: compilation
 popd
 exit /b 8
)
"%OUT%\rw_dxr_readback_layout_test.exe"
if errorlevel 1 (
 echo [ERROR] RW_GPU_DXR_READBACK_LAYOUT_TEST_FAILED: run
 popd
 exit /b 8
)
echo [PASS] D3D12 readback layout regression
rem R7-RC10: standalone C ABI layout is checked before GPU DLL compile.
echo [PRECHECK] D3D12 composition v3 fixed-width POD ABI...
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%ROOT%..\..\..\..\tests\native\rw_gpu_composition_abi_portable.cpp" /Fe:"%OUT%\rw_gpu_composition_abi_test.exe"
if errorlevel 1 (
 echo [ERROR] RW_GPU_COMPOSITION_ABI_TEST_FAILED: compilation
 popd
 exit /b 8
)
"%OUT%\rw_gpu_composition_abi_test.exe"
if errorlevel 1 (
 echo [ERROR] RW_GPU_COMPOSITION_ABI_TEST_FAILED: run
 popd
 exit /b 8
)
echo [PASS] D3D12 composition ABI layout
echo [INFO] Compiling DXR probe, BLAS/TLAS and first-frame backend with MSVC...
cl /nologo /std:c++17 /EHsc /O2 /W4 /LD /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE "%ROOT%dxr_probe.cpp" "%ROOT%dxr_scene_build.cpp" "%ROOT%dxr_first_frame.cpp" "%ROOT%dxr_beauty_resources.cpp" "%ROOT%dxr_composition_presenter.cpp" /Fe:"%OUT%\rw_kernel_gpu_dxr.dll" /link d3d12.lib dxgi.lib dcomp.lib user32.lib
set "BUILD_RESULT=%errorlevel%"
popd
if not "%BUILD_RESULT%"=="0" (
 echo [ERROR] RW_GPU_DXR_MSVC_BUILD_FAILED [code=%BUILD_RESULT%]
 exit /b %BUILD_RESULT%
)
if not exist "%OUT%\rw_kernel_gpu_dxr.dll" (
 echo [ERROR] RW_GPU_DXR_OUTPUT_MISSING: %OUT%\rw_kernel_gpu_dxr.dll
 exit /b 3
)
if not exist "%ROOT%assets\studio_ibl.rwib" (
 echo [ERROR] RW_GPU_DXR_STUDIO_HDR_SOURCE_MISSING
 exit /b 7
)
copy /Y "%ROOT%assets\studio_ibl.rwib" "%OUT%\rw_kernel_gpu_dxr_studio_ibl.rwib" >nul
if errorlevel 1 (
 echo [ERROR] RW_GPU_DXR_STUDIO_HDR_COPY_FAILED
 exit /b 7
)
echo [PASS] DXR Studio HDR resource: %OUT%\rw_kernel_gpu_dxr_studio_ibl.rwib
echo [PASS] DXR module compiled: %OUT%\rw_kernel_gpu_dxr.dll
echo [PASS] DXR shader library compiled: %OUT%\rw_kernel_gpu_dxr_first_frame.dxil
endlocal & exit /b 0

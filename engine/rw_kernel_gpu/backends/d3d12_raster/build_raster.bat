@echo off

setlocal EnableExtensions DisableDelayedExpansion

rem Real hardware Windows-only D3D12 module; never silently substitute a mock.

where cl >nul 2>nul

if errorlevel 1 (echo [FAIL] RW08_I2_MSVC_NOT_FOUND & exit /b 2)

where link >nul 2>nul

if errorlevel 1 (echo [FAIL] RW08_I2_LINK_NOT_FOUND & exit /b 2)

set "DXC_EXE="

where dxc.exe >nul 2>nul

if not errorlevel 1 set "DXC_EXE=dxc.exe"

if defined RW_BUILD_DXC_EXE set "DXC_EXE=%RW_BUILD_DXC_EXE%"
if not defined DXC_EXE if exist "%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe" set "DXC_EXE=%WindowsSdkDir%bin\%WindowsSDKVersion%x64\dxc.exe"

if not defined DXC_EXE (echo [FAIL] RW08_I2_DXC_NOT_FOUND & exit /b 3)

set "SRC=%~dp0"

if "%~1"=="" (set "OUT=%SRC%build") else (set "OUT=%~1")

if not exist "%OUT%" mkdir "%OUT%"

if errorlevel 1 exit /b 4

pushd "%OUT%"

if errorlevel 1 exit /b 4

rem %~dp0 ends in a backslash. Quoting it directly as -I "%SRC%" can

rem escape the closing quote in Windows argv parsing. A trailing dot is a

rem legal directory component and guarantees a safe DXC include argument.

set "DXC_INCLUDE=%SRC%."

set "DXC_STEP=NOT_STARTED"

echo [INFO] RW08_I2_DXC_EXE=%DXC_EXE%

echo [INFO] RW08_I2_DXC_INCLUDE=%DXC_INCLUDE%

if not exist "%SRC%rw_raster_studio_rig.h" (

 echo [FAIL] RW08_I2_STUDIO_RIG_HEADER_MISSING=%SRC%rw_raster_studio_rig.h

 goto :shader_failed

)

rem BPO S20F66: always validate shared source before RT overlay.
if "%RW_BPO_SKIP_COMMON%"=="1" (
 echo [BPO] COMMON_RASTER_REUSED; skipping 45 DXC and 3 C++ targets
 goto :bpo_rt_shader_begin
)
rem Bounded parallel DXC uses the existing exact 45 commands as source of truth.
rem Set RW_BPO_DISABLE_DXC_POOL=1 to use the original serial path.
if not "%RW_BPO_DISABLE_DXC_POOL%"=="1" (
 node "%SRC%..\..\..\..\scripts\bpo_dxc_pool.mjs" "%~f0" "%OUT%"
 if errorlevel 1 goto :shader_failed
 goto :bpo_rt_shader_begin
)
set "DXC_STEP=VSMain"

echo [DXC] VSMain -^> rw_raster_vs.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T vs_6_0 -E VSMain -Fo "%OUT%\rw_raster_vs.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSSolid"

echo [DXC] PSSolid -^> rw_raster_solid.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSSolid -Fo "%OUT%\rw_raster_solid.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSWire"

echo [DXC] PSWire -^> rw_raster_wire.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSWire -Fo "%OUT%\rw_raster_wire.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSDepth"

echo [DXC] PSDepth -^> rw_raster_depth.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSDepth -Fo "%OUT%\rw_raster_depth.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSXRay"

echo [DXC] PSXRay -^> rw_raster_xray.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSXRay -Fo "%OUT%\rw_raster_xray.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSGhost"

echo [DXC] PSGhost -^> rw_raster_ghost.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSGhost -Fo "%OUT%\rw_raster_ghost.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSClay"

echo [DXC] PSClay -^> rw_raster_clay.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSClay -Fo "%OUT%\rw_raster_clay.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeauty"

echo [DXC] PSBeauty -^> rw_raster_beauty.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSBeauty -Fo "%OUT%\rw_raster_beauty.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDR"

echo [DXC] PSBeautyHDR -^> rw_raster_beauty_hdr.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_beauty_hdr.dxil" goto :shader_failed

rem HF2 opt-in shader isolation. Default rw_raster_beauty_hdr.dxil is unchanged.

set "DXC_STEP=PSBeautyHDRDiagConstant"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=1 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_constant.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagDiffuse"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=2 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_diffuse.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagSpecular"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=3 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_specular.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagFinite"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=4 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_finite.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

rem HF2-B: preserve Fresnel and normal interpolation; isolate RWIB mip footprint.

set "DXC_STEP=PSBeautyHDRDiagSpecConst"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=5 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_spec_const.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagMip4"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=6 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_mip4.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagMip8"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=7 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_mip8.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

rem HF2-C: isolate Schlick angular term and pixel-frequency interpolation.

set "DXC_STEP=PSBeautyHDRDiagF0Const"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=8 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_f0_const.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagFixedNV"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=9 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_fixed_nv.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagFacingMap"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=10 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_facing_map.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

rem CENTROID and SAMPLE4: same SPEC_CONST lighting, different PS interpolation.

set "DXC_STEP=PSBeautyHDRDiagCentroid"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=5 -T ps_6_0 -E PSBeautyHDRCentroid -Fo "%OUT%\rw_raster_beauty_hdr_diag_centroid.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagSample4"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=5 -T ps_6_0 -E PSBeautyHDRSample -Fo "%OUT%\rw_raster_beauty_hdr_diag_sample4.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

rem HF2-D: angle-only hemisphere and geometric-angle diagnostics; face class

rem uses SV_IsFrontFace to separate raster facing from shading normal direction.

set "DXC_STEP=PSBeautyHDRDiagAbsNV"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=13 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_abs_nv.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagGeoNV"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=14 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_geo_nv.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRDiagFaceClass"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=15 -T ps_6_0 -E PSBeautyHDRFaceClass -Fo "%OUT%\rw_raster_beauty_hdr_diag_face_class.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

rem HF2-E: preserve pre-fix signed Fresnel with the full original HDRI

rem pipeline for explicit Windows A/B; default beauty shader was reverted in HF2-F.

set "DXC_STEP=PSBeautyHDRDiagLegacyNV"

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_HDRI_DIAG_VARIANT=16 -T ps_6_0 -E PSBeautyHDR -Fo "%OUT%\rw_raster_beauty_hdr_diag_legacy_nv.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSBeautyHDRFaceProbe"

echo [DXC] PSBeautyHDRFaceProbe -^> rw_raster_beauty_hdr_diag_face_probe.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -T ps_6_0 -E PSBeautyHDRFaceProbe -Fo "%OUT%\rw_raster_beauty_hdr_diag_face_probe.dxil" "%SRC%raster.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_beauty_hdr_diag_face_probe.dxil" goto :shader_failed

rem RC60 VS4-AA1C: independent GPU velocity shader, 1x R16G16_FLOAT only.

set "DXC_STEP=VSVelocity"

echo [DXC] VSVelocity -^> rw_raster_velocity_vs.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T vs_6_0 -E VSVelocity -Fo "%OUT%\rw_raster_velocity_vs.dxil" "%SRC%raster_velocity.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_velocity_vs.dxil" goto :shader_failed

set "DXC_STEP=PSVelocity"

echo [DXC] PSVelocity -^> rw_raster_velocity_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSVelocity -Fo "%OUT%\rw_raster_velocity_ps.dxil" "%SRC%raster_velocity.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_velocity_ps.dxil" goto :shader_failed

rem RC62: native sample-frequency 4x velocity + nearest-covered-depth resolve.

set "DXC_STEP=PSVelocityMSAA"

echo [DXC] PSVelocityMSAA -^> rw_raster_velocity_msaa_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSVelocityMSAA -Fo "%OUT%\rw_raster_velocity_msaa_ps.dxil" "%SRC%raster_velocity.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_velocity_msaa_ps.dxil" goto :shader_failed

set "DXC_STEP=PSResolveVelocity4"

echo [DXC] PSResolveVelocity4 -^> rw_raster_velocity_resolve_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSResolveVelocity4 -Fo "%OUT%\rw_raster_velocity_resolve_ps.dxil" "%SRC%raster_velocity_resolve.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_velocity_resolve_ps.dxil" goto :shader_failed

set "DXC_STEP=VSPost"

echo [DXC] VSPost -^> rw_raster_post_vs.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T vs_6_0 -E VSPost -Fo "%OUT%\rw_raster_post_vs.dxil" "%SRC%raster_post.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_post_vs.dxil" goto :shader_failed

rem RC64: opt-in non-publishing HDR reprojection probe.

set "DXC_STEP=PSReproject"

echo [DXC] PSReproject -^> rw_raster_temporal_reproject_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSReproject -Fo "%OUT%\rw_raster_temporal_reproject_ps.dxil" "%SRC%raster_temporal_reproject.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_temporal_reproject_ps.dxil" goto :shader_failed

rem RC65: experimental HDR temporal color reconstruction (separate PSO).

set "DXC_STEP=PSReconstruct"

echo [DXC] PSReconstruct -^> rw_raster_temporal_reconstruct_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSReconstruct -Fo "%OUT%\rw_raster_temporal_reconstruct_ps.dxil" "%SRC%raster_temporal_reconstruct.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_temporal_reconstruct_ps.dxil" goto :shader_failed

rem RC66 separate opt-in stabilization shader; RC65 source untouched.

set "DXC_STEP=PSReconstructStable"

echo [DXC] PSReconstructStable -^> rw_raster_temporal_reconstruct_stable_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSReconstruct -Fo "%OUT%\rw_raster_temporal_reconstruct_stable_ps.dxil" "%SRC%raster_temporal_reconstruct_stable.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_temporal_reconstruct_stable_ps.dxil" goto :shader_failed

set "DXC_STEP=PSPost"

echo [DXC] PSPost -^> rw_raster_post_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSPost -Fo "%OUT%\rw_raster_post_ps.dxil" "%SRC%raster_post.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_post_ps.dxil" goto :shader_failed

set "DXC_STEP=PSPostDXR"

echo [DXC] PSPostDXR -^> rw_raster_post_dxr_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_POST_DXR=1 -T ps_6_5 -E PSPostDXR -Fo "%OUT%\rw_raster_post_dxr_ps.dxil" "%SRC%raster_post.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_post_dxr_ps.dxil" goto :shader_failed

rem RC80: linear-HDR AO + SSR / RayQuery reflections BEFORE Streamline DLAA.

set "DXC_STEP=PSComposeHDR"

echo [DXC] PSComposeHDR -^> rw_raster_post_hdr_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSComposeHDR -Fo "%OUT%\rw_raster_post_hdr_ps.dxil" "%SRC%raster_post.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_post_hdr_ps.dxil" goto :shader_failed

set "DXC_STEP=PSComposeHDRDXR"

echo [DXC] PSComposeHDRDXR -^> rw_raster_post_hdr_dxr_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_POST_DXR=1 -T ps_6_5 -E PSComposeHDRDXR -Fo "%OUT%\rw_raster_post_hdr_dxr_ps.dxil" "%SRC%raster_post.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_post_hdr_dxr_ps.dxil" goto :shader_failed

set "DXC_STEP=PSBeautyEdgeAA"

echo [DXC] PSBeautyEdgeAA -^> rw_raster_beauty_edge_aa_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSBeautyEdgeAA -Fo "%OUT%\rw_raster_beauty_edge_aa_ps.dxil" "%SRC%raster_beauty_aa.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_beauty_edge_aa_ps.dxil" goto :shader_failed

set "DXC_STEP=PSResolveDepth"

echo [DXC] PSResolveDepth -^> rw_raster_msaa_depth_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSResolveDepth -Fo "%OUT%\rw_raster_msaa_depth_ps.dxil" "%SRC%raster_post.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_msaa_depth_ps.dxil" goto :shader_failed

set "DXC_STEP=CSUnifiedRay"

echo [DXC] CSUnifiedRay -^> rw_raster_unified_ray_cs.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T cs_6_5 -E CSUnifiedRay -Fo "%OUT%\rw_raster_unified_ray_cs.dxil" "%SRC%raster_unified_ray.hlsl"

if errorlevel 1 goto :shader_failed

if not exist "%OUT%\rw_raster_unified_ray_cs.dxil" goto :shader_failed

set "DXC_STEP=VSGrid"

echo [DXC] VSGrid -^> rw_raster_grid_vs.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T vs_6_0 -E VSGrid -Fo "%OUT%\rw_raster_grid_vs.dxil" "%SRC%raster_grid.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSGrid"

echo [DXC] PSGrid -^> rw_raster_grid_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSGrid -Fo "%OUT%\rw_raster_grid_ps.dxil" "%SRC%raster_grid.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=VSStroke"

echo [DXC] VSStroke -^> rw_raster_overlay_vs.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T vs_6_0 -E VSStroke -Fo "%OUT%\rw_raster_overlay_vs.dxil" "%SRC%raster_overlay.hlsl"

if errorlevel 1 goto :shader_failed

set "DXC_STEP=PSStroke"

echo [DXC] PSStroke -^> rw_raster_overlay_ps.dxil

"%DXC_EXE%" -I "%DXC_INCLUDE%" -T ps_6_0 -E PSStroke -Fo "%OUT%\rw_raster_overlay_ps.dxil" "%SRC%raster_overlay.hlsl"

if errorlevel 1 goto :shader_failed

:bpo_rt_shader_begin

rem RC83 RT3C2A: OFF by default. Compiles against the explicitly installed

rem NVIDIA NRD v4.18 headers, but does not link/execute RELAX yet.

if "%RW_GPU_RT3C2_EXPERIMENTAL_BUILD%"=="1" (

 if not defined RW_NRD_SHADER_DIR (

  echo [FAIL] RC83_RT3C2_NRD_SHADER_INCLUDE_UNSET

  goto :shader_failed

 )

 if not exist "%RW_NRD_SHADER_DIR%\NRD.hlsli" (

  echo [FAIL] RC83_RT3C2_NRD_HEADER_MISSING=%RW_NRD_SHADER_DIR%

  goto :shader_failed

 )

 set "DXC_STEP=RT3C2FrontEnd"

 echo [DXC] RT3C2FrontEnd -^> rw_raster_rt3c2_pathtrace.dxil

 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -I "%RW_NRD_SHADER_DIR%\." -T lib_6_3 -Fo "%OUT%\rw_raster_rt3c2_pathtrace.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt3c2_pathtrace.dxil" goto :shader_failed

)

rem RC83 RT3C2B: opt-in REAL NRD RELAX front-end + compute compositor.

rem Vendor NRD.hlsli comes from installed SDK, no vendored NVIDIA code.

set "RW_RT_CACHE_DEV=0"
if /I "%RW_BUILD_MODE%"=="dev" if not "%RW_BPO_DISABLE_DXC_CACHE%"=="1" set "RW_RT_CACHE_DEV=1"
if "%RW_GPU_RT3C2B_EXPERIMENTAL_BUILD%"=="1" (

 if not defined RW_NRD_SHADER_DIR (

  echo [FAIL] RC83_RT3C2B_NRD_SHADER_INCLUDE_UNSET

  goto :shader_failed

 )

 if not exist "%RW_NRD_SHADER_DIR%\NRD.hlsli" (

  echo [FAIL] RC83_RT3C2B_NRD_SHADER_MISSING

  goto :shader_failed

 )

 if "%RW_RT_CACHE_DEV%"=="1" (
  node "%SRC%..\..\..\..\scripts\bpo_rt_dxc_cache.mjs" "%~f0" "%OUT%"
  if errorlevel 1 goto :shader_failed
 ) else (
 set "DXC_STEP=RT3C2BPathTrace"

 echo [DXC] RT3C2BPathTrace -^> rw_raster_rt3c2b_pathtrace.dxil

 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -I "%RW_NRD_SHADER_DIR%\." -D RW_RT3C2B=1 -T lib_6_5 -Fo "%OUT%\rw_raster_rt3c2b_pathtrace.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt3c2b_pathtrace.dxil" goto :shader_failed

 set "DXC_STEP=RTFinalShort"
 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -I "%RW_NRD_SHADER_DIR%\." -D RW_RT3C2B=1 -D RW_RT_FINAL_STABLE_SEED=1 -D RW_RT_FINAL_SHORT=1 -T lib_6_5 -Fo "%OUT%\rw_raster_final_short.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_final_short.dxil" goto :shader_failed

 set "DXC_STEP=RTFinalLong"
 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -I "%RW_NRD_SHADER_DIR%\." -D RW_RT3C2B=1 -D RW_RT_FINAL_STABLE_SEED=1 -D RW_RT_FINAL_LONG=1 -T lib_6_5 -Fo "%OUT%\rw_raster_final_long.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_final_long.dxil" goto :shader_failed

 set "DXC_STEP=RT3C2BVendorPack"

 echo [DXC] S20D vendor adapter compute -^> rw_raster_rt3c2b_vendor_pack.dxil

 "%DXC_EXE%" -I "%SRC%..\rt_beauty\." -I "%RW_NRD_SHADER_DIR%\." -T cs_6_0 -E main -Fo "%OUT%\rw_raster_rt3c2b_vendor_pack.dxil" "%SRC%..\rt_beauty\rt3c2b_vendor_pack.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt3c2b_vendor_pack.dxil" goto :shader_failed
 rem RR-1B independent compute guide producer, never part of common compositor.
 set "DXC_STEP=RR1BGuidePack"
 "%DXC_EXE%" -T cs_6_0 -E main -Fo "%OUT%\rw_raster_rr1b_guide_pack.dxil" "%SRC%..\rt_beauty\rt_rr1b_guide_pack.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_rr1b_guide_pack.dxil" goto :shader_failed

 set "DXC_STEP=RT3C2BCompose"

 echo [DXC] RT3C2BCompose -^> rw_raster_rt3c2b_compose.dxil

 "%DXC_EXE%" -I "%RW_NRD_SHADER_DIR%\." -T cs_6_0 -E main -Fo "%OUT%\rw_raster_rt3c2b_compose.dxil" "%SRC%..\rt_beauty\rt3c2b_compose.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt3c2b_compose.dxil" goto :shader_failed
 rem AA-3.4 separate TEST-only entrypoint (accepted main compositor unchanged).
 set "DXC_STEP=RTAA33CoverageCompose"
 "%DXC_EXE%" -I "%SRC%..\rt_beauty\." -I "%RW_NRD_SHADER_DIR%\." -T cs_6_0 -E aa33CoverageCompose -Fo "%OUT%\rw_raster_rt_aa33_coverage_compose.dxil" "%SRC%..\rt_beauty\rt_aa33_coverage_compose.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_rt_aa33_coverage_compose.dxil" goto :shader_failed
 rem RT_AA_0A: independent post-compose silhouette AA for RT3D/NVIDIA vendor.
 set "DXC_STEP=RTInteractiveEdgeAA"
 "%DXC_EXE%" -T cs_6_0 -E main -Fo "%OUT%\rw_raster_rt_interactive_edge_aa.dxil" "%SRC%..\rt_beauty\rt_interactive_edge_aa.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_rt_interactive_edge_aa.dxil" goto :shader_failed
 rem RT_AA_0C: inline RayQuery 2x2 primary visibility on the same TLAS (DXR 1.1).
 set "DXC_STEP=RTInteractiveCoverageAA"
 "%DXC_EXE%" -T cs_6_5 -E main -Fo "%OUT%\rw_raster_rt_interactive_coverage_aa.dxil" "%SRC%..\rt_beauty\rt_interactive_coverage_aa.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_rt_interactive_coverage_aa.dxil" goto :shader_failed
 rem RT_MOTION_0F-4B2: previous-UV confidence filter. Used only by in-editor TEST.
 set "DXC_STEP=RTMotion0F4B2Confidence"
 "%DXC_EXE%" -T cs_6_5 -E main -Fo "%OUT%\rw_raster_rt_motion0f4b2_history_confidence.dxil" "%SRC%..\rt_beauty\rt_motion0f4b2_history_confidence.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_rt_motion0f4b2_history_confidence.dxil" goto :shader_failed
 "%DXC_EXE%" -T cs_6_5 -E main -Fo "%OUT%\rw_raster_rt_temporal_aa0e1.dxil" "%SRC%..\rt_beauty\rt_temporal_aa0e1.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_rt_temporal_aa0e1.dxil" goto :shader_failed
 rem RT_AA_0E-2: second entry point in accepted RELAX compositor, HDR TEST only.
 set "DXC_STEP=RTHdrAA0E2Export"
 "%DXC_EXE%" -I "%RW_NRD_SHADER_DIR%\." -T cs_6_0 -E rtAaHdrExport -Fo "%OUT%\rw_raster_rt_aa0e2_hdr_export.dxil" "%SRC%..\rt_beauty\rt3c2b_compose.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_rt_aa0e2_hdr_export.dxil" goto :shader_failed
 "%DXC_EXE%" -I "%RW_NRD_SHADER_DIR%\." -T cs_6_0 -E viewerHdrBeautyExport -Fo "%OUT%\rw_raster_viewer_hdr_beauty.dxil" "%SRC%..\rt_beauty\rt3c2b_compose.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_viewer_hdr_beauty.dxil" goto :shader_failed

 )

)

rem S20D independent RW Native build. No NVIDIA headers, libraries, cache or DLLs.

rem Use RW_GPU_RT_NATIVE_BUILD=1, NEVER both vendor and native flags.

if "%RW_GPU_RT_NATIVE_BUILD%"=="1" (

 if "%RW_GPU_RT3C2B_EXPERIMENTAL_BUILD%"=="1" (

  echo [FAIL] RW_S20D_CONFLICTING_NATIVE_AND_VENDOR_BUILD

  goto :shader_failed

 )

 set "DXC_STEP=RTNativePathTrace"

 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -D RW_RT3C2B=1 -T lib_6_5 -Fo "%OUT%\rw_raster_rt3c2b_pathtrace.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"

 if errorlevel 1 goto :shader_failed

 set "DXC_STEP=RTNativeFinalShort"
 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -D RW_RT3C2B=1 -D RW_RT_FINAL_STABLE_SEED=1 -D RW_RT_FINAL_SHORT=1 -T lib_6_5 -Fo "%OUT%\rw_raster_final_short.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_final_short.dxil" goto :shader_failed

 set "DXC_STEP=RTNativeFinalLong"
 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -D RW_RT3C2B=1 -D RW_RT_FINAL_STABLE_SEED=1 -D RW_RT_FINAL_LONG=1 -T lib_6_5 -Fo "%OUT%\rw_raster_final_long.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\rw_raster_final_long.dxil" goto :shader_failed

 set "DXC_STEP=RTNativeCompose"

 "%DXC_EXE%" -I "%SRC%..\rt_beauty\." -T cs_6_0 -E main -Fo "%OUT%\rw_raster_rt3c2b_compose.dxil" "%SRC%..\rt_beauty\rt3c2b_native_compose.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt3c2b_pathtrace.dxil" goto :shader_failed

 if not exist "%OUT%\rw_raster_rt3c2b_compose.dxil" goto :shader_failed


)

rem RC83 RT3-B: private D3D12 AOV path, no vendor NRD binaries required for this proof.

if "%RW_GPU_RT3B_EXPERIMENTAL_BUILD%"=="1" (

 set "DXC_STEP=RT3BPathTrace"

 echo [DXC] RT3BPathTrace -^> rw_raster_rt3b_pathtrace.dxil

 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -T lib_6_3 -Fo "%OUT%\rw_raster_rt3b_pathtrace.dxil" "%SRC%..\rt_beauty\rt3b_pathtrace.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt3b_pathtrace.dxil" goto :shader_failed

)

rem RC83 RT2-B: private alias-HDR / layered-clearcoat path; no default shader change.

if "%RW_GPU_RT2B_EXPERIMENTAL_BUILD%"=="1" (

 set "DXC_STEP=RT2BPathTrace"

 echo [DXC] RT2BPathTrace -^> rw_raster_rt2b_pathtrace.dxil

 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -T lib_6_3 -Fo "%OUT%\rw_raster_rt2b_pathtrace.dxil" "%SRC%..\rt_beauty\rt2b_pathtrace.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt2b_pathtrace.dxil" goto :shader_failed

)

rem RC83 RT2-A: add opt-in physically based DXR library without changing raster.

if "%RW_GPU_RT2_EXPERIMENTAL_BUILD%"=="1" (

 set "DXC_STEP=RT2PathTrace"

 echo [DXC] RT2PathTrace -^> rw_raster_rt2_pathtrace.dxil

 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -T lib_6_3 -Fo "%OUT%\rw_raster_rt2_pathtrace.dxil" "%SRC%..\rt_beauty\rt2_pathtrace.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt2_pathtrace.dxil" goto :shader_failed

)

rem RC83 RT1B: additive offline DXIL build. Default raster artifacts unchanged.

if "%RW_GPU_RT1B_EXPERIMENTAL_BUILD%"=="1" (

 set "DXC_STEP=RT1BPathTrace"

 echo [DXC] RT1BPathTrace -^> rw_raster_rt1b_pathtrace.dxil

 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -T lib_6_3 -Fo "%OUT%\rw_raster_rt1b_pathtrace.dxil" "%SRC%..\rt_beauty\rt1_pathtrace.hlsl"

 if errorlevel 1 goto :shader_failed

 if not exist "%OUT%\rw_raster_rt1b_pathtrace.dxil" goto :shader_failed

)

rem S236 opt-in candidate compilation. Separate from the 45/11 ordinary job cache.
set "GAS_NATIVE_DEFINE="
if "%RW_GPU_GAS_CANDIDATE_BUILD%"=="1" (
 set "GAS_NATIVE_DEFINE=/DRW_GPU_GAS_CANDIDATE_BUILD"
 if "%RW_BPO_SKIP_COMMON%"=="1" (
  set "DXC_STEP=GASCommonReuse"
  for %%F in (raster dxr reflection) do if not exist "%OUT%\gas_candidate\%%F.dxil" goto :shader_failed
  echo [PASS] GAS_DXC_REUSED 3/3
  goto :bpo_common_complete
 )
 if not exist "%OUT%\gas_candidate" mkdir "%OUT%\gas_candidate"
 del /q "%OUT%\gas_candidate\*.dxil" 2>nul
 set "DXC_STEP=GASRasterCandidate"
 "%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_BEAUTY_HDR=1 -D RW_EXEC_ENABLE_GAS_CONTEXT=1 -T ps_6_1 -E PSBeautyHDRGas -Fo "%OUT%\gas_candidate\raster.dxil" "%SRC%raster.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\gas_candidate\raster.dxil" goto :shader_failed
 set "DXC_STEP=GASDXRCandidate"
 "%DXC_EXE%" -I "%SRC%..\dxr\." -I "%SRC%..\rt_beauty\." -D RW_RT3C2B=1 -D RW_EXEC_ENABLE_GAS_CONTEXT=1 -T lib_6_5 -Fo "%OUT%\gas_candidate\dxr.dxil" "%SRC%..\rt_beauty\rt3c2_pathtrace.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\gas_candidate\dxr.dxil" goto :shader_failed
 set "DXC_STEP=GASReflectionCandidate"
 "%DXC_EXE%" -I "%DXC_INCLUDE%" -D RW_POST_DXR=1 -D RW_EXEC_ENABLE_GAS_CONTEXT=1 -T ps_6_5 -E PSPostDXR -Fo "%OUT%\gas_candidate\reflection.dxil" "%SRC%raster_post.hlsl"
 if errorlevel 1 goto :shader_failed
 if not exist "%OUT%\gas_candidate\reflection.dxil" goto :shader_failed
 echo [PASS] GAS_DXC 3/3
)

if "%RW_BPO_SKIP_COMMON%"=="1" goto :bpo_common_complete

rem R8-RC70: compile AGAINST real NVIDIA SDK headers if an official copy is provided.

rem No stubs or copied ABI guesses. Default build stays NVIDIA-independent.

if defined RW_STREAMLINE_SDK_ROOT (

 if not exist "%RW_STREAMLINE_SDK_ROOT%\include\sl.h" (

  echo [FAIL] RW_NV_STREAMLINE_OFFICIAL_HEADERS_MISSING

  goto :cpp_failed

 )

 if not exist "%RW_STREAMLINE_SDK_ROOT%\include\sl_dlss.h" (

  echo [FAIL] RW_NV_STREAMLINE_DLSS_HEADER_MISSING

  goto :cpp_failed

 )

 echo [INFO] RW08_RC70_STREAMLINE_SDK_HEADERS=OFFICIAL

 cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE %GAS_NATIVE_DEFINE% /DRW_ENABLE_NVIDIA_STREAMLINE /I"%RW_STREAMLINE_SDK_ROOT%\include" /LD "%SRC%raster_d3d12.cpp" /Fe:"%OUT%\rw_kernel_gpu_raster.dll" /link d3d12.lib dxgi.lib d3dcompiler.lib bcrypt.lib

) else (

 cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE %GAS_NATIVE_DEFINE% /LD "%SRC%raster_d3d12.cpp" /Fe:"%OUT%\rw_kernel_gpu_raster.dll" /link d3d12.lib dxgi.lib d3dcompiler.lib bcrypt.lib

)

if errorlevel 1 goto :cpp_failed

cl /nologo /std:c++17 /EHsc /O2 /W4 /DWIN32_LEAN_AND_MEAN /DNOMINMAX /DUNICODE /D_UNICODE %GAS_NATIVE_DEFINE% "%SRC%raster_smoke.cpp" "%OUT%\rw_kernel_gpu_raster.lib" /Fe:"%OUT%\rw_raster_smoke.exe"

if errorlevel 1 goto :cpp_failed

if not exist "%OUT%\rw_kernel_gpu_raster.dll" goto :cpp_failed

if not exist "%OUT%\rw_raster_smoke.exe" goto :cpp_failed

rem RC81-HF5: portable exact-content cache policy. GPU residency stays session-local.

cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%..\..\..\..\tests\native\rw_raster_mesh_snapshot_portable.cpp" /Fe:"%OUT%\rw_raster_mesh_snapshot_test.exe"

if errorlevel 1 goto :cpp_failed

"%OUT%\rw_raster_mesh_snapshot_test.exe"

if errorlevel 1 goto :cpp_failed

rem S207: historical per-stage portable fixtures remain release-only.
if /I "%RW_BUILD_MODE%"=="dev" goto :bpo_common_complete
rem S179: mandatory native CPU authored UV ingress fixture.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat179_authored_uv_ingress_portable.cpp" /Fe:"%OUT%\rw_mat179_authored_uv_ingress_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat179_authored_uv_ingress_test.exe"
if errorlevel 1 goto :cpp_failed

rem S180: actual private affine corner packet and immutable draw bridge.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat180_authored_uv_draw_portable.cpp" /Fe:"%OUT%\rw_mat180_authored_uv_draw_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat180_authored_uv_draw_test.exe"
if errorlevel 1 goto :cpp_failed

rem S181: authored UV technical draw admission remains separate from texture and FINAL modes.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat181_authored_uv_route_portable.cpp" /Fe:"%OUT%\rw_mat181_authored_uv_route_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat181_authored_uv_route_test.exe"
if errorlevel 1 goto :cpp_failed

rem S183: mandatory explicit authored shading frames CPU preparation fixture.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat183_authored_frames_portable.cpp" /Fe:"%OUT%\rw_mat183_authored_frames_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat183_authored_frames_test.exe"
if errorlevel 1 goto :cpp_failed

rem S184: mandatory authored frame ingress fixture.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat184_authored_frame_ingress_portable.cpp" /Fe:"%OUT%\rw_mat184_authored_frame_ingress_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat184_authored_frame_ingress_test.exe"
if errorlevel 1 goto :cpp_failed


rem S185: mandatory authored raster frame packing and route fixture.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat185_authored_raster_frames_portable.cpp" /Fe:"%OUT%\rw_mat185_authored_raster_frames_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat185_authored_raster_frames_test.exe"
if errorlevel 1 goto :cpp_failed

rem S186: mandatory Beauty RayQuery frame fixture.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat186_reflection_frames_portable.cpp" /Fe:"%OUT%\rw_mat186_reflection_frames_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat186_reflection_frames_test.exe"
if errorlevel 1 goto :cpp_failed

rem S187: mandatory shared ray corner fixture.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat187_rt_frames_portable.cpp" /Fe:"%OUT%\rw_mat187_rt_frames_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat187_rt_frames_test.exe"
if errorlevel 1 goto :cpp_failed
rem S194: exact image residency key and independent V7 parameter records.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat194_image_residency_portable.cpp" /Fe:"%OUT%\rw_mat194_image_residency_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat194_image_residency_test.exe"
if errorlevel 1 goto :cpp_failed

rem S196: immutable native payload storage and FINAL view lifetime.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat196_immutable_payload_portable.cpp" /Fe:"%OUT%\rw_mat196_payload_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat196_payload_test.exe"
if errorlevel 1 goto :cpp_failed

rem S200: candidate V8 axis repeat and exact legacy projection.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat200_repeat_axes_portable.cpp" /Fe:"%OUT%\rw_mat200_repeat_axes_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat200_repeat_axes_test.exe"
if errorlevel 1 goto :cpp_failed

rem S201: private V8 GPU record packing and route mask oracle.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat201_gpu_record_portable.cpp" /Fe:"%OUT%\rw_mat201_gpu_record_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat201_gpu_record_test.exe"
if errorlevel 1 goto :cpp_failed

rem S202: explicit V8 native record / immutable snapshot oracle.
cl /nologo /std:c++17 /EHsc /O2 /W4 /WX "%SRC%tests\rw_mat202_native_v8_portable.cpp" /Fe:"%OUT%\rw_mat202_native_v8_test.exe"
if errorlevel 1 goto :cpp_failed
"%OUT%\rw_mat202_native_v8_test.exe"
if errorlevel 1 goto :cpp_failed

:bpo_common_complete

if not exist "%OUT%\rw_raster_depth.dxil" goto :shader_failed

if not exist "%OUT%\rw_raster_xray.dxil" goto :shader_failed

if not exist "%OUT%\rw_raster_ghost.dxil" goto :shader_failed

if not exist "%OUT%\rw_raster_clay.dxil" goto :shader_failed

if not exist "%OUT%\rw_raster_beauty.dxil" goto :shader_failed

rem Same deterministic Studio HDR asset as the DXR module (RGB16F specular+diffuse).

if not exist "%SRC%..\dxr\assets\studio_ibl.rwib" goto :asset_failed

copy /Y "%SRC%..\dxr\assets\studio_ibl.rwib" "%OUT%\rw_kernel_gpu_raster_studio_ibl.rwib" >nul

if errorlevel 1 goto :asset_failed

if not exist "%OUT%\rw_kernel_gpu_raster_studio_ibl.rwib" goto :asset_failed

echo [PASS] RW08_I2_RASTER_BUILD; independentDll=1; independentExe=1

popd

endlocal & exit /b 0

:shader_failed

echo [FAIL] RW08_I2_DXIL_BUILD step=%DXC_STEP%

echo [HINT] The DXC error directly above is the first actionable diagnostic; see logs\RW_WINDOWS_CURRENT_QA_LAST.log

popd

endlocal & exit /b 5

:cpp_failed

echo [FAIL] RW08_I2_MSVC_BUILD

popd

endlocal & exit /b 6



:asset_failed

echo [FAIL] RW08_I2_STUDIO_IBL_ASSET_STAGE (not a DXC compiler error)

popd

endlocal & exit /b 7


# RC83-RT3C1. Native Windows NRD 4.18.0 / NRI v191 Release bootstrap.
# Existing SDK is authoritative. CMake FetchContent uses pinned URLs from vendor
# CMakeLists and a persistent per-user source cache; never installs system-wide.
[CmdletBinding()]
param(
    [switch]$Offline,
    [switch]$NoAgility,
    [switch]$RequireAgility,
    [string]$NvidiaDir = '',
    [string]$OutputDir = ''
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
$projectRoot = Split-Path -Parent $PSScriptRoot
$offlineRequested = $Offline -or $env:RW_PILOT_PACKAGES_OFFLINE -eq '1' -or $env:CMAKE_FETCHCONTENT_FULLY_DISCONNECTED -eq 'ON'
function Assert-Exists([string]$path, [string]$label) {
    if (-not (Test-Path -LiteralPath $path)) { throw "RC83_RT3C1_MISSING_$($label): $path" }
}
function Find-VendorRoot {
    param([string]$Name, [string]$Version)
    $wanted = Join-Path (Join-Path $NvidiaDir 'SDK') "$Name-$Version"
    if (Test-Path -LiteralPath (Join-Path $wanted 'CMakeLists.txt')) { return $wanted }
    throw "RC83_RT3C1_$($Name)_SOURCE_NOT_READY: $wanted (run PREPARE_FOR_RW_PILOT.bat --build to prepare the pinned SDK)"
}
function Find-Command([string]$commandName) {
    $cmd = Get-Command $commandName -ErrorAction SilentlyContinue
    if (-not $cmd) { throw "RC83_RT3C1_TOOL_NOT_FOUND: $commandName" }
    return $cmd.Source
}
function Find-Binary([string]$folder, [string]$name) {
    if (-not (Test-Path -LiteralPath $folder)) {return $null}
    $hits = @(Get-ChildItem -LiteralPath $folder -Recurse -File -Filter $name -ErrorAction Stop |
        Where-Object { $_.Length -gt 1024 -and $_.FullName -notmatch '[\\/](Debug|RelWithDebInfo)[\\/]' } |
        Sort-Object FullName)
    if ($hits.Count -eq 0) {return $null}
    return $hits[0].FullName
}
function Run-Step([string]$description, [string]$exe, [string[]]$arguments) {
    Write-Host "[INFO] $description"
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) { throw "RC83_RT3C1_COMMAND_FAILED ($LASTEXITCODE): $description" }
}
try {
    if (-not $NvidiaDir) {
        if ($env:RW_NVIDIA_DIR) { $NvidiaDir = $env:RW_NVIDIA_DIR }
        else {
            $pilotRoot = Split-Path -Parent $projectRoot
            $NvidiaDir = Join-Path $pilotRoot 'NVIDIA'
        }
    }
    $NvidiaDir = [System.IO.Path]::GetFullPath($NvidiaDir)
    if ($RequireAgility -and $NoAgility) { throw 'RC83_RT3C2B_CONFLICTING_AGILITY_FLAGS' }
    $nrd = Find-VendorRoot 'NRD' 'v4.18.0'
    $nri = Find-VendorRoot 'NRI' 'v191'
    Assert-Exists (Join-Path $nrd 'Include\NRD.h') 'NRD_HEADER'
    Assert-Exists (Join-Path $nri 'Include\NRI.h') 'NRI_HEADER'
    $nrdHeader = [System.IO.File]::ReadAllText((Join-Path $nrd 'Include\NRD.h'))
    $nriHeader = [System.IO.File]::ReadAllText((Join-Path $nri 'Include\NRI.h'))
    if ($nrdHeader -notmatch '(?m)^#\s*define\s+NRD_VERSION_MAJOR\s+4\s*$' -or
        $nrdHeader -notmatch '(?m)^#\s*define\s+NRD_VERSION_MINOR\s+18\s*$' -or
        $nriHeader -notmatch '(?m)^#\s*define\s+NRI_VERSION\s+191(?:\s|$)') {
        throw 'RC83_RT3C1_VENDOR_VERSION_MISMATCH'
    }
    if (-not $env:LOCALAPPDATA -and -not $OutputDir) {throw 'RC83_RT3C1_LOCALAPPDATA_UNDEFINED'}
    if (-not $OutputDir) {
        $cacheName = if ($NoAgility) {'RC88_S20E10_RELAX_GUARDED_E4_NONAGILITY'} else {'RC88_S20E10_RELAX_GUARDED_E4'}
        $OutputDir = Join-Path $env:LOCALAPPDATA "RW_KERNEL_GPU\$cacheName"
    }
    $OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
    $build = Join-Path $OutputDir 'cmake-build'
    # Reuse pinned download sources when present, NEVER the old encoding-2 binaries.
    # On a clean machine use a private fetchcontent-cache so S19D stays reproducible.
    $legacyFetch = Join-Path $env:LOCALAPPDATA 'RW_KERNEL_GPU\RC83_RT3C1_NRDNRI\fetchcontent-cache'
    $cachedSources = if (Test-Path -LiteralPath $legacyFetch) { $legacyFetch } else { Join-Path $OutputDir 'fetchcontent-cache' }
    $bin = Join-Path $OutputDir 'bin'
    $shaders = Join-Path $OutputDir 'shaders'
    foreach ($dir in @($OutputDir, $cachedSources, $bin, $shaders)) {
        [System.IO.Directory]::CreateDirectory($dir) | Out-Null
    }
    # ShaderMake/DXC compatibility for NRD 4.18 + encoding 4:
    # CompareMaterials() is disabled as scalar `true` by vendor Common.hlsli,
    # but RELAX_TemporalAccumulation casts its result to float3/float4.
    # A temporary, guarded vendor-source patch preserves vector arity while
    # continuing to accept every material ID (material IDs are UNORM/fixed).
    # The original SDK file is restored byte-for-byte after compilation.
    $shaderCompatRevision = 'RW_NRD418_E4_COMPARE_MATERIALS_SHAPE_V1_ATROUS_WEIGHTS_V6_RELAX_GUARDED'
    # S19I: NVIDIA RELAX_Atrous.cs.hlsl is instrumented in the same isolated
    # vendor build. Never distribute the vendor shader or leave it modified.
    $vendorAtrous = Join-Path $nrd 'Shaders\RELAX_Atrous.cs.hlsl'
    Assert-Exists $vendorAtrous 'RELAX_ATROUS_SOURCE'
    $atrousAnchors = @(
      @{ old='float depthThreshold = gDepthThreshold * (gOrthoMode == 0 ? centerViewZ : 1.0);'; new=@'
float depthThreshold = gDepthThreshold * (gOrthoMode == 0 ? centerViewZ : 1.0);
// S19J: 89 control / 90 bypass / 91 proof, keyed by QA-only high-byte tag.
// Other passes and FINAL never trigger bypass.
// S19K QA92..96: original / bypass / curvature / edge guard / proof.
const uint rwQaTag = gFrameIndex & 0xFF000000u;
const bool rwGateBypass = rwQaTag == 0xD8000000u || rwQaTag == 0xD9000000u ||
    rwQaTag == 0xDB000000u || rwQaTag == 0xE7000000u;
const bool rwCurvatureAdaptive = rwQaTag == 0xDC000000u ||
    rwQaTag == 0xDD000000u || rwQaTag == 0xDE000000u;
const bool rwEdgeProtected = rwQaTag == 0xDD000000u || rwQaTag == 0xDE000000u;
// S19L: all experimental paths are fed identical payload-bearing normal guides.
const bool rwDualPayload = rwQaTag >= 0xDF000000u && rwQaTag <= 0xE6000000u;
// S19M: midpoint of real geometric face normals, only for plane-distance.
const bool rwBridgePlaneGate = rwQaTag == 0xE4000000u ||
    rwQaTag == 0xE5000000u || rwQaTag == 0xE6000000u;
const bool rwBridgeProtected = rwQaTag == 0xE5000000u || rwQaTag == 0xE6000000u;
const bool rwDualGateOff = rwQaTag == 0xE0000000u;
const bool rwDualFaceGate = rwQaTag == 0xE1000000u ||
    rwQaTag == 0xE2000000u || rwQaTag == 0xE3000000u;
const bool rwDualFaceEdge = rwQaTag == 0xE2000000u || rwQaTag == 0xE3000000u;
#if( NRD_HAS_SPEC )
    // RW S19I: only observes executed NVIDIA taps; filter weights untouched.
    float rwTapValid = 0.0, rwTapPassed = 0.0;
    float rwKernelValid = 0.0, rwKernelPassed = 0.0, rwSpecActual = 0.0;
#endif
'@
      },
      @{ old='float geometryW = GetPlaneDistanceWeight_Atrous(centerWorldPos, centerNormal, sampleWorldPos, depthThreshold);'; new=@'
// S19K: apply curvature-aware allowance ONLY when center and sample smooth
// normals agree; for a circular patch chord-distance * sin(normal-turn) / 2
// approximates the departure from its tangent plane (second-order sagitta).
// This DOES NOT change geometry, BRDF or the actual ViewZ guide.
const float3 rwDeltaPos = sampleWorldPos - centerWorldPos;
const float rwNormalCos = clamp(dot(centerNormal, sampleNormal), -1.0f, 1.0f);
const float rwNormalSin = sqrt(saturate(1.0f - rwNormalCos * rwNormalCos));
const float rwChordLength = length(rwDeltaPos);
const bool rwLocalSmooth = rwNormalCos > 0.9063078f; // normal delta <25 deg
const float rwExtraTolerance = rwCurvatureAdaptive && rwLocalSmooth ?
    min(0.60f * rwChordLength * rwNormalSin, depthThreshold * 4.0f) : 0.0f;
const float rwEffectiveThreshold = depthThreshold + rwExtraTolerance;
// S19L: decode two real triangle face normals from QA-only oct12x2 payload.
// The normal/roughness/luminance weight code BELOW still uses NVIDIA's
// original centerNormal and sampleNormal shading guides, not face normals.
float3 rwCenterFace = centerNormal;
float3 rwSampleFace = sampleNormal;
if (rwDualPayload)
{
    uint3 rwCenterLanes = asuint(NRD_SURFACE(gIn_Normal_Roughness,pixelPos).xyz);
    uint3 rwSampleLanes = asuint(NRD_SURFACE(gIn_Normal_Roughness,p).xyz);
    uint rwCenterBits = (rwCenterLanes.x & 255u) |
        ((rwCenterLanes.y & 255u)<<8u) | ((rwCenterLanes.z & 255u)<<16u);
    uint rwSampleBits = (rwSampleLanes.x & 255u) |
        ((rwSampleLanes.y & 255u)<<8u) | ((rwSampleLanes.z & 255u)<<16u);
    float2 rwCenterOct = float2(rwCenterBits & 4095u,(rwCenterBits>>12u)&4095u)
        *(2.0f/4095.0f)-1.0f;
    float2 rwSampleOct = float2(rwSampleBits & 4095u,(rwSampleBits>>12u)&4095u)
        *(2.0f/4095.0f)-1.0f;
    rwCenterFace = float3(rwCenterOct,1.0f-abs(rwCenterOct.x)-abs(rwCenterOct.y));
    rwSampleFace = float3(rwSampleOct,1.0f-abs(rwSampleOct.x)-abs(rwSampleOct.y));
    if(rwCenterFace.z<0.0f)
        rwCenterFace.xy=(1.0f-abs(rwCenterFace.yx))*sign(rwCenterFace.xy);
    if(rwSampleFace.z<0.0f)
        rwSampleFace.xy=(1.0f-abs(rwSampleFace.yx))*sign(rwSampleFace.xy);
    rwCenterFace=normalize(rwCenterFace);
    rwSampleFace=normalize(rwSampleFace);
}
// S19M: on a polygonal smooth surface the plane joining adjacent facets
// should be tested against the intermediate face normal, not either face
// separately. If faces are nearly opposite, avoid an undefined normalized sum.
const float rwFaceDot = clamp(dot(rwCenterFace, rwSampleFace), -1.0f, 1.0f);
const float3 rwFaceSum = rwCenterFace + rwSampleFace;
const float rwFaceSumSq = dot(rwFaceSum, rwFaceSum);
const float3 rwBridgeNormal = rwFaceSumSq > 1.0e-8f ?
    rwFaceSum * rsqrt(rwFaceSumSq) : rwCenterFace;
const float3 rwPlaneNormal = rwBridgePlaneGate ? rwBridgeNormal :
    (rwDualFaceGate ? rwCenterFace : centerNormal);
float geometryW = (rwGateBypass || rwDualGateOff) ? 1.0f :
    GetPlaneDistanceWeight_Atrous(centerWorldPos, rwPlaneNormal, sampleWorldPos,
        rwCurvatureAdaptive ? rwEffectiveThreshold : depthThreshold);
if (rwBridgeProtected)
{
    // Bounded edge guard: accept only gently adjoining facets, and reject
    // an occluding depth layer at the midpoint. This is an experimental
    // continuity heuristic, not a substitute for topology / instance IDs.
    const bool rwAdjacentNormals = rwFaceDot > 0.8660254f; // < 30 degrees
    const int2 rwMid = clamp((int2(pixelPos)+p)/2, int2(0,0), int2(gRectSize)-int2(1,1));
    const float rwMidZ = UnpackViewZ(NRD_SURFACE(gIn_ViewZ,rwMid));
    const float rwSpanZ = abs(sampleViewZ-centerViewZ);
    const float rwMidTolerance = depthThreshold * 2.0f + 0.5f * rwSpanZ;
    const bool rwMidDepthValid = IsInDenoisingRange(rwMidZ) &&
        abs(rwMidZ - 0.5f*(centerViewZ+sampleViewZ)) <= rwMidTolerance;
    // Both original faces must also agree with the chord to within a
    // curvature allowance; never bypass the base NVIDIA distance threshold.
    const float rwFaceTurn = sqrt(saturate(1.0f-rwFaceDot*rwFaceDot));
    const float rwFacetAllowance = depthThreshold +
        0.5f * length(sampleWorldPos-centerWorldPos) * rwFaceTurn;
    const float3 rwFacetDelta = sampleWorldPos-centerWorldPos;
    const bool rwTwoFacePlanes =
        abs(dot(rwFacetDelta,rwCenterFace)) <= rwFacetAllowance &&
        abs(dot(rwFacetDelta,rwSampleFace)) <= rwFacetAllowance;
    geometryW *= float(rwAdjacentNormals && rwMidDepthValid && rwTwoFacePlanes);
}
// Distinct geometric faces are still excluded, and a two-sided plane test
// protects contacts; the BRDF and NVIDIA shading-normal weights stay intact.
if (rwDualFaceEdge)
{
    const float3 rwFaceDelta=sampleWorldPos-centerWorldPos;
    const bool rwFaceAgreement=dot(rwCenterFace,rwSampleFace)>0.8660254f;
    const bool rwOppositePlane=abs(dot(rwFaceDelta,rwSampleFace))<=depthThreshold*1.5f;
    const int2 rwMid=clamp((int2(pixelPos)+p)/2,int2(0,0),int2(gRectSize)-int2(1,1));
    const float rwMidZ=UnpackViewZ(NRD_SURFACE(gIn_ViewZ,rwMid));
    const bool rwMidConsistent=IsInDenoisingRange(rwMidZ) &&
        (length(float2(p-int2(pixelPos)))<=2.0f ||
         abs(rwMidZ-0.5f*(centerViewZ+sampleViewZ))<=2.0f*depthThreshold);
    geometryW*=float(rwFaceAgreement && rwOppositePlane && rwMidConsistent);
}
if (rwEdgeProtected)
{
    // The second normal checks the candidate's tangent plane. A discontinuous
    // object boundary normally fails the angle, opposite-plane or midpoint Z
    // test; unlike QA93 the original geometry rejection is NEVER bypassed.
    const bool rwTwoSidedPlane = abs(dot(rwDeltaPos, sampleNormal)) <=
        rwEffectiveThreshold * 1.25f;
    const int2 rwMidPixel = clamp((int2(pixelPos) + p) / 2, int2(0, 0), int2(gRectSize) - int2(1, 1));
    const float rwMidViewZ = UnpackViewZ(NRD_SURFACE(gIn_ViewZ, rwMidPixel));
    const float rwMidLinearZ = 0.5f * (centerViewZ + sampleViewZ);
    const float rwMidZTolerance = rwEffectiveThreshold * 2.0f +
        rwChordLength * rwNormalSin * 0.25f;
    const bool rwMidDepthContinuous = IsInDenoisingRange(rwMidViewZ) &&
        (length(float2(p - int2(pixelPos))) <= 2.0f ||
         abs(rwMidViewZ - rwMidLinearZ) <= rwMidZTolerance);
    geometryW *= float(rwLocalSmooth && rwTwoSidedPlane && rwMidDepthContinuous);
}
'@
      },
      @{ old='geometryW *= float(isInside && IsInDenoisingRange( sampleViewZ ));'; new=@'
geometryW *= float(isInside && IsInDenoisingRange( sampleViewZ ));
#if( NRD_HAS_SPEC )
            const bool rwValid = isInside && IsInDenoisingRange(sampleViewZ);
            rwTapValid += float(rwValid);
            rwTapPassed += float(rwValid && geometryW > 0.0);
            rwKernelValid += kernel * float(rwValid);
            rwKernelPassed += geometryW;
#endif
'@
      },
      @{ old='Rng::Hash::Initialize(pixelPos, gFrameIndex);'; new=@'
// Keep A-trous random offsets identical in QA89/90/91 despite probe tag.
// Ordinary FINAL and QA84..88 retain the original NVIDIA seed.
uint rwAtrousRngFrame = gFrameIndex;
if ((gFrameIndex & 0xFF000000u) >= 0xD7000000u &&
    (gFrameIndex & 0xFF000000u) <= 0xE7000000u)
    rwAtrousRngFrame &= 0x00FFFFFFu;
Rng::Hash::Initialize(pixelPos, rwAtrousRngFrame);
'@
      },
      @{ old='wSpecular *= exp(-specularLuminanceW);'; new=@'
wSpecular *= exp(-specularLuminanceW);
                // This is the REAL executed specular weight after all gates.
                rwSpecActual += wSpecular;
'@
      },
      @{ old='NRD_SURFACE( gOut_Spec_Variance, pixelPos ) = filteredSpecularIlluminationAndVariance;'; new=@'
// S19I: QA-only signal, in the last executed A-trous pass.
// R=geometry tap rejection, G=weighted geometry acceptance,
// B=remaining actual specular weight / geometry weight.
// No output modification outside the explicit QA frameIndex sentinel.
if (gIsLastPass == 1 && (gFrameIndex & 0xFF000000u) == 0xD6000000u)
{
    const float geoRejected = rwTapValid > 0.0 ? 1.0 - rwTapPassed / rwTapValid : 0.0;
    const float geoCoverage = rwKernelValid > 1.0e-6 ? rwKernelPassed / rwKernelValid : 0.0;
    const float specAcceptance = rwKernelPassed > 1.0e-6 ? rwSpecActual / rwKernelPassed : 0.0;
    filteredSpecularIlluminationAndVariance.rgb = saturate(float3(geoRejected, geoCoverage, specAcceptance));
    filteredSpecularIlluminationAndVariance.a = 513.0; // QA success marker (FP16-exact)
}
if (gIsLastPass == 1 && (gFrameIndex & 0xFF000000u) == 0xD9000000u && rwGateBypass)
{
    filteredSpecularIlluminationAndVariance.rgb = float3(0.0f, 1.0f, 0.0f);
    filteredSpecularIlluminationAndVariance.a = 769.0f; // S19J QA91 bypass proof (FP16-exact)
}
if (gIsLastPass == 1 && rwQaTag == 0xDE000000u && rwCurvatureAdaptive && rwEdgeProtected)
{
    filteredSpecularIlluminationAndVariance.rgb = float3(0.0f, 1.0f, 0.0f);
    filteredSpecularIlluminationAndVariance.a = 1025.0f; // S19K QA96 edge proof, FP16-exact
}
if (gIsLastPass == 1 && rwQaTag == 0xE3000000u && rwDualFaceGate && rwDualFaceEdge)
{
    filteredSpecularIlluminationAndVariance.rgb = float3(0.0f,1.0f,0.0f);
    filteredSpecularIlluminationAndVariance.a = 1281.0f; // S19L QA101 real NVIDIA face-plane proof
}
if (gIsLastPass == 1 && rwQaTag == 0xE6000000u && rwBridgePlaneGate && rwBridgeProtected)
{
    filteredSpecularIlluminationAndVariance.rgb = float3(0.0f,1.0f,0.0f);
    filteredSpecularIlluminationAndVariance.a = 1537.0f; // S19M QA104 executed NVIDIA bridge proof
}
// S20E_10: proof that the genuine patched RELAX A-trous plane gate
// bypass has executed. QA135/136 fail visibly if a stale vendor cache is used.
if (gIsLastPass == 1 && rwQaTag == 0xE7000000u && rwGateBypass)
    filteredSpecularIlluminationAndVariance.a = 1793.0f;
NRD_SURFACE( gOut_Spec_Variance, pixelPos ) = filteredSpecularIlluminationAndVariance;
'@
      }
    )
    function Patch-ExpectedAtrous([string]$source) {
        foreach ($entry in $atrousAnchors) {
            $num = ([regex]::Matches($source, [regex]::Escape($entry.old))).Count
            if ($num -ne 1) { throw "RW_S19I_NRD_ATROUS_SOURCE_UNEXPECTED anchor=$($entry.old) count=$num" }
            $source = $source.Replace($entry.old,$entry.new.TrimEnd([char[]]@("`r","`n")))
        }
        return $source
    }
    $vendorCommon = Join-Path $nrd 'Shaders\Common.hlsli'
    Assert-Exists $vendorCommon 'COMMON_HLSLI'
    $compatDir = Join-Path $OutputDir 'vendor-compat'
    $compatBackup = Join-Path $compatDir 'Common.hlsli.original'
    $vendorMacroOld = '(?m)^(?<prefix>[ \t]*#\s*define\s+CompareMaterials\s*\(\s*m0\s*,\s*m\s*,\s*minm\s*\)[ \t]*)true(?<suffix>[ \t]*)$'
    $vendorMacroNew = '${prefix}((m) == (m))${suffix}'
    # Recover an interrupted previous build, but never overwrite an unrelated
    # user change in the external NVIDIA SDK.
    if (Test-Path -LiteralPath $compatBackup) {
        $saved = [System.IO.File]::ReadAllBytes($compatBackup)
        $savedText = [System.Text.Encoding]::UTF8.GetString($saved)
        $patchedSavedText = [regex]::Replace($savedText, $vendorMacroOld, $vendorMacroNew)
        if ($patchedSavedText -ceq $savedText) { throw 'RW_NRD418_COMPAT_BACKUP_INVALID' }
        $currentText = [System.IO.File]::ReadAllText($vendorCommon)
        if ($currentText -cne $patchedSavedText -and $currentText -cne $savedText) {
            throw "RW_NRD418_COMPAT_EXTERNAL_SOURCE_MODIFIED: $vendorCommon"
        }
        if ($currentText -ceq $patchedSavedText) {
            [System.IO.File]::WriteAllBytes($vendorCommon, $saved)
            Write-Host '[PASS] RW_NRD418_COMPAT_INTERRUPTED_BUILD_RECOVERED'
        }
        Remove-Item -LiteralPath $compatBackup -Force
    }
    $atrousBackup = Join-Path $compatDir 'RELAX_Atrous.cs.hlsl.original'
    if (Test-Path -LiteralPath $atrousBackup) {
        $savedAtrousBytes = [System.IO.File]::ReadAllBytes($atrousBackup)
        $originalAtrous = [System.Text.Encoding]::UTF8.GetString($savedAtrousBytes)
        $patchedAtrous = Patch-ExpectedAtrous $originalAtrous
        $actualAtrous = [System.IO.File]::ReadAllText($vendorAtrous)
        if ($actualAtrous -cne $originalAtrous -and $actualAtrous -cne $patchedAtrous) {
            throw "RW_S19I_VENDOR_ATROUS_CONCURRENT_MODIFICATION: $vendorAtrous"
        }
        [System.IO.File]::WriteAllBytes($vendorAtrous,$savedAtrousBytes)
        Remove-Item -LiteralPath $atrousBackup -Force
        Write-Host '[PASS] RW_S19I_ATROUS_INTERRUPTED_BUILD_RECOVERED'
    }
    $nrdCmake = Join-Path $nrd 'CMakeLists.txt'
    $nrdHeaderPath = Join-Path $nrd 'Include\NRD.h'
    $nriHeaderPath = Join-Path $nri 'Include\NRI.h'
    $agilityMode = if ($NoAgility) {'OFF_RS_1_1'} else {'DEFAULT'}
    # The build option is part of the vendor ABI. Never accept cached binaries
    # from an Agility/RS 1.2 build for a non-Agility/RS 1.1 consumer.
    $vendorFingerprint = (Get-FileHash -LiteralPath $nrdCmake -Algorithm SHA256).Hash + ':' +
                         (Get-FileHash -LiteralPath $nrdHeaderPath -Algorithm SHA256).Hash + ':' +
                         (Get-FileHash -LiteralPath $nriHeaderPath -Algorithm SHA256).Hash + ':' +
                         (Get-FileHash -LiteralPath $vendorCommon -Algorithm SHA256).Hash + ':' +
                         (Get-FileHash -LiteralPath $vendorAtrous -Algorithm SHA256).Hash + ':' +
                         $agilityMode + ':normal=4:roughness=1:' + $shaderCompatRevision
    $receiptPath = Join-Path $bin 'rc83_rt3c1_vendor_build.json'
    $nrdDll = Find-Binary $bin 'NRD.dll'
    $nrdLib = Find-Binary $bin 'NRD.lib'
    $nriDll = Find-Binary $bin 'NRI.dll'
    $nriLib = Find-Binary $bin 'NRI.lib'
    $trustedReceipt = $false
    $cmakeCachePath = Join-Path $build 'CMakeCache.txt'
    if (Test-Path -LiteralPath $receiptPath) {
        try {
            $r = Get-Content -LiteralPath $receiptPath -Raw -ErrorAction Stop | ConvertFrom-Json
            $trustedReceipt = $r.fingerprint -eq $vendorFingerprint -and $r.build -eq 'Release' -and
                $r.agilityMode -eq $agilityMode -and $r.normalEncoding -eq 4 -and $r.roughnessEncoding -eq 1
        } catch { $trustedReceipt = $false }
    }
    if ($RequireAgility) {
        $cacheMatches = (Test-Path -LiteralPath $cmakeCachePath) -and
            ([System.IO.File]::ReadAllText($cmakeCachePath) -match '(?m)^NRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=ON\s*$')
        if (-not $cacheMatches) {
            Write-Host '[INFO] RC83_RT3C2B_AGILITY_CMAKE_CACHE_NOT_ACCEPTED'
            $trustedReceipt = $false
        }
    }
    # Verify encoding switches in CMakeCache, including when reusing vendor binaries.
    if (-not (Test-Path -LiteralPath $cmakeCachePath) -or
        [System.IO.File]::ReadAllText($cmakeCachePath) -notmatch '(?m)^NRD_NORMAL_ENCODING:STRING=4\s*$' -or
        [System.IO.File]::ReadAllText($cmakeCachePath) -notmatch '(?m)^NRD_ROUGHNESS_ENCODING:STRING=1\s*$') {
        $trustedReceipt = $false
    }
    if ($NoAgility) {
        # The RTX host probe requested RS 1.1 (2) and it succeeded; this does
        # NOT establish the maximum supported version. NRI compiled with
        # Agility=ON generates RS 1.2 (3), a plausible source of E_INVALIDARG.
        $cacheMatches = (Test-Path -LiteralPath $cmakeCachePath) -and
            ([System.IO.File]::ReadAllText($cmakeCachePath) -match '(?m)^NRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=OFF\s*$')
        if (-not $cacheMatches) {
            Write-Host '[INFO] RC83_RT3C2B_NON_AGILITY_CMAKE_CACHE_NOT_ACCEPTED'
            $trustedReceipt = $false
        }
    }
    # The SDK HLSL config is generated in the shared NRD source directory.
    # An older S19C configure may rewrite it to encoding 2 even though the
    # isolated S19D DLL cache is otherwise valid. Reconfigure/rebuild so that
    # front-end and vendor precompiled shaders always share the same encoding.
    $shaderConfigPath = Join-Path $nrd 'Shaders\NRDConfig.hlsli'
    if (-not (Test-Path -LiteralPath $shaderConfigPath) -or
        [System.IO.File]::ReadAllText($shaderConfigPath) -notmatch '(?m)^#define NRD_NORMAL_ENCODING 4\s*$' -or
        [System.IO.File]::ReadAllText($shaderConfigPath) -notmatch '(?m)^#define NRD_ROUGHNESS_ENCODING 1\s*$') {
        Write-Host '[INFO] RW_S19D_NRD_SOURCE_CONFIG_NEEDS_REGENERATION'
        $trustedReceipt = $false
    }
    if ($trustedReceipt -and $nrdDll -and $nrdLib -and $nriDll -and $nriLib) {
        Write-Host "[PASS] RC83_RT3C1_VENDOR_BINARIES_REUSED dir=$bin fingerprintMatch=1"
    } else {
        Write-Host '[INFO] RC83_RT3C1_VENDOR_REBUILD_REQUIRED; binaries missing or source fingerprint changed'
        $cmake = Find-Command 'cmake.exe'
        $dxc = Find-Command 'dxc.exe'
        $vs = Find-Command 'cl.exe'
        $ver = (& $cmake --version | Select-Object -First 1)
        if ($ver -notmatch 'cmake version ([0-9]+)\.([0-9]+)') {throw 'RC83_RT3C1_CMAKE_VERSION_UNDETECTABLE'}
        $min = [version]'3.30'
        $actual = [version]("$($Matches[1]).$($Matches[2])")
        if ($actual -lt $min) { throw "RC83_RT3C1_CMAKE_TOO_OLD: $actual (NRD needs >=3.30)" }
        # Check the exact source tree, not a floating network branch.
        $cmakeText = [System.IO.File]::ReadAllText((Join-Path $nrd 'CMakeLists.txt'))
        if ($cmakeText -notmatch 'fetchcontent_declare' -or $cmakeText -notmatch 'shadermake' -or
            $cmakeText -notmatch 'mathlib' -or $cmakeText -notmatch 'nri') {
            throw 'RC83_RT3C1_VENDOR_CMAKE_DEPENDENCIES_UNEXPECTED'
        }
        Write-Host "[INFO] RC83_RT3C1_VENDOR_SRC NRD=$nrd NRI=$nri"
        Write-Host "[INFO] RC83_RT3C1_FETCH_MODE=$(if($offlineRequested){'OFFLINE_ONLY'}else{'PINNED_VENDOR_MISSING_ONLY'})"
        Write-Host "[INFO] RC83_RT3C1_CMAKE_SOURCE_CACHE=$cachedSources"
        # NRD ships DXIL shaders, not SPIR-V or DXBC in this Windows/D3D12 build.
        # NRI is pinned to the already-verified local v191, preventing a second download.
        $cmakeArgs = @('-S', $nrd, '-B', $build, '-G', 'Visual Studio 17 2022', '-A', 'x64',
            "-DFETCHCONTENT_BASE_DIR:PATH=$cachedSources",
            "-DFETCHCONTENT_SOURCE_DIR_NRI:PATH=$nri",
            "-DFETCHCONTENT_FULLY_DISCONNECTED:BOOL=$(if($offlineRequested){'ON'}else{'OFF'})",
            '-DNRD_NRI:BOOL=ON', '-DNRD_STATIC_LIBRARY:BOOL=OFF',
            '-DNRD_NORMAL_ENCODING:STRING=4', '-DNRD_ROUGHNESS_ENCODING:STRING=1',
            '-DNRD_EMBEDS_DXIL_SHADERS:BOOL=ON',
            '-DNRD_EMBEDS_DXBC_SHADERS:BOOL=OFF',
            '-DNRD_EMBEDS_SPIRV_SHADERS:BOOL=OFF',
            '-DNRI_ENABLE_D3D12_SUPPORT:BOOL=ON',
            '-DNRI_ENABLE_D3D11_SUPPORT:BOOL=OFF',
            '-DNRI_ENABLE_VK_SUPPORT:BOOL=OFF',
            '-DNRI_ENABLE_NVAPI:BOOL=OFF', '-DNRI_ENABLE_AMDAGS:BOOL=OFF',
            '-DNRI_ENABLE_NVTX_SUPPORT:BOOL=OFF',
            "-DDXC_PATH:FILEPATH=$dxc", "-DSHADERMAKE_DXC_PATH:FILEPATH=$dxc",
            "-DNRD_SHADERS_PATH:PATH=$shaders",
            "-DCMAKE_RUNTIME_OUTPUT_DIRECTORY:PATH=$bin",
            "-DCMAKE_ARCHIVE_OUTPUT_DIRECTORY:PATH=$bin",
            "-DCMAKE_LIBRARY_OUTPUT_DIRECTORY:PATH=$bin")
        if ($RequireAgility) {
            $cmakeArgs += '-DNRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=ON'
            Write-Host '[INFO] RC83_RT3C2B_AGILITY_CMAKE; NRI_ENABLE_AGILITY_SDK_SUPPORT=ON'
        }
        if ($NoAgility) {
            # Reuse previously fetched pinned ShaderMake/MathLib SOURCE trees; the
            # new CMake build/output stays independent of the accepted RT3C1 DLLs.
            $previousCache = Join-Path $env:LOCALAPPDATA 'RW_KERNEL_GPU\RC83_RT3C1_NRDNRI\fetchcontent-cache'
            foreach ($dependency in @('shadermake','mathlib')) {
                $sourcePath = Join-Path $previousCache "$dependency-src"
                if (Test-Path -LiteralPath (Join-Path $sourcePath 'CMakeLists.txt')) {
                    $key = $dependency.ToUpperInvariant()
                    $cmakeArgs += "-DFETCHCONTENT_SOURCE_DIR_$($key):PATH=$sourcePath"
                    Write-Host "[PASS] RC83_RT3C2B_REUSE_FETCHED_SOURCE dependency=$dependency"
                }
            }
            $cmakeArgs += '-DNRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=OFF'
            Write-Host '[INFO] RC83_RT3C2B_VENDOR_COMPATIBILITY; NRI_ENABLE_AGILITY_SDK_SUPPORT=OFF; rootSignature=1.1'
        }
        Run-Step 'RC83_RT3C1_CONFIGURE_VENDOR_CMAKE' $cmake $cmakeArgs
        if ($RequireAgility) {
            if (-not (Test-Path -LiteralPath $cmakeCachePath) -or
                [System.IO.File]::ReadAllText($cmakeCachePath) -notmatch '(?m)^NRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=ON\s*$') {
                throw 'RC83_RT3C2B_AGILITY_NOT_ENABLED_IN_CMAKE_CACHE'
            }
            Write-Host '[PASS] RC83_RT3C2B_NRI_AGILITY_VENDOR_BUILD_CONFIG'
        }
        if ($NoAgility) {
            if (-not (Test-Path -LiteralPath $cmakeCachePath) -or
                [System.IO.File]::ReadAllText($cmakeCachePath) -notmatch '(?m)^NRI_ENABLE_AGILITY_SDK_SUPPORT:BOOL=OFF\s*$') {
                throw 'RC83_RT3C2B_NRI_AGILITY_NOT_DISABLED_IN_CMAKE_CACHE'
            }
            Write-Host '[PASS] RC83_RT3C2B_NRI_ROOT_SIGNATURE_1_1_BUILD_CONFIG'
        }
        # Patch only the incompatible disabled-material-ID macro and only
        # while ShaderMake compiles vendor DXIL. The SDK is never shipped patched.
        $sourceBytes = [System.IO.File]::ReadAllBytes($vendorCommon)
        $sourceText = [System.Text.Encoding]::UTF8.GetString($sourceBytes)
        $macroMatches = [regex]::Matches($sourceText, $vendorMacroOld)
        if ($macroMatches.Count -ne 1) {
            throw "RW_NRD418_COMPAT_UNEXPECTED_VENDOR_MACRO: expected exactly 1 disabled CompareMaterials true in $vendorCommon"
        }
        $patchedText = [regex]::Replace($sourceText, $vendorMacroOld, $vendorMacroNew)
        $patchedBytes = [System.Text.Encoding]::UTF8.GetBytes($patchedText)
        [System.IO.Directory]::CreateDirectory($compatDir) | Out-Null
        [System.IO.File]::WriteAllBytes($compatBackup, $sourceBytes)
        $atrousOriginalBytes = [System.IO.File]::ReadAllBytes($vendorAtrous)
        $atrousOriginalText = [System.Text.Encoding]::UTF8.GetString($atrousOriginalBytes)
        $atrousInstrumented = Patch-ExpectedAtrous $atrousOriginalText
        $atrousInstrumentedBytes = [System.Text.Encoding]::UTF8.GetBytes($atrousInstrumented)
        [System.IO.File]::WriteAllBytes($atrousBackup, $atrousOriginalBytes)
        $compatPatched = $false
        try {
            [System.IO.File]::WriteAllBytes($vendorCommon, $patchedBytes)
            $compatPatched = $true
            [System.IO.File]::WriteAllBytes($vendorAtrous,$atrousInstrumentedBytes)
            Write-Host '[INFO] RW_S19I_VENDOR_RELAX_ATROUS_DIAGNOSTIC_INSTALLED_TEMPORARILY'
            Write-Host '[INFO] RW_NRD418_COMPAT_DISABLED_MATERIAL_MASK_SHAPE_APPLIED_TEMPORARILY'
            Run-Step 'RC83_RT3C1_COMPILE_VENDOR_RELEASE' $cmake @('--build', $build, '--config', 'Release', '--parallel', '8')
        } finally {
            if ($compatPatched) {
                $currentBytes = [System.IO.File]::ReadAllBytes($vendorCommon)
                $currentSha = [System.Security.Cryptography.SHA256]::Create()
                try {
                    $currentHash = [Convert]::ToBase64String($currentSha.ComputeHash($currentBytes))
                    $expectedHash = [Convert]::ToBase64String($currentSha.ComputeHash($patchedBytes))
                } finally { $currentSha.Dispose() }
                if ($currentHash -ne $expectedHash) {
                    throw "RW_NRD418_COMPAT_EXTERNAL_SOURCE_CHANGED_DURING_BUILD: manual recovery from $compatBackup required"
                }
            }
            $atrousCurrent = [System.IO.File]::ReadAllBytes($vendorAtrous)
            $atrousHash = [System.Security.Cryptography.SHA256]::Create()
            try {
                $atrousSame = [Convert]::ToBase64String($atrousHash.ComputeHash($atrousCurrent)) -eq
                    [Convert]::ToBase64String($atrousHash.ComputeHash($atrousInstrumentedBytes))
            } finally { $atrousHash.Dispose() }
            if (-not $atrousSame) { throw "RW_S19I_VENDOR_ATROUS_EDITED_DURING_BUILD: $atrousBackup" }
            [System.IO.File]::WriteAllBytes($vendorAtrous,$atrousOriginalBytes)
            if ((Get-FileHash -LiteralPath $vendorAtrous -Algorithm SHA256).Hash -ne
                (Get-FileHash -LiteralPath $atrousBackup -Algorithm SHA256).Hash) {
                throw 'RW_S19I_VENDOR_ATROUS_RESTORE_FAILED'
            }
            Remove-Item -LiteralPath $atrousBackup -Force
            Write-Host '[PASS] RW_S19I_VENDOR_RELAX_ATROUS_SOURCE_RESTORED'
            [System.IO.File]::WriteAllBytes($vendorCommon, $sourceBytes)
            if ((Get-FileHash -LiteralPath $vendorCommon -Algorithm SHA256).Hash -ne
                (Get-FileHash -LiteralPath $compatBackup -Algorithm SHA256).Hash) {
                throw 'RW_NRD418_COMPAT_SDK_RESTORE_FAILED'
            }
            Remove-Item -LiteralPath $compatBackup -Force
            Write-Host '[PASS] RW_NRD418_COMPAT_VENDOR_SDK_RESTORED_BYTE_FOR_BYTE'
        }
        $nrdDll = Find-Binary $bin 'NRD.dll'
        $nrdLib = Find-Binary $bin 'NRD.lib'
        $nriDll = Find-Binary $bin 'NRI.dll'
        $nriLib = Find-Binary $bin 'NRI.lib'
    }
    # Guard shader-side generated config against stale SDK deploy and stale vendor DLL.
    $shaderConfig = Join-Path $nrd 'Shaders\NRDConfig.hlsli'
    Assert-Exists $shaderConfig 'GENERATED_NRD_CONFIG'
    $configText = [System.IO.File]::ReadAllText($shaderConfig)
    if ($configText -notmatch '(?m)^#define NRD_NORMAL_ENCODING 4\s*$' -or
        $configText -notmatch '(?m)^#define NRD_ROUGHNESS_ENCODING 1\s*$') {
        throw 'RC88_S19D_SHADER_VENDOR_ENCODING_MISMATCH'
    }
    if (-not ($nrdDll -and $nrdLib -and $nriDll -and $nriLib)) {
        throw "RC83_RT3C1_VENDOR_PAIR_INCOMPLETE: NRD.dll=$nrdDll NRD.lib=$nrdLib NRI.dll=$nriDll NRI.lib=$nriLib"
    }
    $nativeTest = Join-Path $projectRoot 'engine\rw_kernel_gpu\backends\rt_beauty\rt3c_vendor_smoke.cpp'
    Assert-Exists $nativeTest 'VENDOR_INSTANCE_TEST_SOURCE'
    $testDir = Join-Path $projectRoot 'engine\rw_kernel_gpu\backends\rt_beauty\build\rt3c'
    [System.IO.Directory]::CreateDirectory($testDir) | Out-Null
    # Portable fail-closed acceptance gate runs BEFORE vendor-link acceptance.
    $policySrc = Join-Path $projectRoot 'engine\rw_kernel_gpu\backends\rt_beauty\tests\rt3c_runtime_gate_portable.cpp'
    Assert-Exists $policySrc 'RUNTIME_GATE_TEST_SOURCE'
    $policyExe = Join-Path $testDir 'rt3c_runtime_gate.exe'
    $policyObj = Join-Path $testDir 'rt3c_runtime_gate.obj'
    $cl = Find-Command 'cl.exe'
    Run-Step 'RC83_RT3C1_FAIL_CLOSED_GATE_COMPILE' $cl @('/nologo', '/std:c++17', '/EHsc', '/W4', '/WX', "/Fo$policyObj", "/Fe$policyExe", $policySrc)
    Run-Step 'RC83_RT3C1_FAIL_CLOSED_GATE_TEST' $policyExe ([string[]]@())
    $exe = Join-Path $testDir 'rt3c_vendor_smoke.exe'
    $obj = Join-Path $testDir 'rt3c_vendor_smoke.obj'
    # Copy vendor DLLs only to a private test folder; no PATH/system pollution.
    [System.IO.File]::Copy($nrdDll,(Join-Path $testDir 'NRD.dll'),$true)
    [System.IO.File]::Copy($nriDll,(Join-Path $testDir 'NRI.dll'),$true)
    $cl = Find-Command 'cl.exe'
    $clargs = @('/nologo', '/std:c++17', '/EHsc', '/O2', '/W4', '/WX',
        '/DWIN32_LEAN_AND_MEAN', '/DNOMINMAX',
        "/I$(Join-Path $nrd 'Include')", "/I$(Join-Path $nrd 'Integration')",
        "/I$(Join-Path $nri 'Include')", "/Fo$obj", "/Fe$exe", $nativeTest,
        $nrdLib, $nriLib)
    Run-Step 'RC83_RT3C1_NATIVE_NRD_RELAX_LINK_SMOKE' $cl $clargs
    Run-Step 'RC83_RT3C1_NATIVE_NRD_RELAX_INSTANCE_SMOKE' $exe ([string[]]@())
    # Only accept the binary cache after a real linked NRD API instance passed.
    @{ build='Release'; versionNrd='4.18.0'; versionNri='191'; fingerprint=$vendorFingerprint; agilityMode=$agilityMode; normalEncoding=4; roughnessEncoding=1 } |
        ConvertTo-Json | Set-Content -LiteralPath $receiptPath -Encoding UTF8
    if ($NoAgility) { Write-Host '[PASS] RC83_RT3C2B_VENDOR_NON_AGILITY_RELEASE_READY; rootSignature=1.1' }
    Write-Host '[PASS] RC83_RT3C1_VENDOR_RELEASE_NRDNRI_READY'
    Write-Host '[INFO] NRD_RELAX_GPU_DISPATCH=0; this proof tests real NRD binaries + API instance only'
    Write-Host "[INFO] RC83_RT3C1_RUNTIME_LIBRARY_FOLDER=$bin"
    exit 0
} catch {
    Write-Host "[ERROR] RC83_RT3C1_VENDOR_BUILD_FAILED: $($_.Exception.Message)"
    exit 1
}
